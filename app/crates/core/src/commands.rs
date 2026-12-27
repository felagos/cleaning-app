//! What the window, which is not elevated, asks of the copy of the application that is.

use crate::area::{Mode, ReversibleArea};
use crate::change::{from_hex, to_hex};
use crate::cleanup::{self, Balance, CleanupRequest};
use crate::engine;
use crate::message::Message;
use crate::ports::{Cleaner, Elevator, Failure, HistoryStore, Mailbox, Recycler, System};
use crate::uninstall::Places;
use std::path::PathBuf;

const UNDO: &str = "--undo";
const CLEAN: &str = "--clean";
const RECYCLE: &str = "--recycle";
/// Some margin below the Windows limit for a command line.
const MAX_ARGUMENT: usize = 30_000;

/// How the elevated process ends.
pub mod code {
    pub const DONE: i32 = 0;
    pub const INVALID_COMMAND: i32 = 2;
    pub const NOT_ELEVATED: i32 = 3;
    pub const NO_HISTORY: i32 = 4;
    pub const UNPROTECTED: i32 = 5;
}

/// All the areas of the application.
pub type Areas = [&'static dyn ReversibleArea];

pub enum Command {
    Change {
        area: &'static dyn ReversibleArea,
        mode: Mode,
        operation: String,
        sid: String,
        ids: Vec<String>,
    },
    Undo(Vec<(String, String)>),
    Clean {
        operation: String,
        requests: Vec<CleanupRequest>,
    },
    /// Folders a program left, for the user with that SID.
    Recycle {
        sid: String,
        folders: Vec<PathBuf>,
    },
}

fn is_operation(t: &str) -> bool {
    !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit())
}

fn is_sid(t: &str) -> bool {
    t.starts_with("S-1-") && t.len() < 190 && t[4..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Whether the application was opened to serve a request, valid or not.
pub fn is_request(args: &[String], areas: &Areas) -> bool {
    args.first().is_some_and(|a| [UNDO, CLEAN, RECYCLE].contains(&a.as_str()) || areas.iter().any(|x| x.command() == a))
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
        [RECYCLE, sid, list] if is_sid(sid) => {
            let folder = |h| String::from_utf8(from_hex(h)?).ok().filter(|t| !t.is_empty() && !t.contains('\0'));
            let folders = list.split(',').map(|h| folder(h).map(PathBuf::from)).collect::<Option<_>>()?;
            Some(Command::Recycle { sid: (*sid).into(), folders })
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
        return Err(Failure::Other(Message::new(too_long)));
    }
    elevator.ask(arguments)
}

const TOO_MANY: &str = "errors.tooManyEntries";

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
    let too_long = "errors.tooManyFiles";
    ask(elevator, &format!("{CLEAN} {operation} {list}"), too_long)?;
    mailbox.collect_balance(operation).map_err(Failure::Other)
}

/// How sending folders to the Recycle Bin ended.
#[derive(Debug, Default)]
pub struct Recycled {
    /// Those still in their place.
    pub left: Vec<PathBuf>,
    pub error: Option<Message>,
}

/// Sends them with the rights of the user, and asks for permission only for those that need more. If the window was
/// opened as administrator, all of them go through the other process, the one that refuses untrusted links.
pub fn recycle(
    elevator: &dyn Elevator,
    recycler: &dyn Recycler,
    is_admin: bool,
    sid: &str,
    folders: &[PathBuf],
) -> Recycled {
    let denied: Vec<PathBuf> = if is_admin {
        folders.to_vec()
    } else {
        recycler.recycle(folders).into_iter().filter(|s| s.needs_administrator).map(|s| s.path).collect()
    };
    let mut error = None;
    if !denied.is_empty() {
        let list: Vec<_> = denied.iter().map(|f| to_hex(f.to_string_lossy().as_bytes())).collect();
        if let Err(Failure::Other(m)) = ask(elevator, &format!("{RECYCLE} {sid} {}", list.join(",")), TOO_MANY) {
            error = Some(m);
        }
    }
    // What counts is what is left.
    Recycled { left: folders.iter().filter(|f| recycler.is_there(f)).cloned().collect(), error }
}

// ---- In the elevated process ---------------------------------------------------------------

/// Runs a command that was already checked. `system_for` creates the system of a user.
pub fn serve(
    command: Command,
    system_for: &dyn Fn(&str) -> System,
    store: &dyn HistoryStore,
    cleaner: &dyn Cleaner,
    mailbox: &dyn Mailbox,
    recycler: &dyn Recycler,
) -> Result<(), Message> {
    match command {
        Command::Change { area, mode, operation, sid, ids } => {
            engine::apply(area, mode, &operation, &sid, &ids, &system_for(&sid), store)
        }
        Command::Undo(references) => engine::undo(&references, system_for, store),
        Command::Clean { operation, requests } => mailbox.leave(&operation, cleanup::serve(&requests, cleaner)),
        Command::Recycle { sid, mut folders } => {
            // Any program can ask for this, so the paths are not trusted.
            let places = Places::from_windows(&sid, &system_for(&sid));
            folders.retain(|f| places.may_belong_to_a_program(f));
            recycler.recycle(&folders);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::change::{RegValue, Root};
    use crate::memory::{Memory, on_drive};
    use crate::ports::{Registry as _, Stayed};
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
            vec!["--recycle", SID, "4142,43"],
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
            vec!["--recycle", SID, ""],
            vec!["--recycle", SID, "41,"],
            vec!["--recycle", SID, "zz"],
            vec!["--recycle", SID, "4100"],
            vec!["--recycle", SID, "ff"],
            vec!["--recycle", "x", "41"],
            vec!["--recycle", "41"],
            vec!["--other"],
            vec![],
        ] {
            assert!(parse_command(&args(&bad), AREAS).is_none(), "{bad:?}");
        }
        assert!(is_request(&args(&["--leftovers"]), AREAS) && !is_request(&args(&["--other"]), AREAS));
    }

    /// Remembers what it is asked to send, and sends what it can.
    #[derive(Default)]
    struct Bin {
        there: RefCell<Vec<PathBuf>>,
        protected: Vec<PathBuf>,
        in_use: Vec<PathBuf>,
        asked: RefCell<Vec<PathBuf>>,
    }

    impl Recycler for Bin {
        fn recycle(&self, folders: &[PathBuf]) -> Vec<Stayed> {
            self.asked.borrow_mut().extend_from_slice(folders);
            let stays = |f: &&PathBuf| self.protected.contains(f) || self.in_use.contains(f);
            self.there.borrow_mut().retain(|f| !folders.contains(f) || stays(&f));
            let stayed = folders.iter().filter(stays);
            stayed.map(|f| Stayed { path: f.clone(), needs_administrator: self.protected.contains(f) }).collect()
        }
        fn is_there(&self, folder: &std::path::Path) -> bool {
            self.there.borrow().iter().any(|f| f == folder)
        }
    }

    /// The elevated process, with a machine that has those folders of programs.
    struct Elevated<'a> {
        machine: Memory,
        bin: &'a Bin,
        requests: RefCell<usize>,
    }

    impl Elevator for Elevated<'_> {
        fn ask(&self, arguments: &str) -> Result<(), Failure> {
            struct Unused;
            impl Cleaner for Unused {
                fn analyze(&self, _: &'static cleanup::Zone, _: &dyn Fn() -> bool) -> cleanup::Finding {
                    unreachable!()
                }
                fn delete(&self, _: &[cleanup::Piece], _: &cleanup::Progress) -> Balance {
                    unreachable!()
                }
            }
            impl Mailbox for Unused {
                fn leave(&self, _: &str, _: Balance) -> Result<(), Message> {
                    unreachable!()
                }
                fn collect_balance(&self, _: &str) -> Result<Balance, Message> {
                    unreachable!()
                }
            }
            *self.requests.borrow_mut() += 1;
            let m = &self.machine;
            let command = parse_command(&args(&arguments.split(' ').collect::<Vec<_>>()), AREAS).unwrap();
            serve(command, &|_| m.system(), m, &Unused, &Unused, self.bin).map_err(Failure::Other)
        }
    }

    fn elevated(bin: &Bin) -> Elevated<'_> {
        let machine = Memory::default();
        let programs = RegValue::text(on_drive!("Program Files"));
        machine
            .write(Root::Machine, r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir", &programs)
            .unwrap();
        Elevated { machine, bin, requests: RefCell::default() }
    }

    #[test]
    fn only_folders_that_need_it_are_sent_as_administrator() {
        let [own, denied, used] =
            ["Own", r"Program Files\Año, 1", "Used"].map(|f| PathBuf::from(format!("{}{f}", on_drive!(""))));
        let all = [own, denied.clone(), used.clone()];
        let user = Bin {
            there: RefCell::new(all.to_vec()),
            protected: vec![denied.clone()],
            in_use: vec![used.clone()],
            ..Default::default()
        };
        let administrator = Bin { there: RefCell::new(all.to_vec()), ..Default::default() };
        let e = elevated(&administrator);
        let done = recycle(&e, &user, false, SID, &all);
        assert_eq!(*administrator.asked.borrow(), std::slice::from_ref(&denied));
        assert_eq!(done.left, [denied, used.clone()], "it looks at what is left, not at what it was told");

        assert!(recycle(&e, &user, false, SID, &[used]).error.is_none());
        assert_eq!(*e.requests.borrow(), 1, "being in use does not ask for permission");
        // In a window opened as administrator, nothing is sent from the window itself.
        let before = user.asked.borrow().len();
        recycle(&e, &user, true, SID, &all[..1]);
        assert_eq!((user.asked.borrow().len(), *e.requests.borrow()), (before, 2));
    }

    #[test]
    fn the_elevated_process_does_not_trust_the_folders_it_is_given() {
        let bin = Bin::default();
        let e = elevated(&bin);
        let folders = [
            on_drive!("Windows"),
            on_drive!(r"Windows\System32"),
            on_drive!("Program Files"),
            on_drive!(r"Program Files\Example\..\..\Windows"),
            r"\\server\Example",
            "Example",
            on_drive!(r"Program Files\Example"),
        ];
        recycle(&e, &bin, true, SID, &folders.map(PathBuf::from));
        assert_eq!(*bin.asked.borrow(), [PathBuf::from(on_drive!(r"Program Files\Example"))]);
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
