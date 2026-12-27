//! Commands that open programs, as found in the registry.

use crate::change::Root;
use crate::ports::{Programs, System};
use std::path::PathBuf;

/// Program opened by a command and its arguments. Many entries have spaces in the path and no quotes.
pub fn split(command: &str, p: &dyn Programs) -> Option<(PathBuf, String)> {
    let command = p.expand(command.trim());
    if let Some(rest) = command.strip_prefix('"') {
        let (program, arguments) = rest.split_once('"').unwrap_or((rest, ""));
        return Some((PathBuf::from(program), arguments.trim().into()));
    }
    let lowercase = command.to_ascii_lowercase();
    let end = lowercase
        .match_indices(".exe")
        .map(|(i, t)| i + t.len())
        .find(|end| lowercase[*end..].chars().next().is_none_or(char::is_whitespace))
        .or_else(|| command.find(char::is_whitespace))
        .unwrap_or(command.len());
    Some((PathBuf::from(command[..end].trim_end_matches(',')), command[end..].trim().into()))
}

pub fn program_of(command: &str, p: &dyn Programs) -> Option<PathBuf> {
    split(command, p).map(|(program, _)| program)
}

impl System {
    /// Folder declared in a key only an administrator can change, because the elevated process uses it too.
    pub(crate) fn declared_folder(&self, key: &str, value: &str) -> Option<PathBuf> {
        let text = self.registry.read(Root::Machine, key, value).ok()??.as_text()?;
        Some(PathBuf::from(self.programs.expand(&text)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Memory, on_drive};

    #[test]
    fn finds_the_program_in_every_kind_of_command() {
        let quoted = format!(r#""{}" -silent"#, on_drive!(r"Example\example.exe"));
        let odd_arguments = format!(r#"{} "----ms:a.exe""#, on_drive!(r"Some thing\E.Launcher.exe"));
        for (command, path) in [
            (&*quoted, on_drive!(r"Example\example.exe")),
            (on_drive!(r"Some thing\Example\Example App.exe"), on_drive!(r"Some thing\Example\Example App.exe")),
            (&odd_arguments, on_drive!(r"Some thing\E.Launcher.exe")),
            (on_drive!(r"a.exe.d\b.exe -x"), on_drive!(r"a.exe.d\b.exe")),
            ("rundll32 some.dll", "rundll32"),
            (r"%windir%\system32\x.exe", on_drive!(r"Windows\system32\x.exe")),
        ] {
            assert_eq!(program_of(command, &Memory::default()), Some(PathBuf::from(path)), "{command}");
        }
    }

    #[test]
    fn keeps_the_arguments_of_a_command() {
        let quoted = format!(r#""{}" /S  /x"#, on_drive!(r"a b\u.exe"));
        for (command, arguments) in [
            (&*quoted, "/S  /x"),
            (on_drive!(r"a b\u.exe --uninstall -s"), "--uninstall -s"),
            (on_drive!("u.exe"), ""),
            ("MsiExec.exe /I{A}", "/I{A}"),
        ] {
            assert_eq!(split(command, &Memory::default()).unwrap().1, arguments, "{command}");
        }
    }
}
