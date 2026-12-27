//! The core ports, implemented with the Windows APIs. All the `unsafe` code of the application that
//! does not belong to the window is here.

mod apps;
mod browser_history;
mod cleaner;
mod clock;
mod com;
mod elevation;
mod error;
mod files;
mod history;
mod icon;
mod preferences;
mod programs;
mod recycle;
mod registry;
mod removal;
mod services;
mod sqlite;
mod tasks;
mod uninstaller;

pub use apps::WindowsApps;
pub use cleaner::{Bases, WindowsCleaner};
pub use clock::{LocalTime, local_time};
pub use elevation::{Runas, current_sid, is_admin};
pub use history::{History, RegistryMailbox};
pub use preferences::{UserPreferences, windows_language};
pub use removal::refuse_untrusted_links;
pub use uninstaller::{WindowsUninstaller, open_folder};

use cleaner_core::ports::System;
use std::rc::Rc;

/// This machine, as seen by the user with that SID. It is always given because the elevated process
/// may belong to another administrator account.
pub fn system(sid: &str) -> System {
    let com = Rc::new(com::Com::init());
    System {
        registry: Box::new(registry::WindowsRegistry::new(sid)),
        services: Box::new(services::WindowsServices),
        tasks: Box::new(tasks::WindowsTasks::new(com.clone())),
        files: Box::new(files::WindowsFiles),
        programs: Box::new(programs::WindowsPrograms::new(com)),
    }
}
