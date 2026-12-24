//! Incrusta el icono y los datos del programa en el ejecutable.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=recursos/icono.ico");
    let mut recursos = winresource::WindowsResource::new();
    // El identificador 1 es el que carga la ventana (véase `poner_icono`).
    recursos
        .set_icon_with_id("recursos/icono.ico", "1")
        .set("FileDescription", "Limpiador de Windows")
        .set("ProductName", "Limpiador de Windows");
    recursos.compile().expect("no se pudo incrustar el icono");
}
