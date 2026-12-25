//! Alone in its file: the protection covers the whole process and cannot be removed.

use std::fs;
use std::process::Command;

#[test]
fn links_created_by_a_regular_user_are_not_followed() {
    if cleaner_windows::is_admin() {
        // Links created by an administrator are trusted, so there would be nothing to check.
        eprintln!("skipped: this console is elevated");
        return;
    }
    let folder = std::env::temp_dir().join(format!("cleaner-test-guard-{}", std::process::id()));
    fs::create_dir_all(folder.join("outside")).unwrap();
    fs::write(folder.join(r"outside\a.txt"), b"x").unwrap();
    let link = folder.join("link");
    let done = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(folder.join("outside")).output();
    assert!(done.unwrap().status.success());

    let before = fs::read(link.join("a.txt"));
    // Twice, as each deletion asks for it.
    let protected = cleaner_windows::refuse_untrusted_links() && cleaner_windows::refuse_untrusted_links();
    let after = fs::read(link.join("a.txt"));
    let direct = fs::read(folder.join(r"outside\a.txt"));
    let _ = fs::remove_dir(&link);
    let _ = fs::remove_dir_all(&folder);

    assert!(before.is_ok() && protected);
    const UNTRUSTED_MOUNT_POINT: i32 = 448;
    assert_eq!(after.unwrap_err().raw_os_error(), Some(UNTRUSTED_MOUNT_POINT));
    assert!(direct.is_ok());
}
