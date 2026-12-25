//! What each user chooses about the window. It changes nothing on the machine.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Spanish, Self::English];

    pub fn code(self) -> &'static str {
        match self {
            Self::Spanish => "es",
            Self::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    pub fn code(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.code() == code)
    }
}

/// Sizes offered for the text, in percent.
pub const TEXT_SIZES: [u32; 5] = [100, 125, 150, 175, 200];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// `None` is that of Windows. The same goes for the theme.
    pub language: Option<Language>,
    pub theme: Option<Theme>,
    /// One of [`TEXT_SIZES`]. It adds to the text size chosen in Windows.
    pub text_size: u32,
    pub always_show_details: bool,
    /// Advanced mode, with everything that can be disabled.
    pub advanced: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { language: None, theme: None, text_size: TEXT_SIZES[0], always_show_details: false, advanced: false }
    }
}

impl Preferences {
    /// From what is stored. Whatever is missing or not understood takes its initial value.
    pub fn from_stored(language: &str, theme: &str, text_size: u32, always_show_details: bool, advanced: bool) -> Self {
        Self {
            language: Language::from_code(language),
            theme: Theme::from_code(theme),
            text_size: if TEXT_SIZES.contains(&text_size) { text_size } else { TEXT_SIZES[0] },
            always_show_details,
            advanced,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anything_unknown_takes_its_initial_value() {
        assert_eq!(Preferences::from_stored("", "", 0, false, false), Preferences::default());
        assert_eq!(Preferences::from_stored("fr", "blue", 1000, false, false), Preferences::default());
        let p = Preferences::from_stored("es", "dark", 150, true, false);
        assert_eq!((p.language, p.theme, p.text_size), (Some(Language::Spanish), Some(Theme::Dark), 150));
    }
}
