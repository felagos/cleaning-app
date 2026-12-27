//! A change and the backup that makes it possible to undo it. The text of the backups is stored on
//! the user's machine: changing its format would prevent undoing what they already did. That is why
//! its words are still in Spanish.

use crate::ports::{SysResult, System, SystemError};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    Machine,
    User,
}

impl Root {
    fn to_text(self) -> &'static str {
        if self == Self::Machine { "equipo" } else { "usuario" }
    }

    fn from_text(text: &str) -> Option<Self> {
        match text {
            "equipo" => Some(Self::Machine),
            "usuario" => Some(Self::User),
            _ => None,
        }
    }

    /// Part of the text the stored identifiers are derived from: it cannot change.
    pub(crate) fn fingerprint(self) -> &'static str {
        if self == Self::Machine { "Equipo" } else { "Usuario" }
    }

    pub fn short_name(self) -> &'static str {
        if self == Self::Machine { "HKLM" } else { "HKCU" }
    }
}

/// Exact type and bytes of a registry value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegValue {
    pub value_type: u32,
    pub bytes: Vec<u8>,
}

impl RegValue {
    pub const TEXT: u32 = 1;
    pub const EXPANDABLE_TEXT: u32 = 2;
    pub const BINARY: u32 = 3;
    pub const NUMBER: u32 = 4;
    pub const LIST: u32 = 7;

    pub fn number(n: u32) -> Self {
        Self { value_type: Self::NUMBER, bytes: n.to_le_bytes().to_vec() }
    }

    pub fn text(t: &str) -> Self {
        Self { value_type: Self::TEXT, bytes: t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
    }

    pub fn binary(bytes: Vec<u8>) -> Self {
        Self { value_type: Self::BINARY, bytes }
    }

    fn units(&self) -> Vec<u16> {
        self.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()
    }

    pub fn as_number(&self) -> Option<u32> {
        (self.value_type == Self::NUMBER).then(|| self.bytes.as_slice().try_into().ok().map(u32::from_le_bytes))?
    }

    pub fn as_text(&self) -> Option<String> {
        if ![Self::TEXT, Self::EXPANDABLE_TEXT].contains(&self.value_type) {
            return None;
        }
        let units = self.units();
        let end = units.iter().rposition(|c| *c != 0).map_or(0, |i| i + 1);
        String::from_utf16(&units[..end]).ok()
    }

    pub fn as_list(&self) -> Vec<String> {
        if self.value_type != Self::LIST {
            return self.as_text().into_iter().collect();
        }
        self.units().split(|c| *c == 0).take_while(|t| !t.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// A key (relative to the one backed up) and its values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyNode {
    pub key: String,
    pub values: Vec<(String, RegValue)>,
}

impl KeyNode {
    fn to_text(&self) -> String {
        let mut t = to_hex(self.key.as_bytes());
        for (name, v) in &self.values {
            t.push_str(&format!("|{}:{}:{}", to_hex(name.as_bytes()), v.value_type, to_hex(&v.bytes)));
        }
        t
    }

    fn from_text(text: &str) -> Option<Self> {
        let read = |h: &str| String::from_utf8(from_hex(h)?).ok();
        let mut parts = text.split('|');
        let key = read(parts.next()?)?;
        let values = parts
            .map(|p| match p.split(':').collect::<Vec<_>>().as_slice() {
                [name, value_type, bytes] => {
                    Some((read(name)?, RegValue { value_type: value_type.parse().ok()?, bytes: from_hex(bytes)? }))
                }
                _ => None,
            })
            .collect::<Option<_>>()?;
        Some(Self { key, values })
    }
}

fn nodes_to_text(nodes: &[KeyNode]) -> String {
    nodes.iter().map(KeyNode::to_text).collect::<Vec<_>>().join(";")
}

fn nodes_from_text(text: &str) -> Option<Vec<KeyNode>> {
    text.split(';').map(KeyNode::from_text).collect()
}

/// Previous state of a part, enough to leave it as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Backup {
    Service {
        name: String,
        start_type: u32,
        delayed: bool,
        running: bool,
    },
    Task {
        path: String,
    },
    RegValue {
        root: Root,
        key: String,
        value: String,
        /// How many segments of the key already existed; we created the rest.
        existing_segments: usize,
        /// Nothing if the value did not exist.
        previous: Option<RegValue>,
    },
    /// A shortcut, with its content.
    Shortcut {
        path: PathBuf,
        bytes: Vec<u8>,
    },
    /// A whole key. Subkeys come after the key that contains them.
    RegKey {
        root: Root,
        key: String,
        content: Vec<KeyNode>,
    },
    /// A complete service, with everything its key stores.
    WholeService {
        name: String,
        content: Vec<KeyNode>,
    },
}

impl Backup {
    pub fn to_text(&self) -> String {
        match self {
            Self::Service { name, start_type, delayed, running } => {
                format!("servicio\t{name}\t{start_type}\t{}\t{}", u8::from(*delayed), u8::from(*running))
            }
            Self::Task { path } => format!("tarea\t{path}"),
            Self::RegValue { root, key, value, existing_segments, previous } => {
                let previous = match previous {
                    None => "ausente".to_string(),
                    Some(v) => format!("{}:{}", v.value_type, to_hex(&v.bytes)),
                };
                format!("valor\t{}\t{key}\t{value}\t{existing_segments}\t{previous}", root.to_text())
            }
            Self::RegKey { root, key, content } => {
                format!("clave\t{}\t{key}\t{}", root.to_text(), nodes_to_text(content))
            }
            Self::WholeService { name, content } => {
                format!("servicio-entero\t{name}\t{}", nodes_to_text(content))
            }
            Self::Shortcut { path, bytes } => format!("archivo\t{}\t{}", path.display(), to_hex(bytes)),
        }
    }

    pub fn from_text(line: &str) -> Option<Self> {
        let fields: Vec<_> = line.split('\t').collect();
        Some(match fields.as_slice() {
            ["servicio", name, start_type, delayed, running] => Self::Service {
                name: (*name).into(),
                start_type: start_type.parse().ok()?,
                delayed: *delayed == "1",
                running: *running == "1",
            },
            ["clave", root, key, nodes] => {
                Self::RegKey { root: Root::from_text(root)?, key: (*key).into(), content: nodes_from_text(nodes)? }
            }
            ["servicio-entero", name, nodes] => {
                Self::WholeService { name: (*name).into(), content: nodes_from_text(nodes)? }
            }
            ["archivo", path, hex] => Self::Shortcut { path: path.into(), bytes: from_hex(hex)? },
            ["tarea", path] => Self::Task { path: (*path).into() },
            ["valor", root, key, value, existing_segments, previous] => Self::RegValue {
                root: Root::from_text(root)?,
                key: (*key).into(),
                value: (*value).into(),
                existing_segments: existing_segments.parse().ok()?,
                previous: match previous.split_once(':') {
                    None if *previous == "ausente" => None,
                    None => return None,
                    Some((value_type, hex)) => {
                        Some(RegValue { value_type: value_type.parse().ok()?, bytes: from_hex(hex)? })
                    }
                },
            },
            _ => return None,
        })
    }
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn from_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return None;
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect()
}

/// What to do with a part once it is backed up.
#[derive(Clone, Debug)]
pub enum Action {
    /// Disable the service or the task.
    Disable,
    /// Write this data to the registry value.
    Write(RegValue),
    /// Delete what was backed up.
    Remove,
}

/// A part to change and how it was.
#[derive(Clone, Debug)]
pub struct Step {
    pub backup: Backup,
    pub action: Action,
}

// ---- Backups -------------------------------------------------------------------------------

/// Where Windows stores the services.
pub const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
const MAX_KEY: usize = 256 * 1024;

/// Backups the areas need to prepare their steps.
impl System {
    fn count_existing_segments(&self, root: Root, key: &str) -> usize {
        let parts: Vec<_> = key.split('\\').collect();
        (1..=parts.len()).rev().find(|n| self.registry.exists(root, &parts[..*n].join("\\"))).unwrap_or(0)
    }

    pub fn back_up_value(&self, root: Root, key: &str, value: &str) -> SysResult<Backup> {
        Ok(Backup::RegValue {
            root,
            key: key.into(),
            value: value.into(),
            existing_segments: self.count_existing_segments(root, key),
            previous: self.registry.read(root, key, value)?,
        })
    }

    fn back_up_nodes(&self, root: Root, key: &str) -> SysResult<Vec<KeyNode>> {
        fn walk(
            s: &System,
            root: Root,
            key: &str,
            rel: &str,
            nodes: &mut Vec<KeyNode>,
            total: &mut usize,
        ) -> SysResult<()> {
            let values = s.registry.values(root, key)?;
            *total += rel.len() + values.iter().map(|(n, v)| n.len() + v.bytes.len()).sum::<usize>();
            if *total > MAX_KEY {
                return Err(SystemError::new("errors.keyTooLarge"));
            }
            nodes.push(KeyNode { key: rel.into(), values });
            for sub in s.registry.subkeys(root, key)? {
                let next_path = if rel.is_empty() { sub.clone() } else { format!("{rel}\\{sub}") };
                walk(s, root, &format!("{key}\\{sub}"), &next_path, nodes, total)?;
            }
            Ok(())
        }
        let mut nodes = Vec::new();
        walk(self, root, key, "", &mut nodes, &mut 0)?;
        Ok(nodes)
    }

    pub fn back_up_key(&self, root: Root, key: &str) -> SysResult<Backup> {
        Ok(Backup::RegKey { root, key: key.into(), content: self.back_up_nodes(root, key)? })
    }

    pub fn back_up_shortcut(&self, path: &Path) -> SysResult<Backup> {
        Ok(Backup::Shortcut { path: path.into(), bytes: self.files.read_shortcut(path)? })
    }

    /// Only if it is stopped: a running one has a program and is not a leftover.
    pub fn back_up_service(&self, name: &str) -> SysResult<Backup> {
        if self.services.status(name)?.running {
            return Err(SystemError::new("errors.serviceRunning"));
        }
        let content = self.back_up_nodes(Root::Machine, &format!("{SERVICES}\\{name}"))?;
        Ok(Backup::WholeService { name: name.into(), content })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::on_drive;

    #[test]
    fn backups_read_back_as_written() {
        let v = |value_type, bytes: &[u8]| RegValue { value_type, bytes: bytes.to_vec() };
        for c in [
            Backup::Service { name: "X".into(), start_type: 2, delayed: true, running: false },
            Backup::Task { path: r"\A b\C".into() },
            Backup::Shortcut { path: on_drive!(r"A b\ñ.lnk").into(), bytes: vec![0, 9, 255] },
            Backup::RegKey {
                root: Root::User,
                key: r"A\B".into(),
                content: vec![
                    KeyNode {
                        key: String::new(),
                        values: vec![(String::new(), v(1, &[0])), ("a|b:c;\t".into(), v(3, &[]))],
                    },
                    KeyNode { key: "Sub".into(), values: vec![] },
                ],
            },
            Backup::RegValue {
                root: Root::Machine,
                key: r"A\B".into(),
                value: "V".into(),
                existing_segments: 1,
                previous: None,
            },
            Backup::RegValue {
                root: Root::User,
                key: "A".into(),
                value: "V".into(),
                existing_segments: 1,
                previous: Some(v(3, &[0, 255, 16])),
            },
        ] {
            assert_eq!(Backup::from_text(&c.to_text()), Some(c));
        }
        assert_eq!(Backup::from_text("servicio\tX"), None);
        assert_eq!(Backup::from_text("valor\tequipo\tA\tV\t1\tgarbage"), None);
    }

    /// Backups stored by version 0.1.0. If this fails, past changes could no longer be undone.
    #[test]
    fn the_stored_format_does_not_change() {
        for line in [
            "servicio\tTrkWks\t2\t0\t1",
            "tarea\t\\Microsoft\\Windows\\Feedback\\Siuf\\DmClient",
            "valor\tequipo\tSOFTWARE\\Microsoft\\appDiagnostics\tValue\t7\t1:41006c006c006f0077000000",
            "valor\tusuario\tSOFTWARE\\Run\tX\t7\tausente",
            "archivo\tC:\\A b\\x.lnk\t00ff",
            "clave\tusuario\tA\\B\t|56:1:4100;537562",
            "servicio-entero\tX\t|54797065:4:10000000;506172616d6574657273",
        ] {
            assert_eq!(Backup::from_text(line).map(|c| c.to_text()).as_deref(), Some(line));
        }
    }

    #[test]
    fn interprets_registry_values() {
        assert_eq!(RegValue::text("ñ").as_text().as_deref(), Some("ñ"));
        assert_eq!(RegValue::number(7).as_number(), Some(7));
        assert_eq!((RegValue::number(7).as_text(), RegValue::text("7").as_number()), (None, None));
        let bytes = "a\0b\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(RegValue { value_type: RegValue::LIST, bytes }.as_list(), ["a", "b"]);
    }
}
