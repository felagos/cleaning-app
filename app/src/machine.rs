//! The only place where the core is connected to Windows. A new area is added to `AREAS`.

use cleaner_core::area::{Mode, ReversibleArea};
use cleaner_core::catalog::Catalog;
use cleaner_core::cleanup::{Balance, CleanupRequest};
use cleaner_core::commands::{self, Areas, Command, code};
use cleaner_core::engine::Entry;
use cleaner_core::message::Message;
use cleaner_core::ports::{Failure, HistoryStore as _, System};
use cleaner_core::registry::Registry;
use cleaner_core::startup::Startup;
use cleaner_windows::{History, RegistryMailbox, Runas, current_sid, is_admin, refuse_untrusted_links, system};

pub use cleaner_windows::{UserPreferences, WindowsApps, WindowsCleaner, windows_language};

pub static CATALOG: Catalog = Catalog::WINDOWS;
pub static STARTUP: Startup = Startup::WINDOWS;
pub static REGISTRY: Registry = Registry::WINDOWS;

static AREAS: &Areas = &[&CATALOG, &STARTUP, &REGISTRY];

pub fn area_of(id: &str) -> Option<&'static dyn ReversibleArea> {
    AREAS.iter().copied().find(|a| a.recognizes(id))
}

/// This machine, for the user who opened the window. The closure also gets their SID.
pub fn for_current_user<T>(read: impl FnOnce(&str, &System) -> T) -> Result<T, Message> {
    let sid = current_sid().map_err(|e| Message::raw(e.message()))?;
    Ok(read(&sid, &system(&sid)))
}

pub fn history() -> Result<Vec<Entry>, Message> {
    History::of_this_machine().read()
}

pub fn request_change(area: &dyn ReversibleArea, mode: Mode, operation: &str, ids: &[String]) -> Result<(), Failure> {
    let sid = current_sid().map_err(|e| Failure::Other(Message::raw(e.message())))?;
    commands::request_change(&Runas, area, mode, operation, &sid, ids)
}

pub fn request_undo(references: &[String]) -> Result<(), Failure> {
    commands::request_undo(&Runas, references)
}

pub fn request_cleanup(operation: &str, requests: &[CleanupRequest]) -> Result<Balance, Failure> {
    commands::request_cleanup(&Runas, &RegistryMailbox, operation, requests)
}

/// Date and time in words, by the clock of this machine.
pub fn local_date(seconds: u64) -> String {
    cleaner_windows::local_time(seconds)
        .map(|t| cleaner_i18n::date(t.year, t.month, t.day, t.hour, t.minute))
        .unwrap_or_default()
}

/// Serves a request from the window. Returns `None` if the application was opened normally.
pub fn serve() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !commands::is_request(&args, AREAS) {
        return None;
    }
    let Some(command) = commands::parse_command(&args, AREAS) else { return Some(code::INVALID_COMMAND) };
    if !is_admin() {
        return Some(code::NOT_ELEVATED);
    }
    // Regular users can write to some of these folders and could lead the deletion somewhere else.
    if matches!(command, Command::Clean { .. }) && !refuse_untrusted_links() {
        return Some(code::UNPROTECTED);
    }
    let cleaner = WindowsCleaner::for_this_machine();
    let done = commands::serve(command, &|sid| system(sid), &History::of_this_machine(), &cleaner, &RegistryMailbox);
    Some(if done.is_ok() { code::DONE } else { code::NO_HISTORY })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn areas_do_not_overlap() {
        let commands: HashSet<_> = AREAS.iter().map(|a| a.command()).collect();
        assert_eq!(commands.len(), AREAS.len());
        for id in ["TrkWks", "inicio-0123456789abcdef", "resto-0123456789abcdef"] {
            assert_eq!(AREAS.iter().filter(|a| a.recognizes(id)).count(), 1, "{id}");
        }
        assert!(area_of("WinDefend").is_none());
    }
}
