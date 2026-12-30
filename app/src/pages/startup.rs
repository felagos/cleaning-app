//! Startup programs page: choose, review and disable or remove.

use super::{Cc, Page, PageView, Review, Selection, dialog, hidden_by_search, msg};
use crate::machine::{self, STARTUP};
use crate::request::Environment;
use crate::ui::{Card, Control, Mark, Vc, button, enable_button, fact, group_title, message, paragraph, with_count};
use cleaner_core::area::Mode;
use cleaner_core::change::Root;
use cleaner_core::ports::FileState;
use cleaner_core::startup::{Location, Program, WINDOWS_SECURITY};
use cleaner_i18n::tr;
use std::collections::HashSet;
use windows_reactor::*;

pub enum Action {
    Loaded(Vec<Program>),
    Select(String, bool),
    Enable(String),
    Review(Mode),
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct StartupPage {
    programs: Vec<Program>,
    selected_ids: HashSet<String>,
    reviewing: Option<Mode>,
}

/// Windows or hardware entries whose effect cannot be deduced from the name.
fn notice(p: &Program) -> Option<&'static str> {
    match p.entry.name.as_str() {
        WINDOWS_SECURITY => Some(tr!("startup.windowsSecurityNote")),
        "RtkAudUService" => Some(tr!("startup.realtekNote")),
        _ => None,
    }
}

fn name_of(p: &Program) -> &str {
    if p.entry.name == WINDOWS_SECURITY { tr!("startup.windowsSecurity") } else { &p.name }
}

fn matches_query(p: &Program, q: &str) -> bool {
    q.is_empty() || [name_of(p), &p.company, &p.entry.name].iter().any(|t| t.to_lowercase().contains(q))
}

impl StartupPage {
    /// Selected ones the action can be applied to.
    fn chosen(&self, action: Mode) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| self.selected_ids.contains(&p.entry.id))
            .filter(|p| match action {
                Mode::Disable => p.entry.active,
                Mode::Remove => p.entry.can_remove(),
                Mode::Enable => false,
            })
            .collect()
    }

    fn card(&self, p: &Program, environment: &Environment, cx: &Vc) -> View {
        let e = &p.entry;
        let status = match (&p.file, e.active) {
            (FileState::Missing, _) => tr!("startup.gone"),
            (_, true) => tr!("status.active"),
            _ => tr!("status.disabled"),
        };
        // The title of the group already says the rest.
        let shown = if p.file == FileState::Missing { status } else { "" };
        // A disabled Microsoft Store entry can only be allowed again.
        let available = e.active || e.can_remove();
        let id = e.id.clone();
        let company = if p.company.is_empty() { tr!("startup.unknownCompany") } else { &p.company };
        let name = name_of(p);
        let card =
            Card {
                mark: if available {
                    Mark::Check(
                        CheckBox::new()
                            .is_checked(self.selected_ids.contains(&e.id))
                            .is_enabled(!environment.busy)
                            .automation_name(format!("{}, {status}", tr!("common.select", name = name)))
                            .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                                msg::<Self>(Action::Select(id.clone(), v == Some(true)))
                            })),
                    )
                } else {
                    Mark::Room
                },
                name,
                explanation: match &e.location {
                    Location::Package { .. } => tr!("startup.storeApp"),
                    _ => company,
                },
                status: shown,
            };
        let mut detail = Vec::new();
        if let Some(t) = notice(p) {
            detail.push(fact(tr!("startup.beforeChanging"), t));
        }
        match p.file {
            FileState::Missing => detail.push(fact(tr!("startup.state"), tr!("startup.fileMissing"))),
            FileState::Unchecked => detail.push(fact(tr!("startup.state"), tr!("startup.fileUnchecked"))),
            FileState::Exists => {}
        }
        let source = match &e.location {
            Location::Registry { root: Root::User, .. } => tr!("startup.registryUser"),
            Location::Registry { .. } => tr!("startup.registryAll"),
            Location::Folder { root: Root::User, .. } => tr!("startup.folderUser"),
            Location::Folder { .. } => tr!("startup.folderAll"),
            Location::Package { .. } => tr!("startup.store"),
        };
        detail.extend([
            fact(tr!("startup.source"), source),
            fact(tr!("startup.entry"), &e.name),
            fact(tr!("startup.opens"), &e.command),
        ]);
        // With its program gone, there is nothing to open.
        if !e.active && p.file != FileState::Missing {
            let id = e.id.clone();
            detail.push(enable_button(
                name,
                environment,
                cx.callback(move |()| msg::<Self>(Action::Enable(id.clone()))),
            ));
        }
        let expander = card.expander(environment.layout().stacked()).automation_name(format!("{name}, {status}"));
        environment.open_details(expander).content(StackPanel::new().spacing(12.0).children(detail)).into()
    }
}

impl Page for StartupPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "startup",
            title: "startup.title",
            description: "startup.description",
            glyph: "\u{E7E8}",
            search: Some("common.searchList"),
            ..Default::default()
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::for_current_user(|sid, s| STARTUP.programs(sid, s)).unwrap_or_default()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(programs) => {
                self.selected_ids.retain(|id| programs.iter().any(|p| p.entry.id == *id));
                e.overview.startup = programs.iter().filter(|p| p.entry.active).count();
                self.programs = programs;
            }
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(&id);
            }
            Action::Enable(id) => match e.overview.disabled_here(&id).map(Into::into) {
                Some(reference) => e.undo(vec![reference], cx),
                // Disabled elsewhere, such as in Task Manager.
                None => e.change(&STARTUP, Mode::Enable, vec![id], cx),
            },
            Action::Review(mode) => self.reviewing = Some(mode),
            Action::Decide(result) => {
                let Some(mode) = self.reviewing.take() else { return };
                let ids: Vec<String> = self.chosen(mode).iter().map(|p| p.entry.id.clone()).collect();
                if result == ContentDialogResult::Primary && !e.busy && !ids.is_empty() {
                    self.selected_ids.clear();
                    e.change(&STARTUP, mode, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, _: &Environment, _: &Vc) -> Vec<Control> {
        Vec::new()
    }

    fn clear_selection(&mut self, _: &str) {
        self.selected_ids.clear();
    }

    fn selection(&self, _: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        if self.selected_ids.is_empty() {
            return None;
        }
        let button = |mode, text, style| {
            let n = self.chosen(mode).len();
            let review = cx.callback(move |()| msg::<Self>(Action::Review(mode)));
            button(&with_count(text, n), !e.busy && n > 0, style, review)
        };
        let q = e.needle();
        let hidden = |p: &&Program| self.selected_ids.contains(&p.entry.id) && !matches_query(p, &q);
        Some(Selection {
            count: self.selected_ids.len(),
            note: hidden_by_search(self.programs.iter().filter(hidden).count()),
            actions: vec![
                button(Mode::Remove, tr!("startup.remove"), ButtonStyle::Default),
                button(Mode::Disable, tr!("startup.disable"), ButtonStyle::Accent),
            ],
        })
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let q = e.needle();
        let mut list = Vec::new();
        for (active, title) in [(true, "services.groupActive"), (false, "services.groupDisabled")] {
            let mut group: Vec<_> =
                self.programs.iter().filter(|p| p.entry.active == active && matches_query(p, &q)).collect();
            if group.is_empty() {
                continue;
            }
            group.sort_by_key(|p| name_of(p).to_lowercase());
            list.push(keyed(
                title,
                group_title(with_count(tr!(title), group.len())).margin(Thickness::new(0.0, 20.0, 0.0, 4.0)),
            ));
            list.extend(group.into_iter().map(|p| keyed(p.entry.id.clone(), e.enlarged(|| self.card(p, e, cx)))));
        }
        if list.is_empty() {
            let text = if q.is_empty() { tr!("startup.none") } else { tr!("common.noMatch") };
            return message(text);
        }
        list
    }

    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        let action = self.reviewing?;
        let chosen = self.chosen(action);
        let (title, button, text) = match action {
            Mode::Disable | Mode::Enable => {
                (tr!("startup.disableTitle"), tr!("startup.disable"), tr!("startup.disableIntro"))
            }
            Mode::Remove => (tr!("startup.removeTitle"), tr!("startup.removeButton"), tr!("startup.removeIntro")),
        };
        let mut body: Vec<View> = vec![paragraph(text).into(), paragraph(tr!("startup.reviewPermission")).into()];
        body.extend(chosen.iter().map(|p| match notice(p) {
            Some(t) => fact(name_of(p), t),
            None => fact(name_of(p), if p.company.is_empty() { &p.entry.name } else { &p.company }),
        }));
        Some(dialog::<Self>(title, &with_count(button, chosen.len()), true, body, Action::Decide, cx))
    }
}
