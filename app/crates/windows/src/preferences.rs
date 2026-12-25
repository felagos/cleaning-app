use cleaner_core::message::Message;
use cleaner_core::preferences::{Language, Preferences, Theme};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows_registry::CURRENT_USER;

/// Next to the history, but in the branch of each user, who can write to it without permission.
const PREFERENCES_PATH: &str = r"SOFTWARE\LimpiadorWindows";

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
            number("AdvancedMode") == 1,
        )
    }

    pub fn save(&self, p: &Preferences) -> Result<(), Message> {
        let write = || {
            let k = CURRENT_USER.create(&self.0)?;
            k.set_string("Language", p.language.map_or("", Language::code))?;
            k.set_string("Theme", p.theme.map_or("", Theme::code))?;
            k.set_u32("TextSize", p.text_size)?;
            k.set_u32("AlwaysShowDetails", p.always_show_details.into())?;
            k.set_u32("AdvancedMode", p.advanced.into())
        };
        write().map_err(|e: windows::core::Error| Message::raw(e.message()))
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
