//! Shows the broken entries the application finds. Read only.
//! Usage: cargo run --example leftovers

use cleaner_core::registry::Registry;
use cleaner_i18n::{message, tr};
use cleaner_windows::{current_sid, system};

fn main() {
    let sid = current_sid().expect("user");
    let leftovers = Registry::WINDOWS.search(&sid, &system(&sid));
    for r in &leftovers {
        println!(
            "{} | {} | missing {} | {}",
            tr!(&r.kind.text_key("title")),
            r.name,
            r.missing,
            message(&r.location())
        );
    }
    println!("total {}", leftovers.len());
}
