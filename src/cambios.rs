//! Desactivar y deshacer. Cada cambio guarda antes el estado exacto, así que siempre hay vuelta atrás.
//!
//! El historial de la aplicación está en `HKLM`: todos pueden leerlo, pero solo un administrador
//! puede escribirlo, de modo que un programa sin permisos no puede alterar lo que se restaurará.

use crate::catalogo::{Dato, Elemento, Mecanismo, Raiz, Regla};
use crate::inicio::{self, Fuentes, Lugar};
use crate::registro::{self, Objetivo, Sitios};
use crate::sistema::Programador;
use std::fs::{File, OpenOptions};
use std::io::{Read as _, Write as _};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{
    HANDLE,    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SERVICE_ALREADY_RUNNING, VARIANT_BOOL,
};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_DISPOSITION_INFO, FileDispositionInfo, GETFINALPATHNAMEBYHANDLE_FLAGS,
    GetFileInformationByHandle, GetFinalPathNameByHandleW, SetFileInformationByHandle,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService, CreateServiceW, DeleteService,
    ENUM_SERVICE_TYPE, SC_MANAGER_CREATE_SERVICE,
    OpenSCManagerW, OpenServiceW, QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW,
    QueryServiceStatus, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
    SERVICE_DISABLED, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START,
    SERVICE_START_TYPE, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED, StartServiceW,
};
use windows::core::{HRESULT, HSTRING, PCWSTR};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type, USERS};

type Resultado<T> = Result<T, String>;

const RUTA_HISTORIAL: &str = r"SOFTWARE\LimpiadorWindows\Historial";

fn motivo(e: &windows::core::Error) -> String {
    if e.code() == HRESULT::from(ERROR_ACCESS_DENIED) {
        "Windows no permite cambiarlo.".into()
    } else {
        e.message()
    }
}

fn no_existe(e: &windows::core::Error) -> bool {
    e.code() == HRESULT::from(ERROR_FILE_NOT_FOUND) || e.code() == HRESULT::from(ERROR_PATH_NOT_FOUND)
}

// ---- Copia del estado anterior -------------------------------------------------------------

/// Estado anterior de una pieza, suficiente para dejarla como estaba.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Copia {
    Servicio { nombre: String, inicio: u32, diferido: bool, en_marcha: bool },
    Tarea { ruta: String },
    Valor {
        raiz: Raiz,
        clave: String,
        valor: String,
        /// Cuántos tramos de la clave ya existían; los demás los creamos nosotros.
        tramos: usize,
        /// Tipo y bytes exactos, o nada si el valor no existía.
        previo: Option<(u32, Vec<u8>)>,
    },
    /// Acceso directo de una carpeta de inicio, con su contenido.
    Archivo { ruta: PathBuf, bytes: Vec<u8> },
    /// Una clave entera. Las subclaves van después de la que las contiene.
    Clave { raiz: Raiz, clave: String, contenido: Vec<Hoja> },
    /// Un servicio completo, con todo lo que guarda su clave.
    ServicioEntero { nombre: String, contenido: Vec<Hoja> },
}

fn hojas_a_texto(hojas: &[Hoja]) -> String {
    hojas.iter().map(Hoja::a_texto).collect::<Vec<_>>().join(";")
}

fn hojas_de_texto(texto: &str) -> Option<Vec<Hoja>> {
    texto.split(';').map(Hoja::de_texto).collect()
}

/// Una clave (relativa a la copiada) y sus valores: nombre, tipo y bytes exactos.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Hoja {
    clave: String,
    valores: Vec<(String, u32, Vec<u8>)>,
}

impl Hoja {
    fn a_texto(&self) -> String {
        let mut t = a_hex(self.clave.as_bytes());
        for (nombre, tipo, bytes) in &self.valores {
            t.push_str(&format!("|{}:{tipo}:{}", a_hex(nombre.as_bytes()), a_hex(bytes)));
        }
        t
    }

    fn de_texto(texto: &str) -> Option<Self> {
        let leer = |h: &str| String::from_utf8(de_hex(h)?).ok();
        let mut partes = texto.split('|');
        let clave = leer(partes.next()?)?;
        let valores = partes
            .map(|p| match p.split(':').collect::<Vec<_>>().as_slice() {
                [nombre, tipo, bytes] => Some((leer(nombre)?, tipo.parse().ok()?, de_hex(bytes)?)),
                _ => None,
            })
            .collect::<Option<_>>()?;
        Some(Self { clave, valores })
    }
}

fn a_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Copia {
    fn a_texto(&self) -> String {
        match self {
            Self::Servicio { nombre, inicio, diferido, en_marcha } => {
                format!("servicio\t{nombre}\t{inicio}\t{}\t{}", u8::from(*diferido), u8::from(*en_marcha))
            }
            Self::Tarea { ruta } => format!("tarea\t{ruta}"),
            Self::Valor { raiz, clave, valor, tramos, previo } => {
                let raiz = if *raiz == Raiz::Equipo { "equipo" } else { "usuario" };
                let previo = match previo {
                    None => "ausente".to_string(),
                    Some((tipo, bytes)) => {
                        format!("{tipo}:{}", a_hex(bytes))
                    }
                };
                format!("valor\t{raiz}\t{clave}\t{valor}\t{tramos}\t{previo}")
            }
            Self::Clave { raiz, clave, contenido } => {
                let raiz = if *raiz == Raiz::Equipo { "equipo" } else { "usuario" };
                format!("clave\t{raiz}\t{clave}\t{}", hojas_a_texto(contenido))
            }
            Self::ServicioEntero { nombre, contenido } => {
                format!("servicio-entero\t{nombre}\t{}", hojas_a_texto(contenido))
            }
            Self::Archivo { ruta, bytes } => format!("archivo\t{}\t{}", ruta.display(), a_hex(bytes)),
        }
    }

    fn de_texto(linea: &str) -> Option<Self> {
        let campos: Vec<_> = linea.split('\t').collect();
        Some(match campos.as_slice() {
            ["servicio", nombre, inicio, diferido, en_marcha] => Self::Servicio {
                nombre: (*nombre).into(),
                inicio: inicio.parse().ok()?,
                diferido: *diferido == "1",
                en_marcha: *en_marcha == "1",
            },
            ["clave", raiz, clave, hojas] => Self::Clave {
                raiz: match *raiz {
                    "equipo" => Raiz::Equipo,
                    "usuario" => Raiz::Usuario,
                    _ => return None,
                },
                clave: (*clave).into(),
                contenido: hojas_de_texto(hojas)?,
            },
            ["servicio-entero", nombre, hojas] => {
                Self::ServicioEntero { nombre: (*nombre).into(), contenido: hojas_de_texto(hojas)? }
            }
            ["archivo", ruta, hex] => Self::Archivo { ruta: ruta.into(), bytes: de_hex(hex)? },
            ["tarea", ruta] => Self::Tarea { ruta: (*ruta).into() },
            ["valor", raiz, clave, valor, tramos, previo] => Self::Valor {
                raiz: match *raiz {
                    "equipo" => Raiz::Equipo,
                    "usuario" => Raiz::Usuario,
                    _ => return None,
                },
                clave: (*clave).into(),
                valor: (*valor).into(),
                tramos: tramos.parse().ok()?,
                previo: match previo.split_once(':') {
                    None if *previo == "ausente" => None,
                    None => return None,
                    Some((tipo, hex)) => Some((tipo.parse().ok()?, de_hex(hex)?)),
                },
            },
            _ => return None,
        })
    }
}

pub(crate) fn de_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return None;
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect()
}

// ---- Servicios -----------------------------------------------------------------------------

struct Servicio(SC_HANDLE);

impl Drop for Servicio {
    fn drop(&mut self) {
        // SAFETY: identificador válido que solo se cierra aquí.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

impl Servicio {
    fn abrir(nombre: &str, permisos: u32) -> windows::core::Result<Self> {
        // SAFETY: el nombre vive durante la llamada y los identificadores se cierran al soltarse.
        unsafe {
            let gestor = Self(OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT as _)?);
            OpenServiceW(gestor.0, &HSTRING::from(nombre), permisos).map(Self)
        }
    }

    fn en_marcha(&self) -> windows::core::Result<bool> {
        let mut s = SERVICE_STATUS::default();
        // SAFETY: estructura de salida válida.
        unsafe { QueryServiceStatus(self.0, &mut s)? };
        Ok(s.dwCurrentState != SERVICE_STOPPED)
    }

    fn inicio(&self) -> windows::core::Result<SERVICE_START_TYPE> {
        let mut bytes = 0;
        // SAFETY: primero se pide el tamaño y después se usa memoria alineada de ese tamaño.
        unsafe {
            let _ = QueryServiceConfigW(self.0, None, 0, &mut bytes);
            let mut datos = vec![0u64; (bytes as usize).max(size_of::<QUERY_SERVICE_CONFIGW>()).div_ceil(8)];
            let capacidad = (datos.len() * 8) as u32;
            let config = datos.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            QueryServiceConfigW(self.0, Some(config), capacidad, &mut bytes)?;
            Ok((*config).dwStartType)
        }
    }

    fn diferido(&self) -> windows::core::Result<bool> {
        let mut datos = [0u8; size_of::<SERVICE_DELAYED_AUTO_START_INFO>()];
        let mut bytes = 0;
        // SAFETY: la memoria tiene el tamaño exacto de la estructura.
        unsafe { QueryServiceConfig2W(self.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut datos), &mut bytes)? };
        Ok(datos.iter().any(|b| *b != 0))
    }

    fn poner_inicio(&self, inicio: SERVICE_START_TYPE) -> windows::core::Result<()> {
        let nada = PCWSTR::null();
        // SAFETY: solo cambia el tipo de inicio; el resto se deja como está.
        unsafe {
            ChangeServiceConfigW(
                self.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                inicio,
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                nada,
                nada,
                None,
                nada,
                nada,
                nada,
                nada,
            )
        }
    }

    fn poner_diferido(&self, diferido: bool) -> windows::core::Result<()> {
        let info = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: diferido.into() };
        // SAFETY: la estructura corresponde al nivel pedido.
        unsafe {
            ChangeServiceConfig2W(self.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some((&raw const info).cast()))
        }
    }

    /// Pide la parada y espera un poco. Devuelve si ha terminado parado.
    fn parar(&self) -> bool {
        let mut s = SERVICE_STATUS::default();
        // SAFETY: estructura de salida válida.
        if unsafe { ControlService(self.0, SERVICE_CONTROL_STOP, &mut s) }.is_err() {
            return self.en_marcha().is_ok_and(|m| !m);
        }
        let limite = Instant::now() + Duration::from_secs(15);
        while Instant::now() < limite {
            if self.en_marcha().is_ok_and(|m| !m) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        false
    }
}

const NOTA_REINICIO: &str = "Se detendrá al reiniciar el equipo.";

fn desactivar_servicio(nombre: &str) -> windows::core::Result<Option<&'static str>> {
    Servicio::abrir(nombre, SERVICE_CHANGE_CONFIG as _)?.poner_inicio(SERVICE_DISABLED)?;
    // Parar es un extra: con el inicio deshabilitado, el servicio ya no volverá a arrancar.
    let parado = Servicio::abrir(nombre, (SERVICE_STOP | SERVICE_QUERY_STATUS) as _).is_ok_and(|s| s.parar());
    Ok((!parado).then_some(NOTA_REINICIO))
}

fn restaurar_servicio(
    nombre: &str,
    inicio: u32,
    diferido: bool,
    en_marcha: bool,
) -> windows::core::Result<Option<&'static str>> {
    let servicio = Servicio::abrir(nombre, (SERVICE_CHANGE_CONFIG | SERVICE_QUERY_CONFIG) as _)?;
    let inicio = SERVICE_START_TYPE(inicio);
    servicio.poner_inicio(inicio)?;
    // Solo si hace falta: escribirlo siempre dejaría en el registro un valor que antes no estaba.
    if inicio == SERVICE_AUTO_START && servicio.diferido()? != diferido {
        servicio.poner_diferido(diferido)?;
    }
    if !en_marcha {
        return Ok(None);
    }
    let arranque = Servicio::abrir(nombre, SERVICE_START as _)
        // SAFETY: servicio abierto con permiso de inicio y sin argumentos.
        .and_then(|s| unsafe { StartServiceW(s.0, None) });
    Ok(match arranque {
        Err(e) if e.code() != HRESULT::from(ERROR_SERVICE_ALREADY_RUNNING) => {
            Some("Windows lo iniciará cuando lo necesite o al reiniciar.")
        }
        _ => None,
    })
}

// ---- Registro ------------------------------------------------------------------------------

/// Raíz y prefijo donde está la rama pedida. El usuario se indica por su SID porque el proceso con
/// permisos puede pertenecer a otra cuenta de administrador.
fn rama(raiz: Raiz, clave: &str, sid: &str) -> (&'static Key, String) {
    match raiz {
        Raiz::Equipo => (LOCAL_MACHINE, clave.into()),
        Raiz::Usuario => (USERS, format!("{sid}\\{clave}")),
    }
}

fn leer_exacto(raiz: Raiz, clave: &str, valor: &str, sid: &str) -> windows::core::Result<Option<(u32, Vec<u8>)>> {
    let (base, ruta) = rama(raiz, clave, sid);
    match base.open(ruta).and_then(|k| k.get_value(valor)) {
        Ok(v) => Ok(Some((v.ty().into(), v.to_vec()))),
        Err(e) if no_existe(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn tramos_existentes(raiz: Raiz, clave: &str, sid: &str) -> usize {
    let partes: Vec<_> = clave.split('\\').collect();
    (1..=partes.len())
        .rev()
        .find(|n| {
            let (base, ruta) = rama(raiz, &partes[..*n].join("\\"), sid);
            base.open(ruta).is_ok()
        })
        .unwrap_or(0)
}

fn bytes_de(dato: Dato) -> (Type, Vec<u8>) {
    match dato {
        Dato::Numero(n) => (Type::U32, n.to_le_bytes().to_vec()),
        Dato::Texto(t) => (Type::String, t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()),
    }
}

fn cumple(regla: &Regla, sid: &str, ausente_es_desactivado: bool) -> windows::core::Result<bool> {
    let (tipo, bytes) = bytes_de(regla.desactivado);
    Ok(match leer_exacto(regla.raiz, regla.clave, regla.valor, sid)? {
        None => ausente_es_desactivado,
        Some((t, b)) => t == u32::from(tipo) && b == bytes,
    })
}

fn escribir_valor(raiz: Raiz, clave: &str, valor: &str, sid: &str, tipo: Type, bytes: &[u8]) -> windows::core::Result<()> {
    let (base, ruta) = rama(raiz, clave, sid);
    base.create(ruta)?.set_bytes(valor, tipo, bytes)
}

fn restaurar_valor(
    raiz: Raiz,
    clave: &str,
    valor: &str,
    tramos: usize,
    previo: Option<&(u32, Vec<u8>)>,
    sid: &str,
) -> windows::core::Result<()> {
    if let Some((tipo, bytes)) = previo {
        return escribir_valor(raiz, clave, valor, sid, Type::from(*tipo), bytes);
    }
    let (base, ruta) = rama(raiz, clave, sid);
    match base.options().read().write().open(&ruta).and_then(|k| k.remove_value(valor)) {
        Err(e) if !no_existe(&e) => return Err(e),
        _ => {}
    }
    // Quita las claves que creamos, siempre que nadie haya guardado nada en ellas.
    let partes: Vec<_> = clave.split('\\').collect();
    for n in (tramos.max(1) + 1..=partes.len()).rev() {
        let (base, ruta) = rama(raiz, &partes[..n].join("\\"), sid);
        let Ok(k) = base.open(&ruta) else { continue };
        let vacia = k.keys()?.next().is_none() && k.values()?.next().is_none();
        drop(k);
        if !vacia {
            break;
        }
        base.remove_tree(&ruta)?;
    }
    Ok(())
}

// ---- Cambio de un elemento -----------------------------------------------------------------

/// Qué hay que hacer con una pieza del registro. Las demás se desactivan o se borran.
enum Nuevo {
    NoAplica,
    Escribir(Type, Vec<u8>),
    Quitar,
}

/// Una pieza por cambiar y cómo estaba.
struct Paso {
    copia: Copia,
    nuevo: Nuevo,
}

fn copiar_valor(raiz: Raiz, clave: &str, valor: &str, sid: &str) -> windows::core::Result<Copia> {
    Ok(Copia::Valor {
        raiz,
        clave: clave.into(),
        valor: valor.into(),
        tramos: tramos_existentes(raiz, clave, sid),
        previo: leer_exacto(raiz, clave, valor, sid)?,
    })
}

fn preparar(e: &Elemento, sid: &str, programador: &Programador) -> Resultado<Vec<Paso>> {
    let error = |e: windows::core::Error| motivo(&e);
    match e.mecanismo {
        Mecanismo::Servicio(nombre) => {
            let s = Servicio::abrir(nombre, (SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS) as _).map_err(error)?;
            let inicio = s.inicio().map_err(error)?;
            if inicio == SERVICE_DISABLED {
                return Ok(Vec::new());
            }
            let copia = Copia::Servicio {
                nombre: nombre.into(),
                inicio: inicio.0,
                diferido: s.diferido().map_err(error)?,
                en_marcha: s.en_marcha().map_err(error)?,
            };
            Ok(vec![Paso { copia, nuevo: Nuevo::NoAplica }])
        }
        Mecanismo::Tareas(rutas) => {
            let mut pasos = Vec::new();
            for ruta in rutas {
                if programador.habilitada(ruta).map_err(error)? == Some(true) {
                    pasos.push(Paso { copia: Copia::Tarea { ruta: (*ruta).into() }, nuevo: Nuevo::NoAplica });
                }
            }
            Ok(pasos)
        }
        Mecanismo::Ajustes { grupos, ausente_es_desactivado } => {
            let mut pasos = Vec::new();
            for grupo in grupos {
                let mut bloqueado = false;
                for regla in *grupo {
                    bloqueado |= cumple(regla, sid, ausente_es_desactivado).map_err(error)?;
                }
                if bloqueado {
                    continue;
                }
                // La primera regla de cada grupo es la que se escribe.
                let r = &grupo[0];
                let (tipo, bytes) = bytes_de(r.desactivado);
                pasos.push(Paso {
                    copia: copiar_valor(r.raiz, r.clave, r.valor, sid).map_err(error)?,
                    nuevo: Nuevo::Escribir(tipo, bytes),
                });
            }
            Ok(pasos)
        }
    }
}

// ---- Programas de inicio -------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionInicio {
    Desactivar,
    Quitar,
}

fn preparar_inicio(e: &inicio::Entrada, accion: AccionInicio, sid: &str) -> Resultado<Vec<Paso>> {
    let error = |e: windows::core::Error| motivo(&e);
    if accion == AccionInicio::Desactivar {
        if !e.activo {
            return Ok(Vec::new());
        }
        // Las aplicaciones de Microsoft Store guardan un estado; 1 es «desactivado por el usuario».
        let (raiz, clave, valor, tipo, bytes) = match (&e.lugar, e.aprobacion()) {
            (Lugar::Paquete { clave }, _) => {
                (Raiz::Usuario, clave.clone(), "State".to_string(), Type::U32, 1u32.to_le_bytes().to_vec())
            }
            (_, Some((raiz, clave, valor))) => (raiz, clave, valor, Type::Bytes, inicio::marca_desactivado()),
            (_, None) => return Err("No se puede desactivar.".into()),
        };
        let copia = copiar_valor(raiz, &clave, &valor, sid).map_err(error)?;
        return Ok(vec![Paso { copia, nuevo: Nuevo::Escribir(tipo, bytes) }]);
    }
    if !e.se_puede_quitar() {
        return Err("Esta entrada solo se puede desactivar.".into());
    }
    let mut pasos = Vec::new();
    match &e.lugar {
        Lugar::Registro { raiz, clave } => pasos.push(Paso {
            copia: copiar_valor(*raiz, clave, &e.nombre, sid).map_err(error)?,
            nuevo: Nuevo::Quitar,
        }),
        Lugar::Carpeta { ruta, .. } => pasos.push(Paso {
            copia: Copia::Archivo { ruta: ruta.clone(), bytes: leer_acceso(ruta).map_err(error)?.1 },
            nuevo: Nuevo::NoAplica,
        }),
        Lugar::Paquete { .. } => {}
    }
    // La marca de permitido ya no tiene sentido sin la entrada.
    if let Some((raiz, clave, valor)) = e.aprobacion() {
        let copia = copiar_valor(raiz, &clave, &valor, sid).map_err(error)?;
        if matches!(&copia, Copia::Valor { previo: Some(_), .. }) {
            pasos.push(Paso { copia, nuevo: Nuevo::Quitar });
        }
    }
    Ok(pasos)
}

const MAXIMO_ACCESO: u64 = 64 * 1024;

fn fallo(texto: &str) -> windows::core::Error {
    windows::core::Error::new(HRESULT(0x8000_4005_u32 as i32), texto)
}

/// Comprueba que el archivo abierto es de verdad el de esa ruta. La carpeta de inicio la controla
/// el usuario, y un enlace podría llevar al proceso con permisos a otro sitio.
fn comprobar_sitio(f: &File, ruta: &Path) -> windows::core::Result<()> {
    let h = HANDLE(f.as_raw_handle());
    let mut real = [0u16; 1024];
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: el identificador pertenece a `f`, que sigue abierto, y las salidas son propias.
    let largo = unsafe {
        GetFileInformationByHandle(h, &mut info)?;
        GetFinalPathNameByHandleW(h, &mut real, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize
    };
    let real = String::from_utf16_lossy(real.get(..largo).unwrap_or_default()).to_lowercase();
    let pedida = ruta.to_string_lossy().to_lowercase();
    if real.trim_start_matches(r"\\?\") != pedida || info.nNumberOfLinks != 1 {
        return Err(fallo("El acceso directo no está donde debería y no se ha tocado."));
    }
    Ok(())
}

fn leer_acceso(ruta: &Path) -> windows::core::Result<(File, Vec<u8>)> {
    const BORRAR_Y_LEER: u32 = 0x0001_0000 | 0x8000_0000;
    const SIN_SEGUIR_ENLACES: u32 = 0x0020_0000;
    const COMPARTIR_LECTURA: u32 = 1;
    let mut f = OpenOptions::new()
        .access_mode(BORRAR_Y_LEER)
        .share_mode(COMPARTIR_LECTURA)
        .custom_flags(SIN_SEGUIR_ENLACES)
        .open(ruta)?;
    comprobar_sitio(&f, ruta)?;
    if f.metadata()?.len() > MAXIMO_ACCESO {
        return Err(fallo("El acceso directo es demasiado grande para guardar una copia."));
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    Ok((f, bytes))
}

fn borrar_abierto(f: &File) -> windows::core::Result<()> {
    let orden = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: la estructura corresponde a la clase pedida; se borra el archivo ya comprobado.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(f.as_raw_handle()),
            FileDispositionInfo,
            (&raw const orden).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
}

fn quitar_acceso(ruta: &Path, esperado: &[u8]) -> windows::core::Result<()> {
    let (f, bytes) = leer_acceso(ruta)?;
    if bytes != esperado {
        return Err(fallo("El acceso directo cambió mientras se quitaba y no se ha tocado."));
    }
    borrar_abierto(&f)
}

fn devolver_acceso(ruta: &Path, bytes: &[u8]) -> windows::core::Result<()> {
    const BORRAR_Y_ESCRIBIR: u32 = 0x0001_0000 | 0x4000_0000 | 0x80;
    let mut f = match OpenOptions::new().write(true).access_mode(BORRAR_Y_ESCRIBIR).create_new(true).open(ruta) {
        Ok(f) => f,
        // El programa ya lo ha vuelto a crear: se respeta el suyo.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    if let Err(e) = comprobar_sitio(&f, ruta).and_then(|()| f.write_all(bytes).map_err(Into::into)) {
        let _ = borrar_abierto(&f);
        return Err(e);
    }
    Ok(())
}

// ---- Restos del registro -------------------------------------------------------------------

const MAXIMO_CLAVE: usize = 256 * 1024;

fn copiar_hojas(raiz: Raiz, clave: &str, sid: &str) -> windows::core::Result<Vec<Hoja>> {
    fn recorrer(k: &Key, relativa: &str, hojas: &mut Vec<Hoja>, total: &mut usize) -> windows::core::Result<()> {
        let mut valores = Vec::new();
        for (nombre, v) in k.values()? {
            *total += nombre.len() + v.len();
            valores.push((nombre, v.ty().into(), v.to_vec()));
        }
        *total += relativa.len();
        if *total > MAXIMO_CLAVE {
            return Err(fallo("La clave es demasiado grande para guardar una copia."));
        }
        hojas.push(Hoja { clave: relativa.into(), valores });
        for sub in k.keys()? {
            let ruta = if relativa.is_empty() { sub.clone() } else { format!("{relativa}\\{sub}") };
            recorrer(&k.open(&sub)?, &ruta, hojas, total)?;
        }
        Ok(())
    }
    let (base, ruta) = rama(raiz, clave, sid);
    let mut contenido = Vec::new();
    recorrer(&base.open(ruta)?, "", &mut contenido, &mut 0)?;
    Ok(contenido)
}

fn copiar_clave(raiz: Raiz, clave: &str, sid: &str) -> windows::core::Result<Copia> {
    Ok(Copia::Clave { raiz, clave: clave.into(), contenido: copiar_hojas(raiz, clave, sid)? })
}

fn copiar_servicio(nombre: &str, sid: &str) -> windows::core::Result<Copia> {
    let s = Servicio::abrir(nombre, SERVICE_QUERY_STATUS as _)?;
    if s.en_marcha()? {
        return Err(fallo("El servicio está en marcha."));
    }
    let clave = format!("{}\\{nombre}", registro::SERVICIOS);
    Ok(Copia::ServicioEntero { nombre: nombre.into(), contenido: copiar_hojas(Raiz::Equipo, &clave, sid)? })
}

fn eliminar_servicio(nombre: &str) -> windows::core::Result<()> {
    const BORRAR: u32 = 0x0001_0000;
    let s = Servicio::abrir(nombre, BORRAR)?;
    // SAFETY: servicio abierto con permiso para eliminarlo.
    unsafe { DeleteService(s.0) }
}

/// Lo crea a través de Windows, para que exista sin reiniciar, y después repone cada valor.
fn devolver_servicio(nombre: &str, contenido: &[Hoja]) -> windows::core::Result<()> {
    // Si un programa lo ha vuelto a instalar, se respeta el suyo.
    if Servicio::abrir(nombre, SERVICE_QUERY_STATUS as _).is_ok() {
        return Ok(());
    }
    let danada = || fallo("La copia guardada del servicio está incompleta.");
    let raiz = contenido.iter().find(|h| h.clave.is_empty()).ok_or_else(danada)?;
    let buscar = |n: &str| raiz.valores.iter().find(|(v, ..)| v.eq_ignore_ascii_case(n)).map(|(.., b)| b.as_slice());
    let numero = |n: &str| buscar(n).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes).ok_or_else(danada);
    let texto = |n: &str| -> Option<HSTRING> {
        let letras: Vec<u16> = buscar(n)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        Some(HSTRING::from_wide(letras.split(|c| *c == 0).next().unwrap_or_default()))
    };
    // Windows guarda en memoria las dependencias, el grupo y el inicio diferido: si solo se
    // escribieran en el registro, no los tendría en cuenta hasta reiniciar.
    let lista = |n: &str| -> Vec<Vec<u16>> {
        let letras: Vec<u16> =
            buscar(n).unwrap_or_default().chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        letras.split(|c| *c == 0).filter(|t| !t.is_empty()).map(<[u16]>::to_vec).collect()
    };
    let mut dependencias = Vec::new();
    for d in lista("DependOnService") {
        dependencias.extend(d);
        dependencias.push(0);
    }
    for g in lista("DependOnGroup") {
        // Así distingue Windows un grupo de un servicio.
        dependencias.push(u16::from(b'+'));
        dependencias.extend(g);
        dependencias.push(0);
    }
    let sin_dependencias = dependencias.is_empty();
    dependencias.push(0);
    let grupo = texto("Group").filter(|g| !g.is_empty());
    let programa = texto("ImagePath").ok_or_else(danada)?;
    // Las cuentas de sistema no llevan contraseña; otras no se llegan a ofrecer.
    let cuenta = texto("ObjectName").ok_or_else(danada)?;
    let nada = PCWSTR::null();
    // SAFETY: todas las cadenas viven durante la llamada y los identificadores se cierran al soltarse.
    unsafe {
        let gestor = Servicio(OpenSCManagerW(nada, nada, SC_MANAGER_CREATE_SERVICE as _)?);
        let _servicio = Servicio(CreateServiceW(
            gestor.0,
            &HSTRING::from(nombre),
            &texto("DisplayName").unwrap_or_else(|| HSTRING::from(nombre)),
            SERVICE_QUERY_STATUS as _,
            ENUM_SERVICE_TYPE(numero("Type")?),
            SERVICE_START_TYPE(numero("Start")?),
            SERVICE_ERROR(numero("ErrorControl")?),
            &programa,
            grupo.as_ref().map_or(nada, |g| PCWSTR(g.as_ptr())),
            None,
            if sin_dependencias { nada } else { PCWSTR(dependencias.as_ptr()) },
            &cuenta,
            nada,
        )?);
    }
    if numero("DelayedAutostart").is_ok_and(|v| v != 0) {
        Servicio::abrir(nombre, SERVICE_CHANGE_CONFIG as _)?.poner_diferido(true)?;
    }
    let clave = format!("{}\\{nombre}", registro::SERVICIOS);
    for h in contenido {
        let ruta = if h.clave.is_empty() { clave.clone() } else { format!("{clave}\\{}", h.clave) };
        let k = LOCAL_MACHINE.create(ruta)?;
        for (n, tipo, bytes) in &h.valores {
            k.set_bytes(n, Type::from(*tipo), bytes)?;
        }
    }
    // Un nombre visible igual al interno puede no figurar en el original.
    if buscar("DisplayName").is_none() {
        let _ = LOCAL_MACHINE.options().read().write().open(&clave).and_then(|k| k.remove_value("DisplayName"));
    }
    Ok(())
}

fn devolver_clave(raiz: Raiz, clave: &str, contenido: &[Hoja], sid: &str) -> windows::core::Result<()> {
    let (base, ruta) = rama(raiz, clave, sid);
    // Si un programa la ha vuelto a crear, se respeta la suya.
    if base.open(&ruta).is_ok() {
        return Ok(());
    }
    for h in contenido {
        let k = base.create(if h.clave.is_empty() { ruta.clone() } else { format!("{ruta}\\{}", h.clave) })?;
        for (nombre, tipo, bytes) in &h.valores {
            k.set_bytes(nombre, Type::from(*tipo), bytes)?;
        }
    }
    Ok(())
}

fn preparar_resto(objetivo: &Objetivo, sid: &str) -> Resultado<Vec<Paso>> {
    let copia = match objetivo {
        Objetivo::Clave { raiz, clave } => copiar_clave(*raiz, clave, sid),
        Objetivo::Valor { raiz, clave, valor } => copiar_valor(*raiz, clave, valor, sid),
        Objetivo::Acceso(ruta) => {
            leer_acceso(ruta).map(|(_, bytes)| Copia::Archivo { ruta: ruta.clone(), bytes })
        }
        Objetivo::Servicio(nombre) => copiar_servicio(nombre, sid),
    };
    Ok(vec![Paso { copia: copia.map_err(|e| motivo(&e))?, nuevo: Nuevo::Quitar }])
}

// ---- Ejecución de los pasos ----------------------------------------------------------------

fn quitar_valor(raiz: Raiz, clave: &str, valor: &str, sid: &str) -> windows::core::Result<()> {
    let (base, ruta) = rama(raiz, clave, sid);
    base.options().read().write().open(ruta)?.remove_value(valor)
}

fn poner_tarea(programador: &Programador, ruta: &str, habilitada: bool) -> windows::core::Result<()> {
    // SAFETY: interfaz COM válida en este hilo.
    programador.tarea(ruta).and_then(|t| unsafe { t.SetEnabled(VARIANT_BOOL::from(habilitada)) })
}

fn hacer(paso: &Paso, sid: &str, programador: &Programador) -> windows::core::Result<Option<&'static str>> {
    match (&paso.copia, &paso.nuevo) {
        (Copia::Servicio { nombre, .. }, _) => desactivar_servicio(nombre),
        (Copia::Tarea { ruta }, _) => poner_tarea(programador, ruta, false).map(|()| None),
        (Copia::ServicioEntero { nombre, .. }, _) => eliminar_servicio(nombre).map(|()| None),
        (Copia::Clave { raiz, clave, .. }, _) => {
            let (base, ruta) = rama(*raiz, clave, sid);
            base.remove_tree(ruta).map(|()| None)
        }
        (Copia::Archivo { ruta, bytes }, _) => quitar_acceso(ruta, bytes).map(|()| None),
        (Copia::Valor { raiz, clave, valor, .. }, Nuevo::Escribir(tipo, bytes)) => {
            escribir_valor(*raiz, clave, valor, sid, *tipo, bytes).map(|()| None)
        }
        (Copia::Valor { raiz, clave, valor, .. }, Nuevo::Quitar) => {
            quitar_valor(*raiz, clave, valor, sid).map(|()| None)
        }
        (Copia::Valor { .. }, Nuevo::NoAplica) => Ok(None),
    }
}

/// Restaura todas las piezas, aunque alguna falle, y cuenta lo que haya ocurrido.
fn restaurar(copias: &[Copia], sid: &str, programador: &Programador) -> Resultado<Option<&'static str>> {
    let (mut errores, mut nota) = (Vec::new(), None);
    for copia in copias.iter().rev() {
        let hecho = match copia {
            Copia::Servicio { nombre, inicio, diferido, en_marcha } => {
                restaurar_servicio(nombre, *inicio, *diferido, *en_marcha)
            }
            Copia::ServicioEntero { nombre, contenido } => devolver_servicio(nombre, contenido).map(|()| None),
            Copia::Clave { raiz, clave, contenido } => devolver_clave(*raiz, clave, contenido, sid).map(|()| None),
            Copia::Archivo { ruta, bytes } => devolver_acceso(ruta, bytes).map(|()| None),
            Copia::Tarea { ruta } => match poner_tarea(programador, ruta, true) {
                // Si Windows ha retirado la tarea, no queda nada que restaurar.
                Err(e) if no_existe(&e) => Ok(Some("Alguna tarea ya no existe en Windows.")),
                otro => otro.map(|()| None),
            },
            Copia::Valor { raiz, clave, valor, tramos, previo } => {
                restaurar_valor(*raiz, clave, valor, *tramos, previo.as_ref(), sid).map(|()| None)
            }
        };
        match hecho {
            Ok(n) => nota = nota.or(n),
            Err(e) => errores.push(motivo(&e)),
        }
    }
    if errores.is_empty() { Ok(nota) } else { Err(errores.join(" ")) }
}

// ---- Historial -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacion {
    /// Se guardó la copia, pero el cambio no llegó a confirmarse. Se puede deshacer.
    Pendiente,
    Aplicado,
    Deshecho,
    /// No se pudo aplicar y se dejó como estaba.
    Fallido,
}

impl Situacion {
    const TODAS: [(Self, &str); 4] = [
        (Self::Pendiente, "pendiente"),
        (Self::Aplicado, "aplicado"),
        (Self::Deshecho, "deshecho"),
        (Self::Fallido, "fallido"),
    ];

    fn clave(self) -> &'static str {
        Self::TODAS.iter().find(|(s, _)| *s == self).map_or("pendiente", |(_, t)| t)
    }
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub operacion: String,
    pub id: String,
    /// Nombre guardado para lo que no está en el catálogo.
    pub nombre: String,
    /// La entrada se quitó, en lugar de solo desactivarse.
    pub quitado: bool,
    pub situacion: Situacion,
    /// Segundos desde 1970, en UTC.
    pub fecha: u64,
    pub nota: String,
    pub error: String,
}

impl Entrada {
    pub fn se_puede_deshacer(&self) -> bool {
        matches!(self.situacion, Situacion::Aplicado | Situacion::Pendiente)
    }

    pub fn referencia(&self) -> String {
        format!("{}/{}", self.operacion, self.id)
    }
}

pub struct Historial {
    raiz: &'static Key,
    ruta: String,
}

impl Historial {
    pub fn del_equipo() -> Self {
        Self { raiz: LOCAL_MACHINE, ruta: RUTA_HISTORIAL.into() }
    }

    /// Historial aparte para las pruebas.
    pub fn de_prueba(equipo: bool, ruta: &str) -> Self {
        Self { raiz: if equipo { LOCAL_MACHINE } else { CURRENT_USER }, ruta: ruta.into() }
    }

    /// De la más reciente a la más antigua.
    pub fn leer(&self) -> Resultado<Vec<Entrada>> {
        let error = |e: windows::core::Error| format!("No se pudo leer el historial. {}", e.message());
        let base = match self.raiz.open(&self.ruta) {
            Ok(k) => k,
            Err(e) if no_existe(&e) => return Ok(Vec::new()),
            Err(e) => return Err(error(e)),
        };
        let mut entradas = Vec::new();
        for operacion in base.keys().map_err(error)? {
            let clave = base.open(&operacion).map_err(error)?;
            for id in clave.keys().map_err(error)? {
                let k = clave.open(&id).map_err(error)?;
                let texto = |n: &str| k.get_string(n).unwrap_or_default();
                let guardada = texto("Situacion");
                entradas.push(Entrada {
                    situacion: Situacion::TODAS
                        .iter()
                        .find(|(_, t)| *t == guardada)
                        .map_or(Situacion::Pendiente, |(s, _)| *s),
                    fecha: k.get_u64("Fecha").unwrap_or_default(),
                    nombre: texto("Nombre"),
                    quitado: texto("Accion") == "quitar",
                    nota: texto("Nota"),
                    error: texto("Error"),
                    operacion: operacion.clone(),
                    id,
                });
            }
        }
        entradas.sort_by(|a, b| b.operacion.cmp(&a.operacion).then_with(|| a.id.cmp(&b.id)));
        Ok(entradas)
    }

    /// Desactiva los elementos. El resultado de cada uno queda en el historial; solo devuelve error
    /// si no se puede guardar la copia, y en ese caso no se cambia nada más.
    pub fn aplicar(&self, operacion: &str, sid: &str, elementos: &[&Elemento]) -> Resultado<()> {
        let programador = Programador::abrir();
        for e in elementos {
            let pasos = preparar(e, sid, &programador);
            self.ejecutar(operacion, sid, e.id, e.nombre, false, pasos, &programador)?;
        }
        Ok(())
    }

    /// Desactiva o quita programas de inicio. Las entradas se buscan de nuevo aquí: del encargo solo
    /// se usa el identificador.
    pub fn cambiar_inicio(
        &self,
        operacion: &str,
        sid: &str,
        accion: AccionInicio,
        ids: &[String],
        fuentes: &Fuentes,
    ) -> Resultado<()> {
        let programador = Programador::abrir();
        for e in inicio::listar(fuentes, sid).iter().filter(|e| ids.contains(&e.id)) {
            let pasos = preparar_inicio(e, accion, sid);
            self.ejecutar(operacion, sid, &e.id, &e.visible, accion == AccionInicio::Quitar, pasos, &programador)?;
        }
        Ok(())
    }

    /// Quita entradas rotas. Se buscan de nuevo aquí, así que si algo ha reaparecido no se toca.
    pub fn quitar_restos(&self, operacion: &str, sid: &str, ids: &[String], sitios: &Sitios) -> Resultado<()> {
        let restos = inicio::con_com(|| registro::buscar(sitios, sid));
        let programador = Programador::abrir();
        for r in restos.iter().filter(|r| ids.contains(&r.id)) {
            let pasos = preparar_resto(&r.objetivo, sid);
            self.ejecutar(operacion, sid, &r.id, &r.nombre, true, pasos, &programador)?;
        }
        Ok(())
    }

    #[expect(clippy::too_many_arguments, reason = "son los datos de una única entrada del historial")]
    fn ejecutar(
        &self,
        operacion: &str,
        sid: &str,
        id: &str,
        nombre: &str,
        quitar: bool,
        pasos: Resultado<Vec<Paso>>,
        programador: &Programador,
    ) -> Resultado<()> {
            let sin_copia = |e: windows::core::Error| format!("No se pudo guardar la copia. {}", e.message());
            let (pasos, fallo) = match pasos {
                Ok(p) if p.is_empty() => return Ok(()),
                Ok(p) => (p, None),
                Err(m) => (Vec::new(), Some(m)),
            };
            let copias: Vec<Copia> = pasos.iter().map(|p| p.copia.clone()).collect();
            // Una copia que no se pueda volver a leer no sirve: mejor no cambiar nada.
            let (copias, pasos, fallo) = if copias.iter().all(|c| Copia::de_texto(&c.a_texto()).as_ref() == Some(c)) {
                (copias, pasos, fallo)
            } else {
                (Vec::new(), Vec::new(), Some("No se puede guardar una copia exacta.".to_string()))
            };
            let k = self.raiz.create(format!("{}\\{operacion}\\{}", self.ruta, id)).map_err(sin_copia)?;
            let lineas: Vec<String> = copias.iter().map(Copia::a_texto).collect();
            k.set_string("Situacion", Situacion::Pendiente.clave()).map_err(sin_copia)?;
            k.set_u64("Fecha", ahora()).map_err(sin_copia)?;
            k.set_string("Sid", sid).map_err(sin_copia)?;
            k.set_string("Nombre", nombre).map_err(sin_copia)?;
            k.set_string("Accion", if quitar { "quitar" } else { "desactivar" }).map_err(sin_copia)?;
            if !lineas.is_empty() {
                k.set_multi_string("Copia", &lineas.iter().map(String::as_str).collect::<Vec<_>>()).map_err(sin_copia)?;
            }
            if let Some(m) = fallo {
                k.set_string("Error", m).map_err(sin_copia)?;
                k.set_string("Situacion", Situacion::Fallido.clave()).map_err(sin_copia)?;
                return Ok(());
            }

            let mut nota = None;
            let mut situacion = Situacion::Aplicado;
            for (i, paso) in pasos.iter().enumerate() {
                match hacer(paso, sid, programador) {
                    Ok(n) => nota = nota.or(n),
                    Err(e) => {
                        // Todo o nada: se deshace lo que ya se había cambiado de este elemento. La
                        // pieza que falló no llegó a cambiar; se limpia por si quedó algo a medias.
                        let _ = restaurar(&copias[i..=i], sid, programador);
                        let error = match restaurar(&copias[..i], sid, programador) {
                            Ok(_) => {
                                situacion = Situacion::Fallido;
                                motivo(&e)
                            }
                            Err(m) => {
                                situacion = Situacion::Pendiente;
                                format!("{} Además, no se pudo dejar todo como estaba. {m}", motivo(&e))
                            }
                        };
                        let _ = k.set_string("Error", error);
                        break;
                    }
                }
            }
            if situacion == Situacion::Aplicado && let Some(n) = nota {
                let _ = k.set_string("Nota", n);
            }
            k.set_string("Situacion", situacion.clave()).map_err(sin_copia)?;
        Ok(())
    }

    /// Deja cada elemento como estaba. Las referencias tienen la forma `operación/elemento`.
    pub fn deshacer(&self, referencias: &[(String, String)]) -> Resultado<()> {
        let programador = Programador::abrir();
        for (operacion, id) in referencias {
            let error = |e: windows::core::Error| format!("No se pudo usar el historial. {}", e.message());
            let ruta = format!("{}\\{operacion}\\{id}", self.ruta);
            let k = self.raiz.options().read().write().open(ruta).map_err(error)?;
            let situacion = k.get_string("Situacion").map_err(error)?;
            if situacion != Situacion::Aplicado.clave() && situacion != Situacion::Pendiente.clave() {
                continue;
            }
            let sid = k.get_string("Sid").map_err(error)?;
            let copias: Option<Vec<Copia>> =
                k.get_multi_string("Copia").map_err(error)?.iter().map(|l| Copia::de_texto(l)).collect();
            let hecho = copias
                .ok_or_else(|| "La copia guardada está dañada.".to_string())
                .and_then(|c| restaurar(&c, &sid, &programador));
            match hecho {
                Ok(nota) => {
                    k.set_string("Nota", nota.unwrap_or_default()).map_err(error)?;
                    k.set_string("Error", "").map_err(error)?;
                    k.set_string("Situacion", Situacion::Deshecho.clave()).map_err(error)?;
                }
                Err(m) => k.set_string("Error", m).map_err(error)?,
            }
        }
        Ok(())
    }

    /// Borra este historial. Solo lo usan las pruebas.
    pub fn borrar_prueba(self) -> windows::core::Result<()> {
        assert!(self.ruta != RUTA_HISTORIAL, "el historial real no se borra");
        self.raiz.remove_tree(&self.ruta)
    }
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Identificador que ordena las operaciones por fecha.
pub fn nueva_operacion() -> String {
    format!("{:015}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::catalogo::{Categoria, Riesgo};
    use crate::elevacion::sid_actual;
    use std::os::windows::process::CommandExt;

    const BASE: &str = r"Software\LimpiadorWindowsPruebas";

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

    fn referencias(h: &Historial) -> Vec<(String, String)> {
        h.leer().unwrap().into_iter().map(|e| (e.operacion, e.id)).collect()
    }

    #[test]
    fn las_copias_se_leen_igual_que_se_escriben() {
        for c in [
            Copia::Servicio { nombre: "X".into(), inicio: 2, diferido: true, en_marcha: false },
            Copia::Tarea { ruta: r"\A b\C".into() },
            Copia::Archivo { ruta: r"C:\A b\ñ.lnk".into(), bytes: vec![0, 9, 255] },
            Copia::Clave {
                raiz: Raiz::Usuario,
                clave: r"A\B".into(),
                contenido: vec![
                    Hoja { clave: String::new(), valores: vec![(String::new(), 1, vec![0]), ("a|b:c;\t".into(), 3, vec![])] },
                    Hoja { clave: "Sub".into(), valores: vec![] },
                ],
            },
            Copia::Valor { raiz: Raiz::Equipo, clave: r"A\B".into(), valor: "V".into(), tramos: 1, previo: None },
            Copia::Valor {
                raiz: Raiz::Usuario,
                clave: "A".into(),
                valor: "V".into(),
                tramos: 1,
                previo: Some((3, vec![0, 255, 16])),
            },
        ] {
            assert_eq!(Copia::de_texto(&c.a_texto()), Some(c));
        }
        assert_eq!(Copia::de_texto("servicio\tX"), None);
        assert_eq!(Copia::de_texto("valor\tequipo\tA\tV\t1\tbasura"), None);
    }

    /// Copias guardadas por la versión 0.1.0. Si esto falla, los cambios ya hechos no se podrían deshacer.
    #[test]
    fn el_formato_guardado_no_cambia() {
        for linea in [
            "servicio\tTrkWks\t2\t0\t1",
            "tarea\t\\Microsoft\\Windows\\Feedback\\Siuf\\DmClient",
            "valor\tequipo\tSOFTWARE\\Microsoft\\appDiagnostics\tValue\t7\t1:41006c006c006f0077000000",
            "valor\tusuario\tSOFTWARE\\Run\tX\t7\tausente",
            "archivo\tC:\\A b\\x.lnk\t00ff",
            "clave\tusuario\tA\\B\t|56:1:4100;537562",
            "servicio-entero\tX\t|54797065:4:10000000;506172616d6574657273",
        ] {
            assert_eq!(Copia::de_texto(linea).map(|c| c.a_texto()).as_deref(), Some(linea));
        }
        let situaciones = Situacion::TODAS.map(|(_, t)| t);
        assert_eq!(situaciones, ["pendiente", "aplicado", "deshecho", "fallido"]);
        assert_eq!(RUTA_HISTORIAL, r"SOFTWARE\LimpiadorWindows\Historial");
    }

    #[test]
    fn el_registro_vuelve_exactamente_a_como_estaba() {
        let z = Zona::nueva("registro");
        let sid = sid_actual().unwrap();
        let k = CURRENT_USER.create(format!("{}\\Existe", z.0)).unwrap();
        k.set_u32("Numero", 7).unwrap();
        k.set_expand_string("Texto", "%TEMP%").unwrap();
        let e = elemento("p", ajustes(vec![
            z.regla("Existe", "Numero", Dato::Numero(0)),
            z.regla("Existe", "Texto", Dato::Texto("Deny")),
            z.regla("Existe", "NoEstaba", Dato::Numero(1)),
            z.regla(r"Nueva\Dentro", "V", Dato::Numero(1)),
        ]));
        let h = z.historial();
        h.aplicar("1", &sid, &[&e]).unwrap();
        assert_eq!(h.leer().unwrap()[0].situacion, Situacion::Aplicado);
        assert_eq!(k.get_u32("Numero").unwrap(), 0);
        assert_eq!(k.get_string("Texto").unwrap(), "Deny");
        assert_eq!(CURRENT_USER.open(format!(r"{}\Nueva\Dentro", z.0)).unwrap().get_u32("V").unwrap(), 1);

        h.deshacer(&referencias(&h)).unwrap();
        assert_eq!(h.leer().unwrap()[0].situacion, Situacion::Deshecho);
        assert_eq!(k.get_u32("Numero").unwrap(), 7);
        assert_eq!(k.get_type("Texto").unwrap(), Type::ExpandString);
        assert!(k.get_value("NoEstaba").is_err(), "el valor que no existía debe desaparecer");
        assert!(CURRENT_USER.open(format!(r"{}\Nueva", z.0)).is_err(), "las claves creadas deben desaparecer");
    }

    #[test]
    fn no_borra_claves_donde_otro_ha_guardado_algo() {
        let z = Zona::nueva("ajena");
        let sid = sid_actual().unwrap();
        let e = elemento("p", ajustes(vec![z.regla(r"Nueva\Dentro", "V", Dato::Numero(1))]));
        let h = z.historial();
        h.aplicar("1", &sid, &[&e]).unwrap();
        let k = CURRENT_USER.create(format!(r"{}\Nueva\Dentro", z.0)).unwrap();
        k.set_u32("DeOtro", 5).unwrap();
        h.deshacer(&referencias(&h)).unwrap();
        assert!(k.get_value("V").is_err());
        assert_eq!(k.get_u32("DeOtro").unwrap(), 5);
    }

    #[test]
    fn lo_que_ya_esta_desactivado_no_se_toca() {
        let z = Zona::nueva("repetido");
        let sid = sid_actual().unwrap();
        let e = elemento("p", ajustes(vec![z.regla("K", "V", Dato::Numero(1))]));
        let h = z.historial();
        h.aplicar("1", &sid, &[&e]).unwrap();
        h.aplicar("2", &sid, &[&e]).unwrap();
        assert_eq!(h.leer().unwrap().len(), 1);
    }

    #[test]
    fn si_una_pieza_falla_se_restaura_el_elemento_entero() {
        let z = Zona::nueva("fallo");
        let sid = sid_actual().unwrap();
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
        let e = elemento("p", ajustes(vec![z.regla("K", "V", Dato::Numero(1)), prohibida]));
        let h = z.historial();
        h.aplicar("1", &sid, &[&e]).unwrap();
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
        let sid = sid_actual().unwrap();
        let rutas: &'static [&'static str] = vec![&*tarea.0.clone().leak(), r"\LimpiadorWindowsNoExiste"].leak();
        let e = elemento("p", Mecanismo::Tareas(rutas));
        let h = z.historial();
        let programador = Programador::abrir();
        assert_eq!(programador.habilitada(&tarea.0).unwrap(), Some(true));
        h.aplicar("1", &sid, &[&e]).unwrap();
        assert_eq!(h.leer().unwrap()[0].error, "");
        assert_eq!(programador.habilitada(&tarea.0).unwrap(), Some(false));
        h.deshacer(&referencias(&h)).unwrap();
        assert_eq!(programador.habilitada(&tarea.0).unwrap(), Some(true));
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
        };
        let h = z.historial();
        let lista = || inicio::listar(&fuentes, &sid);
        let id = |n: &str| lista().into_iter().find(|e| e.nombre == n).unwrap().id;
        let (uno, dos) = (id("Uno.lnk"), id("Dos"));

        h.cambiar_inicio("1", &sid, AccionInicio::Desactivar, std::slice::from_ref(&dos), &fuentes).unwrap();
        assert_eq!(lista().iter().filter(|e| !e.activo).map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["Dos"]);
        let programa = id("programa.exe");
        h.cambiar_inicio("2", &sid, AccionInicio::Quitar, &[uno.clone(), dos.clone(), programa.clone()], &fuentes).unwrap();
        assert_eq!(lista().iter().map(|e| e.nombre.as_str()).collect::<Vec<_>>(), ["Tres", "programa.exe"]);
        let e = h.leer().unwrap();
        assert!(e.iter().any(|e| e.id == dos && e.quitado && e.nombre == "Dos"));
        assert_eq!(e.iter().find(|e| e.id == programa).unwrap().situacion, Situacion::Fallido, "no es un acceso directo");

        // Del más reciente al más antiguo, como hace la ventana.
        h.deshacer(&referencias(&h)).unwrap();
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
        CURRENT_USER.create(clave(r"Son\App\Aviso\.Current")).unwrap().set_string("", r"C:\no-existe-limpiador\a.wav").unwrap();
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
        let nombres = || {
            let mut n: Vec<_> = registro::buscar(&sitios, &sid).into_iter().map(|r| r.nombre).collect();
            n.sort();
            n
        };
        assert_eq!(nombres(), ["Aviso", "Roto", "vieja.chm", "x.exe", "x.exe"]);
        // Windows no garantiza el orden de los valores, así que se comparan ordenados.
        let foto = || {
            let Copia::Clave { mut contenido, .. } = copiar_clave(Raiz::Usuario, z.0, &sid).unwrap() else { panic!() };
            for h in &mut contenido {
                h.valores.sort();
            }
            contenido
        };
        let antes = foto();
        let ids: Vec<_> = registro::buscar(&sitios, &sid).into_iter().map(|r| r.id).collect();
        let h = Historial::de_prueba(false, &format!("{BASE}\\historial-restos-{}", std::process::id()));
        h.quitar_restos("1", &sid, &ids, &sitios).unwrap();
        assert!(h.leer().unwrap().iter().all(|e| e.situacion == Situacion::Aplicado && e.quitado));
        assert!(nombres().is_empty());
        assert!(CURRENT_USER.open(clave(r"Un\Vivo")).is_ok() && CURRENT_USER.open(clave(r"Rutas\cmd.exe")).is_ok());
        assert_eq!(dll.values().unwrap().count(), 1);
        h.deshacer(&referencias(&h)).unwrap();
        assert_eq!(foto(), antes, "todo queda byte a byte como estaba");
        h.borrar_prueba().unwrap();
    }

    #[test]
    fn no_quita_un_acceso_con_mas_de_un_nombre() {
        let carpeta = std::env::temp_dir().join(format!("limpiador-prueba-doble-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let carpeta = PathBuf::from(std::fs::canonicalize(carpeta).unwrap().to_string_lossy().trim_start_matches(r"\\?\"));
        std::fs::write(carpeta.join("original.txt"), b"x").unwrap();
        std::fs::hard_link(carpeta.join("original.txt"), carpeta.join("trampa.lnk")).unwrap();
        assert!(leer_acceso(&carpeta.join("trampa.lnk")).is_err());
        assert!(carpeta.join("trampa.lnk").exists());
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
