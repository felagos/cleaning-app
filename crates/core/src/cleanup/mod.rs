//! Files and traces that can be deleted. What is deleted here cannot be recovered, so:
//!
//! * only the folders in `ZONES` are looked at, never any other;
//! * links to other folders are not followed;
//! * what is in use, or was touched recently where that matters, is skipped;
//! * exactly what was shown gets deleted, not what appeared afterwards.

mod zones;

use crate::change::{from_hex, to_hex};
use crate::ports::Cleaner;
use std::path::{Path, PathBuf};

pub use zones::ZONES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Files,
    Traces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Local,
    LocalLow,
    Roaming,
    Profile,
    ProgramData,
    Windows,
}

#[derive(Clone, Copy, Debug)]
pub enum Filter {
    Everything,
    /// Only files whose name starts and ends like this, ignoring case.
    Named(&'static str, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// Contents of these folders. A `*` segment stands for any subfolder.
    Folders(&'static [(Base, &'static str, Filter)]),
    RecycleBin,
    /// Keys of the user's registry that only hold history.
    Keys(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub id: &'static str,
    pub section: Section,
    pub name: &'static str,
    pub what_it_is: &'static str,
    pub consequence: &'static str,
    /// Windows or the programs create it again on their own. If false, it must be chosen by hand.
    pub regenerates: bool,
    pub advanced: bool,
    /// It is in Windows folders and requires administrator rights.
    pub system: bool,
    /// What was modified less than a day ago is skipped.
    pub skip_recent: bool,
    pub source: Origin,
}

pub fn find(id: &str) -> Option<&'static Zone> {
    ZONES.iter().find(|z| z.id == id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    FilePath(PathBuf),
    /// The file kept in the Recycle Bin and its info file with the original name.
    RecycleBin {
        data_file: PathBuf,
        info_file: PathBuf,
    },
    RegKey(&'static str),
    /// Folder that can only be read when elevated: it is cleaned whole, without knowing its contents.
    WholeZone,
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub target: Target,
    pub name: String,
    /// Where it is or, in the Recycle Bin, where it came from.
    pub location: String,
    pub bytes: u64,
    pub items: u64,
}

#[derive(Clone, Debug)]
pub struct Finding {
    pub zone: &'static Zone,
    /// From largest to smallest.
    pub pieces: Vec<Piece>,
}

impl Finding {
    pub fn bytes(&self) -> u64 {
        self.pieces.iter().map(|p| p.bytes).sum()
    }
}

/// Looks at all the zones at once. It neither deletes nor changes anything.
pub fn analyze(cleaner: &dyn Cleaner, cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<Finding> {
    let mut findings: Vec<Finding> = std::thread::scope(|s| {
        let threads: Vec<_> = ZONES.iter().map(|z| s.spawn(move || cleaner.analyze(z, &|| cancelled()))).collect();
        threads.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    findings.retain(|h| !h.pieces.is_empty());
    findings
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balance {
    pub bytes: u64,
    pub deleted: u64,
    /// In use or protected: left as they were, or halfway if something got locked during the deletion.
    pub skipped: u64,
}

impl Balance {
    pub fn add_up(&mut self, other: Self) {
        self.bytes += other.bytes;
        self.deleted += other.deleted;
        self.skipped += other.skipped;
    }
}

// ---- Elevated request ----------------------------------------------------------------------

/// What is to be deleted in a system zone: all of it or only some paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupRequest {
    pub zone: String,
    pub paths: Option<Vec<PathBuf>>,
}

/// Text to pass it as an argument: `zone` or `zone:path:path`, with the paths in hexadecimal.
pub fn to_argument(requests: &[CleanupRequest]) -> String {
    let parts: Vec<String> = requests
        .iter()
        .map(|e| {
            let mut t = e.zone.clone();
            for r in e.paths.iter().flatten() {
                t.push(':');
                t.push_str(&to_hex(r.to_string_lossy().as_bytes()));
            }
            t
        })
        .collect();
    parts.join(",")
}

pub fn from_argument(text: &str) -> Option<Vec<CleanupRequest>> {
    text.split(',')
        .map(|part| {
            let mut fields = part.split(':');
            let zone = find(fields.next()?).filter(|z| z.system)?;
            let paths: Vec<PathBuf> =
                fields.map(|h| String::from_utf8(from_hex(h)?).ok().map(PathBuf::from)).collect::<Option<_>>()?;
            Some(CleanupRequest { zone: zone.id.into(), paths: (!paths.is_empty()).then_some(paths) })
        })
        .collect()
}

/// Windows ignores case in paths: `C:\Windows` and `C:\WINDOWS` are the same.
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Elevated side. It analyzes again on its own and only deletes what it finds itself, so a path
/// from outside the zone is useless.
pub fn serve(requests: &[CleanupRequest], cleaner: &dyn Cleaner) -> Balance {
    let mut total = Balance::default();
    for e in requests {
        let Some(zone) = find(&e.zone).filter(|z| z.system) else { continue };
        let mut finding = cleaner.analyze(zone, &|| false);
        if let Some(paths) = &e.paths {
            finding
                .pieces
                .retain(|p| matches!(&p.target, Target::FilePath(r) if paths.iter().any(|x| same_path(x, r))));
        }
        total.add_up(cleaner.delete(&finding.pieces));
    }
    total
}

/// Size in words, with a decimal comma: "6,8 GB".
pub fn readable_size(bytes: u64) -> String {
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
    let text = if value < 10.0 && i > 0 { format!("{value:.1}") } else { format!("{value:.0}") };
    format!("{} {}", text.replace('.', ","), UNITS[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_only_accept_system_zones() {
        let e = vec![CleanupRequest { zone: "windows-errors".into(), paths: Some(vec![r"C:\ñ a\b.dmp".into()]) }];
        assert_eq!(from_argument(&to_argument(&e)), Some(e));
        assert_eq!(from_argument("temp"), None, "a user zone is not cleaned when elevated");
        assert_eq!(from_argument("made-up"), None);
        assert_eq!(from_argument("windows-errors:zz"), None);
    }

    #[test]
    fn writes_readable_sizes() {
        assert_eq!(readable_size(0), "0 bytes");
        assert_eq!(readable_size(2048), "2 KB");
        assert_eq!(readable_size(6_800 * 1024 * 1024), "6,6 GB");
        assert_eq!(readable_size(1010 * 1024 * 1024), "1,0 GB");
        assert_eq!(readable_size(25 * 1024 * 1024 * 1024), "25 GB");
    }
}
