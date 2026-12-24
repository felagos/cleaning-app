//! Entradas del registro y accesos directos que apuntan a algo que ya no existe.
//!
//! Solo se ofrece lo que se puede comprobar: una ruta completa, en un disco conectado, que falta.
//! Ante la duda (disco desconectado, red, falta de permiso, orden que no se entiende) no se ofrece.

use crate::catalogo::Raiz;
use crate::inicio::{Archivo, destino_de, estado_de, expandir, identificador_con, programa_de};
use std::path::{Path, PathBuf};
use windows_registry::{Key, LOCAL_MACHINE, USERS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seccion {
    Desinstaladores,
    Rutas,
    Accesos,
    Compartidas,
    Sonidos,
    Ayuda,
    Servicios,
}

impl Seccion {
    pub const TODAS: [Self; 7] = [
        Self::Servicios,
        Self::Desinstaladores,
        Self::Rutas,
        Self::Accesos,
        Self::Compartidas,
        Self::Sonidos,
        Self::Ayuda,
    ];

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Desinstaladores => "Programas ya desinstalados",
            Self::Rutas => "Rutas de programas",
            Self::Accesos => "Accesos directos rotos",
            Self::Compartidas => "Archivos compartidos",
            Self::Sonidos => "Sonidos",
            Self::Ayuda => "Archivos de ayuda",
            Self::Servicios => "Servicios sin programa",
        }
    }

    pub fn que_es(self) -> &'static str {
        match self {
            Self::Desinstaladores => "Siguen en la lista de aplicaciones instaladas, pero no queda nada de ellos.",
            Self::Rutas => "Nombres cortos para abrir programas que ya no están.",
            Self::Accesos => "Iconos del escritorio y del menú Inicio cuyo programa o archivo falta.",
            Self::Compartidas => "Cuenta de programas que usan un archivo que ya no existe.",
            Self::Sonidos => "Sonidos de Windows cuyo archivo falta.",
            Self::Ayuda => "Ubicaciones de ayudas antiguas que ya no existen.",
            Self::Servicios => "Restos de programas desinstalados. No pueden arrancar y nada depende de ellos.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objetivo {
    /// La clave entera, con todo lo que contiene.
    Clave { raiz: Raiz, clave: String },
    Valor { raiz: Raiz, clave: String, valor: String },
    Acceso(PathBuf),
    /// Servicio completo, por su nombre interno.
    Servicio(String),
}

#[derive(Clone, Debug)]
pub struct Resto {
    pub id: String,
    pub seccion: Seccion,
    pub nombre: String,
    /// Lo que falta en el equipo.
    pub falta: String,
    pub objetivo: Objetivo,
}

impl Resto {
    fn nuevo(seccion: Seccion, nombre: String, falta: String, objetivo: Objetivo) -> Self {
        let origen = match &objetivo {
            Objetivo::Clave { raiz, clave } => format!("{raiz:?}|{clave}"),
            Objetivo::Valor { raiz, clave, valor } => format!("{raiz:?}|{clave}|{valor}"),
            Objetivo::Acceso(r) => r.display().to_string(),
            Objetivo::Servicio(n) => format!("servicio|{n}"),
        };
        Self { id: identificador_con("resto", &origen), seccion, nombre, falta, objetivo }
    }

    pub fn lugar(&self) -> String {
        let hkey = |r: &Raiz| if *r == Raiz::Equipo { "HKLM" } else { "HKCU" };
        match &self.objetivo {
            Objetivo::Clave { raiz, clave } => format!("{}\\{clave}", hkey(raiz)),
            Objetivo::Valor { raiz, clave, .. } => format!("{}\\{clave}", hkey(raiz)),
            Objetivo::Acceso(r) => r.display().to_string(),
            Objetivo::Servicio(n) => format!("servicio {n}"),
        }
    }
}

pub fn es_identificador(t: &str) -> bool {
    t.strip_prefix("resto-").is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub const SERVICIOS: &str = r"SYSTEM\CurrentControlSet\Services";

/// Dónde buscar cada cosa. En las pruebas son claves y carpetas propias.
#[derive(Clone, Debug, Default)]
pub struct Sitios {
    pub desinstaladores: Vec<(Raiz, String)>,
    pub rutas: Vec<(Raiz, String)>,
    pub compartidas: Vec<(Raiz, String)>,
    pub sonidos: Vec<(Raiz, String)>,
    pub ayuda: Vec<(Raiz, String)>,
    pub accesos: Vec<PathBuf>,
    pub servicios: Option<(Raiz, String)>,
}

impl Sitios {
    /// Como en `inicio`, las carpetas salen de claves que solo cambia un administrador.
    pub fn de_windows(sid: &str) -> Self {
        const V: &str = r"Microsoft\Windows\CurrentVersion";
        const PERFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        const MENU: &str = r"Microsoft\Windows\Start Menu";
        let equipo = |c: String| (Raiz::Equipo, c);
        let usuario = |c: String| (Raiz::Usuario, c);
        let texto = |clave: String, valor: &str| {
            LOCAL_MACHINE.open(clave).and_then(|k| k.get_string(valor)).ok().map(|r| PathBuf::from(expandir(&r)))
        };
        let mut accesos = Vec::new();
        if let Some(p) = texto(format!("{PERFILES}\\{sid}"), "ProfileImagePath") {
            accesos.extend([p.join("Desktop"), p.join(r"AppData\Roaming").join(MENU)]);
        }
        if let Some(p) = texto(PERFILES.into(), "Public") {
            accesos.push(p.join("Desktop"));
        }
        if let Some(p) = texto(PERFILES.into(), "ProgramData") {
            accesos.push(p.join(MENU));
        }
        Self {
            desinstaladores: vec![
                equipo(format!(r"SOFTWARE\{V}\Uninstall")),
                equipo(format!(r"SOFTWARE\WOW6432Node\{V}\Uninstall")),
                usuario(format!(r"SOFTWARE\{V}\Uninstall")),
            ],
            // La rama de 32 bits es la misma: Windows la comparte.
            rutas: vec![equipo(format!(r"SOFTWARE\{V}\App Paths")), usuario(format!(r"SOFTWARE\{V}\App Paths"))],
            compartidas: vec![
                equipo(format!(r"SOFTWARE\{V}\SharedDLLs")),
                equipo(format!(r"SOFTWARE\WOW6432Node\{V}\SharedDLLs")),
            ],
            sonidos: vec![usuario(r"AppEvents\Schemes\Apps".into())],
            ayuda: ["", r"WOW6432Node\"]
                .into_iter()
                .flat_map(|w| ["Help", "HTML Help"].map(|h| equipo(format!(r"SOFTWARE\{w}Microsoft\Windows\{h}"))))
                .collect(),
            accesos,
            servicios: Some(equipo(SERVICIOS.into())),
        }
    }
}

fn abrir(raiz: Raiz, clave: &str, sid: &str) -> Option<Key> {
    match raiz {
        Raiz::Equipo => LOCAL_MACHINE.open(clave).ok(),
        Raiz::Usuario => USERS.open(format!("{sid}\\{clave}")).ok(),
    }
}

/// Verdadero solo si se puede afirmar que falta.
fn falta(ruta: &Path) -> bool {
    // Sin extensión, lo más probable es que la orden se haya cortado por un espacio.
    if ruta.extension().is_none() || estado_de(ruta) != Archivo::Falta {
        return false;
    }
    // Un programa de 32 bits que dice System32 se refiere en realidad a SysWOW64.
    let texto = ruta.to_string_lossy().to_lowercase();
    !texto.contains(r"\system32\") || estado_de(Path::new(&texto.replace(r"\system32\", r"\syswow64\"))) == Archivo::Falta
}

fn limpia(texto: &str) -> PathBuf {
    PathBuf::from(expandir(texto.trim().trim_matches('"')))
}

/// Todo lo que apunta a algo que falta. Solo lee. Requiere COM iniciado en el hilo.
pub fn buscar(sitios: &Sitios, sid: &str) -> Vec<Resto> {
    let mut restos = Vec::new();
    for (raiz, clave) in &sitios.desinstaladores {
        restos.extend(desinstaladores(*raiz, clave, sid));
    }
    for (raiz, clave) in &sitios.rutas {
        let Some(k) = abrir(*raiz, clave, sid) else { continue };
        for nombre in k.keys().into_iter().flatten() {
            let Some(ruta) = k.open(&nombre).ok().and_then(|p| p.get_string("").ok()).map(|t| limpia(&t)) else {
                continue;
            };
            if falta(&ruta) {
                let objetivo = Objetivo::Clave { raiz: *raiz, clave: format!("{clave}\\{nombre}") };
                restos.push(Resto::nuevo(Seccion::Rutas, nombre, ruta.display().to_string(), objetivo));
            }
        }
    }
    for (raiz, clave) in &sitios.compartidas {
        let Some(k) = abrir(*raiz, clave, sid) else { continue };
        for (valor, _) in k.values().into_iter().flatten() {
            let ruta = limpia(&valor);
            if falta(&ruta) {
                let nombre = ruta.file_name().map_or_else(|| valor.clone(), |n| n.to_string_lossy().into_owned());
                let objetivo = Objetivo::Valor { raiz: *raiz, clave: clave.clone(), valor };
                restos.push(Resto::nuevo(Seccion::Compartidas, nombre, ruta.display().to_string(), objetivo));
            }
        }
    }
    for (raiz, clave) in &sitios.sonidos {
        restos.extend(sonidos(*raiz, clave, sid));
    }
    for (raiz, clave) in &sitios.ayuda {
        let Some(k) = abrir(*raiz, clave, sid) else { continue };
        for (valor, _) in k.values().into_iter().flatten() {
            // El nombre del valor es el archivo y su contenido, la carpeta.
            let Ok(carpeta) = k.get_string(&valor) else { continue };
            let ruta = limpia(&carpeta).join(&valor);
            if !valor.is_empty() && falta(&ruta) {
                let objetivo = Objetivo::Valor { raiz: *raiz, clave: clave.clone(), valor: valor.clone() };
                restos.push(Resto::nuevo(Seccion::Ayuda, valor, ruta.display().to_string(), objetivo));
            }
        }
    }
    if let Some((raiz, clave)) = &sitios.servicios {
        restos.extend(servicios(*raiz, clave, sid));
    }
    for carpeta in &sitios.accesos {
        accesos(carpeta, 0, &mut restos);
    }
    restos
}

/// Exige que falte todo lo que la entrada menciona: desinstalador, carpeta e icono.
fn desinstaladores(raiz: Raiz, clave: &str, sid: &str) -> Vec<Resto> {
    let mut restos = Vec::new();
    let Some(base) = abrir(raiz, clave, sid) else { return restos };
    for id in base.keys().into_iter().flatten() {
        let Ok(k) = base.open(&id) else { continue };
        let texto = |n: &str| k.get_string(n).ok().filter(|t| !t.trim().is_empty());
        let marca = |n: &str| k.get_u32(n).is_ok_and(|v| v != 0);
        // Los de Windows Installer guardan sus datos en otro sitio, y los del sistema no se ven.
        if marca("WindowsInstaller") || marca("SystemComponent") {
            continue;
        }
        let (Some(nombre), Some(orden)) = (texto("DisplayName"), texto("UninstallString")) else { continue };
        let Some(programa) = programa_de(&orden).filter(|p| falta(p)) else { continue };
        let carpeta_falta = texto("InstallLocation").is_none_or(|t| estado_de(&limpia(&t)) == Archivo::Falta);
        let icono_falta = texto("DisplayIcon").is_none_or(|t| {
            // El icono puede llevar un número: «programa.exe,0».
            let t = t.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map_or(t.as_str(), |(r, _)| r);
            estado_de(&limpia(t)) == Archivo::Falta
        });
        if carpeta_falta && icono_falta {
            let objetivo = Objetivo::Clave { raiz, clave: format!("{clave}\\{id}") };
            restos.push(Resto::nuevo(Seccion::Desinstaladores, nombre, programa.display().to_string(), objetivo));
        }
    }
    restos
}

/// Solo servicios de programas, parados por fuerza porque su archivo falta. Quedan fuera los
/// controladores, los de Windows, los que alguien necesita y los que usan una cuenta con contraseña,
/// que no se podría recuperar.
fn servicios(raiz: Raiz, clave: &str, sid: &str) -> Vec<Resto> {
    const PROPIO_O_COMPARTIDO: [u32; 2] = [0x10, 0x20];
    const INTERACTIVO: u32 = 0x100;
    const CUENTAS: [&str; 5] = [
        "localsystem",
        r"nt authority\system",
        r"nt authority\localservice",
        r"nt authority\networkservice",
        r".\localsystem",
    ];
    let mut restos = Vec::new();
    let Some(base) = abrir(raiz, clave, sid) else { return restos };
    let nombres: Vec<String> = base.keys().into_iter().flatten().collect();
    let mut necesarios = std::collections::HashSet::new();
    for n in &nombres {
        let Ok(k) = base.open(n) else { continue };
        necesarios.extend(k.get_multi_string("DependOnService").into_iter().flatten().map(|d| d.to_lowercase()));
    }
    let windows = expandir("%windir%").to_lowercase() + "\\";
    for n in nombres {
        let Ok(k) = base.open(&n) else { continue };
        let tipo = k.get_u32("Type").unwrap_or_default() & !INTERACTIVO;
        let cuenta = k.get_string("ObjectName").unwrap_or_default().to_lowercase();
        if !PROPIO_O_COMPARTIDO.contains(&tipo)
            || !CUENTAS.contains(&cuenta.as_str())
            || necesarios.contains(&n.to_lowercase())
        {
            continue;
        }
        let Some(programa) = k.get_string("ImagePath").ok().and_then(|t| programa_de(&t)).filter(|p| falta(p)) else {
            continue;
        };
        if programa.to_string_lossy().to_lowercase().starts_with(&windows) {
            continue;
        }
        // Un nombre que empieza por @ es una referencia a un archivo, que aquí tampoco estará.
        let visible = k.get_string("DisplayName").ok().filter(|t| !t.is_empty() && !t.starts_with('@'));
        let nombre = visible.unwrap_or_else(|| n.clone());
        restos.push(Resto::nuevo(Seccion::Servicios, nombre, programa.display().to_string(), Objetivo::Servicio(n)));
    }
    restos
}

fn sonidos(raiz: Raiz, clave: &str, sid: &str) -> Vec<Resto> {
    let mut restos = Vec::new();
    let Some(apps) = abrir(raiz, clave, sid) else { return restos };
    for app in apps.keys().into_iter().flatten() {
        let Ok(a) = apps.open(&app) else { continue };
        for suceso in a.keys().into_iter().flatten() {
            let sub = format!("{app}\\{suceso}\\.Current");
            let Some(texto) = apps.open(&sub).ok().and_then(|k| k.get_string("").ok()) else { continue };
            let ruta = limpia(&texto);
            if !texto.trim().is_empty() && falta(&ruta) {
                let objetivo = Objetivo::Valor { raiz, clave: format!("{clave}\\{sub}"), valor: String::new() };
                restos.push(Resto::nuevo(Seccion::Sonidos, suceso, ruta.display().to_string(), objetivo));
            }
        }
    }
    restos
}

fn accesos(carpeta: &Path, nivel: u8, restos: &mut Vec<Resto>) {
    use std::os::windows::fs::MetadataExt;
    const ES_ENLACE: u32 = 0x400;
    const NIVELES: u8 = 6;
    for f in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
        let Ok(m) = f.metadata() else { continue };
        if m.file_attributes() & ES_ENLACE != 0 {
            continue;
        }
        let ruta = f.path();
        if m.is_dir() {
            if nivel < NIVELES {
                accesos(&ruta, nivel + 1, restos);
            }
            continue;
        }
        if !ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            continue;
        }
        // Un acceso sin ruta apunta a otra cosa: una aplicación de la Store, un panel de Windows…
        let Some(destino) = destino_de(&ruta) else { continue };
        if estado_de(&destino) == Archivo::Falta {
            let nombre = ruta.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            restos.push(Resto::nuevo(Seccion::Accesos, nombre, destino.display().to_string(), Objetivo::Acceso(ruta)));
        }
    }
}

/// Búsqueda completa para la ventana.
pub fn analizar() -> Vec<Resto> {
    let Ok(sid) = crate::elevacion::sid_actual() else { return Vec::new() };
    let mut restos = crate::inicio::con_com(|| buscar(&Sitios::de_windows(&sid), &sid));
    restos.sort_by_key(|r| r.nombre.to_lowercase());
    restos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ante_la_duda_no_falta() {
        assert!(falta(Path::new(r"C:\no-existe-limpiador\x.exe")));
        assert!(!falta(Path::new(r"C:\no-existe-limpiador\x")), "sin extensión puede estar cortada");
        assert!(!falta(Path::new(r"\\servidor-que-no-existe\c\x.exe")), "una ruta de red no se comprueba");
        assert!(!falta(Path::new("x.exe")));
        assert!(!falta(Path::new(r"C:\Windows\System32\cmd.exe")));
        assert!(!falta(&programa_de("MsiExec.exe /X{123}").unwrap()));
        assert!(!falta(&programa_de(r"C:\Program Files\Algo raro\quitar.bat").unwrap()));
    }

    #[test]
    fn solo_ofrece_servicios_que_no_puede_necesitar_nadie() {
        use windows_registry::CURRENT_USER;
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
        crear("Otro", 0x10, r"C:\Windows\explorer.exe", "LocalSystem").set_multi_string("DependOnService", &["necesario"]).unwrap();
        crear("DeWindows", 0x20, r"%windir%\no-existe-limpiador.exe", "LocalSystem");
        let sid = crate::elevacion::sid_actual().unwrap();
        let sitios = Sitios { servicios: Some((Raiz::Usuario, ruta.clone())), ..Default::default() };
        let restos = buscar(&sitios, &sid);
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
            // SAFETY: COM está iniciado por `con_com` en este hilo.
            unsafe {
                let e: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                e.SetPath(&HSTRING::from(destino)).unwrap();
                let ruta = HSTRING::from(carpeta.join(nombre).as_os_str());
                e.cast::<IPersistFile>().unwrap().Save(&ruta, true).unwrap();
            }
        };
        let restos = crate::inicio::con_com(|| {
            crear(r"Sub\Roto.lnk", r"C:\no-existe-limpiador\x.exe");
            crear("Vivo.lnk", r"C:\Windows\explorer.exe");
            buscar(&Sitios { accesos: vec![carpeta.clone()], ..Default::default() }, "S-1-0")
        });
        let _ = std::fs::remove_dir_all(&carpeta);
        assert_eq!(restos.iter().map(|r| r.nombre.as_str()).collect::<Vec<_>>(), ["Roto"]);
    }

    #[test]
    fn lee_este_equipo() {
        let restos = analizar();
        assert!(restos.iter().all(|r| es_identificador(&r.id) && !r.falta.is_empty()));
    }
}
