//! Los puertos del núcleo, implementados con las API de Windows. Todo el código `unsafe` de la
//! aplicación que no es de la ventana está aquí.

mod archivos;
mod com;
mod error;
mod historial;
mod limpiador;
mod permisos;
mod programas;
mod registro;
mod reloj;
mod servicios;
mod tareas;

pub use historial::{BuzonRegistro, Historial};
pub use limpiador::{Bases, LimpiadorWindows};
pub use permisos::{Runas, es_administrador, sid_actual};
pub use reloj::fecha_local;

use limpiador_nucleo::puertos::Sistema;
use std::rc::Rc;

/// Este equipo, visto por el usuario de ese SID. Se indica siempre porque el proceso con permisos
/// puede pertenecer a otra cuenta de administrador.
pub fn sistema(sid: &str) -> Sistema {
    let com = Rc::new(com::Com::iniciar());
    Sistema {
        registro: Box::new(registro::RegistroWindows::nuevo(sid)),
        servicios: Box::new(servicios::ServiciosWindows),
        tareas: Box::new(tareas::TareasWindows::nuevo(com.clone())),
        archivos: Box::new(archivos::ArchivosWindows),
        programas: Box::new(programas::ProgramasWindows::nuevo(com)),
    }
}
