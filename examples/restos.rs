//! Muestra las entradas rotas que encuentra la aplicación. Solo lee.
//! Uso: cargo run --example restos

fn main() {
    let restos = limpiador_windows::registro::analizar();
    for r in &restos {
        println!("{} | {} | falta {} | {}", r.seccion.titulo(), r.nombre, r.falta, r.lugar());
    }
    println!("total {}", restos.len());
}
