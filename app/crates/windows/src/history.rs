use crate::error::not_found;
use crate::registry::value;
use cleaner_core::area::Mode;
use cleaner_core::cleanup::Balance;
use cleaner_core::engine::{Entry, Outcome, Situation};
use cleaner_core::message::Message;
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

/// What failed, followed by the explanation of Windows.
fn failure(key: &str, e: &Error) -> Message {
    Message::new(key).then(Message::raw(e.message()))
}

/// Stored words. Version 0.1.0 only knows the first two, and takes the third for the first.
const MODES: [(Mode, &str); 3] = [(Mode::Disable, "desactivar"), (Mode::Remove, "quitar"), (Mode::Enable, "activar")];

fn mode_from(text: &str) -> Mode {
    MODES.iter().find(|(_, t)| *t == text).map_or(Mode::Disable, |(m, _)| *m)
}

fn entry(k: &Key, operation: &str, id: &str) -> Entry {
    let text = |n: &str| k.get_string(n).unwrap_or_default();
    Entry {
        operation: operation.into(),
        id: id.into(),
        name: text("Nombre"),
        mode: mode_from(&text("Accion")),
        situation: Situation::from_text(&text("Situacion")),
        date: k.get_u64("Fecha").unwrap_or_default(),
        sid: text("Sid"),
        backups: k.get_value("Copia").map(|v| value(&v).as_list()).unwrap_or_default(),
        note: Message::from_text(&text("Nota")),
        error: Message::from_text(&text("Error")),
    }
}

impl HistoryStore for History {
    fn read(&self) -> Result<Vec<Entry>, Message> {
        let error = |e: Error| failure("errors.historyUnreadable", &e);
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

    fn open(&self, operation: &str, id: &str) -> Result<Entry, Message> {
        let k = self.root.open(self.key(operation, id));
        k.map(|k| entry(&k, operation, id)).map_err(|e| failure("errors.historyUnavailable", &e))
    }

    fn save(&self, e: &Entry) -> Result<(), Message> {
        let write = || {
            let k = self.root.create(self.key(&e.operation, &e.id))?;
            k.set_string("Situacion", e.situation.to_text())?;
            k.set_u64("Fecha", e.date)?;
            k.set_string("Sid", &e.sid)?;
            k.set_string("Nombre", &e.name)?;
            k.set_string("Accion", MODES.iter().find(|(m, _)| *m == e.mode).map_or("", |(_, t)| t))?;
            if !e.backups.is_empty() {
                k.set_multi_string("Copia", &e.backups.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Ok(())
        };
        write().map_err(|e: Error| failure("errors.copyNotSaved", &e))
    }

    fn close(&self, operation: &str, id: &str, outcome: &Outcome) -> Result<(), Message> {
        let write = || {
            let k = self.root.options().read().write().open(self.key(operation, id))?;
            if let Some(n) = &outcome.note {
                k.set_string("Nota", n.to_text())?;
            }
            if let Some(m) = &outcome.error {
                k.set_string("Error", m.to_text())?;
            }
            // Last: this is what marks the change as finished.
            outcome.situation.map_or(Ok(()), |s| k.set_string("Situacion", s.to_text()))
        };
        write().map_err(|e| failure("errors.historyUnavailable", &e))
    }
}

/// The balance of the last cleanup, in `HKLM` for the same reason as the history.
pub struct RegistryMailbox;

impl Mailbox for RegistryMailbox {
    fn leave(&self, operation: &str, b: Balance) -> Result<(), Message> {
        let write = || {
            let k = LOCAL_MACHINE.create(CLEANUP_PATH)?;
            k.set_u64("Bytes", b.bytes)?;
            k.set_u64("Borrados", b.deleted)?;
            k.set_u64("Omitidos", b.skipped)?;
            k.set_string("Operacion", operation)
        };
        write().map_err(|e| Message::raw(e.message()))
    }

    fn collect_balance(&self, operation: &str) -> Result<Balance, Message> {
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
            Ok(_) => Err(Message::new("errors.resultUnreadable")),
            Err(e) => Err(failure("errors.resultUnreadable", &e)),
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
