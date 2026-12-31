//! The only place where the core is connected to Windows. A new area is added to `AREAS`.

use cleaner_core::area::{Mode, ReversibleArea};
use cleaner_core::catalog::Catalog;
use cleaner_core::cleanup::{Balance, CleanupRequest};
use cleaner_core::commands::{self, Areas, Command, Recycled, code};
use cleaner_core::engine::Entry;
use cleaner_core::message::Message;
use cleaner_core::ports::{Failure, HistoryStore as _, System, Uninstaller as _};
use cleaner_core::registry::Registry;
use cleaner_core::startup::{Program, Startup};
use cleaner_core::uninstall::{self, Installed, Remain, Removal};
use cleaner_windows::{
    History, RegistryMailbox, Runas, WindowsUninstaller, current_sid, is_admin, refuse_untrusted_links, system,
};
use std::collections::HashMap;
use std::path::PathBuf;

pub use cleaner_windows::{UserPreferences, WindowsApps, WindowsCleaner, open_folder, windows_language};

pub static CATALOG: Catalog = Catalog::WINDOWS;
pub static STARTUP: Startup = Startup::WINDOWS;
pub static REGISTRY: Registry = Registry::WINDOWS;

/// Enough for the largest text on most screens.
const ICON_SIDE: u16 = 64;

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

/// What opens when signing in.
pub fn startup_programs() -> Result<Vec<Program>, Message> {
    for_current_user(|sid, s| STARTUP.programs(sid, s))?
}

/// Installed programs, except this one: it cannot uninstall itself while it is open.
pub fn programs() -> Result<Vec<Installed>, Message> {
    let own = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_string_lossy().to_lowercase()));
    let mut programs = for_current_user(uninstall::of_windows)??;
    programs.retain(|p| p.folder.as_ref().is_none_or(|f| Some(f.to_string_lossy().to_lowercase()) != own));
    Ok(programs)
}

/// The icons of those programs, by identifier. Not all of them have one.
pub fn icons(programs: &[Installed]) -> HashMap<String, Vec<u8>> {
    let icons = for_current_user(|_, s| {
        programs.iter().filter_map(|p| Some((p.id.clone(), uninstall::icon(p, s, ICON_SIDE)?))).collect()
    });
    icons.unwrap_or_default()
}

/// The icons of what opens when signing in, by identifier. Not all of them have one.
pub fn startup_icons(programs: &[Program]) -> HashMap<String, Vec<u8>> {
    for_current_user(|sid, s| STARTUP.icons(programs, sid, s, ICON_SIDE)).unwrap_or_default()
}

/// Opens the uninstaller of a program and waits. Returns whether the program is no longer in the list.
pub fn uninstall(p: &Installed, stopped: &dyn Fn() -> bool) -> Result<bool, Failure> {
    let Removal::Command { program, arguments } = &p.removal else {
        return Err(Failure::Other(Message::new("errors.notSupported")));
    };
    // Any program can change what the others open. Without elevation, it could already do as much by itself.
    if is_admin() && !p.is_protected {
        return Err(Failure::Other(Message::new("errors.uninstallAsAdmin")));
    }
    for_current_user(|_, s| {
        let gone = || !s.registry.exists(p.root, &p.key);
        WindowsUninstaller.run(program, arguments, &gone, stopped).map(|()| gone())
    })
    .map_err(Failure::Other)?
}

/// What a program left. It must have been read before uninstalling it.
pub fn remains(p: &Installed) -> Vec<Remain> {
    for_current_user(|sid, s| uninstall::find(p, &REGISTRY, sid, s)).unwrap_or_default()
}

/// Sends folders to the Recycle Bin. Windows asks for permission once, and only if some need it.
pub fn recycle(folders: &[PathBuf]) -> Recycled {
    match current_sid() {
        Ok(sid) => commands::recycle(&Runas, &WindowsUninstaller, is_admin(), &sid, folders),
        Err(e) => Recycled { left: folders.to_vec(), error: Some(Message::raw(e.message())) },
    }
}

/// Date and time in words, by the clock of this machine.
pub fn local_date(seconds: u64) -> String {
    cleaner_windows::local_time(seconds)
        .map(|t| cleaner_i18n::date(t.year, t.month, t.day, t.hour, t.minute))
        .unwrap_or_default()
}

/// Only the time.
pub fn local_hour(seconds: u64) -> String {
    cleaner_windows::local_time(seconds).map(|t| cleaner_i18n::time(t.hour, t.minute)).unwrap_or_default()
}

/// Only the day.
pub fn local_day(seconds: u64) -> String {
    cleaner_windows::local_time(seconds).map(|t| cleaner_i18n::day(t.year, t.month, t.day)).unwrap_or_default()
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
    if matches!(command, Command::Clean { .. } | Command::Recycle { .. }) && !refuse_untrusted_links() {
        return Some(code::UNPROTECTED);
    }
    let cleaner = WindowsCleaner::for_this_machine();
    let history = History::of_this_machine();
    let done = commands::serve(command, &|sid| system(sid), &history, &cleaner, &RegistryMailbox, &WindowsUninstaller);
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
