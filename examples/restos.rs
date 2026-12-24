//! Muestra las entradas rotas que encuentra la aplicación. Solo lee.
//! Uso: cargo run --example restos

use limpiador_nucleo::registro::Registro;
use limpiador_windows_adaptadores::{sid_actual, sistema};

fn main() {
    let sid = sid_actual().expect("usuario");
    let restos = Registro::DE_WINDOWS.buscar(&sid, &sistema(&sid));
    for r in &restos {
        println!("{} | {} | falta {} | {}", r.seccion.titulo(), r.nombre, r.falta, r.lugar());
    }
    println!("total {}", restos.len());
}
