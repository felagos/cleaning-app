//! Cleanup pages: analyze, choose, review and delete.

use super::{CLEANUP, Cc, Page, PageView, Review, choice_dialog, dialog, hidden_by_search, msg, room_in_dialog};
use crate::machine::{self, WindowsApps, WindowsCleaner};
use crate::request::{Environment, Files, Notice, Stop, Work};
use crate::ui::{
    self, Card, Control, Mark, Severity, Vc, button, fact, message, mode_selector, paragraph, small, with_count,
};
use cleaner_core::cleanup::{
    self, App, Balance, Chosen, CleanupRequest, Finding, Moment, Piece, Progress, Section, Stage, Target,
};
use cleaner_core::engine::new_operation;
use cleaner_core::ports::{Apps as _, Failure};
use cleaner_i18n::{message as words, size, tr};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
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
    /// Look at how the deletion is going.
    Look,
    /// Leave what is not deleted yet.
    Stop,
    /// The question about the browsers can be answered.
    Ready,
    /// Mark to close by force the browsers that did not close.
    Force(bool),
    /// What to do with the open browsers: close them, leave them out or stop.
    Answer(ContentDialogResult),
    /// They were asked to close. These are still open.
    Closed(Job, Vec<App>),
}

/// What was accepted to be deleted.
pub struct Job {
    section: Section,
    own: Vec<Chosen>,
    requests: Vec<CleanupRequest>,
}

/// A job that waits for the user to decide about the browsers that are open.
struct Waiting {
    job: Job,
    open: Vec<App>,
    /// They were already asked to close and did not.
    stuck: bool,
    force: bool,
    /// Until it ends, only "Cancel" can be used. A dialog gives the keyboard to the first control it finds,
    /// and pressing Enter without reading must not close a browser.
    ready: Option<ComponentTimer>,
}

impl Waiting {
    fn new(job: Job, open: Vec<App>, stuck: bool, cx: &Cc) -> Self {
        let ready = cx.set_timeout(Duration::from_millis(400), msg::<CleanupPage>(Action::Ready));
        Self { job, open, stuck, force: false, ready: Some(ready) }
    }
}

/// A deletion in progress.
struct Deletion {
    section: Section,
    progress: Arc<Progress>,
    /// The last stage that was announced.
    stage: Stage,
    /// Each one asks for the next: the deletion does not depend on them.
    timer: ComponentTimer,
}

/// The time between looks: the bar moves smoothly and drawing costs nothing next to deleting.
fn look_again(cx: &Cc) -> ComponentTimer {
    cx.set_timeout(Duration::from_millis(100), msg::<CleanupPage>(Action::Look))
}

/// How a deletion is going, in words.
fn describe(section: Section, now: &Moment, stopping: bool) -> Work {
    let title = match (now.stage, section) {
        (Stage::Checking, _) => tr!("cleanup.checking"),
        _ if stopping => tr!("cleanup.stopping"),
        (_, Section::Files) => tr!("files.deleting"),
        (_, Section::Traces) => tr!("traces.deleting"),
    };
    let started = now.stage == Stage::Own && now.total > 0;
    let detail = match now.stage {
        Stage::System => tr!("cleanup.systemDetail").to_string(),
        Stage::Checking => tr!("cleanup.checkingDetail").to_string(),
        Stage::Own if !started => String::new(),
        Stage::Own => {
            let mut parts = vec![tr!("cleanup.progress", done = now.done, count = now.total)];
            parts.extend((now.freed > 0).then(|| tr!("cleanup.freedSoFar", size = size(now.freed))));
            parts.extend(now.zone.map(|z| tr!("cleanup.now", name = tr!(&z.text_key("name")))));
            parts.join(" ")
        }
    };
    Work {
        title: title.into(),
        detail,
        share: started.then(|| now.done as f64 / now.total as f64),
        // The elevated process cannot be stopped from here.
        stop: started.then_some(Stop { action: || msg::<CleanupPage>(Action::Stop), asked: stopping }),
    }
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
    waiting: Option<Waiting>,
    deletion: Option<Deletion>,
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

/// "Brave, Firefox and Microsoft Edge".
fn names(list: &[App]) -> String {
    let all: Vec<&str> = list.iter().map(|b| b.name()).collect();
    match all.split_last() {
        Some((last, first)) if !first.is_empty() => tr!("apps.listLast", first = first.join(", "), last = last),
        _ => all.concat(),
    }
}

/// Deletes the user's files in this process and asks the elevated one for the system's. `left_out` are
/// the browsers the user chose to skip.
fn clean(job: &Job, mut left_out: Vec<App>, progress: &Progress) -> Notice {
    let requests = &job.requests;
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
    // One may have been opened again after asking.
    let (own, reopened) = cleanup::clean(&job.own, &WindowsCleaner::for_this_machine(), &WindowsApps, progress);
    total.add_up(own);
    left_out.extend(reopened);
    let now = progress.now();
    let stopped = progress.is_stopped() && now.done < now.total;
    let (severity, title) = match (&problem, total.skipped) {
        _ if stopped => (Severity::Information, tr!("cleanup.stopped")),
        (None, 0) if total.deleted == 0 && !left_out.is_empty() => {
            (Severity::Information, tr!("cleanup.nothingDeleted"))
        }
        (Some(_), _) if total.deleted == 0 => (Severity::Information, tr!("cleanup.nothingDeleted")),
        (Some(_), _) => (Severity::Warning, tr!("cleanup.incomplete")),
        (None, 0) => (Severity::Success, tr!("cleanup.finished")),
        (None, _) if total.deleted == 0 => (Severity::Warning, tr!("cleanup.couldNotDelete")),
        (None, _) => (Severity::Success, tr!("cleanup.finished")),
    };
    let mut message = describe_balance(total);
    if stopped {
        message = format!("{message} {}", tr!("cleanup.stoppedDetail"));
    }
    if let Some(p) = problem {
        message = format!("{p} {message}");
    }
    if !left_out.is_empty() {
        message.push(' ');
        message.push_str(&tr!("apps.omitted", count = left_out.len(), names = names(&left_out)));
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

    /// Bytes of the files on offer in this mode.
    fn total(&self, advanced: bool) -> u64 {
        self.visible_zones(Section::Files, advanced, "").iter().map(|h| h.bytes()).sum()
    }

    fn receive(&mut self, findings: Vec<Finding>, e: &mut Environment) {
        self.clear_findings();
        self.findings = findings;
        self.task = None;
        self.phase = Phase::Ready;
        e.overview.files = Files::Ready([false, true].map(|m| self.total(m)));
    }

    fn run(&mut self, job: Job, left_out: Vec<App>, e: &mut Environment, cx: &Cc) {
        let progress = Arc::new(Progress::default());
        let stage = if job.requests.is_empty() { Stage::Own } else { Stage::System };
        progress.enter(stage);
        e.busy = true;
        e.notice = None;
        e.working = describe(job.section, &progress.now(), false);
        e.announcement = Some(format!("{}. {}", e.working.title, e.working.detail));
        self.deletion =
            Some(Deletion { section: job.section, progress: progress.clone(), stage, timer: look_again(cx) });
        let _ = cx.spawn_background(move |_| {
            let notice = clean(&job, left_out, &progress);
            progress.enter(Stage::Checking);
            msg::<Self>(Action::Finished(notice, analyze(&|| false)))
        });
    }

    /// Updates what the notice says.
    fn look(&mut self, e: &mut Environment) {
        let Some(d) = &mut self.deletion else { return };
        let now = d.progress.now();
        e.working = describe(d.section, &now, d.progress.is_stopped());
        // Only each stage: saying every advance would not let anything else be heard.
        if now.stage != d.stage {
            d.stage = now.stage;
            e.announcement = Some(e.working.title.clone());
        }
    }

    fn close_browsers(job: Job, open: Vec<App>, force: bool, e: &mut Environment, cx: &Cc) {
        e.start("apps.closing", "apps.closingDetail");
        let _ = cx.spawn_background(move |_| {
            // All at once: each one may take several seconds.
            std::thread::scope(|s| {
                for b in &open {
                    s.spawn(|| WindowsApps.close(*b, force));
                }
            });
            msg::<Self>(Action::Closed(job, WindowsApps.open(&open)))
        });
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
        } else if z.section == Section::Traces && z.app.is_some() {
            tr!("apps.profiles", count = h.pieces.len())
        } else if z.section == Section::Traces {
            tr!("common.items", count = h.pieces.iter().map(|p| p.items).sum::<u64>())
        } else {
            size(h.bytes())
        };
        let name = tr!(&z.text_key("name"));
        let card = Card {
            mark: Mark::Check(
                CheckBox::new()
                    .is_checked(mark)
                    .is_enabled(!e.busy)
                    .automation_name(format!("{}, {measure}", tr!("common.select", name = name)))
                    // With a part chosen, clicking completes the selection.
                    .on_click(cx.callback(move |()| msg::<Self>(Action::SelectZone(id, mark != Some(true))))),
            ),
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

    fn ask_about_browsers(&self, w: &Waiting, e: &Environment, cx: &Vc) -> Review {
        let (n, names) = (w.open.len(), names(&w.open));
        if !w.stuck {
            let title = tr!("apps.open", count = n);
            let body = vec![
                paragraph(tr!("apps.openDetail", count = n, names = names)).into(),
                paragraph(tr!("apps.skipDetail", count = n)).into(),
            ];
            let answers = [tr!("apps.closeAndContinue"), &tr!("apps.skip", count = n)];
            return choice_dialog::<Self>(&title, answers, body, w.ready.is_none(), Action::Answer, e, cx);
        }
        let force = ui::enlarged(Some(room_in_dialog(e)), || {
            CheckBox::new()
                .is_checked(w.force)
                .is_enabled(w.ready.is_none())
                .automation_name(tr!("apps.force"))
                .on_is_checked_changed(cx.callback(|v: Option<bool>| msg::<Self>(Action::Force(v == Some(true)))))
                .content(paragraph(tr!("apps.force")))
                .into()
        });
        let body = vec![paragraph(tr!("apps.stuckDetail")).into(), force];
        let skip = match w.open.as_slice() {
            [one] => tr!("apps.skipOne", name = one.name()),
            _ => tr!("apps.skip", count = n),
        };
        let title = tr!("apps.stuck", count = n, names = names);
        choice_dialog::<Self>(&title, [tr!("apps.retry"), &skip], body, w.ready.is_none(), Action::Answer, e, cx)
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
                // Firefox does not say how much it has while it is open.
                (Target::BrowserHistory { .. }, _) if p.bytes == 0 && p.items == 0 => String::new(),
                (_, Section::Traces) if p.bytes == 0 => tr!("common.items", count = p.items),
                _ => size(p.bytes),
            };
            let name = name_of(p);
            let row = Card {
                mark: Mark::Check(
                    CheckBox::new()
                        .is_checked(self.is_selected(id, i))
                        .is_enabled(!e.busy)
                        .automation_name(format!("{}, {measure}", tr!("common.select", name = name)))
                        .on_is_checked_changed(
                            cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, i, v == Some(true)))),
                        ),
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
            PageView { key, title, description, glyph, group: Some(&CLEANUP), ..Default::default() }
        };
        VIEWS.map(page_view).into()
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Analyze => {
                self.clear_findings();
                self.phase = Phase::Analyzing;
                e.notice = None;
                e.overview.files = Files::Analyzing;
                self.task = Some(cx.spawn_background(|info_file| {
                    msg::<Self>(Action::Analyzed(analyze(&|| info_file.is_cancelled())))
                }));
            }
            Action::Cancel => {
                if let Some(t) = self.task.take() {
                    t.cancel();
                }
                self.phase = Phase::NotAnalyzed;
                e.overview.files = Files::NotAnalyzed;
            }
            Action::Analyzed(h) => {
                self.receive(h, e);
                e.announcement = Some(tr!("cleanup.analyzed", size = size(self.total(e.advanced))));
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
                let mut job = Job { section, own: Vec::new(), requests: Vec::new() };
                for (h, selected_pieces) in self.selected_pieces(section) {
                    if !h.zone.system {
                        job.own.extend(selected_pieces.into_iter().map(|p| Chosen { zone: h.zone, piece: p.clone() }));
                        continue;
                    }
                    let whole = selected_pieces.len() == h.pieces.len()
                        || selected_pieces.iter().any(|p| p.target == Target::WholeZone);
                    let paths = selected_pieces.iter().filter_map(|p| match &p.target {
                        Target::FilePath(r) => Some(r.clone()),
                        _ => None,
                    });
                    job.requests
                        .push(CleanupRequest { zone: h.zone.id.into(), paths: (!whole).then(|| paths.collect()) });
                }
                if job.own.is_empty() && job.requests.is_empty() {
                    return;
                }
                let open = WindowsApps.open(&cleanup::involved(&job.own));
                if open.is_empty() {
                    self.run(job, Vec::new(), e, cx);
                } else {
                    self.waiting = Some(Waiting::new(job, open, false, cx));
                }
            }
            Action::Ready => {
                if let Some(w) = &mut self.waiting {
                    w.ready = None;
                }
            }
            Action::Force(on) => {
                if let Some(w) = &mut self.waiting {
                    w.force = on;
                }
            }
            Action::Answer(result) => {
                let Some(Waiting { mut job, open, stuck, force, .. }) = self.waiting.take() else { return };
                match result {
                    ContentDialogResult::Primary => Self::close_browsers(job, open, force, e, cx),
                    ContentDialogResult::Secondary => {
                        job.own.retain(|c| c.zone.app.is_none_or(|b| !open.contains(&b)));
                        self.run(job, open, e, cx);
                    }
                    // Some may have closed already, so it is worth saying that nothing else happened.
                    _ if stuck => e.show(Notice {
                        severity: Severity::Information,
                        title: tr!("cleanup.nothingDeleted"),
                        message: tr!("apps.cancelled").into(),
                    }),
                    _ => {}
                }
            }
            Action::Closed(job, still_open) => {
                e.busy = false;
                if still_open.is_empty() {
                    self.run(job, Vec::new(), e, cx);
                } else {
                    self.waiting = Some(Waiting::new(job, still_open, true, cx));
                }
            }
            Action::Look => {
                self.look(e);
                if let Some(d) = &mut self.deletion {
                    d.timer = look_again(cx);
                }
            }
            Action::Stop => {
                if let Some(d) = &self.deletion {
                    d.progress.stop();
                }
                self.look(e);
            }
            Action::Finished(notice, h) => {
                self.deletion = None;
                self.receive(h, e);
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

    fn refresh(&mut self, e: &mut Environment, cx: &Cc) -> bool {
        if !matches!(self.phase, Phase::Analyzing) {
            self.update(Action::Analyze, e, cx);
        }
        true
    }

    fn notice(&self, page_view: &str, e: &Environment) -> Option<String> {
        let section = section_of(page_view);
        let shown = self.visible_zones(section, e.advanced, &e.query);
        let chosen = self.selected_pieces(section);
        hidden_by_search(chosen.iter().filter(|(h, _)| !shown.iter().any(|s| s.zone.id == h.zone.id)).count())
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
        let title = match section_of(page_view) {
            Section::Files => tr!("cleanup.total", size = size(zones.iter().map(|h| h.bytes()).sum())),
            Section::Traces => with_count(tr!("traces.found"), zones.len()),
        };
        let mut list = vec![keyed("total", ui::group_title(title).margin(Thickness::new(0.0, 20.0, 0.0, 4.0)))];
        list.extend(zones.into_iter().map(|h| keyed(h.zone.id, e.enlarged(|| self.card(h, e, cx)))));
        list
    }

    fn review(&self, e: &Environment, cx: &Vc) -> Option<Review> {
        if let Some(w) = &self.waiting {
            return Some(self.ask_about_browsers(w, e, cx));
        }
        let section = self.reviewing?;
        let mut selected_pieces = self.selected_pieces(section);
        // Same order as in the page.
        selected_pieces.sort_by_key(|(h, _)| std::cmp::Reverse(h.bytes()));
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
            } else if weight > 0 || section == Section::Files {
                title.push_str(&format!(" ({})", size(weight)));
            }
            fact(&title, tr!(&h.zone.text_key("consequence")))
        }));
        let button =
            if bytes > 0 { tr!("cleanup.deleteSize", size = size(bytes)) } else { tr!("cleanup.delete").to_string() };
        Some(dialog::<Self>(tr!("cleanup.reviewTitle"), &button, false, body, Action::Decide, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_says_how_much_is_done_and_when_it_can_be_stopped() {
        let at = |stage, done| Moment { stage, done, total: 40, freed: 2048, zone: cleanup::find("temp") };
        let work = describe(Section::Files, &at(Stage::Own, 10), false);
        assert_eq!(work.share, Some(0.25));
        assert!(work.detail.contains("10") && work.detail.contains("40") && work.detail.contains("2 KB"));
        assert!(work.stop.is_some_and(|s| !s.asked));
        assert!(describe(Section::Files, &at(Stage::Own, 10), true).stop.is_some_and(|s| s.asked));
        // The elevated process says nothing until it ends, and measuring again has no known length.
        for stage in [Stage::System, Stage::Checking] {
            let work = describe(Section::Traces, &at(stage, 40), false);
            assert!(work.share.is_none() && work.stop.is_none() && !work.detail.is_empty());
        }
    }
}
