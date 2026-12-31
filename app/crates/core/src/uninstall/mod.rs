//! Installed programs, and what they leave behind once uninstalled.
//!
//! A program is always removed by its own uninstaller. Afterwards this looks for what is left:
//!
//! * nothing of Windows, of Microsoft or of another installed program is offered;
//! * a name that matches is only a clue, so it is told apart from what is known to belong to the program;
//! * folders go to the Recycle Bin, and registry entries through the engine, which backs them up.

mod icon;
mod names;
mod remains;

use crate::area::identifier;
use crate::change::Root;
use crate::message::Message;
use crate::ports::{FileState, System, failure_reading};
use crate::programs::split;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

pub use icon::icon;
pub(crate) use remains::candidates;
pub use remains::{Certainty, Remain, What, find};

/// Where to look. Tests use their own keys and folders.
#[derive(Clone, Debug, Default)]
pub struct Places {
    /// Keys with the list of installed programs.
    pub installed: Vec<(Root, String)>,
    /// Keys where programs store their settings, by company or by name.
    pub software: Vec<(Root, String)>,
    pub run: Vec<(Root, String)>,
    /// Folders where programs create theirs.
    pub folders: Vec<PathBuf>,
    /// Those of them where only an administrator can write.
    pub protected: Vec<PathBuf>,
    /// Folders that never belong to a program, nor those that contain them.
    pub shared: Vec<PathBuf>,
    pub profile: Option<PathBuf>,
    pub windows: PathBuf,
}

impl Places {
    /// As in `startup`, folders come from keys only an administrator can change.
    pub(crate) fn from_windows(sid: &str, s: &System) -> Self {
        const V: &str = r"Microsoft\Windows\CurrentVersion";
        const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        let current = format!(r"SOFTWARE\{V}");
        let everywhere = |path: &str| {
            vec![
                (Root::Machine, format!(r"SOFTWARE\{path}").trim_end_matches('\\').to_string()),
                (Root::Machine, format!(r"SOFTWARE\WOW6432Node\{path}").trim_end_matches('\\').to_string()),
                (Root::User, format!(r"SOFTWARE\{path}").trim_end_matches('\\').to_string()),
            ]
        };
        let profile = s.declared_folder(&format!("{PROFILES}\\{sid}"), "ProfileImagePath");
        let data = s.declared_folder(PROFILES, "ProgramData");
        let programs = ["ProgramFilesDir", "ProgramFilesDir (x86)"].map(|v| s.declared_folder(&current, v));
        let protected: Vec<_> = programs.into_iter().flatten().collect();
        let common = ["CommonFilesDir", "CommonFilesDir (x86)"].map(|v| s.declared_folder(&current, v));
        let own = ["Local", "LocalLow", "Roaming", r"Local\Programs"];
        let own = own.iter().filter_map(|f| Some(profile.as_ref()?.join("AppData").join(f)));
        Self {
            installed: everywhere(&format!(r"{V}\Uninstall")),
            software: everywhere(""),
            run: everywhere(&format!(r"{V}\Run")),
            folders: protected.iter().cloned().chain(data).chain(own).collect(),
            shared: common.into_iter().flatten().chain(s.declared_folder(PROFILES, "Public")).collect(),
            protected,
            profile,
            // The user can change the environment variable.
            windows: s
                .declared_folder(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "SystemRoot")
                .unwrap_or_else(|| PathBuf::from(s.programs.expand("%windir%"))),
        }
    }
}

/// How a program can be removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Removal {
    Command {
        program: PathBuf,
        arguments: String,
    },
    /// Its uninstaller is no longer on the machine.
    Missing,
    /// It forbids it, or it does not say clearly how.
    NotOffered,
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub id: String,
    pub root: Root,
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// Year, month and day.
    pub date: Option<(u16, u16, u16)>,
    /// What it says it takes up. Zero if it does not say.
    pub bytes: u64,
    pub folder: Option<PathBuf>,
    /// The folder is written in its entry. Otherwise it was deduced from where its files are.
    declared: bool,
    pub removal: Removal,
    /// Only an administrator can change what its uninstaller is, so it can be opened as administrator.
    pub is_protected: bool,
    /// Others need it to work, such as the Visual C++ libraries.
    pub needed_by_others: bool,
    /// File with its icon and its position there, as written in its entry.
    declared_icon: Option<(PathBuf, i32)>,
    names: HashSet<String>,
    companies: HashSet<String>,
    /// Windows shows it in its own list.
    visible: bool,
}

/// Programs of the list of Windows, by name. Read only.
pub fn list(places: &Places, s: &System) -> Vec<Installed> {
    let mut programs = every(places, s);
    programs.retain(|p| p.visible);
    programs.sort_by_key(|p| p.name.to_lowercase());
    programs
}

/// The list for that user of this machine.
///
/// An empty one may only mean that it could not be read.
pub fn of_windows(sid: &str, s: &System) -> Result<Vec<Installed>, Message> {
    let places = Places::from_windows(sid, s);
    let programs = list(&places, s);
    match failure_reading(&*s.registry, &places.installed) {
        Some(reason) if programs.is_empty() => Err(reason),
        _ => Ok(programs),
    }
}

/// The only program installed where that file is. With several in the same folder, it could be of any of them.
pub(crate) fn owner_of<'a>(file: &Path, programs: &'a [Installed], places: &Places) -> Option<&'a Installed> {
    let depth = |p: &Installed| {
        let folder = p.folder.as_deref().filter(|f| is_inside(file, f) && places.may_belong_to_a_program(f))?;
        Some(folder.components().count())
    };
    let closest = programs.iter().filter_map(depth).max()?;
    let mut owners = programs.iter().filter(|p| depth(p) == Some(closest));
    owners.next().filter(|_| owners.next().is_none())
}

/// Also those Windows hides: what they use cannot be taken away from them.
fn every(places: &Places, s: &System) -> Vec<Installed> {
    let mut programs = Vec::new();
    for (root, key) in &places.installed {
        for id in s.registry.subkeys(*root, key).unwrap_or_default() {
            programs.extend(read(*root, format!("{key}\\{id}"), &id, places, s));
        }
    }
    programs
}

fn read(root: Root, key: String, id: &str, places: &Places, s: &System) -> Option<Installed> {
    let value = |n: &str| s.registry.read(root, &key, n).ok().flatten();
    let text = |n: &str| value(n)?.as_text().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let mark = |n: &str| value(n).and_then(|v| v.as_number()).is_some_and(|v| v != 0);
    let name = text("DisplayName")?;
    let publisher = text("Publisher").unwrap_or_default();
    let removal = removal(id, mark("WindowsInstaller"), text("UninstallString"), places, s);
    let update = text("ReleaseType").is_some_and(|t| !t.is_empty()) || text("ParentKeyName").is_some();
    let companies = names::of_company(&publisher);
    let mut names = names::of_program(&name, id, &companies);
    let declared = text("InstallLocation").map(|t| tidy(&s.programs.expand(t.trim_matches('"'))));
    let declared_icon = text("DisplayIcon").and_then(|t| icon::location(&t, s));
    let is_declared = declared.is_some();
    let folder = declared.or_else(|| {
        let uninstaller = match &removal {
            Removal::Command { program, .. } => Some(program.clone()),
            _ => text("UninstallString").and_then(|c| split(&c, &*s.programs)).map(|(p, _)| p),
        };
        let icon = declared_icon.as_ref().map(|(path, _)| path.clone());
        uninstaller.into_iter().chain(icon).find_map(|file| folder_of(&file, places))
    });
    // The folder where it was installed says how it calls itself.
    if let Some(name) = folder.as_deref().filter(|f| places.may_belong_to_a_program(f)).map(plain_name) {
        names.extend(Some(name).filter(|n| !names::is_generic(n) && !companies.contains(n)));
    }
    let removal = if mark("NoRemove") { Removal::NotOffered } else { removal };
    let is_protected = match &removal {
        Removal::Command { program, .. } => root == Root::Machine && places.protects(program),
        _ => false,
    };
    Some(Installed {
        id: identifier("programa", &format!("{}|{key}", root.fingerprint())),
        needed_by_others: is_needed_by_others(&name),
        version: text("DisplayVersion").unwrap_or_default(),
        date: text("InstallDate").and_then(|t| date(&t)),
        bytes: value("EstimatedSize").and_then(|v| v.as_number()).map_or(0, |kb| u64::from(kb) * 1024),
        visible: !mark("SystemComponent") && !update && (mark("WindowsInstaller") || text("UninstallString").is_some()),
        removal,
        is_protected,
        declared: is_declared,
        root,
        key,
        name,
        publisher,
        folder,
        declared_icon,
        names,
        companies,
    })
}

fn removal(id: &str, windows_installer: bool, command: Option<String>, places: &Places, s: &System) -> Removal {
    let system = places.windows.join("System32");
    let command = command.unwrap_or_default();
    let is_product = |t: &str| {
        t.len() == 38
            && t.starts_with('{')
            && t.ends_with('}')
            && t[1..37].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    };
    let uses_msiexec = split(&command, &*s.programs).is_some_and(|(p, _)| {
        p.file_name().is_some_and(|n| ["msiexec.exe", "msiexec"].contains(&&*n.to_string_lossy().to_lowercase()))
    });
    // Many say `/I`, which offers to repair it instead of removing it.
    let product = match command.find('{').and_then(|i| command.get(i..i + 38)).filter(|t| is_product(t)) {
        Some(p) if uses_msiexec => Some(p),
        _ if windows_installer && is_product(id) => Some(id),
        _ => None,
    };
    if let Some(product) = product {
        return Removal::Command { program: system.join("msiexec.exe"), arguments: format!("/X{product}") };
    }
    let Some((program, arguments)) = split(&command, &*s.programs) else { return Removal::NotOffered };
    // One with no folder can only be a known one of Windows: looking for it elsewhere could open another.
    let program = if program.components().count() == 1 {
        match (&*program.with_extension("").to_string_lossy().to_lowercase(), &places.profile) {
            // It is a link that cannot be examined, so whether it is there is only known by opening it.
            ("winget", Some(profile)) => {
                let program = profile.join(r"AppData\Local\Microsoft\WindowsApps\winget.exe");
                return Removal::Command { program, arguments };
            }
            ("powershell", _) => system.join(r"WindowsPowerShell\v1.0\powershell.exe"),
            _ => system.join(program.with_extension("exe")),
        }
    } else {
        program
    };
    let is_from_windows = is_inside(&program, &places.windows);
    match s.files.status(&program) {
        FileState::Exists => Removal::Command { program, arguments },
        FileState::Missing if !is_from_windows && program.extension().is_some() && !windows_installer => {
            Removal::Missing
        }
        _ => Removal::NotOffered,
    }
}

fn date(text: &str) -> Option<(u16, u16, u16)> {
    if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (year, month, day) = (text[..4].parse().ok()?, text[4..6].parse().ok()?, text[6..].parse().ok()?);
    ((1990..=2200).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day))
        .then_some((year, month, day))
}

fn is_needed_by_others(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "microsoft visual c++",
        "microsoft .net",
        "microsoft windows desktop runtime",
        "microsoft asp.net core",
        "microsoft edge webview2",
        "microsoft windows app runtime",
        "windows app runtime",
    ]
    .iter()
    .any(|start| name.starts_with(start))
}

// ---- Folders -------------------------------------------------------------------------------

fn tidy(path: &str) -> PathBuf {
    PathBuf::from(path.trim().replace('/', "\\").trim_end_matches('\\'))
}

fn plain_name(folder: &Path) -> String {
    names::plain(&folder.file_name().unwrap_or_default().to_string_lossy())
}

/// Windows ignores case in paths.
fn is_inside(path: &Path, folder: &Path) -> bool {
    let (path, folder) = (path.to_string_lossy().to_lowercase(), folder.to_string_lossy().to_lowercase());
    !folder.is_empty() && path.strip_prefix(&*folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Folder of the program one of its files belongs to.
fn folder_of(file: &Path, places: &Places) -> Option<PathBuf> {
    let mut folder = file.parent()?;
    // `Example\bin\uninstall.exe` belongs to `Example`.
    while names::is_generic(&plain_name(folder)) && places.may_belong_to_a_program(folder.parent()?) {
        folder = folder.parent()?;
    }
    places.may_belong_to_a_program(folder).then(|| folder.to_path_buf())
}

/// First level of folders and keys that are not of a program.
fn is_reserved(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "amd",
        "applicationdata",
        "assembly",
        "classes",
        "clients",
        "commonfiles",
        "connecteddevicesplatform",
        "crashdumps",
        "d3dscache",
        "default",
        "dotnet",
        "elevateddiagnostics",
        "installshieldinstallationinformation",
        "intel",
        "internetexplorer",
        "khronos",
        "microsoft",
        "msbuild",
        "nvidia",
        "nvidiacorporation",
        "odbc",
        "openssh",
        "packagecache",
        "packages",
        "policies",
        "programs",
        "publishers",
        "realtek",
        "referenceassemblies",
        "registeredapplications",
        "softwaredistribution",
        "ssh",
        "startmenu",
        "temp",
        "usoprivate",
        "usoshared",
        "virtualstore",
        "wow6432node",
    ];
    let name: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    NAMES.contains(&&*name) || name.starts_with("windows") || name.starts_with("modifiablewindows")
}

impl Places {
    /// Whether only an administrator can write that file.
    fn protects(&self, file: &Path) -> bool {
        let is_clear = file.components().all(|c| c != Component::ParentDir);
        // Any user can create files in the temporary folder of Windows.
        let in_windows = is_inside(file, &self.windows) && !is_inside(file, &self.windows.join("Temp"));
        is_clear && (in_windows || self.protected.iter().any(|p| is_inside(file, p)))
    }

    /// Rules out what many share, whatever an entry says: some declare `Program Files` as their own.
    pub(crate) fn may_belong_to_a_program(&self, folder: &Path) -> bool {
        let mut components = folder.components();
        let has_drive = matches!(components.next(), Some(Component::Prefix(_)))
            && matches!(components.next(), Some(Component::RootDir));
        let names: Vec<_> = components.collect();
        // A short name, such as `PROGRA~1`, hides which folder it is.
        let clear = |c: &Component| match c {
            Component::Normal(n) => {
                let n = n.to_string_lossy();
                !n.rsplit_once('~').is_some_and(|(_, end)| end.starts_with(|c: char| c.is_ascii_digit()))
            }
            _ => false,
        };
        let holds = |shared: &PathBuf| is_inside(shared, folder);
        let reserved = |parent: &PathBuf| {
            let first = is_inside(folder, parent).then(|| folder.components().nth(parent.components().count()));
            first.flatten().is_some_and(|c| is_reserved(&c.as_os_str().to_string_lossy()))
        };
        // `Programs` is reserved inside `Local`, but it is a place of its own.
        let closest = self.folders.iter().filter(|p| is_inside(folder, p)).max_by_key(|p| p.components().count());
        has_drive
            && !names.is_empty()
            && names.iter().all(clear)
            && !is_inside(folder, &self.windows)
            && !holds(&self.windows)
            && !self.folders.iter().chain(&self.shared).chain(&self.profile).any(holds)
            && !closest.is_some_and(reserved)
    }
}

#[cfg(test)]
mod tests;
