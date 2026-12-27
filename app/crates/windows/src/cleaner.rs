//! Measures and deletes. What is deleted here cannot be recovered.

use crate::browser_history;
use crate::elevation::is_admin;
use crate::removal::{delete_path, refuse_untrusted_links, without_links};
use cleaner_core::cleanup::Base::{Local, LocalLow, Profile, ProgramData, Roaming, Windows};
use cleaner_core::cleanup::Filter::{Everything, Named};
use cleaner_core::cleanup::{App, Balance, Base, Filter, Finding, Origin, Piece, Progress, Target, Zone};
use cleaner_core::ports::Cleaner;
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow, FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_RoamingAppData,
    FOLDERID_Windows, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};
use windows::core::{GUID, HSTRING};
use windows_registry::CURRENT_USER;

/// Cleans inside those base folders.
pub struct WindowsCleaner(pub Bases);

impl WindowsCleaner {
    pub fn for_this_machine() -> Self {
        Self(Bases::from_windows())
    }
}

impl Cleaner for WindowsCleaner {
    fn analyze(&self, zone: &'static Zone, cancelled: &dyn Fn() -> bool) -> Finding {
        analyze_zone(zone, &self.0, cancelled)
    }

    fn delete(&self, pieces: &[Piece], progress: &Progress) -> Balance {
        // The window is not elevated, unless someone opens it as administrator on purpose.
        if is_admin() && !refuse_untrusted_links() {
            return Balance { skipped: pieces.iter().map(|p| p.items.max(1)).sum(), ..Default::default() };
        }
        delete(pieces, progress)
    }
}

/// Base folders, without links in their path. In tests they all point to a folder of their own.
#[derive(Clone, Debug)]
pub struct Bases(Vec<(Base, PathBuf)>);

impl Bases {
    pub fn from_windows() -> Self {
        let all: [(Base, &GUID); 6] = [
            (Local, &FOLDERID_LocalAppData),
            (LocalLow, &FOLDERID_LocalAppDataLow),
            (Roaming, &FOLDERID_RoamingAppData),
            (Profile, &FOLDERID_Profile),
            (ProgramData, &FOLDERID_ProgramData),
            (Windows, &FOLDERID_Windows),
        ];
        Self(all.into_iter().filter_map(|(b, id)| Some((b, without_links(known_folder(id)?)))).collect())
    }

    fn path(&self, base: Base) -> Option<&Path> {
        self.0.iter().find(|(b, _)| *b == base).map(|(_, r)| r.as_path())
    }
}

/// Windows is asked, rather than the environment variables, which another program may alter.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: Windows returns a string of its own, which is copied and freed here.
    unsafe {
        let text = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let path = PathBuf::from(OsString::from_wide(text.as_wide()));
        CoTaskMemFree(Some(text.0.cast()));
        path.is_absolute().then_some(path)
    }
}

const REPARSE_POINT: u32 = 0x400;

fn is_link(m: &Metadata) -> bool {
    m.file_attributes() & REPARSE_POINT != 0
}

/// Actual folders matching a pattern, discarding any link along the way.
fn expand(base: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut paths = vec![base.to_path_buf()];
    for segment in pattern.split('\\').filter(|t| !t.is_empty()) {
        let next_paths: Vec<PathBuf> = if segment == "*" {
            paths.iter().filter_map(|r| fs::read_dir(r).ok()).flatten().flatten().map(|e| e.path()).collect()
        } else {
            paths.iter().map(|r| r.join(segment)).collect()
        };
        paths = next_paths
            .into_iter()
            .filter(|r| fs::symlink_metadata(r).is_ok_and(|m| m.is_dir() && !is_link(&m)))
            .collect();
    }
    paths
}

fn accepts(filter_rule: Filter, name: &str, m: &Metadata) -> bool {
    match filter_rule {
        Everything => true,
        Named(start, end) => {
            let n = name.to_lowercase();
            m.is_file() && n.starts_with(start) && n.ends_with(end)
        }
    }
}

#[derive(Default)]
struct Measure {
    bytes: u64,
    items: u64,
    last_used: Option<SystemTime>,
}

impl Measure {
    /// Adds up a file or a folder with all its contents, without entering links.
    fn add_up(&mut self, path: &Path, m: &Metadata, cancelled: &dyn Fn() -> bool) {
        // The creation date counts: extracting a file usually keeps its modification date.
        for date in [m.modified(), m.created()].into_iter().flatten() {
            self.last_used = self.last_used.max(Some(date));
        }
        if is_link(m) || !m.is_dir() {
            self.items += 1;
            self.bytes += if is_link(m) { 0 } else { m.len() };
            return;
        }
        let Ok(children) = fs::read_dir(path) else { return };
        for child in children.flatten() {
            if cancelled() {
                return;
            }
            // On Windows, `DirEntry` data does not follow links.
            if let Ok(m) = child.metadata() {
                self.add_up(&child.path(), &m, cancelled);
            }
        }
    }
}

fn measure_path(path: &Path, cancelled: &dyn Fn() -> bool) -> Measure {
    let mut measure = Measure::default();
    if let Ok(m) = fs::symlink_metadata(path) {
        measure.add_up(path, &m, cancelled);
    }
    measure
}

const MIN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

fn recent(measure: &Measure) -> bool {
    // A future date is treated as recent too.
    measure.last_used.is_none_or(|f| f.elapsed().map_or(true, |t| t < MIN_AGE))
}

fn analyze_folders(
    zone: &'static Zone,
    bases: &Bases,
    folders: &[(Base, &str, Filter)],
    cancelled: &dyn Fn() -> bool,
) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut no_access = false;
    for (base, pattern, filter_rule) in folders {
        let Some(base) = bases.path(*base) else { continue };
        for folder in expand(base, pattern) {
            let entries = match fs::read_dir(&folder) {
                Ok(e) => e,
                Err(e) => {
                    no_access |= e.kind() == io::ErrorKind::PermissionDenied;
                    continue;
                }
            };
            for entry in entries.flatten() {
                if cancelled() {
                    return pieces;
                }
                let Ok(m) = entry.metadata() else { continue };
                let name = entry.file_name().to_string_lossy().into_owned();
                if !accepts(*filter_rule, &name, &m) {
                    continue;
                }
                let path = entry.path();
                let mut measure = Measure::default();
                measure.add_up(&path, &m, cancelled);
                if zone.skip_recent && recent(&measure) {
                    continue;
                }
                pieces.push(Piece {
                    location: folder.display().to_string(),
                    target: Target::FilePath(path),
                    name,
                    bytes: measure.bytes,
                    items: measure.items,
                });
            }
        }
    }
    if no_access && zone.system {
        pieces.push(Piece {
            target: Target::WholeZone,
            name: String::new(),
            location: String::new(),
            bytes: 0,
            items: 0,
        });
    }
    pieces
}

/// Reads the `$I` info file of the Recycle Bin: original path of the deleted file.
fn original_path(info_file: &[u8]) -> Option<String> {
    let version = u64::from_le_bytes(info_file.get(..8)?.try_into().ok()?);
    // Version 2 adds the length of the name; version 1 uses a fixed space.
    let text = match version {
        1 => info_file.get(24..)?,
        2 => info_file.get(28..)?,
        _ => return None,
    };
    let units: Vec<u16> =
        text.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|c| *c != 0).collect();
    (!units.is_empty()).then(|| String::from_utf16_lossy(&units))
}

fn analyze_recycle_bin(folder: &Path, cancelled: &dyn Fn() -> bool) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if !fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir() && !is_link(&m)) {
        return pieces;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        if cancelled() {
            break;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(suffix) = name.strip_prefix("$I") else { continue };
        let info_file = entry.path();
        let data_file = folder.join(format!("$R{suffix}"));
        if fs::symlink_metadata(&data_file).is_err() {
            continue;
        }
        let original = fs::read(&info_file).ok().and_then(|b| original_path(&b)).unwrap_or(name);
        let measure = measure_path(&data_file, cancelled);
        let (location, name) = original.rsplit_once('\\').unwrap_or(("", &original));
        pieces.push(Piece {
            name: name.into(),
            location: location.into(),
            target: Target::RecycleBin { data_file, info_file },
            bytes: measure.bytes,
            items: measure.items,
        });
    }
    pieces
}

fn recycle_bins() -> Vec<PathBuf> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    let Ok(sid) = crate::elevation::current_sid() else { return Vec::new() };
    // SAFETY: queries with no output pointers.
    let drives = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| drives & (1 << i) != 0)
        .map(|i| format!("{}:\\", char::from(b'A' + i)))
        .filter(|u| [REMOVABLE, FIXED].contains(&unsafe { GetDriveTypeW(&HSTRING::from(u.as_str())) }))
        .map(|u| PathBuf::from(format!("{u}$Recycle.Bin\\{sid}")))
        .collect()
}

fn analyze_keys(keys: &[(&'static str, &'static str)]) -> Vec<Piece> {
    keys.iter()
        .filter_map(|(key, name)| {
            let k = CURRENT_USER.open(key).ok()?;
            let entries = k.values().ok()?.filter(|(n, _)| !n.to_lowercase().starts_with("mrulist")).count();
            (entries > 0).then(|| Piece {
                target: Target::RegKey(key),
                name: (*name).into(),
                location: format!("HKCU\\{key}"),
                bytes: 0,
                items: entries as u64,
            })
        })
        .collect()
}

/// Folders with the profiles of a browser.
fn analyze_browser(browser: App, bases: &Bases) -> Vec<Piece> {
    let (base, pattern) = match browser {
        App::Brave => (Local, r"BraveSoftware\Brave-Browser\User Data\*"),
        App::Chrome => (Local, r"Google\Chrome\User Data\*"),
        App::Edge => (Local, r"Microsoft\Edge\User Data\*"),
        App::Firefox => (Roaming, r"Mozilla\Firefox\Profiles\*"),
        // They have no list of pages visited.
        App::Discord | App::VsCode => return Vec::new(),
    };
    let profiles = bases.path(base).map(|b| expand(b, pattern)).unwrap_or_default();
    profiles.iter().filter_map(|p| browser_history::find(browser, p)).collect()
}

fn analyze_zone(zone: &'static Zone, bases: &Bases, cancelled: &dyn Fn() -> bool) -> Finding {
    let mut pieces = match zone.source {
        Origin::Folders(c) => analyze_folders(zone, bases, c, cancelled),
        Origin::RecycleBin => recycle_bins().iter().flat_map(|p| analyze_recycle_bin(p, cancelled)).collect(),
        Origin::Keys(c) => analyze_keys(c),
        Origin::BrowserHistory(b) => analyze_browser(b, bases),
    };
    pieces.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    Finding { zone, pieces }
}

fn delete_piece(piece: &Piece, progress: &Progress) -> Balance {
    let done = match &piece.target {
        Target::FilePath(r) => delete_path(r, progress),
        // Without its info file it would vanish from the Recycle Bin: that goes after the data.
        Target::RecycleBin { data_file, info_file } => delete_path(data_file, progress).map(|()| {
            let _ = delete_path(info_file, &Progress::default());
        }),
        Target::RegKey(key) => CURRENT_USER.remove_tree(key).map_err(io::Error::from),
        Target::BrowserHistory { browser, profile } => return browser_history::delete(*browser, profile),
        Target::WholeZone => return Balance::default(),
    };
    match done {
        Ok(()) => Balance { bytes: piece.bytes, deleted: piece.items, skipped: 0 },
        // It was already gone: not a failure, but nothing was freed either.
        Err(e) if e.kind() == io::ErrorKind::NotFound => Balance::default(),
        Err(_) => {
            let remaining = match &piece.target {
                Target::FilePath(r) | Target::RecycleBin { data_file: r, .. } => measure_path(r, &|| false),
                _ => Measure { bytes: piece.bytes, items: piece.items, last_used: None },
            };
            Balance {
                bytes: piece.bytes.saturating_sub(remaining.bytes),
                deleted: piece.items.saturating_sub(remaining.items),
                // What was not reached is not something that could not be deleted.
                skipped: if progress.is_stopped() { 0 } else { remaining.items.max(1) },
            }
        }
    }
}

/// Deletes what is given, which must come from an analysis. There is no way back.
pub fn delete(pieces: &[Piece], progress: &Progress) -> Balance {
    let mut total = Balance::default();
    for p in pieces.iter().take_while(|_| !progress.is_stopped()) {
        progress.start_piece(p.items);
        let balance = delete_piece(p, progress);
        progress.finish_piece(balance.bytes);
        total.add_up(balance);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use cleaner_core::cleanup::{CleanupRequest, find, serve};
    use std::fs::File;
    use std::process::Command;

    /// A folder for each test, deleted when it ends.
    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new(name: &str) -> Self {
            let r = std::env::temp_dir().join(format!("cleaner-test-{name}-{}", std::process::id()));
            fs::create_dir_all(&r).unwrap();
            // Short names (8.3) would prevent comparing paths.
            Self(PathBuf::from(fs::canonicalize(r).unwrap().to_string_lossy().trim_start_matches(r"\\?\")))
        }

        fn file(&self, path: &str, bytes: usize) -> PathBuf {
            let r = self.0.join(path);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(&r, vec![1; bytes]).unwrap();
            r
        }

        fn bases(&self) -> Bases {
            Bases([Local, LocalLow, Roaming, Profile, ProgramData, Windows].map(|b| (b, self.0.clone())).to_vec())
        }

        /// Folder link (junction), which a regular user can create.
        fn link(&self, origin_path: &str, to_path: &Path) -> PathBuf {
            let r = self.0.join(origin_path);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            let done = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&r).arg(to_path).output().unwrap();
            assert!(done.status.success());
            r
        }

        fn make_old(&self, path: &Path) {
            use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
            const FOR_FOLDERS: u32 = 0x0200_0000;
            let old = SystemTime::now() - Duration::from_secs(3 * 24 * 3600);
            let f = fs::OpenOptions::new().write(true).custom_flags(FOR_FOLDERS).open(path).unwrap();
            f.set_times(fs::FileTimes::new().set_modified(old).set_created(old)).unwrap();
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn analyze_in(id: &str, c: &Sandbox) -> Finding {
        analyze_zone(find(id).unwrap(), &c.bases(), &|| false)
    }

    #[test]
    fn measures_and_deletes_only_what_was_chosen() {
        let c = Sandbox::new("chosen");
        let large = c.file(r"D3DSCache\large\a.bin", 5000);
        let small = c.file(r"D3DSCache\small.bin", 100);
        let foreign = c.file(r"Documents\important.txt", 50);
        let h = analyze_in("shaders", &c);
        assert_eq!(h.pieces.iter().map(|p| p.bytes).collect::<Vec<_>>(), [5000, 100]);
        assert_eq!(delete(&h.pieces[..1], &Progress::default()), Balance { bytes: 5000, deleted: 1, skipped: 0 });
        assert!(!large.exists() && !large.parent().unwrap().exists());
        assert!(small.exists() && foreign.exists());
        assert!(c.0.join("D3DSCache").exists(), "the cache folder itself is kept");
    }

    #[test]
    fn does_not_follow_links_when_measuring_or_deleting() {
        let c = Sandbox::new("links");
        let treasure = c.file(r"Outside\treasure.txt", 9000);
        let outside = c.0.join("Outside");
        c.link(r"D3DSCache\direct", &outside);
        c.file(r"D3DSCache\normal\x.bin", 10);
        c.link(r"D3DSCache\normal\inside", &outside);
        let h = analyze_in("shaders", &c);
        assert_eq!(h.bytes(), 10, "what is behind the link does not count");
        assert_eq!(delete(&h.pieces, &Progress::default()).skipped, 0);
        assert!(treasure.exists(), "the target of the link is left alone");
        assert_eq!(fs::read_dir(c.0.join("D3DSCache")).unwrap().count(), 0);
    }

    #[test]
    fn skips_a_zone_that_is_a_link() {
        let c = Sandbox::new("root");
        let treasure = c.file(r"Outside\treasure.txt", 9000);
        c.link("D3DSCache", &c.0.join("Outside"));
        assert!(analyze_in("shaders", &c).pieces.is_empty());
        assert!(treasure.exists());
    }

    /// Another program swaps the zone for a link once it has been analyzed.
    #[test]
    fn a_folder_swapped_for_a_link_after_the_analysis_does_not_lead_outside() {
        let c = Sandbox::new("swapped");
        c.file(r"Minidump\file.dmp", 10);
        c.file(r"Minidump\folder\a.dmp", 10);
        let file = c.file(r"Outside\file.dmp", 10);
        let inside = c.file(r"Outside\folder\a.dmp", 10);
        let h = analyze_in("windows-errors", &c);
        assert_eq!(h.pieces.len(), 2);
        fs::remove_dir_all(c.0.join("Minidump")).unwrap();
        c.link("Minidump", &c.0.join("Outside"));
        let b = delete(&h.pieces, &Progress::default());
        assert!(file.exists() && inside.exists(), "nothing outside the zone is touched");
        assert_eq!((b.bytes, b.deleted), (0, 0));
        assert_eq!(fs::read_dir(c.0.join("Outside")).unwrap().count(), 2, "nothing is renamed either");
    }

    #[test]
    fn a_link_higher_up_does_not_lead_outside_either() {
        let c = Sandbox::new("swapped-parent");
        c.file(r"Microsoft\Windows\WER\ReportQueue\report\a.wer", 10);
        let outside = c.file(r"Outside\ReportQueue\report\a.wer", 10);
        let h = analyze_in("windows-errors", &c);
        assert_eq!(h.pieces.len(), 1);
        fs::remove_dir_all(c.0.join(r"Microsoft\Windows\WER")).unwrap();
        c.link(r"Microsoft\Windows\WER", &c.0.join("Outside"));
        assert_eq!(delete(&h.pieces, &Progress::default()).deleted, 0);
        assert!(outside.exists());
    }

    #[test]
    fn a_folder_in_use_is_left_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let c = Sandbox::new("in-use");
        let other = c.file(r"D3DSCache\app\other.bin", 20);
        let open_system = c.file(r"D3DSCache\app\sub\open.bin", 10);
        let handle = fs::OpenOptions::new().read(true).share_mode(0).open(&open_system).unwrap();
        let h = analyze_in("shaders", &c);
        let b = delete(&h.pieces, &Progress::default());
        assert_eq!((b.bytes, b.deleted), (0, 0));
        assert!(b.skipped > 0);
        assert!(other.exists() && open_system.exists(), "it must not be left halfway or renamed");
        drop(handle);
        assert_eq!(delete(&h.pieces, &Progress::default()).skipped, 0);
        assert!(!other.exists());
    }

    #[test]
    fn keeps_what_was_used_in_the_last_24_hours() {
        let c = Sandbox::new("rest");
        c.file(r"Temp\new.tmp", 10);
        let old = c.file(r"Temp\old.tmp", 20);
        c.make_old(&old);
        // Old folder with a recent file inside: it is kept whole.
        let mixed = c.file(r"Temp\mixed\old.tmp", 30);
        c.make_old(&mixed);
        c.file(r"Temp\mixed\new.tmp", 40);
        c.make_old(&c.0.join(r"Temp\mixed"));
        let h = analyze_in("temp", &c);
        assert_eq!(h.pieces.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["old.tmp"]);
    }

    #[test]
    fn filters_and_wildcards_narrow_down() {
        let c = Sandbox::new("filters");
        c.file(r"Microsoft\Windows\Explorer\thumbcache_96.db", 10);
        c.file(r"Microsoft\Windows\Explorer\other.db", 10);
        assert_eq!(analyze_in("thumbnails", &c).pieces.len(), 1);
        c.file(r"Google\Chrome\User Data\Default\Cache\f_1", 10);
        c.file(r"Google\Chrome\User Data\Profile 1\Code Cache\f_2", 10);
        c.file(r"Google\Chrome\User Data\Default\Login Data", 10);
        let h = analyze_in("chrome", &c);
        assert_eq!(h.pieces.len(), 2);
        assert!(h.pieces.iter().all(|p| p.name != "Login Data"));
        c.file(r"Microsoft\Windows\Recent\doc.lnk", 10);
        c.file(r"Microsoft\Windows\Recent\AutomaticDestinations\f01b4d95cf55d32a.automaticDestinations-ms", 10);
        assert_eq!(analyze_in("recent", &c).pieces.len(), 1, "pinned shortcuts are not offered");
    }

    #[test]
    fn the_recycle_bin_shows_the_original_name() {
        let c = Sandbox::new("recycle-bin");
        let photos = c.0.join("Photos").display().to_string();
        let original: Vec<u16> = format!("{photos}\\beach ñ.jpg\0").encode_utf16().collect();
        let mut info_file = 2u64.to_le_bytes().to_vec();
        info_file.extend([0; 16]);
        info_file.extend((original.len() as u32).to_le_bytes());
        info_file.extend(original.iter().flat_map(|c| c.to_le_bytes()));
        let i = c.file("$IABC.jpg", 0);
        fs::write(&i, info_file).unwrap();
        let r = c.file("$RABC.jpg", 700);
        let orphan = c.file("$RNOINFO.jpg", 5);
        let p = analyze_recycle_bin(&c.0, &|| false);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].name.as_str(), p[0].location.as_str(), p[0].bytes), ("beach ñ.jpg", &*photos, 700));
        assert_eq!(delete_piece(&p[0], &Progress::default()).bytes, 700);
        assert!(!i.exists() && !r.exists() && orphan.exists());
        assert_eq!(original_path(&[9; 40]), None);
        assert_eq!(original_path(&[]), None);
    }

    #[test]
    fn says_how_it_goes_file_by_file() {
        let c = Sandbox::new("progress");
        c.file(r"D3DSCache\app\a.bin", 30);
        c.file(r"D3DSCache\app\sub\b.bin", 20);
        let (h, progress) = (analyze_in("shaders", &c), Progress::default());
        progress.start_piece(h.pieces[0].items);
        delete_piece(&h.pieces[0], &progress);
        let now = progress.now();
        assert_eq!((now.done, now.freed), (2, 50), "folders are not counted when analyzing either");
    }

    #[test]
    fn stopping_halfway_keeps_the_name_and_what_is_left() {
        let c = Sandbox::new("stopped");
        let folder = c.0.join(r"D3DSCache\app");
        for i in 0..400 {
            c.file(&format!(r"D3DSCache\app\{i}.bin"), 10);
        }
        c.file(r"D3DSCache\last.bin", 1);
        let (h, progress) = (analyze_in("shaders", &c), Progress::default());
        let b = std::thread::scope(|s| {
            let deleting = s.spawn(|| delete(&h.pieces, &progress));
            while progress.now().done < 5 && !deleting.is_finished() {
                std::hint::spin_loop();
            }
            progress.stop();
            deleting.join().unwrap()
        });
        let left = fs::read_dir(&folder).unwrap().count() as u64;
        assert!(left > 0 && b.deleted >= 5, "{b:?}");
        assert_eq!((b.deleted, b.bytes, b.skipped), (400 - left, (400 - left) * 10, 0));
        assert!(c.0.join(r"D3DSCache\last.bin").exists(), "the next ones are not touched");
    }

    #[test]
    fn deletes_read_only_files() {
        let c = Sandbox::new("read-only");
        let r = c.file(r"D3DSCache\fixed.bin", 10);
        let mut p = File::open(&r).unwrap().metadata().unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&r, p).unwrap();
        assert_eq!(delete(&analyze_in("shaders", &c).pieces, &Progress::default()).deleted, 1);
        assert!(!r.exists());
    }

    #[test]
    fn an_elevated_request_stays_in_its_zone() {
        let c = Sandbox::new("request");
        let good = c.file(r"Minidump\a.dmp", 10);
        let other = c.file(r"Minidump\b.dmp", 10);
        let foreign = c.file(r"System32\vital.dll", 10);
        let e = vec![CleanupRequest {
            zone: "windows-errors".into(),
            // With different case, as Windows may return them.
            paths: Some(vec![
                PathBuf::from(good.to_string_lossy().to_uppercase()),
                foreign.clone(),
                c.0.join(r"Minidump\..\System32\vital.dll"),
            ]),
        }];
        assert_eq!(serve(&e, &WindowsCleaner(c.bases())).deleted, 1);
        assert!(!good.exists() && other.exists() && foreign.exists());
    }
}
