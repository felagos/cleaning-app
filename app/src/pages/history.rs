//! History page: see what was changed and undo it.

use super::{Cc, Page, PageView, Review, dialog, msg};
use crate::machine::{self, local_date};
use crate::request::{Environment, name_of};
use crate::ui::{
    Control, Vc, beside, button, fact, failure, frame, group_title, message, paragraph, small, with_count,
};
use cleaner_core::area::Mode;
use cleaner_core::engine::{Entry, Situation};
use cleaner_core::message::Message;
use cleaner_i18n::{message as words, tr};
use windows_reactor::*;

pub enum Action {
    Loaded(Result<Vec<Entry>, Message>),
    Undo(Vec<String>),
    /// Review "undo all".
    Review,
    Decide(ContentDialogResult),
}

pub struct HistoryPage {
    entries: Result<Vec<Entry>, Message>,
    reviewing: bool,
}

impl Default for HistoryPage {
    fn default() -> Self {
        Self { entries: Ok(Vec::new()), reviewing: false }
    }
}

impl HistoryPage {
    fn undoable(&self) -> Vec<&Entry> {
        self.entries.iter().flatten().filter(|e| e.can_undo()).collect()
    }

    fn references(&self) -> Vec<String> {
        self.undoable().into_iter().map(Entry::reference).collect()
    }
}

impl Page for HistoryPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "history",
            title: "history.title",
            description: "history.description",
            glyph: "\u{E81C}",
            // Always in sight, however low the window is: it is the way back.
            at_the_end: true,
            search: self.entries.as_ref().is_ok_and(|e| !e.is_empty()).then_some("common.searchList"),
            ..Default::default()
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::history()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(entries) => {
                self.entries = entries;
                e.overview.undoable.clear();
                // From newest to oldest: the last change to each one counts.
                for x in self.undoable() {
                    e.overview.undoable.entry(x.id.clone()).or_insert_with(|| (x.mode, x.reference()));
                }
            }
            Action::Undo(refs) => e.undo(refs, cx),
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    e.undo(self.references(), cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        let n = self.undoable().len();
        let review = cx.callback(|()| msg::<Self>(Action::Review));
        vec![button(&with_count(tr!("history.undoAll"), n), !e.busy && n > 0, ButtonStyle::Default, review)]
    }

    fn list(&self, _: &str, environment: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let entries = match &self.entries {
            Ok(e) if e.is_empty() => {
                return message(tr!("history.none"));
            }
            Ok(e) => e,
            Err(m) => return failure(tr!("history.notRead"), &words(m)),
        };
        let card = |e: &Entry| {
            let situation = match e.situation {
                Situation::Applied if e.mode == Mode::Enable => "history.enabled",
                Situation::Applied if e.mode == Mode::Remove => {
                    machine::area_of(&e.id).map_or("history.removed", |a| a.removed_label())
                }
                Situation::Applied => "history.disabled",
                Situation::Pending => "history.pending",
                Situation::Undone => "history.undone",
                Situation::Failed => "history.failed",
            };
            let name = name_of(e);
            let mut texts: Vec<View> =
                vec![paragraph(name).into(), small(format!("{}. {}", tr!(situation), local_date(e.date))).into()];
            texts.extend([&e.note, &e.error].into_iter().filter(|t| !t.is_empty()).map(|t| small(words(t)).into()));
            let reference = e.reference();
            let undo = e.can_undo().then(|| {
                let r = reference.clone();
                Button::new()
                    .is_enabled(!environment.busy)
                    .automation_name(tr!("history.undoItem", name = name))
                    .on_click(cx.callback(move |()| msg::<Self>(Action::Undo(vec![r.clone()]))))
                    .content(tr!("history.undo"))
                    .into()
            });
            let texts = StackPanel::new().children(texts);
            keyed(reference, frame(beside(texts, undo, environment.layout().stacked())))
        };
        let q = environment.needle();
        let mut list = Vec::new();
        for (can_undo, title) in [(true, "history.groupUndoable"), (false, "history.groupPast")] {
            let group: Vec<_> = entries
                .iter()
                .filter(|e| e.can_undo() == can_undo && (q.is_empty() || name_of(e).to_lowercase().contains(&q)))
                .collect();
            if group.is_empty() {
                continue;
            }
            let title_view = group_title(with_count(tr!(title), group.len()));
            list.push(keyed(title, title_view.margin(Thickness::new(0.0, 20.0, 0.0, 4.0))));
            list.extend(group.into_iter().map(card));
        }
        if list.is_empty() { message(tr!("common.noMatch")) } else { list }
    }

    /// List of what "undo all" will revert, so as not to do it blindly.
    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if !self.reviewing {
            return None;
        }
        let entries = self.undoable();
        let mut body: Vec<View> = vec![paragraph(tr!("history.reviewIntro")).into()];
        body.extend(entries.iter().map(|e| {
            let date = local_date(e.date);
            let done = match e.mode {
                Mode::Remove => tr!("history.removedOn", date = date),
                Mode::Disable => tr!("history.disabledOn", date = date),
                Mode::Enable => tr!("history.enabledOn", date = date),
            };
            fact(name_of(e), done)
        }));
        let button = tr!("history.undoCount", count = entries.len());
        Some(dialog::<Self>(tr!("history.undoAll"), &button, true, body, Action::Decide, cx))
    }
}
