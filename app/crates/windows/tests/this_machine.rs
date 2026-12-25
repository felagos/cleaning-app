//! Reads this machine, without elevation and without changing anything.

use cleaner_core::area::ReversibleArea as _;
use cleaner_core::catalog::Catalog;
use cleaner_core::change::Backup;
use cleaner_core::ports::HistoryStore as _;
use cleaner_core::registry::Registry;
use cleaner_core::startup::Startup;
use cleaner_windows::{History, current_sid, system};
use std::collections::HashSet;

#[test]
fn reads_the_catalog_without_admin_rights() {
    let readings = Catalog::WINDOWS.read(&system(&current_sid().unwrap())).expect("readings");
    assert!(readings.len() > 20, "only {}", readings.len());
    assert!(readings.iter().all(|l| !l.technical.is_empty()));
}

#[test]
fn startup_programs_are_told_apart() {
    let sid = current_sid().unwrap();
    let entries = Startup::WINDOWS.list(&sid, &system(&sid));
    let ids: HashSet<_> = entries.iter().map(|e| &e.id).collect();
    assert_eq!(ids.len(), entries.len());
    assert!(entries.iter().all(|e| Startup::WINDOWS.recognizes(&e.id)));
}

#[test]
fn leftovers_say_what_is_missing() {
    let sid = current_sid().unwrap();
    let leftovers = Registry::WINDOWS.search(&sid, &system(&sid));
    assert!(leftovers.iter().all(|r| Registry::WINDOWS.recognizes(&r.id) && !r.missing.is_empty()));
}

/// If this machine already has stored changes, it must be possible to undo them. Here they are only read.
#[test]
fn the_history_of_this_machine_can_be_parsed() {
    for e in History::of_this_machine().read().unwrap().into_iter().filter(|e| e.can_undo()) {
        assert!(!e.backups.is_empty() && e.sid.starts_with("S-1-"), "{}", e.reference());
        assert!(e.backups.iter().all(|c| Backup::from_text(c).is_some_and(|l| l.to_text() == *c)), "{}", e.reference());
    }
}
