//! Startup programs page: choose, review and disable or remove.

use super::{Cc, Page, PageView, Review, Selection, chosen_items, dialog, hidden_by_search, msg};
use crate::machine::{self, STARTUP};
use crate::request::{Environment, Read, Starting};
use crate::ui::{
    Card, Control, Mark, Vc, button, enable_button, fact, failure, group_header, loading, message, no_match, paragraph,
    permission, program_icon, shield_button, with_count,
};
use cleaner_core::area::Mode;
use cleaner_core::change::Root;
use cleaner_core::message::Message;
use cleaner_core::ports::FileState;
use cleaner_core::startup::{Location, Program, WINDOWS_SECURITY};
use cleaner_i18n::{message as words, tr};
use std::collections::{HashMap, HashSet};
use windows_reactor::*;

pub enum Action {
    Loaded(Result<Vec<Program>, Message>),
    /// They come after the list, which does not wait for them.
    Icons(HashMap<String, EncodedImage>),
    Select(String, bool),
    Enable(Vec<String>),
    /// Those chosen that are disabled.
    EnableChosen,
    Review(Mode),
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct StartupPage {
    programs: Read<Vec<Program>>,
    /// Why they could not be read.
    failure: Message,
    icons: HashMap<String, EncodedImage>,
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

/// It does not open what it should, or never did.
fn can_enable(p: &Program) -> bool {
    !p.entry.active && p.file != FileState::Missing
}

impl StartupPage {
    fn every_program(&self) -> &[Program] {
        match &self.programs {
            Read::Ready(p) => p,
            _ => &[],
        }
    }

    /// Selected ones the action can be applied to.
    fn chosen(&self, action: Mode) -> Vec<&Program> {
        self.every_program()
            .iter()
            .filter(|p| self.selected_ids.contains(&p.entry.id))
            .filter(|p| match action {
                Mode::Disable => p.entry.active,
                Mode::Remove => p.entry.can_remove(),
                Mode::Enable => can_enable(p),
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
        let back = environment.overview.came_back(&e.id);
        // The title of the group already says the rest.
        let shown = match p.file {
            FileState::Missing => status,
            _ if back => tr!("services.cameBack"),
            _ if e.active && notice(p).is_some() => tr!("startup.betterLeft"),
            _ => "",
        };
        let status = if shown.is_empty() || shown == status { status.into() } else { format!("{status}. {shown}") };
        let available = e.active || e.can_remove() || can_enable(p);
        let id = e.id.clone();
        let company = if p.company.is_empty() { tr!("startup.unknownCompany") } else { &p.company };
        let name = name_of(p);
        let card =
            Card {
                mark: Mark::CheckPicture(
                    available.then(|| {
                        CheckBox::new()
                            .is_checked(self.selected_ids.contains(&e.id))
                            .is_enabled(!environment.busy)
                            .automation_name(format!("{}, {status}", tr!("common.select", name = name)))
                            .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                                msg::<Self>(Action::Select(id.clone(), v == Some(true)))
                            }))
                    }),
                    program_icon(self.icons.get(&e.id)),
                ),
                name,
                explanation: match &e.location {
                    Location::Package { .. } => tr!("startup.storeApp"),
                    _ => company,
                },
                status: shown,
                action: None,
            };
        let mut detail = Vec::new();
        if back {
            detail.push(fact(tr!("services.cameBack"), tr!("services.cameBackDetail")));
        }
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
        if can_enable(p) {
            let id = e.id.clone();
            detail.push(enable_button(
                name,
                environment,
                cx.callback(move |()| msg::<Self>(Action::Enable(vec![id.clone()]))),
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
        Some(Action::Loaded(machine::startup_programs()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(Err(reason)) => {
                e.overview.startup = Read::Failed;
                self.programs = Read::Failed;
                self.failure = reason;
            }
            Action::Loaded(Ok(programs)) => {
                self.selected_ids.retain(|id| programs.iter().any(|p| p.entry.id == *id));
                let active = || programs.iter().filter(|p| p.entry.active);
                let better_left = active().filter(|p| notice(p).is_some()).count();
                e.overview.startup = Read::Ready(Starting { active: active().count(), better_left });
                e.overview.set_enabled("startup", active().map(|p| p.entry.id.clone()));
                let of_these = programs.clone();
                let _ = cx.spawn_background(move |_| {
                    let icons = machine::startup_icons(&of_these).into_iter();
                    msg::<Self>(Action::Icons(icons.map(|(id, i)| (id, EncodedImage::new(i))).collect()))
                });
                self.programs = Read::Ready(programs);
            }
            Action::Icons(icons) => self.icons = icons,
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(&id);
            }
            Action::Enable(ids) => {
                let here = ids.iter().map(|id| e.overview.disabled_here(id).map(String::from));
                match here.collect::<Option<Vec<_>>>() {
                    Some(references) => e.undo(references, cx),
                    // Some were disabled elsewhere, such as in Task Manager. All together ask for permission once.
                    None => e.change(&STARTUP, Mode::Enable, ids, cx),
                }
            }
            Action::EnableChosen => {
                let ids = self.chosen(Mode::Enable).iter().map(|p| p.entry.id.clone()).collect();
                self.selected_ids.clear();
                self.update(Action::Enable(ids), e, cx);
            }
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

    fn select_many(&mut self, _: &str, e: &Environment) {
        let q = e.needle();
        let ids = self.every_program().iter().filter(|p| p.entry.active && notice(p).is_none() && matches_query(p, &q));
        self.selected_ids.extend(ids.map(|p| p.entry.id.clone()).collect::<Vec<_>>());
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
        let mut actions = vec![button(Mode::Remove, tr!("startup.remove"), ButtonStyle::Default)];
        let (off, on) = (self.chosen(Mode::Enable).len(), self.chosen(Mode::Disable).len());
        if off > 0 {
            let style = if on > 0 { ButtonStyle::Default } else { ButtonStyle::Accent };
            let enable = cx.callback(|()| msg::<Self>(Action::EnableChosen));
            actions.push(shield_button(&with_count(tr!("startup.enable"), off), !e.busy, style, enable));
        }
        if on > 0 || off == 0 {
            actions.push(button(Mode::Disable, tr!("startup.disable"), ButtonStyle::Accent));
        }
        let q = e.needle();
        let hidden = |p: &&Program| self.selected_ids.contains(&p.entry.id) && !matches_query(p, &q);
        Some(Selection {
            what: chosen_items(self.selected_ids.len()),
            note: hidden_by_search(self.every_program().iter().filter(hidden).count()),
            actions,
        })
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match &self.programs {
            Read::Waiting => return loading(tr!("startup.loading")),
            Read::Failed => {
                return failure(
                    tr!("startup.notRead"),
                    &words(&self.failure.clone().then(Message::new("common.pressF5"))),
                );
            }
            Read::Ready(_) => {}
        }
        let q = e.needle();
        let mut list = Vec::new();
        for (active, title) in [(true, "services.groupActive"), (false, "services.groupDisabled")] {
            let mut group: Vec<_> =
                self.every_program().iter().filter(|p| p.entry.active == active && matches_query(p, &q)).collect();
            if group.is_empty() {
                continue;
            }
            group.sort_by_key(|p| name_of(p).to_lowercase());
            list.push(keyed(title, group_header(with_count(tr!(title), group.len()), "")));
            list.extend(group.into_iter().map(|p| keyed(p.entry.id.clone(), e.enlarged(|| self.card(p, e, cx)))));
        }
        if list.is_empty() {
            return if q.is_empty() { message(tr!("startup.none")) } else { no_match(cx) };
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
        let mut body: Vec<View> = vec![paragraph(text).into(), permission(tr!("startup.reviewPermission"))];
        body.extend(chosen.iter().map(|p| match notice(p) {
            Some(t) => fact(name_of(p), t),
            None => fact(name_of(p), if p.company.is_empty() { &p.entry.name } else { &p.company }),
        }));
        Some(dialog::<Self>(title, &with_count(button, chosen.len()), true, body, Action::Decide, cx))
    }
}
