//! Deletes without being led somewhere else. Regular users can write to some of the folders that are
//! cleaned as administrator, so a path that was checked may point elsewhere an instant later. Each
//! file and folder is opened first, its real location is checked, and what was opened is deleted.
//!
//! While something is open here nobody can rename it or delete it. So its parent folder is not empty,
//! and Windows only turns empty folders into links: the path still leads to it until it is closed.
//! That says nothing about what an open folder has inside: someone may empty it and turn it into a
//! link. Then the names read from it belong to another place, and that is why the location of each of
//! them is checked too.

use cleaner_core::cleanup::Progress;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use windows::Win32::Foundation::{
    ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, ERROR_UNTRUSTED_MOUNT_POINT, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE,
    FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX,
    FILE_DISPOSITION_INFO_EX_FLAGS, FILE_RENAME_INFO, FileDispositionInfo, FileDispositionInfoEx, FileRenameInfo,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, SetFileInformationByHandle,
};
use windows::Win32::System::Threading::{ProcessRedirectionTrustPolicy, SetProcessMitigationPolicy};

use crate::error::is;

/// Asks Windows not to let this process follow folder links created by regular users
/// (RedirectionGuard). It cannot be undone, asking again is harmless, and older versions of Windows do not have it.
pub fn refuse_untrusted_links() -> bool {
    // `EnforceRedirectionTrust`, the first bit of PROCESS_MITIGATION_REDIRECTION_TRUST_POLICY.
    static ENFORCE: u32 = 1;
    // SAFETY: the policy is a 32-bit field, which is only read during the call.
    unsafe { SetProcessMitigationPolicy(ProcessRedirectionTrustPolicy, (&raw const ENFORCE).cast(), size_of::<u32>()) }
        .is_ok()
}

const REPARSE_POINT: u32 = 0x400;

/// Real path of something open, in the long form that starts with `\\?\`.
fn final_path(f: &File) -> io::Result<String> {
    let mut buffer = vec![0u16; 512];
    loop {
        // SAFETY: the handle belongs to `f`, which stays open, and the output is our own.
        let length = unsafe {
            GetFinalPathNameByHandleW(HANDLE(f.as_raw_handle()), &mut buffer, GETFINALPATHNAMEBYHANDLE_FLAGS(0))
        } as usize;
        match length {
            0 => return Err(io::Error::last_os_error()),
            n if n < buffer.len() => return String::from_utf16(&buffer[..n]).map_err(io::Error::other),
            n => buffer.resize(n + 1, 0),
        }
    }
}

/// The usual form of a path that starts with `\\?\`.
fn plain(path: &str) -> String {
    match (path.strip_prefix(r"\\?\UNC\"), path.strip_prefix(r"\\?\")) {
        (Some(network), _) => format!(r"\\{network}"),
        (_, Some(local)) => local.into(),
        _ => path.into(),
    }
}

/// The path without links, or as it was if it cannot be found out.
pub fn without_links(path: PathBuf) -> PathBuf {
    match fs::canonicalize(&path) {
        Ok(p) => p.to_str().map_or(path, |p| plain(p).into()),
        Err(_) => path,
    }
}

/// Something open to be deleted. Nobody else can rename or delete it in the meantime.
struct Held {
    file: File,
    /// Real path, in long form.
    path: String,
    is_folder: bool,
    /// What it frees. Nothing if it is a link.
    bytes: u64,
}

impl Held {
    /// Fails if what was opened is not really at that path.
    fn open(path: &Path) -> io::Result<Self> {
        const DELETE_AND_READ_ATTRIBUTES: u32 = 0x0001_0000 | 0x80;
        const SHARE_READ_AND_WRITE: u32 = 1 | 2;
        const FOLDERS_TOO: u32 = 0x0200_0000;
        const DO_NOT_FOLLOW_LINKS: u32 = 0x0020_0000;
        let file = OpenOptions::new()
            .access_mode(DELETE_AND_READ_ATTRIBUTES)
            .share_mode(SHARE_READ_AND_WRITE)
            .custom_flags(FOLDERS_TOO | DO_NOT_FOLLOW_LINKS)
            .open(path)?;
        let real = final_path(&file)?;
        if plain(&real).to_lowercase() != plain(&path.to_string_lossy()).to_lowercase() {
            return Err(io::Error::from_raw_os_error(ERROR_UNTRUSTED_MOUNT_POINT.0 as i32));
        }
        let m = file.metadata()?;
        // A link to a folder is deleted like a file: what is on the other side is left alone.
        let is_link = m.file_attributes() & REPARSE_POINT != 0;
        let bytes = if is_link || m.is_dir() { 0 } else { m.len() };
        Ok(Self { file, path: real, is_folder: m.is_dir() && !is_link, bytes })
    }

    fn rename(&mut self, name: &str) -> io::Result<()> {
        let (folder, _) = self.path.rsplit_once('\\').ok_or(io::ErrorKind::InvalidFilename)?;
        let path = format!("{folder}\\{name}");
        let text: Vec<u16> = path.encode_utf16().collect();
        // One more character than needed: the name must end in zero.
        let bytes = size_of::<FILE_RENAME_INFO>() + text.len() * 2;
        let mut buffer = vec![0u64; bytes.div_ceil(8)];
        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: the buffer is aligned and has room for the structure followed by the name.
        unsafe {
            (*info).FileNameLength = (text.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(text.as_ptr(), (&raw mut (*info).FileName).cast(), text.len());
            SetFileInformationByHandle(self.handle(), FileRenameInfo, info.cast(), bytes as u32)?;
        }
        self.path = path;
        Ok(())
    }

    fn delete_contents(&self, progress: &Progress) -> io::Result<()> {
        for entry in fs::read_dir(&self.path)? {
            if progress.is_stopped() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let child = Self::open(&entry?.path())?;
            let freed = (!child.is_folder).then_some(child.bytes);
            if child.is_folder {
                child.delete_contents(progress)?;
            }
            child.delete()?;
            if let Some(bytes) = freed {
                progress.deleted(bytes);
            }
        }
        Ok(())
    }

    /// Deletes the file, the link or the folder, which must be empty.
    fn delete(self) -> io::Result<()> {
        let info = FILE_DISPOSITION_INFO_EX {
            Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
                FILE_DISPOSITION_FLAG_DELETE.0
                    | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0
                    | FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE.0,
            ),
        };
        // SAFETY: the structure matches the requested class.
        let done = unsafe {
            SetFileInformationByHandle(
                self.handle(),
                FileDispositionInfoEx,
                (&raw const info).cast(),
                size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
            )
        };
        match done {
            // Drives that are not NTFS, such as USB sticks.
            Err(e) if is(&e, &[ERROR_INVALID_PARAMETER, ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED]) => {
                self.delete_the_old_way()
            }
            other => Ok(other?),
        }
    }

    fn delete_the_old_way(&self) -> io::Result<()> {
        let m = self.file.metadata()?;
        let mut permissions = m.permissions();
        // A read-only file cannot be deleted until that mark is removed.
        if permissions.readonly() && m.file_attributes() & REPARSE_POINT == 0 {
            #[expect(clippy::permissions_set_readonly_false, reason = "on Windows it only clears the attribute")]
            permissions.set_readonly(false);
            fs::set_permissions(&self.path, permissions)?;
        }
        let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
        // SAFETY: the structure matches the requested class.
        unsafe {
            SetFileInformationByHandle(
                self.handle(),
                FileDispositionInfo,
                (&raw const info).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )?;
        }
        Ok(())
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.file.as_raw_handle())
    }
}

/// Deletes a path, which must not go through any link. Folders are renamed first: Windows prevents it
/// if anything inside is open, so a folder in use is left whole instead of halfway. If it is asked to stop, the
/// folder keeps its name and what was not deleted yet.
pub fn delete_path(path: &Path, progress: &Progress) -> io::Result<()> {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let mut held = Held::open(path)?;
    if held.is_folder {
        let name = held.path.rsplit('\\').next().unwrap_or_default().to_string();
        held.rename(&format!("~limpiador-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)))?;
        if let Err(e) = held.delete_contents(progress) {
            let _ = held.rename(&name);
            return Err(e);
        }
    }
    held.delete()
}
