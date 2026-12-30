//! Windows cleaner. The window is not elevated: changes are made by another copy of the application
//! opened as administrator, which serves a single request and ends.

#![windows_subsystem = "windows"]

mod machine;
mod native;
mod pages;
mod request;
mod text_size;
mod ui;
mod window;

use windows_reactor::App;

fn main() {
    if let Some(code) = machine::serve() {
        std::process::exit(code);
    }
    if let Err(error) = App::run_component::<window::MainWindow>(()) {
        // There is no console: the reason is left in the temporary folder.
        let path = std::env::temp_dir().join("limpiador-windows-error.txt");
        let _ = std::fs::write(path, format!("{error:?}"));
        std::process::exit(1);
    }
}
