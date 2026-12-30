use cleaner_core::message::Message;
use cleaner_core::preferences::{Language, Preferences, Theme};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows_registry::CURRENT_USER;

/// Next to the history, but in the branch of each user, who can write to it without permission.
const PREFERENCES_PATH: &str = r"SOFTWARE\LimpiadorWindows";

/// Names of the values with the bounds of the window.
const WINDOW: [&str; 4] = ["WindowX", "WindowY", "WindowWidth", "WindowHeight"];

pub struct UserPreferences(String);

impl UserPreferences {
    pub fn of_this_user() -> Self {
        Self(PREFERENCES_PATH.into())
    }

    /// Separate place for tests.
    pub fn for_tests(path: &str) -> Self {
        Self(path.into())
    }

    pub fn load(&self) -> Preferences {
        let Ok(k) = CURRENT_USER.open(&self.0) else { return Preferences::default() };
        let text = |n: &str| k.get_string(n).unwrap_or_default();
        let number = |n: &str| k.get_u32(n).unwrap_or_default();
        Preferences::from_stored(
            &text("Language"),
            &text("Theme"),
            number("TextSize"),
            number("AlwaysShowDetails") == 1,
        )
    }

    pub fn save(&self, p: &Preferences) -> Result<(), Message> {
        let write = || {
            let k = CURRENT_USER.create(&self.0)?;
            k.set_string("Language", p.language.map_or("", Language::code))?;
            k.set_string("Theme", p.theme.map_or("", Theme::code))?;
            k.set_u32("TextSize", p.text_size)?;
            k.set_u32("AlwaysShowDetails", p.always_show_details.into())
        };
        write().map_err(|e: windows::core::Error| Message::raw(e.message()))
    }

    /// Where the window was: x, y, width and height, and whether it was maximized.
    pub fn window(&self) -> Option<([i32; 4], bool)> {
        let k = CURRENT_USER.open(&self.0).ok()?;
        let mut bounds = [0; 4];
        for (bound, name) in bounds.iter_mut().zip(WINDOW) {
            *bound = k.get_u32(name).ok()?.cast_signed();
        }
        Some((bounds, k.get_u32("WindowMaximized").is_ok_and(|m| m == 1)))
    }

    /// Losing it only means that the window opens as the first time.
    pub fn save_window(&self, bounds: [i32; 4], maximized: bool) {
        let Ok(k) = CURRENT_USER.create(&self.0) else { return };
        for (bound, name) in bounds.into_iter().zip(WINDOW) {
            let _ = k.set_u32(name, bound.cast_unsigned());
        }
        let _ = k.set_u32("WindowMaximized", maximized.into());
    }

    /// When files were last cleaned up, in seconds since 1970, and how many bytes were freed.
    pub fn last_cleanup(&self) -> Option<(u64, u64)> {
        let k = CURRENT_USER.open(&self.0).ok()?;
        Some((k.get_u64("LastCleanup").ok()?, k.get_u64("LastCleanupBytes").ok()?))
    }

    pub fn save_last_cleanup(&self, date: u64, bytes: u64) {
        let Ok(k) = CURRENT_USER.create(&self.0) else { return };
        let _ = k.set_u64("LastCleanup", date);
        let _ = k.set_u64("LastCleanupBytes", bytes);
    }
}

/// Language in which this user sees Windows, or English if the application does not speak it.
pub fn windows_language() -> Language {
    const PRIMARY: u16 = 0x3ff;
    const SPANISH: u16 = 0x0a;
    // SAFETY: query with no parameters.
    let language = unsafe { GetUserDefaultUILanguage() };
    if language & PRIMARY == SPANISH { Language::Spanish } else { Language::English }
}
