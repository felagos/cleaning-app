//! Limpiador de Windows. La ventana se ejecuta sin permisos: los cambios los hace otra copia de la
//! aplicación abierta como administrador, que atiende un único encargo y termina.

#![windows_subsystem = "windows"]

mod encargo;
mod equipo;
mod paginas;
mod ventana;

use windows_reactor::App;

fn main() {
    if let Some(codigo) = equipo::atender() {
        std::process::exit(codigo);
    }
    if let Err(error) = App::run_component::<ventana::Principal>(()) {
        // No hay consola: el motivo queda en la carpeta temporal.
        let ruta = std::env::temp_dir().join("limpiador-windows-error.txt");
        let _ = std::fs::write(ruta, format!("{error:?}"));
        std::process::exit(1);
    }
}
