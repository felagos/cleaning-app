//! The engine with the real adapters, on keys, tasks and folders owned by each test.

use cleaner_core::area::{Mode, Proposal, ReversibleArea};
use cleaner_core::catalog::{Catalog, CatalogItem, Category, Data, Mechanism, Risk, Rule};
use cleaner_core::change::{Action, Backup, Root, Step};
use cleaner_core::engine::{self, Situation};
use cleaner_core::message::Message;
use cleaner_core::ports::{HistoryStore as _, System};
use cleaner_core::preferences::{Language, Preferences, Theme};
use cleaner_core::registry::{Places, Registry, Target};
use cleaner_core::startup::{Sources, Startup};
use cleaner_windows::{History, UserPreferences, current_sid, system};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use windows_registry::{CURRENT_USER, LOCAL_MACHINE, Type};

const BASE: &str = r"Software\LimpiadorWindowsTests";

/// Something of the Windows of this machine, wherever it is.
fn in_windows(name: &str) -> String {
    PathBuf::from(std::env::var("windir").unwrap()).join(name).display().to_string()
}

/// Full path of something that is not on this machine.
fn nowhere(name: &str) -> String {
    std::env::temp_dir().join("does-not-exist-cleaner").join(name).display().to_string()
}

fn apply(h: &History, area: &dyn ReversibleArea, mode: Mode, operation: &str, ids: &[String]) {
    let sid = current_sid().unwrap();
    engine::apply(area, mode, operation, &sid, ids, &system(&sid), h).unwrap();
}

fn undo_all(h: &History) {
    engine::undo(&references(h), &|sid| system(sid), h).unwrap();
}

fn item(id: &'static str, mechanism: Mechanism) -> CatalogItem {
    CatalogItem { id, category: Category::Telemetry, risk: Risk::Low, mechanism }
}

/// Keys owned by each test, also deleted if it fails.
struct Zone(&'static str);

impl Zone {
    fn new(name: &str) -> Self {
        let path = format!("{BASE}\\{name}-{}", std::process::id());
        CURRENT_USER.create(&path).unwrap();
        Self(path.leak())
    }

    fn history(&self) -> History {
        History::for_tests(false, &format!("{}\\History", self.0))
    }

    fn rule(&self, sub: &str, value: &'static str, disabled: Data) -> Rule {
        Rule { root: Root::User, key: format!("{}\\{sub}", self.0).leak(), value, disabled }
    }
}

impl Drop for Zone {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(self.0);
    }
}

fn settings(rules: Vec<Rule>) -> Mechanism {
    let groups: Vec<&'static [Rule]> = rules.into_iter().map(|r| &*vec![r].leak()).collect();
    Mechanism::Settings { groups: groups.leak(), absent_means_disabled: false }
}

fn area(e: CatalogItem) -> Catalog {
    Catalog(vec![e].leak())
}

fn references(h: &History) -> Vec<(String, String)> {
    h.read().unwrap().into_iter().map(|e| (e.operation, e.id)).collect()
}

#[test]
fn the_registry_goes_back_exactly_to_how_it_was() {
    let z = Zone::new("registry");
    let k = CURRENT_USER.create(format!("{}\\Present", z.0)).unwrap();
    k.set_u32("Number", 7).unwrap();
    k.set_expand_string("Text", "%TEMP%").unwrap();
    let area = area(item(
        "p",
        settings(vec![
            z.rule("Present", "Number", Data::Number(0)),
            z.rule("Present", "Text", Data::Text("Deny")),
            z.rule("Present", "WasMissing", Data::Number(1)),
            z.rule(r"New\Inside", "V", Data::Number(1)),
        ]),
    ));
    let h = z.history();
    apply(&h, &area, Mode::Disable, "1", &["p".into()]);
    assert_eq!(h.read().unwrap()[0].situation, Situation::Applied);
    assert_eq!(k.get_u32("Number").unwrap(), 0);
    assert_eq!(k.get_string("Text").unwrap(), "Deny");
    assert_eq!(CURRENT_USER.open(format!(r"{}\New\Inside", z.0)).unwrap().get_u32("V").unwrap(), 1);

    undo_all(&h);
    assert_eq!(h.read().unwrap()[0].situation, Situation::Undone);
    assert_eq!(k.get_u32("Number").unwrap(), 7);
    assert_eq!(k.get_type("Text").unwrap(), Type::ExpandString);
    assert!(k.get_value("WasMissing").is_err(), "the value that did not exist must disappear");
    assert!(CURRENT_USER.open(format!(r"{}\New", z.0)).is_err(), "the created keys must disappear");
}

/// A key that Windows does not let anyone delete, until the end of the test.
struct Locked(String);

impl Locked {
    fn new(path: String) -> Self {
        CURRENT_USER.create(&path).unwrap();
        // Everyone: deleting it is denied, and the rest is allowed.
        set_permissions(&path, "D:(D;;SD;;;WD)(A;;KA;;;WD)");
        Self(path)
    }
}

impl Drop for Locked {
    fn drop(&mut self) {
        set_permissions(&self.0, "D:(A;;KA;;;WD)");
    }
}

fn set_permissions(key: &str, sddl: &str) {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, REG_SAM_FLAGS};
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegSetKeySecurity};
    use windows::core::HSTRING;
    const WRITE_DAC: REG_SAM_FLAGS = REG_SAM_FLAGS(0x0004_0000);
    let (mut k, mut descriptor) = (HKEY::default(), PSECURITY_DESCRIPTOR::default());
    // SAFETY: the outputs are our own, and both are freed here.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(sddl),
            SDDL_REVISION_1 as _,
            &mut descriptor,
            None,
        )
        .unwrap();
        RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, WRITE_DAC, &mut k).ok().unwrap();
        RegSetKeySecurity(k, DACL_SECURITY_INFORMATION, descriptor).ok().unwrap();
        let _ = RegCloseKey(k);
        LocalFree(Some(HLOCAL(descriptor.0)));
    }
}

#[test]
fn a_key_windows_deletes_halfway_is_completed_again() {
    struct WholeKey(String);
    impl ReversibleArea for WholeKey {
        fn command(&self) -> &'static str {
            "--whole-key"
        }
        fn modes(&self) -> &'static [Mode] {
            &[Mode::Remove]
        }
        fn recognizes(&self, _: &str) -> bool {
            true
        }
        fn propose<'a>(
            &'a self,
            _: Mode,
            _: &'a [String],
            _: &str,
            s: &'a System,
        ) -> Box<dyn Iterator<Item = Proposal> + 'a> {
            let backup = s.back_up_key(Root::User, &self.0).unwrap();
            let steps = Ok(vec![Step { backup, action: Action::Remove }]);
            Box::new(std::iter::once(Proposal { id: "k".into(), name: String::new(), steps }))
        }
    }

    let z = Zone::new("halfway");
    let path = format!("{}\\Key", z.0);
    // Windows may start at either end: there is something to lose on both sides.
    for sub in ["A", "Z"] {
        CURRENT_USER.create(format!("{path}\\{sub}\\Inside")).unwrap().set_u32("V", 7).unwrap();
    }
    CURRENT_USER.create(&path).unwrap().set_string("Text", "x").unwrap();
    let _locked = Locked::new(format!("{path}\\M"));
    let sid = current_sid().unwrap();
    let copy = || system(&sid).back_up_key(Root::User, &path).unwrap();
    let before = copy();

    assert!(system(&sid).registry.delete(Root::User, &path).is_err());
    assert_ne!(copy(), before, "Windows must leave it halfway, or there is nothing to test");
    for sub in ["A", "Z"] {
        CURRENT_USER.create(format!("{path}\\{sub}\\Inside")).unwrap().set_u32("V", 7).unwrap();
    }
    CURRENT_USER.create(&path).unwrap().set_string("Text", "x").unwrap();
    assert_eq!(copy(), before);

    let h = z.history();
    apply(&h, &WholeKey(path.clone()), Mode::Remove, "1", &["k".into()]);
    assert_eq!(copy(), before, "nothing may be lost");
    assert_eq!(h.read().unwrap()[0].situation, Situation::Failed);
}

#[test]
fn keeps_keys_where_someone_else_stored_something() {
    let z = Zone::new("foreign");
    let area = area(item("p", settings(vec![z.rule(r"New\Inside", "V", Data::Number(1))])));
    let h = z.history();
    apply(&h, &area, Mode::Disable, "1", &["p".into()]);
    let k = CURRENT_USER.create(format!(r"{}\New\Inside", z.0)).unwrap();
    k.set_u32("SomeoneElses", 5).unwrap();
    undo_all(&h);
    assert!(k.get_value("V").is_err());
    assert_eq!(k.get_u32("SomeoneElses").unwrap(), 5);
}

#[test]
fn what_is_already_disabled_is_not_touched() {
    let z = Zone::new("repeated");
    let area = area(item("p", settings(vec![z.rule("K", "V", Data::Number(1))])));
    let h = z.history();
    apply(&h, &area, Mode::Disable, "1", &["p".into()]);
    apply(&h, &area, Mode::Disable, "2", &["p".into()]);
    assert_eq!(h.read().unwrap().len(), 1);
}

#[test]
fn if_one_step_fails_the_whole_item_is_restored() {
    let z = Zone::new("failure");
    // A regular user cannot write to this key; when elevated, the test does not apply.
    if LOCAL_MACHINE.create(r"SOFTWARE\LimpiadorWindowsTests").is_ok() {
        let _ = LOCAL_MACHINE.remove_tree(r"SOFTWARE\LimpiadorWindowsTests");
        return;
    }
    let forbidden =
        Rule { root: Root::Machine, key: r"SOFTWARE\LimpiadorWindowsTests", value: "V", disabled: Data::Number(1) };
    let area = area(item("p", settings(vec![z.rule("K", "V", Data::Number(1)), forbidden])));
    let h = z.history();
    apply(&h, &area, Mode::Disable, "1", &["p".into()]);
    let entry = h.read().unwrap().remove(0);
    assert!(!entry.error.is_empty());
    assert_eq!(entry.situation, Situation::Failed, "{:?}", entry.error);
    assert_eq!(entry.error, Message::new("errors.denied"), "it is stored without choosing a language");
    assert!(CURRENT_USER.open(format!(r"{}\K", z.0)).is_err());
}

#[test]
fn a_task_is_disabled_and_recovered() {
    struct Task(String);
    impl Drop for Task {
        fn drop(&mut self) {
            schtasks(&["/Delete", "/F", "/TN", &self.0]);
        }
    }
    fn schtasks(args: &[&str]) -> bool {
        const NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("schtasks").args(args).creation_flags(NO_WINDOW).output().unwrap().status.success()
    }
    let task = Task(format!("\\LimpiadorWindowsTest-{}", std::process::id()));
    // A single run at a time already past: it never gets to start.
    assert!(schtasks(&["/Create", "/TN", &task.0, "/TR", "cmd /c exit", "/SC", "ONCE", "/ST", "00:00"]));
    let z = Zone::new("task");
    let paths: &'static [&'static str] = vec![&*task.0.clone().leak(), r"\LimpiadorWindowsMissing"].leak();
    let area = area(item("p", Mechanism::Tasks(paths)));
    let h = z.history();
    let machine = system(&current_sid().unwrap());
    assert_eq!(machine.tasks.enabled(&task.0).unwrap(), Some(true));
    apply(&h, &area, Mode::Disable, "1", &["p".into()]);
    assert!(h.read().unwrap()[0].error.is_empty());
    assert_eq!(machine.tasks.enabled(&task.0).unwrap(), Some(false));
    undo_all(&h);
    assert_eq!(machine.tasks.enabled(&task.0).unwrap(), Some(true));
}

#[test]
fn a_startup_program_is_disabled_removed_and_comes_back_identical() {
    let z = Zone::new("startup");
    let sid = current_sid().unwrap();
    let folder = std::env::temp_dir().join(format!("cleaner-test-startup-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let folder = PathBuf::from(std::fs::canonicalize(folder).unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
    std::fs::write(folder.join("One.lnk"), b"content").unwrap();
    std::fs::write(folder.join("program.exe"), b"x").unwrap();
    let run = CURRENT_USER.create(format!("{}\\Run", z.0)).unwrap();
    run.set_expand_string("Two", r"%windir%\x.exe -a").unwrap();
    run.set_string("Three", "y.exe").unwrap();
    let sources = Sources {
        registry: vec![(Root::User, format!("{}\\Run", z.0))],
        folders: vec![(Root::User, folder.clone())],
        packages: false,
        approved: format!("{}\\Approved", z.0),
    };
    let h = z.history();
    let startup = Startup(Some(sources));
    let machine = system(&sid);
    let list = || startup.list(&sid, &machine);
    let id = |n: &str| list().into_iter().find(|e| e.name == n).unwrap().id;
    let (one, two) = (id("One.lnk"), id("Two"));

    apply(&h, &startup, Mode::Disable, "1", std::slice::from_ref(&two));
    assert_eq!(list().iter().filter(|e| !e.active).map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Two"]);
    // Disabled elsewhere, there is nothing in the history to undo: it can still be allowed.
    apply(&h, &startup, Mode::Enable, "11", std::slice::from_ref(&two));
    assert!(list().iter().all(|e| e.active));
    assert_eq!(h.read().unwrap()[0].mode, Mode::Enable);
    engine::undo(&references(&h)[..1], &|sid| system(sid), &h).unwrap();
    assert_eq!(list().iter().filter(|e| !e.active).count(), 1, "undoing it disables it again");
    let program = id("program.exe");
    apply(&h, &startup, Mode::Remove, "2", &[one.clone(), two.clone(), program.clone()]);
    assert_eq!(list().iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Three", "program.exe"]);
    let e = h.read().unwrap();
    assert!(e.iter().any(|e| e.id == two && e.mode == Mode::Remove && e.name == "Two"));
    assert_eq!(e.iter().find(|e| e.id == program).unwrap().situation, Situation::Failed, "it is not a shortcut");

    // From newest to oldest, as the window does.
    undo_all(&h);
    assert!(h.read().unwrap().iter().all(|e| !e.can_undo()));
    assert_eq!(std::fs::read(folder.join("One.lnk")).unwrap(), b"content");
    assert_eq!(run.get_type("Two").unwrap(), Type::ExpandString);
    assert!(list().iter().all(|e| e.active) && list().len() == 4);
    assert!(CURRENT_USER.open(format!("{}\\Approved", z.0)).is_err(), "no created keys are left");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn leftovers_are_removed_and_come_back_identical() {
    let z = Zone::new("leftovers");
    let sid = current_sid().unwrap();
    let key = |n: &str| format!("{}\\{n}", z.0);
    let fake = &*nowhere("x.exe");
    let uninstall = CURRENT_USER.create(key(r"Un\Broken")).unwrap();
    uninstall.set_string("DisplayName", "Broken").unwrap();
    uninstall.set_expand_string("UninstallString", &format!("\"{fake}\" /q")).unwrap();
    uninstall.set_string("DisplayIcon", format!("{fake},0")).unwrap();
    CURRENT_USER.create(key(r"Un\Broken\Sub\More")).unwrap().set_u64("Q", 9).unwrap();
    // The uninstaller is missing, but its folder is still there: it is not offered.
    let alive = CURRENT_USER.create(key(r"Un\Alive")).unwrap();
    alive.set_string("DisplayName", "Alive").unwrap();
    alive.set_string("UninstallString", fake).unwrap();
    alive.set_string("InstallLocation", in_windows("")).unwrap();
    CURRENT_USER.create(key(r"Paths\x.exe")).unwrap().set_string("", fake).unwrap();
    CURRENT_USER.create(key(r"Paths\cmd.exe")).unwrap().set_string("", in_windows(r"System32\cmd.exe")).unwrap();
    let dll = CURRENT_USER.create(key("Dll")).unwrap();
    dll.set_u32(fake, 2).unwrap();
    dll.set_u32(in_windows(r"System32\kernel32.dll"), 1).unwrap();
    CURRENT_USER.create(key(r"Son\App\Notice\.Current")).unwrap().set_string("", nowhere("a.wav")).unwrap();
    CURRENT_USER.create(key("Help")).unwrap().set_string("old.chm", nowhere("")).unwrap();
    let at = |n: &str| vec![(Root::User, key(n))];
    let places = Places {
        uninstallers: at("Un"),
        paths: at("Paths"),
        shared_files: at("Dll"),
        sounds: at("Son"),
        help: at("Help"),
        ..Default::default()
    };
    let area = Registry(Some(places));
    let machine = system(&sid);
    let names = || {
        let mut n: Vec<_> = area.search(&sid, &machine).into_iter().map(|r| r.name).collect();
        n.sort();
        n
    };
    assert_eq!(names(), ["Broken", "Notice", "old.chm", "x.exe", "x.exe"]);
    // Windows does not guarantee the order of values, so they are compared sorted.
    let snapshot = || {
        let Backup::RegKey { mut content, .. } = machine.back_up_key(Root::User, z.0).unwrap() else { panic!() };
        for h in &mut content {
            h.values.sort_by(|a, b| a.0.cmp(&b.0));
        }
        content
    };
    let before = snapshot();
    let ids: Vec<_> = area.search(&sid, &machine).into_iter().map(|r| r.id).collect();
    let h = History::for_tests(false, &format!("{BASE}\\leftovers-history-{}", std::process::id()));
    apply(&h, &area, Mode::Remove, "1", &ids);
    assert!(h.read().unwrap().iter().all(|e| e.situation == Situation::Applied && e.mode == Mode::Remove));
    assert!(names().is_empty());
    assert!(CURRENT_USER.open(key(r"Un\Alive")).is_ok() && CURRENT_USER.open(key(r"Paths\cmd.exe")).is_ok());
    assert_eq!(dll.values().unwrap().count(), 1);
    undo_all(&h);
    assert_eq!(snapshot(), before, "everything is left byte for byte as it was");
    h.delete_test_history().unwrap();
}

#[test]
fn only_offers_services_nobody_can_need() {
    let path = format!(r"Software\LimpiadorWindowsTests\services-{}", std::process::id());
    let fake = &*(nowhere("x.exe") + " -s");
    let create = |n: &str, value_type: u32, program: &str, account: &str| {
        let k = CURRENT_USER.create(format!("{path}\\{n}")).unwrap();
        k.set_u32("Type", value_type).unwrap();
        k.set_string("ImagePath", program).unwrap();
        k.set_string("ObjectName", account).unwrap();
        k
    };
    create("Orphan", 0x110, fake, "LocalSystem").set_string("DisplayName", "Leftover").unwrap();
    create("Driver", 1, fake, "LocalSystem");
    create("WithPassword", 0x10, fake, r".\someone");
    create("Needed", 0x10, fake, "LocalSystem");
    create("Other", 0x10, &in_windows("explorer.exe"), "LocalSystem")
        .set_multi_string("DependOnService", &["needed"])
        .unwrap();
    create("FromWindows", 0x20, r"%windir%\does-not-exist-cleaner.exe", "LocalSystem");
    let sid = current_sid().unwrap();
    let places = Places { services: Some((Root::User, path.clone())), ..Default::default() };
    let leftovers = Registry(Some(places)).search(&sid, &system(&sid));
    CURRENT_USER.remove_tree(&path).unwrap();
    assert_eq!(leftovers.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Leftover"]);
    assert_eq!(leftovers[0].target, Target::Service("Orphan".into()));
}

#[test]
fn finds_broken_shortcuts_and_leaves_the_rest() {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};
    let folder = std::env::temp_dir().join(format!("cleaner-test-shortcuts-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("Sub")).unwrap();
    std::fs::write(folder.join("garbage.lnk"), b"this is not a shortcut").unwrap();
    let create = |name: &str, destination: &str| {
        // SAFETY: COM is initialized on this thread as long as `machine` exists.
        unsafe {
            let e: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            e.SetPath(&HSTRING::from(destination)).unwrap();
            let path = HSTRING::from(folder.join(name).as_os_str());
            e.cast::<IPersistFile>().unwrap().Save(&path, true).unwrap();
        }
    };
    let machine = system("S-1-0");
    create(r"Sub\Broken.lnk", &nowhere("x.exe"));
    create("Alive.lnk", &in_windows("explorer.exe"));
    let places = Places { shortcuts: vec![folder.clone()], ..Default::default() };
    let leftovers = Registry(Some(places)).search("S-1-0", &machine);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(leftovers.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Broken"]);
}

#[test]
fn preferences_are_remembered() {
    let z = Zone::new("preferences");
    let store = UserPreferences::for_tests(z.0);
    assert_eq!(store.load(), Preferences::default());
    let chosen = Preferences {
        language: Some(Language::Spanish),
        theme: Some(Theme::Dark),
        text_size: 150,
        always_show_details: true,
    };
    store.save(&chosen).unwrap();
    assert_eq!(store.load(), chosen);
    store.save(&Preferences::default()).unwrap();
    assert_eq!(store.load(), Preferences::default());
}

#[test]
fn the_window_and_the_last_cleanup_are_remembered() {
    let z = Zone::new("window");
    let store = UserPreferences::for_tests(z.0);
    assert_eq!((store.window(), store.last_cleanup()), (None, None));
    store.save_window([-1200, 40, 900, 700], true);
    store.save_last_cleanup(1_700_000_000, 5_000_000_000);
    assert_eq!(store.window(), Some(([-1200, 40, 900, 700], true)), "a screen to the left has negative positions");
    assert_eq!(store.last_cleanup(), Some((1_700_000_000, 5_000_000_000)));
}
