//! The words of the window. The files in `locales` follow the i18next JSON format: nested keys joined
//! with a dot, `{{name}}` for data, and the endings `_one` and `_other` chosen by `count`.

use cleaner_core::message::{Message, Part};
use cleaner_core::preferences::Language;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

type Table = HashMap<String, String>;

static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    if CURRENT.load(Ordering::Relaxed) == Language::Spanish as u8 { Language::Spanish } else { Language::English }
}

fn flatten(prefix: &str, value: &Value, table: &mut Table) {
    match value {
        Value::Object(children) => {
            for (name, child) in children {
                let key = if prefix.is_empty() { name.clone() } else { format!("{prefix}.{name}") };
                flatten(&key, child, table);
            }
        }
        Value::String(text) => {
            table.insert(prefix.into(), text.clone());
        }
        other => panic!("{prefix} is not a text: {other}"),
    }
}

/// All the texts of a language, by their full key.
pub fn table(language: Language) -> &'static Table {
    static SPANISH: OnceLock<Table> = OnceLock::new();
    static ENGLISH: OnceLock<Table> = OnceLock::new();
    let (cell, text) = match language {
        Language::Spanish => (&SPANISH, include_str!("../locales/es.json")),
        Language::English => (&ENGLISH, include_str!("../locales/en.json")),
    };
    cell.get_or_init(|| {
        let mut table = Table::new();
        // The files are embedded and there is a test that reads them.
        flatten("", &serde_json::from_str(text).expect("valid translations"), &mut table);
        table
    })
}

fn find(key: &str) -> Option<&'static str> {
    table(language()).get(key).or_else(|| table(Language::English).get(key)).map(String::as_str)
}

/// Text without data. Empty if the key does not exist, which the tests prevent.
pub fn text(key: &str) -> &'static str {
    find(key).unwrap_or_default()
}

/// Text with data. `count`, if given, also chooses between singular and plural.
pub fn fill(key: &str, args: &[(&str, String)]) -> String {
    let plural = args.iter().find(|(n, _)| *n == "count").and_then(|(_, n)| {
        // Spanish and English agree here: only 1 is singular.
        find(&format!("{key}_{}", if n == "1" { "one" } else { "other" }))
    });
    interpolate(plural.or_else(|| find(key)).unwrap_or(key), args)
}

/// In a single pass, so that braces inside the data are left alone.
fn interpolate(template: &str, args: &[(&str, String)]) -> String {
    let (mut result, mut rest) = (String::with_capacity(template.len()), template);
    while let Some((before, after)) = rest.split_once("{{") {
        result.push_str(before);
        let Some((name, after)) = after.split_once("}}") else {
            result.push_str("{{");
            rest = after;
            break;
        };
        if let Some((_, value)) = args.iter().find(|(n, _)| *n == name.trim()) {
            result.push_str(value);
        }
        rest = after;
    }
    result.push_str(rest);
    result
}

/// `tr!("key")` is a fixed text; `tr!("key", name = value)` fills in its data.
#[macro_export]
macro_rules! tr {
    ($key:expr) => { $crate::text($key) };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill($key, &[$((stringify!($name), $value.to_string())),+])
    };
}

/// What the core wants to say, in words.
pub fn message(m: &Message) -> String {
    let sentences: Vec<String> = m
        .parts()
        .iter()
        .map(|p| match p {
            Part::Raw(t) => t.clone(),
            Part::Key { key, args } => {
                fill(key, &args.iter().map(|(n, v)| (n.as_str(), v.clone())).collect::<Vec<_>>())
            }
        })
        .collect();
    sentences.join(" ")
}

/// Size in words, with the decimal mark of the language: "6.8 GB".
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut i = 0;
    while value >= 1000.0 && i + 1 < UNITS.len() {
        value /= 1024.0;
        i += 1;
    }
    let number = if value < 10.0 && i > 0 { format!("{value:.1}") } else { format!("{value:.0}") };
    format!("{} {}", number.replace('.', text("format.decimal")), UNITS[i])
}

/// Date and time as each language writes them. Months count from 1 and hours up to 23.
pub fn date(year: u16, month: u16, day: u16, hour: u16, minute: u16) -> String {
    tr!(
        "format.date",
        year = year,
        month = format!("{month:02}"),
        month_name = text(&format!("format.months.{month}")),
        day = day,
        day2 = format!("{day:02}"),
        hour = format!("{hour:02}"),
        hour12 = (hour + 11) % 12 + 1,
        minute = format!("{minute:02}"),
        half = if hour < 12 { "AM" } else { "PM" },
    )
}

/// Time of a day, as each language writes it.
pub fn time(hour: u16, minute: u16) -> String {
    tr!(
        "format.time",
        hour = format!("{hour:02}"),
        hour12 = (hour + 11) % 12 + 1,
        minute = format!("{minute:02}"),
        half = if hour < 12 { "AM" } else { "PM" },
    )
}

/// A day with no time, as each language writes it.
pub fn day(year: u16, month: u16, day: u16) -> String {
    tr!(
        "format.day",
        year = year,
        month = format!("{month:02}"),
        month_name = text(&format!("format.months.{month}")),
        day = day,
        day2 = format!("{day:02}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::Mutex;

    /// The language is shared, so the tests that change it take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn speaking<T>(l: Language, f: impl FnOnce() -> T) -> T {
        let _turn = TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        set_language(l);
        f()
    }

    fn variables(text: &str) -> BTreeSet<&str> {
        text.split("{{").skip(1).map(|t| t.split_once("}}").expect(text).0).collect()
    }

    #[test]
    fn both_languages_say_the_same_things() {
        let (es, en) = (table(Language::Spanish), table(Language::English));
        let keys = |t: &Table| t.keys().cloned().collect::<BTreeSet<_>>();
        let missing: Vec<_> = keys(es).symmetric_difference(&keys(en)).cloned().collect();
        assert!(missing.is_empty(), "only in one language: {missing:?}");
        for (key, text) in es {
            assert!(!text.trim().is_empty() && !en[key].trim().is_empty(), "{key} is empty");
            // Each language orders the date its own way.
            if !["format.date", "format.day", "format.time"].contains(&&**key) {
                assert_eq!(variables(text), variables(&en[key]), "{key}");
            }
            if let Some(base) = key.strip_suffix("_one") {
                assert!(es.contains_key(&format!("{base}_other")), "{base} has no plural");
            }
            // A sentence stays a sentence.
            if key != "format.decimal" {
                assert_eq!(text.ends_with('.'), en[key].ends_with('.'), "final stop in {key}");
            }
        }
    }

    #[test]
    fn data_and_plurals_are_filled_in() {
        let args = [("name", "a {{x}} b".to_string()), ("n", "2".to_string())];
        assert_eq!(interpolate("{{name}}: {{ n }} {{", &args), "a {{x}} b: 2 {{");
        speaking(Language::Spanish, || {
            assert_eq!(tr!("common.items", count = 1), "1 elemento");
            assert_eq!(tr!("common.items", count = 0), "0 elementos");
        });
        speaking(Language::English, || {
            assert_eq!(tr!("common.items", count = 1), "1 item");
            assert_eq!(tr!("common.items", count = 5), "5 items");
        });
    }

    #[test]
    fn messages_join_their_sentences() {
        let m = Message::new("errors.elevatedCode").with("code", 7).then(Message::raw("Access is denied."));
        speaking(Language::English, || {
            assert_eq!(message(&m), "The elevated process ended with code 7. Access is denied.");
        });
        // A key from a later version is better than nothing.
        assert_eq!(message(&Message::new("future.key")), "future.key");
    }

    #[test]
    fn sizes_and_dates_follow_the_language() {
        speaking(Language::Spanish, || {
            assert_eq!(size(0), "0 bytes");
            assert_eq!(size(2048), "2 KB");
            assert_eq!(size(6_800 * 1024 * 1024), "6,6 GB");
            assert_eq!(size(1010 * 1024 * 1024), "1,0 GB");
            assert_eq!(size(25 * 1024 * 1024 * 1024), "25 GB");
            assert_eq!(date(2026, 3, 5, 0, 7), "05/03/2026 a las 00:07");
            assert_eq!(time(13, 5), "13:05");
            assert_eq!(day(2026, 3, 5), "05/03/2026");
        });
        speaking(Language::English, || {
            assert_eq!(size(6_800 * 1024 * 1024), "6.6 GB");
            assert_eq!(date(2026, 3, 5, 0, 7), "Mar 5, 2026 at 12:07 AM");
            assert_eq!(time(13, 5), "1:05 PM");
            assert_eq!(day(2026, 3, 5), "Mar 5, 2026");
            assert_eq!(date(2026, 12, 24, 13, 40), "Dec 24, 2026 at 1:40 PM");
            assert_eq!(date(2026, 1, 1, 12, 0), "Jan 1, 2026 at 12:00 PM");
        });
    }
}
