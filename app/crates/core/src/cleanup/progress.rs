//! How a deletion is going. One thread deletes and another one shows it, and may ask to stop.

use super::{Balance, Zone};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// The elevated process deletes in the folders of Windows. It says nothing until it ends.
    #[default]
    System,
    Own,
    /// Everything is measured again, to show what is left.
    Checking,
}

/// It advances by items and not by bytes: deleting many small files takes much longer than a large one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    pub stage: Stage,
    pub zone: Option<&'static Zone>,
    pub done: u64,
    pub total: u64,
    /// Bytes freed so far.
    pub freed: u64,
}

#[derive(Debug, Default)]
struct State {
    now: Moment,
    /// Items of the piece in progress, and those of it already deleted with their bytes.
    piece: u64,
    inside: Balance,
}

#[derive(Debug, Default)]
pub struct Progress {
    state: Mutex<State>,
    stopped: AtomicBool,
}

impl Progress {
    fn change(&self, f: impl FnOnce(&mut State)) {
        // A thread that failed while counting does not stop the others.
        f(&mut self.state.lock().unwrap_or_else(|e| e.into_inner()));
    }

    pub fn now(&self) -> Moment {
        let mut now = Moment::default();
        self.change(|s| {
            now = s.now;
            // More files may have appeared since it was analyzed.
            now.done += s.inside.deleted.min(s.piece);
            now.freed += s.inside.bytes;
        });
        now
    }

    pub fn enter(&self, stage: Stage) {
        self.change(|s| s.now.stage = stage);
    }

    /// Nothing else is deleted. What was already deleted does not come back.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    pub(super) fn expect(&self, total: u64) {
        self.change(|s| s.now.total = total);
    }

    pub(super) fn enter_zone(&self, zone: &'static Zone) {
        self.change(|s| s.now.zone = Some(zone));
    }

    /// Goes past some items without touching them.
    pub(super) fn skip(&self, items: u64) {
        self.change(|s| s.now.done += items);
    }

    pub fn start_piece(&self, items: u64) {
        self.change(|s| (s.piece, s.inside) = (items.max(1), Balance::default()));
    }

    /// Something of that size, inside the piece in progress, was deleted.
    pub fn deleted(&self, bytes: u64) {
        self.change(|s| s.inside.add_up(Balance { bytes, deleted: 1, skipped: 0 }));
    }

    pub fn finish_piece(&self, freed: u64) {
        self.change(|s| {
            s.now.done += s.piece;
            s.now.freed += freed;
            (s.piece, s.inside) = (0, Balance::default());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_advances_inside_a_piece_and_never_goes_back() {
        let p = Progress::default();
        p.expect(10);
        p.start_piece(4);
        for _ in 0..6 {
            p.deleted(100);
        }
        let now = p.now();
        assert_eq!((now.done, now.total, now.freed), (4, 10, 600), "a piece never counts for more than it had");
        p.finish_piece(600);
        assert_eq!((p.now().done, p.now().freed), (4, 600));
        // One in use: it goes on, but nothing is freed.
        p.start_piece(0);
        p.finish_piece(0);
        p.skip(5);
        assert_eq!((p.now().done, p.now().freed), (10, 600));
    }
}
