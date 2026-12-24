use crate::error::not_found;
use crate::registry::value;
use cleaner_core::cleanup::Balance;
use cleaner_core::engine::{Entry, Outcome, Situation};
use cleaner_core::ports::{HistoryStore, Mailbox};
use windows::core::Error;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

// Paths and value names are stored on the user's machine: they cannot be translated.
const HISTORY_PATH: &str = r"SOFTWARE\LimpiadorWindows\Historial";
const CLEANUP_PATH: &str = r"SOFTWARE\LimpiadorWindows\Limpieza";

/// It is in `HKLM`: anyone can read it, but only an administrator can write to it, so a program that
/// is not elevated cannot alter what will be restored.
pub struct History {
    root: &'static Key,
    path: String,
}

impl History {
    pub fn of_this_machine() -> Self {
        Self { root: LOCAL_MACHINE, path: HISTORY_PATH.into() }
    }

    /// Separate history for tests.
    pub fn for_tests(machine: bool, path: &str) -> Self {
        Self { root: if machine { LOCAL_MACHINE } else { CURRENT_USER }, path: path.into() }
    }

    /// Deletes this history. Only tests use it.
    pub fn delete_test_history(self) -> windows::core::Result<()> {
        assert!(self.path != HISTORY_PATH, "the real history is never deleted");
        self.root.remove_tree(&self.path)
    }

    fn key(&self, operation: &str, id: &str) -> String {
        format!("{}\\{operation}\\{id}", self.path)
    }
}

fn entry(k: &Key, operation: &str, id: &str) -> Entry {
    let text = |n: &str| k.get_string(n).unwrap_or_default();
    Entry {
        operation: operation.into(),
        id: id.into(),
        name: text("Nombre"),
        removed: text("Accion") == "quitar",
        situation: Situation::from_text(&text("Situacion")),
        date: k.get_u64("Fecha").unwrap_or_default(),
        sid: text("Sid"),
        backups: k.get_value("Copia").map(|v| value(&v).as_list()).unwrap_or_default(),
        note: text("Nota"),
        error: text("Error"),
    }
}

impl HistoryStore for History {
    fn read(&self) -> Result<Vec<Entry>, String> {
        let error = |e: Error| format!("No se pudo leer el historial. {}", e.message());
        let base = match self.root.open(&self.path) {
            Ok(k) => k,
            Err(e) if not_found(&e) => return Ok(Vec::new()),
            Err(e) => return Err(error(e)),
        };
        let mut entries = Vec::new();
        for operation in base.keys().map_err(error)? {
            let key = base.open(&operation).map_err(error)?;
            for id in key.keys().map_err(error)? {
                entries.push(entry(&key.open(&id).map_err(error)?, &operation, &id));
            }
        }
        entries.sort_by(|a, b| b.operation.cmp(&a.operation).then_with(|| a.id.cmp(&b.id)));
        Ok(entries)
    }

    fn open(&self, operation: &str, id: &str) -> Result<Entry, String> {
        let k = self.root.open(self.key(operation, id));
        k.map(|k| entry(&k, operation, id)).map_err(|e| format!("No se pudo usar el historial. {}", e.message()))
    }

    fn save(&self, e: &Entry) -> Result<(), String> {
        let write = || {
            let k = self.root.create(self.key(&e.operation, &e.id))?;
            k.set_string("Situacion", e.situation.to_text())?;
            k.set_u64("Fecha", e.date)?;
            k.set_string("Sid", &e.sid)?;
            k.set_string("Nombre", &e.name)?;
            k.set_string("Accion", if e.removed { "quitar" } else { "desactivar" })?;
            if !e.backups.is_empty() {
                k.set_multi_string("Copia", &e.backups.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Ok(())
        };
        write().map_err(|e: Error| format!("No se pudo guardar la copia. {}", e.message()))
    }

    fn close(&self, operation: &str, id: &str, outcome: &Outcome) -> Result<(), String> {
        let write = || {
            let k = self.root.options().read().write().open(self.key(operation, id))?;
            if let Some(n) = &outcome.note {
                k.set_string("Nota", n)?;
            }
            if let Some(m) = &outcome.error {
                k.set_string("Error", m)?;
            }
            // Last: this is what marks the change as finished.
            outcome.situation.map_or(Ok(()), |s| k.set_string("Situacion", s.to_text()))
        };
        write().map_err(|e| format!("No se pudo usar el historial. {}", e.message()))
    }
}

/// The balance of the last cleanup, in `HKLM` for the same reason as the history.
pub struct RegistryMailbox;

impl Mailbox for RegistryMailbox {
    fn leave(&self, operation: &str, b: Balance) -> Result<(), String> {
        let write = || {
            let k = LOCAL_MACHINE.create(CLEANUP_PATH)?;
            k.set_u64("Bytes", b.bytes)?;
            k.set_u64("Borrados", b.deleted)?;
            k.set_u64("Omitidos", b.skipped)?;
            k.set_string("Operacion", operation)
        };
        write().map_err(|e| e.message())
    }

    fn collect_balance(&self, operation: &str) -> Result<Balance, String> {
        let read = || {
            let k = LOCAL_MACHINE.open(CLEANUP_PATH)?;
            let balance = Balance {
                bytes: k.get_u64("Bytes")?,
                deleted: k.get_u64("Borrados")?,
                skipped: k.get_u64("Omitidos")?,
            };
            Ok((k.get_string("Operacion")?, balance))
        };
        match read() {
            Ok((o, balance)) if o == operation => Ok(balance),
            Ok(_) => Err("No se pudo leer el resultado.".into()),
            Err(e) => Err(format!("No se pudo leer el resultado. {}", Error::message(&e))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Changing them would make what is already stored impossible to undo.
    #[test]
    fn stored_paths_do_not_change() {
        assert_eq!(HISTORY_PATH, r"SOFTWARE\LimpiadorWindows\Historial");
        assert_eq!(CLEANUP_PATH, r"SOFTWARE\LimpiadorWindows\Limpieza");
    }
}
