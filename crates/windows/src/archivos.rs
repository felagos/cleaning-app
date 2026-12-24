use crate::error::traducir;
use limpiador_nucleo::puertos::{Archivo, Archivos, Hecho, Hijo};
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

pub struct ArchivosWindows;

impl Archivos for ArchivosWindows {
    fn estado(&self, ruta: &Path) -> Archivo {
        estado_de(ruta)
    }

    fn hijos(&self, carpeta: &Path) -> Vec<Hijo> {
        const ES_ENLACE: u32 = 0x400;
        let entradas = std::fs::read_dir(carpeta).into_iter().flatten().flatten();
        entradas
            .filter_map(|f| {
                // En Windows, los datos de `DirEntry` no siguen enlaces.
                let m = f.metadata().ok()?;
                Some(Hijo {
                    ruta: f.path(),
                    nombre: f.file_name().to_string_lossy().into_owned(),
                    es_archivo: m.is_file(),
                    es_carpeta: m.is_dir(),
                    es_enlace: m.file_attributes() & ES_ENLACE != 0,
                })
            })
            .collect()
    }

    fn leer_acceso(&self, ruta: &Path) -> Hecho<Vec<u8>> {
        leer_acceso(ruta).map(|(_, bytes)| bytes).map_err(traducir)
    }

    fn quitar_acceso(&self, ruta: &Path, esperado: &[u8]) -> Hecho<()> {
        quitar_acceso(ruta, esperado).map_err(traducir)
    }

    fn devolver_acceso(&self, ruta: &Path, bytes: &[u8]) -> Hecho<()> {
        devolver_acceso(ruta, bytes).map_err(traducir)
    }
}

fn estado_de(ruta: &Path) -> Archivo {
    // Una ruta de red puede tardar mucho en responder, y que falle no significa que falte.
    if !ruta.is_absolute() || ruta.to_string_lossy().starts_with(r"\\") {
        return Archivo::SinComprobar;
    }
    match ruta.try_exists() {
        Ok(true) => Archivo::Existe,
        // Solo falta de verdad si su disco está accesible.
        Ok(false) if ruta.ancestors().last().is_some_and(|r| r.exists()) => Archivo::Falta,
        _ => Archivo::SinComprobar,
    }
}

const MAXIMO_ACCESO: u64 = 64 * 1024;

fn fallo(texto: &str) -> windows::core::Error {
    windows::core::Error::new(HRESULT(0x8000_4005_u32 as i32), texto)
}

/// Comprueba que el archivo abierto es de verdad el de esa ruta. La carpeta de inicio la controla
/// el usuario, y un enlace podría llevar al proceso con permisos a otro sitio.
fn comprobar_sitio(f: &File, ruta: &Path) -> windows::core::Result<()> {
    let h = HANDLE(f.as_raw_handle());
    let mut real = [0u16; 1024];
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: el identificador pertenece a `f`, que sigue abierto, y las salidas son propias.
    let largo = unsafe {
        GetFileInformationByHandle(h, &mut info)?;
        GetFinalPathNameByHandleW(h, &mut real, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize
    };
    let real = String::from_utf16_lossy(real.get(..largo).unwrap_or_default()).to_lowercase();
    let pedida = ruta.to_string_lossy().to_lowercase();
    if real.trim_start_matches(r"\\?\") != pedida || info.nNumberOfLinks != 1 {
        return Err(fallo("El acceso directo no está donde debería y no se ha tocado."));
    }
    Ok(())
}

fn leer_acceso(ruta: &Path) -> windows::core::Result<(File, Vec<u8>)> {
    const BORRAR_Y_LEER: u32 = 0x0001_0000 | 0x8000_0000;
    const SIN_SEGUIR_ENLACES: u32 = 0x0020_0000;
    const COMPARTIR_LECTURA: u32 = 1;
    let mut f = OpenOptions::new()
        .access_mode(BORRAR_Y_LEER)
        .share_mode(COMPARTIR_LECTURA)
        .custom_flags(SIN_SEGUIR_ENLACES)
        .open(ruta)?;
    comprobar_sitio(&f, ruta)?;
    if f.metadata()?.len() > MAXIMO_ACCESO {
        return Err(fallo("El acceso directo es demasiado grande para guardar una copia."));
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok((f, bytes))
}

fn borrar_abierto(f: &File) -> windows::core::Result<()> {
    let orden = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: la estructura corresponde a la clase pedida; se borra el archivo ya comprobado.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(f.as_raw_handle()),
            FileDispositionInfo,
            (&raw const orden).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
}

fn quitar_acceso(ruta: &Path, esperado: &[u8]) -> windows::core::Result<()> {
    let (f, bytes) = leer_acceso(ruta)?;
    if bytes != esperado {
        return Err(fallo("El acceso directo cambió mientras se quitaba y no se ha tocado."));
    }
    borrar_abierto(&f)
}

fn devolver_acceso(ruta: &Path, bytes: &[u8]) -> windows::core::Result<()> {
    const BORRAR_Y_ESCRIBIR: u32 = 0x0001_0000 | 0x4000_0000 | 0x80;
    let mut f = match OpenOptions::new().write(true).access_mode(BORRAR_Y_ESCRIBIR).create_new(true).open(ruta) {
        Ok(f) => f,
        // El programa ya lo ha vuelto a crear: se respeta el suyo.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = comprobar_sitio(&f, ruta).and_then(|()| f.write_all(bytes).map_err(Into::into)) {
        let _ = borrar_abierto(&f);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn un_disco_desconectado_no_cuenta_como_ausente() {
        let libre = ('A'..='Z').rev().map(|l| format!("{l}:\\")).find(|r| !Path::new(r).exists()).unwrap();
        assert_eq!(estado_de(&PathBuf::from(libre).join("x.exe")), Archivo::SinComprobar);
        assert_eq!(estado_de(Path::new(r"C:\no-existe-limpiador\x.exe")), Archivo::Falta);
        assert_eq!(estado_de(Path::new("rundll32")), Archivo::SinComprobar);
        assert_eq!(estado_de(Path::new(r"\\servidor-que-no-existe\c\x.exe")), Archivo::SinComprobar);
    }

    #[test]
    fn no_quita_un_acceso_con_mas_de_un_nombre() {
        let carpeta = std::env::temp_dir().join(format!("limpiador-prueba-doble-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let carpeta =
            PathBuf::from(std::fs::canonicalize(carpeta).unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
        std::fs::write(carpeta.join("original.txt"), b"x").unwrap();
        std::fs::hard_link(carpeta.join("original.txt"), carpeta.join("trampa.lnk")).unwrap();
        assert!(leer_acceso(&carpeta.join("trampa.lnk")).is_err());
        assert!(carpeta.join("trampa.lnk").exists());
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
