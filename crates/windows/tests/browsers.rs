//! Closing browsers, with a program that stands in for Chrome. They are ignored by default because they
//! would also close the real one:
//! cargo build -p cleaner-windows --example fake_browser
//! FAKE_BROWSER=<its path> cargo test -p cleaner-windows --test browsers -- --ignored --test-threads=1

use cleaner_core::cleanup::Browser::Chrome;
use cleaner_core::ports::Browsers as _;
use cleaner_windows::WindowsBrowsers;
use std::process::{Child, Command};
use std::time::Duration;

struct Fake(Child, std::path::PathBuf);

impl Fake {
    fn start(arg: &str) -> Self {
        assert!(WindowsBrowsers.open(&[Chrome]).is_empty(), "the real Chrome is open: close it first");
        let root = std::env::temp_dir().join(format!("cleaner-test-browser-{}", std::process::id()));
        let folder = root.join(r"Google\Chrome\Application");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(std::env::var("FAKE_BROWSER").unwrap(), folder.join("chrome.exe")).unwrap();
        let child = Command::new(folder.join("chrome.exe")).arg(arg).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(WindowsBrowsers.open(&[Chrome]), [Chrome]);
        Self(child, root)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

#[test]
#[ignore = "closes Chrome"]
fn closes_with_its_window() {
    let _fake = Fake::start("");
    assert!(WindowsBrowsers.close(Chrome, false));
}

#[test]
#[ignore = "closes Chrome"]
fn one_that_refuses_is_only_closed_by_force() {
    let _fake = Fake::start("--stubborn");
    assert!(!WindowsBrowsers.close(Chrome, false));
    assert_eq!(WindowsBrowsers.open(&[Chrome]), [Chrome]);
    assert!(WindowsBrowsers.close(Chrome, true));
}

#[test]
#[ignore = "closes Chrome"]
fn closes_what_runs_in_the_background() {
    let _fake = Fake::start("--background");
    assert!(WindowsBrowsers.close(Chrome, false));
}
