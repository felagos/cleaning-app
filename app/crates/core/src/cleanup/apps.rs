//! Applications whose data can be cleaned. While one is open its files are in use, so its part waits
//! until it is closed or is left out.

use super::progress::{Progress, Stage};
use super::{Balance, Piece, Zone};
use crate::ports::{Apps, Cleaner};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum App {
    Brave,
    Chrome,
    Discord,
    Edge,
    Firefox,
    VsCode,
}

impl App {
    /// Its brand, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Brave => "Brave",
            Self::Chrome => "Google Chrome",
            Self::Discord => "Discord",
            Self::Edge => "Microsoft Edge",
            Self::Firefox => "Firefox",
            Self::VsCode => "Visual Studio Code",
        }
    }
}

/// Something chosen and the zone it comes from.
#[derive(Clone, Debug)]
pub struct Chosen {
    pub zone: &'static Zone,
    pub piece: Piece,
}

/// Applications something was chosen from, without repeating them.
pub fn involved(chosen: &[Chosen]) -> Vec<App> {
    let mut list = Vec::new();
    for b in chosen.iter().filter_map(|c| c.zone.app) {
        if !list.contains(&b) {
            list.push(b);
        }
    }
    list
}

/// Deletes what was chosen. Whether each application is open is checked again right before touching it,
/// because it may have been opened in the meantime. Returns those left out for that reason.
pub fn clean(chosen: &[Chosen], cleaner: &dyn Cleaner, apps: &dyn Apps, progress: &Progress) -> (Balance, Vec<App>) {
    let items = |c: &&Chosen| c.piece.items.max(1);
    progress.expect(chosen.iter().map(|c| items(&c)).sum());
    progress.enter(Stage::Own);
    let mut total = Balance::default();
    let mut left_out = Vec::new();
    for app in std::iter::once(None).chain(involved(chosen).into_iter().map(Some)) {
        let of_app: Vec<&Chosen> = chosen.iter().filter(|c| c.zone.app == app).collect();
        if progress.is_stopped() {
            break;
        }
        if let Some(app) = app.filter(|a| !apps.open(&[*a]).is_empty()) {
            left_out.push(app);
            progress.skip(of_app.iter().map(items).sum());
            continue;
        }
        for of_zone in of_app.chunk_by(|a, b| a.zone.id == b.zone.id) {
            progress.enter_zone(of_zone[0].zone);
            let pieces: Vec<Piece> = of_zone.iter().map(|c| c.piece.clone()).collect();
            total.add_up(cleaner.delete(&pieces, progress));
        }
    }
    (total, left_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::{Finding, Target, find};
    use std::cell::RefCell;
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<String>>);

    impl Cleaner for Fake {
        fn analyze(&self, _: &'static Zone, _: &dyn Fn() -> bool) -> Finding {
            unreachable!()
        }
        fn delete(&self, pieces: &[Piece], progress: &Progress) -> Balance {
            for p in pieces.iter().take_while(|_| !progress.is_stopped()) {
                self.0.lock().unwrap().push(p.name.clone());
                progress.start_piece(p.items);
                progress.finish_piece(p.bytes);
                if p.name == "stop" {
                    progress.stop();
                }
            }
            Balance { deleted: pieces.len() as u64, ..Default::default() }
        }
    }

    /// The first time each one is asked about, these are open.
    struct Open(RefCell<Vec<App>>);

    impl Apps for Open {
        fn open(&self, among: &[App]) -> Vec<App> {
            among.iter().copied().filter(|b| self.0.borrow().contains(b)).collect()
        }
        fn close(&self, _: App, _: bool) -> bool {
            panic!("cleaning never closes anything by itself")
        }
    }

    fn chosen(zone: &str, name: &str) -> Chosen {
        let piece = Piece {
            target: Target::FilePath(name.into()),
            name: name.into(),
            location: String::new(),
            bytes: 100,
            items: 2,
        };
        Chosen { zone: find(zone).unwrap(), piece }
    }

    #[test]
    fn an_open_application_is_left_out_and_the_rest_is_cleaned() {
        let chosen =
            [chosen("temp", "temp"), chosen("brave", "brave-1"), chosen("edge", "edge"), chosen("brave", "brave-2")];
        assert_eq!(involved(&chosen), [App::Brave, App::Edge]);
        let (cleaner, progress) = (Fake(Mutex::default()), Progress::default());
        let (balance, left_out) = clean(&chosen, &cleaner, &Open(RefCell::new(vec![App::Brave])), &progress);
        assert_eq!((balance.deleted, left_out), (2, vec![App::Brave]));
        assert_eq!(*cleaner.0.lock().unwrap(), ["temp", "edge"]);
        let now = progress.now();
        assert_eq!((now.done, now.total, now.freed), (8, 8, 200), "what is left out does not hold the bar back");
        assert_eq!((now.stage, now.zone.unwrap().id), (Stage::Own, "edge"));
    }

    #[test]
    fn once_stopped_nothing_else_is_touched() {
        let chosen = [chosen("temp", "stop"), chosen("temp", "more"), chosen("edge", "edge")];
        let (cleaner, progress) = (Fake(Mutex::default()), Progress::default());
        let (_, left_out) = clean(&chosen, &cleaner, &Open(RefCell::default()), &progress);
        assert_eq!(*cleaner.0.lock().unwrap(), ["stop"]);
        assert!(left_out.is_empty() && progress.now().done == 2);
    }
}
