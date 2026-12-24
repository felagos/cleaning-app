//! El motor con los adaptadores de verdad, sobre claves, tareas y carpetas propias de cada prueba.

use limpiador_nucleo::area::{AreaReversible, Modo};
use limpiador_nucleo::cambio::{Copia, Raiz};
use limpiador_nucleo::catalogo::{Catalogo, Categoria, Dato, Elemento, Mecanismo, Regla, Riesgo};
use limpiador_nucleo::inicio::{Fuentes, Inicio};
use limpiador_nucleo::motor::{self, Situacion};
use limpiador_nucleo::puertos::Almacen as _;
use limpiador_nucleo::registro::{Objetivo, Registro, Sitios};
use limpiador_windows_adaptadores::{Historial, sid_actual, sistema};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use windows_registry::{CURRENT_USER, LOCAL_MACHINE, Type};

const BASE: &str = r"Software\LimpiadorWindowsPruebas";

fn aplicar(h: &Historial, area: &dyn AreaReversible, modo: Modo, operacion: &str, ids: &[String]) {
    let sid = sid_actual().unwrap();
    motor::aplicar(area, modo, operacion, &sid, ids, &sistema(&sid), h).unwrap();
}

fn deshacer_todo(h: &Historial) {
    motor::deshacer(&referencias(h), &|sid| sistema(sid), h).unwrap();
}

fn elemento(id: &'static str, mecanismo: Mecanismo) -> Elemento {
    Elemento {
        id,
        categoria: Categoria::Telemetria,
        nombre: "Prueba",
        que_hace: "Prueba.",
        pierdes: "Nada.",
        riesgo: Riesgo::Bajo,
        mecanismo,
    }
}

/// Claves propias de cada prueba, que se borran también si la prueba falla.
struct Zona(&'static str);

impl Zona {
    fn nueva(nombre: &str) -> Self {
        let ruta = format!("{BASE}\\{nombre}-{}", std::process::id());
        CURRENT_USER.create(&ruta).unwrap();
        Self(ruta.leak())
    }

    fn historial(&self) -> Historial {
        Historial::de_prueba(false, &format!("{}\\Historial", self.0))
    }

    fn regla(&self, sub: &str, valor: &'static str, desactivado: Dato) -> Regla {
        Regla { raiz: Raiz::Usuario, clave: format!("{}\\{sub}", self.0).leak(), valor, desactivado }
    }
}

impl Drop for Zona {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(self.0);
    }
}

fn ajustes(reglas: Vec<Regla>) -> Mecanismo {
    let grupos: Vec<&'static [Regla]> = reglas.into_iter().map(|r| &*vec![r].leak()).collect();
    Mecanismo::Ajustes { grupos: grupos.leak(), ausente_es_desactivado: false }
}

fn area(e: Elemento) -> Catalogo {
    Catalogo(vec![e].leak())
}

fn referencias(h: &Historial) -> Vec<(String, String)> {
    h.leer().unwrap().into_iter().map(|e| (e.operacion, e.id)).collect()
}

#[test]
fn el_registro_vuelve_exactamente_a_como_estaba() {
    let z = Zona::nueva("registro");
    let k = CURRENT_USER.create(format!("{}\\Existe", z.0)).unwrap();
    k.set_u32("Numero", 7).unwrap();
    k.set_expand_string("Texto", "%TEMP%").unwrap();
    let area = area(elemento(
        "p",
        ajustes(vec![
            z.regla("Existe", "Numero", Dato::Numero(0)),
            z.regla("Existe", "Texto", Dato::Texto("Deny")),
            z.regla("Existe", "NoEstaba", Dato::Numero(1)),
            z.regla(r"Nueva\Dentro", "V", Dato::Numero(1)),
        ]),
    ));
    let h = z.historial();
    aplicar(&h, &area, Modo::Desactivar, "1", &["p".into()]);
    assert_eq!(h.leer().unwrap()[0].situacion, Situacion::Aplicado);
    assert_eq!(k.get_u32("Numero").unwrap(), 0);
    assert_eq!(k.get_string("Texto").unwrap(), "Deny");
    assert_eq!(CURRENT_USER.open(format!(r"{}\Nueva\Dentro", z.0)).unwrap().get_u32("V").unwrap(), 1);

    deshacer_todo(&h);
    assert_eq!(h.leer().unwrap()[0].situacion, Situacion::Deshecho);
    assert_eq!(k.get_u32("Numero").unwrap(), 7);
    assert_eq!(k.get_type("Texto").unwrap(), Type::ExpandString);
    assert!(k.get_value("NoEstaba").is_err(), "el valor que no existía debe desaparecer");
    assert!(CURRENT_USER.open(format!(r"{}\Nueva", z.0)).is_err(), "las claves creadas deben desaparecer");
}

#[test]
fn no_borra_claves_donde_otro_ha_guardado_algo() {
    let z = Zona::nueva("ajena");
    let area = area(elemento("p", ajustes(vec![z.regla(r"Nueva\Dentro", "V", Dato::Numero(1))])));
    let h = z.historial();
    aplicar(&h, &area, Modo::Desactivar, "1", &["p".into()]);
    let k = CURRENT_USER.create(format!(r"{}\Nueva\Dentro", z.0)).unwrap();
    k.set_u32("DeOtro", 5).unwrap();
    deshacer_todo(&h);
    assert!(k.get_value("V").is_err());
    assert_eq!(k.get_u32("DeOtro").unwrap(), 5);
}

#[test]
fn lo_que_ya_esta_desactivado_no_se_toca() {
    let z = Zona::nueva("repetido");
    let area = area(elemento("p", ajustes(vec![z.regla("K", "V", Dato::Numero(1))])));
    let h = z.historial();
    aplicar(&h, &area, Modo::Desactivar, "1", &["p".into()]);
    aplicar(&h, &area, Modo::Desactivar, "2", &["p".into()]);
    assert_eq!(h.leer().unwrap().len(), 1);
}

#[test]
fn si_una_pieza_falla_se_restaura_el_elemento_entero() {
    let z = Zona::nueva("fallo");
    // Un usuario normal no puede escribir en esta clave; con permisos, la prueba no aplica.
    if LOCAL_MACHINE.create(r"SOFTWARE\LimpiadorWindowsPruebas").is_ok() {
        let _ = LOCAL_MACHINE.remove_tree(r"SOFTWARE\LimpiadorWindowsPruebas");
        return;
    }
    let prohibida = Regla {
        raiz: Raiz::Equipo,
        clave: r"SOFTWARE\LimpiadorWindowsPruebas",
        valor: "V",
        desactivado: Dato::Numero(1),
    };
    let area = area(elemento("p", ajustes(vec![z.regla("K", "V", Dato::Numero(1)), prohibida])));
    let h = z.historial();
    aplicar(&h, &area, Modo::Desactivar, "1", &["p".into()]);
    let entrada = h.leer().unwrap().remove(0);
    assert!(!entrada.error.is_empty());
    assert_eq!(entrada.situacion, Situacion::Fallido, "{}", entrada.error);
    assert!(CURRENT_USER.open(format!(r"{}\K", z.0)).is_err());
}

#[test]
fn una_tarea_se_desactiva_y_se_recupera() {
    struct Tarea(String);
    impl Drop for Tarea {
        fn drop(&mut self) {
            schtasks(&["/Delete", "/F", "/TN", &self.0]);
        }
    }
    fn schtasks(args: &[&str]) -> bool {
        const SIN_VENTANA: u32 = 0x0800_0000;
        std::process::Command::new("schtasks").args(args).creation_flags(SIN_VENTANA).output().unwrap().status.success()
    }
    let tarea = Tarea(format!("\\LimpiadorWindowsPrueba-{}", std::process::id()));
    // Una sola ejecución a una hora ya pasada: nunca llega a arrancar.
    assert!(schtasks(&["/Create", "/TN", &tarea.0, "/TR", "cmd /c exit", "/SC", "ONCE", "/ST", "00:00"]));
    let z = Zona::nueva("tarea");
    let rutas: &'static [&'static str] = vec![&*tarea.0.clone().leak(), r"\LimpiadorWindowsNoExiste"].leak();
    let area = area(elemento("p", Mecanismo::Tareas(rutas)));
    let h = z.historial();
    let equipo = sistema(&sid_actual().unwrap());
    assert_eq!(equipo.tareas.habilitada(&tarea.0).unwrap(), Some(true));
    aplicar(&h, &area, Modo::Desactivar, "1", &["p".into()]);
    assert_eq!(h.leer().unwrap()[0].error, "");
    assert_eq!(equipo.tareas.habilitada(&tarea.0).unwrap(), Some(false));
    deshacer_todo(&h);
    assert_eq!(equipo.tareas.habilitada(&tarea.0).unwrap(), Some(true));
}

#[test]
fn un_programa_de_inicio_se_desactiva_se_quita_y_vuelve_igual() {
    let z = Zona::nueva("inicio");
    let sid = sid_actual().unwrap();
    let carpeta = std::env::temp_dir().join(format!("limpiador-prueba-inicio-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let carpeta = PathBuf::from(std::fs::canonicalize(carpeta).unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
    std::fs::write(carpeta.join("Uno.lnk"), b"contenido").unwrap();
    std::fs::write(carpeta.join("programa.exe"), b"x").unwrap();
    let run = CURRENT_USER.create(format!("{}\\Run", z.0)).unwrap();
    run.set_expand_string("Dos", r"%windir%\x.exe -a").unwrap();
    run.set_string("Tres", "y.exe").unwrap();
    let fuentes = Fuentes {
        registro: vec![(Raiz::Usuario, format!("{}\\Run", z.0))],
        carpetas: vec![(Raiz::Usuario, carpeta.clone())],
        paquetes: false,
        aprobados: format!("{}\\Aprobados", z.0),
    };
    let h = z.historial();
    let inicio = Inicio(Some(fuentes));
    let equipo = sistema(&sid);
    let lista = || inicio.listar(&sid, &equipo);
    let id = |n: &str| lista().into_iter().find(|e| e.nombre == n).unwrap().id;
    let (uno, dos) = (id("Uno.lnk"), id("Dos"));

    aplicar(&h, &inicio, Modo::Desactivar, "1", std::slice::from_ref(&dos));
    assert_eq!(lista().iter().filter(|e| !e.activo).map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["Dos"]);
    let programa = id("programa.exe");
    aplicar(&h, &inicio, Modo::Quitar, "2", &[uno.clone(), dos.clone(), programa.clone()]);
    assert_eq!(lista().iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["Tres", "programa.exe"]);
    let e = h.leer().unwrap();
    assert!(e.iter().any(|e| e.id == dos && e.quitado && e.nombre == "Dos"));
    assert_eq!(e.iter().find(|e| e.id == programa).unwrap().situacion, Situacion::Fallido, "no es un acceso directo");

    // Del más reciente al más antiguo, como hace la ventana.
    deshacer_todo(&h);
    assert!(h.leer().unwrap().iter().all(|e| !e.se_puede_deshacer()));
    assert_eq!(std::fs::read(carpeta.join("Uno.lnk")).unwrap(), b"contenido");
    assert_eq!(run.get_type("Dos").unwrap(), Type::ExpandString);
    assert!(lista().iter().all(|e| e.activo) && lista().len() == 4);
    assert!(CURRENT_USER.open(format!("{}\\Aprobados", z.0)).is_err(), "no quedan claves creadas");
    let _ = std::fs::remove_dir_all(&carpeta);
}

#[test]
fn los_restos_se_quitan_y_vuelven_iguales() {
    let z = Zona::nueva("restos");
    let sid = sid_actual().unwrap();
    let clave = |n: &str| format!("{}\\{n}", z.0);
    let falso = r"C:\no-existe-limpiador\x.exe";
    let un = CURRENT_USER.create(clave(r"Un\Roto")).unwrap();
    un.set_string("DisplayName", "Roto").unwrap();
    un.set_expand_string("UninstallString", &format!("\"{falso}\" /q")).unwrap();
    un.set_string("DisplayIcon", format!("{falso},0")).unwrap();
    CURRENT_USER.create(clave(r"Un\Roto\Sub\Mas")).unwrap().set_u64("Q", 9).unwrap();
    // Falta el desinstalador, pero su carpeta sigue ahí: no se ofrece.
    let vivo = CURRENT_USER.create(clave(r"Un\Vivo")).unwrap();
    vivo.set_string("DisplayName", "Vivo").unwrap();
    vivo.set_string("UninstallString", falso).unwrap();
    vivo.set_string("InstallLocation", r"C:\Windows").unwrap();
    CURRENT_USER.create(clave(r"Rutas\x.exe")).unwrap().set_string("", falso).unwrap();
    CURRENT_USER.create(clave(r"Rutas\cmd.exe")).unwrap().set_string("", r"C:\Windows\System32\cmd.exe").unwrap();
    let dll = CURRENT_USER.create(clave("Dll")).unwrap();
    dll.set_u32(falso, 2).unwrap();
    dll.set_u32(r"C:\Windows\System32\kernel32.dll", 1).unwrap();
    CURRENT_USER
        .create(clave(r"Son\App\Aviso\.Current"))
        .unwrap()
        .set_string("", r"C:\no-existe-limpiador\a.wav")
        .unwrap();
    CURRENT_USER.create(clave("Ayuda")).unwrap().set_string("vieja.chm", r"C:\no-existe-limpiador").unwrap();
    let en = |n: &str| vec![(Raiz::Usuario, clave(n))];
    let sitios = Sitios {
        desinstaladores: en("Un"),
        rutas: en("Rutas"),
        compartidas: en("Dll"),
        sonidos: en("Son"),
        ayuda: en("Ayuda"),
        ..Default::default()
    };
    let area = Registro(Some(sitios));
    let equipo = sistema(&sid);
    let nombres = || {
        let mut n: Vec<_> = area.buscar(&sid, &equipo).into_iter().map(|r| r.nombre).collect();
        n.sort();
        n
    };
    assert_eq!(nombres(), ["Aviso", "Roto", "vieja.chm", "x.exe", "x.exe"]);
    // Windows no garantiza el orden de los valores, así que se comparan ordenados.
    let foto = || {
        let Copia::Clave { mut contenido, .. } = equipo.copiar_clave(Raiz::Usuario, z.0).unwrap() else { panic!() };
        for h in &mut contenido {
            h.valores.sort_by(|a, b| a.0.cmp(&b.0));
        }
        contenido
    };
    let antes = foto();
    let ids: Vec<_> = area.buscar(&sid, &equipo).into_iter().map(|r| r.id).collect();
    let h = Historial::de_prueba(false, &format!("{BASE}\\historial-restos-{}", std::process::id()));
    aplicar(&h, &area, Modo::Quitar, "1", &ids);
    assert!(h.leer().unwrap().iter().all(|e| e.situacion == Situacion::Aplicado && e.quitado));
    assert!(nombres().is_empty());
    assert!(CURRENT_USER.open(clave(r"Un\Vivo")).is_ok() && CURRENT_USER.open(clave(r"Rutas\cmd.exe")).is_ok());
    assert_eq!(dll.values().unwrap().count(), 1);
    deshacer_todo(&h);
    assert_eq!(foto(), antes, "todo queda byte a byte como estaba");
    h.borrar_prueba().unwrap();
}

#[test]
fn solo_ofrece_servicios_que_no_puede_necesitar_nadie() {
    let ruta = format!(r"Software\LimpiadorWindowsPruebas\servicios-{}", std::process::id());
    let falso = r"C:\no-existe-limpiador\x.exe -s";
    let crear = |n: &str, tipo: u32, programa: &str, cuenta: &str| {
        let k = CURRENT_USER.create(format!("{ruta}\\{n}")).unwrap();
        k.set_u32("Type", tipo).unwrap();
        k.set_string("ImagePath", programa).unwrap();
        k.set_string("ObjectName", cuenta).unwrap();
        k
    };
    crear("Huerfano", 0x110, falso, "LocalSystem").set_string("DisplayName", "Resto").unwrap();
    crear("Controlador", 1, falso, "LocalSystem");
    crear("ConClave", 0x10, falso, r".\alguien");
    crear("Necesario", 0x10, falso, "LocalSystem");
    crear("Otro", 0x10, r"C:\Windows\explorer.exe", "LocalSystem")
        .set_multi_string("DependOnService", &["necesario"])
        .unwrap();
    crear("DeWindows", 0x20, r"%windir%\no-existe-limpiador.exe", "LocalSystem");
    let sid = sid_actual().unwrap();
    let sitios = Sitios { servicios: Some((Raiz::Usuario, ruta.clone())), ..Default::default() };
    let restos = Registro(Some(sitios)).buscar(&sid, &sistema(&sid));
    CURRENT_USER.remove_tree(&ruta).unwrap();
    assert_eq!(restos.iter().map(|r| r.nombre.as_str()).collect::<Vec<_>>(), ["Resto"]);
    assert_eq!(restos[0].objetivo, Objetivo::Servicio("Huerfano".into()));
}

#[test]
fn encuentra_accesos_rotos_y_respeta_los_demas() {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};
    let carpeta = std::env::temp_dir().join(format!("limpiador-prueba-accesos-{}", std::process::id()));
    std::fs::create_dir_all(carpeta.join("Sub")).unwrap();
    std::fs::write(carpeta.join("basura.lnk"), b"esto no es un acceso").unwrap();
    let crear = |nombre: &str, destino: &str| {
        // SAFETY: COM está iniciado en este hilo mientras exista `equipo`.
        unsafe {
            let e: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            e.SetPath(&HSTRING::from(destino)).unwrap();
            let ruta = HSTRING::from(carpeta.join(nombre).as_os_str());
            e.cast::<IPersistFile>().unwrap().Save(&ruta, true).unwrap();
        }
    };
    let equipo = sistema("S-1-0");
    crear(r"Sub\Roto.lnk", r"C:\no-existe-limpiador\x.exe");
    crear("Vivo.lnk", r"C:\Windows\explorer.exe");
    let sitios = Sitios { accesos: vec![carpeta.clone()], ..Default::default() };
    let restos = Registro(Some(sitios)).buscar("S-1-0", &equipo);
    let _ = std::fs::remove_dir_all(&carpeta);
    assert_eq!(restos.iter().map(|r| r.nombre.as_str()).collect::<Vec<_>>(), ["Roto"]);
}
