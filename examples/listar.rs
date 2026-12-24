//! Muestra en la consola lo que lee la aplicación, para contrastarlo con otras herramientas.
//! Uso: cargo run --example listar

use limpiador_nucleo::catalogo::Catalogo;
use limpiador_windows_adaptadores::{sid_actual, sistema};

fn main() {
    let sid = sid_actual().expect("usuario");
    match Catalogo::DE_WINDOWS.leer(&sistema(&sid)) {
        Ok(lecturas) => {
            for l in lecturas {
                println!("{}|{:?}|{}|{}", l.elemento.id, l.estado, l.texto, l.tecnico[0].1);
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
