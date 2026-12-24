//! Lee el estado de cada elemento. No cambia nada y no necesita permisos de administrador.

use super::{Dato, Elemento, Mecanismo, Regla};
use crate::cambio::Valor;
use crate::motor::{INICIO_AUTOMATICO, INICIO_DESHABILITADO, INICIO_MANUAL};
use crate::puertos::Sistema;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    /// En ejecución, programado o permitido.
    Activo,
    /// Parado ahora, pero Windows puede iniciarlo.
    Detenido,
    Desactivado,
    /// Windows no ha dejado leerlo.
    SinDatos,
}

/// Lo que se ha leído de un elemento del catálogo.
#[derive(Clone, Debug)]
pub struct Lectura {
    pub elemento: &'static Elemento,
    pub estado: Estado,
    /// Estado en palabras: «Activo», «Bloqueado en parte»…
    pub texto: String,
    /// Pares título-valor para el modo avanzado.
    pub tecnico: Vec<(&'static str, String)>,
}

pub fn leer(elementos: &'static [Elemento], s: &Sistema) -> Result<Vec<Lectura>, String> {
    s.servicios.comprobar().map_err(|e| format!("No se pudo consultar los servicios. {}", e.mensaje))?;
    Ok(elementos
        .iter()
        .filter_map(|e| match e.mecanismo {
            Mecanismo::Servicio(nombre) => leer_servicio(e, nombre, s),
            Mecanismo::Tareas(rutas) => leer_tareas(e, rutas, s),
            Mecanismo::Ajustes { grupos, ausente_es_desactivado } => {
                Some(leer_ajustes(e, grupos, ausente_es_desactivado, s))
            }
        })
        .collect())
}

fn leer_servicio(elemento: &'static Elemento, nombre: &str, s: &Sistema) -> Option<Lectura> {
    let d = match s.servicios.detalle(nombre) {
        Ok(d) => d?,
        Err(e) => {
            return Some(Lectura {
                elemento,
                estado: Estado::SinDatos,
                texto: "Sin datos".into(),
                tecnico: vec![("Nombre técnico", nombre.into()), ("Error", e.mensaje)],
            });
        }
    };
    // Un servicio deshabilitado que sigue en marcha ya no volverá a arrancar.
    let (estado, texto) = match (d.inicio == INICIO_DESHABILITADO, d.en_marcha) {
        (true, true) => (Estado::Desactivado, "Se detendrá al reiniciar"),
        (true, false) => (Estado::Desactivado, "Desactivado"),
        (false, true) => (Estado::Activo, "Activo"),
        (false, false) => (Estado::Detenido, "Detenido"),
    };
    let inicio = match d.inicio {
        INICIO_AUTOMATICO => "Automático",
        INICIO_MANUAL => "Manual",
        INICIO_DESHABILITADO => "Deshabilitado",
        _ => "Otro",
    };
    let dependientes = match d.dependientes_activos {
        Some(d) if d.is_empty() => "Ninguno".to_string(),
        Some(d) => d.join(", "),
        None => "No se pudo consultar".to_string(),
    };
    let tecnico = vec![
        ("Servicio", format!("{nombre} ({})", d.visible)),
        ("Tipo de inicio", inicio.into()),
        ("Servicios activos que dependen de él", dependientes),
        ("Ruta", d.ruta),
    ];
    Some(Lectura { elemento, estado, texto: texto.into(), tecnico })
}

fn leer_tareas(elemento: &'static Elemento, rutas: &[&str], s: &Sistema) -> Option<Lectura> {
    let mut tecnico = Vec::new();
    let (mut habilitadas, mut total, mut fallos) = (0, 0, 0);
    for ruta in rutas {
        let detalle = match s.tareas.habilitada(ruta) {
            Ok(None) => continue,
            Ok(Some(si)) => {
                total += 1;
                habilitadas += usize::from(si);
                if si { "habilitada".to_string() } else { "deshabilitada".to_string() }
            }
            Err(e) => {
                fallos += 1;
                e.mensaje
            }
        };
        tecnico.push(("Tarea programada", format!("{ruta}: {detalle}")));
    }
    if total + fallos == 0 {
        return None;
    }
    let (estado, texto) =
        resumir(total - habilitadas, total, fallos, ["Programada", "Desactivada", "Desactivada en parte"]);
    Some(Lectura { elemento, estado, texto, tecnico })
}

#[derive(Debug, PartialEq, Eq)]
enum Actual {
    Ausente,
    Numero(u32),
    Texto(String),
    Error(u32),
}

/// Código de Windows para un dato de un tipo que no se esperaba.
const TIPO_INESPERADO: u32 = 1630;

fn leer_valor(regla: &Regla, s: &Sistema) -> Actual {
    let v = match s.registro.leer(regla.raiz, regla.clave, regla.valor) {
        Ok(Some(v)) => v,
        Ok(None) => return Actual::Ausente,
        Err(e) => return Actual::Error(e.codigo),
    };
    match (v.como_numero(), v.como_texto()) {
        (Some(n), _) => Actual::Numero(n),
        (_, Some(t)) if v.tipo == Valor::TEXTO_CON_VARIABLES => Actual::Texto(s.programas.expandir(&t)),
        (_, Some(t)) => Actual::Texto(t),
        _ => Actual::Error(TIPO_INESPERADO),
    }
}

fn cumple(valor: &Actual, esperado: Dato, ausente_es_desactivado: bool) -> bool {
    match (valor, esperado) {
        (Actual::Ausente, _) => ausente_es_desactivado,
        (Actual::Numero(n), Dato::Numero(e)) => *n == e,
        (Actual::Texto(t), Dato::Texto(e)) => t.eq_ignore_ascii_case(e),
        _ => false,
    }
}

fn leer_ajustes(
    elemento: &'static Elemento,
    grupos: &[&[Regla]],
    ausente_es_desactivado: bool,
    s: &Sistema,
) -> Lectura {
    let mut tecnico: Vec<(&'static str, String)> = Vec::new();
    let (mut bloqueados, mut fallos) = (0, 0);
    for grupo in grupos {
        let (mut bloqueado, mut error) = (false, false);
        for regla in *grupo {
            let valor = leer_valor(regla, s);
            bloqueado |= cumple(&valor, regla.desactivado, ausente_es_desactivado);
            error |= matches!(valor, Actual::Error(_));
            let actual = match valor {
                Actual::Ausente => "sin definir".to_string(),
                Actual::Numero(n) => n.to_string(),
                Actual::Texto(t) => t,
                Actual::Error(c) => format!("error {c}"),
            };
            let raiz = regla.raiz.abreviada();
            let linea = ("Valor del registro", format!("{raiz}\\{}\\{} = {actual}", regla.clave, regla.valor));
            // Una misma entrada puede aceptar varios datos; basta con mostrarla una vez.
            if !tecnico.contains(&linea) {
                tecnico.push(linea);
            }
        }
        bloqueados += usize::from(bloqueado);
        fallos += usize::from(error && !bloqueado);
    }
    let (estado, texto) =
        resumir(bloqueados, grupos.len() - fallos, fallos, ["Permitido", "Bloqueado", "Bloqueado en parte"]);
    Lectura { elemento, estado, texto, tecnico }
}

/// Resume varias piezas en un estado. Una lectura fallida nunca se presenta como «desactivado».
fn resumir(desactivados: usize, total: usize, fallos: usize, textos: [&str; 3]) -> (Estado, String) {
    let [activo, desactivado, en_parte] = textos;
    if desactivados < total {
        (Estado::Activo, if desactivados == 0 { activo } else { en_parte }.into())
    } else if fallos > 0 {
        (Estado::SinDatos, "Sin datos".into())
    } else {
        (Estado::Desactivado, desactivado.into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const T: [&str; 3] = ["Permitido", "Bloqueado", "Bloqueado en parte"];

    #[test]
    fn resume_los_estados() {
        assert_eq!(resumir(0, 2, 0, T).1, "Permitido");
        assert_eq!(resumir(1, 2, 0, T), (Estado::Activo, "Bloqueado en parte".into()));
        assert_eq!(resumir(2, 2, 0, T).0, Estado::Desactivado);
    }

    #[test]
    fn un_fallo_de_lectura_no_cuenta_como_desactivado() {
        assert_eq!(resumir(0, 0, 1, T).0, Estado::SinDatos);
        assert_eq!(resumir(1, 1, 1, T).0, Estado::SinDatos);
    }

    #[test]
    fn el_valor_ausente_depende_del_ajuste() {
        assert!(!cumple(&Actual::Ausente, Dato::Numero(0), false));
        assert!(cumple(&Actual::Ausente, Dato::Numero(0), true));
        assert!(cumple(&Actual::Texto("deny".into()), Dato::Texto("Deny"), false));
        assert!(!cumple(&Actual::Numero(1), Dato::Numero(0), false));
        assert!(!cumple(&Actual::Error(5), Dato::Numero(0), true));
    }
}
