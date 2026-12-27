//! Sends folders to the Recycle Bin, as Explorer does, with the rights of this process.
//!
//! Windows works with paths, so a folder that was checked may be somewhere else an instant later. That is why the
//! elevated process does it itself, after `refuse_untrusted_links`, which only protects the process that asks for it.
//! Letting a process of Windows do it as administrator would leave those links unguarded.

use crate::com::Com;
use crate::removal::without_links;
use cleaner_core::ports::Stayed;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use windows::Win32::Foundation::{E_ABORT, E_ACCESSDENIED};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::Shell::{
    COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_REQUIRES_ELEVATION, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    FOF_SILENT, FOFX_ADDUNDORECORD, FOFX_RECYCLEONDELETE, FileOperation, IFileOperation, IFileOperationProgressSink,
    IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement};

/// Refuses to delete what Windows would not send to the Recycle Bin, such as what does not fit in it or is on a
/// drive that has none.
#[implement(IFileOperationProgressSink)]
struct OnlyToTheBin {
    /// How the last deletion went.
    result: Arc<AtomicI32>,
}

impl IFileOperationProgressSink_Impl for OnlyToTheBin_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { Err(E_ABORT.into()) } else { Ok(()) }
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, result: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        self.result.store(result.0, Ordering::Relaxed);
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// A folder that really is at that path: neither it nor any of the ones above is a link.
pub fn is_plain_folder(path: &Path) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    let itself = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && m.file_attributes() & REPARSE_POINT == 0);
    itself && without_links(path.into()).to_string_lossy().eq_ignore_ascii_case(&path.to_string_lossy())
}

/// Sends it without showing anything. Returns how it went.
fn send(folder: &Path) -> Result<HRESULT> {
    let _com = Com::init();
    // SAFETY: COM is initialized on this thread.
    let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL)? };
    let result = Arc::new(AtomicI32::new(E_ABORT.0));
    let sink: IFileOperationProgressSink = OnlyToTheBin { result: result.clone() }.into();
    // SAFETY: COM objects owned by this thread, and texts that live during each call.
    unsafe {
        operation.SetOperationFlags(
            FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOFX_ADDUNDORECORD | FOFX_RECYCLEONDELETE,
        )?;
        operation.Advise(&sink)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(folder.as_os_str()), None)?;
        operation.DeleteItem(&item, None)?;
        let done = operation.PerformOperations();
        // That of the folder says more than that of the whole.
        match HRESULT(result.load(Ordering::Relaxed)) {
            E_ABORT => done.map(|()| E_ABORT),
            of_the_folder => Ok(of_the_folder),
        }
    }
}

/// Whether it failed only for lack of rights, and not because it is in use.
fn needs_administrator(result: &Result<HRESULT>) -> bool {
    let code = result.as_ref().map_or_else(windows::core::Error::code, |r| *r);
    [E_ACCESSDENIED, COPYENGINE_E_REQUIRES_ELEVATION, COPYENGINE_E_ACCESS_DENIED_SRC].contains(&code)
}

pub fn is_there(folder: &Path) -> bool {
    std::fs::symlink_metadata(folder).is_ok()
}

/// Returns those that are still there. A link is never followed, not even to a folder further down.
pub fn recycle(folders: &[PathBuf]) -> Vec<Stayed> {
    // One by one, to know why each one stays.
    let send_one = |f: &PathBuf| {
        let needs_administrator = is_plain_folder(f) && needs_administrator(&send(f));
        is_there(f).then(|| Stayed { path: f.clone(), needs_administrator })
    };
    folders.iter().filter_map(send_one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let base = without_links(std::env::temp_dir()).join(format!("cleaner-recycle-{}-{name}", std::process::id()));
        fs::create_dir_all(base.join("inside")).unwrap();
        fs::write(base.join("inside").join("file.txt"), b"x").unwrap();
        base
    }

    /// Takes out of the Recycle Bin only what this test put there.
    fn empty_own(original: &Path) -> bool {
        let drive = original.ancestors().last().unwrap().join("$Recycle.Bin");
        let sid = crate::current_sid().unwrap();
        let wanted: Vec<u8> = original.to_string_lossy().encode_utf16().flat_map(u16::to_le_bytes).collect();
        for info in fs::read_dir(drive.join(sid)).unwrap().flatten() {
            let name = info.file_name().to_string_lossy().into_owned();
            let is_it = name.starts_with("$I")
                && fs::read(info.path()).is_ok_and(|b| b.windows(wanted.len()).any(|w| w == wanted));
            if is_it {
                let data = info.path().with_file_name(name.replacen("$I", "$R", 1));
                assert!(data.join("inside").join("file.txt").exists());
                fs::remove_dir_all(data).unwrap();
                fs::remove_file(info.path()).unwrap();
                return true;
            }
        }
        false
    }

    #[test]
    fn a_folder_goes_to_the_bin_with_what_it_has() {
        let f = folder("plain");
        assert!(recycle(std::slice::from_ref(&f)).is_empty());
        assert!(!f.exists() && empty_own(&f), "it can be recovered");
    }

    #[test]
    fn a_folder_in_use_stays_whole_and_the_others_go() {
        use std::os::windows::fs::OpenOptionsExt;
        let (used, free) = (folder("used"), folder("free"));
        let file = used.join("inside").join("file.txt");
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
        let stayed = Stayed { path: used.clone(), needs_administrator: false };
        assert_eq!(recycle(&[used.clone(), free.clone()]), [stayed]);
        assert!(file.exists());
        drop(open);
        fs::remove_dir_all(used).unwrap();
        assert!(empty_own(&free));
    }

    /// As if the folder had been replaced by a link right after checking it.
    #[test]
    #[ignore = "the protection covers the whole process: the next test runs it in another one"]
    fn sends_through_a_link_in_a_protected_process() {
        let f = folder("swapped");
        let link = f.with_extension("link");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&f).output().unwrap();
        let protected = crate::refuse_untrusted_links();
        let sent = send(&link.join("inside"));
        let kept = f.join("inside").join("file.txt").exists();
        // What is not behind a link still goes.
        let free = folder("protected");
        let direct = recycle(std::slice::from_ref(&free)).is_empty() && empty_own(&free);
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&f);
        assert!(made.status.success() && protected && direct);
        assert!(kept, "{sent:?}");
    }

    #[test]
    fn a_link_that_appears_after_checking_is_not_followed() {
        if crate::is_admin() {
            eprintln!("skipped: links created by an administrator are trusted");
            return;
        }
        let done = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "recycle::tests::sends_through_a_link_in_a_protected_process", "--ignored"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&done.stdout);
        assert!(done.status.success() && text.contains("1 passed"), "{text}");
    }

    #[test]
    fn a_link_is_left_alone() {
        let f = folder("target");
        let link = f.with_extension("link");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&f).output().unwrap();
        assert!(made.status.success());
        let stayed = recycle(&[link.clone(), link.join("inside")]);
        assert!(stayed.len() == 2 && stayed.iter().all(|s| !s.needs_administrator));
        assert!(f.join("inside").join("file.txt").exists());
        fs::remove_dir(link).unwrap();
        fs::remove_dir_all(f).unwrap();
    }
}
