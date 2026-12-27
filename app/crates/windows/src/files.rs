use crate::error::translate;
use crate::recycle::is_plain_folder;
use cleaner_core::ports::{Child, FileState, Files, SysResult, SystemError};
use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, Prefix};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_DISPOSITION_INFO, FileDispositionInfo, GETFINALPATHNAMEBYHANDLE_FLAGS,
    GetFileInformationByHandle, GetFinalPathNameByHandleW, SetFileInformationByHandle,
};

pub struct WindowsFiles;

impl Files for WindowsFiles {
    fn status(&self, path: &Path) -> FileState {
        file_state_of(path)
    }

    fn children_of(&self, folder: &Path) -> Vec<Child> {
        const REPARSE_POINT: u32 = 0x400;
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .filter_map(|f| {
                // On Windows, `DirEntry` data does not follow links.
                let m = f.metadata().ok()?;
                Some(Child {
                    path: f.path(),
                    name: f.file_name().to_string_lossy().into_owned(),
                    is_regular_file: m.is_file(),
                    is_folder: m.is_dir(),
                    is_link: m.file_attributes() & REPARSE_POINT != 0,
                })
            })
            .collect()
    }

    fn folder_size(&self, folder: &Path) -> Option<u64> {
        fn walk(s: &WindowsFiles, folder: &Path) -> u64 {
            let children = s.children_of(folder).into_iter().filter(|c| !c.is_link);
            children
                .map(|c| if c.is_folder { walk(s, &c.path) } else { c.path.metadata().map_or(0, |m| m.len()) })
                .sum()
        }
        // The state is asked first, so that a network path is not even tried.
        let is_there = file_state_of(folder) == FileState::Exists && is_plain_folder(folder);
        is_there.then(|| walk(self, folder))
    }

    fn read_shortcut(&self, path: &Path) -> SysResult<Vec<u8>> {
        read_shortcut(path).map(|(_, bytes)| bytes)
    }

    fn remove_shortcut(&self, path: &Path, expected: &[u8]) -> SysResult<()> {
        remove_shortcut(path, expected)
    }

    fn restore_shortcut(&self, path: &Path, bytes: &[u8]) -> SysResult<()> {
        restore_shortcut(path, bytes)
    }
}

fn file_state_of(path: &Path) -> FileState {
    // Only paths with a drive letter. A network path may take long to answer, its failure does not mean it is missing,
    // and the elevated process must not contact a server chosen by whoever wrote the path. Windows also accepts it
    // written with `/`, so the prefix is looked at and not the text.
    let has_drive =
        matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)));
    if !path.is_absolute() || !has_drive {
        return FileState::Unchecked;
    }
    match path.try_exists() {
        Ok(true) => FileState::Exists,
        // It is only truly missing if its drive is accessible.
        Ok(false) if path.ancestors().last().is_some_and(|r| r.exists()) => FileState::Missing,
        _ => FileState::Unchecked,
    }
}

const MAX_SHORTCUT: u64 = 64 * 1024;

/// Checks that the open file really is the one at that path. The user controls the startup folder,
/// and a link could take the elevated process somewhere else.
fn check_location(f: &File, path: &Path) -> SysResult<()> {
    let h = HANDLE(f.as_raw_handle());
    let mut real_path = [0u16; 1024];
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle belongs to `f`, which stays open, and the outputs are our own.
    let length = unsafe {
        GetFileInformationByHandle(h, &mut info).map_err(translate)?;
        GetFinalPathNameByHandleW(h, &mut real_path, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize
    };
    let real_path = String::from_utf16_lossy(real_path.get(..length).unwrap_or_default()).to_lowercase();
    let requested = path.to_string_lossy().to_lowercase();
    if real_path.trim_start_matches(r"\\?\") != requested || info.nNumberOfLinks != 1 {
        return Err(SystemError::new("errors.shortcutMoved"));
    }
    Ok(())
}

fn read_shortcut(path: &Path) -> SysResult<(File, Vec<u8>)> {
    const DELETE_AND_READ: u32 = 0x0001_0000 | 0x8000_0000;
    const DO_NOT_FOLLOW_LINKS: u32 = 0x0020_0000;
    const SHARE_READ: u32 = 1;
    let mut f = OpenOptions::new()
        .access_mode(DELETE_AND_READ)
        .share_mode(SHARE_READ)
        .custom_flags(DO_NOT_FOLLOW_LINKS)
        .open(path)
        .map_err(translate)?;
    check_location(&f, path)?;
    if f.metadata().map_err(translate)?.len() > MAX_SHORTCUT {
        return Err(SystemError::new("errors.shortcutTooLarge"));
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).map_err(translate)?;
    Ok((f, bytes))
}

fn delete_open_file(f: &File) -> SysResult<()> {
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: the structure matches the requested class; the file already checked is deleted.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(f.as_raw_handle()),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(translate)
}

fn remove_shortcut(path: &Path, expected: &[u8]) -> SysResult<()> {
    let (f, bytes) = read_shortcut(path)?;
    if bytes != expected {
        return Err(SystemError::new("errors.shortcutChanged"));
    }
    delete_open_file(&f)
}

fn restore_shortcut(path: &Path, bytes: &[u8]) -> SysResult<()> {
    const DELETE_AND_WRITE: u32 = 0x0001_0000 | 0x4000_0000 | 0x80;
    let mut f = match OpenOptions::new().write(true).access_mode(DELETE_AND_WRITE).create_new(true).open(path) {
        Ok(f) => f,
        // The program created it again: its own copy is respected.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(e) => return Err(translate(e)),
    };
    if let Err(e) = check_location(&f, path).and_then(|()| f.write_all(bytes).map_err(translate)) {
        let _ = delete_open_file(&f);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_disconnected_drive_does_not_count_as_missing() {
        let unused_drive = ('A'..='Z').rev().map(|l| format!("{l}:\\")).find(|r| !Path::new(r).exists()).unwrap();
        assert_eq!(file_state_of(&PathBuf::from(unused_drive).join("x.exe")), FileState::Unchecked);
        assert_eq!(file_state_of(&std::env::temp_dir().join(r"does-not-exist-cleaner\x.exe")), FileState::Missing);
        assert_eq!(file_state_of(Path::new("rundll32")), FileState::Unchecked);
        assert_eq!(file_state_of(Path::new(r"\\server-that-does-not-exist\c\x.exe")), FileState::Unchecked);
    }

    #[test]
    fn only_looks_at_paths_with_a_drive_letter() {
        let folder = std::env::temp_dir();
        let existing = folder.to_string_lossy();
        assert_eq!(file_state_of(&folder), FileState::Exists);
        assert_eq!(file_state_of(Path::new(&existing.replace('\\', "/"))), FileState::Exists);
        // These exist or could answer: `Unchecked` means that they were not even tried.
        for prefix in [r"\\?\", r"\\.\", "//?/", "//./", r"\/.\", r"/\?/"] {
            assert_eq!(file_state_of(Path::new(&format!("{prefix}{existing}"))), FileState::Unchecked, "{prefix}");
        }
        for path in ["//./pipe/x", "//localhost/c$/Windows", r"\/localhost\c$\Windows", r"/\localhost/c$/Windows"] {
            assert_eq!(file_state_of(Path::new(path)), FileState::Unchecked, "{path}");
        }
    }

    #[test]
    fn does_not_remove_a_shortcut_with_more_than_one_name() {
        let folder = std::env::temp_dir().join(format!("cleaner-test-double-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let folder =
            PathBuf::from(std::fs::canonicalize(folder).unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
        std::fs::write(folder.join("original.txt"), b"x").unwrap();
        std::fs::hard_link(folder.join("original.txt"), folder.join("trap.lnk")).unwrap();
        assert!(read_shortcut(&folder.join("trap.lnk")).is_err());
        assert!(folder.join("trap.lnk").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
