use super::*;
use crate::area::Mode;
use crate::change::RegValue;
use crate::engine;
use crate::memory::{Memory, on_drive};
use crate::ports::{Files as _, Registry as _};
use crate::registry::{Places as RegistryPlaces, Registry};

const LIST: &str = "Uninstall";
const SID: &str = "S-1-5-21-1";

fn places() -> Places {
    let p = |t: &str| PathBuf::from(t);
    Places {
        installed: vec![(Root::Machine, LIST.into())],
        software: vec![(Root::Machine, "Software".into()), (Root::User, "Software".into())],
        run: vec![(Root::User, "Run".into())],
        folders: [
            on_drive!(r"Program Files"),
            on_drive!(r"ProgramData"),
            on_drive!(r"Users\me\AppData\Local"),
            on_drive!(r"Users\me\AppData\Local\Programs"),
            on_drive!(r"Users\me\AppData\Roaming"),
        ]
        .map(p)
        .to_vec(),
        protected: vec![p(on_drive!(r"Program Files"))],
        shared: vec![p(on_drive!(r"Program Files\Common Files"))],
        profile: Some(p(on_drive!(r"Users\me"))),
        windows: p(on_drive!(r"Windows")),
    }
}

fn registry() -> Registry {
    let paths = vec![(Root::Machine, "Paths".into())];
    Registry(Some(RegistryPlaces { paths, programs: places(), ..Default::default() }))
}

fn file(m: &Memory, path: &str) {
    m.restore_shortcut(Path::new(path), b"1234").unwrap();
}

fn set(m: &Memory, root: Root, key: &str, value: &str, data: &str) {
    m.write(root, key, value, &RegValue::text(data)).unwrap();
}

fn install(m: &Memory, id: &str, name: &str, publisher: &str, folder: &str) {
    let key = format!("{LIST}\\{id}");
    set(m, Root::Machine, &key, "DisplayName", name);
    set(m, Root::Machine, &key, "Publisher", publisher);
    set(m, Root::Machine, &key, "UninstallString", &format!(r#""{folder}\unins000.exe" /x"#));
    file(m, &format!(r"{folder}\unins000.exe"));
}

fn only(m: &Memory, name: &str) -> Installed {
    list(&places(), &m.system()).into_iter().find(|p| p.name == name).unwrap()
}

/// `(sure, what)`, with the keys and folders in a readable form.
fn remains(m: &Memory, gone: &Installed) -> Vec<(bool, String)> {
    let text = |r: Remain| match r.what {
        What::Folder { path, .. } => path.display().to_string(),
        What::Entry(e) => match e.target {
            crate::registry::Target::RegKey { key, .. } => key,
            crate::registry::Target::RegValue { key, value, .. } => format!("{key}|{value}"),
            other => format!("{other:?}"),
        },
    };
    let found = find(gone, &registry(), SID, &m.system());
    found.into_iter().map(|r| (r.certainty == Certainty::Sure, text(r))).collect()
}

#[test]
fn reads_how_each_program_is_removed() {
    let m = Memory::default();
    let product = "{01234567-89ab-cdef-0123-456789abcdef}";
    let entry = |id: &str, command: &str| {
        set(&m, Root::Machine, &format!("{LIST}\\{id}"), "DisplayName", id);
        set(&m, Root::Machine, &format!("{LIST}\\{id}"), "UninstallString", command);
    };
    file(&m, on_drive!(r"Program Files\A\u.exe"));
    entry("a", on_drive!(r"Program Files\A\u.exe /S"));
    entry("msi", &format!("MsiExec.exe /I{product}"));
    entry("gone", on_drive!(r"Program Files\B\u.exe"));
    entry("unclear", "remove-me now");
    entry("winget", "winget uninstall --product-code x");
    entry("fixed", on_drive!(r"Program Files\A\u.exe"));
    m.write(Root::Machine, &format!("{LIST}\\fixed"), "NoRemove", &RegValue::number(1)).unwrap();
    entry("hidden", on_drive!(r"Program Files\A\u.exe"));
    m.write(Root::Machine, &format!("{LIST}\\hidden"), "SystemComponent", &RegValue::number(1)).unwrap();
    let command =
        |program: &str, arguments: &str| Removal::Command { program: program.into(), arguments: arguments.into() };
    let found: Vec<_> = list(&places(), &m.system()).into_iter().map(|p| (p.name, p.removal)).collect();
    assert_eq!(
        found,
        [
            ("a".into(), command(on_drive!(r"Program Files\A\u.exe"), "/S")),
            ("fixed".into(), Removal::NotOffered),
            ("gone".into(), Removal::Missing),
            ("msi".into(), command(on_drive!(r"Windows\System32\msiexec.exe"), &format!("/X{product}"))),
            ("unclear".into(), Removal::NotOffered),
            (
                "winget".into(),
                command(
                    on_drive!(r"Users\me\AppData\Local\Microsoft\WindowsApps\winget.exe"),
                    "uninstall --product-code x"
                )
            ),
        ]
    );
}

/// The rest could be changed by any program, and opening them as administrator would give it those rights.
#[test]
fn only_uninstallers_nobody_else_can_change_are_protected() {
    let m = Memory::default();
    let entry = |root, list: &str, id: &str, command: &str| {
        set(&m, root, &format!("{list}\\{id}"), "DisplayName", id);
        set(&m, root, &format!("{list}\\{id}"), "UninstallString", command);
    };
    let good = on_drive!(r"Program Files\A\u.exe");
    let elsewhere = [
        on_drive!(r"ProgramData\A\u.exe"),
        on_drive!(r"Windows\Temp\u.exe"),
        on_drive!(r"Program Files\..\Users\me\u.exe"),
        on_drive!(r"Program Files Other\u.exe"),
    ];
    for path in elsewhere.iter().chain([&good]) {
        file(&m, path);
    }
    entry(Root::Machine, LIST, "good", good);
    entry(Root::Machine, LIST, "msi", "MsiExec.exe /X{01234567-89ab-cdef-0123-456789abcdef}");
    entry(Root::Machine, LIST, "winget", "winget uninstall x");
    entry(Root::User, "Own", "of-the-user", good);
    for (i, path) in elsewhere.iter().enumerate() {
        entry(Root::Machine, LIST, &format!("other{i}"), path);
    }
    let mut places = places();
    places.installed.push((Root::User, "Own".into()));
    let programs = list(&places, &m.system());
    assert_eq!(programs.len(), 8);
    assert!(programs.iter().all(|p| matches!(p.removal, Removal::Command { .. })));
    let protected: Vec<_> = programs.iter().filter(|p| p.is_protected).map(|p| p.name.as_str()).collect();
    assert_eq!(protected, ["good", "msi"]);
}

#[test]
fn shared_folders_never_belong_to_a_program() {
    let p = places();
    for shared in [
        on_drive!(""),
        on_drive!(r"Program Files"),
        on_drive!(r"Users"),
        on_drive!(r"Users\me"),
        on_drive!(r"Users\me\AppData"),
        on_drive!(r"Windows"),
        on_drive!(r"Windows\System32\x"),
        on_drive!(r"Program Files\Common Files"),
        on_drive!(r"Program Files\Common Files\Example"),
        on_drive!(r"Program Files\WindowsApps\x"),
        on_drive!(r"ProgramData\Package Cache\{1}"),
        on_drive!(r"ProgramData\Microsoft\x"),
        on_drive!(r"Users\me\AppData\Local\Programs"),
        on_drive!(r"Program Files\Example\..\Other"),
        on_drive!(r"PROGRA~1\Example"),
        r"\\server\Example",
        "Example",
        "",
    ] {
        assert!(!p.may_belong_to_a_program(Path::new(shared)), "{shared}");
    }
    for own in [
        on_drive!(r"Program Files\Example"),
        on_drive!("Example"),
        on_drive!(r"Users\me\AppData\Local\Programs\Example"),
    ] {
        assert!(p.may_belong_to_a_program(Path::new(own)), "{own}");
    }
}

#[test]
fn tells_what_is_known_from_what_only_matches() {
    let m = Memory::default();
    install(&m, "Editor_is1", "Example Editor 4.2", "Example Inc.", on_drive!(r"Program Files\Example Editor"));
    set(&m, Root::Machine, r"Paths\editor.exe", "", on_drive!(r"Program Files\Example Editor\editor.exe"));
    set(&m, Root::User, "Run", "Editor", &format!(r#""{}" -s"#, on_drive!(r"Program Files\Example Editor\editor.exe")));
    set(&m, Root::User, "Run", "Other", on_drive!(r"Other\gone.exe"));
    set(&m, Root::User, r"Software\Example\Editor", "Path", on_drive!(r"Program Files\Example Editor"));
    set(&m, Root::Machine, r"Software\Example Editor", "Theme", "dark");
    set(&m, Root::User, r"Software\Recent", "File", on_drive!(r"Program Files\Example Editor\readme.txt"));
    file(&m, on_drive!(r"Users\me\AppData\Roaming\Example\Editor\notes.txt"));
    file(&m, on_drive!(r"Users\me\AppData\Local\Unrelated\x"));
    let gone = only(&m, "Example Editor 4.2");
    m.delete(Root::Machine, &gone.key).unwrap();
    assert_eq!(
        remains(&m, &gone),
        [
            (true, on_drive!(r"Program Files\Example Editor").into()),
            (true, r"Paths\editor.exe".into()),
            (true, "Run|Editor".into()),
            (true, r"Software\example\editor".into()),
            (false, on_drive!(r"Users\me\AppData\Roaming\Example\Editor").into()),
            (false, r"Software\example editor".into()),
        ]
    );
}

#[test]
fn looks_for_the_icon_where_it_is_most_likely() {
    let m = Memory::default();
    let folder = on_drive!(r"Program Files\Example Editor");
    install(&m, "Editor", "Example Editor", "Example", folder);
    let icon = |m: &Memory, name: &str| icon(&only(m, name), &m.system(), 64).map(|i| String::from_utf8(i).unwrap());
    assert_eq!(icon(&m, "Example Editor"), None);
    file(&m, &format!(r"{folder}\other.exe"));
    assert_eq!(icon(&m, "Example Editor"), None, "it could be that of anything");
    file(&m, &format!(r"{folder}\Editor.exe"));
    assert_eq!(icon(&m, "Example Editor"), Some(format!(r"{folder}\Editor.exe,0")));
    file(&m, on_drive!(r"Program Files\Example Editor\art.dll"));
    set(&m, Root::Machine, r"Uninstall\Editor", "DisplayIcon", &format!(r#""{folder}\art.dll",-3"#));
    assert_eq!(icon(&m, "Example Editor"), Some(format!(r"{folder}\art.dll,-3")));

    // Windows Installer keeps them apart, under the same number in another order.
    let product = "{C8A53C34-E7C8-43D1-955B-A535A94082F0}";
    set(&m, Root::Machine, &format!(r"Uninstall\{product}"), "DisplayName", "Product");
    set(&m, Root::Machine, &format!(r"Uninstall\{product}"), "UninstallString", &format!("MsiExec.exe /I{product}"));
    let products = r"SOFTWARE\Classes\Installer\Products\43C35A8C8C7E1D3459B55A539A04280F";
    set(&m, Root::Machine, products, "ProductIcon", on_drive!(r"Windows\Installer\x\NodeIcon"));
    file(&m, on_drive!(r"Windows\Installer\x\NodeIcon"));
    assert_eq!(icon(&m, "Product"), Some(on_drive!(r"Windows\Installer\x\NodeIcon,0").into()));
}

#[test]
fn leaves_alone_what_another_program_uses() {
    let m = Memory::default();
    install(&m, "Editor", "Example Editor", "Example", on_drive!(r"Program Files\Example"));
    // Another one of the company, inside the same folder, and another version of the same program.
    install(&m, "Viewer", "Example Viewer", "Example", on_drive!(r"Program Files\Example\Viewer"));
    install(&m, "Tool3", "Tool 3", "", on_drive!(r"Program Files\Tool 3"));
    install(&m, "Tool4", "Tool 4", "", on_drive!(r"Program Files\Tool 4"));
    for key in [r"Software\Example", r"Software\Example\Viewer", r"Software\Tool"] {
        set(&m, Root::User, key, "x", "y");
    }
    file(&m, on_drive!(r"Users\me\AppData\Roaming\Example\x"));
    file(&m, on_drive!(r"Users\me\AppData\Roaming\Tool\x"));
    let (editor, tool) = (only(&m, "Example Editor"), only(&m, "Tool 3"));
    m.delete(Root::Machine, &editor.key).unwrap();
    assert!(remains(&m, &editor).is_empty(), "{:?}", remains(&m, &editor));
    m.delete(Root::Machine, &tool.key).unwrap();
    assert_eq!(remains(&m, &tool), [(true, on_drive!(r"Program Files\Tool 3").into())]);
}

/// The elevated process does not know which program was uninstalled: it only accepts what its own rules allow.
#[test]
fn only_allowed_keys_can_be_removed_and_they_come_back() {
    let m = Memory::default();
    install(&m, "Editor", "Example Editor", "Example", on_drive!(r"Program Files\Example Editor"));
    install(&m, "Kept", "Kept", "", on_drive!(r"Program Files\Kept"));
    set(&m, Root::User, r"Software\Example\Editor", "Path", on_drive!(r"Program Files\Example Editor"));
    set(&m, Root::User, r"Software\Kept", "x", "y");
    set(&m, Root::User, r"Software\Microsoft\Editor", "x", "y");
    set(&m, Root::User, r"Software\Classes\Editor", "x", "y");
    let gone = only(&m, "Example Editor");
    m.delete(Root::Machine, &gone.key).unwrap();
    let key = |key: &str| {
        let target = crate::registry::Target::RegKey { root: Root::User, key: key.into() };
        crate::registry::Leftover::new(crate::registry::LeftoverKind::Settings, String::new(), String::new(), target).id
    };
    let before = m.snapshot();
    let bad =
        [r"Software\Kept", r"Software\Microsoft\Editor", r"Software\Microsoft", r"Software\Classes\Editor", "Run"];
    let remove = |ids: &[String]| engine::apply(&registry(), Mode::Remove, "1", SID, ids, &m.system(), &m).unwrap();
    remove(&bad.map(key));
    assert_eq!((m.snapshot(), m.history().len()), (before.clone(), 0));

    let id = key(r"Software\Example\Editor");
    remove(std::slice::from_ref(&id));
    assert!(!m.exists(Root::User, r"Software\Example\Editor") && m.exists(Root::User, r"Software\Example"));
    engine::undo(&[("1".into(), id)], &|_| m.system(), &m).unwrap();
    assert_eq!(m.snapshot(), before);
}

#[test]
fn a_program_without_uninstaller_can_leave_the_list() {
    let m = Memory::default();
    set(&m, Root::Machine, r"Uninstall\Old", "DisplayName", "Old Program");
    set(&m, Root::Machine, r"Uninstall\Old", "UninstallString", on_drive!(r"Program Files\Old Program\u.exe"));
    file(&m, on_drive!(r"Program Files\Old Program\data.bin"));
    let old = only(&m, "Old Program");
    assert_eq!(old.removal, Removal::Missing);
    assert_eq!(
        remains(&m, &old),
        [(true, on_drive!(r"Program Files\Old Program").into()), (true, r"Uninstall\old".into())]
    );
}
