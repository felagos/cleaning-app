//! What the pages share, and requesting changes from the elevated process.

use crate::machine::{self, UserPreferences};
use crate::pages::Cc;
use crate::ui::{Layout, Severity, enlarged, scale, set_text_size};
use crate::window::Msg;
use cleaner_core::area::{Mode, ReversibleArea};
use cleaner_core::catalog::{self, Mechanism};
use cleaner_core::commands::Recycled;
use cleaner_core::engine::{Entry, Situation, new_operation};
use cleaner_core::message::Message;
use cleaner_core::ports::Failure;
use cleaner_core::preferences::Preferences;
use cleaner_i18n::{message, set_language, tr};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use windows_reactor::{ComboBox, ElementRef, Expander, View};

pub struct Notice {
    pub severity: Severity,
    pub title: &'static str,
    pub message: String,
    /// History references of what was just done, to undo it from the notice.
    pub undo: Vec<String>,
    /// The view it was shown in. It makes no sense on another, but it is still there when coming back.
    page: &'static str,
}

impl Notice {
    pub fn new(severity: Severity, title: &'static str, message: impl Into<String>) -> Self {
        Self { severity, title, message: message.into(), undo: Vec::new(), page: "" }
    }
}

/// How many items of a category can still be disabled.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub read: usize,
    /// Active ones, by risk.
    pub low: usize,
    pub medium: usize,
}

#[derive(Default)]
pub enum Files {
    #[default]
    NotAnalyzed,
    Analyzing,
    /// How many bytes can be deleted: those nobody misses and those to look at first.
    Ready {
        recommended: u64,
        apart: u64,
    },
}

/// What a page read when the application opened.
#[derive(Default)]
pub enum Read<T> {
    #[default]
    Waiting,
    Failed,
    Ready(T),
}

/// Programs that open when signing in.
#[derive(Clone, Copy, Default)]
pub struct Starting {
    pub active: usize,
    /// Those of them that are better left alone.
    pub better_left: usize,
}

/// Broken entries of the registry.
#[derive(Default)]
pub enum Leftovers {
    #[default]
    NotSearched,
    Searching,
    Found(usize),
}

/// What each page last read, for the others.
#[derive(Default)]
pub struct Overview {
    /// In the order of `Category::ALL`.
    pub categories: Read<[Counts; 3]>,
    pub startup: Read<Starting>,
    /// How many programs are installed.
    pub programs: Read<usize>,
    pub history_read: bool,
    pub files: Files,
    /// How many kinds of traces the analysis of the files found.
    pub traces: usize,
    pub leftovers: Leftovers,
    /// History reference of the last change to each item, among those that can be undone.
    pub undoable: HashMap<String, (Mode, String)>,
    /// What this user disabled with this application, and did not undo.
    pub disabled: HashSet<String>,
    /// What is enabled now, with the view it is in.
    enabled: HashMap<String, &'static str>,
}

impl Overview {
    /// What the summary cannot do without.
    pub fn is_read(&self) -> bool {
        self.history_read && !matches!(self.categories, Read::Waiting) && !matches!(self.startup, Read::Waiting)
    }

    /// Replaces what is enabled in a view.
    pub fn set_enabled(&mut self, view: &'static str, ids: impl Iterator<Item = String>) {
        self.enabled.retain(|_, v| *v != view);
        self.enabled.extend(ids.map(|id| (id, view)));
    }

    /// It was disabled here, but something enabled it again, such as an update of Windows.
    pub fn came_back(&self, id: &str) -> bool {
        self.disabled.contains(id) && self.enabled.contains_key(id)
    }

    /// How many of a view came back.
    pub fn back_in(&self, view: &str) -> usize {
        self.enabled.iter().filter(|(id, v)| **v == view && self.disabled.contains(*id)).count()
    }

    /// How to undo that this application disabled something.
    pub fn disabled_here(&self, id: &str) -> Option<&str> {
        self.undoable.get(id).filter(|(m, _)| *m == Mode::Disable).map(|(_, r)| r.as_str())
    }
}

/// What is being done, for the notice that says so.
#[derive(Default)]
pub struct Work {
    pub title: String,
    pub detail: String,
    /// How much is done, from 0 to 1. Without it, the bar only shows that something is moving.
    pub share: Option<f64>,
    pub stop: Option<Stop>,
}

pub struct Stop {
    pub action: fn() -> Msg,
    /// It was already pressed.
    pub asked: bool,
    /// Translation key of its button.
    pub label: &'static str,
}

/// Window state that pages can see and change.
#[derive(Default)]
pub struct Environment {
    pub query: String,
    pub overview: Overview,
    /// A request is in progress.
    pub busy: bool,
    pub working: Work,
    pub notice: Option<Notice>,
    /// Key of the open view.
    pub page: &'static str,
    /// Said by screen readers after the current message, without moving the focus.
    pub announcement: Option<String>,
    /// How each page reads its data.
    pub loaders: Vec<fn() -> Option<Msg>>,
    /// Width of the window.
    pub width: f64,
    pub height: f64,
    /// The window is on the screen. Before that, WinUI reports that the menu is closed when nobody did it.
    pub settled: bool,
    /// Whether the user opened or closed the menu next to the page. It stays that way.
    pub menu: Option<bool>,
    /// The menu that floats over the page, in a narrow window, is open.
    pub floating_menu: bool,
    preferences: Preferences,
    /// Changes when everything on the screen must be created again.
    pub drawing: u64,
    /// Setting changed last, which keeps the focus when it is created again.
    pub last_choice: Option<&'static str>,
    pub focus: ElementRef<ComboBox>,
}

impl Environment {
    /// With what this user chose the last time.
    pub fn new((width, height): (f64, f64), loaders: Vec<fn() -> Option<Msg>>) -> Self {
        let mut this = Self { width, height, loaders, ..Default::default() };
        this.follow(UserPreferences::of_this_user().load());
        this
    }

    pub fn preferences(&self) -> Preferences {
        self.preferences
    }

    fn follow(&mut self, p: Preferences) {
        set_language(p.language.unwrap_or_else(machine::windows_language));
        set_text_size(p.text_size);
        // Without it, only the text drawn by the application would grow.
        let _ = crate::text_size::apply(p.text_size);
        self.preferences = p;
    }

    /// Applies and remembers what was chosen.
    pub fn choose(&mut self, p: Preferences) {
        let before = self.preferences;
        if p == before {
            return;
        }
        self.follow(p);
        if (p.language, p.text_size) != (before.language, before.text_size) {
            self.drawing += 1;
            self.settled = false;
        }
        // The one on the screen may be in the previous language.
        self.notice = None;
        if let Err(m) = UserPreferences::of_this_user().save(&p) {
            self.show(Notice::new(Severity::Error, tr!("settings.notSaved"), message(&m)));
        }
    }

    /// Shows a result, also to whoever cannot see it.
    pub fn show(&mut self, notice: Notice) {
        self.announcement = Some(format!("{}. {}", notice.title, notice.message));
        self.notice = Some(Notice { page: self.page, ..notice });
    }

    /// The result of what was done in the open view.
    pub fn visible_notice(&self) -> Option<&Notice> {
        self.notice.as_ref().filter(|n| n.page == self.page)
    }

    /// Opens the details of an item from the start, if this user wants it that way.
    pub fn open_details(&self, item: Expander) -> Expander {
        if self.preferences.always_show_details { item.is_expanded(true) } else { item }
    }

    /// Something as wide as the page, enlarged as a whole.
    pub fn enlarged(&self, create: impl FnOnce() -> View) -> View {
        enlarged(Some(self.layout().content), create)
    }

    pub fn layout(&self) -> Layout {
        let floating = Layout::new(self.width, None).floating;
        let menu = if self.settled { self.menu } else { Some(false) };
        Layout::new(self.width, if floating { Some(self.floating_menu) } else { menu })
    }

    /// The buttons stay in sight while the list moves, unless they would take most of the window.
    pub fn fixed_buttons(&self) -> bool {
        !self.layout().floating && self.height / scale() >= 480.0
    }

    /// The bar of what is chosen stays in sight below the list, unless there would be no list left.
    pub fn fixed_selection(&self) -> bool {
        self.height / scale() >= 400.0
    }

    pub fn open_menu(&mut self, open: bool) {
        if !self.settled {
            return;
        }
        if self.layout().floating {
            self.floating_menu = open;
        } else if self.layout().menu_open != open {
            self.menu = Some(open);
        }
    }

    /// What is being searched for, ignoring case. Empty if there is no search.
    pub fn needle(&self) -> String {
        self.query.trim().to_lowercase()
    }

    pub fn start_working(&mut self) {
        self.start("notice.working", "notice.workingDetail");
    }

    /// Nothing else can be asked until it ends. It takes translation keys.
    pub fn start(&mut self, title: &'static str, detail: &'static str) {
        self.busy = true;
        self.working = Work { title: tr!(title).into(), detail: tr!(detail).into(), ..Default::default() };
        self.notice = None;
        self.announcement = Some(format!("{}. {}", tr!(title), tr!(detail)));
    }

    /// Changes those items with administrator rights and reads everything again.
    pub fn change(&mut self, area: &'static dyn ReversibleArea, mode: Mode, ids: Vec<String>, cx: &Cc) {
        let operation = new_operation();
        let refs = ids.iter().map(|id| format!("{operation}/{id}")).collect();
        let task = match mode {
            Mode::Disable => Task::Disable,
            Mode::Remove => Task::Remove,
            Mode::Enable => Task::Enable,
        };
        self.request(refs, task, move |_| machine::request_change(area, mode, &operation, &ids), cx);
    }

    pub fn undo(&mut self, refs: Vec<String>, cx: &Cc) {
        self.request(refs, Task::Undo, machine::request_undo, cx);
    }

    /// Reads everything again. Each page is shown as soon as it is read, without waiting for the slowest.
    pub fn reload(&self, cx: &Cc) {
        for load in self.loaders.iter().copied() {
            // The task is delivered on its own; there is no need to be able to cancel it.
            let _ = cx.spawn_background(move |_| Msg::Several(load().into_iter().collect()));
        }
    }

    /// Sends folders to the Recycle Bin and removes registry entries, keeping a backup.
    pub fn remove_remains(&mut self, folders: Vec<PathBuf>, ids: Vec<String>, cx: &Cc) {
        if self.busy || folders.is_empty() && ids.is_empty() {
            return;
        }
        self.start("remains.removing", "remains.removingDetail");
        let operation = new_operation();
        let loaders = self.loaders.clone();
        let _ = cx.spawn_background(move |_| {
            // Folders go first: what pointed to them is broken from then on, and that is what the entries are.
            let recycled = machine::recycle(&folders);
            let entries = (!ids.is_empty()).then(|| {
                let refs: Vec<_> = ids.iter().map(|id| format!("{operation}/{id}")).collect();
                let done = machine::request_change(&machine::REGISTRY, Mode::Remove, &operation, &ids);
                notice_for(done, &refs, Task::Remove)
            });
            let notice = with_folders(entries, folders.len(), &recycled);
            Msg::Finished(notice, loaders.iter().filter_map(|l| l()).collect())
        });
    }

    fn request(
        &mut self,
        refs: Vec<String>,
        task: Task,
        ask: impl FnOnce(&[String]) -> Result<(), Failure> + Send + 'static,
        cx: &Cc,
    ) {
        if self.busy || refs.is_empty() {
            return;
        }
        self.start_working();
        let loaders = self.loaders.clone();
        // The task is delivered on its own; there is no need to be able to cancel it.
        let _ = cx.spawn_background(move |_| {
            let notice = notice_for(ask(&refs), &refs, task);
            Msg::Finished(notice, loaders.iter().filter_map(|l| l()).collect())
        });
    }
}

/// Name of a history entry. What is not in the catalog stores its own.
pub fn name_of(e: &Entry) -> &str {
    match catalog::find(&e.id) {
        Some(c) => tr!(&c.text_key("name")),
        None if e.name.is_empty() => &e.id,
        None => &e.name,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Task {
    Disable,
    Remove,
    Enable,
    Undo,
}

fn notice_for(done: Result<(), Failure>, refs: &[String], task: Task) -> Notice {
    match done {
        Ok(()) => summary(&machine::history(), refs, task),
        Err(Failure::Rejected) => {
            Notice::new(Severity::Information, tr!("notice.nothingChanged"), tr!("notice.permissionNeeded"))
        }
        Err(Failure::Other(m)) => {
            Notice::new(Severity::Error, tr!("notice.failed"), message(&m.then(Message::new("notice.seeHistory"))))
        }
    }
}

/// Sums up what was written to the history, which is what really happened.
fn summary(entries: &Result<Vec<Entry>, Message>, refs: &[String], task: Task) -> Notice {
    let undo = task == Task::Undo;
    let entries = match entries {
        Ok(e) => e,
        Err(m) => return Notice::new(Severity::Error, tr!("notice.notChecked"), message(m)),
    };
    let (mut succeeded_count, mut lines, mut can_undo, mut later) = (0, Vec::new(), Vec::new(), Vec::new());
    for e in entries.iter().filter(|e| refs.contains(&e.reference())) {
        let succeeded = e.situation == if undo { Situation::Undone } else { Situation::Applied };
        succeeded_count += usize::from(succeeded);
        if succeeded && e.can_undo() {
            can_undo.push(e.reference());
        }
        // Programs read their settings when they open. Services say it in their own note.
        let is_setting = catalog::find(&e.id).is_some_and(|c| matches!(c.mechanism, Mechanism::Settings { .. }));
        if succeeded && task == Task::Disable && is_setting {
            later.push(name_of(e));
        }
        let detail = if succeeded { &e.note } else { &e.error };
        if !succeeded || !detail.is_empty() {
            lines.push(format!("{}: {}", name_of(e), message(detail)));
        }
    }
    let failures = refs.len().saturating_sub(succeeded_count);
    let sentence = match task {
        Task::Undo => tr!("notice.restored", count = succeeded_count),
        Task::Remove => tr!("notice.removed", count = succeeded_count),
        Task::Enable => tr!("notice.enabled", count = succeeded_count),
        Task::Disable => tr!("notice.disabled", count = succeeded_count),
    };
    lines.insert(0, sentence);
    if !later.is_empty() {
        lines.push(tr!("notice.mayNeedRestart", names = later.join(", ")));
    }
    let (severity, title) = match (failures, undo) {
        (0, false) => (Severity::Success, tr!("notice.applied")),
        (0, true) => (Severity::Success, tr!("notice.undone")),
        _ => (Severity::Warning, tr!("notice.incomplete")),
    };
    Notice { undo: can_undo, ..Notice::new(severity, title, lines.join("\n")) }
}

/// Adds to the result of the entries, if any, that of the folders.
fn with_folders(entries: Option<Notice>, total: usize, recycled: &Recycled) -> Notice {
    let left = &recycled.left;
    if total == 0 {
        return entries.unwrap_or_else(|| Notice::new(Severity::Information, tr!("notice.nothingChanged"), ""));
    }
    let moved = total - left.len();
    let mut lines = Vec::new();
    if moved > 0 {
        lines.push(tr!("remains.moved", count = moved));
    }
    if !left.is_empty() {
        lines.push(tr!("remains.notMoved", count = left.len()));
        lines.extend(left.iter().map(|f| f.display().to_string()));
    }
    lines.extend(recycled.error.as_ref().map(message));
    let all_done = left.is_empty() && entries.as_ref().is_none_or(|n| n.severity == Severity::Success);
    let undo = entries.map(|n| {
        lines.push(n.message);
        n.undo
    });
    let (severity, title) = match (all_done, moved) {
        (true, _) => (Severity::Success, tr!("notice.applied")),
        _ => (Severity::Warning, tr!("notice.incomplete")),
    };
    Notice { undo: undo.unwrap_or_default(), ..Notice::new(severity, title, lines.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_undoes_only_what_was_done() {
        let entry = |id: &str, situation| Entry {
            operation: "1".into(),
            id: id.into(),
            name: id.into(),
            mode: Mode::Remove,
            situation,
            date: 0,
            sid: String::new(),
            backups: Vec::new(),
            note: Message::default(),
            error: Message::default(),
        };
        let entries =
            Ok(vec![entry("a", Situation::Applied), entry("b", Situation::Failed), entry("c", Situation::Applied)]);
        let refs = ["1/a".to_string(), "1/b".into()];
        assert_eq!(summary(&entries, &refs, Task::Remove).undo, ["1/a"], "neither what failed nor other changes");
        let undone = Ok(vec![entry("a", Situation::Undone)]);
        assert!(summary(&undone, &refs[..1], Task::Undo).undo.is_empty());
    }

    #[test]
    fn what_was_disabled_here_and_is_enabled_came_back() {
        let mut o = Overview { disabled: ["a", "b"].map(String::from).into(), ..Default::default() };
        o.set_enabled("services", ["a", "c"].map(String::from).into_iter());
        assert!(o.came_back("a") && !o.came_back("b") && !o.came_back("c"));
        assert_eq!((o.back_in("services"), o.back_in("startup")), (1, 0));
        o.set_enabled("services", std::iter::empty());
        assert_eq!(o.back_in("services"), 0);
    }

    #[test]
    fn folders_and_entries_share_a_notice() {
        let done = || Notice { undo: vec!["1/a".into()], ..Notice::new(Severity::Success, "", "entries") };
        let left = |f: &[&str]| Recycled { left: f.iter().map(PathBuf::from).collect(), error: None };
        let all = with_folders(Some(done()), 2, &left(&[]));
        assert_eq!((all.severity, all.undo.len()), (Severity::Success, 1));
        assert!(all.message.ends_with("entries"));
        let some = with_folders(Some(done()), 2, &left(&["example"]));
        assert_eq!((some.severity, some.undo.len()), (Severity::Warning, 1), "the entries can still be undone");
        let rejected = Notice::new(Severity::Information, "", "");
        assert_eq!(with_folders(Some(rejected), 1, &left(&[])).severity, Severity::Warning);
        assert_eq!(with_folders(None, 1, &left(&[])).severity, Severity::Success);
        assert_eq!(with_folders(Some(done()), 0, &left(&[])).message, "entries");
        let failed = Recycled { error: Some(Message::raw("why")), ..left(&["example"]) };
        assert!(with_folders(None, 1, &failed).message.ends_with("why"));
    }
}
