//! Where the icon of a program is.

use super::{Installed, Removal, is_inside, names};
use crate::change::Root;
use crate::ports::{FileState, System};
use std::path::{Path, PathBuf};

/// Reads "program.exe,0": a file and, sometimes, which of its icons it is.
pub(super) fn location(text: &str, s: &System) -> Option<(PathBuf, i32)> {
    let numbered = text.rsplit_once(',').and_then(|(path, n)| Some((path, n.trim().parse().ok()?)));
    let (path, position) = numbered.unwrap_or((text, 0));
    let path = s.programs.expand(path.trim().trim_matches('"'));
    (!path.is_empty()).then(|| (PathBuf::from(path), position))
}

/// Windows Installer writes the number of a product with its characters in another order.
fn packed(product: &str) -> Option<String> {
    let parts: Vec<&str> = product.strip_prefix('{')?.strip_suffix('}')?.split('-').collect();
    let [a, b, c, rest @ ..] = parts.as_slice() else { return None };
    let turned = [a, b, c].into_iter().flat_map(|t| t.chars().rev());
    let rest: Vec<char> = rest.concat().chars().collect();
    Some(turned.chain(rest.chunks(2).flat_map(|pair| pair.iter().rev().copied())).collect())
}

fn of_windows_installer(p: &Installed, s: &System) -> Option<(PathBuf, i32)> {
    let Removal::Command { arguments, .. } = &p.removal else { return None };
    let product = packed(arguments.strip_prefix("/X")?)?;
    [(Root::Machine, r"SOFTWARE\Classes\Installer\Products"), (Root::User, r"SOFTWARE\Microsoft\Installer\Products")]
        .into_iter()
        .find_map(|(root, key)| {
            let icon = s.registry.read(root, &format!("{key}\\{product}"), "ProductIcon").ok()??.as_text()?;
            location(&icon, s)
        })
}

/// Its picture, from the most reliable place to the least.
pub fn icon(p: &Installed, s: &System, side: u16) -> Option<Vec<u8>> {
    let read = |(path, position): (PathBuf, i32)| {
        // Asking for the state first avoids trying a network path.
        let is_there = s.files.status(&path) == FileState::Exists;
        is_there.then(|| s.programs.icon(&path, position, side)).flatten()
    };
    let named_after_it = || {
        let files = s.files.children_of(p.folder.as_deref()?).into_iter().filter(|c| c.is_regular_file && !c.is_link);
        files
            .filter(|c| c.name.to_lowercase().ends_with(".exe"))
            .find(|c| p.names.contains(&names::plain(&c.name[..c.name.len() - 4])))
            .map(|c| (c.path, 0))
    };
    // Those of Windows would show the icon of Windows Installer or of a console.
    let uninstaller = || match &p.removal {
        Removal::Command { program, .. } if !is_inside(program, Path::new(&s.programs.expand("%windir%"))) => {
            Some((program.clone(), 0))
        }
        _ => None,
    };
    p.declared_icon
        .clone()
        .and_then(read)
        .or_else(|| of_windows_installer(p, s).and_then(read))
        .or_else(|| named_after_it().and_then(read))
        .or_else(|| uninstaller().and_then(read))
}
