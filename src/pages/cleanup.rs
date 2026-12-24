//! Cleanup pages: analyze, choose, review and delete.

use super::{CLEANUP, Cc, Page, PageView, Review, dialog, msg};
use crate::machine::{self, WindowsCleaner};
use crate::request::{Environment, Notice};
use crate::ui::{
    self, Card, Control, Severity, Vc, button, fact, message, mode_selector, paragraph, small, with_count,
};
use cleaner_core::cleanup::{self, Balance, CleanupRequest, Finding, Piece, Section, Target};
use cleaner_core::engine::new_operation;
use cleaner_core::ports::{Cleaner as _, Failure};
use cleaner_i18n::{message as words, size, tr};
use std::collections::{HashMap, HashSet};
use windows_reactor::*;

/// Rows shown when opening a category. The largest go first.
const ROWS: usize = 100;

pub enum Action {
    Analyze,
    Cancel,
    Analyzed(Vec<Finding>),
    Open(&'static str, bool),
    SelectZone(&'static str, bool),
    Select(&'static str, usize, bool),
    SelectRegenerable(Section),
    Remove(Section),
    Review(Section),
    Decide(ContentDialogResult),
    Finished(Notice, Vec<Finding>),
}

#[derive(Default)]
enum Phase {
    #[default]
    NotAnalyzed,
    Analyzing,
    Ready,
}

#[derive(Default)]
pub struct CleanupPage {
    phase: Phase,
    task: Option<ComponentTask>,
    findings: Vec<Finding>,
    /// Positions chosen inside each zone.
    selected_by_zone: HashMap<&'static str, HashSet<usize>>,
    expanded: HashSet<&'static str>,
    reviewing: Option<Section>,
}

/// Name of a piece. Those that are not files have it in the translations.
fn name_of(p: &Piece) -> &str {
    match p.target {
        Target::WholeZone => tr!("cleanup.wholeZone"),
        Target::RegKey(_) => tr!(&p.name),
        _ => &p.name,
    }
}

fn describe_balance(b: Balance) -> String {
    let mut t = if b.bytes > 0 {
        tr!("cleanup.freed", count = b.deleted, size = size(b.bytes))
    } else {
        tr!("cleanup.deleted", count = b.deleted)
    };
    if b.skipped > 0 {
        t.push(' ');
        t.push_str(&tr!("cleanup.skipped", count = b.skipped));
    }
    t
}

/// Deletes the user's files in this process and asks the elevated one for the system's.
fn clean(own_pieces: &[Piece], requests: &[CleanupRequest]) -> Notice {
    let mut total = Balance::default();
    let mut problem = None;
    // Permission first, so as not to ask for it by surprise after a long deletion.
    if !requests.is_empty() {
        match machine::request_cleanup(&new_operation(), requests) {
            Ok(b) => total.add_up(b),
            Err(Failure::Rejected) => {
                problem = Some(tr!("cleanup.systemUntouched").to_string());
            }
            Err(Failure::Other(m)) => problem = Some(words(&m)),
        }
    }
    total.add_up(WindowsCleaner::for_this_machine().delete(own_pieces));
    let (severity, title) = match (&problem, total.skipped) {
        (Some(_), _) if total.deleted == 0 => (Severity::Information, tr!("cleanup.nothingDeleted")),
        (Some(_), _) => (Severity::Warning, tr!("cleanup.incomplete")),
        (None, 0) => (Severity::Success, tr!("cleanup.finished")),
        (None, _) if total.deleted == 0 => (Severity::Warning, tr!("cleanup.couldNotDelete")),
        (None, _) => (Severity::Success, tr!("cleanup.finished")),
    };
    let mut message = describe_balance(total);
    if let Some(p) = problem {
        message = format!("{p} {message}");
    }
    Notice { severity, title, message }
}

const VIEWS: [(Section, &str); 2] = [(Section::Files, "files"), (Section::Traces, "traces")];

fn section_of(page_view: &str) -> Section {
    VIEWS.iter().find(|(_, key)| *key == page_view).map_or(Section::Files, |(a, _)| *a)
}

fn analyze(cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<Finding> {
    cleanup::analyze(&WindowsCleaner::for_this_machine(), cancelled)
}

impl CleanupPage {
    fn clear_findings(&mut self) {
        self.findings.clear();
        self.selected_by_zone.clear();
    }

    fn receive(&mut self, findings: Vec<Finding>) {
        self.clear_findings();
        self.findings = findings;
        self.task = None;
        self.phase = Phase::Ready;
    }

    fn select_zone(&mut self, zone: &'static str, on: bool) {
        let total = self.findings.iter().find(|h| h.zone.id == zone).map_or(0, |h| h.pieces.len());
        if on {
            self.selected_by_zone.insert(zone, (0..total).collect());
        } else {
            self.selected_by_zone.remove(zone);
        }
    }

    fn is_selected(&self, zone: &str, i: usize) -> bool {
        self.selected_by_zone.get(zone).is_some_and(|m| m.contains(&i))
    }

    /// What was chosen in a section, zone by zone.
    fn selected_pieces(&self, section: Section) -> Vec<(&Finding, Vec<&Piece>)> {
        self.findings
            .iter()
            .filter(|h| h.zone.section == section)
            .map(|h| {
                let p = h.pieces.iter().enumerate().filter(|(i, _)| self.is_selected(h.zone.id, *i)).map(|(_, p)| p);
                (h, p.collect::<Vec<_>>())
            })
            .filter(|(_, p)| !p.is_empty())
            .collect()
    }

    /// Zones shown. Whatever is chosen is always visible, even if the simple mode would hide it.
    fn visible_zones(&self, section: Section, advanced: bool, query: &str) -> Vec<&Finding> {
        let q = query.trim().to_lowercase();
        let mut v: Vec<_> = self
            .findings
            .iter()
            .filter(|h| {
                let z = h.zone;
                z.section == section
                    && (advanced || !z.advanced || self.selected_by_zone.get(z.id).is_some_and(|m| !m.is_empty()))
                    && (q.is_empty()
                        || tr!(&z.text_key("name")).to_lowercase().contains(&q)
                        || tr!(&z.text_key("what")).to_lowercase().contains(&q)
                        || h.pieces.iter().any(|p| name_of(p).to_lowercase().contains(&q)))
            })
            .collect();
        v.sort_by_key(|h| std::cmp::Reverse(h.bytes()));
        v
    }

    fn card(&self, h: &Finding, e: &Environment, cx: &Vc) -> View {
        let (z, id) = (h.zone, h.zone.id);
        let selected_pieces = self.selected_by_zone.get(id).map_or(0, HashSet::len);
        let mark = match selected_pieces {
            0 => Some(false),
            n if n == h.pieces.len() => Some(true),
            _ => None,
        };
        let unknown = h.pieces.iter().any(|p| p.target == Target::WholeZone);
        let measure = if unknown {
            tr!("cleanup.unknownSize").to_string()
        } else if z.section == Section::Traces {
            tr!("common.items", count = h.pieces.iter().map(|p| p.items).sum::<u64>())
        } else {
            size(h.bytes())
        };
        let name = tr!(&z.text_key("name"));
        let card = Card {
            check: CheckBox::new()
                .is_checked(mark)
                .is_enabled(!e.busy)
                .automation_name(format!("{}, {measure}", tr!("common.select", name = name)))
                // With a part chosen, clicking completes the selection.
                .on_click(cx.callback(move |()| msg::<Self>(Action::SelectZone(id, mark != Some(true))))),
            name,
            explanation: tr!(&z.text_key("what")),
            status: &measure,
        };
        let listed = self.expanded.contains(id);
        let mut detail = vec![keyed("consequence", fact(tr!("cleanup.whatHappens"), tr!(&z.text_key("consequence"))))];
        if z.system {
            detail.push(keyed("permission", fact(tr!("cleanup.permissionTitle"), tr!("common.permission"))));
        }
        // With the details always open, the list is asked for apart: it may be very long.
        let always_open = e.preferences().always_show_details;
        if always_open {
            let text = if listed { tr!("cleanup.hideList") } else { tr!("cleanup.chooseOne") };
            let toggle = Button::new()
                .automation_name(format!("{text}, {name}"))
                .on_click(cx.callback(move |()| msg::<Self>(Action::Open(id, !listed))))
                .content(paragraph(text));
            detail.push(keyed("toggle", toggle));
        }
        // Rows are only created for what is open: there may be thousands of files.
        if listed {
            detail.extend(self.rows(h, !always_open, e, cx));
        }
        let expander = card.expander(e.layout().stacked());
        let expander = if always_open {
            expander.is_expanded(true)
        } else {
            expander
                .is_expanded(listed)
                .on_is_expanded_changed(cx.callback(move |on: bool| msg::<Self>(Action::Open(id, on))))
        };
        expander.content(StackPanel::new().spacing(12.0).keyed_children(detail)).into()
    }

    fn rows(&self, h: &Finding, titled: bool, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let id = h.zone.id;
        let q = e.needle();
        // The search filters the files if any matches; if only the category does, they are all shown.
        let matching: Vec<_> = h
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| q.is_empty() || name_of(p).to_lowercase().contains(&q))
            .collect();
        let pieces = if matching.is_empty() { h.pieces.iter().enumerate().collect() } else { matching };
        let mut rows = Vec::new();
        if titled {
            rows.push(keyed("title", paragraph(tr!("cleanup.chooseOne")).font_weight(FontWeight::SEMI_BOLD)));
        }
        rows.extend(pieces.iter().take(ROWS).map(|&(i, p)| {
            let measure = match (&p.target, h.zone.section) {
                (Target::WholeZone, _) => String::new(),
                (_, Section::Traces) if p.bytes == 0 => tr!("common.items", count = p.items),
                _ => size(p.bytes),
            };
            let name = name_of(p);
            let row = Card {
                check: CheckBox::new()
                    .is_checked(self.is_selected(id, i))
                    .is_enabled(!e.busy)
                    .automation_name(format!("{}, {measure}", tr!("common.select", name = name)))
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, i, v == Some(true)))),
                    ),
                name,
                explanation: &p.location,
                status: &measure,
            };
            keyed(format!("piece-{i}"), row.view(e.layout().stacked()))
        }));
        if pieces.len() > ROWS {
            rows.push(keyed("rest", small(tr!("cleanup.onlyLargest", shown = ROWS, total = pieces.len()))));
        }
        rows
    }
}

impl Page for CleanupPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        let page_view = |(section, key)| {
            let (title, glyph, description) = match section {
                Section::Files => ("files.title", "\u{E8B7}", "files.description"),
                Section::Traces => ("traces.title", "\u{E890}", "traces.description"),
            };
            PageView { key, title, description, glyph, group: Some(&CLEANUP), at_the_end: false }
        };
        VIEWS.map(page_view).into()
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Analyze => {
                self.clear_findings();
                self.phase = Phase::Analyzing;
                e.notice = None;
                self.task = Some(cx.spawn_background(|info_file| {
                    msg::<Self>(Action::Analyzed(analyze(&|| info_file.is_cancelled())))
                }));
            }
            Action::Cancel => {
                if let Some(t) = self.task.take() {
                    t.cancel();
                }
                self.phase = Phase::NotAnalyzed;
            }
            Action::Analyzed(h) => {
                let bytes = h.iter().map(Finding::bytes).sum();
                e.announcement = Some(tr!("cleanup.analyzed", size = size(bytes)));
                self.receive(h);
            }
            Action::Open(zone, on) => {
                if on {
                    self.expanded.insert(zone);
                } else {
                    self.expanded.remove(zone);
                }
            }
            Action::SelectZone(zone, on) => self.select_zone(zone, on),
            Action::Select(zone, i, on) => {
                let m = self.selected_by_zone.entry(zone).or_default();
                if on {
                    m.insert(i);
                } else {
                    m.remove(&i);
                }
            }
            Action::SelectRegenerable(section) => {
                let zones: Vec<_> = self
                    .findings
                    .iter()
                    .filter(|h| h.zone.section == section && h.zone.regenerates && !h.zone.advanced)
                    .map(|h| h.zone.id)
                    .collect();
                for z in zones {
                    self.select_zone(z, true);
                }
            }
            Action::Remove(section) => {
                self.selected_by_zone.retain(|z, _| cleanup::find(z).is_some_and(|z| z.section != section));
            }
            Action::Review(section) => self.reviewing = Some(section),
            Action::Decide(result) => {
                let Some(section) = self.reviewing.take() else { return };
                if result != ContentDialogResult::Primary || e.busy {
                    return;
                }
                let (mut own_pieces, mut requests) = (Vec::new(), Vec::new());
                for (h, selected_pieces) in self.selected_pieces(section) {
                    if !h.zone.system {
                        own_pieces.extend(selected_pieces.into_iter().cloned());
                        continue;
                    }
                    let whole = selected_pieces.len() == h.pieces.len()
                        || selected_pieces.iter().any(|p| p.target == Target::WholeZone);
                    let paths = selected_pieces.iter().filter_map(|p| match &p.target {
                        Target::FilePath(r) => Some(r.clone()),
                        _ => None,
                    });
                    requests.push(CleanupRequest { zone: h.zone.id.into(), paths: (!whole).then(|| paths.collect()) });
                }
                if own_pieces.is_empty() && requests.is_empty() {
                    return;
                }
                e.start_working();
                let _ = cx.spawn_background(move |_| {
                    let notice = clean(&own_pieces, &requests);
                    msg::<Self>(Action::Finished(notice, analyze(&|| false)))
                });
            }
            Action::Finished(notice, h) => {
                self.receive(h);
                e.busy = false;
                e.show(notice);
            }
        }
    }

    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        let section = section_of(page_view);
        let mode = mode_selector(e.advanced, cx);
        let action = |text: &str, enabled, style, action: fn(Section) -> Action| {
            button(text, enabled, style, cx.callback(move |()| msg::<Self>(action(section))))
        };
        if matches!(self.phase, Phase::Analyzing) {
            return vec![mode, action(tr!("common.cancel"), true, ButtonStyle::Default, |_| Action::Cancel)];
        }
        if !matches!(self.phase, Phase::Ready) {
            return vec![mode, action(tr!("cleanup.analyze"), !e.busy, ButtonStyle::Accent, |_| Action::Analyze)];
        }
        let selected_pieces = self.selected_pieces(section);
        let mut buttons =
            vec![mode, action(tr!("cleanup.analyzeAgain"), !e.busy, ButtonStyle::Default, |_| Action::Analyze)];
        if !selected_pieces.is_empty() {
            buttons.push(action(tr!("cleanup.clearSelection"), !e.busy, ButtonStyle::Default, Action::Remove));
        } else if self.visible_zones(section, e.advanced, "").iter().any(|h| h.zone.regenerates && !h.zone.advanced) {
            let text = tr!("cleanup.selectRegenerable");
            buttons.push(action(text, !e.busy, ButtonStyle::Default, Action::SelectRegenerable));
        }
        let bytes: u64 = selected_pieces.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let text = if bytes > 0 {
            format!("{} ({})", tr!("common.review"), size(bytes))
        } else {
            with_count(tr!("common.review"), selected_pieces.iter().map(|(_, p)| p.len()).sum())
        };
        buttons.push(action(&text, !e.busy && !selected_pieces.is_empty(), ButtonStyle::Accent, Action::Review));
        buttons
    }

    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match self.phase {
            Phase::NotAnalyzed => {
                return message(tr!("cleanup.start"));
            }
            Phase::Analyzing => {
                return vec![keyed(
                    "analyzing",
                    StackPanel::new().spacing(12.0).margin(Thickness::xy(0.0, 24.0)).children((
                        paragraph(tr!("cleanup.measuring")),
                        ProgressBar::new().is_indeterminate(true).automation_name(tr!("cleanup.analyzing")),
                    )),
                )];
            }
            Phase::Ready => {}
        }
        let zones = self.visible_zones(section_of(page_view), e.advanced, &e.query);
        if zones.is_empty() {
            return message(if e.needle().is_empty() { tr!("cleanup.none") } else { tr!("common.noMatch") });
        }
        zones.into_iter().map(|h| keyed(h.zone.id, e.enlarged(|| self.card(h, e, cx)))).collect()
    }

    fn review(&self, cx: &Vc) -> Option<Review> {
        let section = self.reviewing?;
        let selected_pieces = self.selected_pieces(section);
        let bytes: u64 = selected_pieces.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let mut body: Vec<View> =
            vec![ui::notice(Severity::Warning, tr!("cleanup.noUndo"), tr!("cleanup.noUndoDetail"), None).into()];
        if selected_pieces.iter().any(|(h, _)| h.zone.system) {
            body.push(paragraph(tr!("cleanup.systemPermission")).into());
        }
        body.extend(selected_pieces.iter().map(|(h, p)| {
            let weight: u64 = p.iter().map(|p| p.bytes).sum();
            let name = tr!(&h.zone.text_key("name"));
            let mut title = if p.len() < h.pieces.len() {
                tr!("cleanup.partOf", name = name, chosen = p.len(), total = h.pieces.len())
            } else {
                name.to_string()
            };
            if p.iter().any(|p| p.target == Target::WholeZone) {
                title.push_str(&format!(" ({})", tr!("cleanup.unknownSize").to_lowercase()));
            } else if weight > 0 {
                title.push_str(&format!(" ({})", size(weight)));
            }
            fact(&title, tr!(&h.zone.text_key("consequence")))
        }));
        let button =
            if bytes > 0 { tr!("cleanup.deleteSize", size = size(bytes)) } else { tr!("cleanup.delete").to_string() };
        Some(dialog::<Self>(tr!("cleanup.reviewTitle"), &button, body, Action::Decide, cx))
    }
}
