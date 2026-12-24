use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// COM iniciado en este hilo mientras alguien lo use.
pub struct Com(bool);

impl Com {
    pub fn iniciar() -> Self {
        // SAFETY: se cierra al soltarse, en este mismo hilo, y solo si se inició aquí.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as _) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: empareja la llamada de `iniciar`; `Rc` impide que cambie de hilo.
            unsafe { CoUninitialize() };
        }
    }
}
