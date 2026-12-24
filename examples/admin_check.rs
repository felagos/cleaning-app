//! Checks the part that requires an administrator with a service, keys and a history of its own, which
//! are deleted at the end. It does not touch anything in the catalog.
//!
//! Usage, from an administrator console: admin_check.exe <result-file>

use cleaner_core::area::{Mode, ReversibleArea};
use cleaner_core::catalog::{Catalog, CatalogItem, Category, Data, Mechanism, Risk, Rule};
use cleaner_core::change::{Root, SERVICES};
use cleaner_core::engine::{self, Situation};
use cleaner_core::ports::HistoryStore as _;
use cleaner_core::registry::{Places, Registry, Target};
use cleaner_windows::{History, current_sid, is_admin, system};
use std::fmt::Write as _;
use std::process::Command;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Duration;
use windows::Win32::System::Services::*;
use windows::core::{PWSTR, w};
use windows_registry::LOCAL_MACHINE;

const SERVICE: &str = "LimpiadorWindowsTest";
const KEY: &str = r"SOFTWARE\LimpiadorWindowsTests";

// ---- Minimal service: starts, waits and stops when asked to ----

static HANDLER: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(core::ptr::null_mut());

fn report(status: SERVICE_STATUS_CURRENT_STATE) {
    let s = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: status,
        dwControlsAccepted: SERVICE_ACCEPT_STOP,
        ..Default::default()
    };
    // SAFETY: handle obtained when registering the service.
    let _ = unsafe { SetServiceStatus(SERVICE_STATUS_HANDLE(HANDLER.load(Ordering::SeqCst)), &s) };
}

unsafe extern "system" fn control(command: u32) {
    if command == SERVICE_CONTROL_STOP {
        report(SERVICE_STOPPED);
    }
}

unsafe extern "system" fn service(_: u32, _: *mut PWSTR) {
    // SAFETY: Windows calls this function in the service process.
    if let Ok(h) = unsafe { RegisterServiceCtrlHandlerW(w!("LimpiadorWindowsTest"), Some(control)) } {
        HANDLER.store(h.0, Ordering::SeqCst);
        report(SERVICE_RUNNING);
    }
}

// ---- Check ----

fn sc(args: &[&str]) -> String {
    Command::new("sc.exe")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

struct Cleanup;

impl Drop for Cleanup {
    fn drop(&mut self) {
        sc(&["stop", SERVICE]);
        sc(&["delete", SERVICE]);
        let _ = LOCAL_MACHINE.remove_tree(KEY);
    }
}

fn item(id: &'static str, mechanism: Mechanism) -> CatalogItem {
    CatalogItem {
        id,
        category: Category::Services,
        name: "Test",
        what_it_does: "Test.",
        what_you_lose: "Nothing.",
        risk: Risk::Low,
        mechanism,
    }
}

const RULE: &[Rule] = &[Rule {
    root: Root::Machine,
    key: r"SOFTWARE\LimpiadorWindowsTests\Setting",
    value: "V",
    disabled: Data::Number(0),
}];

fn run_checks(report_text: &mut String) -> Result<(), String> {
    let mut check = |text: &str, succeeded: bool| {
        let _ = writeln!(report_text, "{} {text}", if succeeded { "OK  " } else { "FAIL" });
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let _cleanup = Cleanup;
    sc(&["create", SERVICE, "binPath=", &format!("\"{}\" --service", exe.display()), "start=", "delayed-auto"]);
    sc(&["start", SERVICE]);
    std::thread::sleep(Duration::from_secs(1));
    let is_running = || sc(&["query", SERVICE]).contains("RUNNING");
    let config = || sc(&["qc", SERVICE]);
    check("test service running, delayed automatic start", is_running() && config().contains("DELAYED"));

    let h = History::for_tests(true, r"SOFTWARE\LimpiadorWindowsTests\History");
    let sid = current_sid().map_err(|e| e.message())?;
    let items = [
        item("service", Mechanism::Service(SERVICE)),
        item("setting", Mechanism::Settings { groups: &[RULE], absent_means_disabled: false }),
    ];
    let catalog = Catalog(Box::leak(Box::new(items)));
    let apply = |area: &dyn ReversibleArea, mode, operation: &str, ids: &[String]| {
        engine::apply(area, mode, operation, &sid, ids, &system(&sid), &h)
    };
    let undo = |refs: &[(String, String)]| engine::undo(refs, &|sid| system(sid), &h);
    apply(&catalog, Mode::Disable, "1", &["service".into(), "setting".into()])?;
    let entries = h.read()?;
    check(
        "both changes are recorded as applied",
        entries.len() == 2 && entries.iter().all(|e| e.situation == Situation::Applied),
    );
    check("service disabled", config().contains("DISABLED"));
    check("service stopped", !is_running());
    let key = r"SOFTWARE\LimpiadorWindowsTests\Setting";
    check("value written to HKLM", LOCAL_MACHINE.open(key).and_then(|k| k.get_u32("V")).is_ok_and(|v| v == 0));

    let refs: Vec<_> = entries.into_iter().map(|e| (e.operation, e.id)).collect();
    undo(&refs)?;
    std::thread::sleep(Duration::from_secs(1));
    check("recorded as undone", h.read()?.iter().all(|e| e.situation == Situation::Undone));
    check("service back to delayed automatic start", config().contains("DELAYED"));
    check("service running again", is_running());
    check("created key removed", LOCAL_MACHINE.open(key).is_err());

    // A regular automatic service has no delayed start value, and it must not appear.
    sc(&["stop", SERVICE]);
    sc(&["delete", SERVICE]);
    std::thread::sleep(Duration::from_secs(1));
    sc(&["create", SERVICE, "binPath=", &format!("\"{}\" --service", exe.display()), "start=", "auto"]);
    let delayed = || {
        LOCAL_MACHINE
            .open(format!(r"SYSTEM\CurrentControlSet\Services\{SERVICE}"))
            .is_ok_and(|k| k.get_value("DelayedAutostart").is_ok())
    };
    check("regular automatic service, with no delayed value", config().contains("AUTO_START") && !delayed());
    apply(&catalog, Mode::Disable, "2", &["service".into()])?;
    check("disabled again", config().contains("DISABLED"));
    undo(&[("2".into(), "service".into())])?;
    check("restored without adding the delayed value", config().contains("AUTO_START") && !delayed());

    // Service without a program: it is deleted whole and comes back with all its values.
    sc(&["delete", SERVICE]);
    std::thread::sleep(Duration::from_secs(1));
    sc(&[
        "create",
        SERVICE,
        "binPath=",
        r"C:\does-not-exist-cleaner\x.exe -s",
        "start=",
        "delayed-auto",
        "depend=",
        "RpcSs",
    ]);
    sc(&["description", SERVICE, "Test description"]);
    sc(&["failure", SERVICE, "reset=", "60", "actions=", "restart/5000"]);
    let snapshot = || {
        Command::new("reg.exe")
            .args(["query", &format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{SERVICE}"), "/s"])
            .output()
            .map(|o| {
                let mut l: Vec<_> = String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect();
                l.sort();
                l
            })
            .unwrap_or_default()
    };
    let places = Places { services: Some((Root::Machine, SERVICES.into())), ..Default::default() };
    let area = Registry(Some(places));
    // Only the test one, even if the machine has other services without a program.
    let ids: Vec<_> = area
        .search(&sid, &system(&sid))
        .into_iter()
        .filter(|r| r.target == Target::Service(SERVICE.into()))
        .map(|r| r.id)
        .collect();
    check("finds the service without a program", ids.len() == 1);
    let before = snapshot();
    apply(&area, Mode::Remove, "3", &ids)?;
    let exists = || sc(&["qc", SERVICE]).contains("SERVICE_NAME");
    check(
        "service deleted",
        !exists() && h.read()?.iter().any(|e| e.operation == "3" && e.situation == Situation::Applied),
    );
    undo(&[("3".into(), ids[0].clone())])?;
    check("service recovered", exists());
    check("Windows already knows its delayed start", config().contains("DELAYED"));
    check("Windows already knows its dependency", config().contains("RpcSs"));
    let failures = sc(&["qfailure", SERVICE]);
    check("Windows already knows its recovery actions", failures.contains("5000") && failures.contains("60"));
    let after = snapshot();
    check("with all its values unchanged", before.len() > 8 && before == after);
    if before != after {
        let missing: Vec<_> = before.iter().filter(|l| !after.contains(l)).collect();
        let extra: Vec<_> = after.iter().filter(|l| !before.contains(l)).collect();
        return Err(format!("missing {missing:?} extra {extra:?}; history {:?}", h.read()?.first()));
    }
    Ok(())
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--service" {
        let mut name: Vec<u16> = SERVICE.encode_utf16().chain([0]).collect();
        let table = [
            SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(name.as_mut_ptr()), lpServiceProc: Some(service) },
            SERVICE_TABLE_ENTRYW::default(),
        ];
        // SAFETY: table ending in an empty entry that lives during the call.
        let _ = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
        return;
    }
    let mut report_text = String::new();
    if !is_admin() {
        report_text.push_str("FAIL an administrator console is required\n");
    } else if let Err(e) = run_checks(&mut report_text) {
        let _ = writeln!(report_text, "FAIL {e}");
    }
    print!("{report_text}");
    if !arg.is_empty() {
        let _ = std::fs::write(arg, report_text);
    }
}
