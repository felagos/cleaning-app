//! Embeds the icon and the program details in the executable.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/icon.ico");
    let mut resources = winresource::WindowsResource::new();
    // The window loads identifier 1 (see `set_icon`).
    resources
        .set_icon_with_id("assets/icon.ico", "1")
        .set("FileDescription", "Limpiador de Windows")
        .set("ProductName", "Limpiador de Windows");
    resources.compile().expect("could not embed the icon");
}
