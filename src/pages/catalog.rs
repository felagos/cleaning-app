//! Catalog page: services, telemetry and AI features. The three views share the selection, so
//! everything can be reviewed together.

use super::{Cc, Page, PageView, Review, dialog, hidden_by_search, msg};
use crate::machine::{self, CATALOG};
use crate::request::{Counts, Environment};
use crate::ui::{
    Card, Control, Vc, button, enable_button, fact, failure, group_title, message, mode_selector, paragraph, scale,
    small, with_count,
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
    ClearSelection,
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
        ..Default::default()
    }
}

fn category_of(page_view: &str) -> Option<Category> {
    Category::ALL.into_iter().find(|c| c.key() == page_view)
}

fn can_be_disabled(l: &Reading) -> bool {
    matches!(l.status, Status::Active | Status::Stopped)
}

fn shown_in_mode(l: &Reading, e: &Environment) -> bool {
    e.advanced || l.item.risk == Risk::Low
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
            && shown_in_mode(l, e)
            && (q.is_empty()
                || contains_query(tr!(&l.item.text_key("name")))
                || contains_query(tr!(&l.item.text_key("what")))
                || (e.advanced && l.technical.iter().any(|(_, v)| contains_query(&words(v)))))
    }

    fn card(&self, l: &Reading, environment: &Environment, cx: &Vc) -> View {
        let id = l.item.id;
        let name = tr!(&l.item.text_key("name"));
        let selected = self.selected_ids.contains(id);
        let card = Card {
            check: can_be_disabled(l).then(|| {
                CheckBox::new()
                    .is_checked(selected)
                    .is_enabled(!environment.busy)
                    .automation_name(format!("{}, {}", tr!("common.select", name = name), tr!(l.text)))
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, v == Some(true)))),
                    )
            }),
            name,
            explanation: tr!(&l.item.text_key("what")),
            status: tr!(l.text),
        };
        let risk = match l.item.risk {
            Risk::Low => tr!("services.riskLow"),
            Risk::Medium => tr!("services.riskMedium"),
        };
        let mut detail =
            vec![fact(tr!("services.whatYouLose"), tr!(&l.item.text_key("lose"))), fact(tr!("services.risk"), risk)];
        if environment.advanced {
            detail.extend(l.technical.iter().map(|(t, v)| fact(tr!(t), words(v))));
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
                detail.push(fact(tr!("common.enable"), tr!("services.disabledElsewhere")));
            }
            None => {}
        }
        let expander = card.expander(environment.layout().stacked());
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

    fn wait_for_data(&mut self) {
        self.contents = Contents::Loading;
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(Ok(l)) => {
                // What can no longer be disabled stops being selected.
                self.selected_ids.retain(|id| l.iter().any(|l| l.item.id == *id && can_be_disabled(l)));
                e.overview.categories = Some(Category::ALL.map(|c| count(l.iter().filter(|l| l.item.category == c))));
                self.contents = Contents::Ready(l);
            }
            Action::Loaded(Err(m)) => {
                e.overview.categories = None;
                self.contents = Contents::Failure(m);
            }
            Action::SelectLow(c) => {
                let ids: Vec<_> = self.low_risk(c).map(|l| l.item.id).collect();
                self.selected_ids.extend(ids);
            }
            Action::ClearSelection => self.selected_ids.clear(),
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
        let is_ready = matches!(self.contents, Contents::Ready(_));
        let can_read = !e.busy && !matches!(self.contents, Contents::Loading);
        let total = self.selected_ids.len();
        let mut buttons = vec![
            mode_selector(e.advanced, cx),
            button(tr!("services.readAgain"), can_read, ButtonStyle::Default, cx.callback(|()| Msg::Refresh)),
        ];
        if total > 0 {
            let clear = cx.callback(|()| msg::<Self>(Action::ClearSelection));
            buttons.push(button(tr!("cleanup.clearSelection"), !e.busy, ButtonStyle::Default, clear));
        } else if let Some(c) = category_of(page_view).filter(|c| self.low_risk(*c).next().is_some()) {
            let select = cx.callback(move |()| msg::<Self>(Action::SelectLow(c)));
            buttons.push(button(tr!("services.selectLow"), !e.busy, ButtonStyle::Default, select));
        }
        buttons.push(button(
            &with_count(tr!("common.review"), total),
            is_ready && !e.busy && total > 0,
            ButtonStyle::Accent,
            cx.callback(|()| msg::<Self>(Action::Review)),
        ));
        buttons
    }

    /// Where the chosen items that are out of sight are.
    fn notice(&self, page_view: &str, e: &Environment) -> Option<String> {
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
        let hidden = chosen().filter(here).filter(|l| !shown_in_mode(l, e)).count();
        if hidden > 0 {
            parts.push(tr!("services.hidden", count = hidden));
        }
        let filtered = chosen().filter(here).filter(|l| shown_in_mode(l, e) && !self.visible(l, page_view, e));
        parts.extend(hidden_by_search(filtered.count()));
        (!parts.is_empty()).then(|| parts.join(" "))
    }

    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match &self.contents {
            Contents::Loading => {
                return vec![keyed(
                    "loading",
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .margin(Thickness::xy(0.0, 24.0))
                        .children((
                            ProgressRing::new()
                                .width(32.0 * scale())
                                .height(32.0 * scale())
                                .automation_name(tr!("services.loading")),
                            paragraph(tr!("services.loading")),
                        )),
                )];
            }
            Contents::Failure(reason) => {
                let text = words(&reason.clone().then(Message::new("services.tryAgain")));
                return failure(tr!("services.notRead"), &text);
            }
            Contents::Ready(_) => {}
        }
        let mut list = Vec::new();
        for (status, title, note) in GROUPS {
            let group: Vec<_> =
                self.readings().iter().filter(|l| l.status == status && self.visible(l, page_view, e)).collect();
            if group.is_empty() {
                continue;
            }
            let mut header: Vec<View> = vec![group_title(with_count(tr!(title), group.len())).into()];
            if !note.is_empty() {
                header.push(small(tr!(note)).into());
            }
            list.push(keyed(title, StackPanel::new().margin(Thickness::new(0.0, 20.0, 0.0, 4.0)).children(header)));
            list.extend(group.into_iter().map(|l| keyed(l.item.id, e.enlarged(|| self.card(l, e, cx)))));
        }
        if list.is_empty() {
            let text = match (e.needle().is_empty(), e.advanced) {
                (false, false) => "services.noMatchSimple",
                (false, true) => "common.noMatch",
                (true, false) => "services.noneLow",
                (true, true) => "services.none",
            };
            return message(tr!(text));
        }
        list
    }

    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if !self.reviewing {
            return None;
        }
        let mut body = vec![paragraph(tr!("services.reviewIntro")).into()];
        body.extend(self.readings().iter().filter(|l| self.selected_ids.contains(l.item.id)).map(|l| {
            let after = match l.item.mechanism {
                Mechanism::Settings { .. } => tr!("status.blocked"),
                _ => tr!("status.disabled"),
            };
            let change = tr!(
                "services.reviewItem",
                now = tr!(l.text).to_lowercase(),
                after = after.to_lowercase(),
                lose = tr!(&l.item.text_key("lose")),
            );
            fact(tr!(&l.item.text_key("name")), change)
        }));
        let button = tr!("services.disableButton", count = self.selected_ids.len());
        Some(dialog::<Self>(tr!("services.reviewTitle"), &button, true, body, Action::Decide, cx))
    }
}
