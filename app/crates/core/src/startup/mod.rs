//! Programs that start when signing in.
//!
//! Disabling uses the same registry data as Task Manager (`StartupApproved`), so both always show the
//! same thing. Removing deletes the entry, never the program.

use crate::area::{Mode, Proposal, ReversibleArea, identifier, is_identifier, one_of_each};
use crate::change::{Action, Backup, RegValue, Root, Step};
use crate::message::Message;
use crate::ports::{FileState, SysResult, System, SystemError, failure_reading};
use crate::programs::program_of;
use crate::uninstall::{self, Places};
use std::cell::LazyCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Part of the stored identifiers: it cannot be translated.
const PREFIX: &str = "inicio";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PACKAGES: &str = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel";
const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Entry that shows the icon of Windows Security. Its internal name says little.
pub const WINDOWS_SECURITY: &str = "SecurityHealth";

/// Where the entry is declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Registry {
        root: Root,
        key: String,
    },
    Folder {
        root: Root,
        path: PathBuf,
    },
    /// Microsoft Store app: it can be disabled, but it has no entry to remove.
    Package {
        key: String,
    },
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    /// Name of the value, the file or the task.
    pub name: String,
    pub location: Location,
    pub active: bool,
    /// Name to show when that of the entry is hard to understand.
    pub visible: String,
    pub command: String,
    /// Key where Windows stores whether it is allowed. The value is named after the entry.
    approval: Option<(Root, String)>,
    /// Reference to the translated name of a Microsoft Store app.
    resource: String,
}

impl Entry {
    fn new_one(location: Location, name: String, visible: String, command: String, approved: &str) -> Self {
        let (source, approval) = match &location {
            Location::Registry { root, key } => {
                let sub = if key.contains("WOW6432Node") { "Run32" } else { "Run" };
                (format!("r{}|{key}", root.fingerprint()), Some((*root, format!("{approved}\\{sub}"))))
            }
            Location::Folder { root, .. } => {
                (format!("c{}", root.fingerprint()), Some((*root, format!("{approved}\\StartupFolder"))))
            }
            Location::Package { key } => (format!("p|{key}"), None),
        };
        let id = identifier(PREFIX, &format!("{source}|{name}"));
        Self { id, name, location, active: true, visible, command, approval, resource: String::new() }
    }

    pub fn can_remove(&self) -> bool {
        match self.location {
            Location::Registry { .. } => true,
            // Shortcuts only: a program copied into the folder would be the original.
            Location::Folder { .. } => is_shortcut(&self.name),
            Location::Package { .. } => false,
        }
    }
}

fn is_shortcut(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".lnk") || n.ends_with(".url")
}

/// Where to look. Tests point to their own keys and folders.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub registry: Vec<(Root, String)>,
    pub folders: Vec<(Root, PathBuf)>,
    pub packages: bool,
    /// Key that holds the startup permissions.
    pub approved: String,
}

impl Sources {
    /// Paths come from keys only an administrator can change, because the elevated process uses them
    /// too.
    fn from_windows(sid: &str, s: &System) -> Self {
        let folder = |key: &str, value: &str| s.declared_folder(key, value);
        let profile = folder(&format!("{PROFILES}\\{sid}"), "ProfileImagePath")
            .map(|r| (Root::User, r.join(r"AppData\Roaming").join(FOLDER)));
        let common = folder(PROFILES, "ProgramData").map(|r| (Root::Machine, r.join(FOLDER)));
        Self {
            registry: vec![(Root::User, RUN.into()), (Root::Machine, RUN.into()), (Root::Machine, RUN_32.into())],
            folders: profile.into_iter().chain(common).collect(),
            packages: true,
            approved: APPROVED.into(),
        }
    }
}

/// The startup programs area. With no sources of its own, it looks where Windows does.
#[derive(Default)]
pub struct Startup(pub Option<Sources>);

impl Startup {
    pub const WINDOWS: Self = Self(None);

    /// Everything that starts for that user. Read only.
    pub fn list(&self, sid: &str, s: &System) -> Vec<Entry> {
        match &self.0 {
            Some(f) => list(f, s),
            None => list(&Sources::from_windows(sid, s), s),
        }
    }

    /// Complete list for the window, by name. Without any, it says if that is because they could not be read.
    pub fn programs(&self, sid: &str, s: &System) -> Result<Vec<Program>, Message> {
        let mut list: Vec<_> = self.list(sid, s).into_iter().map(|e| describe(e, s)).collect();
        list.sort_by_key(|p| p.name.to_lowercase());
        if list.is_empty() {
            let registry = match &self.0 {
                Some(f) => f.registry.clone(),
                None => Sources::from_windows(sid, s).registry,
            };
            if let Some(reason) = failure_reading(&*s.registry, &registry) {
                return Err(reason);
            }
        }
        Ok(list)
    }

    /// The icons of those programs, by identifier. Not all of them have one.
    pub fn icons(&self, programs: &[Program], sid: &str, s: &System, side: u16) -> HashMap<String, Vec<u8>> {
        icons(programs, &Places::from_windows(sid, s), s, side)
    }
}

impl ReversibleArea for Startup {
    fn command(&self) -> &'static str {
        "--startup"
    }

    fn modes(&self) -> &'static [Mode] {
        &[Mode::Disable, Mode::Remove, Mode::Enable]
    }

    fn recognizes(&self, id: &str) -> bool {
        is_identifier(PREFIX, id)
    }

    fn removed_label(&self) -> &'static str {
        "history.removedFromStartup"
    }

    fn propose<'a>(
        &'a self,
        mode: Mode,
        ids: &'a [String],
        sid: &str,
        system: &'a System,
    ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
        let entries = self.list(sid, system).into_iter().filter(|e| ids.contains(&e.id)).collect();
        Box::new(one_of_each(entries, |e: &Entry| &e.id).into_iter().map(move |(e, repeated)| {
            Proposal {
                steps: match mode {
                    _ if repeated => Err(SystemError::new("errors.sameIdentifier")),
                    Mode::Disable => disable(&e, system),
                    Mode::Remove => remove(&e, system),
                    Mode::Enable => enable(&e, system),
                }
                .map_err(|e| e.reason()),
                id: e.id,
                name: e.visible,
            }
        }))
    }
}

fn disable(e: &Entry, s: &System) -> SysResult<Vec<Step>> {
    if e.active { allow(e, false, s) } else { Ok(Vec::new()) }
}

fn enable(e: &Entry, s: &System) -> SysResult<Vec<Step>> {
    if e.active { Ok(Vec::new()) } else { allow(e, true, s) }
}

fn allow(e: &Entry, on: bool, s: &System) -> SysResult<Vec<Step>> {
    let (root, key, value, data) = match (&e.location, &e.approval) {
        // Microsoft Store apps store a state: 1 is "disabled by the user" and 2, "enabled".
        (Location::Package { key }, _) => (Root::User, key, "State", RegValue::number(1 + u32::from(on))),
        (_, Some((root, key))) => (*root, key, e.name.as_str(), RegValue::binary(mark(on))),
        (_, None) => return Err(SystemError::new("errors.cannotDisable")),
    };
    Ok(vec![Step { backup: s.back_up_value(root, key, value)?, action: Action::Write(data) }])
}

fn remove(e: &Entry, s: &System) -> SysResult<Vec<Step>> {
    if !e.can_remove() {
        return Err(SystemError::new("errors.onlyDisable"));
    }
    let mut steps = Vec::new();
    match &e.location {
        Location::Registry { root, key } => steps.push(s.back_up_value(*root, key, &e.name)?),
        Location::Folder { path, .. } => steps.push(s.back_up_shortcut(path)?),
        Location::Package { .. } => {}
    }
    // The permission mark makes no sense without the entry.
    if let Some((root, key)) = &e.approval {
        let backup = s.back_up_value(*root, key, &e.name)?;
        if matches!(&backup, Backup::RegValue { previous: Some(_), .. }) {
            steps.push(backup);
        }
    }
    Ok(steps.into_iter().map(|backup| Step { backup, action: Action::Remove }).collect())
}

/// Value Windows writes when allowing it, or when disabling it with the date.
fn mark(on: bool) -> Vec<u8> {
    if on {
        return [2].into_iter().chain([0; 11]).collect();
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // FILETIME counts in units of 100 ns since 1601.
    let ft = (now.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(now.subsec_nanos() / 100);
    let mut v = vec![3, 0, 0, 0];
    v.extend(ft.to_le_bytes());
    v
}

/// The first byte is odd when disabled. With no value, it is allowed.
fn allowed(e: &Entry, s: &System) -> bool {
    e.approval
        .as_ref()
        .and_then(|(root, key)| s.registry.read(*root, key, &e.name).ok()?)
        .is_none_or(|v| v.bytes.first().is_none_or(|b| b & 1 == 0))
}

fn list(sources: &Sources, s: &System) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (root, key) in &sources.registry {
        for (name, value) in s.registry.values(*root, key).into_iter().flatten() {
            let Some(command) = value.as_text() else { continue };
            if name.is_empty() || command.trim().is_empty() {
                continue;
            }
            let location = Location::Registry { root: *root, key: key.clone() };
            entries.push(Entry::new_one(location, name.clone(), name, command, &sources.approved));
        }
    }
    for (root, folder) in &sources.folders {
        for f in s.files.children_of(folder) {
            if f.name.eq_ignore_ascii_case("desktop.ini") || !f.is_regular_file {
                continue;
            }
            let visible = f.name.rsplit_once('.').map_or(f.name.as_str(), |(n, _)| n).to_string();
            let command = f.path.display().to_string();
            let location = Location::Folder { root: *root, path: f.path };
            entries.push(Entry::new_one(location, f.name, visible, command, &sources.approved));
        }
    }
    for e in &mut entries {
        e.active = allowed(e, s);
    }
    if sources.packages {
        entries.extend(packages(s));
    }
    entries
}

/// `Name_version_architecture_resource_publisher` belongs to the family `Name_publisher`.
fn family_of(package: &str) -> Option<String> {
    let (name, rest) = package.split_once('_')?;
    let (_, publisher) = rest.rsplit_once('_')?;
    Some(format!("{name}_{publisher}"))
}

fn packages(s: &System) -> Vec<Entry> {
    let mut entries = Vec::new();
    let data_key = format!("{PACKAGES}\\SystemAppData");
    let repository = format!(r"{PACKAGES}\Repository\Packages");
    let keys = |key: &str| s.registry.subkeys(Root::User, key).unwrap_or_default();
    let read = |key: &str, value: &str| s.registry.read(Root::User, key, value).ok().flatten();
    let names = keys(&repository);
    for family in keys(&data_key) {
        // Data of apps that were uninstalled lingers.
        let Some(package) = names.iter().find(|n| family_of(n).is_some_and(|f| f.eq_ignore_ascii_case(&family))) else {
            continue;
        };
        let full_name = family.split('_').next().unwrap_or(&family);
        let resource = read(&format!("{repository}\\{package}"), "DisplayName")
            .and_then(|v| v.as_text())
            .map(|t| match t.strip_prefix("ms-resource:") {
                // Some only store the key, without saying which package it belongs to.
                Some(key) if !key.starts_with('/') => {
                    format!("@{{{package}?ms-resource://{full_name}/resources/{key}}}")
                }
                _ => t,
            })
            .unwrap_or_default();
        for task in keys(&format!("{data_key}\\{family}")) {
            let key = format!(r"{data_key}\{family}\{task}");
            let active = match read(&key, "State").and_then(|v| v.as_number()) {
                Some(0 | 1) => false,
                Some(2) => true,
                // 3 and 4: a policy decides, and it cannot be changed here.
                _ => continue,
            };
            let visible = full_name.split_once('.').map_or(full_name, |(_, n)| n).to_string();
            let mut e = Entry::new_one(Location::Package { key }, task, visible, full_name.into(), "");
            e.active = active;
            e.resource.clone_from(&resource);
            entries.push(e);
        }
    }
    entries
}

// ---- Display data --------------------------------------------------------------------------

/// An entry with everything needed to decide.
#[derive(Clone, Debug)]
pub struct Program {
    pub entry: Entry,
    pub name: String,
    pub company: String,
    pub file: FileState,
    /// What it opens, if it is known.
    path: Option<PathBuf>,
}

fn describe(entry: Entry, s: &System) -> Program {
    let path = match &entry.location {
        Location::Registry { .. } => program_of(&entry.command, &*s.programs),
        Location::Folder { path, .. } if is_shortcut(&entry.name) => s.programs.shortcut_target(path),
        Location::Folder { path, .. } => Some(path.clone()),
        Location::Package { .. } => None,
    };
    let file = match (&entry.location, &path) {
        (Location::Package { .. }, _) => FileState::Exists,
        (_, Some(r)) => s.files.status(r),
        (_, None) => FileState::Unchecked,
    };
    let (description, company) = path.as_deref().and_then(|r| s.programs.version(r)).unwrap_or_default();
    // The program description is clearer than the internal name, unless it is generic: the Discord
    // launcher, for instance, describes itself as "Update".
    const GENERIC: [&str; 6] = ["update", "updater", "launcher", "setup", "installer", "squirrel"];
    let name = match entry.location {
        Location::Package { .. } => s.programs.translate(&entry.resource).unwrap_or_else(|| entry.visible.clone()),
        Location::Registry { .. }
            // The window has its own name for that one.
            if entry.name != WINDOWS_SECURITY
                && !description.is_empty() && !GENERIC.contains(&description.to_lowercase().as_str()) =>
        {
            description
        }
        _ => entry.visible.clone(),
    };
    Program { name, company, file, path, entry }
}

/// They open something else, so their icon says nothing about it.
fn opens_others(path: &Path) -> bool {
    const NAMES: [&str; 9] =
        ["cmd", "conhost", "cscript", "msiexec", "powershell", "pwsh", "rundll32", "update", "wscript"];
    path.file_stem().is_some_and(|n| NAMES.contains(&&*n.to_string_lossy().to_lowercase()))
}

fn icons(programs: &[Program], places: &Places, s: &System, side: u16) -> HashMap<String, Vec<u8>> {
    // Only a few need it.
    let installed = LazyCell::new(|| uninstall::list(places, s));
    let icon = |p: &Program| {
        if let Location::Package { key } = &p.entry.location {
            // The key ends in the family and the task.
            return s.programs.app_icon(key.rsplit('\\').nth(1)?, side);
        }
        let path = p.path.as_deref()?;
        // Knowing that it is there avoids trying a network path.
        let is_its_own = p.file == FileState::Exists && !opens_others(path);
        is_its_own
            .then(|| s.programs.icon(path, 0, side))
            .flatten()
            .or_else(|| uninstall::icon(uninstall::owner_of(path, &installed, places)?, s, side))
    };
    programs.iter().filter_map(|p| Some((p.entry.id.clone(), icon(p)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Memory, on_drive};
    use crate::ports::{Files as _, Registry as _};

    /// Identifier already present in the history of version 0.1.0.
    #[test]
    fn stored_identifiers_do_not_change() {
        let location = Location::Registry { root: Root::User, key: RUN.into() };
        let e = Entry::new_one(location, "LimpiadorPruebaInicio".into(), String::new(), String::new(), APPROVED);
        assert_eq!(e.id, "inicio-95c3e88190bba29e");
        let id = |location| Entry::new_one(location, "x.lnk".into(), String::new(), String::new(), APPROVED).id;
        assert_eq!(id(Location::Folder { root: Root::Machine, path: PathBuf::new() }), "inicio-71bdc751b367957a");
        assert_eq!(id(Location::Registry { root: Root::Machine, key: RUN_32.into() }), "inicio-c9aa85ef2d5da1ef");
        assert_eq!(id(Location::Package { key: r"A\B".into() }), "inicio-d8959f7431ab776f");
    }

    #[test]
    fn shows_the_icon_of_what_it_opens_or_none() {
        let m = Memory::default();
        let text = |t: &str| RegValue::text(t);
        for (name, command) in [
            ("Own", on_drive!(r"Program Files\Own\own.exe")),
            ("Launcher", on_drive!(r"Program Files\Chat\Update.exe --processStart Chat.exe")),
            ("Host", on_drive!(r"Windows\System32\rundll32.exe some.dll")),
            ("Shared", on_drive!(r"Program Files\Suite\update.exe")),
            ("Loose", on_drive!(r"Program Files\update.exe")),
            ("Gone", on_drive!(r"Program Files\Gone\gone.exe")),
        ] {
            m.write(Root::User, RUN, name, &text(command)).unwrap();
            if name != "Gone" {
                let program = program_of(command, &m).unwrap();
                m.restore_shortcut(&program, b"x").unwrap();
            }
        }
        // The last one declares a folder that many share.
        for (key, name, folder) in [
            ("Chat", "Chat", on_drive!(r"Program Files\Chat")),
            ("One", "One", on_drive!(r"Program Files\Suite")),
            ("Two", "Two", on_drive!(r"Program Files\Suite")),
            ("Greedy", "Greedy", on_drive!("Program Files")),
        ] {
            let key = format!(r"Uninstall\{key}");
            let icon = format!(r"{folder}\{name}.ico");
            m.restore_shortcut(Path::new(&icon), b"x").unwrap();
            for (value, data) in [
                ("DisplayName", name),
                ("InstallLocation", folder),
                ("DisplayIcon", &icon),
                ("UninstallString", "x.exe"),
            ] {
                m.write(Root::Machine, &key, value, &text(data)).unwrap();
            }
        }
        let places = Places {
            installed: vec![(Root::Machine, "Uninstall".into())],
            folders: vec![on_drive!("Program Files").into()],
            windows: on_drive!("Windows").into(),
            ..Default::default()
        };
        let s = m.system();
        let sources = Sources { registry: vec![(Root::User, RUN.into())], ..Default::default() };
        let mut programs = Startup(Some(sources)).programs("", &s).unwrap();
        let store = Location::Package { key: r"SystemAppData\Maker.App_abc\Task".into() };
        programs.push(describe(Entry::new_one(store, "Task".into(), "App".into(), String::new(), ""), &s));
        let icons = icons(&programs, &places, &s, 64);
        let mut found: Vec<_> = programs
            .iter()
            .filter_map(|p| Some((&*p.entry.name, String::from_utf8(icons.get(&p.entry.id)?.clone()).unwrap())))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("Launcher", on_drive!(r"Program Files\Chat\Chat.ico,0").into()),
                ("Own", on_drive!(r"Program Files\Own\own.exe,0").into()),
                ("Task", "Maker.App_abc".into()),
            ]
        );
    }

    #[test]
    fn derives_the_family_of_a_package() {
        assert_eq!(family_of("A.B_1.2.3.0_x64__cv1g").as_deref(), Some("A.B_cv1g"));
        assert_eq!(family_of("odd"), None);
    }
}
