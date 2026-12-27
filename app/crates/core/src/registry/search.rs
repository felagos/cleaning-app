//! Finds what points to something missing. Read only, and when in doubt it is not deemed broken.

use super::{Leftover, LeftoverKind, Places, Target};
use crate::change::{RegValue, Root};
use crate::ports::{FileState, System};
use crate::programs::program_of;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn search(places: &Places, s: &System) -> Vec<Leftover> {
    let b = Search(s);
    let mut leftovers = Vec::new();
    for (root, key) in &places.uninstallers {
        b.uninstallers(*root, key, &mut leftovers);
    }
    for (root, key) in &places.paths {
        for name in b.keys(*root, key) {
            let key = format!("{key}\\{name}");
            let Some(path) = b.text(*root, &key, "").map(|t| b.clean_path(&t)) else { continue };
            if b.missing(&path) {
                leftovers.push(Leftover::new(
                    LeftoverKind::AppPaths,
                    name,
                    text(&path),
                    Target::RegKey { root: *root, key },
                ));
            }
        }
    }
    for (root, key) in &places.shared_files {
        for (value, _) in b.values(*root, key) {
            let path = b.clean_path(&value);
            if b.missing(&path) {
                let name = path.file_name().map_or_else(|| value.clone(), |n| n.to_string_lossy().into_owned());
                let target = Target::RegValue { root: *root, key: key.clone(), value };
                leftovers.push(Leftover::new(LeftoverKind::SharedFiles, name, text(&path), target));
            }
        }
    }
    for (root, key) in &places.sounds {
        b.sounds(*root, key, &mut leftovers);
    }
    for (root, key) in &places.help {
        for (value, data) in b.values(*root, key) {
            // The name of the value is the file and its content, the folder.
            let Some(folder) = data.as_text() else { continue };
            let path = b.clean_path(&folder).join(&value);
            if !value.is_empty() && b.missing(&path) {
                let target = Target::RegValue { root: *root, key: key.clone(), value: value.clone() };
                leftovers.push(Leftover::new(LeftoverKind::Help, value, text(&path), target));
            }
        }
    }
    if let Some((root, key)) = &places.services {
        b.services(*root, key, &mut leftovers);
    }
    for folder in &places.shortcuts {
        b.shortcuts(folder, 0, &mut leftovers);
    }
    leftovers
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

struct Search<'a>(&'a System);

impl Search<'_> {
    fn keys(&self, root: Root, key: &str) -> Vec<String> {
        self.0.registry.subkeys(root, key).unwrap_or_default()
    }

    fn values(&self, root: Root, key: &str) -> Vec<(String, RegValue)> {
        self.0.registry.values(root, key).unwrap_or_default()
    }

    fn value(&self, root: Root, key: &str, value: &str) -> Option<RegValue> {
        self.0.registry.read(root, key, value).ok()?
    }

    fn text(&self, root: Root, key: &str, value: &str) -> Option<String> {
        self.value(root, key, value)?.as_text()
    }

    fn number(&self, root: Root, key: &str, value: &str) -> Option<u32> {
        self.value(root, key, value)?.as_number()
    }

    fn status(&self, path: &Path) -> FileState {
        self.0.files.status(path)
    }

    /// True only if it can be stated that it is missing.
    fn missing(&self, path: &Path) -> bool {
        // With no extension, the command was most likely cut short at a space.
        if path.extension().is_none() || self.status(path) != FileState::Missing {
            return false;
        }
        // When a 32-bit program says System32 it actually means SysWOW64.
        let text = path.to_string_lossy().to_lowercase();
        !text.contains(r"\system32\")
            || self.status(Path::new(&text.replace(r"\system32\", r"\syswow64\"))) == FileState::Missing
    }

    fn clean_path(&self, text: &str) -> PathBuf {
        PathBuf::from(self.0.programs.expand(text.trim().trim_matches('"')))
    }

    /// Requires everything the entry mentions to be missing: uninstaller, folder and icon.
    fn uninstallers(&self, root: Root, key: &str, leftovers: &mut Vec<Leftover>) {
        for id in self.keys(root, key) {
            let key = format!("{key}\\{id}");
            let read = |n: &str| self.text(root, &key, n).filter(|t| !t.trim().is_empty());
            let mark = |n: &str| self.number(root, &key, n).is_some_and(|v| v != 0);
            // Windows Installer ones keep their data elsewhere, and system ones are not shown.
            if mark("WindowsInstaller") || mark("SystemComponent") {
                continue;
            }
            let (Some(name), Some(command)) = (read("DisplayName"), read("UninstallString")) else { continue };
            let Some(program) = program_of(&command, &*self.0.programs).filter(|p| self.missing(p)) else { continue };
            let folder_missing =
                read("InstallLocation").is_none_or(|t| self.status(&self.clean_path(&t)) == FileState::Missing);
            let icon_missing = read("DisplayIcon").is_none_or(|t| {
                // The icon may carry a number: "program.exe,0".
                let t =
                    t.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(t.as_str(), |(r, _)| r);
                self.status(&self.clean_path(t)) == FileState::Missing
            });
            if folder_missing && icon_missing {
                let target = Target::RegKey { root, key };
                leftovers.push(Leftover::new(LeftoverKind::Uninstallers, name, text(&program), target));
            }
        }
    }

    /// Only services of programs, necessarily stopped because their file is missing. Drivers, Windows
    /// services, those someone needs and those using an account with a password, which could not be
    /// recovered, are left out.
    fn services(&self, root: Root, key: &str, leftovers: &mut Vec<Leftover>) {
        const OWN_OR_SHARED: [u32; 2] = [0x10, 0x20];
        const INTERACTIVE: u32 = 0x100;
        const ACCOUNTS: [&str; 5] = [
            "localsystem",
            r"nt authority\system",
            r"nt authority\localservice",
            r"nt authority\networkservice",
            r".\localsystem",
        ];
        let names = self.keys(root, key);
        let needed: HashSet<String> = names
            .iter()
            .filter_map(|n| self.value(root, &format!("{key}\\{n}"), "DependOnService"))
            .flat_map(|v| v.as_list())
            .map(|d| d.to_lowercase())
            .collect();
        let windows = self.0.programs.expand("%windir%").to_lowercase() + "\\";
        for n in names {
            let key = format!("{key}\\{n}");
            let service_type = self.number(root, &key, "Type").unwrap_or_default() & !INTERACTIVE;
            if !OWN_OR_SHARED.contains(&service_type) || needed.contains(&n.to_lowercase()) {
                continue;
            }
            let account = self.text(root, &key, "ObjectName").unwrap_or_default().to_lowercase();
            if !ACCOUNTS.contains(&account.as_str()) {
                continue;
            }
            let command = self.text(root, &key, "ImagePath");
            let Some(program) = command.and_then(|t| program_of(&t, &*self.0.programs)).filter(|p| self.missing(p))
            else {
                continue;
            };
            if program.to_string_lossy().to_lowercase().starts_with(&windows) {
                continue;
            }
            // A name starting with @ is a reference to a file, which will be missing here too.
            let visible = self.text(root, &key, "DisplayName").filter(|t| !t.is_empty() && !t.starts_with('@'));
            let name = visible.unwrap_or_else(|| n.clone());
            leftovers.push(Leftover::new(LeftoverKind::Services, name, text(&program), Target::Service(n)));
        }
    }

    fn sounds(&self, root: Root, key: &str, leftovers: &mut Vec<Leftover>) {
        for app in self.keys(root, key) {
            for event in self.keys(root, &format!("{key}\\{app}")) {
                let key = format!("{key}\\{app}\\{event}\\.Current");
                let Some(sound) = self.text(root, &key, "") else { continue };
                let path = self.clean_path(&sound);
                if !sound.trim().is_empty() && self.missing(&path) {
                    let target = Target::RegValue { root, key, value: String::new() };
                    leftovers.push(Leftover::new(LeftoverKind::Sounds, event, text(&path), target));
                }
            }
        }
    }

    fn shortcuts(&self, folder: &Path, depth: u8, leftovers: &mut Vec<Leftover>) {
        const LEVELS: u8 = 6;
        for f in self.0.files.children_of(folder) {
            if f.is_link {
                continue;
            }
            if f.is_folder {
                if depth < LEVELS {
                    self.shortcuts(&f.path, depth + 1, leftovers);
                }
                continue;
            }
            if !f.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                continue;
            }
            // A shortcut with no path points to something else: a Store app, a Windows panel…
            let Some(destination) = self.0.programs.shortcut_target(&f.path) else { continue };
            if self.status(&destination) == FileState::Missing {
                let name = f.path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                leftovers.push(Leftover::new(
                    LeftoverKind::Shortcuts,
                    name,
                    text(&destination),
                    Target::Shortcut(f.path),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Memory, on_drive};

    #[test]
    fn when_in_doubt_it_is_not_missing() {
        let m = Memory::default();
        let s = m.system();
        s.files.restore_shortcut(Path::new(&on_drive!(r"Windows\SysWOW64\cmd.exe").to_lowercase()), b"").unwrap();
        let missing = |r: &str| Search(&s).missing(Path::new(r));
        assert!(missing(on_drive!(r"No\x.exe")) && missing(on_drive!(r"Windows\System32\other.exe")));
        assert!(!missing(on_drive!(r"No\x")), "without an extension it may be cut short");
        assert!(!missing("x.exe"), "without a folder there is no telling where it is");
        assert!(!missing(on_drive!(r"Windows\System32\cmd.exe")), "a 32-bit program means SysWOW64");
        assert!(!missing(&program_of(on_drive!(r"Some thing\remove.bat"), &*s.programs).unwrap().to_string_lossy()));
    }
}
