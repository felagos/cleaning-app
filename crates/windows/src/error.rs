use limpiador_nucleo::puertos::{Causa, ErrorSistema};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, WIN32_ERROR};
use windows::core::{Error, HRESULT};

pub fn es(e: &Error, codigos: &[WIN32_ERROR]) -> bool {
    codigos.iter().any(|c| e.code() == HRESULT::from(*c))
}

pub fn no_existe(e: &Error) -> bool {
    es(e, &[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND])
}

/// Para usar con `map_err`.
pub fn traducir(e: impl Into<Error>) -> ErrorSistema {
    const DE_WIN32: u32 = 0x8007_0000;
    let e = e.into();
    let codigo = e.code().0 as u32;
    ErrorSistema {
        causa: if no_existe(&e) {
            Causa::NoExiste
        } else if es(&e, &[ERROR_ACCESS_DENIED]) {
            Causa::Denegado
        } else {
            Causa::Otra
        },
        codigo: if codigo & 0xffff_0000 == DE_WIN32 { codigo & 0xffff } else { codigo },
        mensaje: e.message(),
    }
}
