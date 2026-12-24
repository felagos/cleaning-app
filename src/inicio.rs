//! Programas que arrancan al iniciar sesión.
//!
//! Desactivar usa el mismo registro que el Administrador de tareas (`StartupApproved`), así que los
//! dos muestran siempre lo mismo. Quitar borra la entrada, nunca el programa.

use crate::catalogo::Raiz;
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile,
    STGM_READ,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{IShellLinkW, SHLoadIndirectString, ShellLink};
use windows::core::{HSTRING, Interface};
use windows_registry::{Key, LOCAL_MACHINE, USERS};

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APROBADOS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PAQUETES: &str = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel";
const PERFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const CARPETA: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Dónde está declarada la entrada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lugar {
    Registro { raiz: Raiz, clave: String },
    Carpeta { raiz: Raiz, ruta: PathBuf },
    /// Aplicación de Microsoft Store: se puede desactivar, pero no tiene entrada que quitar.
    Paquete { clave: String },
}

#[derive(Clone, Debug)]
pub struct Entrada {
    /// Identificador estable que solo contiene letras, cifras y un guion.
    pub id: String,
    /// Nombre del valor, del archivo o de la tarea.
    pub nombre: String,
    pub lugar: Lugar,
    pub activo: bool,
    /// Nombre para mostrar si el de la entrada no se entiende.
    pub visible: String,
    pub orden: String,
    /// Referencia al nombre traducido de una aplicación de Microsoft Store.
    recurso: String,
}

impl Entrada {
    fn nueva(lugar: Lugar, nombre: String, activo: bool, visible: String, orden: String) -> Self {
        let origen = match &lugar {
            Lugar::Registro { raiz, clave } => format!("r{raiz:?}|{clave}"),
            Lugar::Carpeta { raiz, .. } => format!("c{raiz:?}"),
            Lugar::Paquete { clave } => format!("p|{clave}"),
        };
        Self { id: identificador(&format!("{origen}|{nombre}")), nombre, lugar, activo, visible, orden, recurso: String::new() }
    }

    pub fn se_puede_quitar(&self) -> bool {
        match self.lugar {
            Lugar::Registro { .. } => true,
            // Solo accesos directos: un programa copiado dentro de la carpeta sería el original.
            Lugar::Carpeta { .. } => es_acceso(&self.nombre),
            Lugar::Paquete { .. } => false,
        }
    }

    /// Clave y valor donde Windows guarda si está permitido.
    pub fn aprobacion(&self) -> Option<(Raiz, String, String)> {
        match &self.lugar {
            Lugar::Registro { raiz, clave } => {
                let sub = if clave.contains("WOW6432Node") { "Run32" } else { "Run" };
                Some((*raiz, aprobados_de(clave, sub), self.nombre.clone()))
            }
            Lugar::Carpeta { raiz, .. } => Some((*raiz, format!("{APROBADOS}\\StartupFolder"), self.nombre.clone())),
            Lugar::Paquete { .. } => None,
        }
    }
}

/// En las pruebas, las claves cuelgan de otra rama y la aprobación debe quedar en esa misma.
fn aprobados_de(clave: &str, sub: &str) -> String {
    let prefijo = clave.to_uppercase().find("SOFTWARE\\").filter(|_| clave.contains("LimpiadorWindowsPruebas"));
    match prefijo.and_then(|_| clave.rsplit_once('\\')) {
        Some((padre, _)) => format!("{padre}\\Aprobados\\{sub}"),
        None => format!("{APROBADOS}\\{sub}"),
    }
}

fn es_acceso(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    n.ends_with(".lnk") || n.ends_with(".url")
}

/// FNV-1a de 64 bits: solo distingue entradas, no protege nada.
fn identificador(texto: &str) -> String {
    identificador_con("inicio", texto)
}

pub(crate) fn identificador_con(prefijo: &str, texto: &str) -> String {
    let h = texto.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{prefijo}-{h:016x}")
}

pub fn es_identificador(t: &str) -> bool {
    t.strip_prefix("inicio-").is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Dónde buscar. En las pruebas apunta a claves y carpetas propias.
#[derive(Clone, Debug, Default)]
pub struct Fuentes {
    pub registro: Vec<(Raiz, String)>,
    pub carpetas: Vec<(Raiz, PathBuf)>,
    pub paquetes: bool,
}

impl Fuentes {
    /// Las rutas salen de claves que solo cambia un administrador, porque también las usa el
    /// proceso con permisos.
    pub fn de_windows(sid: &str) -> Self {
        let perfil = LOCAL_MACHINE
            .open(format!("{PERFILES}\\{sid}"))
            .and_then(|k| k.get_string("ProfileImagePath"))
            .map(|r| PathBuf::from(expandir(&r)).join(r"AppData\Roaming").join(CARPETA));
        let comun = LOCAL_MACHINE
            .open(PERFILES)
            .and_then(|k| k.get_string("ProgramData"))
            .map(|r| PathBuf::from(expandir(&r)).join(CARPETA));
        Self {
            registro: vec![(Raiz::Usuario, RUN.into()), (Raiz::Equipo, RUN.into()), (Raiz::Equipo, RUN_32.into())],
            carpetas: perfil
                .into_iter()
                .map(|r| (Raiz::Usuario, r))
                .chain(comun.into_iter().map(|r| (Raiz::Equipo, r)))
                .collect(),
            paquetes: true,
        }
    }
}

fn abrir(raiz: Raiz, clave: &str, sid: &str) -> Option<Key> {
    match raiz {
        Raiz::Equipo => LOCAL_MACHINE.open(clave).ok(),
        Raiz::Usuario => USERS.open(format!("{sid}\\{clave}")).ok(),
    }
}

/// El primer byte es impar cuando está desactivado. Sin valor, está permitido.
fn permitido(entrada: &Entrada, sid: &str) -> bool {
    entrada
        .aprobacion()
        .and_then(|(raiz, clave, valor)| abrir(raiz, &clave, sid)?.get_value(valor).ok())
        .is_none_or(|v| v.first().is_none_or(|b| b & 1 == 0))
}

/// Valor que escribe Windows al desactivar: una marca y la fecha.
pub fn marca_desactivado() -> Vec<u8> {
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // FILETIME cuenta en unidades de 100 ns desde 1601.
    let ft = (ahora.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(ahora.subsec_nanos() / 100);
    let mut v = vec![3, 0, 0, 0];
    v.extend(ft.to_le_bytes());
    v
}

/// Todo lo que arranca para ese usuario. Solo lee.
pub fn listar(fuentes: &Fuentes, sid: &str) -> Vec<Entrada> {
    let mut entradas = Vec::new();
    for (raiz, clave) in &fuentes.registro {
        let Some(k) = abrir(*raiz, clave, sid) else { continue };
        let Ok(valores) = k.values() else { continue };
        for (nombre, _) in valores {
            let Ok(orden) = k.get_string(&nombre) else { continue };
            if nombre.is_empty() || orden.trim().is_empty() {
                continue;
            }
            let lugar = Lugar::Registro { raiz: *raiz, clave: clave.clone() };
            entradas.push(Entrada::nueva(lugar, nombre.clone(), true, nombre, orden));
        }
    }
    for (raiz, carpeta) in &fuentes.carpetas {
        for f in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
            let nombre = f.file_name().to_string_lossy().into_owned();
            if nombre.eq_ignore_ascii_case("desktop.ini") || !f.metadata().is_ok_and(|m| m.is_file()) {
                continue;
            }
            let visible = nombre.rsplit_once('.').map_or(nombre.as_str(), |(n, _)| n).to_string();
            let orden = f.path().display().to_string();
            let lugar = Lugar::Carpeta { raiz: *raiz, ruta: f.path() };
            entradas.push(Entrada::nueva(lugar, nombre, true, visible, orden));
        }
    }
    for e in &mut entradas {
        e.activo = permitido(e, sid);
    }
    if fuentes.paquetes {
        entradas.extend(paquetes(sid));
    }
    entradas
}

/// `Nombre_versión_arquitectura_recurso_editor` pertenece a la familia `Nombre_editor`.
fn familia_de(paquete: &str) -> Option<String> {
    let (nombre, resto) = paquete.split_once('_')?;
    let (_, editor) = resto.rsplit_once('_')?;
    Some(format!("{nombre}_{editor}"))
}

fn paquetes(sid: &str) -> Vec<Entrada> {
    let mut entradas = Vec::new();
    let datos = format!("{PAQUETES}\\SystemAppData");
    let Some(base) = abrir(Raiz::Usuario, &datos, sid) else { return entradas };
    let instalados = abrir(Raiz::Usuario, &format!(r"{PAQUETES}\Repository\Packages"), sid);
    let nombres: Vec<String> = instalados.iter().flat_map(|k| k.keys().into_iter().flatten()).collect();
    for familia in base.keys().into_iter().flatten() {
        // Quedan datos de aplicaciones ya desinstaladas.
        let Some(paquete) = nombres.iter().find(|n| familia_de(n).is_some_and(|f| f.eq_ignore_ascii_case(&familia)))
        else {
            continue;
        };
        let recurso = instalados
            .as_ref()
            .and_then(|k| k.open(paquete).ok()?.get_string("DisplayName").ok())
            .map(|t| match t.strip_prefix("ms-resource:") {
                // Algunas guardan solo la clave, sin decir de qué paquete es.
                Some(clave) if !clave.starts_with('/') => {
                    let propio = familia.split('_').next().unwrap_or_default();
                    format!("@{{{paquete}?ms-resource://{propio}/resources/{clave}}}")
                }
                _ => t,
            })
            .unwrap_or_default();
        let Ok(k) = base.open(&familia) else { continue };
        for tarea in k.keys().into_iter().flatten() {
            let activo = match k.open(&tarea).and_then(|t| t.get_u32("State")) {
                Ok(0 | 1) => false,
                Ok(2) => true,
                // 3 y 4: lo decide una política y aquí no se puede cambiar.
                _ => continue,
            };
            let completo = familia.split('_').next().unwrap_or(&familia);
            let visible = completo.split_once('.').map_or(completo, |(_, n)| n).to_string();
            let lugar = Lugar::Paquete { clave: format!(r"{datos}\{familia}\{tarea}") };
            let mut e = Entrada::nueva(lugar, tarea, activo, visible, completo.into());
            e.recurso.clone_from(&recurso);
            entradas.push(e);
        }
    }
    entradas
}

// ---- Datos para mostrar --------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Archivo {
    Existe,
    Falta,
    /// Está en un disco que ahora no está conectado o no se ha podido comprobar.
    SinComprobar,
}

/// Una entrada con lo que hace falta para decidir.
#[derive(Clone, Debug)]
pub struct Programa {
    pub entrada: Entrada,
    pub nombre: String,
    pub empresa: String,
    pub archivo: Archivo,
}

pub fn expandir(texto: &str) -> String {
    let origen = HSTRING::from(texto);
    // SAFETY: la primera llamada pide el tamaño y la segunda usa memoria de ese tamaño.
    unsafe {
        let n = ExpandEnvironmentStringsW(&origen, None);
        let mut destino = vec![0u16; n as usize];
        if n == 0 || ExpandEnvironmentStringsW(&origen, Some(&mut destino)) == 0 {
            return texto.into();
        }
        let fin = destino.iter().position(|c| *c == 0).unwrap_or(destino.len());
        String::from_utf16_lossy(&destino[..fin])
    }
}

/// Programa que abre una orden. Muchas entradas llevan espacios en la ruta y ninguna comilla.
pub(crate) fn programa_de(orden: &str) -> Option<PathBuf> {
    let orden = expandir(orden.trim());
    if let Some(resto) = orden.strip_prefix('"') {
        return Some(PathBuf::from(resto.split('"').next()?));
    }
    let minusculas = orden.to_ascii_lowercase();
    let fin = minusculas
        .match_indices(".exe")
        .map(|(i, t)| i + t.len())
        .find(|fin| minusculas[*fin..].chars().next().is_none_or(char::is_whitespace))
        .or_else(|| orden.find(char::is_whitespace))
        .unwrap_or(orden.len());
    Some(PathBuf::from(orden[..fin].trim_end_matches(',')))
}

pub(crate) fn estado_de(ruta: &Path) -> Archivo {
    // Una ruta de red puede tardar mucho en responder, y que falle no significa que falte.
    if !ruta.is_absolute() || ruta.to_string_lossy().starts_with(r"\\") {
        return Archivo::SinComprobar;
    }
    match ruta.try_exists() {
        Ok(true) => Archivo::Existe,
        // Solo falta de verdad si su disco está accesible.
        Ok(false) if ruta.ancestors().last().is_some_and(|r| r.exists()) => Archivo::Falta,
        _ => Archivo::SinComprobar,
    }
}

/// Destino de un acceso directo. Requiere COM iniciado en el hilo.
pub(crate) fn destino_de(acceso: &Path) -> Option<PathBuf> {
    let mut ruta = [0u16; 1024];
    // SAFETY: objeto COM propio de este hilo y memoria con su tamaño real. Solo se lee el acceso.
    unsafe {
        let enlace: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        enlace.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(acceso.as_os_str()), STGM_READ).ok()?;
        enlace.GetPath(&mut ruta, std::ptr::null_mut(), 0).ok()?;
    }
    let fin = ruta.iter().position(|c| *c == 0)?;
    (fin > 0).then(|| PathBuf::from(String::from_utf16_lossy(&ruta[..fin])))
}

/// Descripción y empresa que declara un ejecutable.
fn version_de(ruta: &Path) -> Option<(String, String)> {
    let ruta = HSTRING::from(ruta.as_os_str());
    // SAFETY: se pide el tamaño y se reserva; los punteros devueltos apuntan dentro de `datos`.
    unsafe {
        let n = GetFileVersionInfoSizeW(&ruta, None);
        if n == 0 {
            return None;
        }
        let mut datos = vec![0u32; (n as usize).div_ceil(4)];
        GetFileVersionInfoW(&ruta, None, n, datos.as_mut_ptr().cast()).ok()?;
        let leer = |clave: &str| -> Option<(*const u16, usize)> {
            let (mut p, mut largo) = (std::ptr::null_mut(), 0);
            VerQueryValueW(datos.as_ptr().cast(), &HSTRING::from(clave), &mut p, &mut largo)
                .as_bool()
                .then_some((p as *const u16, largo as usize))
                .filter(|(p, n)| !p.is_null() && *n > 0)
        };
        let (idioma, _) = leer(r"\VarFileInfo\Translation")?;
        let idioma = format!("{:04x}{:04x}", *idioma, *idioma.add(1));
        let texto = |campo: &str| {
            leer(&format!(r"\StringFileInfo\{idioma}\{campo}"))
                .map(|(p, n)| String::from_utf16_lossy(std::slice::from_raw_parts(p, n)))
                .map(|t| t.trim_end_matches('\0').trim().to_string())
                .unwrap_or_default()
        };
        Some((texto("FileDescription"), texto("CompanyName")))
    }
}

/// Nombre en el idioma del usuario a partir de una referencia `@{paquete?ms-resource:…}`.
fn traducir(recurso: &str) -> Option<String> {
    if !recurso.starts_with('@') {
        return (!recurso.is_empty()).then(|| recurso.to_string());
    }
    let mut texto = [0u16; 256];
    // SAFETY: memoria de salida propia con su tamaño real.
    unsafe { SHLoadIndirectString(&HSTRING::from(recurso), &mut texto, None) }.ok()?;
    let fin = texto.iter().position(|c| *c == 0)?;
    (fin > 0).then(|| String::from_utf16_lossy(&texto[..fin]))
}

/// Ejecuta algo que necesita COM en este hilo.
pub(crate) fn con_com<T>(tarea: impl FnOnce() -> T) -> T {
    // SAFETY: se cierra en este mismo hilo, y solo si se inició aquí.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED as _) }.is_ok();
    let resultado = tarea();
    if com {
        // SAFETY: empareja la llamada anterior.
        unsafe { CoUninitialize() };
    }
    resultado
}

/// Lista completa para la ventana, por nombre.
pub fn programas() -> Vec<Programa> {
    let Ok(sid) = crate::elevacion::sid_actual() else { return Vec::new() };
    let mut lista: Vec<_> =
        con_com(|| listar(&Fuentes::de_windows(&sid), &sid).into_iter().map(describir).collect());
    lista.sort_by_key(|p| p.nombre.to_lowercase());
    lista
}

fn describir(entrada: Entrada) -> Programa {
    let ruta = match &entrada.lugar {
        Lugar::Registro { .. } => programa_de(&entrada.orden),
        Lugar::Carpeta { ruta, .. } if es_acceso(&entrada.nombre) => destino_de(ruta),
        Lugar::Carpeta { ruta, .. } => Some(ruta.clone()),
        Lugar::Paquete { .. } => None,
    };
    let archivo = match (&entrada.lugar, &ruta) {
        (Lugar::Paquete { .. }, _) => Archivo::Existe,
        (_, Some(r)) => estado_de(r),
        (_, None) => Archivo::SinComprobar,
    };
    let (descripcion, empresa) = ruta.as_deref().and_then(version_de).unwrap_or_default();
    // La descripción del programa se entiende mejor que el nombre interno, salvo si es genérica:
    // el arranque de Discord, por ejemplo, se describe como «Update».
    const GENERICAS: [&str; 6] = ["update", "updater", "launcher", "setup", "installer", "squirrel"];
    let nombre = match entrada.lugar {
        Lugar::Paquete { .. } => traducir(&entrada.recurso).unwrap_or_else(|| entrada.visible.clone()),
        Lugar::Registro { .. } if entrada.nombre == "SecurityHealth" => "Icono de Seguridad de Windows".into(),
        Lugar::Registro { .. }
            if !descripcion.is_empty() && !GENERICAS.contains(&descripcion.to_lowercase().as_str()) =>
        {
            descripcion
        }
        _ => entrada.visible.clone(),
    };
    Programa { nombre, empresa, archivo, entrada }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_el_programa_de_cada_forma_de_orden() {
        for (orden, ruta) in [
            (r#""D:\Steam\steam.exe" -silent"#, r"D:\Steam\steam.exe"),
            (r"C:\Program Files\Docker\Docker\Docker Desktop.exe", r"C:\Program Files\Docker\Docker\Docker Desktop.exe"),
            (r#"C:\Program Files\P\P.Launcher.exe "----ms:a.exe""#, r"C:\Program Files\P\P.Launcher.exe"),
            (r"C:\a.exe.d\b.exe -x", r"C:\a.exe.d\b.exe"),
            ("rundll32 algo.dll", "rundll32"),
        ] {
            assert_eq!(programa_de(orden), Some(PathBuf::from(ruta)), "{orden}");
        }
        assert!(programa_de(r"%windir%\system32\x.exe").unwrap().is_absolute());
    }

    #[test]
    fn un_disco_desconectado_no_cuenta_como_ausente() {
        let libre = ('A'..='Z').rev().map(|l| format!("{l}:\\")).find(|r| !Path::new(r).exists()).unwrap();
        assert_eq!(estado_de(&PathBuf::from(libre).join("x.exe")), Archivo::SinComprobar);
        assert_eq!(estado_de(Path::new(r"C:\no-existe-limpiador\x.exe")), Archivo::Falta);
        assert_eq!(estado_de(Path::new("rundll32")), Archivo::SinComprobar);
    }

    #[test]
    fn los_identificadores_son_estables_y_validos() {
        let a = identificador("rUsuario|Run|Steam");
        assert_eq!(a, identificador("rusuario|run|STEAM"));
        assert_ne!(a, identificador("rEquipo|Run|Steam"));
        assert!(es_identificador(&a));
        assert!(!es_identificador(r"inicio-..\..\aaaaaaaaaa") && !es_identificador("TrkWks"));
    }

    /// Identificadores que ya están en el historial de la versión 0.1.0.
    #[test]
    fn los_identificadores_guardados_no_cambian() {
        let lugar = Lugar::Registro { raiz: Raiz::Usuario, clave: RUN.into() };
        let e = Entrada::nueva(lugar, "LimpiadorPruebaInicio".into(), true, String::new(), String::new());
        assert_eq!(e.id, "inicio-95c3e88190bba29e");
        assert_eq!(identificador_con("resto", "servicio|X"), "resto-2a40a080a1a74cb1");
    }

    #[test]
    fn deduce_la_familia_de_un_paquete() {
        assert_eq!(familia_de("A.B_1.2.3.0_x64__cv1g").as_deref(), Some("A.B_cv1g"));
        assert_eq!(familia_de("raro"), None);
    }

    #[test]
    fn lee_este_equipo() {
        let sid = crate::elevacion::sid_actual().unwrap();
        let mut ids: Vec<_> = listar(&Fuentes::de_windows(&sid), &sid).into_iter().map(|e| e.id).collect();
        let total = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), total);
    }
}
