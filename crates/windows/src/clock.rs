use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// Local date and time of a UTC instant in seconds.
pub fn local_date(seconds: u64) -> String {
    // FILETIME counts in units of 100 ns since 1601.
    let t = (seconds + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: valid input and output structures.
    let done = unsafe {
        FileTimeToSystemTime(&ft, &mut utc).and_then(|()| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local))
    };
    if done.is_err() {
        return String::new();
    }
    format!("{:02}/{:02}/{} a las {:02}:{:02}", local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute)
}
