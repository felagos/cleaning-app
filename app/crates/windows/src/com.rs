use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// COM, initialized on this thread while someone uses it.
pub struct Com(bool);

impl Com {
    pub fn init() -> Self {
        // SAFETY: it is closed on drop, on this same thread, and only if it was initialized here.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as _) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the call in `init`; `Rc` prevents it from changing threads.
            unsafe { CoUninitialize() };
        }
    }
}
