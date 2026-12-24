//! Muestra en la consola lo que lee la aplicación, para contrastarlo con otras herramientas.
//! Uso: cargo run --example listar

fn main() {
    match limpiador_windows::sistema::leer() {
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
