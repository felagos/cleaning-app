use crate::error::translate;
use cleaner_core::ports::{Child, FileState, Files, SysResult};
use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_DISPOSITION_INFO, FileDispositionInfo, GETFINALPATHNAMEBYHANDLE_FLAGS,
    GetFileInformationByHandle, GetFinalPathNameByHandleW, SetFileInformationByHandle,
};
use windows::core::HRESULT;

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

    fn read_shortcut(&self, path: &Path) -> SysResult<Vec<u8>> {
        read_shortcut(path).map(|(_, bytes)| bytes).map_err(translate)
    }

    fn remove_shortcut(&self, path: &Path, expected: &[u8]) -> SysResult<()> {
        remove_shortcut(path, expected).map_err(translate)
    }

    fn restore_shortcut(&self, path: &Path, bytes: &[u8]) -> SysResult<()> {
        restore_shortcut(path, bytes).map_err(translate)
    }
}

fn file_state_of(path: &Path) -> FileState {
    // A network path may take long to answer, and its failure does not mean it is missing.
    if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") {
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

fn failure(text: &str) -> windows::core::Error {
    windows::core::Error::new(HRESULT(0x8000_4005_u32 as i32), text)
}

/// Checks that the open file really is the one at that path. The user controls the startup folder,
/// and a link could take the elevated process somewhere else.
fn check_location(f: &File, path: &Path) -> windows::core::Result<()> {
    let h = HANDLE(f.as_raw_handle());
    let mut real_path = [0u16; 1024];
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle belongs to `f`, which stays open, and the outputs are our own.
    let length = unsafe {
        GetFileInformationByHandle(h, &mut info)?;
        GetFinalPathNameByHandleW(h, &mut real_path, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize
    };
    let real_path = String::from_utf16_lossy(real_path.get(..length).unwrap_or_default()).to_lowercase();
    let requested = path.to_string_lossy().to_lowercase();
    if real_path.trim_start_matches(r"\\?\") != requested || info.nNumberOfLinks != 1 {
        return Err(failure("El acceso directo no está donde debería y no se ha tocado."));
    }
    Ok(())
}

fn read_shortcut(path: &Path) -> windows::core::Result<(File, Vec<u8>)> {
    const DELETE_AND_READ: u32 = 0x0001_0000 | 0x8000_0000;
    const DO_NOT_FOLLOW_LINKS: u32 = 0x0020_0000;
    const SHARE_READ: u32 = 1;
    let mut f = OpenOptions::new()
        .access_mode(DELETE_AND_READ)
        .share_mode(SHARE_READ)
        .custom_flags(DO_NOT_FOLLOW_LINKS)
        .open(path)?;
    check_location(&f, path)?;
    if f.metadata()?.len() > MAX_SHORTCUT {
        return Err(failure("El acceso directo es demasiado grande para guardar una copia."));
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok((f, bytes))
}

fn delete_open_file(f: &File) -> windows::core::Result<()> {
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
}

fn remove_shortcut(path: &Path, expected: &[u8]) -> windows::core::Result<()> {
    let (f, bytes) = read_shortcut(path)?;
    if bytes != expected {
        return Err(failure("El acceso directo cambió mientras se quitaba y no se ha tocado."));
    }
    delete_open_file(&f)
}

fn restore_shortcut(path: &Path, bytes: &[u8]) -> windows::core::Result<()> {
    const DELETE_AND_WRITE: u32 = 0x0001_0000 | 0x4000_0000 | 0x80;
    let mut f = match OpenOptions::new().write(true).access_mode(DELETE_AND_WRITE).create_new(true).open(path) {
        Ok(f) => f,
        // The program created it again: its own copy is respected.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = check_location(&f, path).and_then(|()| f.write_all(bytes).map_err(Into::into)) {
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
        assert_eq!(file_state_of(Path::new(r"C:\does-not-exist-cleaner\x.exe")), FileState::Missing);
        assert_eq!(file_state_of(Path::new("rundll32")), FileState::Unchecked);
        assert_eq!(file_state_of(Path::new(r"\\server-that-does-not-exist\c\x.exe")), FileState::Unchecked);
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
