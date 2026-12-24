//! Lo que comparten las páginas, y el encargo de cambios al proceso con permisos.

use crate::equipo;
use crate::paginas::Cc;
use crate::ventana::Msg;
use limpiador_nucleo::area::{AreaReversible, Modo};
use limpiador_nucleo::catalogo;
use limpiador_nucleo::motor::{Entrada, Situacion, nueva_operacion};
use limpiador_nucleo::puertos::Fallo;
use windows_reactor::InfoBarSeverity;

pub struct Aviso {
    pub gravedad: InfoBarSeverity,
    pub titulo: &'static str,
    pub mensaje: String,
}

/// Estado de la ventana que las páginas pueden ver y cambiar.
#[derive(Default)]
pub struct Entorno {
    pub avanzado: bool,
    pub busqueda: String,
    /// Hay un encargo en marcha.
    pub ocupado: bool,
    pub aviso: Option<Aviso>,
    /// Cómo lee cada página sus datos.
    pub lectores: Vec<fn() -> Option<Msg>>,
}

impl Entorno {
    /// Lo que se busca, sin distinguir mayúsculas. Vacío si no se busca nada.
    pub fn consulta(&self) -> String {
        self.busqueda.trim().to_lowercase()
    }

    /// Cambia esos elementos con permisos de administrador y vuelve a leerlo todo.
    pub fn cambiar(&mut self, area: &'static dyn AreaReversible, modo: Modo, ids: Vec<String>, cx: &Cc) {
        let operacion = nueva_operacion();
        let refs = ids.iter().map(|id| format!("{operacion}/{id}")).collect();
        let tarea = if modo == Modo::Quitar { Tarea::Quitar } else { Tarea::Desactivar };
        self.encargar(refs, tarea, move |_| equipo::pedir_cambio(area, modo, &operacion, &ids), cx);
    }

    pub fn deshacer(&mut self, refs: Vec<String>, cx: &Cc) {
        self.encargar(refs, Tarea::Deshacer, equipo::pedir_deshacer, cx);
    }

    fn encargar(
        &mut self,
        refs: Vec<String>,
        tarea: Tarea,
        pedir: impl FnOnce(&[String]) -> Result<(), Fallo> + Send + 'static,
        cx: &Cc,
    ) {
        if self.ocupado || refs.is_empty() {
            return;
        }
        self.ocupado = true;
        self.aviso = None;
        let lectores = self.lectores.clone();
        // La tarea se entrega sola; no hace falta poder cancelarla.
        let _ = cx.spawn_background(move |_| {
            let aviso = aviso_de(pedir(&refs), &refs, tarea);
            Msg::Terminado(aviso, lectores.iter().filter_map(|l| l()).collect())
        });
    }
}

/// Nombre de una entrada del historial. Lo que no es del catálogo guarda el suyo.
pub fn nombre_de(e: &Entrada) -> &str {
    match catalogo::buscar(&e.id) {
        Some(c) => c.nombre,
        None if e.nombre.is_empty() => &e.id,
        None => &e.nombre,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tarea {
    Desactivar,
    Quitar,
    Deshacer,
}

fn aviso_de(hecho: Result<(), Fallo>, refs: &[String], tarea: Tarea) -> Aviso {
    match hecho {
        Ok(()) => resumen(&equipo::historial(), refs, tarea),
        Err(Fallo::Rechazado) => Aviso {
            gravedad: InfoBarSeverity::Informational,
            titulo: "No se ha cambiado nada",
            mensaje: "Hace falta aceptar el permiso de administrador para continuar.".into(),
        },
        Err(Fallo::Otro(m)) => Aviso {
            gravedad: InfoBarSeverity::Error,
            titulo: "No se ha podido completar",
            mensaje: format!("{m} Consulta el historial para ver qué llegó a cambiar."),
        },
    }
}

fn plural(n: usize, uno: &str, varios: &str) -> String {
    if n == 1 { format!("1 {uno}") } else { format!("{n} {varios}") }
}

/// Resume lo que quedó escrito en el historial, que es lo que de verdad ocurrió.
fn resumen(entradas: &Result<Vec<Entrada>, String>, refs: &[String], tarea: Tarea) -> Aviso {
    let deshacer = tarea == Tarea::Deshacer;
    let entradas = match entradas {
        Ok(e) => e,
        Err(m) => {
            return Aviso {
                gravedad: InfoBarSeverity::Error,
                titulo: "No se pudo comprobar el resultado",
                mensaje: m.clone(),
            };
        }
    };
    let (mut hechos, mut lineas) = (0, Vec::new());
    for e in entradas.iter().filter(|e| refs.contains(&e.referencia())) {
        let bien = e.situacion == if deshacer { Situacion::Deshecho } else { Situacion::Aplicado };
        hechos += usize::from(bien);
        let detalle = if bien { &e.nota } else { &e.error };
        if !bien || !detalle.is_empty() {
            lineas.push(format!("{}: {detalle}", nombre_de(e)));
        }
    }
    let fallos = refs.len().saturating_sub(hechos);
    let frase = match tarea {
        Tarea::Deshacer => plural(hechos, "elemento restaurado.", "elementos restaurados."),
        Tarea::Quitar => plural(hechos, "entrada quitada.", "entradas quitadas."),
        Tarea::Desactivar => format!(
            "{} Algunos ajustes se notan al reiniciar o volver a iniciar sesión.",
            plural(hechos, "elemento desactivado.", "elementos desactivados.")
        ),
    };
    lineas.insert(0, frase);
    let (gravedad, titulo) = match (fallos, deshacer) {
        (0, false) => (InfoBarSeverity::Success, "Cambios aplicados"),
        (0, true) => (InfoBarSeverity::Success, "Cambios deshechos"),
        _ => (InfoBarSeverity::Warning, "No se ha podido completar todo"),
    };
    Aviso { gravedad, titulo, mensaje: lineas.join("\n") }
}
