//! The keys written in the code and those in the translations are the same.

use cleaner_core::catalog::CATALOG;
use cleaner_core::cleanup::ZONES;
use cleaner_core::preferences::Language;
use cleaner_core::registry::LeftoverKind;
use cleaner_i18n::table;
use std::collections::BTreeSet;
use std::path::Path;

fn read_sources(folder: &Path, code: &mut String) {
    for f in std::fs::read_dir(folder).unwrap().flatten() {
        if f.path().is_dir() {
            read_sources(&f.path(), code);
        } else if f.path().extension().is_some_and(|e| e == "rs") {
            code.push_str(&std::fs::read_to_string(f.path()).unwrap());
        }
    }
}

/// Keys with the plural endings removed.
fn known_keys() -> BTreeSet<String> {
    let base = |k: &String| k.trim_end_matches("_one").trim_end_matches("_other").to_string();
    table(Language::English).keys().map(base).collect()
}

/// Keys written whole in the code: texts such as "errors.denied" whose first word is a section.
fn written_keys(known: &BTreeSet<String>) -> BTreeSet<String> {
    let mut code = String::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for folder in ["src", "crates/core/src", "crates/windows/src", "crates/i18n/src"] {
        read_sources(&root.join(folder), &mut code);
    }
    let sections: BTreeSet<&str> = known.iter().map(|k| k.split('.').next().unwrap()).collect();
    code.split('"')
        .filter(|t| t.split_once('.').is_some_and(|(section, rest)| sections.contains(section) && !rest.is_empty()))
        .filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)))
        .map(Into::into)
        .collect()
}

/// Keys built from an identifier.
fn built_keys() -> BTreeSet<String> {
    let catalog = CATALOG.iter().flat_map(|e| ["name", "what", "lose"].map(|f| e.text_key(f)));
    let zones = ZONES.iter().flat_map(|z| ["name", "what", "consequence"].map(|f| z.text_key(f)));
    let leftovers = LeftoverKind::ALL.iter().flat_map(|k| ["title", "what"].map(|f| k.text_key(f)));
    let months = (1..=12).map(|m| format!("format.months.{m}"));
    catalog.chain(zones).chain(leftovers).chain(months).collect()
}

#[test]
fn every_key_has_its_translation() {
    let known = known_keys();
    let used: BTreeSet<_> = written_keys(&known).into_iter().chain(built_keys()).collect();
    let missing: Vec<_> = used.difference(&known).collect();
    assert!(missing.is_empty(), "without translation: {missing:?}");
}

#[test]
fn every_translation_is_used() {
    let known = known_keys();
    let used: BTreeSet<_> = written_keys(&known).into_iter().chain(built_keys()).collect();
    let extra: Vec<_> = known.difference(&used).collect();
    assert!(extra.is_empty(), "no longer used: {extra:?}");
}
