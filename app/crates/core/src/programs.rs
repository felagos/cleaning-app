//! Commands that open programs, as found in the registry.

use crate::ports::Programs;
use std::path::PathBuf;

/// Program opened by a command. Many entries have spaces in the path and no quotes.
pub fn program_of(command: &str, p: &dyn Programs) -> Option<PathBuf> {
    let command = p.expand(command.trim());
    if let Some(rest) = command.strip_prefix('"') {
        return Some(PathBuf::from(rest.split('"').next()?));
    }
    let lowercase = command.to_ascii_lowercase();
    let end = lowercase
        .match_indices(".exe")
        .map(|(i, t)| i + t.len())
        .find(|end| lowercase[*end..].chars().next().is_none_or(char::is_whitespace))
        .or_else(|| command.find(char::is_whitespace))
        .unwrap_or(command.len());
    Some(PathBuf::from(command[..end].trim_end_matches(',')))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;

    #[test]
    fn finds_the_program_in_every_kind_of_command() {
        for (command, path) in [
            (r#""D:\Steam\steam.exe" -silent"#, r"D:\Steam\steam.exe"),
            (
                r"C:\Program Files\Docker\Docker\Docker Desktop.exe",
                r"C:\Program Files\Docker\Docker\Docker Desktop.exe",
            ),
            (r#"C:\Program Files\P\P.Launcher.exe "----ms:a.exe""#, r"C:\Program Files\P\P.Launcher.exe"),
            (r"C:\a.exe.d\b.exe -x", r"C:\a.exe.d\b.exe"),
            ("rundll32 some.dll", "rundll32"),
            (r"%windir%\system32\x.exe", r"C:\Windows\system32\x.exe"),
        ] {
            assert_eq!(program_of(command, &Memory::default()), Some(PathBuf::from(path)), "{command}");
        }
    }
}
