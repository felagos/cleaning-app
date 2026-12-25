//! Applications whose data can be cleaned. While one is open its files are in use, so its part waits
//! until it is closed or is left out.

use super::{Balance, Piece};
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

/// Something chosen and the application it belongs to, if any.
pub type Chosen = (Option<App>, Piece);

/// Applications something was chosen from, without repeating them.
pub fn involved(chosen: &[Chosen]) -> Vec<App> {
    let mut list = Vec::new();
    for b in chosen.iter().filter_map(|(b, _)| *b) {
        if !list.contains(&b) {
            list.push(b);
        }
    }
    list
}

/// Deletes what was chosen. Whether each application is open is checked again right before touching it,
/// because it may have been opened in the meantime. Returns those left out for that reason.
pub fn clean(chosen: &[Chosen], cleaner: &dyn Cleaner, apps: &dyn Apps) -> (Balance, Vec<App>) {
    let pieces_of =
        |b: Option<App>| -> Vec<Piece> { chosen.iter().filter(|(x, _)| *x == b).map(|(_, p)| p.clone()).collect() };
    let mut total = cleaner.delete(&pieces_of(None));
    let mut left_out = Vec::new();
    for b in involved(chosen) {
        if apps.open(&[b]).is_empty() {
            total.add_up(cleaner.delete(&pieces_of(Some(b))));
        } else {
            left_out.push(b);
        }
    }
    (total, left_out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::{Finding, Target, Zone};
    use std::cell::RefCell;
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<String>>);

    impl Cleaner for Fake {
        fn analyze(&self, _: &'static Zone, _: &dyn Fn() -> bool) -> Finding {
            unreachable!()
        }
        fn delete(&self, pieces: &[Piece]) -> Balance {
            self.0.lock().unwrap().extend(pieces.iter().map(|p| p.name.clone()));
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

    #[test]
    fn an_open_application_is_left_out_and_the_rest_is_cleaned() {
        let piece = |n: &str| Piece {
            target: Target::FilePath(n.into()),
            name: n.into(),
            location: String::new(),
            bytes: 0,
            items: 1,
        };
        let chosen = [
            (None, piece("temp")),
            (Some(App::Brave), piece("brave-1")),
            (Some(App::Edge), piece("edge")),
            (Some(App::Brave), piece("brave-2")),
        ];
        assert_eq!(involved(&chosen), [App::Brave, App::Edge]);
        let cleaner = Fake(Mutex::default());
        let (balance, left_out) = clean(&chosen, &cleaner, &Open(RefCell::new(vec![App::Brave])));
        assert_eq!((balance.deleted, left_out), (2, vec![App::Brave]));
        assert_eq!(*cleaner.0.lock().unwrap(), ["temp", "edge"]);
    }
}
