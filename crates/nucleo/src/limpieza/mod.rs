//! Archivos y rastros que se pueden borrar. Lo que se borra aquí no se puede recuperar, así que:
//!
//! * solo se mira en las carpetas de `ZONAS`, nunca en otras;
//! * no se siguen enlaces a otras carpetas;
//! * se omite lo que esté en uso y lo que se haya tocado hace poco, donde eso importa;
//! * se borra exactamente lo que se enseñó, no lo que haya aparecido después.

mod zonas;

use crate::cambio::{a_hex, de_hex};
use crate::puertos::Limpiador;
use std::path::{Path, PathBuf};

pub use zonas::ZONAS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apartado {
    Archivos,
    Rastros,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Local,
    LocalBajo,
    Itinerante,
    Perfil,
    DatosPrograma,
    Windows,
}

#[derive(Clone, Copy, Debug)]
pub enum Filtro {
    Todo,
    /// Solo los archivos cuyo nombre empieza y termina así, sin distinguir mayúsculas.
    Nombre(&'static str, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Origen {
    /// Contenido de estas carpetas. Un tramo `*` equivale a cualquier subcarpeta.
    Carpetas(&'static [(Base, &'static str, Filtro)]),
    Papelera,
    /// Claves del registro del usuario que solo guardan historial.
    Claves(&'static [(&'static str, &'static str)]),
}

#[derive(Clone, Copy, Debug)]
pub struct Zona {
    pub id: &'static str,
    pub apartado: Apartado,
    pub nombre: &'static str,
    pub que_es: &'static str,
    pub consecuencia: &'static str,
    /// Windows o los programas lo vuelven a crear solos. Si es falso, hay que elegirlo a mano.
    pub se_regenera: bool,
    pub avanzado: bool,
    /// Está en carpetas de Windows y exige permiso de administrador.
    pub sistema: bool,
    /// Se omite lo modificado hace menos de un día.
    pub reposo: bool,
    pub origen: Origen,
}

pub fn buscar(id: &str) -> Option<&'static Zona> {
    ZONAS.iter().find(|z| z.id == id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objetivo {
    Ruta(PathBuf),
    /// El archivo guardado en la Papelera y su ficha con el nombre original.
    Papelera {
        datos: PathBuf,
        ficha: PathBuf,
    },
    Clave(&'static str),
    /// Carpeta que solo se puede leer con permisos: se limpia entera, sin conocer su contenido.
    ZonaEntera,
}

#[derive(Clone, Debug)]
pub struct Pieza {
    pub objetivo: Objetivo,
    pub nombre: String,
    /// Dónde está o, en la Papelera, de dónde venía.
    pub lugar: String,
    pub bytes: u64,
    pub elementos: u64,
}

#[derive(Clone, Debug)]
pub struct Hallazgo {
    pub zona: &'static Zona,
    /// De mayor a menor tamaño.
    pub piezas: Vec<Pieza>,
}

impl Hallazgo {
    pub fn bytes(&self) -> u64 {
        self.piezas.iter().map(|p| p.bytes).sum()
    }
}

/// Mira todas las zonas a la vez. No borra ni cambia nada.
pub fn analizar(limpiador: &dyn Limpiador, cancelado: &(dyn Fn() -> bool + Sync)) -> Vec<Hallazgo> {
    let mut hallazgos: Vec<Hallazgo> = std::thread::scope(|s| {
        let hilos: Vec<_> = ZONAS.iter().map(|z| s.spawn(move || limpiador.analizar(z, &|| cancelado()))).collect();
        hilos.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    hallazgos.retain(|h| !h.piezas.is_empty());
    hallazgos
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balance {
    pub bytes: u64,
    pub borrados: u64,
    /// En uso o protegidos: se han dejado como estaban, o a medias si algo se bloqueó durante el borrado.
    pub omitidos: u64,
}

impl Balance {
    pub fn sumar(&mut self, otro: Self) {
        self.bytes += otro.bytes;
        self.borrados += otro.borrados;
        self.omitidos += otro.omitidos;
    }
}

// ---- Encargo con permisos ------------------------------------------------------------------

/// Lo que se pide borrar en una zona del sistema: entera o solo algunas rutas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encargo {
    pub zona: String,
    pub rutas: Option<Vec<PathBuf>>,
}

/// Texto para pasarlo como argumento: `zona` o `zona:ruta:ruta`, con las rutas en hexadecimal.
pub fn a_argumento(encargos: &[Encargo]) -> String {
    let partes: Vec<String> = encargos
        .iter()
        .map(|e| {
            let mut t = e.zona.clone();
            for r in e.rutas.iter().flatten() {
                t.push(':');
                t.push_str(&a_hex(r.to_string_lossy().as_bytes()));
            }
            t
        })
        .collect();
    partes.join(",")
}

pub fn de_argumento(texto: &str) -> Option<Vec<Encargo>> {
    texto
        .split(',')
        .map(|parte| {
            let mut campos = parte.split(':');
            let zona = buscar(campos.next()?).filter(|z| z.sistema)?;
            let rutas: Vec<PathBuf> =
                campos.map(|h| String::from_utf8(de_hex(h)?).ok().map(PathBuf::from)).collect::<Option<_>>()?;
            Some(Encargo { zona: zona.id.into(), rutas: (!rutas.is_empty()).then_some(rutas) })
        })
        .collect()
}

/// Windows no distingue mayúsculas en las rutas: `C:\Windows` y `C:\WINDOWS` son la misma.
fn misma_ruta(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Parte con permisos. Vuelve a analizar por su cuenta y solo borra lo que encuentra ella misma,
/// así que una ruta ajena a la zona no sirve de nada.
pub fn atender(encargos: &[Encargo], limpiador: &dyn Limpiador) -> Balance {
    let mut total = Balance::default();
    for e in encargos {
        let Some(zona) = buscar(&e.zona).filter(|z| z.sistema) else { continue };
        let mut hallazgo = limpiador.analizar(zona, &|| false);
        if let Some(rutas) = &e.rutas {
            hallazgo
                .piezas
                .retain(|p| matches!(&p.objetivo, Objetivo::Ruta(r) if rutas.iter().any(|x| misma_ruta(x, r))));
        }
        total.sumar(limpiador.borrar(&hallazgo.piezas));
    }
    total
}

/// Tamaño en palabras, con coma decimal: «6,8 GB».
pub fn tamano(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut valor = bytes as f64 / 1024.0;
    let mut i = 0;
    while valor >= 1000.0 && i + 1 < UNIDADES.len() {
        valor /= 1024.0;
        i += 1;
    }
    let texto = if valor < 10.0 && i > 0 { format!("{valor:.1}") } else { format!("{valor:.0}") };
    format!("{} {}", texto.replace('.', ","), UNIDADES[i])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_encargo_solo_admite_zonas_del_sistema() {
        let e = vec![Encargo { zona: "errores-windows".into(), rutas: Some(vec![r"C:\ñ a\b.dmp".into()]) }];
        assert_eq!(de_argumento(&a_argumento(&e)), Some(e));
        assert_eq!(de_argumento("temporales"), None, "una zona del usuario no se limpia con permisos");
        assert_eq!(de_argumento("inventada"), None);
        assert_eq!(de_argumento("errores-windows:zz"), None);
    }

    #[test]
    fn escribe_tamanos_legibles() {
        assert_eq!(tamano(0), "0 bytes");
        assert_eq!(tamano(2048), "2 KB");
        assert_eq!(tamano(6_800 * 1024 * 1024), "6,6 GB");
        assert_eq!(tamano(1010 * 1024 * 1024), "1,0 GB");
        assert_eq!(tamano(25 * 1024 * 1024 * 1024), "25 GB");
    }
}
