//! The contract fulfilled by every feature that changes something recoverable.

use crate::change::Step;
use crate::message::Message;
use crate::ports::System;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Disable,
    Remove,
    /// Allow again something that was disabled elsewhere.
    Enable,
}

impl Mode {
    pub(crate) fn to_text(self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Remove => "remove",
            Self::Enable => "enable",
        }
    }

    pub(crate) fn from_text(text: &str) -> Option<Self> {
        [Self::Disable, Self::Remove, Self::Enable].into_iter().find(|m| m.to_text() == text)
    }
}

/// What an area wants to change in one of its items.
pub struct Proposal {
    pub id: String,
    /// For what has no translated name.
    pub name: String,
    /// With no steps, it was already as requested and is left alone. An error is recorded in the history.
    pub steps: Result<Vec<Step>, Message>,
}

/// A feature of the application. It only proposes changes: backing them up, applying them, recording
/// them and undoing them is always up to the [`engine`](crate::engine).
pub trait ReversibleArea: Sync {
    /// Argument that identifies it to the elevated process, such as `--apply`.
    fn command(&self) -> &'static str;

    fn modes(&self) -> &'static [Mode];

    /// Whether an identifier may be one of its own. The elevated process checks this before anything
    /// else, so it must reject whatever it does not know. Two areas cannot recognize the same one.
    fn recognizes(&self, id: &str) -> bool;

    /// How the history describes something of its own that was removed: a translation key.
    fn removed_label(&self) -> &'static str {
        "history.removed"
    }

    /// Looks the items up again and prepares their steps. Only the identifier comes from outside.
    ///
    /// It is an iterator so that each item is backed up right before changing it, once the previous
    /// ones have already been changed.
    fn propose<'a>(
        &'a self,
        mode: Mode,
        ids: &'a [String],
        sid: &str,
        system: &'a System,
    ) -> Box<dyn Iterator<Item = Proposal> + 'a>;
}

/// Stable identifier derived from what sets an item apart. 64-bit FNV-1a: it only tells entries
/// apart, it does not protect anything.
pub fn identifier(prefix: &str, text: &str) -> String {
    let h = text
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{prefix}-{h:016x}")
}

pub fn is_identifier(prefix: &str, text: &str) -> bool {
    text.strip_prefix(prefix)
        .and_then(|t| t.strip_prefix('-'))
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The first of each identifier, and whether it also belongs to another one. As anyone can look for two texts with the
/// same identifier, one that names several things does not say which of them the user chose.
pub(crate) fn one_of_each<T>(items: Vec<T>, id: impl Fn(&T) -> &str) -> Vec<(T, bool)> {
    let mut found: Vec<(T, bool)> = Vec::new();
    for item in items {
        match found.iter_mut().find(|(f, _)| id(f) == id(&item)) {
            Some((_, repeated)) => *repeated = true,
            None => found.push((item, false)),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_of_several_things_is_noticed() {
        let items = vec![("a", 1), ("b", 2), ("a", 3)];
        assert_eq!(one_of_each(items, |i| i.0), [(("a", 1), true), (("b", 2), false)]);
    }

    #[test]
    fn identifiers_are_stable_and_valid() {
        let a = identifier("inicio", "rUsuario|Run|Example");
        assert_eq!(a, identifier("inicio", "rusuario|run|EXAMPLE"));
        assert_ne!(a, identifier("inicio", "rEquipo|Run|Example"));
        assert!(is_identifier("inicio", &a) && !is_identifier("resto", &a));
        assert!(!is_identifier("inicio", r"inicio-..\..\aaaaaaaaaa") && !is_identifier("inicio", "TrkWks"));
        // This is how it is stored in the history of version 0.1.0.
        assert_eq!(identifier("resto", "servicio|X"), "resto-2a40a080a1a74cb1");
    }
}
