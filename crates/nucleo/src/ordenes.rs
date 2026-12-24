//! El encargo que la ventana, sin permisos, hace a la copia de la aplicación que sí los tiene.

use crate::area::{AreaReversible, Modo};
use crate::limpieza::{self, Balance, Encargo};
use crate::motor;
use crate::puertos::{Almacen, Buzon, Elevador, Fallo, Limpiador, Sistema};

const DESHACER: &str = "--deshacer";
const LIMPIAR: &str = "--limpiar";
/// Margen bajo el máximo de Windows para una línea de órdenes.
const MAXIMO_ARGUMENTO: usize = 30_000;

/// Con qué termina el proceso con permisos.
pub mod codigo {
    pub const HECHO: i32 = 0;
    pub const ORDEN_INVALIDA: i32 = 2;
    pub const SIN_PERMISOS: i32 = 3;
    pub const SIN_HISTORIAL: i32 = 4;
}

/// Todas las áreas de la aplicación.
pub type Areas = [&'static dyn AreaReversible];

pub enum Orden {
    Cambiar { area: &'static dyn AreaReversible, modo: Modo, operacion: String, sid: String, ids: Vec<String> },
    Deshacer(Vec<(String, String)>),
    Limpiar { operacion: String, encargos: Vec<Encargo> },
}

fn es_operacion(t: &str) -> bool {
    !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit())
}

fn es_sid(t: &str) -> bool {
    t.starts_with("S-1-") && t.len() < 190 && t[4..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Si la aplicación se ha abierto para atender un encargo, sea válido o no.
pub fn es_encargo(args: &[String], areas: &Areas) -> bool {
    args.first().is_some_and(|a| a == DESHACER || a == LIMPIAR || areas.iter().any(|x| x.orden() == a))
}

/// Lo que llega aquí se ejecuta con permisos, así que se comprueba todo antes de usarlo en rutas.
pub fn interpretar(args: &[String], areas: &Areas) -> Option<Orden> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [DESHACER, refs] => refs
            .split(',')
            .map(|r| {
                let (operacion, id) = r.split_once('/')?;
                (es_operacion(operacion) && areas.iter().any(|a| a.reconoce(id))).then(|| (operacion.into(), id.into()))
            })
            .collect::<Option<Vec<_>>>()
            .map(Orden::Deshacer),
        [LIMPIAR, operacion, lista] if es_operacion(operacion) => {
            limpieza::de_argumento(lista).map(|encargos| Orden::Limpiar { operacion: (*operacion).into(), encargos })
        }
        [orden, resto @ ..] => {
            let area = *areas.iter().find(|a| a.orden() == *orden)?;
            // El modo solo se indica si el área tiene más de uno.
            let (modo, resto) = match (area.modos(), resto) {
                ([unico], _) => (*unico, resto),
                (varios, [modo, resto @ ..]) => (Modo::de_texto(modo).filter(|m| varios.contains(m))?, resto),
                _ => return None,
            };
            let [operacion, sid, ids] = resto else { return None };
            let ids: Vec<String> = ids.split(',').map(Into::into).collect();
            (es_operacion(operacion) && es_sid(sid) && ids.iter().all(|id| area.reconoce(id))).then(|| Orden::Cambiar {
                area,
                modo,
                operacion: (*operacion).into(),
                sid: (*sid).into(),
                ids,
            })
        }
        [] => None,
    }
}

// ---- En la ventana -------------------------------------------------------------------------

fn pedir(elevador: &dyn Elevador, argumentos: &str, demasiado: &str) -> Result<(), Fallo> {
    if argumentos.len() > MAXIMO_ARGUMENTO {
        return Err(Fallo::Otro(demasiado.into()));
    }
    elevador.pedir(argumentos)
}

const DEMASIADAS: &str = "Hay demasiadas entradas elegidas. Hazlo en varias tandas.";

pub fn pedir_cambio(
    elevador: &dyn Elevador,
    area: &dyn AreaReversible,
    modo: Modo,
    operacion: &str,
    sid: &str,
    ids: &[String],
) -> Result<(), Fallo> {
    let modo = if area.modos().len() > 1 { format!(" {}", modo.a_texto()) } else { String::new() };
    pedir(elevador, &format!("{}{modo} {operacion} {sid} {}", area.orden(), ids.join(",")), DEMASIADAS)
}

pub fn pedir_deshacer(elevador: &dyn Elevador, referencias: &[String]) -> Result<(), Fallo> {
    pedir(elevador, &format!("{DESHACER} {}", referencias.join(",")), DEMASIADAS)
}

pub fn pedir_limpieza(
    elevador: &dyn Elevador,
    buzon: &dyn Buzon,
    operacion: &str,
    encargos: &[Encargo],
) -> Result<Balance, Fallo> {
    let lista = limpieza::a_argumento(encargos);
    let demasiado = "Hay demasiados archivos del sistema elegidos uno a uno. Marca la categoría entera.";
    pedir(elevador, &format!("{LIMPIAR} {operacion} {lista}"), demasiado)?;
    buzon.recoger(operacion).map_err(Fallo::Otro)
}

// ---- En el proceso con permisos ------------------------------------------------------------

/// Ejecuta una orden ya comprobada. `para` crea el sistema de un usuario.
pub fn atender(
    orden: Orden,
    para: &dyn Fn(&str) -> Sistema,
    almacen: &dyn Almacen,
    limpiador: &dyn Limpiador,
    buzon: &dyn Buzon,
) -> Result<(), String> {
    match orden {
        Orden::Cambiar { area, modo, operacion, sid, ids } => {
            motor::aplicar(area, modo, &operacion, &sid, &ids, &para(&sid), almacen)
        }
        Orden::Deshacer(referencias) => motor::deshacer(&referencias, para, almacen),
        Orden::Limpiar { operacion, encargos } => buzon.dejar(&operacion, limpieza::atender(&encargos, limpiador)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::catalogo::Catalogo;
    use crate::inicio::Inicio;
    use crate::registro::Registro;
    use std::cell::RefCell;

    static AREAS: &Areas = &[&Catalogo::DE_WINDOWS, &Inicio::DE_WINDOWS, &Registro::DE_WINDOWS];
    const SID: &str = "S-1-5-21-1-2-3-1001";

    fn args(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).into()).collect()
    }

    #[test]
    fn acepta_solo_encargos_validos() {
        for bueno in [
            vec!["--aplicar", "123", SID, "TrkWks,copilot"],
            vec!["--deshacer", "123/TrkWks,124/copilot,125/inicio-0123456789abcdef,126/resto-0123456789abcdef"],
            vec!["--limpiar", "123", "temporales-windows,windows-update"],
            vec!["--inicio", "quitar", "123", SID, "inicio-0123456789abcdef"],
            vec!["--restos", "123", SID, "resto-0123456789abcdef"],
        ] {
            assert!(interpretar(&args(&bueno), AREAS).is_some(), "{bueno:?}");
        }
        for malo in [
            vec!["--aplicar", "123", SID, "WinDefend"],
            vec!["--aplicar", "123", SID, "TrkWks,"],
            vec!["--aplicar", "123", SID, ""],
            vec!["--aplicar", r"..\x", SID, "TrkWks"],
            vec!["--aplicar", "123", r"S-1-5\Software", "TrkWks"],
            vec!["--aplicar", "quitar", "123", SID, "TrkWks"],
            vec!["--deshacer", r"1\2/TrkWks"],
            vec!["--deshacer", "123/WinDefend"],
            vec!["--deshacer", ""],
            vec!["--limpiar", "123", "papelera"],
            vec!["--restos", "123", SID, "inicio-0123456789abcdef"],
            vec!["--inicio", "quitar", "123", SID, "TrkWks"],
            vec!["--inicio", "borrar", "123", SID, "inicio-0123456789abcdef"],
            vec!["--inicio", "123", SID, "inicio-0123456789abcdef"],
            vec!["--limpiar", "x", "temporales-windows"],
            vec!["--otra"],
            vec![],
        ] {
            assert!(interpretar(&args(&malo), AREAS).is_none(), "{malo:?}");
        }
        assert!(es_encargo(&args(&["--restos"]), AREAS) && !es_encargo(&args(&["--otra"]), AREAS));
    }

    /// Lo que escribe la ventana lo entiende el otro proceso, y con el mismo formato de siempre.
    #[test]
    fn la_ventana_y_el_proceso_con_permisos_hablan_igual() {
        struct Espia(RefCell<String>);
        impl Elevador for Espia {
            fn pedir(&self, argumentos: &str) -> Result<(), Fallo> {
                *self.0.borrow_mut() = argumentos.into();
                Ok(())
            }
        }
        let e = Espia(RefCell::default());
        for (area, modo, id, texto) in [
            (AREAS[0], Modo::Desactivar, "TrkWks", "--aplicar 1 S-1-5-21-1-2-3-1001 TrkWks"),
            (
                AREAS[1],
                Modo::Quitar,
                "inicio-0123456789abcdef",
                "--inicio quitar 1 S-1-5-21-1-2-3-1001 inicio-0123456789abcdef",
            ),
            (AREAS[2], Modo::Quitar, "resto-0123456789abcdef", "--restos 1 S-1-5-21-1-2-3-1001 resto-0123456789abcdef"),
        ] {
            assert!(pedir_cambio(&e, area, modo, "1", SID, &[id.into()]).is_ok());
            assert_eq!(*e.0.borrow(), texto);
            let partes: Vec<String> = texto.split(' ').map(Into::into).collect();
            let Some(Orden::Cambiar { area: a, modo: m, ids, .. }) = interpretar(&partes, AREAS) else {
                panic!("{texto}")
            };
            assert_eq!((a.orden(), m, ids), (area.orden(), modo, vec![id.to_string()]));
        }
        let muchos = vec!["resto-0123456789abcdef".to_string(); 2000];
        assert!(matches!(pedir_cambio(&e, AREAS[2], Modo::Quitar, "1", SID, &muchos), Err(Fallo::Otro(_))));
    }
}
