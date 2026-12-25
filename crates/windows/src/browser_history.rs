//! History of the browsers. Passwords, cookies, sessions and bookmarks are never touched.

use crate::sqlite::Database;
use cleaner_core::cleanup::{Balance, Browser, Piece, Target};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Files where the browsers based on Chromium keep the history and what they work out from it. They
/// create them again, empty, when they start. The first one is the history itself.
const CHROMIUM_FILES: [&str; 8] = [
    "History",
    "Visited Links",
    "Top Sites",
    "Shortcuts",
    "Network Action Predictor",
    "Favicons",
    "Media History",
    "History Provider Cache",
];
/// What SQLite leaves next to a database.
const COMPANIONS: [&str; 4] = ["", "-journal", "-wal", "-shm"];

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn chromium_files(profile: &Path) -> Vec<PathBuf> {
    let names = CHROMIUM_FILES.iter().flat_map(|f| COMPANIONS.iter().map(move |c| format!("{f}{c}")));
    names.map(|n| profile.join(n)).filter(|p| is_file(p)).collect()
}

/// Name each profile has in the browser, or that of its folder.
fn chromium_name(profile: &Path) -> String {
    let folder = profile.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let read = || {
        let text = fs::read_to_string(profile.parent()?.join("Local State")).ok()?;
        let state: serde_json::Value = serde_json::from_str(&text).ok()?;
        let name = state.get("profile")?.get("info_cache")?.get(&folder)?.get("name")?.as_str()?.trim();
        (!name.is_empty()).then(|| name.to_string())
    };
    read().unwrap_or(folder)
}

/// Visits stored by a Firefox profile. `None` if it is open and cannot be read.
fn firefox_visits(places: &Path) -> Option<u64> {
    Database::open(places, false).ok()?.number("SELECT count(*) FROM moz_historyvisits").ok()
}

/// The history of a profile, if it has any.
pub fn find(browser: Browser, profile: &Path) -> Option<Piece> {
    let folder = profile.file_name()?.to_string_lossy();
    let (name, bytes, items) = if browser == Browser::Firefox {
        let places = profile.join("places.sqlite");
        if !is_file(&places) {
            return None;
        }
        let visits = firefox_visits(&places);
        if visits == Some(0) {
            return None;
        }
        // The folder is a random word, a dot and the name.
        let name = folder.split_once('.').map_or(&*folder, |(_, n)| n).to_string();
        // Its size says nothing: the bookmarks are in the same file.
        (name, 0, visits.unwrap_or_default())
    } else {
        if !is_file(&profile.join(CHROMIUM_FILES[0])) {
            return None;
        }
        let files = chromium_files(profile);
        let bytes = files.iter().filter_map(|f| fs::metadata(f).ok()).map(|m| m.len()).sum();
        (chromium_name(profile), bytes, files.len() as u64)
    };
    Some(Piece {
        target: Target::BrowserHistory { browser, profile: profile.into() },
        name,
        location: profile.display().to_string(),
        bytes,
        items,
    })
}

/// The browser must be closed. If it is not, its files are in use and nothing is touched.
pub fn delete(browser: Browser, profile: &Path) -> Balance {
    let done = if browser == Browser::Firefox { delete_firefox(profile) } else { delete_chromium(profile) };
    done.unwrap_or(Balance { skipped: 1, ..Default::default() })
}

fn delete_chromium(profile: &Path) -> Result<Balance, String> {
    let mut total = Balance::default();
    for file in chromium_files(profile) {
        let bytes = fs::metadata(&file).map_or(0, |m| m.len());
        match fs::remove_file(&file) {
            Ok(()) => total.add_up(Balance { bytes, deleted: 1, skipped: 0 }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            // The history is the first: if it cannot be deleted, the rest is left as it is.
            Err(e) if total.deleted == 0 => return Err(e.to_string()),
            Err(_) => total.skipped += 1,
        }
    }
    Ok(total)
}

/// Firefox keeps the history and the bookmarks in the same file, so it is edited. If anything does not
/// add up, the copy made before is put back.
fn delete_firefox(profile: &Path) -> Result<Balance, String> {
    let places = profile.join("places.sqlite");
    let copy = profile.join("places.sqlite.cleaner-copy");
    let text = |e: io::Error| e.to_string();
    let before = fs::metadata(&places).map_err(text)?.len();
    {
        // Brings everything into the main file and makes sure nobody else is using it.
        let db = Database::open(&places, true)?;
        db.run("PRAGMA wal_checkpoint(TRUNCATE)")?;
        db.run("BEGIN EXCLUSIVE")?;
        db.run("ROLLBACK")?;
    }
    fs::copy(&places, &copy).map_err(text)?;
    match empty_places(&places) {
        Ok(visits) => {
            let mut total = Balance { deleted: visits, ..Default::default() };
            // The copy has all the history: it cannot stay. The icons say which pages were visited.
            let icons = COMPANIONS.map(|c| profile.join(format!("favicons.sqlite{c}")));
            for file in icons.iter().chain([&copy]).filter(|f| is_file(f)) {
                total.skipped += u64::from(fs::remove_file(file).is_err());
            }
            total.bytes = before.saturating_sub(fs::metadata(&places).map_or(before, |m| m.len()));
            Ok(total)
        }
        Err(e) => {
            for c in &COMPANIONS[1..] {
                let _ = fs::remove_file(profile.join(format!("places.sqlite{c}")));
            }
            // If it cannot be put back, the copy is left there: it is the only good one.
            fs::copy(&copy, &places).and_then(|_| fs::remove_file(&copy)).map_err(text)?;
            Err(e)
        }
    }
}

/// Everything about the bookmarks, to check that it does not change.
const BOOKMARKS: &str = "SELECT quote(b.guid) || quote(b.type) || quote(b.parent) || quote(b.position) || quote(b.title) \
    || quote(p.url) || quote((SELECT group_concat(k.keyword) FROM moz_keywords k WHERE k.place_id = b.fk)) \
    FROM moz_bookmarks b LEFT JOIN moz_places p ON p.id = b.fk ORDER BY b.id";

/// Returns how many visits it removed.
fn empty_places(places: &Path) -> Result<u64, String> {
    // Newer or older versions of Firefox may not have some of these.
    const WHOLE_TABLES: [&str; 7] = [
        "moz_historyvisits_extra",
        "moz_inputhistory",
        "moz_places_metadata",
        "moz_places_metadata_search_queries",
        "moz_newtab_shortcuts_interaction",
        "moz_newtab_story_click",
        "moz_newtab_story_impression",
    ];
    const KEPT: &str = "SELECT fk FROM moz_bookmarks WHERE fk IS NOT NULL UNION SELECT place_id FROM moz_keywords";
    let db = Database::open(places, true)?;
    // So that the deleted data does not linger inside the file.
    db.run("PRAGMA secure_delete = ON")?;
    db.run("PRAGMA foreign_keys = ON")?;
    let bookmarks = db.query(BOOKMARKS)?;
    let visits = db.number("SELECT count(*) FROM moz_historyvisits")?;
    let tables = db.query("SELECT name FROM sqlite_master WHERE type = 'table'")?;
    db.run("BEGIN EXCLUSIVE")?;
    for table in WHOLE_TABLES.into_iter().filter(|t| tables.iter().any(|x| x == t)) {
        db.run(&format!("DELETE FROM {table}"))?;
    }
    db.run("DELETE FROM moz_historyvisits")?;
    db.run(&format!("DELETE FROM moz_places WHERE id NOT IN ({KEPT})"))?;
    db.run("DELETE FROM moz_annos")?;
    db.run("UPDATE moz_places SET visit_count = 0, last_visit_date = NULL, typed = 0")?;
    db.run("DELETE FROM moz_origins WHERE id NOT IN (SELECT origin_id FROM moz_places WHERE origin_id IS NOT NULL)")?;
    if db.query(BOOKMARKS)? != bookmarks {
        return Err("the bookmarks would change".into());
    }
    db.run("COMMIT")?;
    db.run("VACUUM")?;
    db.run("PRAGMA wal_checkpoint(TRUNCATE)")?;
    if db.query("PRAGMA integrity_check")? != ["ok"] || db.query(BOOKMARKS)? != bookmarks {
        return Err("the file is damaged".into());
    }
    Ok(visits)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let r = std::env::temp_dir().join(format!("cleaner-test-{name}-{}", std::process::id()));
            fs::create_dir_all(&r).unwrap();
            Self(r)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_the_history_of_a_chromium_profile_is_deleted() {
        let f = Folder::new("chromium");
        let profile = f.0.join("Profile 1");
        fs::create_dir_all(profile.join("Sessions")).unwrap();
        let state = r#"{"profile":{"info_cache":{"Profile 1":{"name":"Trabajo"}}}}"#;
        fs::write(f.0.join("Local State"), state).unwrap();
        assert!(find(Browser::Chrome, &profile).is_none(), "without history there is nothing to offer");
        for name in ["History", "History-journal", "Visited Links", "Top Sites", "Favicons"] {
            fs::write(profile.join(name), b"12345").unwrap();
        }
        let kept = ["Login Data", "Bookmarks", "Web Data", "Preferences", r"Sessions\Tabs_1"];
        for name in kept {
            fs::write(profile.join(name), b"x").unwrap();
        }
        let p = find(Browser::Chrome, &profile).unwrap();
        assert_eq!((p.name.as_str(), p.bytes, p.items), ("Trabajo", 25, 5));
        assert_eq!(delete(Browser::Chrome, &profile), Balance { bytes: 25, deleted: 5, skipped: 0 });
        assert!(find(Browser::Chrome, &profile).is_none());
        assert!(kept.iter().all(|n| profile.join(n).exists()));
    }

    #[test]
    fn a_history_in_use_is_left_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = Folder::new("chromium-in-use");
        fs::write(f.0.join("History"), b"1").unwrap();
        fs::write(f.0.join("Top Sites"), b"1").unwrap();
        let open = fs::OpenOptions::new().read(true).share_mode(0).open(f.0.join("History")).unwrap();
        assert_eq!(delete(Browser::Edge, &f.0), Balance { bytes: 0, deleted: 0, skipped: 1 });
        assert!(f.0.join("Top Sites").exists());
        drop(open);
        assert_eq!(delete(Browser::Edge, &f.0).deleted, 2);
    }

    /// The tables of Firefox that matter here, with one page visited, one in the bookmarks and one with both.
    fn firefox(folder: &Path) -> PathBuf {
        let places = folder.join("places.sqlite");
        fs::write(&places, b"").unwrap();
        let db = Database::open(&places, true).unwrap();
        for sql in [
            "PRAGMA journal_mode = WAL",
            "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER, typed INTEGER, last_visit_date INTEGER, origin_id INTEGER)",
            "CREATE TABLE moz_historyvisits (id INTEGER PRIMARY KEY, place_id INTEGER)",
            "CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, guid TEXT, type INTEGER, fk INTEGER, parent INTEGER, position INTEGER, title TEXT)",
            "CREATE TABLE moz_keywords (id INTEGER PRIMARY KEY, keyword TEXT, place_id INTEGER)",
            "CREATE TABLE moz_annos (id INTEGER PRIMARY KEY, place_id INTEGER, content TEXT)",
            "CREATE TABLE moz_origins (id INTEGER PRIMARY KEY, host TEXT)",
            "CREATE TABLE moz_inputhistory (place_id INTEGER, input TEXT)",
            "INSERT INTO moz_places VALUES (1, 'https://secret-page', 'a', 2, 1, 9, 1), (2, 'https://saved', 'b', 0, 0, NULL, 2), (3, 'https://both', 'c', 1, 0, 9, 3), (4, 'https://shortcut', 'd', 0, 0, NULL, 2)",
            "INSERT INTO moz_historyvisits VALUES (1, 1), (2, 1), (3, 3)",
            "INSERT INTO moz_bookmarks VALUES (1, 'g1', 2, NULL, 0, 0, 'Folder ñ'), (2, 'g2', 1, 2, 1, 0, 'Saved'), (3, 'g3', 1, 3, 1, 1, 'Both')",
            "INSERT INTO moz_keywords VALUES (1, 'k', 4)",
            "INSERT INTO moz_annos VALUES (1, 1, 'file:///download')",
            "INSERT INTO moz_origins VALUES (1, 'secret-page'), (2, 'saved'), (3, 'both')",
            "INSERT INTO moz_inputhistory VALUES (1, 'secr')",
        ] {
            db.run(sql).unwrap_or_else(|e| panic!("{e}: {sql}"));
        }
        fs::write(folder.join("favicons.sqlite"), b"icons").unwrap();
        places
    }

    #[test]
    fn firefox_loses_the_history_and_keeps_the_bookmarks() {
        let f = Folder::new("abc.default-release");
        let places = firefox(&f.0);
        let before = Database::open(&places, false).unwrap().query(BOOKMARKS).unwrap();
        assert_eq!(find(Browser::Firefox, &f.0).unwrap().items, 3);
        let b = delete(Browser::Firefox, &f.0);
        assert_eq!((b.deleted, b.skipped), (3, 0));
        let db = Database::open(&places, false).unwrap();
        assert_eq!(db.query(BOOKMARKS).unwrap(), before);
        assert_eq!(
            db.query("SELECT url FROM moz_places ORDER BY id").unwrap(),
            ["https://saved", "https://both", "https://shortcut"]
        );
        assert_eq!(db.number("SELECT sum(visit_count) FROM moz_places").unwrap(), 0);
        drop(db);
        assert!(find(Browser::Firefox, &f.0).is_none(), "nothing left to offer");
        for name in ["places.sqlite.cleaner-copy", "favicons.sqlite"] {
            assert!(!f.0.join(name).exists(), "{name}");
        }
        let bytes = fs::read(&places).unwrap();
        assert!(!bytes.windows(11).any(|w| w == b"secret-page"), "it does not linger inside the file");
    }

    #[test]
    fn a_firefox_file_that_is_not_understood_or_in_use_is_not_changed() {
        let f = Folder::new("firefox-odd");
        let places = firefox(&f.0);
        let content = || {
            let db = Database::open(&places, false).unwrap();
            (
                db.query("SELECT url FROM moz_places").unwrap(),
                db.number("SELECT count(*) FROM moz_historyvisits").unwrap(),
            )
        };
        let before = content();
        let other = Database::open(&places, true).unwrap();
        other.run("BEGIN IMMEDIATE").unwrap();
        assert_eq!(delete(Browser::Firefox, &f.0).skipped, 1);
        other.run("ROLLBACK").unwrap();
        assert_eq!(content(), before);
        // A later version without one of the tables: it fails halfway and is put back.
        other.run("DROP TABLE moz_annos").unwrap();
        drop(other);
        assert_eq!(delete(Browser::Firefox, &f.0), Balance { bytes: 0, deleted: 0, skipped: 1 });
        assert_eq!(content(), before);
        assert!(!f.0.join("places.sqlite.cleaner-copy").exists());
    }

    /// With a profile made by the real Firefox: CLEANER_FIREFOX_PROFILE=<folder> cargo test -- --ignored
    #[test]
    #[ignore = "needs a Firefox profile to spoil"]
    fn a_real_firefox_profile() {
        let profile = PathBuf::from(std::env::var("CLEANER_FIREFOX_PROFILE").unwrap());
        println!("{:?}", find(Browser::Firefox, &profile));
        let b = delete(Browser::Firefox, &profile);
        println!("{b:?}");
        assert!(b.deleted > 0 && b.skipped == 0);
    }
}
