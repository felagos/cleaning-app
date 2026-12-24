//! Services, telemetry and AI features that can be disabled.

mod items;
mod reading;

use crate::area::{Mode, Proposal, ReversibleArea};
use crate::change::{Action, Backup, RegValue, Root, Step};
use crate::engine::START_DISABLED;
use crate::ports::{SysResult, System};

pub use items::CATALOG;
pub use reading::{Reading, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Services,
    Telemetry,
    Ai,
}

impl Category {
    pub const ALL: [Self; 3] = [Self::Services, Self::Telemetry, Self::Ai];

    pub fn key(self) -> &'static str {
        match self {
            Self::Services => "services",
            Self::Telemetry => "telemetry",
            Self::Ai => "ai",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Services => "Servicios",
            Self::Telemetry => "Telemetría",
            Self::Ai => "Funciones de IA",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Services => "Programas que Windows ejecuta en segundo plano y puedes desactivar.",
            Self::Telemetry => "Datos de uso y diagnóstico que Windows recopila o envía.",
            Self::Ai => "Funciones de inteligencia artificial de Windows y sus aplicaciones.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    /// Few people will miss it. The simple mode shows nothing else.
    Low,
    /// It may affect features many people use. Advanced mode only.
    Medium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data {
    Number(u32),
    Text(&'static str),
}

/// A registry value and the data that means "disabled".
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub root: Root,
    pub key: &'static str,
    pub value: &'static str,
    pub disabled: Data,
}

#[derive(Clone, Copy, Debug)]
pub enum Mechanism {
    Service(&'static str),
    /// Full paths of scheduled tasks. Those missing on this machine are ignored.
    Tasks(&'static [&'static str]),
    /// Each group is one setting; it counts as blocked as soon as one of its rules is met.
    Settings {
        groups: &'static [&'static [Rule]],
        /// Windows ships with it disabled when the value does not exist.
        absent_means_disabled: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct CatalogItem {
    pub id: &'static str,
    pub category: Category,
    pub name: &'static str,
    pub what_it_does: &'static str,
    pub what_you_lose: &'static str,
    pub risk: Risk,
    pub mechanism: Mechanism,
}

/// Catalog item with that identifier.
pub fn find(id: &str) -> Option<&'static CatalogItem> {
    CATALOG.iter().find(|e| e.id == id)
}

/// The catalog area. Tests give it other items.
pub struct Catalog(pub &'static [CatalogItem]);

impl Catalog {
    pub const WINDOWS: Self = Self(CATALOG);

    /// Reads every item. Those that do not exist on this machine are left out.
    pub fn read(&self, system: &System) -> Result<Vec<Reading>, String> {
        reading::read(self.0, system)
    }
}

impl ReversibleArea for Catalog {
    fn command(&self) -> &'static str {
        "--apply"
    }

    fn modes(&self) -> &'static [Mode] {
        &[Mode::Disable]
    }

    fn recognizes(&self, id: &str) -> bool {
        self.0.iter().any(|e| e.id == id)
    }

    fn propose<'a>(
        &'a self,
        _: Mode,
        ids: &'a [String],
        _: &str,
        system: &'a System,
    ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
        Box::new(ids.iter().filter_map(|id| self.0.iter().find(|e| e.id == id)).map(|e| Proposal {
            id: e.id.into(),
            name: e.name.into(),
            steps: prepare(e, system).map_err(|e| e.reason()),
        }))
    }
}

impl Data {
    fn value(self) -> RegValue {
        match self {
            Self::Number(n) => RegValue::number(n),
            Self::Text(t) => RegValue::text(t),
        }
    }
}

fn satisfied(rule: &Rule, s: &System, absent_means_disabled: bool) -> SysResult<bool> {
    let current = s.registry.read(rule.root, rule.key, rule.value)?;
    Ok(current.map_or(absent_means_disabled, |v| v == rule.disabled.value()))
}

fn prepare(e: &CatalogItem, s: &System) -> SysResult<Vec<Step>> {
    let mut steps = Vec::new();
    match e.mechanism {
        Mechanism::Service(name) => {
            let current = s.services.status(name)?;
            if current.start_type != START_DISABLED {
                let backup = Backup::Service {
                    name: name.into(),
                    start_type: current.start_type,
                    delayed: current.delayed,
                    running: current.running,
                };
                steps.push(Step { backup, action: Action::Disable });
            }
        }
        Mechanism::Tasks(paths) => {
            for path in paths {
                if s.tasks.enabled(path)? == Some(true) {
                    steps.push(Step { backup: Backup::Task { path: (*path).into() }, action: Action::Disable });
                }
            }
        }
        Mechanism::Settings { groups, absent_means_disabled } => {
            for group in groups {
                let mut blocked = false;
                for rule in *group {
                    blocked |= satisfied(rule, s, absent_means_disabled)?;
                }
                if blocked {
                    continue;
                }
                // The first rule of each group is the one that gets written.
                let r = &group[0];
                steps.push(Step {
                    backup: s.back_up_value(r.root, r.key, r.value)?,
                    action: Action::Write(r.disabled.value()),
                });
            }
        }
    }
    Ok(steps)
}
