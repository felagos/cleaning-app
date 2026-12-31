use crate::com::Com;
use crate::icon::{icon_of, icon_of_app};
use cleaner_core::ports::Programs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{IShellLinkW, SHLoadIndirectString, ShellLink};
use windows::core::{HSTRING, Interface};

pub struct WindowsPrograms {
    _com: Rc<Com>,
}

impl WindowsPrograms {
    pub fn new(com: Rc<Com>) -> Self {
        Self { _com: com }
    }
}

impl Programs for WindowsPrograms {
    fn expand(&self, text: &str) -> String {
        expand(text)
    }

    fn shortcut_target(&self, shortcut: &Path) -> Option<PathBuf> {
        target_of(shortcut)
    }

    fn version(&self, path: &Path) -> Option<(String, String)> {
        version_of(path)
    }

    fn translate(&self, resource: &str) -> Option<String> {
        translate(resource)
    }

    fn icon(&self, path: &Path, position: i32, side: u16) -> Option<Vec<u8>> {
        icon_of(path, position, side)
    }

    fn app_icon(&self, family: &str, side: u16) -> Option<Vec<u8>> {
        icon_of_app(family, side)
    }
}

fn expand(text: &str) -> String {
    let source = HSTRING::from(text);
    // SAFETY: the first call asks for the size and the second uses memory of that size.
    unsafe {
        let n = ExpandEnvironmentStringsW(&source, None);
        let mut destination = vec![0u16; n as usize];
        if n == 0 || ExpandEnvironmentStringsW(&source, Some(&mut destination)) == 0 {
            return text.into();
        }
        let end = destination.iter().position(|c| *c == 0).unwrap_or(destination.len());
        String::from_utf16_lossy(&destination[..end])
    }
}

/// Target of a shortcut. Requires COM initialized on the thread.
fn target_of(shortcut: &Path) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    // SAFETY: COM object owned by this thread and memory with its actual size. The shortcut is only read.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(shortcut.as_os_str()), STGM_READ).ok()?;
        link.GetPath(&mut path, std::ptr::null_mut(), 0).ok()?;
    }
    let end = path.iter().position(|c| *c == 0)?;
    (end > 0).then(|| PathBuf::from(String::from_utf16_lossy(&path[..end])))
}

/// Description and company declared by an executable.
fn version_of(path: &Path) -> Option<(String, String)> {
    let path = HSTRING::from(path.as_os_str());
    // SAFETY: the size is requested and reserved; the returned pointers point inside `buffer`.
    unsafe {
        let n = GetFileVersionInfoSizeW(&path, None);
        if n == 0 {
            return None;
        }
        let mut buffer = vec![0u32; (n as usize).div_ceil(4)];
        GetFileVersionInfoW(&path, None, n, buffer.as_mut_ptr().cast()).ok()?;
        let read = |key: &str| -> Option<(*const u16, usize)> {
            let (mut p, mut length) = (std::ptr::null_mut(), 0);
            VerQueryValueW(buffer.as_ptr().cast(), &HSTRING::from(key), &mut p, &mut length)
                .as_bool()
                .then_some((p as *const u16, length as usize))
                .filter(|(p, n)| !p.is_null() && *n > 0)
        };
        let (language, _) = read(r"\VarFileInfo\Translation")?;
        let language = format!("{:04x}{:04x}", *language, *language.add(1));
        let text = |field: &str| {
            read(&format!(r"\StringFileInfo\{language}\{field}"))
                .map(|(p, n)| String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
                .map(|t| t.trim_end_matches('\0').trim().to_string())
                .unwrap_or_default()
        };
        Some((text("FileDescription"), text("CompanyName")))
    }
}

/// Name in the user's language from a reference such as `@{package?ms-resource:…}`.
fn translate(resource: &str) -> Option<String> {
    if !resource.starts_with('@') {
        return (!resource.is_empty()).then(|| resource.to_string());
    }
    let mut text = [0u16; 256];
    // SAFETY: output memory of our own with its actual size.
    unsafe { SHLoadIndirectString(&HSTRING::from(resource), &mut text, None) }.ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}
