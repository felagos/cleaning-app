use crate::com::Com;
use limpiador_nucleo::puertos::Programas;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{IShellLinkW, SHLoadIndirectString, ShellLink};
use windows::core::{HSTRING, Interface};

pub struct ProgramasWindows {
    _com: Rc<Com>,
}

impl ProgramasWindows {
    pub fn nuevo(com: Rc<Com>) -> Self {
        Self { _com: com }
    }
}

impl Programas for ProgramasWindows {
    fn expandir(&self, texto: &str) -> String {
        expandir(texto)
    }

    fn destino_de_acceso(&self, acceso: &Path) -> Option<PathBuf> {
        destino_de(acceso)
    }

    fn version(&self, ruta: &Path) -> Option<(String, String)> {
        version_de(ruta)
    }

    fn traducir(&self, recurso: &str) -> Option<String> {
        traducir(recurso)
    }
}

fn expandir(texto: &str) -> String {
    let origen = HSTRING::from(texto);
    // SAFETY: la primera llamada pide el tamaño y la segunda usa memoria de ese tamaño.
    unsafe {
        let n = ExpandEnvironmentStringsW(&origen, None);
        let mut destino = vec![0u16; n as usize];
        if n == 0 || ExpandEnvironmentStringsW(&origen, Some(&mut destino)) == 0 {
            return texto.into();
        }
        let fin = destino.iter().position(|c| *c == 0).unwrap_or(destino.len());
        String::from_utf16_lossy(&destino[..fin])
    }
}

/// Destino de un acceso directo. Requiere COM iniciado en el hilo.
fn destino_de(acceso: &Path) -> Option<PathBuf> {
    let mut ruta = [0u16; 1024];
    // SAFETY: objeto COM propio de este hilo y memoria con su tamaño real. Solo se lee el acceso.
    unsafe {
        let enlace: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        enlace.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(acceso.as_os_str()), STGM_READ).ok()?;
        enlace.GetPath(&mut ruta, std::ptr::null_mut(), 0).ok()?;
    }
    let fin = ruta.iter().position(|c| *c == 0)?;
    (fin > 0).then(|| PathBuf::from(String::from_utf16_lossy(&ruta[..fin])))
}

/// Descripción y empresa que declara un ejecutable.
fn version_de(ruta: &Path) -> Option<(String, String)> {
    let ruta = HSTRING::from(ruta.as_os_str());
    // SAFETY: se pide el tamaño y se reserva; los punteros devueltos apuntan dentro de `datos`.
    unsafe {
        let n = GetFileVersionInfoSizeW(&ruta, None);
        if n == 0 {
            return None;
        }
        let mut datos = vec![0u32; (n as usize).div_ceil(4)];
        GetFileVersionInfoW(&ruta, None, n, datos.as_mut_ptr().cast()).ok()?;
        let leer = |clave: &str| -> Option<(*const u16, usize)> {
            let (mut p, mut largo) = (std::ptr::null_mut(), 0);
            VerQueryValueW(datos.as_ptr().cast(), &HSTRING::from(clave), &mut p, &mut largo)
                .as_bool()
                .then_some((p as *const u16, largo as usize))
                .filter(|(p, n)| !p.is_null() && *n > 0)
        };
        let (idioma, _) = leer(r"\VarFileInfo\Translation")?;
        let idioma = format!("{:04x}{:04x}", *idioma, *idioma.add(1));
        let texto = |campo: &str| {
            leer(&format!(r"\StringFileInfo\{idioma}\{campo}"))
                .map(|(p, n)| String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
                .map(|t| t.trim_end_matches('\0').trim().to_string())
                .unwrap_or_default()
        };
        Some((texto("FileDescription"), texto("CompanyName")))
    }
}

/// Nombre en el idioma del usuario a partir de una referencia `@{paquete?ms-resource:…}`.
fn traducir(recurso: &str) -> Option<String> {
    if !recurso.starts_with('@') {
        return (!recurso.is_empty()).then(|| recurso.to_string());
    }
    let mut texto = [0u16; 256];
    // SAFETY: memoria de salida propia con su tamaño real.
    unsafe { SHLoadIndirectString(&HSTRING::from(recurso), &mut texto, None) }.ok()?;
    let fin = texto.iter().position(|c| *c == 0)?;
    (fin > 0).then(|| String::from_utf16_lossy(&texto[..fin]))
}
