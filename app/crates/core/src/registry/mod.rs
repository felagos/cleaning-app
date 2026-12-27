//! Registry entries and shortcuts that point to something that no longer exists.
//!
//! Only what can be verified is offered: a full path, on a connected drive, that is missing. When in
//! doubt (disconnected drive, network, no access, unclear command) it is not offered.

mod search;

use crate::area::{Mode, Proposal, ReversibleArea, identifier, is_identifier, one_of_each};
use crate::change::{Action, Root, SERVICES, Step};
use crate::message::Message;
use crate::ports::{SysResult, System, SystemError};
use crate::uninstall;
use std::path::PathBuf;

/// Part of the stored identifiers: it cannot be translated.
const PREFIX: &str = "resto";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeftoverKind {
    Uninstallers,
    AppPaths,
    Shortcuts,
    SharedFiles,
    Sounds,
    Help,
    Services,
    /// What a program stored for itself. It is only offered after uninstalling it, not in the general search.
    Settings,
    /// It opened when signing in. In the general search, it belongs to the startup page.
    Startup,
}

impl LeftoverKind {
    /// Those of the general search.
    pub const ALL: [Self; 7] = [
        Self::Services,
        Self::Uninstallers,
        Self::AppPaths,
        Self::Shortcuts,
        Self::SharedFiles,
        Self::Sounds,
        Self::Help,
    ];

    /// Its texts are under `leftovers.<key>`: `title` and `what`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Uninstallers => "uninstallers",
            Self::AppPaths => "appPaths",
            Self::Shortcuts => "shortcuts",
            Self::SharedFiles => "sharedFiles",
            Self::Sounds => "sounds",
            Self::Help => "help",
            Self::Services => "services",
            Self::Settings => "settings",
            Self::Startup => "startup",
        }
    }

    pub fn text_key(self, field: &str) -> String {
        format!("leftovers.{}.{field}", self.key())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The whole key, with everything in it.
    RegKey {
        root: Root,
        key: String,
    },
    RegValue {
        root: Root,
        key: String,
        value: String,
    },
    Shortcut(PathBuf),
    /// A complete service, by its internal name.
    Service(String),
}

#[derive(Clone, Debug)]
pub struct Leftover {
    pub id: String,
    pub kind: LeftoverKind,
    pub name: String,
    /// What is missing from the machine.
    pub missing: String,
    pub target: Target,
}

impl Leftover {
    pub(crate) fn new(kind: LeftoverKind, name: String, missing: String, target: Target) -> Self {
        let source = match &target {
            Target::RegKey { root, key } => format!("{}|{key}", root.fingerprint()),
            Target::RegValue { root, key, value } => format!("{}|{key}|{value}", root.fingerprint()),
            Target::Shortcut(r) => r.display().to_string(),
            Target::Service(n) => format!("servicio|{n}"),
        };
        Self { id: identifier(PREFIX, &source), kind, name, missing, target }
    }

    /// Windows ignores case in keys and paths.
    fn is_same(&self, other: &Self) -> bool {
        let text = |l: &Self| format!("{:?}", l.target).to_lowercase();
        text(self) == text(other)
    }

    pub fn location(&self) -> Message {
        match &self.target {
            Target::RegKey { root, key } | Target::RegValue { root, key, .. } => {
                Message::raw(format!("{}\\{key}", root.short_name()))
            }
            Target::Shortcut(r) => Message::raw(r.display().to_string()),
            Target::Service(n) => Message::new("registry.service").with("name", n),
        }
    }
}

/// Where to look for each thing. Tests use their own keys and folders.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub uninstallers: Vec<(Root, String)>,
    pub paths: Vec<(Root, String)>,
    pub shared_files: Vec<(Root, String)>,
    pub sounds: Vec<(Root, String)>,
    pub help: Vec<(Root, String)>,
    pub shortcuts: Vec<PathBuf>,
    pub services: Option<(Root, String)>,
    /// Where the installed programs are and what they leave.
    pub programs: uninstall::Places,
}

impl Places {
    /// As in `startup`, folders come from keys only an administrator can change.
    fn from_windows(sid: &str, s: &System) -> Self {
        const V: &str = r"Microsoft\Windows\CurrentVersion";
        const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        const MENU: &str = r"Microsoft\Windows\Start Menu";
        let machine = |c: String| (Root::Machine, c);
        let user = |c: String| (Root::User, c);
        let folder = |key: &str, value: &str| s.declared_folder(key, value);
        let mut shortcuts = Vec::new();
        if let Some(p) = folder(&format!("{PROFILES}\\{sid}"), "ProfileImagePath") {
            shortcuts.extend([p.join("Desktop"), p.join(r"AppData\Roaming").join(MENU)]);
        }
        shortcuts.extend(folder(PROFILES, "Public").map(|p| p.join("Desktop")));
        shortcuts.extend(folder(PROFILES, "ProgramData").map(|p| p.join(MENU)));
        Self {
            uninstallers: vec![
                machine(format!(r"SOFTWARE\{V}\Uninstall")),
                machine(format!(r"SOFTWARE\WOW6432Node\{V}\Uninstall")),
                user(format!(r"SOFTWARE\{V}\Uninstall")),
            ],
            // The 32-bit branch is the same one: Windows shares it.
            paths: vec![machine(format!(r"SOFTWARE\{V}\App Paths")), user(format!(r"SOFTWARE\{V}\App Paths"))],
            shared_files: vec![
                machine(format!(r"SOFTWARE\{V}\SharedDLLs")),
                machine(format!(r"SOFTWARE\WOW6432Node\{V}\SharedDLLs")),
            ],
            sounds: vec![user(r"AppEvents\Schemes\Apps".into())],
            help: ["", r"WOW6432Node\"]
                .into_iter()
                .flat_map(|w| ["Help", "HTML Help"].map(|h| machine(format!(r"SOFTWARE\{w}Microsoft\Windows\{h}"))))
                .collect(),
            shortcuts,
            services: Some(machine(SERVICES.into())),
            programs: uninstall::Places::from_windows(sid, s),
        }
    }
}

/// The leftovers area. With no places of its own, it searches those of Windows.
#[derive(Default)]
pub struct Registry(pub Option<Places>);

impl Registry {
    pub const WINDOWS: Self = Self(None);

    pub(crate) fn places(&self, sid: &str, s: &System) -> Places {
        self.0.clone().unwrap_or_else(|| Places::from_windows(sid, s))
    }

    /// Everything that points to something missing, by name. Read only.
    pub fn search(&self, sid: &str, s: &System) -> Vec<Leftover> {
        let mut leftovers = search::search(&self.places(sid, s), s);
        leftovers.sort_by_key(|r| r.name.to_lowercase());
        leftovers
    }
}

impl ReversibleArea for Registry {
    fn command(&self) -> &'static str {
        "--leftovers"
    }

    fn modes(&self) -> &'static [Mode] {
        &[Mode::Remove]
    }

    fn recognizes(&self, id: &str) -> bool {
        is_identifier(PREFIX, id)
    }

    fn removed_label(&self) -> &'static str {
        "history.removedFromRegistry"
    }

    /// They are searched for again, so anything that reappeared is left alone. What an uninstalled program may have
    /// left is looked up with rules of its own, without trusting what the window says about that program.
    fn propose<'a>(
        &'a self,
        _: Mode,
        ids: &'a [String],
        sid: &str,
        system: &'a System,
    ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
        let mut leftovers: Vec<Leftover> = Vec::new();
        let others = uninstall::candidates(&self.places(sid, system).programs, system);
        for r in self.search(sid, system).into_iter().chain(others).filter(|r| ids.contains(&r.id)) {
            // Both searches may find the same thing.
            if !leftovers.iter().any(|l| l.is_same(&r)) {
                leftovers.push(r);
            }
        }
        Box::new(one_of_each(leftovers, |r| &r.id).into_iter().map(|(r, repeated)| {
            let steps =
                if repeated { Err(SystemError::new("errors.sameIdentifier")) } else { remove(&r.target, system) };
            Proposal { steps: steps.map_err(|e| e.reason()), id: r.id, name: r.name }
        }))
    }
}

fn remove(target: &Target, s: &System) -> SysResult<Vec<Step>> {
    let backup = match target {
        Target::RegKey { root, key } => s.back_up_key(*root, key),
        Target::RegValue { root, key, value } => s.back_up_value(*root, key, value),
        Target::Shortcut(path) => s.back_up_shortcut(path),
        Target::Service(name) => s.back_up_service(name),
    }?;
    Ok(vec![Step { backup, action: Action::Remove }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::on_drive;

    /// Changing them would prevent undoing what was already removed.
    #[test]
    fn stored_identifiers_do_not_change() {
        let id = |o| Leftover::new(LeftoverKind::AppPaths, String::new(), String::new(), o).id;
        assert_eq!(id(Target::RegKey { root: Root::User, key: r"A\B".into() }), "resto-754a2431c7122c0a");
        assert_eq!(
            id(Target::RegValue { root: Root::Machine, key: "A".into(), value: "V".into() }),
            "resto-a99ff262f4aaec69"
        );
        assert_eq!(id(Target::Shortcut(on_drive!("x.lnk").into())), "resto-79d49fd4fd9b02da");
        assert_eq!(id(Target::Service("X".into())), "resto-2a40a080a1a74cb1");
    }
}
