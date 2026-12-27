//! Which applications are open, and closing them.

use cleaner_core::cleanup::App;
use cleaner_core::ports::Apps;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_UNIQUE_PROCESS, RmEndSession, RmRegisterResources, RmShutdown, RmStartSession,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
};
use windows::core::{BOOL, PWSTR};

/// The applications of the user who is signed in. Those of other sessions use other folders.
pub struct WindowsApps;

/// End of the path of its program. Those with only a file name can be installed anywhere.
fn program(b: App) -> &'static str {
    match b {
        App::Brave => r"\bravesoftware\brave-browser\application\brave.exe",
        App::Chrome => r"\google\chrome\application\chrome.exe",
        App::Discord => r"\discord.exe",
        App::Edge => r"\microsoft\edge\application\msedge.exe",
        App::Firefox => r"\firefox.exe",
        App::VsCode => r"\code.exe",
    }
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: valid handle that is only closed here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn path_of(p: &Process) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: output memory of our own with its actual size.
    unsafe { QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length) }.ok()?;
    Some(String::from_utf16_lossy(&path[..length as usize]).to_lowercase())
}

fn session_of(id: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: valid output variable.
    unsafe { ProcessIdToSessionId(id, &mut session) }.ok().map(|()| session)
}

/// Identifiers of all its processes, with or without a window.
fn processes(b: App) -> Vec<u32> {
    let end = program(b);
    let file = end.rsplit('\\').next().unwrap_or_default();
    // SAFETY: query with no pointers.
    let ours = session_of(unsafe { GetCurrentProcessId() });
    let mut found = Vec::new();
    // SAFETY: the structure declares its size, and the list is closed at the end.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let list = Process(list);
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list.0, &mut e).is_ok();
        while more {
            let end_of_name = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..end_of_name]);
            let id = e.th32ProcessID;
            if name.eq_ignore_ascii_case(file) && session_of(id) == ours {
                let path = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok().map(Process);
                // One that cannot be examined may be it: better to say it is open.
                if path.and_then(|p| path_of(&p)).is_none_or(|p| p.ends_with(end)) {
                    found.push(id);
                }
            }
            more = Process32NextW(list.0, &mut e).is_ok();
        }
    }
    found
}

/// Main windows on the screen of those processes.
pub fn windows_of(ids: &[u32]) -> Vec<HWND> {
    struct Search<'a>(&'a [u32], Vec<HWND>);
    unsafe extern "system" fn add(h: HWND, data: LPARAM) -> BOOL {
        // SAFETY: it is the `Search` below, which lives during the whole enumeration.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut id = 0;
        // SAFETY: queries on a window that Windows has just handed over.
        let main = unsafe {
            GetWindowThreadProcessId(h, Some(&mut id));
            IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).is_err()
        };
        if main && search.0.contains(&id) {
            search.1.push(h);
        }
        true.into()
    }
    let mut search = Search(ids, Vec::new());
    // SAFETY: the function is only called before returning.
    let _ = unsafe { EnumWindows(Some(add), LPARAM(&raw mut search as isize)) };
    search.1
}

/// Asks those without windows to end, as when Windows shuts down. It does not force them.
fn ask_to_end(ids: &[u32]) {
    let who: Vec<RM_UNIQUE_PROCESS> = ids
        .iter()
        .filter_map(|id| {
            let mut p = RM_UNIQUE_PROCESS { dwProcessId: *id, ..Default::default() };
            let (mut a, mut b, mut c) = Default::default();
            // SAFETY: valid outputs; the start date tells the process from a later one with its number.
            unsafe {
                let h = Process(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, *id).ok()?);
                GetProcessTimes(h.0, &mut p.ProcessStartTime, &mut a, &mut b, &mut c).ok()?;
            }
            Some(p)
        })
        .collect();
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    // SAFETY: the session is ended here, and the list lives during the calls.
    unsafe {
        if RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).is_ok() {
            if RmRegisterResources(session, None, Some(&who), None).is_ok() {
                let _ = RmShutdown(session, 0, None);
            }
            let _ = RmEndSession(session);
        }
    }
}

fn wait_until(limit: Duration, done: impl Fn() -> bool) -> bool {
    let end = Instant::now() + limit;
    while !done() {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

impl Apps for WindowsApps {
    fn open(&self, among: &[App]) -> Vec<App> {
        among.iter().copied().filter(|b| !processes(*b).is_empty()).collect()
    }

    fn close(&self, app: App, force: bool) -> bool {
        let gone = || processes(app).is_empty();
        if force {
            for id in processes(app) {
                // SAFETY: the process has just been identified by its path.
                unsafe {
                    if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, id) {
                        let _ = TerminateProcess(Process(h).0, 1);
                    }
                }
            }
            return wait_until(Duration::from_secs(5), gone);
        }
        // Same as its close button, so one with something unsaved can still ask.
        for h in windows_of(&processes(app)) {
            // SAFETY: a message with no data; if the window is already gone, nothing happens.
            let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        if wait_until(Duration::from_secs(8), || windows_of(&processes(app)).is_empty()) {
            if wait_until(Duration::from_secs(3), gone) {
                return true;
            }
            // Only what runs in the background is left. Windows may take long to give up.
            let rest = processes(app);
            std::thread::spawn(move || ask_to_end(&rest));
        }
        wait_until(Duration::from_secs(6), gone)
    }
}
