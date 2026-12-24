//! Registry entries and shortcuts that point to something that no longer exists.
//!
//! Only what can be verified is offered: a full path, on a connected drive, that is missing. When in
//! doubt (disconnected drive, network, no access, unclear command) it is not offered.

mod search;

use crate::area::{Mode, Proposal, ReversibleArea, identifier, is_identifier};
use crate::change::{Action, Root, SERVICES, Step};
use crate::ports::{SysResult, System};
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
}

impl LeftoverKind {
    pub const ALL: [Self; 7] = [
        Self::Services,
        Self::Uninstallers,
        Self::AppPaths,
        Self::Shortcuts,
        Self::SharedFiles,
        Self::Sounds,
        Self::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Uninstallers => "Programas ya desinstalados",
            Self::AppPaths => "Rutas de programas",
            Self::Shortcuts => "Accesos directos rotos",
            Self::SharedFiles => "Archivos compartidos",
            Self::Sounds => "Sonidos",
            Self::Help => "Archivos de ayuda",
            Self::Services => "Servicios sin programa",
        }
    }

    pub fn what_it_is(self) -> &'static str {
        match self {
            Self::Uninstallers => "Siguen en la lista de aplicaciones instaladas, pero no queda nada de ellos.",
            Self::AppPaths => "Nombres cortos para abrir programas que ya no están.",
            Self::Shortcuts => "Iconos del escritorio y del menú Inicio cuyo programa o archivo falta.",
            Self::SharedFiles => "Cuenta de programas que usan un archivo que ya no existe.",
            Self::Sounds => "Sonidos de Windows cuyo archivo falta.",
            Self::Help => "Ubicaciones de ayudas antiguas que ya no existen.",
            Self::Services => "Restos de programas desinstalados. No pueden arrancar y nada depende de ellos.",
        }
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
    fn new(kind: LeftoverKind, name: String, missing: String, target: Target) -> Self {
        let source = match &target {
            Target::RegKey { root, key } => format!("{}|{key}", root.fingerprint()),
            Target::RegValue { root, key, value } => format!("{}|{key}|{value}", root.fingerprint()),
            Target::Shortcut(r) => r.display().to_string(),
            Target::Service(n) => format!("servicio|{n}"),
        };
        Self { id: identifier(PREFIX, &source), kind, name, missing, target }
    }

    pub fn location(&self) -> String {
        match &self.target {
            Target::RegKey { root, key } | Target::RegValue { root, key, .. } => {
                format!("{}\\{key}", root.short_name())
            }
            Target::Shortcut(r) => r.display().to_string(),
            Target::Service(n) => format!("servicio {n}"),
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
}

impl Places {
    /// As in `startup`, folders come from keys only an administrator can change.
    fn from_windows(sid: &str, s: &System) -> Self {
        const V: &str = r"Microsoft\Windows\CurrentVersion";
        const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        const MENU: &str = r"Microsoft\Windows\Start Menu";
        let machine = |c: String| (Root::Machine, c);
        let user = |c: String| (Root::User, c);
        let folder = |key: &str, value: &str| {
            let text = s.registry.read(Root::Machine, key, value).ok()??.as_text()?;
            Some(PathBuf::from(s.programs.expand(&text)))
        };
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
        }
    }
}

/// The leftovers area. With no places of its own, it searches those of Windows.
#[derive(Default)]
pub struct Registry(pub Option<Places>);

impl Registry {
    pub const WINDOWS: Self = Self(None);

    /// Everything that points to something missing, by name. Read only.
    pub fn search(&self, sid: &str, s: &System) -> Vec<Leftover> {
        let mut leftovers = match &self.0 {
            Some(places) => search::search(places, s),
            None => search::search(&Places::from_windows(sid, s), s),
        };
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
        "Quitado del registro o de los accesos directos"
    }

    /// They are searched for again, so anything that reappeared is left alone.
    fn propose<'a>(
        &'a self,
        _: Mode,
        ids: &'a [String],
        sid: &str,
        system: &'a System,
    ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
        let leftovers = self.search(sid, system).into_iter().filter(|r| ids.contains(&r.id));
        Box::new(leftovers.map(|r| Proposal {
            steps: remove(&r.target, system).map_err(|e| e.reason()),
            id: r.id,
            name: r.name,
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

    /// Changing them would prevent undoing what was already removed.
    #[test]
    fn stored_identifiers_do_not_change() {
        let id = |o| Leftover::new(LeftoverKind::AppPaths, String::new(), String::new(), o).id;
        assert_eq!(id(Target::RegKey { root: Root::User, key: r"A\B".into() }), "resto-754a2431c7122c0a");
        assert_eq!(
            id(Target::RegValue { root: Root::Machine, key: "A".into(), value: "V".into() }),
            "resto-a99ff262f4aaec69"
        );
        assert_eq!(id(Target::Shortcut(r"C:\x.lnk".into())), "resto-abbfdab1696c4ad1");
        assert_eq!(id(Target::Service("X".into())), "resto-2a40a080a1a74cb1");
    }
}
