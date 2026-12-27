//! Whether two names belong to the same program: "Example Editor 4.2 (x64)" and the folder `ExampleEditor`.

use std::collections::HashSet;

/// They say nothing about whose they are.
const GENERIC: &[&str] = &[
    "app",
    "application",
    "applications",
    "apps",
    "bin",
    "browser",
    "cache",
    "client",
    "common",
    "config",
    "core",
    "data",
    "desktop",
    "driver",
    "drivers",
    "files",
    "game",
    "games",
    "helper",
    "install",
    "installer",
    "launcher",
    "lib",
    "logs",
    "manager",
    "office",
    "player",
    "program",
    "programs",
    "runtime",
    "server",
    "service",
    "settings",
    "setup",
    "shared",
    "software",
    "studio",
    "support",
    "system",
    "temp",
    "tools",
    "unins",
    "uninst",
    "uninstall",
    "uninstaller",
    "update",
    "updater",
    "user",
    "users",
    "win32",
    "win64",
];

const COMPANY_ENDINGS: &[&str] = &[
    "ab",
    "ag",
    "as",
    "bv",
    "co",
    "company",
    "corp",
    "corporation",
    "gmbh",
    "inc",
    "incorporated",
    "limited",
    "llc",
    "ltd",
    "oy",
    "sa",
    "sl",
    "slu",
    "srl",
    "the",
];

pub fn is_generic(name: &str) -> bool {
    name.chars().count() < 3 || GENERIC.contains(&name)
}

fn letters(word: &str) -> String {
    word.to_lowercase().chars().filter(|c| c.is_alphanumeric() || "+#".contains(*c)).collect()
}

/// Neither versions nor architectures nor languages tell programs apart.
fn is_noise(word: &str) -> bool {
    let word = word.to_lowercase();
    let version = word.strip_prefix('v').unwrap_or(&word);
    let is_language = word.len() == 5
        && word.as_bytes()[2] == b'-'
        && word.bytes().enumerate().all(|(i, b)| i == 2 || b.is_ascii_lowercase());
    is_language
        || version.starts_with(|c: char| c.is_ascii_digit())
            && version.chars().all(|c| c.is_ascii_digit() || ".-_".contains(c))
        || ["x64", "x86", "amd64", "arm64", "64-bit", "32-bit", "64bit", "32bit", "version", "-"].contains(&&*word)
}

/// The name with only what sets it apart, to compare it.
pub fn plain(name: &str) -> String {
    let mut depth = 0u32;
    let without_notes: String = name
        .chars()
        .filter(|c| {
            depth += u32::from(*c == '(');
            let keep = depth == 0;
            depth -= u32::from(*c == ')' && depth > 0);
            keep
        })
        .collect();
    // The first word always counts: "7-Zip", "1Password".
    without_notes
        .split_whitespace()
        .enumerate()
        .filter(|(i, w)| *i == 0 || !is_noise(w))
        .map(|(_, w)| letters(w))
        .collect()
}

/// How a company may call its folders.
pub fn of_company(publisher: &str) -> HashSet<String> {
    let words: Vec<String> = publisher
        .split(|c: char| c.is_whitespace() || c == ',')
        .map(letters)
        .filter(|w| !w.is_empty() && !COMPANY_ENDINGS.contains(&&**w))
        .collect();
    let first = words.first().filter(|w| w.chars().count() >= 4).cloned();
    [words.concat()].into_iter().chain(first).filter(|n| !is_generic(n)).collect()
}

/// How a program may call its folders and keys.
pub fn of_program(name: &str, key: &str, companies: &HashSet<String>) -> HashSet<String> {
    let name = plain(name);
    let short = companies.iter().filter_map(|c| name.strip_prefix(c.as_str())).map(Into::into);
    // Windows Installer uses a number as the key.
    let key = (!key.starts_with('{')).then(|| plain(key.trim_end_matches("_is1")));
    short.chain([name.clone()]).chain(key).filter(|n| !is_generic(n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_architectures_do_not_count() {
        for (name, expected) in [
            ("Example Editor 4.2.1 (x64)", "exampleeditor"),
            ("Mozilla Firefox (x64 es-ES)", "mozillafirefox"),
            ("7-Zip 24.08 (x64)", "7zip"),
            ("Notepad++ (64-bit x64)", "notepad++"),
            ("Node.js", "nodejs"),
            ("Tool v3 en-US x64", "tool"),
            ("2048", "2048"),
            ("Niño", "niño"),
        ] {
            assert_eq!(plain(name), expected, "{name}");
        }
    }

    #[test]
    fn a_company_and_its_program_are_told_apart() {
        let mozilla = of_company("Mozilla Corporation");
        assert_eq!(mozilla, HashSet::from(["mozilla".to_string()]));
        let names = of_program("Mozilla Firefox (x64 es-ES)", "Mozilla Firefox 140.0 (x64 es-ES)", &mozilla);
        assert_eq!(names, HashSet::from(["mozillafirefox".into(), "firefox".into()]));
        assert!(of_company("Example Systems, Inc.").contains("example"));
        assert!(of_company("The").is_empty());
        let vague = of_program("Example Launcher", "{0}", &of_company("Example"));
        assert_eq!(vague, HashSet::from(["examplelauncher".into()]), "generic words alone are useless");
    }
}
