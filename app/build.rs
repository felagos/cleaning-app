//! Embeds the icon and the program details in the executable.

const COPYRIGHT: &str = "Copyright (C) 2026 Felipe Lagos. GPL-3.0";

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=assets/icon.ico");
    let mut resources = winresource::WindowsResource::new();
    // Windows shows this name when asking for permission, in the language of each user.
    const SPANISH: u16 = 0x0c0a;
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    resources.set_language(SPANISH).append_rc_content(&format!(
        r#"
LANGUAGE 9, 1
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILETYPE 1
{{
    BLOCK "StringFileInfo"
    {{
        BLOCK "040904b0"
        {{
            VALUE "FileDescription", "Windows Cleaner"
            VALUE "ProductName", "Windows Cleaner"
            VALUE "LegalCopyright", "{COPYRIGHT}"
            VALUE "FileVersion", "{version}"
            VALUE "ProductVersion", "{version}"
        }}
    }}
    BLOCK "VarFileInfo" {{ VALUE "Translation", 0x0409, 0x04b0 }}
}}
"#
    ));
    // The window loads identifier 1 (see `set_icon`).
    resources
        .set_icon_with_id("assets/icon.ico", "1")
        .set("FileDescription", "Limpiador de Windows")
        .set("ProductName", "Limpiador de Windows")
        .set("LegalCopyright", COPYRIGHT);
    resources.compile().expect("could not embed the icon");
}
