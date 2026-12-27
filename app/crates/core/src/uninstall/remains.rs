//! What a program left. Read only.

use super::{Installed, Places, Removal, every, is_inside, is_reserved, names, plain_name};
use crate::change::{RegValue, Root};
use crate::ports::{FileState, System};
use crate::programs::program_of;
use crate::registry::{Leftover, LeftoverKind, Registry, Target};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    /// It is known to belong to the program.
    Sure,
    /// Only its name matches, or others might use it.
    Possible,
}

#[derive(Clone, Debug)]
pub enum What {
    Folder { path: PathBuf, bytes: u64 },
    Entry(Leftover),
}

#[derive(Clone, Debug)]
pub struct Remain {
    pub certainty: Certainty,
    /// Why it is offered: a translation key.
    pub reason: &'static str,
    pub what: What,
}

impl Remain {
    pub fn id(&self) -> String {
        match &self.what {
            What::Folder { path, .. } => path.to_string_lossy().to_lowercase(),
            What::Entry(e) => e.id.clone(),
        }
    }
}

/// What the rest of the programs use.
struct Others {
    names: HashSet<String>,
    companies: HashSet<String>,
    folders: Vec<PathBuf>,
}

impl Others {
    fn new(programs: Vec<Installed>) -> Self {
        let mut others = Self { names: HashSet::new(), companies: HashSet::new(), folders: Vec::new() };
        for p in programs {
            others.names.extend(p.names);
            others.companies.extend(p.companies);
            others.folders.extend(p.folder);
        }
        others
    }

    /// `name` may be that of another program or that of a company with more programs.
    fn claim(&self, name: &str) -> bool {
        self.names.contains(name) || self.companies.contains(name)
    }

    fn use_folder(&self, folder: &Path) -> bool {
        self.folders.iter().any(|f| is_inside(f, folder) || is_inside(folder, f))
    }
}

/// Settings of programs that are not installed, by its key and up to its company.
fn settings(places: &Places, others: &Others, s: &System) -> Vec<(Root, String, Vec<String>)> {
    let mut found = Vec::new();
    for (root, key) in &places.software {
        for first in s.registry.subkeys(*root, key).unwrap_or_default() {
            let name = names::plain(&first);
            if is_reserved(&first) || others.names.contains(&name) {
                continue;
            }
            let first_key = format!("{key}\\{first}");
            for second in s.registry.subkeys(*root, &first_key).unwrap_or_default() {
                let inner = names::plain(&second);
                if !others.names.contains(&inner) {
                    found.push((*root, format!("{first_key}\\{second}"), vec![name.clone(), inner]));
                }
            }
            if !others.claim(&name) {
                found.push((*root, first_key, vec![name]));
            }
        }
    }
    found
}

fn last(key: &str) -> String {
    key.rsplit('\\').next().unwrap_or(key).into()
}

fn setting((root, key, _): &(Root, String, Vec<String>)) -> Leftover {
    let target = Target::RegKey { root: *root, key: key.clone() };
    Leftover::new(LeftoverKind::Settings, last(key), String::new(), target)
}

/// Startup entries whose program is gone.
fn startup(places: &Places, s: &System) -> Vec<Leftover> {
    let mut found = Vec::new();
    for (root, key) in &places.run {
        for (value, data) in s.registry.values(*root, key).unwrap_or_default() {
            let program = data.as_text().and_then(|c| program_of(&c, &*s.programs));
            let gone = |p: &PathBuf| p.extension().is_some() && s.files.status(p) == FileState::Missing;
            if let Some(program) = program.filter(gone) {
                let target = Target::RegValue { root: *root, key: key.clone(), value: value.clone() };
                found.push(Leftover::new(LeftoverKind::Startup, value, program.display().to_string(), target));
            }
        }
    }
    found
}

/// The entry of a program whose uninstaller is gone.
fn entry(p: &Installed) -> Leftover {
    let target = Target::RegKey { root: p.root, key: p.key.clone() };
    Leftover::new(LeftoverKind::Uninstallers, p.name.clone(), String::new(), target)
}

/// Everything in the registry that may be removed after uninstalling something. The elevated process looks up here the
/// identifiers it is given, so it must not contain anything of Windows or that has the name of an installed program.
pub(crate) fn candidates(places: &Places, s: &System) -> Vec<Leftover> {
    let programs = every(places, s);
    let mut found: Vec<_> = programs.iter().filter(|p| p.removal == Removal::Missing).map(entry).collect();
    // One without an uninstaller cannot claim anything: it is the one being cleaned up.
    let others = Others::new(programs.into_iter().filter(|p| p.removal != Removal::Missing).collect());
    found.extend(settings(places, &others, s).iter().map(setting));
    found.extend(startup(places, s));
    found
}

/// Whether the key, or one right inside it, mentions the folder.
fn mentions(root: Root, key: &str, folder: &Path, s: &System) -> bool {
    let says = |v: &RegValue| {
        v.as_list().iter().any(|t| {
            let t = s.programs.expand(t.trim().trim_start_matches('"')).replace('/', "\\");
            // What follows the path may be arguments, closing quotes or an icon number.
            let folder = folder.to_string_lossy().to_lowercase();
            t.to_lowercase().strip_prefix(&folder).is_some_and(|r| r.is_empty() || r.starts_with(['\\', '"']))
        })
    };
    let inside = s.registry.subkeys(root, key).unwrap_or_default().into_iter().map(|k| format!("{key}\\{k}"));
    [key.to_string()].into_iter().chain(inside).any(|k| {
        let values = s.registry.values(root, &k).unwrap_or_default();
        values.iter().any(|(_, v)| says(v))
    })
}

/// What `gone` left, first what is known to be its own. It must have been read before uninstalling it.
pub fn find(gone: &Installed, registry: &Registry, sid: &str, s: &System) -> Vec<Remain> {
    let all = registry.places(sid, s);
    let places = &all.programs;
    let mut programs = every(places, s);
    programs.retain(|p| (p.root, &p.key) != (gone.root, &gone.key));
    let others = Others::new(programs);
    let folder = gone.folder.as_deref().filter(|f| places.may_belong_to_a_program(f) && !others.use_folder(f));
    let mut found = folders(gone, folder, places, &others, s);
    let mut add = |certainty, reason, e| found.push(Remain { certainty, reason, what: What::Entry(e) });

    if gone.removal == Removal::Missing && s.registry.exists(gone.root, &gone.key) {
        add(Certainty::Sure, "remains.listEntry", entry(gone));
    }
    let was_its = |missing: &str| folder.is_some_and(|f| is_inside(Path::new(missing), f));
    for e in registry.search(sid, s).into_iter().filter(|e| was_its(&e.missing)) {
        // Its own entry is already there.
        if e.kind != LeftoverKind::Uninstallers {
            add(Certainty::Sure, "remains.pointsToIt", e);
        }
    }
    for e in startup(places, s).into_iter().filter(|e| was_its(&e.missing)) {
        add(Certainty::Sure, "remains.opened", e);
    }
    let mut keys: Vec<String> = Vec::new();
    // Those that contain others go first, so that what is inside is not offered twice.
    let mut settings = settings(places, &others, s);
    settings.sort_by_key(|(_, _, names)| names.len());
    for item in settings {
        let (root, key, names) = &item;
        let its_own = match names.as_slice() {
            [name] => gone.names.contains(name),
            [company, name] => {
                gone.names.contains(name) && (gone.companies.contains(company) || gone.names.contains(company))
            }
            _ => false,
        };
        let full = format!("{}\\{}", root.short_name(), key.to_lowercase());
        if !its_own || keys.iter().any(|k| full.starts_with(k)) {
            continue;
        }
        keys.push(format!("{full}\\"));
        if folder.is_some_and(|f| mentions(*root, key, f, s)) {
            add(Certainty::Sure, "remains.settingsWithFolder", setting(&item));
        } else {
            add(Certainty::Possible, "remains.settingsByName", setting(&item));
        }
    }
    found.sort_by_key(|r| r.certainty != Certainty::Sure);
    found
}

fn folders(gone: &Installed, own: Option<&Path>, places: &Places, others: &Others, s: &System) -> Vec<Remain> {
    let mut found: Vec<Remain> = Vec::new();
    let mut add = |certainty, reason, path: &Path| {
        let repeated = found.iter().any(|r| match &r.what {
            What::Folder { path: p, .. } => is_inside(path, p) || is_inside(p, path),
            What::Entry(_) => false,
        });
        if let Some(bytes) = s.files.folder_size(path).filter(|_| !repeated) {
            found.push(Remain { certainty, reason, what: What::Folder { path: path.into(), bytes } });
        }
    };
    if let Some(folder) = own {
        let name = plain_name(folder);
        let by_name = gone.names.contains(&name);
        let parent = folder.parent().unwrap_or(folder);
        let usual = places.folders.iter().any(|p| is_inside(parent, p));
        // The folder of a company may hold more than this program.
        let sure = usual && (by_name || gone.declared && !gone.companies.contains(&name));
        if sure {
            add(Certainty::Sure, "remains.installFolder", folder);
        } else {
            add(Certainty::Possible, "remains.maybeInstallFolder", folder);
        }
    }
    let folders_in = |parent: &Path| -> Vec<(String, PathBuf)> {
        let children = s.files.children_of(parent).into_iter().filter(|c| c.is_folder && !c.is_link);
        children.map(|c| (names::plain(&c.name), c.path)).collect()
    };
    let free = |path: &Path| places.may_belong_to_a_program(path) && !others.use_folder(path);
    for parent in &places.folders {
        for (name, path) in folders_in(parent) {
            if gone.names.contains(&name) && !others.claim(&name) && free(&path) {
                add(Certainty::Possible, "remains.sameName", &path);
            } else if gone.companies.contains(&name) && !is_reserved(&name) {
                for (inner, path) in folders_in(&path) {
                    if gone.names.contains(&inner) && !others.names.contains(&inner) && free(&path) {
                        add(Certainty::Possible, "remains.sameName", &path);
                    }
                }
            }
        }
    }
    found
}
