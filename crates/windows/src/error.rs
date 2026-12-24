use cleaner_core::message::Message;
use cleaner_core::ports::{Cause, SystemError};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, WIN32_ERROR};
use windows::core::{Error, HRESULT};

pub fn is(e: &Error, codes: &[WIN32_ERROR]) -> bool {
    codes.iter().any(|c| e.code() == HRESULT::from(*c))
}

pub fn not_found(e: &Error) -> bool {
    is(e, &[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND])
}

/// For use with `map_err`.
pub fn translate(e: impl Into<Error>) -> SystemError {
    const FROM_WIN32: u32 = 0x8007_0000;
    let e = e.into();
    let code = e.code().0 as u32;
    SystemError {
        cause: if not_found(&e) {
            Cause::NotFound
        } else if is(&e, &[ERROR_ACCESS_DENIED]) {
            Cause::Denied
        } else {
            Cause::Other
        },
        code: if code & 0xffff_0000 == FROM_WIN32 { code & 0xffff } else { code },
        message: Message::raw(e.message()),
    }
}
