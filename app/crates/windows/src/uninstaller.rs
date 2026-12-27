//! Opens the uninstaller of a program, with the rights of the user, and finds out when it is over.

use crate::com::Com;
use crate::recycle::{is_plain_folder, is_there, recycle};
use cleaner_core::message::Message;
use cleaner_core::ports::{Failure, Recycler, Stayed, Uninstaller};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{GetProcessId, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HRESULT, HSTRING, PCWSTR};

pub struct WindowsUninstaller;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: valid handle that is only closed here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Every process with the one that opened it.
fn processes() -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    // SAFETY: the structure declares its size, and the list is closed at the end.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let list = Handle(list);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list.0, &mut e).is_ok();
        while more {
            found.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(list.0, &mut e).is_ok();
        }
    }
    found
}

/// Many uninstallers copy themselves to a temporary folder, open the copy and end. So it follows whatever they open.
#[derive(Default)]
struct Family {
    /// Also those that ended: Windows keeps saying that they opened the others.
    known: HashSet<u32>,
}

impl Family {
    /// Whether any is left running.
    fn is_running(&mut self, processes: &[(u32, u32)]) -> bool {
        loop {
            let before = self.known.len();
            let new = processes.iter().filter(|(_, parent)| self.known.contains(parent)).map(|(id, _)| *id);
            let new: Vec<_> = new.collect();
            self.known.extend(new);
            if self.known.len() == before {
                return processes.iter().any(|(id, _)| self.known.contains(id));
            }
        }
    }
}

/// Opens it as if the user had. If it needs administrator rights, Windows asks for them.
fn open(program: &Path, arguments: &str) -> windows::core::Result<Option<Handle>> {
    let _com = Com::init();
    let (program, arguments) = (HSTRING::from(program.as_os_str()), HSTRING::from(arguments));
    // Opened from its own folder, Windows would not let it be deleted.
    let folder = HSTRING::from(std::env::temp_dir().as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: (SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI) as _,
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the texts live until the end, and the returned process is closed on drop.
    unsafe { ShellExecuteExW(&mut info)? };
    Ok((!info.hProcess.is_invalid()).then(|| Handle(info.hProcess)))
}

impl Uninstaller for WindowsUninstaller {
    fn run(
        &self,
        program: &Path,
        arguments: &str,
        gone: &dyn Fn() -> bool,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Failure> {
        const STEP: Duration = Duration::from_millis(400);
        // For what is opened between the end of one process and the start of the next.
        const PATIENCE: Duration = Duration::from_secs(4);
        // It may still be deleting its files after it leaves the list.
        const FAREWELL: Duration = Duration::from_secs(20);
        let first = open(program, arguments).map_err(|e| match e.code() {
            c if c == HRESULT::from(ERROR_CANCELLED) => Failure::Rejected,
            _ => Failure::Other(Message::raw(e.message())),
        })?;
        let mut family = Family::default();
        if let Some(p) = &first {
            // SAFETY: the handle stays open.
            family.known.insert(unsafe { GetProcessId(p.0) });
        }
        let (mut idle_since, mut gone_since) = (None, None);
        while !stopped() {
            match &first {
                // SAFETY: the handle stays open.
                Some(p) if unsafe { WaitForSingleObject(p.0, STEP.as_millis() as u32) } == WAIT_TIMEOUT => {}
                _ => std::thread::sleep(STEP),
            }
            let running = family.is_running(&processes());
            let now = Instant::now();
            if gone() {
                if !running || now - *gone_since.get_or_insert(now) > FAREWELL {
                    break;
                }
            } else if running {
                idle_since = None;
            } else if now - *idle_since.get_or_insert(now) > PATIENCE {
                break;
            }
        }
        Ok(())
    }
}

impl Recycler for WindowsUninstaller {
    fn recycle(&self, folders: &[PathBuf]) -> Vec<Stayed> {
        recycle(folders)
    }

    fn is_there(&self, folder: &Path) -> bool {
        is_there(folder)
    }
}

/// Shows a folder in Explorer. Nothing that is not a folder is opened.
pub fn open_folder(folder: &Path) {
    if is_plain_folder(folder) {
        let _ = std::process::Command::new("explorer.exe").arg(folder).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn follows_what_an_uninstaller_opens_even_if_it_ended() {
        let mut family = Family { known: HashSet::from([10]) };
        assert!(family.is_running(&[(10, 1), (20, 10), (30, 20), (40, 1)]));
        assert!(family.is_running(&[(30, 20), (40, 1)]), "the copy is still open");
        assert!(!family.is_running(&[(40, 1)]));
    }

    fn cmd() -> PathBuf {
        PathBuf::from(std::env::var("ComSpec").unwrap())
    }

    #[test]
    fn waits_for_the_copy_that_the_first_one_opens() {
        let mark = std::env::temp_dir().join(format!("cleaner-uninstaller-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        // The first one ends at once, and what it opened writes the file two seconds later.
        let arguments = format!(r#"/c start "" /b cmd /c "ping -n 3 127.0.0.1 >nul & echo x> "{}"""#, mark.display());
        let done = WindowsUninstaller.run(&cmd(), &arguments, &|| mark.exists(), &|| false);
        assert!(done.is_ok() && mark.exists());
        std::fs::remove_file(mark).unwrap();
    }

    #[test]
    fn ends_when_it_is_cancelled_or_the_user_says_so() {
        // It ends without removing anything, as when the user cancels it.
        assert!(WindowsUninstaller.run(&cmd(), "/c exit", &|| false, &|| false).is_ok());
        let asked = Cell::new(0);
        let stopped = || asked.replace(asked.get() + 1) > 1;
        assert!(WindowsUninstaller.run(&cmd(), "/c ping -n 4 127.0.0.1 >nul", &|| false, &stopped).is_ok());
        let nowhere = std::env::temp_dir().join("does-not-exist-cleaner.exe");
        let missing = WindowsUninstaller.run(&nowhere, "", &|| false, &|| false);
        assert!(matches!(missing, Err(Failure::Other(_))));
    }
}
