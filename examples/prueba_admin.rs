//! Comprueba la parte que exige administrador con un servicio, unas claves y un historial propios,
//! que se borran al terminar. No toca nada del catálogo.
//!
//! Uso, en una consola de administrador: prueba_admin.exe <archivo-de-resultado>

use limpiador_nucleo::area::{AreaReversible, Modo};
use limpiador_nucleo::cambio::{Raiz, SERVICIOS};
use limpiador_nucleo::catalogo::{Catalogo, Categoria, Dato, Elemento, Mecanismo, Regla, Riesgo};
use limpiador_nucleo::motor::{self, Situacion};
use limpiador_nucleo::puertos::Almacen as _;
use limpiador_nucleo::registro::{Objetivo, Registro, Sitios};
use limpiador_windows_adaptadores::{Historial, es_administrador, sid_actual, sistema};
use std::fmt::Write as _;
use std::process::Command;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Duration;
use windows::Win32::System::Services::*;
use windows::core::{PWSTR, w};
use windows_registry::LOCAL_MACHINE;

const SERVICIO: &str = "LimpiadorWindowsPrueba";
const CLAVE: &str = r"SOFTWARE\LimpiadorWindowsPruebas";

// ---- Servicio mínimo: arranca, espera y se para cuando se lo piden ----

static MANEJADOR: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(core::ptr::null_mut());

fn informar(estado: SERVICE_STATUS_CURRENT_STATE) {
    let s = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: estado,
        dwControlsAccepted: SERVICE_ACCEPT_STOP,
        ..Default::default()
    };
    // SAFETY: manejador obtenido al registrar el servicio.
    let _ = unsafe { SetServiceStatus(SERVICE_STATUS_HANDLE(MANEJADOR.load(Ordering::SeqCst)), &s) };
}

unsafe extern "system" fn control(orden: u32) {
    if orden == SERVICE_CONTROL_STOP {
        informar(SERVICE_STOPPED);
    }
}

unsafe extern "system" fn servicio(_: u32, _: *mut PWSTR) {
    // SAFETY: Windows llama a esta función en el proceso del servicio.
    if let Ok(h) = unsafe { RegisterServiceCtrlHandlerW(w!("LimpiadorWindowsPrueba"), Some(control)) } {
        MANEJADOR.store(h.0, Ordering::SeqCst);
        informar(SERVICE_RUNNING);
    }
}

// ---- Prueba ----

fn sc(args: &[&str]) -> String {
    Command::new("sc.exe")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

struct Limpieza;

impl Drop for Limpieza {
    fn drop(&mut self) {
        sc(&["stop", SERVICIO]);
        sc(&["delete", SERVICIO]);
        let _ = LOCAL_MACHINE.remove_tree(CLAVE);
    }
}

fn elemento(id: &'static str, mecanismo: Mecanismo) -> Elemento {
    Elemento {
        id,
        categoria: Categoria::Servicios,
        nombre: "Prueba",
        que_hace: "Prueba.",
        pierdes: "Nada.",
        riesgo: Riesgo::Bajo,
        mecanismo,
    }
}

const REGLA: &[Regla] = &[Regla {
    raiz: Raiz::Equipo,
    clave: r"SOFTWARE\LimpiadorWindowsPruebas\Ajuste",
    valor: "V",
    desactivado: Dato::Numero(0),
}];

fn probar(informe: &mut String) -> Result<(), String> {
    let mut comprobar = |texto: &str, bien: bool| {
        let _ = writeln!(informe, "{} {texto}", if bien { "BIEN " } else { "FALLO" });
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let _limpieza = Limpieza;
    sc(&["create", SERVICIO, "binPath=", &format!("\"{}\" --servicio", exe.display()), "start=", "delayed-auto"]);
    sc(&["start", SERVICIO]);
    std::thread::sleep(Duration::from_secs(1));
    let marcha = || sc(&["query", SERVICIO]).contains("RUNNING");
    let config = || sc(&["qc", SERVICIO]);
    comprobar("servicio de prueba en marcha, automático diferido", marcha() && config().contains("DELAYED"));

    let h = Historial::de_prueba(true, r"SOFTWARE\LimpiadorWindowsPruebas\Historial");
    let sid = sid_actual().map_err(|e| e.message())?;
    let elementos = [
        elemento("servicio", Mecanismo::Servicio(SERVICIO)),
        elemento("ajuste", Mecanismo::Ajustes { grupos: &[REGLA], ausente_es_desactivado: false }),
    ];
    let catalogo = Catalogo(Box::leak(Box::new(elementos)));
    let aplicar = |area: &dyn AreaReversible, modo, operacion: &str, ids: &[String]| {
        motor::aplicar(area, modo, operacion, &sid, ids, &sistema(&sid), &h)
    };
    let deshacer = |refs: &[(String, String)]| motor::deshacer(refs, &|sid| sistema(sid), &h);
    aplicar(&catalogo, Modo::Desactivar, "1", &["servicio".into(), "ajuste".into()])?;
    let entradas = h.leer()?;
    comprobar(
        "los dos cambios constan como aplicados",
        entradas.len() == 2 && entradas.iter().all(|e| e.situacion == Situacion::Aplicado),
    );
    comprobar("servicio deshabilitado", config().contains("DISABLED"));
    comprobar("servicio parado", !marcha());
    let clave = r"SOFTWARE\LimpiadorWindowsPruebas\Ajuste";
    comprobar("valor escrito en HKLM", LOCAL_MACHINE.open(clave).and_then(|k| k.get_u32("V")).is_ok_and(|v| v == 0));

    let refs: Vec<_> = entradas.into_iter().map(|e| (e.operacion, e.id)).collect();
    deshacer(&refs)?;
    std::thread::sleep(Duration::from_secs(1));
    comprobar("constan como deshechos", h.leer()?.iter().all(|e| e.situacion == Situacion::Deshecho));
    comprobar("servicio otra vez automático diferido", config().contains("DELAYED"));
    comprobar("servicio otra vez en marcha", marcha());
    comprobar("clave creada retirada", LOCAL_MACHINE.open(clave).is_err());

    // Un servicio automático normal no tiene el valor de inicio diferido, y no debe aparecer.
    sc(&["stop", SERVICIO]);
    sc(&["delete", SERVICIO]);
    std::thread::sleep(Duration::from_secs(1));
    sc(&["create", SERVICIO, "binPath=", &format!("\"{}\" --servicio", exe.display()), "start=", "auto"]);
    let diferido = || {
        LOCAL_MACHINE
            .open(format!(r"SYSTEM\CurrentControlSet\Services\{SERVICIO}"))
            .is_ok_and(|k| k.get_value("DelayedAutostart").is_ok())
    };
    comprobar("servicio automático normal, sin valor diferido", config().contains("AUTO_START") && !diferido());
    aplicar(&catalogo, Modo::Desactivar, "2", &["servicio".into()])?;
    comprobar("vuelve a quedar deshabilitado", config().contains("DISABLED"));
    deshacer(&[("2".into(), "servicio".into())])?;
    comprobar("restaurado sin añadir el valor diferido", config().contains("AUTO_START") && !diferido());

    // Servicio sin programa: se elimina entero y vuelve con todos sus valores.
    sc(&["delete", SERVICIO]);
    std::thread::sleep(Duration::from_secs(1));
    sc(&[
        "create",
        SERVICIO,
        "binPath=",
        r"C:\no-existe-limpiador\x.exe -s",
        "start=",
        "delayed-auto",
        "depend=",
        "RpcSs",
    ]);
    sc(&["description", SERVICIO, "Descripción de prueba"]);
    sc(&["failure", SERVICIO, "reset=", "60", "actions=", "restart/5000"]);
    let foto = || {
        Command::new("reg.exe")
            .args(["query", &format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{SERVICIO}"), "/s"])
            .output()
            .map(|o| {
                let mut l: Vec<_> = String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect();
                l.sort();
                l
            })
            .unwrap_or_default()
    };
    let sitios = Sitios { servicios: Some((Raiz::Equipo, SERVICIOS.into())), ..Default::default() };
    let area = Registro(Some(sitios));
    // Solo el de prueba, aunque el equipo tenga otros servicios sin programa.
    let ids: Vec<_> = area
        .buscar(&sid, &sistema(&sid))
        .into_iter()
        .filter(|r| r.objetivo == Objetivo::Servicio(SERVICIO.into()))
        .map(|r| r.id)
        .collect();
    comprobar("encuentra el servicio sin programa", ids.len() == 1);
    let antes = foto();
    aplicar(&area, Modo::Quitar, "3", &ids)?;
    let existe = || sc(&["qc", SERVICIO]).contains("SERVICE_NAME");
    comprobar(
        "servicio eliminado",
        !existe() && h.leer()?.iter().any(|e| e.operacion == "3" && e.situacion == Situacion::Aplicado),
    );
    deshacer(&[("3".into(), ids[0].clone())])?;
    comprobar("servicio recuperado", existe());
    comprobar("Windows ya conoce su inicio diferido", config().contains("DELAYED"));
    comprobar("Windows ya conoce su dependencia", config().contains("RpcSs"));
    let fallos = sc(&["qfailure", SERVICIO]);
    comprobar("Windows ya conoce sus acciones de recuperación", fallos.contains("5000") && fallos.contains("60"));
    let despues = foto();
    comprobar("con todos sus valores iguales", antes.len() > 8 && antes == despues);
    if antes != despues {
        let falta: Vec<_> = antes.iter().filter(|l| !despues.contains(l)).collect();
        let sobra: Vec<_> = despues.iter().filter(|l| !antes.contains(l)).collect();
        return Err(format!("falta {falta:?} sobra {sobra:?}; historial {:?}", h.leer()?.first()));
    }
    Ok(())
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--servicio" {
        let mut nombre: Vec<u16> = SERVICIO.encode_utf16().chain([0]).collect();
        let tabla = [
            SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(nombre.as_mut_ptr()), lpServiceProc: Some(servicio) },
            SERVICE_TABLE_ENTRYW::default(),
        ];
        // SAFETY: tabla terminada en una entrada vacía que vive durante la llamada.
        let _ = unsafe { StartServiceCtrlDispatcherW(tabla.as_ptr()) };
        return;
    }
    let mut informe = String::new();
    if !es_administrador() {
        informe.push_str("FALLO hace falta una consola de administrador\n");
    } else if let Err(e) = probar(&mut informe) {
        let _ = writeln!(informe, "FALLO {e}");
    }
    print!("{informe}");
    if !arg.is_empty() {
        let _ = std::fs::write(arg, informe);
    }
}
