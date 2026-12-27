//! No file of the application has the path of a machine: neither what runs nor the tests.

use std::path::{Path, PathBuf};

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(folder).unwrap().flatten().map(|f| f.path()) {
        if f.is_dir() {
            files(&f, found);
        } else if f.extension().is_some_and(|e| ["rs", "json", "py", "ps1", "iss"].iter().any(|x| e == *x)) {
            found.push(f);
        }
    }
}

/// A drive letter on its own, followed by a separator.
fn has_drive(line: &str) -> bool {
    let c: Vec<char> = line.chars().collect();
    (0..c.len().saturating_sub(2)).any(|i| {
        let alone = i == 0 || !(c[i - 1].is_alphanumeric() || "_{%\\".contains(c[i - 1]));
        // In a JSON text, `\n` before a colon is not a drive.
        alone && c[i].is_ascii_alphabetic() && c[i + 1] == ':' && matches!(c[i + 2], '\\' | '/')
    })
}

#[test]
fn there_are_no_paths_of_a_machine() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    for folder in ["src", "crates", "examples", "tests", "installer", "assets"] {
        files(&root.join(folder), &mut all);
    }
    assert!(all.len() > 50, "the files were not found");
    let mut found = Vec::new();
    for f in all {
        // The drive of the make-believe machine of the tests.
        let allowed = f.ends_with("crates/core/src/memory.rs");
        let text = std::fs::read_to_string(&f).unwrap();
        let lines = text.lines().enumerate().filter(|(_, l)| has_drive(l));
        found.extend(
            lines
                .filter(|(_, l)| !(allowed && l.contains("concat!")))
                .map(|(n, _)| format!("{}:{}", f.display(), n + 1)),
        );
    }
    assert!(found.is_empty(), "take them from Windows or from `memory::on_drive!`: {found:#?}");
}

#[test]
fn recognizes_a_drive() {
    let drive = |rest: &str| format!("{}:{rest}", 'c');
    assert!(has_drive(&drive(r"\x")) && has_drive(&format!("(r\"{}", drive("/x"))));
    for other in ["https://example.com", r"HKLM:\SOFTWARE", r#"format!("{l}:\\")"#, "a: b"] {
        assert!(!has_drive(other), "{other}");
    }
}
