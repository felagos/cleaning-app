//! El único sitio donde el núcleo se conecta con Windows. Un área nueva se añade a `AREAS`.

use limpiador_nucleo::area::{AreaReversible, Modo};
use limpiador_nucleo::catalogo::Catalogo;
use limpiador_nucleo::inicio::Inicio;
use limpiador_nucleo::limpieza::{Balance, Encargo};
use limpiador_nucleo::motor::Entrada;
use limpiador_nucleo::ordenes::{self, Areas, codigo};
use limpiador_nucleo::puertos::{Almacen as _, Fallo, Sistema};
use limpiador_nucleo::registro::Registro;
use limpiador_windows_adaptadores::{BuzonRegistro, Historial, Runas, es_administrador, sid_actual, sistema};

pub use limpiador_windows_adaptadores::{LimpiadorWindows, fecha_local};

pub static CATALOGO: Catalogo = Catalogo::DE_WINDOWS;
pub static INICIO: Inicio = Inicio::DE_WINDOWS;
pub static REGISTRO: Registro = Registro::DE_WINDOWS;

static AREAS: &Areas = &[&CATALOGO, &INICIO, &REGISTRO];

pub fn area_de(id: &str) -> Option<&'static dyn AreaReversible> {
    AREAS.iter().copied().find(|a| a.reconoce(id))
}

/// Este equipo, para el usuario que ha abierto la ventana. Recibe también su SID.
pub fn con_usuario<T>(leer: impl FnOnce(&str, &Sistema) -> T) -> Result<T, String> {
    let sid = sid_actual().map_err(|e| e.message())?;
    Ok(leer(&sid, &sistema(&sid)))
}

pub fn historial() -> Result<Vec<Entrada>, String> {
    Historial::del_equipo().leer()
}

pub fn pedir_cambio(area: &dyn AreaReversible, modo: Modo, operacion: &str, ids: &[String]) -> Result<(), Fallo> {
    let sid = sid_actual().map_err(|e| Fallo::Otro(e.message()))?;
    ordenes::pedir_cambio(&Runas, area, modo, operacion, &sid, ids)
}

pub fn pedir_deshacer(referencias: &[String]) -> Result<(), Fallo> {
    ordenes::pedir_deshacer(&Runas, referencias)
}

pub fn pedir_limpieza(operacion: &str, encargos: &[Encargo]) -> Result<Balance, Fallo> {
    ordenes::pedir_limpieza(&Runas, &BuzonRegistro, operacion, encargos)
}

/// Atiende un encargo de la ventana. Devuelve `None` si la aplicación se abrió de forma normal.
pub fn atender() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !ordenes::es_encargo(&args, AREAS) {
        return None;
    }
    let Some(orden) = ordenes::interpretar(&args, AREAS) else { return Some(codigo::ORDEN_INVALIDA) };
    if !es_administrador() {
        return Some(codigo::SIN_PERMISOS);
    }
    let limpiador = LimpiadorWindows::de_este_equipo();
    let hecho = ordenes::atender(orden, &|sid| sistema(sid), &Historial::del_equipo(), &limpiador, &BuzonRegistro);
    Some(if hecho.is_ok() { codigo::HECHO } else { codigo::SIN_HISTORIAL })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn las_areas_no_se_pisan() {
        let ordenes: HashSet<_> = AREAS.iter().map(|a| a.orden()).collect();
        assert_eq!(ordenes.len(), AREAS.len());
        for id in ["TrkWks", "inicio-0123456789abcdef", "resto-0123456789abcdef"] {
            assert_eq!(AREAS.iter().filter(|a| a.reconoce(id)).count(), 1, "{id}");
        }
        assert!(area_de("WinDefend").is_none());
    }
}
