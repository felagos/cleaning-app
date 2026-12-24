//! What the window, which is not elevated, asks of the copy of the application that is.

use crate::area::{Mode, ReversibleArea};
use crate::cleanup::{self, Balance, CleanupRequest};
use crate::engine;
use crate::ports::{Cleaner, Elevator, Failure, HistoryStore, Mailbox, System};

const UNDO: &str = "--undo";
const CLEAN: &str = "--clean";
/// Some margin below the Windows limit for a command line.
const MAX_ARGUMENT: usize = 30_000;

/// How the elevated process ends.
pub mod code {
    pub const DONE: i32 = 0;
    pub const INVALID_COMMAND: i32 = 2;
    pub const NOT_ELEVATED: i32 = 3;
    pub const NO_HISTORY: i32 = 4;
}

/// All the areas of the application.
pub type Areas = [&'static dyn ReversibleArea];

pub enum Command {
    Change { area: &'static dyn ReversibleArea, mode: Mode, operation: String, sid: String, ids: Vec<String> },
    Undo(Vec<(String, String)>),
    Clean { operation: String, requests: Vec<CleanupRequest> },
}

fn is_operation(t: &str) -> bool {
    !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit())
}

fn is_sid(t: &str) -> bool {
    t.starts_with("S-1-") && t.len() < 190 && t[4..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Whether the application was opened to serve a request, valid or not.
pub fn is_request(args: &[String], areas: &Areas) -> bool {
    args.first().is_some_and(|a| a == UNDO || a == CLEAN || areas.iter().any(|x| x.command() == a))
}

/// What gets here runs elevated, so everything is checked before using it in paths.
pub fn parse_command(args: &[String], areas: &Areas) -> Option<Command> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [UNDO, refs] => refs
            .split(',')
            .map(|r| {
                let (operation, id) = r.split_once('/')?;
                (is_operation(operation) && areas.iter().any(|a| a.recognizes(id)))
                    .then(|| (operation.into(), id.into()))
            })
            .collect::<Option<Vec<_>>>()
            .map(Command::Undo),
        [CLEAN, operation, list] if is_operation(operation) => {
            cleanup::from_argument(list).map(|requests| Command::Clean { operation: (*operation).into(), requests })
        }
        [command, rest @ ..] => {
            let area = *areas.iter().find(|a| a.command() == *command)?;
            // The mode is only given if the area has more than one.
            let (mode, rest) = match (area.modes(), rest) {
                ([only], _) => (*only, rest),
                (several, [mode, rest @ ..]) => (Mode::from_text(mode).filter(|m| several.contains(m))?, rest),
                _ => return None,
            };
            let [operation, sid, ids] = rest else { return None };
            let ids: Vec<String> = ids.split(',').map(Into::into).collect();
            (is_operation(operation) && is_sid(sid) && ids.iter().all(|id| area.recognizes(id)))
                .then(|| Command::Change { area, mode, operation: (*operation).into(), sid: (*sid).into(), ids })
        }
        [] => None,
    }
}

// ---- In the window -------------------------------------------------------------------------

fn ask(elevator: &dyn Elevator, arguments: &str, too_long: &str) -> Result<(), Failure> {
    if arguments.len() > MAX_ARGUMENT {
        return Err(Failure::Other(too_long.into()));
    }
    elevator.ask(arguments)
}

const TOO_MANY: &str = "Hay demasiadas entradas elegidas. Hazlo en varias tandas.";

pub fn request_change(
    elevator: &dyn Elevator,
    area: &dyn ReversibleArea,
    mode: Mode,
    operation: &str,
    sid: &str,
    ids: &[String],
) -> Result<(), Failure> {
    let mode = if area.modes().len() > 1 { format!(" {}", mode.to_text()) } else { String::new() };
    ask(elevator, &format!("{}{mode} {operation} {sid} {}", area.command(), ids.join(",")), TOO_MANY)
}

pub fn request_undo(elevator: &dyn Elevator, references: &[String]) -> Result<(), Failure> {
    ask(elevator, &format!("{UNDO} {}", references.join(",")), TOO_MANY)
}

pub fn request_cleanup(
    elevator: &dyn Elevator,
    mailbox: &dyn Mailbox,
    operation: &str,
    requests: &[CleanupRequest],
) -> Result<Balance, Failure> {
    let list = cleanup::to_argument(requests);
    let too_long = "Hay demasiados archivos del sistema elegidos uno a uno. Marca la categoría entera.";
    ask(elevator, &format!("{CLEAN} {operation} {list}"), too_long)?;
    mailbox.collect_balance(operation).map_err(Failure::Other)
}

// ---- In the elevated process ---------------------------------------------------------------

/// Runs a command that was already checked. `system_for` creates the system of a user.
pub fn serve(
    command: Command,
    system_for: &dyn Fn(&str) -> System,
    store: &dyn HistoryStore,
    cleaner: &dyn Cleaner,
    mailbox: &dyn Mailbox,
) -> Result<(), String> {
    match command {
        Command::Change { area, mode, operation, sid, ids } => {
            engine::apply(area, mode, &operation, &sid, &ids, &system_for(&sid), store)
        }
        Command::Undo(references) => engine::undo(&references, system_for, store),
        Command::Clean { operation, requests } => mailbox.leave(&operation, cleanup::serve(&requests, cleaner)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::registry::Registry;
    use crate::startup::Startup;
    use std::cell::RefCell;

    static AREAS: &Areas = &[&Catalog::WINDOWS, &Startup::WINDOWS, &Registry::WINDOWS];
    const SID: &str = "S-1-5-21-1-2-3-1001";

    fn args(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).into()).collect()
    }

    #[test]
    fn accepts_only_valid_requests() {
        for good in [
            vec!["--apply", "123", SID, "TrkWks,copilot"],
            vec!["--undo", "123/TrkWks,124/copilot,125/inicio-0123456789abcdef,126/resto-0123456789abcdef"],
            vec!["--clean", "123", "windows-temp,windows-update"],
            vec!["--startup", "remove", "123", SID, "inicio-0123456789abcdef"],
            vec!["--leftovers", "123", SID, "resto-0123456789abcdef"],
        ] {
            assert!(parse_command(&args(&good), AREAS).is_some(), "{good:?}");
        }
        for bad in [
            vec!["--apply", "123", SID, "WinDefend"],
            vec!["--apply", "123", SID, "TrkWks,"],
            vec!["--apply", "123", SID, ""],
            vec!["--apply", r"..\x", SID, "TrkWks"],
            vec!["--apply", "123", r"S-1-5\Software", "TrkWks"],
            vec!["--apply", "remove", "123", SID, "TrkWks"],
            vec!["--undo", r"1\2/TrkWks"],
            vec!["--undo", "123/WinDefend"],
            vec!["--undo", ""],
            vec!["--clean", "123", "recycle-bin"],
            vec!["--leftovers", "123", SID, "inicio-0123456789abcdef"],
            vec!["--startup", "remove", "123", SID, "TrkWks"],
            vec!["--startup", "erase", "123", SID, "inicio-0123456789abcdef"],
            vec!["--startup", "123", SID, "inicio-0123456789abcdef"],
            vec!["--clean", "x", "windows-temp"],
            vec!["--other"],
            vec![],
        ] {
            assert!(parse_command(&args(&bad), AREAS).is_none(), "{bad:?}");
        }
        assert!(is_request(&args(&["--leftovers"]), AREAS) && !is_request(&args(&["--other"]), AREAS));
    }

    /// The other process understands what the window writes.
    #[test]
    fn the_window_and_the_elevated_process_agree() {
        struct Spy(RefCell<String>);
        impl Elevator for Spy {
            fn ask(&self, arguments: &str) -> Result<(), Failure> {
                *self.0.borrow_mut() = arguments.into();
                Ok(())
            }
        }
        let e = Spy(RefCell::default());
        for (area, mode, id, text) in [
            (AREAS[0], Mode::Disable, "TrkWks", "--apply 1 S-1-5-21-1-2-3-1001 TrkWks"),
            (
                AREAS[1],
                Mode::Remove,
                "inicio-0123456789abcdef",
                "--startup remove 1 S-1-5-21-1-2-3-1001 inicio-0123456789abcdef",
            ),
            (
                AREAS[2],
                Mode::Remove,
                "resto-0123456789abcdef",
                "--leftovers 1 S-1-5-21-1-2-3-1001 resto-0123456789abcdef",
            ),
        ] {
            assert!(request_change(&e, area, mode, "1", SID, &[id.into()]).is_ok());
            assert_eq!(*e.0.borrow(), text);
            let parts: Vec<String> = text.split(' ').map(Into::into).collect();
            let Some(Command::Change { area: a, mode: m, ids, .. }) = parse_command(&parts, AREAS) else {
                panic!("{text}")
            };
            assert_eq!((a.command(), m, ids), (area.command(), mode, vec![id.to_string()]));
        }
        let many = vec!["resto-0123456789abcdef".to_string(); 2000];
        assert!(matches!(request_change(&e, AREAS[2], Mode::Remove, "1", SID, &many), Err(Failure::Other(_))));
    }
}
