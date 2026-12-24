//! Prints what the application reads, to compare it with other tools.
//! Usage: cargo run --example list

use cleaner_core::catalog::Catalog;
use cleaner_i18n::{message, tr};
use cleaner_windows::{current_sid, system};

fn main() {
    let sid = current_sid().expect("user");
    match Catalog::WINDOWS.read(&system(&sid)) {
        Ok(readings) => {
            for l in readings {
                println!("{}|{:?}|{}|{}", l.item.id, l.status, tr!(l.text), message(&l.technical[0].1));
            }
        }
        Err(e) => {
            eprintln!("{}", message(&e));
            std::process::exit(1);
        }
    }
}
