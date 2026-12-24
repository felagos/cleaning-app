use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// Fecha y hora locales de un instante UTC en segundos.
pub fn fecha_local(segundos: u64) -> String {
    // FILETIME cuenta en unidades de 100 ns desde 1601.
    let t = (segundos + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: estructuras de entrada y salida válidas.
    let hecho = unsafe {
        FileTimeToSystemTime(&ft, &mut utc).and_then(|()| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local))
    };
    if hecho.is_err() {
        return String::new();
    }
    format!("{:02}/{:02}/{} a las {:02}:{:02}", local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute)
}
