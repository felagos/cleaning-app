//! What the window needs from Windows and the interface library does not offer.

use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, WM_CLOSE,
};
use windows_reactor::Callback;

thread_local! {
    /// Closing the window now would leave something half done.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// Who asks the user whether to close it anyway.
    static ASK: RefCell<Option<Callback<()>>> = const { RefCell::new(None) };
}

/// A contrast theme of Windows is on.
pub fn high_contrast() -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut info = HIGHCONTRASTW { cbSize: size, ..Default::default() };
    // SAFETY: Windows fills in the structure, whose size it is given.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            Some((&raw mut info).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && info.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// While `busy`, closing the window calls `ask` instead.
pub fn before_closing(busy: bool, ask: Callback<()>) {
    BUSY.set(busy);
    ASK.replace(Some(ask));
}

unsafe extern "system" fn on_message(w: HWND, m: u32, p: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if m == WM_CLOSE && BUSY.get() {
        // Copied first: the call may set another one.
        let ask = ASK.with_borrow(Clone::clone);
        if let Some(ask) = ask {
            ask.call(());
            return LRESULT(0);
        }
    }
    // SAFETY: the same message, passed on.
    unsafe { DefSubclassProc(w, m, p, l) }
}

/// Must be called from the thread of the window.
pub fn watch_closing(window: HWND) {
    // SAFETY: the function is static, and Windows forgets it with the window.
    let _ = unsafe { SetWindowSubclass(window, Some(on_message), 1, 0) };
}
