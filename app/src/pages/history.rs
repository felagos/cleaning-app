//! History page: see what was changed and undo it.

use super::{Cc, Page, PageView, Review, Selection, chosen_items, dialog, hidden_by_search, msg};
use crate::machine::{self, local_date, local_day, local_hour};
use crate::request::{Environment, name_of};
use crate::ui::{
    Card, Control, Mark, Vc, button, fact, failure, frame, group_header, loading, message, no_match, paragraph,
    permission, shield_button, small, with_count,
};
use cleaner_core::area::Mode;
use cleaner_core::catalog::{self, Category};
use cleaner_core::engine::{Entry, Situation};
use cleaner_core::message::Message;
use cleaner_i18n::{message as words, tr};
use std::collections::HashSet;
use windows_reactor::*;

pub enum Action {
    /// With the user who opened the window: the history has the changes of all of them.
    Loaded(Result<Vec<Entry>, Message>, Option<String>),
    Undo(Vec<String>),
    Select(String, bool),
    UndoChosen,
    /// Review "undo all".
    Review,
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct HistoryPage {
    /// `None` until it is read.
    entries: Option<Result<Vec<Entry>, Message>>,
    /// References of the chosen ones.
    selected: HashSet<String>,
    reviewing: bool,
}

/// What kind of thing was changed. What was removed already says where it was.
fn kind_of(e: &Entry) -> Option<&'static str> {
    if e.mode == Mode::Remove {
        return None;
    }
    Some(match catalog::find(&e.id).map(|c| c.category) {
        Some(Category::Services) => tr!("history.service"),
        Some(Category::Telemetry) => tr!("categories.telemetry.title"),
        Some(Category::Ai) => tr!("history.ai"),
        None => tr!("history.startup"),
    })
}

fn matches_query(e: &Entry, q: &str) -> bool {
    q.is_empty() || name_of(e).to_lowercase().contains(q)
}

impl HistoryPage {
    fn every_entry(&self) -> &[Entry] {
        self.entries.as_ref().and_then(|e| e.as_deref().ok()).unwrap_or(&[])
    }

    fn undoable(&self) -> Vec<&Entry> {
        self.every_entry().iter().filter(|e| e.can_undo()).collect()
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
            search: (!self.every_entry().is_empty()).then_some("common.searchList"),
            ..Default::default()
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::history(), machine::for_current_user(|sid, _| sid.to_string()).ok()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(entries, sid) => {
                self.entries = Some(entries);
                e.overview.history_read = true;
                e.overview.undoable.clear();
                e.overview.disabled.clear();
                // From newest to oldest: the last change to each one counts.
                for x in self.undoable() {
                    if e.overview.undoable.contains_key(&x.id) {
                        continue;
                    }
                    e.overview.undoable.insert(x.id.clone(), (x.mode, x.reference()));
                    // One that was never confirmed may not have changed anything.
                    let applied = x.mode == Mode::Disable && x.situation == Situation::Applied;
                    if applied && sid.as_ref() == Some(&x.sid) {
                        e.overview.disabled.insert(x.id.clone());
                    }
                }
                let left: HashSet<String> = self.references().into_iter().collect();
                self.selected.retain(|r| left.contains(r));
            }
            Action::Select(reference, true) => {
                self.selected.insert(reference);
            }
            Action::Select(reference, false) => {
                self.selected.remove(&reference);
            }
            Action::UndoChosen => {
                // In the order of the history: from newest to oldest.
                let chosen = self.references().into_iter().filter(|r| self.selected.contains(r)).collect();
                e.undo(chosen, cx);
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
        if n == 0 {
            return Vec::new();
        }
        let review = cx.callback(|()| msg::<Self>(Action::Review));
        vec![button(&with_count(tr!("history.undoAll"), n), !e.busy, ButtonStyle::Default, review)]
    }

    fn clear_selection(&mut self, _: &str) {
        self.selected.clear();
    }

    fn select_many(&mut self, _: &str, e: &Environment) {
        let q = e.needle();
        let all = self.undoable().into_iter().filter(|x| matches_query(x, &q)).map(Entry::reference);
        self.selected = all.collect();
    }

    fn selection(&self, _: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        let n = self.selected.len();
        if n == 0 {
            return None;
        }
        let q = e.needle();
        let hidden = self.undoable().into_iter().filter(|x| !matches_query(x, &q));
        let undo = cx.callback(|()| msg::<Self>(Action::UndoChosen));
        Some(Selection {
            what: chosen_items(n),
            note: hidden_by_search(hidden.filter(|x| self.selected.contains(&x.reference())).count()),
            actions: vec![shield_button(&tr!("history.undoCount", count = n), !e.busy, ButtonStyle::Accent, undo)],
        })
    }

    fn list(&self, _: &str, environment: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let entries = match &self.entries {
            None => return loading(tr!("history.loading")),
            Some(Ok(e)) if e.is_empty() => {
                return message(tr!("history.none"));
            }
            Some(Ok(e)) => e,
            Some(Err(m)) => return failure(tr!("history.notRead"), &words(m)),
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
            let mut texts: Vec<String> = kind_of(e).map(String::from).into_iter().collect();
            texts.extend([tr!(situation).to_string(), local_hour(e.date)]);
            let mut explanation = texts.join(". ");
            for t in [&e.note, &e.error].into_iter().filter(|t| !t.is_empty()) {
                explanation = format!("{explanation}\n{}", words(t));
            }
            let reference = e.reference();
            let undo = || {
                let r = reference.clone();
                Button::new()
                    .is_enabled(!environment.busy)
                    .automation_name(tr!("history.undoItem", name = name))
                    .on_click(cx.callback(move |()| msg::<Self>(Action::Undo(vec![r.clone()]))))
                    .content(paragraph(tr!("history.undo")))
                    .into()
            };
            let check = || {
                let r = reference.clone();
                CheckBox::new()
                    .is_checked(self.selected.contains(&reference))
                    .is_enabled(!environment.busy)
                    .automation_name(format!("{}. {explanation}", tr!("common.select", name = name)))
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(r.clone(), v == Some(true)))),
                    )
            };
            let card = environment.enlarged(|| {
                let card = Card {
                    mark: if e.can_undo() { Mark::Check(check()) } else { Mark::Nothing },
                    name,
                    explanation: &explanation,
                    status: "",
                    action: e.can_undo().then(undo),
                };
                frame(card.view(environment.layout().stacked())).into()
            });
            keyed(reference, card)
        };
        let q = environment.needle();
        let mut list = Vec::new();
        for (can_undo, title) in [(true, "history.groupUndoable"), (false, "history.groupPast")] {
            let group: Vec<_> = entries.iter().filter(|e| e.can_undo() == can_undo && matches_query(e, &q)).collect();
            if group.is_empty() {
                continue;
            }
            list.push(keyed(title, group_header(with_count(tr!(title), group.len()), "")));
            // What was changed on the same day goes together.
            let days: Vec<String> = group.iter().map(|e| local_day(e.date)).collect();
            for (i, e) in group.into_iter().enumerate() {
                if i == 0 || days[i] != days[i - 1] {
                    let day = small(&days[i]).margin(Thickness::new(0.0, 8.0, 0.0, 2.0));
                    list.push(keyed(format!("{title}-{i}-{}", days[i]), day));
                }
                list.push(card(e));
            }
        }
        if list.is_empty() { no_match(cx) } else { list }
    }

    /// List of what "undo all" will revert, so as not to do it blindly.
    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if !self.reviewing {
            return None;
        }
        let entries = self.undoable();
        let mut body: Vec<View> = vec![permission(tr!("history.reviewIntro"))];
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
