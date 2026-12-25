use cleaner_core::commands::code;
use cleaner_core::message::Message;
use cleaner_core::ports::{Elevator, Failure};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR, w};

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: valid handle that is only closed here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn token() -> windows::core::Result<OwnedHandle> {
    let mut t = HANDLE::default();
    // SAFETY: query on the current process with a valid output variable.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)? };
    Ok(OwnedHandle(t))
}

/// SID of the account that uses the window.
pub fn current_sid() -> windows::core::Result<String> {
    let t = token()?;
    let mut bytes = 0;
    // SAFETY: the size is requested and aligned memory reserved; LocalFree frees the text.
    unsafe {
        let _ = GetTokenInformation(t.0, TokenUser, None, 0, &mut bytes);
        let mut buffer = vec![0u64; (bytes as usize).max(size_of::<TOKEN_USER>()).div_ceil(8)];
        GetTokenInformation(t.0, TokenUser, Some(buffer.as_mut_ptr().cast()), bytes, &mut bytes)?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text)?;
        let sid = text.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(sid)
    }
}

pub fn is_admin() -> bool {
    let mut e = TOKEN_ELEVATION::default();
    let mut bytes = 0;
    token().is_ok_and(|t| {
        // SAFETY: the structure matches the requested information.
        unsafe {
            GetTokenInformation(
                t.0,
                TokenElevation,
                Some((&raw mut e).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut bytes,
            )
        }
        .is_ok()
    }) && e.TokenIsElevated != 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Opens this same application as administrator. Windows asks the user for permission.
pub struct Runas;

impl Elevator for Runas {
    fn ask(&self, arguments: &str) -> Result<(), Failure> {
        ask(arguments)
    }
}

fn ask(parameters: &str) -> Result<(), Failure> {
    let error = |e: windows::core::Error| Failure::Other(Message::raw(e.message()));
    let path = std::env::current_exe().map_err(|e| Failure::Other(Message::raw(e.to_string())))?;
    let (path, parameters) = (HSTRING::from(path.as_os_str()), HSTRING::from(parameters));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS as _,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(path.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: the strings live until the end and the returned process is closed on drop.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED as _).is_ok();
        let open_system = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        match open_system {
            Err(e) if e.code() == HRESULT::from(ERROR_CANCELLED) => return Err(Failure::Rejected),
            other => other.map_err(error)?,
        }
        let process_status = OwnedHandle(info.hProcess);
        let mut exit_code = 0;
        WaitForSingleObject(process_status.0, INFINITE);
        GetExitCodeProcess(process_status.0, &mut exit_code).map_err(error)?;
        match exit_code as i32 {
            code::DONE => Ok(()),
            code::NOT_ELEVATED => Err(Failure::Rejected),
            code::NO_HISTORY => Err(Failure::Other(Message::new("errors.elevatedHistory"))),
            code::UNPROTECTED => Err(Failure::Other(Message::new("errors.elevatedUnprotected"))),
            c => Err(Failure::Other(Message::new("errors.elevatedCode").with("code", c))),
        }
    }
}
