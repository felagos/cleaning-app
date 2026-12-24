//! Órdenes que abren programas, tal como aparecen en el registro.

use crate::puertos::Programas;
use std::path::PathBuf;

/// Programa que abre una orden. Muchas entradas llevan espacios en la ruta y ninguna comilla.
pub fn programa_de(orden: &str, p: &dyn Programas) -> Option<PathBuf> {
    let orden = p.expandir(orden.trim());
    if let Some(resto) = orden.strip_prefix('"') {
        return Some(PathBuf::from(resto.split('"').next()?));
    }
    let minusculas = orden.to_ascii_lowercase();
    let fin = minusculas
        .match_indices(".exe")
        .map(|(i, t)| i + t.len())
        .find(|fin| minusculas[*fin..].chars().next().is_none_or(char::is_whitespace))
        .or_else(|| orden.find(char::is_whitespace))
        .unwrap_or(orden.len());
    Some(PathBuf::from(orden[..fin].trim_end_matches(',')))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::memoria::Memoria;

    #[test]
    fn saca_el_programa_de_cada_forma_de_orden() {
        for (orden, ruta) in [
            (r#""D:\Steam\steam.exe" -silent"#, r"D:\Steam\steam.exe"),
            (
                r"C:\Program Files\Docker\Docker\Docker Desktop.exe",
                r"C:\Program Files\Docker\Docker\Docker Desktop.exe",
            ),
            (r#"C:\Program Files\P\P.Launcher.exe "----ms:a.exe""#, r"C:\Program Files\P\P.Launcher.exe"),
            (r"C:\a.exe.d\b.exe -x", r"C:\a.exe.d\b.exe"),
            ("rundll32 algo.dll", "rundll32"),
            (r"%windir%\system32\x.exe", r"C:\Windows\system32\x.exe"),
        ] {
            assert_eq!(programa_de(orden, &Memoria::default()), Some(PathBuf::from(ruta)), "{orden}");
        }
    }
}
