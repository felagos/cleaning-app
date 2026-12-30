//! Shows how many installed programs the application finds and, for one, what it would offer afterwards. Read only.
//! Usage: cargo run --example programs [name]

use cleaner_core::registry::Registry;
use cleaner_core::uninstall::{self, Removal, What};
use cleaner_i18n::message;
use cleaner_windows::{current_sid, system};

fn main() {
    let sid = current_sid().expect("user");
    let s = system(&sid);
    let programs = uninstall::of_windows(&sid, &s).expect("the programs can be read");
    let Some(name) = std::env::args().nth(1).map(|n| n.to_lowercase()) else {
        let count = |f: fn(&uninstall::Installed) -> bool| programs.iter().filter(|p| f(p)).count();
        println!("total {}", programs.len());
        println!("with folder {}", count(|p| p.folder.is_some()));
        println!("without uninstaller {}", count(|p| p.removal == Removal::Missing));
        println!("not offered {}", count(|p| p.removal == Removal::NotOffered));
        return;
    };
    for p in programs.iter().filter(|p| p.name.to_lowercase().contains(&name)) {
        println!("{} | {:?} | {:?}", p.name, p.folder, p.removal);
        for r in uninstall::find(p, &Registry::WINDOWS, &sid, &s) {
            let what = match &r.what {
                What::Folder { path, bytes } => format!("{} ({bytes})", path.display()),
                What::Entry(e) => format!("{} | {}", e.name, message(&e.location())),
            };
            println!("  {:?} | {} | {what}", r.certainty, r.reason);
        }
    }
}
