//! Registry cleanup page: search, choose, review and remove.

use super::{CLEANUP, Cc, Page, PageView, Review, Selection, chosen_items, dialog, hidden_by_search, msg};
use crate::machine::{self, REGISTRY};
use crate::request::{Environment, Leftovers};
use crate::ui::{
    Card, Control, Mark, Vc, button, fact, failure, group_header, message, no_match, paragraph, permission,
    refresh_button, searching, small, with_count,
};
use cleaner_core::area::Mode;
use cleaner_core::message::Message;
use cleaner_core::registry::{Leftover, LeftoverKind};
use cleaner_i18n::{message as words, tr};
use std::collections::HashSet;
use windows_reactor::*;

pub enum Action {
    Search,
    Found(Result<Vec<Leftover>, Message>),
    Select(String, bool),
    SelectSection(LeftoverKind, bool),
    /// Everything in sight.
    SelectAll,
    Review,
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct RegistryPage {
    /// `None` until the first search.
    leftovers: Option<Vec<Leftover>>,
    searching: bool,
    /// Why the last search could not be done.
    failure: Option<Message>,
    selected_ids: HashSet<String>,
    reviewing: bool,
}

fn matches_query(r: &Leftover, q: &str) -> bool {
    q.is_empty() || r.name.to_lowercase().contains(q) || r.missing.to_lowercase().contains(q)
}

fn search() -> Action {
    Action::Found(machine::for_current_user(|sid, s| REGISTRY.search(sid, s)))
}

impl RegistryPage {
    fn begin(&mut self, e: &mut Environment, cx: &Cc) {
        self.searching = true;
        e.overview.leftovers = Leftovers::Searching;
        let _ = cx.spawn_background(|_| msg::<Self>(search()));
    }

    fn every_leftover(&self) -> &[Leftover] {
        self.leftovers.as_deref().unwrap_or_default()
    }

    fn chosen(&self) -> Vec<&Leftover> {
        self.every_leftover().iter().filter(|r| self.selected_ids.contains(&r.id)).collect()
    }

    /// Only those in sight: what the search hides is not changed.
    fn select_section(&mut self, kind: LeftoverKind, q: &str, on: bool) {
        let of_kind = |r: &&Leftover| r.kind == kind && matches_query(r, q);
        let ids: Vec<_> = self.every_leftover().iter().filter(of_kind).map(|r| r.id.clone()).collect();
        for id in ids {
            if on {
                self.selected_ids.insert(id);
            } else {
                self.selected_ids.remove(&id);
            }
        }
    }

    fn card(&self, s: LeftoverKind, group: &[&Leftover], e: &Environment, cx: &Vc) -> View {
        let total = group.len();
        let chosen = group.iter().filter(|r| self.selected_ids.contains(&r.id)).count();
        let mark = match chosen {
            0 => Some(false),
            n if n == total => Some(true),
            _ => None,
        };
        let account = tr!("registry.entries", count = total);
        let title = tr!(&s.text_key("title"));
        let card = Card {
            mark: Mark::Check(
                CheckBox::new()
                    .is_checked(mark)
                    .is_enabled(!e.busy)
                    .automation_name(format!("{}, {account}", tr!("common.select", name = title)))
                    .on_click(cx.callback(move |()| msg::<Self>(Action::SelectSection(s, mark != Some(true))))),
            ),
            name: title,
            explanation: tr!(&s.text_key("what")),
            status: &account,
            action: None,
        };
        let rows =
            group.iter().map(|r| {
                let id = r.id.clone();
                keyed(
                    r.id.clone(),
                    Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(12.0).children((
                        CheckBox::new()
                            .is_checked(self.selected_ids.contains(&r.id))
                            .is_enabled(!e.busy)
                            .automation_name(tr!("common.select", name = r.name))
                            .min_width(0.0)
                            .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                                msg::<Self>(Action::Select(id.clone(), v == Some(true)))
                            })),
                        StackPanel::new().grid_column(1).children((
                            paragraph(&r.name),
                            small(tr!("registry.missing", path = r.missing)),
                            small(tr!("registry.location", place = words(&r.location()))),
                        )),
                    )),
                )
            });
        let expander = card.expander(e.layout().stacked());
        e.open_details(expander).content(StackPanel::new().spacing(12.0).keyed_children(rows)).into()
    }
}

impl Page for RegistryPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "registry",
            title: "registry.title",
            description: "registry.description",
            glyph: "\u{E74C}",
            group: Some(&CLEANUP),
            search: (!self.every_leftover().is_empty()).then_some("common.searchList"),
            ..Default::default()
        }]
    }

    /// What was just removed or recovered changes the list, if there was one.
    fn after_change(&mut self, e: &mut Environment, cx: &Cc) {
        if self.leftovers.is_some() {
            self.begin(e, cx);
        }
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            // The button stays on so that it does not lose the keyboard.
            Action::Search if self.searching => {}
            Action::Search => {
                e.notice = None;
                self.begin(e, cx);
            }
            Action::Found(Err(reason)) => {
                e.announcement = Some(tr!("registry.notRead").into());
                e.overview.leftovers = Leftovers::NotSearched;
                self.leftovers = None;
                self.selected_ids.clear();
                self.failure = Some(reason);
                self.searching = false;
            }
            Action::Found(Ok(leftovers)) => {
                self.failure = None;
                self.selected_ids.retain(|id| leftovers.iter().any(|r| r.id == *id));
                e.announcement = Some(match leftovers.len() {
                    0 => tr!("registry.none").into(),
                    n => tr!("registry.found", count = n),
                });
                e.overview.leftovers = Leftovers::Found(leftovers.len());
                self.leftovers = Some(leftovers);
                self.searching = false;
            }
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(&id);
            }
            Action::SelectSection(s, on) => self.select_section(s, &e.needle(), on),
            Action::SelectAll => self.select_many("", e),
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    let ids = self.chosen().iter().map(|r| r.id.clone()).collect();
                    e.change(&REGISTRY, Mode::Remove, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        let idle = !e.busy && !self.searching;
        let search = cx.callback(|()| msg::<Self>(Action::Search));
        if self.leftovers.is_none() {
            return vec![button(tr!("registry.search"), !e.busy, ButtonStyle::Accent, search)];
        }
        let mut buttons = vec![refresh_button(tr!("registry.searchAgain"), !e.busy, search)];
        if !self.every_leftover().is_empty() {
            let all = cx.callback(|()| msg::<Self>(Action::SelectAll));
            buttons.push(button(tr!("registry.selectAll"), idle, ButtonStyle::Default, all));
        }
        buttons
    }

    fn refresh(&mut self, e: &mut Environment, cx: &Cc) -> bool {
        if !self.searching {
            self.update(Action::Search, e, cx);
        }
        true
    }

    fn clear_selection(&mut self, _: &str) {
        self.selected_ids.clear();
    }

    fn select_many(&mut self, _: &str, e: &Environment) {
        let q = e.needle();
        let ids: Vec<_> = self.every_leftover().iter().filter(|r| matches_query(r, &q)).map(|r| r.id.clone()).collect();
        self.selected_ids.extend(ids);
    }

    fn selection(&self, _: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        let chosen = self.chosen();
        if chosen.is_empty() {
            return None;
        }
        let q = e.needle();
        let review = cx.callback(|()| msg::<Self>(Action::Review));
        let text = with_count(tr!("common.review"), chosen.len());
        Some(Selection {
            what: chosen_items(chosen.len()),
            note: hidden_by_search(chosen.iter().filter(|r| !matches_query(r, &q)).count()),
            actions: vec![button(&text, !e.busy && !self.searching, ButtonStyle::Accent, review)],
        })
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        if self.searching {
            return searching(tr!("registry.searching"), tr!("registry.searching"));
        }
        let Some(leftovers) = &self.leftovers else {
            if let Some(reason) = &self.failure {
                return failure(tr!("registry.notRead"), &words(reason));
            }
            return message(tr!("registry.start"));
        };
        if leftovers.is_empty() {
            return message(tr!("registry.none"));
        }
        let q = e.needle();
        let found = group_header(tr!("registry.found", count = leftovers.len()), "");
        let mut list = vec![keyed("found", found)];
        for s in LeftoverKind::ALL {
            let group: Vec<_> = leftovers.iter().filter(|r| r.kind == s).filter(|r| matches_query(r, &q)).collect();
            if !group.is_empty() {
                list.push(keyed(s.key(), e.enlarged(|| self.card(s, &group, e, cx))));
            }
        }
        if list.len() == 1 {
            return no_match(cx);
        }
        list
    }

    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if !self.reviewing {
            return None;
        }
        let chosen = self.chosen();
        let mut body: Vec<View> = vec![permission(tr!("registry.reviewIntro"))];
        body.extend(chosen.iter().map(|r| {
            fact(&r.name, tr!("registry.reviewItem", kind = tr!(&r.kind.text_key("title")), path = r.missing))
        }));
        let button = tr!("registry.removeButton", count = chosen.len());
        Some(dialog::<Self>(tr!("registry.reviewTitle"), &button, true, body, Action::Decide, cx))
    }
}
