//! Catalog page: services, telemetry and AI features. The three views share the selection, so
//! everything can be reviewed together.

use super::{Cc, Page, PageView, Review, Selection, chosen_items, dialog, hidden_by_search, msg};
use crate::machine::{self, CATALOG};
use crate::request::{Counts, Environment, Read};
use crate::ui::{
    Card, Control, Mark, Vc, button, enable_button, fact, failure, folding_header, loading, message, no_match,
    permission, refresh_button, with_count,
};
use crate::window::Msg;
use cleaner_core::area::Mode;
use cleaner_core::catalog::{Category, Mechanism, Reading, Risk, Status};
use cleaner_core::message::Message;
use cleaner_i18n::{message as words, tr};
use std::collections::HashSet;
use windows_reactor::*;

/// With the keys of their title and their explanation.
const GROUPS: [(Status, &str, &str); 4] = [
    (Status::Active, "services.groupActive", ""),
    (Status::Stopped, "services.groupStopped", "services.groupStoppedNote"),
    (Status::Disabled, "services.groupDisabled", ""),
    (Status::NoData, "services.groupNoData", "services.groupNoDataNote"),
];

pub enum Action {
    Loaded(Result<Vec<Reading>, Message>),
    Select(&'static str, bool),
    /// Every active one with low risk of a view.
    SelectLow(Category),
    /// Fold or unfold a group of a view.
    Fold(&'static str, &'static str),
    /// Undo that these were disabled.
    Enable(Vec<String>),
    Review,
    Decide(ContentDialogResult),
}

#[derive(Default)]
enum Contents {
    #[default]
    Loading,
    Ready(Vec<Reading>),
    Failure(Message),
}

#[derive(Default)]
pub struct CatalogPage {
    contents: Contents,
    selected_ids: HashSet<&'static str>,
    reviewing: bool,
    /// Groups that are not as they start: the first one unfolded and the others folded.
    turned: HashSet<(&'static str, &'static str)>,
}

fn glyph(c: Category) -> &'static str {
    match c {
        Category::Services => "\u{E950}",
        Category::Telemetry => "\u{E9D9}",
        Category::Ai => "\u{E99A}",
    }
}

/// The view of a category.
pub fn page_view(c: Category) -> PageView {
    PageView {
        key: c.key(),
        title: match c {
            Category::Services => "categories.services.title",
            Category::Telemetry => "categories.telemetry.title",
            Category::Ai => "categories.ai.title",
        },
        description: match c {
            Category::Services => "categories.services.description",
            Category::Telemetry => "categories.telemetry.description",
            Category::Ai => "categories.ai.description",
        },
        glyph: glyph(c),
        search: Some("common.searchList"),
        ..Default::default()
    }
}

fn category_of(page_view: &str) -> Option<Category> {
    Category::ALL.into_iter().find(|c| c.key() == page_view)
}

/// What the title of its group does not say.
fn beyond_group(l: &Reading) -> Option<&'static str> {
    const TITLES: [&str; 7] = [
        "status.active",
        "status.allowed",
        "status.stopped",
        "status.disabled",
        "status.taskDisabled",
        "status.blocked",
        "status.noData",
    ];
    (!TITLES.contains(&l.text)).then_some(tr!(l.text))
}

fn can_be_disabled(l: &Reading) -> bool {
    matches!(l.status, Status::Active | Status::Stopped)
}

/// Not even in part: that part may be what could not be disabled.
fn is_enabled(l: &Reading) -> bool {
    can_be_disabled(l) && !["status.partlyDisabled", "status.partlyBlocked"].contains(&l.text)
}

fn count<'a>(readings: impl Iterator<Item = &'a Reading>) -> Counts {
    let mut n = Counts::default();
    for l in readings {
        n.read += 1;
        match (l.status, l.item.risk) {
            (Status::Active, Risk::Low) => n.low += 1,
            (Status::Active, Risk::Medium) => n.medium += 1,
            _ => {}
        }
    }
    n
}

impl CatalogPage {
    /// The active ones few people will miss.
    fn low_risk(&self, c: Category) -> impl Iterator<Item = &Reading> {
        self.readings()
            .iter()
            .filter(move |l| l.item.category == c && l.status == Status::Active && l.item.risk == Risk::Low)
    }

    fn readings(&self) -> &[Reading] {
        match &self.contents {
            Contents::Ready(l) => l,
            _ => &[],
        }
    }

    fn visible(&self, l: &Reading, page_view: &str, e: &Environment) -> bool {
        let q = e.needle();
        let contains_query = |t: &str| t.to_lowercase().contains(&q);
        l.item.category.key() == page_view
            && (q.is_empty()
                || contains_query(tr!(&l.item.text_key("name")))
                || contains_query(tr!(&l.item.text_key("what")))
                || l.technical.iter().any(|(_, v)| contains_query(&words(v))))
    }

    /// `room` leaves a gap where the others have their box.
    fn card(&self, l: &Reading, room: bool, environment: &Environment, cx: &Vc) -> View {
        let id = l.item.id;
        let name = tr!(&l.item.text_key("name"));
        let selected = self.selected_ids.contains(id);
        // Said without opening it: everyone sees them, not only who knows what they are.
        let medium = l.item.risk == Risk::Medium && can_be_disabled(l);
        let status = if medium { tr!("services.mediumStatus", status = tr!(l.text)) } else { tr!(l.text).into() };
        let back = environment.overview.came_back(id);
        let status = if back { format!("{status}. {}", tr!("services.cameBack")) } else { status };
        let shown = match beyond_group(l) {
            _ if back => tr!("services.cameBack"),
            Some(_) => status.as_str(),
            None if medium => tr!("services.mediumRisk"),
            None => "",
        };
        let card = Card {
            mark: if can_be_disabled(l) {
                Mark::Check(
                    CheckBox::new()
                        .is_checked(selected)
                        .is_enabled(!environment.busy)
                        .automation_name(format!("{}, {status}", tr!("common.select", name = name)))
                        .on_is_checked_changed(
                            cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, v == Some(true)))),
                        ),
                )
            } else if room {
                Mark::Room
            } else {
                Mark::Nothing
            },
            name,
            explanation: tr!(&l.item.text_key("what")),
            status: shown,
            action: None,
        };
        let risk = match l.item.risk {
            Risk::Low => tr!("services.riskLow"),
            Risk::Medium => tr!("services.riskMedium"),
        };
        let off = l.status == Status::Disabled;
        let lose = if off { tr!("services.whatYouMiss") } else { tr!("services.whatYouLose") };
        let mut detail = vec![fact(lose, tr!(&l.item.text_key("lose"))), fact(tr!("services.risk"), risk)];
        if back {
            detail.insert(0, fact(tr!("services.cameBack"), tr!("services.cameBackDetail")));
        }
        // Several values of the same kind go under a single title.
        for same in l.technical.chunk_by(|a, b| a.0 == b.0) {
            let values: Vec<String> = same.iter().map(|(_, v)| words(v)).collect();
            detail.push(fact(tr!(same[0].0), values.join("\n")));
        }
        // The button is off until the change is read: undoing twice would do nothing.
        match environment.overview.disabled_here(id) {
            _ if can_be_disabled(l) => {}
            Some(r) => {
                let refs = vec![r.to_string()];
                let press = cx.callback(move |()| msg::<Self>(Action::Enable(refs.clone())));
                detail.push(enable_button(name, environment, press));
            }
            None if l.status == Status::Disabled => {
                detail.push(fact(tr!("services.howToEnable"), tr!("services.disabledElsewhere")));
            }
            None => {}
        }
        // A screen reader may get here without going through the title of the group.
        let expander = card.expander(environment.layout().stacked()).automation_name(format!("{name}, {status}"));
        environment.open_details(expander).content(StackPanel::new().spacing(12.0).children(detail)).into()
    }
}

impl Page for CatalogPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        Category::ALL.map(page_view).into()
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::for_current_user(|_, s| CATALOG.read(s)).and_then(|l| l)))
    }

    /// Already reading: the button stays on so that it does not lose the keyboard.
    fn refresh(&mut self, _: &mut Environment, _: &Cc) -> bool {
        matches!(self.contents, Contents::Loading)
    }

    fn wait_for_data(&mut self) {
        self.contents = Contents::Loading;
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(Ok(l)) => {
                // What can no longer be disabled stops being selected.
                self.selected_ids.retain(|id| l.iter().any(|l| l.item.id == *id && can_be_disabled(l)));
                e.overview.categories =
                    Read::Ready(Category::ALL.map(|c| count(l.iter().filter(|l| l.item.category == c))));
                for c in Category::ALL {
                    let enabled = l.iter().filter(|l| l.item.category == c && is_enabled(l));
                    e.overview.set_enabled(c.key(), enabled.map(|l| l.item.id.to_string()));
                }
                self.contents = Contents::Ready(l);
            }
            Action::Loaded(Err(m)) => {
                e.overview.categories = Read::Failed;
                self.contents = Contents::Failure(m);
            }
            Action::SelectLow(c) => self.select_many(c.key(), e),
            Action::Fold(view, title) => {
                if !self.turned.remove(&(view, title)) {
                    self.turned.insert((view, title));
                }
            }
            Action::Enable(refs) => e.undo(refs, cx),
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(id);
            }
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    let ids = self.selected_ids.iter().map(|id| (*id).into()).collect();
                    e.change(&CATALOG, Mode::Disable, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        let mut buttons = vec![refresh_button(tr!("services.readAgain"), !e.busy, cx.callback(|()| Msg::Refresh))];
        if let Some(c) = category_of(page_view).filter(|c| self.low_risk(*c).next().is_some()) {
            let select = cx.callback(move |()| msg::<Self>(Action::SelectLow(c)));
            buttons.push(button(tr!("services.selectLow"), !e.busy, ButtonStyle::Default, select));
        }
        buttons
    }

    fn clear_selection(&mut self, _: &str) {
        self.selected_ids.clear();
    }

    /// Only those in sight.
    fn select_many(&mut self, page_view: &str, e: &Environment) {
        let Some(c) = category_of(page_view) else { return };
        let ids: Vec<_> = self.low_risk(c).filter(|l| self.visible(l, page_view, e)).map(|l| l.item.id).collect();
        self.selected_ids.extend(ids);
    }

    /// The same in the three views: everything is reviewed together.
    fn selection(&self, page_view: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        let count = self.selected_ids.len();
        if count == 0 || !matches!(self.contents, Contents::Ready(_)) {
            return None;
        }
        let chosen = || self.readings().iter().filter(|l| self.selected_ids.contains(l.item.id));
        let here = |l: &&Reading| l.item.category.key() == page_view;
        let mut parts = Vec::new();
        let elsewhere: Vec<String> = Category::ALL
            .into_iter()
            .filter(|c| c.key() != page_view)
            .map(|c| (c, chosen().filter(|l| l.item.category == c).count()))
            .filter(|(_, n)| *n > 0)
            .map(|(c, n)| with_count(tr!(self::page_view(c).title), n))
            .collect();
        if !elsewhere.is_empty() {
            parts.push(tr!("services.elsewhere", pages = elsewhere.join(", ")));
        }
        let filtered = chosen().filter(here).filter(|l| !self.visible(l, page_view, e));
        parts.extend(hidden_by_search(filtered.count()));
        let review = cx.callback(|()| msg::<Self>(Action::Review));
        let text = with_count(tr!("common.review"), count);
        Some(Selection {
            what: chosen_items(count),
            note: (!parts.is_empty()).then(|| parts.join(" ")),
            actions: vec![button(&text, !e.busy, ButtonStyle::Accent, review)],
        })
    }

    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match &self.contents {
            Contents::Loading => return loading(tr!("services.loading")),
            Contents::Failure(reason) => {
                let text = words(&reason.clone().then(Message::new("services.tryAgain")));
                return failure(tr!("services.notRead"), &text);
            }
            Contents::Ready(_) => {}
        }
        let mut list = Vec::new();
        let room = self.readings().iter().any(|l| can_be_disabled(l) && self.visible(l, page_view, e));
        for (status, title, note) in GROUPS {
            let group: Vec<_> =
                self.readings().iter().filter(|l| l.status == status && self.visible(l, page_view, e)).collect();
            if group.is_empty() {
                continue;
            }
            let note = if note.is_empty() { "" } else { tr!(note) };
            let Some(view) = category_of(page_view).map(Category::key) else { continue };
            let all_open = !e.needle().is_empty() || e.preferences().always_show_details;
            let open = all_open || list.is_empty() != self.turned.contains(&(view, title));
            let fold = cx.callback(move |()| msg::<Self>(Action::Fold(view, title)));
            list.push(keyed(title, folding_header(&with_count(tr!(title), group.len()), note, open, fold)));
            if !open {
                continue;
            }
            list.extend(group.into_iter().map(|l| keyed(l.item.id, e.enlarged(|| self.card(l, room, e, cx)))));
        }
        if list.is_empty() {
            return if e.needle().is_empty() { message(tr!("services.none")) } else { no_match(cx) };
        }
        list
    }

    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if !self.reviewing {
            return None;
        }
        let mut body = vec![permission(tr!("services.reviewIntro"))];
        body.extend(self.readings().iter().filter(|l| self.selected_ids.contains(l.item.id)).map(|l| {
            let after = match l.item.mechanism {
                Mechanism::Settings { .. } => tr!("status.blocked"),
                _ => tr!("status.disabled"),
            };
            let mut change = tr!(
                "services.reviewItem",
                now = tr!(l.text).to_lowercase(),
                after = after.to_lowercase(),
                lose = tr!(&l.item.text_key("lose")),
            );
            if l.item.risk == Risk::Medium {
                change = format!("{change} {}", tr!("services.mediumReview"));
            }
            fact(tr!(&l.item.text_key("name")), change)
        }));
        let button = tr!("services.disableButton", count = self.selected_ids.len());
        Some(dialog::<Self>(tr!("services.reviewTitle"), &button, true, body, Action::Decide, cx))
    }
}
