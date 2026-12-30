//! Programs page: uninstall one with its own uninstaller, and then review what it left.

use super::{Cc, Page, PageView, Review, Selection, chosen_items, dialog, msg};
use crate::machine;
use crate::request::{Environment, Notice, Read, Stop};
use crate::ui::{
    Card, Control, Mark, Severity, Vc, button, fact, failure, flow, frame, glyph, group_header, list_title, loading,
    message, no_match, paragraph, permission, with_count,
};
use cleaner_core::message::Message;
use cleaner_core::ports::Failure;
use cleaner_core::registry::Target;
use cleaner_core::uninstall::{Certainty, Installed, Remain, Removal, What};
use cleaner_i18n::{day, message as words, size, tr};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_reactor::*;

pub enum Action {
    Loaded(Result<Vec<Installed>, Message>),
    /// They come after the list, which does not wait for them.
    Icons(HashMap<String, EncodedImage>),
    Sort(Option<usize>),
    Ask(String),
    Decide(ContentDialogResult),
    /// The user says that the uninstaller is over.
    Stop,
    Ended(Box<Ending>),
    /// Look for what is left of one that is or was in the list.
    Search(Box<Installed>),
    Found(Box<Installed>, Vec<Remain>),
    OpenFolder(PathBuf),
    Select(String, bool),
    SelectSure,
    Review,
    Remove(ContentDialogResult),
    Back,
}

pub struct Ending {
    program: Installed,
    /// Whether it is gone and, then, what it left.
    result: Result<Option<Vec<Remain>>, Failure>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Name,
    Size,
    Date,
}

impl Order {
    const ALL: [Self; 3] = [Self::Name, Self::Size, Self::Date];

    fn text(self) -> &'static str {
        match self {
            Self::Name => tr!("programs.byName"),
            Self::Size => tr!("programs.bySize"),
            Self::Date => tr!("programs.byDate"),
        }
    }
}

/// What a program left, on the screen instead of the list.
struct Left {
    program: Installed,
    /// `None` while it is being searched for.
    remains: Option<Vec<Remain>>,
    selected_ids: HashSet<String>,
    reviewing: bool,
}

#[derive(Default)]
pub struct ProgramsPage {
    /// `None` until they are read.
    programs: Option<Vec<Installed>>,
    /// Why they could not be read.
    failure: Option<Message>,
    icons: HashMap<String, EncodedImage>,
    order: Order,
    /// The one that was asked to be uninstalled, until it is confirmed.
    asking: Option<String>,
    stop: Arc<AtomicBool>,
    /// Its uninstaller ended, but it is still in the list.
    unfinished: Option<Installed>,
    left: Option<Left>,
}

fn matches_query(p: &Installed, q: &str) -> bool {
    q.is_empty() || p.name.to_lowercase().contains(q) || p.publisher.to_lowercase().contains(q)
}

fn name_of(r: &Remain) -> String {
    match &r.what {
        What::Folder { path, .. } => path.display().to_string(),
        What::Entry(e) => match &e.target {
            Target::RegKey { .. } => words(&e.location()),
            _ => e.name.clone(),
        },
    }
}

fn explanation_of(r: &Remain) -> String {
    let reason = tr!(r.reason);
    match &r.what {
        What::Entry(e) if !matches!(e.target, Target::RegKey { .. }) => {
            format!("{reason} {}", tr!("registry.location", place = words(&e.location())))
        }
        _ => reason.into(),
    }
}

fn search(program: Installed, cx: &Cc) {
    let _ = cx.spawn_background(move |_| {
        let remains = machine::remains(&program);
        msg::<ProgramsPage>(Action::Found(Box::new(program), remains))
    });
}

impl Left {
    fn all(&self) -> &[Remain] {
        self.remains.as_deref().unwrap_or_default()
    }

    fn chosen(&self) -> Vec<&Remain> {
        self.all().iter().filter(|r| self.selected_ids.contains(&r.id())).collect()
    }

    fn row(&self, r: &Remain, e: &Environment, cx: &Vc) -> View {
        let id = r.id();
        let name = name_of(r);
        let status = match &r.what {
            What::Folder { bytes, .. } => size(*bytes),
            What::Entry(_) => String::new(),
        };
        let card = Card {
            mark: Mark::Check(
                CheckBox::new()
                    .is_checked(self.selected_ids.contains(&id))
                    .is_enabled(!e.busy)
                    .automation_name(format!("{}. {}", tr!("common.select", name = name), explanation_of(r)))
                    .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                        msg::<ProgramsPage>(Action::Select(id.clone(), v == Some(true)))
                    })),
            ),
            name: &name,
            explanation: &explanation_of(r),
            status: &status,
            action: None,
        };
        frame(card.view(e.layout().stacked())).into()
    }

    fn list(&self, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let Some(remains) = &self.remains else { return loading(&tr!("remains.searching", name = self.program.name)) };
        if remains.is_empty() {
            return message(&tr!("remains.none", name = self.program.name));
        }
        let mut list = vec![keyed("program", list_title(tr!("remains.of", name = self.program.name)))];
        for (certainty, key, detail) in [
            (Certainty::Sure, "remains.sure", "remains.sureDetail"),
            (Certainty::Possible, "remains.possible", "remains.possibleDetail"),
        ] {
            let group: Vec<_> = remains.iter().filter(|r| r.certainty == certainty).collect();
            if group.is_empty() {
                continue;
            }
            list.push(keyed(key, group_header(with_count(tr!(key), group.len()), tr!(detail))));
            list.extend(group.into_iter().map(|r| keyed(r.id(), e.enlarged(|| self.row(r, e, cx)))));
        }
        list
    }

    fn buttons(&self, e: &Environment, cx: &Vc) -> Vec<Control> {
        let press = |text: &str, enabled, style, action: fn() -> Action| {
            button(text, enabled && !e.busy, style, cx.callback(move |()| msg::<ProgramsPage>(action())))
        };
        let mut buttons = vec![press(tr!("remains.back"), true, ButtonStyle::Default, || Action::Back)];
        if self.all().iter().any(|r| r.certainty == Certainty::Sure) {
            buttons.push(press(tr!("remains.selectSure"), true, ButtonStyle::Default, || Action::SelectSure));
        }
        buttons
    }

    fn selection(&self, e: &Environment, cx: &Vc) -> Option<Selection> {
        let chosen = self.chosen();
        if chosen.is_empty() {
            return None;
        }
        let review = cx.callback(|()| msg::<ProgramsPage>(Action::Review));
        let text = with_count(tr!("common.review"), chosen.len());
        Some(Selection {
            what: chosen_items(chosen.len()),
            note: None,
            actions: vec![button(&text, !e.busy, ButtonStyle::Accent, review)],
        })
    }

    fn review(&self, cx: &Vc) -> Review {
        let chosen = self.chosen();
        let has = |folder: bool| chosen.iter().any(|r| matches!(r.what, What::Folder { .. }) == folder);
        let mut body: Vec<View> = Vec::new();
        if has(true) {
            body.push(paragraph(tr!("remains.reviewFolders")).into());
        }
        if has(false) {
            body.push(permission(tr!("remains.reviewEntries")));
        }
        body.extend(chosen.iter().map(|r| fact(&name_of(r), explanation_of(r))));
        let button = with_count(tr!("remains.remove"), chosen.len());
        dialog::<ProgramsPage>(tr!("remains.reviewTitle"), &button, true, body, Action::Remove, cx)
    }
}

impl ProgramsPage {
    fn every_program(&self) -> &[Installed] {
        self.programs.as_deref().unwrap_or_default()
    }

    fn asked(&self) -> Option<&Installed> {
        let id = self.asking.as_ref()?;
        self.every_program().iter().find(|p| p.id == *id)
    }

    fn sort(&mut self) {
        let order = self.order;
        let Some(programs) = &mut self.programs else { return };
        programs.sort_by_key(|p| p.name.to_lowercase());
        match order {
            Order::Name => {}
            Order::Size => programs.sort_by_key(|p| std::cmp::Reverse(p.bytes)),
            Order::Date => programs.sort_by_key(|p| std::cmp::Reverse(p.date)),
        }
    }

    fn uninstall(&mut self, program: Installed, e: &mut Environment, cx: &Cc) {
        self.unfinished = None;
        self.stop = Arc::default();
        e.start("programs.working", "programs.workingDetail");
        e.working.title = tr!("programs.uninstalling", name = program.name);
        e.working.stop = Some(Stop { action: || msg::<Self>(Action::Stop), asked: false, label: "programs.ended" });
        let stop = self.stop.clone();
        let _ = cx.spawn_background(move |_| {
            let result = machine::uninstall(&program, &|| stop.load(Ordering::Relaxed))
                .map(|gone| gone.then(|| machine::remains(&program)));
            msg::<Self>(Action::Ended(Box::new(Ending { program, result })))
        });
    }

    fn end(&mut self, Ending { program, result }: Ending, e: &mut Environment, cx: &Cc) {
        e.busy = false;
        match result {
            Ok(Some(remains)) => {
                let detail = match remains.len() {
                    0 => tr!("programs.leftNothing", name = program.name),
                    n => format!(
                        "{} {}",
                        tr!("programs.uninstalled", name = program.name),
                        tr!("programs.leftSome", count = n)
                    ),
                };
                e.show(Notice::new(Severity::Success, tr!("programs.done"), detail));
                if !remains.is_empty() {
                    // What was typed to find the program could hide some.
                    e.query.clear();
                    let selected_ids = HashSet::new();
                    self.left = Some(Left { program, remains: Some(remains), selected_ids, reviewing: false });
                }
            }
            Ok(None) => {
                let detail = tr!("programs.stillThereDetail", name = program.name);
                e.show(Notice::new(Severity::Information, tr!("programs.stillThere"), detail));
                self.unfinished = Some(program);
            }
            Err(Failure::Rejected) => {
                let detail = tr!("notice.permissionNeeded");
                e.show(Notice::new(Severity::Information, tr!("notice.nothingChanged"), detail));
            }
            Err(Failure::Other(m)) => e.show(Notice::new(Severity::Error, tr!("notice.failed"), words(&m))),
        }
        e.reload(cx);
    }

    /// All of them take up the same room, so that the names line up.
    fn icon(&self, p: &Installed) -> View {
        const SIDE: f64 = 32.0;
        let picture: View = match self.icons.get(&p.id) {
            Some(icon) => Image::new().source_data(icon.clone()).stretch(Stretch::Uniform).into(),
            None => glyph("\u{ECAA}")
                .font_size(24.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
        };
        Border::new().width(SIDE).height(SIDE).vertical_alignment(VerticalAlignment::Center).content(picture).into()
    }

    fn card(&self, p: &Installed, e: &Environment, cx: &Vc) -> View {
        let publisher = if p.publisher.is_empty() { tr!("startup.unknownCompany") } else { &p.publisher };
        // Said without opening it: this one is better left alone.
        let publisher = match p.needed_by_others {
            true => format!("{publisher}. {}", tr!("programs.neededShort")),
            false => publisher.to_string(),
        };
        let date = p.date.map(|(y, m, d)| day(y, m, d));
        let bytes = if p.bytes == 0 { tr!("cleanup.unknownSize").to_string() } else { size(p.bytes) };
        // What the list is sorted by is always there, also when it is not known.
        let status = match (&p.removal, self.order) {
            (Removal::Missing, Order::Name) => tr!("programs.noUninstaller").to_string(),
            (_, Order::Date) => date.clone().unwrap_or_else(|| tr!("programs.unknownDate").to_string()),
            (_, Order::Name) if p.bytes == 0 => String::new(),
            _ => bytes.clone(),
        };
        let press = |text: &'static str, action: fn(&Installed) -> Action| {
            let program = p.clone();
            let view = Button::new()
                .is_enabled(!e.busy)
                .automation_name(format!("{text}, {}", p.name))
                .on_click(cx.callback(move |()| msg::<Self>(action(&program))))
                .content(paragraph(text));
            Control::new(view, text, 26.0)
        };
        let action = match p.removal {
            Removal::Command { .. } => Some(press(tr!("programs.uninstall"), |p| Action::Ask(p.id.clone()))),
            Removal::Missing | Removal::NotOffered => None,
        };
        let card = Card {
            mark: Mark::Picture(self.icon(p)),
            name: &p.name,
            explanation: &publisher,
            status: &status,
            action: action.map(Control::into_view),
        };
        let mut detail = Vec::new();
        if p.needed_by_others {
            detail.push(fact(tr!("programs.before"), tr!("programs.neededByOthers")));
        }
        match p.removal {
            Removal::Missing => detail.push(fact(tr!("startup.state"), tr!("programs.noUninstallerDetail"))),
            Removal::NotOffered => detail.push(fact(tr!("startup.state"), tr!("programs.notOffered"))),
            Removal::Command { .. } => {}
        }
        if !p.version.is_empty() {
            detail.push(fact(tr!("programs.version"), &p.version));
        }
        detail.push(fact(tr!("programs.size"), bytes));
        detail.extend(date.map(|d| fact(tr!("programs.installed"), d)));
        detail.extend(p.folder.as_ref().map(|f| fact(tr!("programs.folder"), f.display().to_string())));
        let mut buttons = Vec::new();
        if matches!(p.removal, Removal::Missing) {
            buttons.push(press(tr!("programs.searchRemains"), |p| Action::Search(Box::new(p.clone()))));
        }
        if p.folder.is_some() {
            buttons
                .push(press(tr!("programs.openFolder"), |p| Action::OpenFolder(p.folder.clone().unwrap_or_default())));
        }
        // The room inside a card, whose margins do not grow with the text.
        detail.push(flow(buttons, e.layout().content - 34.0).into());
        let expander = card.expander(e.layout().stacked());
        e.open_details(expander).content(StackPanel::new().spacing(12.0).children(detail)).into()
    }
}

impl Page for ProgramsPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "programs",
            title: "programs.title",
            description: "programs.description",
            glyph: "\u{E71D}",
            // What one left is a short list.
            search: self.left.is_none().then_some("programs.search"),
            ..Default::default()
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::programs()))
    }

    fn refresh(&mut self, _: &mut Environment, cx: &Cc) -> bool {
        let Some(left) = &mut self.left else { return false };
        left.remains = None;
        search(left.program.clone(), cx);
        true
    }

    /// What was just removed or recovered changes what is left.
    fn after_change(&mut self, e: &mut Environment, cx: &Cc) {
        self.refresh(e, cx);
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(Err(reason)) => {
                e.overview.programs = Read::Failed;
                self.programs = None;
                self.failure = Some(reason);
            }
            Action::Loaded(Ok(programs)) => {
                e.overview.programs = Read::Ready(programs.len());
                self.failure = None;
                // It was finished on its own.
                if self.unfinished.as_ref().is_some_and(|u| programs.iter().all(|p| p.id != u.id)) {
                    self.unfinished = None;
                }
                let of_these = programs.clone();
                let _ = cx.spawn_background(move |_| {
                    let icons = machine::icons(&of_these).into_iter();
                    msg::<Self>(Action::Icons(icons.map(|(id, i)| (id, EncodedImage::new(i))).collect()))
                });
                self.programs = Some(programs);
                self.sort();
            }
            Action::Icons(icons) => self.icons = icons,
            // A list may report "nothing chosen" while its texts are being replaced.
            Action::Sort(i) => {
                if let Some(order) = i.and_then(|i| Order::ALL.get(i)) {
                    self.order = *order;
                    self.sort();
                }
            }
            Action::Ask(id) => self.asking = Some(id),
            Action::Decide(result) => {
                let program = self.asked().cloned();
                self.asking = None;
                if let Some(p) = program.filter(|_| result == ContentDialogResult::Primary && !e.busy) {
                    self.uninstall(p, e, cx);
                }
            }
            Action::Stop => {
                self.stop.store(true, Ordering::Relaxed);
                if let Some(s) = &mut e.working.stop {
                    s.asked = true;
                }
            }
            Action::Ended(ending) => self.end(*ending, e, cx),
            Action::Search(program) => {
                e.notice = None;
                e.query.clear();
                self.unfinished = None;
                let program = *program;
                self.left = Some(Left {
                    program: program.clone(),
                    remains: None,
                    selected_ids: HashSet::new(),
                    reviewing: false,
                });
                search(program, cx);
            }
            Action::Found(program, remains) => {
                // The user may have gone back, or be looking at another one.
                let Some(left) = self.left.as_mut().filter(|l| l.program.id == program.id) else { return };
                left.selected_ids.retain(|id| remains.iter().any(|r| r.id() == *id));
                if remains.is_empty() {
                    e.announcement = Some(tr!("remains.none", name = program.name));
                }
                left.remains = Some(remains);
            }
            Action::OpenFolder(folder) => machine::open_folder(&folder),
            Action::Back => {
                e.query.clear();
                self.left = None;
            }
            Action::Select(id, on) => {
                let Some(left) = &mut self.left else { return };
                if on {
                    left.selected_ids.insert(id);
                } else {
                    left.selected_ids.remove(&id);
                }
            }
            Action::SelectSure => self.select_many("", e),
            Action::Review => {
                if let Some(left) = &mut self.left {
                    left.reviewing = true;
                }
            }
            Action::Remove(result) => {
                let Some(left) = &mut self.left else { return };
                left.reviewing = false;
                if result != ContentDialogResult::Primary {
                    return;
                }
                let (mut folders, mut ids) = (Vec::new(), Vec::new());
                for r in left.chosen() {
                    match &r.what {
                        What::Folder { path, .. } => folders.push(path.clone()),
                        What::Entry(e) => ids.push(e.id.clone()),
                    }
                }
                e.remove_remains(folders, ids, cx);
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        if let Some(left) = &self.left {
            return left.buttons(e, cx);
        }
        let names: Vec<String> = Order::ALL.iter().map(|o| tr!("programs.sortedBy", order = o.text())).collect();
        let longest = names.iter().max_by_key(|n| n.chars().count()).cloned().unwrap_or_default();
        let list = ComboBox::new()
            .automation_name(tr!("programs.sort"))
            // Next to the search box, or below, both take up the same room.
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .items_source(names)
            .selected_index(Order::ALL.iter().position(|o| *o == self.order).unwrap_or_default())
            .on_selection_changed(cx.callback(|i| msg::<Self>(Action::Sort(i))));
        let mut buttons = vec![Control::list(list, &longest)];
        if let Some(p) = &self.unfinished {
            let p = p.clone();
            let again = cx.callback(move |()| msg::<Self>(Action::Search(Box::new(p.clone()))));
            buttons.push(button(tr!("programs.searchRemains"), !e.busy, ButtonStyle::Default, again));
        }
        buttons
    }

    fn clear_selection(&mut self, _: &str) {
        if let Some(left) = &mut self.left {
            left.selected_ids.clear();
        }
    }

    fn select_many(&mut self, _: &str, _: &Environment) {
        let Some(left) = &mut self.left else { return };
        let sure = left.all().iter().filter(|r| r.certainty == Certainty::Sure);
        left.selected_ids = sure.map(Remain::id).collect();
    }

    fn selection(&self, _: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        self.left.as_ref()?.selection(e, cx)
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        if let Some(left) = &self.left {
            return left.list(e, cx);
        }
        if let Some(reason) = &self.failure {
            let text = words(&reason.clone().then(Message::new("common.pressF5")));
            return failure(tr!("programs.notRead"), &text);
        }
        let Some(programs) = &self.programs else { return loading(tr!("programs.loading")) };
        let q = e.needle();
        let found: Vec<_> = programs.iter().filter(|p| matches_query(p, &q)).collect();
        if found.is_empty() {
            return if q.is_empty() { message(tr!("programs.none")) } else { no_match(cx) };
        }
        let title = group_header(tr!("programs.count", count = found.len()), "");
        let mut list = vec![keyed("count", title)];
        list.extend(found.into_iter().map(|p| keyed(p.id.clone(), e.enlarged(|| self.card(p, e, cx)))));
        list
    }

    fn review(&self, _: &Environment, cx: &Vc) -> Option<Review> {
        if let Some(left) = self.left.as_ref().filter(|l| l.reviewing) {
            return Some(left.review(cx));
        }
        let p = self.asked()?;
        let mut body: Vec<View> =
            vec![paragraph(tr!("programs.askIntro")).into(), paragraph(tr!("programs.askNoUndo")).into()];
        if p.needed_by_others {
            body.push(fact(tr!("programs.before"), tr!("programs.neededByOthers")));
        }
        let title = tr!("programs.askTitle", name = p.name);
        Some(dialog::<Self>(&title, tr!("programs.uninstall"), false, body, Action::Decide, cx))
    }
}
