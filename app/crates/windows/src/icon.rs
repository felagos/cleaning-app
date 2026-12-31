//! The icon of a file, as an image the window can draw.

use std::mem::size_of;
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_BITFIELDS, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BITMAPV5HEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    HBITMAP, HDC, ReleaseDC,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW};
use windows::core::Interface;

struct Icon(HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: an icon of our own that is only destroyed here.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: a copy of our own, or nothing, that is only deleted here.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

struct Screen(HDC);

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: obtained with `GetDC` for the whole screen.
        unsafe { ReleaseDC(None, self.0) };
    }
}

/// Four bytes for each pixel, from the bottom row to the top one.
fn pixels(screen: &Screen, bitmap: &Bitmap, side: i32) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0 as _,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bytes = vec![0u8; (side * side * 4) as usize];
    // SAFETY: the memory has the size that the header declares.
    let rows = unsafe {
        GetDIBits(screen.0, bitmap.0, 0, side as u32, Some(bytes.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS as _)
    };
    (rows == side).then_some(bytes)
}

/// A file with that image, in the version of the BMP format that has transparency.
fn bmp(side: i32, pixels: &[u8]) -> Vec<u8> {
    const FILE_HEADER: u32 = 14;
    let header = size_of::<BITMAPV5HEADER>() as u32;
    let start = FILE_HEADER + header;
    let mut file = b"BM".to_vec();
    file.extend((start + pixels.len() as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(start.to_le_bytes());
    for n in [header, side as u32, side as u32] {
        file.extend(n.to_le_bytes());
    }
    file.extend(1u16.to_le_bytes());
    file.extend(32u16.to_le_bytes());
    for n in [BI_BITFIELDS.0 as u32, pixels.len() as u32, 0, 0, 0, 0] {
        file.extend(n.to_le_bytes());
    }
    // Where red, green, blue and transparency are, and the usual colors of Windows ("sRGB").
    for n in [0x00ff_0000u32, 0x0000_ff00, 0x0000_00ff, 0xff00_0000, 0x7352_4742] {
        file.extend(n.to_le_bytes());
    }
    file.resize(start as usize, 0);
    file.extend(pixels);
    file
}

/// The icon at that position of a program, a library or an icon file, `side` pixels wide. The file is only read.
pub fn icon_of(path: &Path, position: i32, side: u16) -> Option<Vec<u8>> {
    let side = i32::from(side);
    let mut name = [0u16; 260];
    let text: Vec<u16> = path.to_string_lossy().encode_utf16().collect();
    // One is left for the final zero.
    name[..259].get_mut(..text.len())?.copy_from_slice(&text);
    let mut found = [HICON::default()];
    // SAFETY: the name ends in zero, and there is room for the only icon asked for.
    let count = unsafe { PrivateExtractIconsW(&name, position, side, side, Some(&mut found), None, 0) };
    if count == 0 || count == u32::MAX || found[0].is_invalid() {
        return None;
    }
    let icon = Icon(found[0]);
    let mut info = ICONINFO::default();
    // SAFETY: valid icon and output. Both images are copies that are deleted on drop.
    unsafe { GetIconInfo(icon.0, &mut info) }.ok()?;
    let (color, mask) = (Bitmap(info.hbmColor), Bitmap(info.hbmMask));
    // SAFETY: it is released on drop.
    let screen = Screen(unsafe { GetDC(None) });
    // Those with only two colors keep everything in the mask. Nobody uses them any more.
    let mut image = pixels(&screen, &color, side)?;
    if image.chunks(4).all(|p| p[3] == 0) {
        // Old ones have no transparency of their own: the mask is black where they are drawn.
        let mask = pixels(&screen, &mask, side)?;
        for (p, m) in image.chunks_mut(4).zip(mask.chunks(4)) {
            p[3] = if m[0] == 0 { 255 } else { 0 };
        }
    }
    Some(bmp(side, &image))
}

/// The icon the Start menu shows for the first app of that family. Requires COM initialized on the thread.
pub fn icon_of_app(family: &str, side: u16) -> Option<Vec<u8>> {
    let side = i32::from(side);
    let family = format!("{family}!").to_lowercase();
    // SAFETY: COM objects owned by this thread. The names are copied before releasing them.
    let bitmap = unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).ok()?;
        let apps: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems).ok()?;
        let app = std::iter::from_fn(|| {
            let mut next = [None];
            apps.Next(&mut next, None).ok()?;
            next[0].take()
        })
        .find(|app: &IShellItem| {
            let Ok(name) = app.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { return false };
            let text = name.to_string();
            CoTaskMemFree(Some(name.0.cast()));
            text.is_ok_and(|t| t.to_lowercase().starts_with(&family))
        })?;
        let size = SIZE { cx: side, cy: side };
        Bitmap(app.cast::<IShellItemImageFactory>().ok()?.GetImage(size, SIIGBF_ICONONLY).ok()?)
    };
    // SAFETY: it is released on drop.
    let screen = Screen(unsafe { GetDC(None) });
    let mut image = pixels(&screen, &bitmap, side)?;
    // Its colors come already multiplied by the transparency, and in the file they must not be.
    for p in image.chunks_mut(4) {
        let alpha = u32::from(p[3]);
        for color in &mut p[..3] {
            *color = (u32::from(*color) * 255).checked_div(alpha).unwrap_or(0).min(255) as u8;
        }
    }
    Some(bmp(side, &image))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn reads_the_icon_of_a_program() {
        let explorer = PathBuf::from(std::env::var("windir").unwrap()).join("explorer.exe");
        let image = icon_of(&explorer, 0, 64).unwrap();
        assert_eq!(image.len(), 14 + 124 + 64 * 64 * 4);
        assert_eq!((&image[..2], u32::from_le_bytes(image[10..14].try_into().unwrap())), (&b"BM"[..], 138));
        let alpha = || image[138..].chunks(4).map(|p| p[3]);
        assert!(alpha().any(|a| a == 0) && alpha().any(|a| a == 255), "it has a shape");
    }

    #[test]
    fn reads_the_icon_of_a_store_app() {
        let _com = crate::com::Com::init();
        // The settings of Windows: they are always there.
        let image = icon_of_app("windows.immersivecontrolpanel_cw5n1h2txyewy", 64).unwrap();
        assert_eq!(image.len(), 14 + 124 + 64 * 64 * 4);
        assert!(image[138..].chunks(4).any(|p| p[3] == 255), "something is drawn");
        assert!(icon_of_app("Does.Not.Exist_0000000000000", 64).is_none());
    }

    #[test]
    fn what_has_no_icon_is_not_an_error() {
        assert!(icon_of(&std::env::temp_dir().join("does-not-exist-cleaner.exe"), 0, 64).is_none());
        assert!(icon_of(&std::env::temp_dir().join("a".repeat(300)), 0, 64).is_none());
    }
}
