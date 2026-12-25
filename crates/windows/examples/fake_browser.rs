//! Stands in for a browser in the tests of closing: a window and nothing else. Copy it with the name and
//! the folder of the browser. `--stubborn` ignores its close button; `--background` has no window.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

unsafe extern "system" fn handle(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Windows calls this function with a window of this program.
    unsafe {
        match message {
            WM_CLOSE if std::env::args().any(|a| a == "--stubborn") => LRESULT(0),
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, message, w, l),
        }
    }
}

fn main() {
    let style = if std::env::args().any(|a| a == "--background") {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_OVERLAPPEDWINDOW | WS_VISIBLE
    };
    // SAFETY: a window with its own class and the usual message loop.
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(handle), lpszClassName: w!("FakeBrowser"), ..Default::default() };
        RegisterClassW(&class);
        CreateWindowExW(
            Default::default(),
            w!("FakeBrowser"),
            w!("Fake browser"),
            style,
            50,
            50,
            300,
            200,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    }
}
