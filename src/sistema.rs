//! Lectura del estado real de Windows. Este módulo no escribe nada: los cambios están en `cambios`.

use crate::catalogo::{CATALOGO, Dato, Elemento, Mecanismo, Raiz, Regla};
use std::ffi::c_void;
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SUCCESS, FILETIME, SYSTEMTIME,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_DWORD, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    RegGetValueW,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUSW, EnumDependentServicesW, OpenSCManagerW, OpenServiceW,
    QUERY_SERVICE_CONFIGW, QueryServiceConfigW, QueryServiceStatusEx, SC_HANDLE, SC_MANAGER_CONNECT,
    SC_STATUS_PROCESS_INFO, SERVICE_ACTIVE, SERVICE_AUTO_START, SERVICE_DEMAND_START, SERVICE_DISABLED,
    SERVICE_ENUMERATE_DEPENDENTS, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS,
    SERVICE_STOPPED,
};
use windows::Win32::System::TaskScheduler::{IRegisteredTask, ITaskFolder, ITaskService, TASK_STATE_DISABLED, TaskScheduler};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, HRESULT, HSTRING, PCWSTR, PWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    /// En ejecución, programado o permitido.
    Activo,
    /// Parado ahora, pero Windows puede iniciarlo.
    Detenido,
    Desactivado,
    /// Windows no ha dejado leerlo.
    SinDatos,
}

/// Lo que se ha leído de un elemento del catálogo.
#[derive(Clone, Debug)]
pub struct Lectura {
    pub elemento: &'static Elemento,
    pub estado: Estado,
    /// Estado en palabras: «Activo», «Bloqueado en parte»…
    pub texto: String,
    /// Pares título-valor para el modo avanzado.
    pub tecnico: Vec<(&'static str, String)>,
}

/// Lee todo el catálogo. Los elementos que no existen en este equipo no aparecen.
pub fn leer() -> Result<Vec<Lectura>, String> {
    let servicios = GestorServicios::abrir().map_err(|e| format!("No se pudo consultar los servicios. {}", e.message()))?;
    let tareas = Programador::abrir();
    Ok(CATALOGO
        .iter()
        .filter_map(|e| match e.mecanismo {
            Mecanismo::Servicio(nombre) => servicios.leer(e, nombre),
            Mecanismo::Tareas(rutas) => leer_tareas(e, rutas, &tareas),
            Mecanismo::Ajustes { grupos, ausente_es_desactivado } => {
                Some(leer_ajustes(e, grupos, ausente_es_desactivado))
            }
        })
        .collect())
}

/// Fecha y hora locales de un instante UTC en segundos.
pub fn fecha_local(segundos: u64) -> String {
    // FILETIME cuenta en unidades de 100 ns desde 1601.
    let t = (segundos + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: estructuras de entrada y salida válidas.
    let hecho = unsafe {
        FileTimeToSystemTime(&ft, &mut utc).and_then(|()| SystemTimeToTzSpecificLocalTime(None, &utc, &mut local))
    };
    if hecho.is_err() {
        return String::new();
    }
    format!("{:02}/{:02}/{} a las {:02}:{:02}", local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute)
}

// ---- Servicios -----------------------------------------------------------------------------

struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: el identificador es válido y solo se cierra aquí.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

struct GestorServicios(Handle);

/// Memoria alineada para las estructuras de longitud variable del Administrador de servicios.
fn memoria(bytes: u32) -> Vec<u64> {
    vec![0; (bytes as usize).div_ceil(8)]
}

fn texto(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Windows devuelve cadenas terminadas en nulo dentro de la memoria reservada.
    unsafe { p.to_string() }.unwrap_or_default()
}

impl GestorServicios {
    fn abrir() -> windows::core::Result<Self> {
        // SAFETY: parámetros nulos permitidos; solo se pide permiso para conectar.
        unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT as _) }.map(|h| Self(Handle(h)))
    }

    fn leer(&self, elemento: &'static Elemento, nombre: &str) -> Option<Lectura> {
        let nombre_ancho = HSTRING::from(nombre);
        // SAFETY: el gestor está abierto y el nombre vive durante la llamada.
        let abrir = |permisos: u32| unsafe { OpenServiceW(self.0.0, &nombre_ancho, permisos) };
        let basicos = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
        // Algunos servicios no dejan consultar sus dependientes a un usuario normal.
        let abierto = abrir(basicos | SERVICE_ENUMERATE_DEPENDENTS).or_else(|e| {
            if e.code() == HRESULT::from(ERROR_ACCESS_DENIED) { abrir(basicos) } else { Err(e) }
        });
        let servicio = match abierto {
            Ok(h) => Handle(h),
            Err(e) if e.code() == HRESULT::from(ERROR_SERVICE_DOES_NOT_EXIST) => return None,
            Err(e) => return Some(sin_datos(elemento, nombre, &e)),
        };
        match Self::consultar(&servicio, nombre) {
            Ok((estado, en_marcha, tecnico)) => {
                let texto = match estado {
                    Estado::Activo => "Activo",
                    Estado::Detenido => "Detenido",
                    _ if en_marcha => "Se detendrá al reiniciar",
                    _ => "Desactivado",
                };
                Some(Lectura { elemento, estado, texto: texto.into(), tecnico })
            }
            // Clave incompleta: el servicio figura en el registro, pero no está instalado del todo.
            Err(e) if e.code() == HRESULT::from(ERROR_FILE_NOT_FOUND) => None,
            Err(e) => Some(sin_datos(elemento, nombre, &e)),
        }
    }

    fn consultar(
        servicio: &Handle,
        nombre: &str,
    ) -> windows::core::Result<(Estado, bool, Vec<(&'static str, String)>)> {
        let mut proceso = SERVICE_STATUS_PROCESS::default();
        let mut bytes = 0;
        // SAFETY: la memoria coincide con el tamaño de la estructura y es de tipos simples.
        unsafe {
            let destino = std::slice::from_raw_parts_mut(
                (&raw mut proceso).cast::<u8>(),
                size_of::<SERVICE_STATUS_PROCESS>(),
            );
            QueryServiceStatusEx(servicio.0, SC_STATUS_PROCESS_INFO, Some(destino), &mut bytes)?;
        }

        bytes = 0;
        // SAFETY: la primera llamada solo pregunta el tamaño; la segunda usa memoria de ese tamaño.
        let (inicio, ruta, visible) = unsafe {
            let _ = QueryServiceConfigW(servicio.0, None, 0, &mut bytes);
            let mut datos = memoria(bytes.max(size_of::<QUERY_SERVICE_CONFIGW>() as u32));
            let capacidad = (datos.len() * 8) as u32;
            let config = datos.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            QueryServiceConfigW(servicio.0, Some(config), capacidad, &mut bytes)?;
            let c = &*config;
            (c.dwStartType, texto(c.lpBinaryPathName), texto(c.lpDisplayName))
        };

        // Un servicio deshabilitado que sigue en marcha ya no volverá a arrancar.
        let estado = if inicio == SERVICE_DISABLED {
            Estado::Desactivado
        } else if proceso.dwCurrentState == SERVICE_STOPPED {
            Estado::Detenido
        } else {
            Estado::Activo
        };
        let inicio = match inicio {
            SERVICE_AUTO_START => "Automático",
            SERVICE_DEMAND_START => "Manual",
            SERVICE_DISABLED => "Deshabilitado",
            _ => "Otro",
        };
        let dependientes = match Self::dependientes_activos(servicio) {
            Ok(d) if d.is_empty() => "Ninguno".to_string(),
            Ok(d) => d.join(", "),
            Err(_) => "No se pudo consultar".to_string(),
        };
        Ok((
            estado,
            proceso.dwCurrentState != SERVICE_STOPPED,
            vec![
                ("Servicio", format!("{nombre} ({visible})")),
                ("Tipo de inicio", inicio.into()),
                ("Servicios activos que dependen de él", dependientes),
                ("Ruta", ruta),
            ],
        ))
    }

    fn dependientes_activos(servicio: &Handle) -> windows::core::Result<Vec<String>> {
        let (mut bytes, mut total) = (0, 0);
        // SAFETY: igual que en la configuración, primero el tamaño y después los datos.
        unsafe {
            if EnumDependentServicesW(servicio.0, SERVICE_ACTIVE, None, 0, &mut bytes, &mut total).is_ok() {
                return Ok(Vec::new());
            }
            let mut datos = memoria(bytes);
            let capacidad = (datos.len() * 8) as u32;
            let lista = datos.as_mut_ptr().cast::<ENUM_SERVICE_STATUSW>();
            EnumDependentServicesW(servicio.0, SERVICE_ACTIVE, Some(lista), capacidad, &mut bytes, &mut total)?;
            Ok(std::slice::from_raw_parts(lista, total as usize).iter().map(|s| texto(s.lpDisplayName)).collect())
        }
    }
}

fn sin_datos(elemento: &'static Elemento, nombre: &str, error: &windows::core::Error) -> Lectura {
    Lectura {
        elemento,
        estado: Estado::SinDatos,
        texto: "Sin datos".into(),
        tecnico: vec![("Nombre técnico", nombre.into()), ("Error", error.message())],
    }
}

// ---- Tareas programadas --------------------------------------------------------------------

struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: solo existe si CoInitializeEx tuvo éxito en este mismo hilo.
        unsafe { CoUninitialize() };
    }
}

pub(crate) struct Programador {
    // El orden importa: la carpeta debe liberarse antes de cerrar COM.
    raiz: windows::core::Result<ITaskFolder>,
    _com: Option<Com>,
}

impl Programador {
    pub(crate) fn abrir() -> Self {
        // SAFETY: COM se inicia en este hilo y se cierra al soltar `_com`.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok().then_some(Com);
        // SAFETY: conexión local estándar con parámetros vacíos.
        let raiz = unsafe {
            CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER).and_then(|s| {
                let vacio = VARIANT::default();
                s.Connect(&vacio, &vacio, &vacio, &vacio)?;
                s.GetFolder(&BSTR::from("\\"))
            })
        };
        Self { raiz, _com: com }
    }

    pub(crate) fn tarea(&self, ruta: &str) -> windows::core::Result<IRegisteredTask> {
        let raiz = self.raiz.as_ref().map_err(Clone::clone)?;
        // SAFETY: interfaz COM válida en este hilo.
        unsafe { raiz.GetTask(&BSTR::from(ruta)) }
    }

    /// `None` si la tarea no existe; en otro caso, si está habilitada.
    pub(crate) fn habilitada(&self, ruta: &str) -> windows::core::Result<Option<bool>> {
        // SAFETY: interfaz COM válida en este hilo.
        let estado = self.tarea(ruta).and_then(|t| unsafe { t.State() });
        match estado {
            Ok(s) => Ok(Some(s != TASK_STATE_DISABLED)),
            Err(e)
                if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                    .iter()
                    .any(|c| e.code() == HRESULT::from(*c)) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}

fn leer_tareas(elemento: &'static Elemento, rutas: &[&str], programador: &Programador) -> Option<Lectura> {
    let mut tecnico = Vec::new();
    let (mut habilitadas, mut total, mut fallos) = (0, 0, 0);
    for ruta in rutas {
        let detalle = match programador.habilitada(ruta) {
            Ok(None) => continue,
            Ok(Some(si)) => {
                total += 1;
                habilitadas += usize::from(si);
                if si { "habilitada".to_string() } else { "deshabilitada".to_string() }
            }
            Err(e) => {
                fallos += 1;
                e.message()
            }
        };
        tecnico.push(("Tarea programada", format!("{ruta}: {detalle}")));
    }
    if total + fallos == 0 {
        return None;
    }
    let (estado, texto) = resumir(total - habilitadas, total, fallos, ["Programada", "Desactivada", "Desactivada en parte"]);
    Some(Lectura { elemento, estado, texto, tecnico })
}

// ---- Registro ------------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
enum Valor {
    Ausente,
    Numero(u32),
    Texto(String),
    Error(u32),
}

fn leer_valor(regla: &Regla) -> Valor {
    let raiz = match regla.raiz {
        Raiz::Equipo => HKEY_LOCAL_MACHINE,
        Raiz::Usuario => HKEY_CURRENT_USER,
    };
    let mut tipo = REG_VALUE_TYPE::default();
    let mut datos = [0u16; 512];
    let mut bytes = size_of_val(&datos) as u32;
    // SAFETY: memoria propia con su tamaño real; las cadenas viven durante la llamada.
    let codigo = unsafe {
        RegGetValueW(
            raiz,
            &HSTRING::from(regla.clave),
            &HSTRING::from(regla.valor),
            RRF_RT_REG_DWORD | RRF_RT_REG_SZ,
            Some(&mut tipo),
            Some(datos.as_mut_ptr().cast::<c_void>()),
            Some(&mut bytes),
        )
    };
    if codigo == ERROR_FILE_NOT_FOUND || codigo == ERROR_PATH_NOT_FOUND {
        return Valor::Ausente;
    }
    if codigo != ERROR_SUCCESS {
        return Valor::Error(codigo.0);
    }
    match tipo {
        REG_DWORD => Valor::Numero(u32::from(datos[0]) | (u32::from(datos[1]) << 16)),
        REG_SZ => {
            let fin = datos.iter().position(|&c| c == 0).unwrap_or(datos.len());
            Valor::Texto(String::from_utf16_lossy(&datos[..fin]))
        }
        _ => Valor::Ausente,
    }
}

fn cumple(valor: &Valor, esperado: Dato, ausente_es_desactivado: bool) -> bool {
    match (valor, esperado) {
        (Valor::Ausente, _) => ausente_es_desactivado,
        (Valor::Numero(n), Dato::Numero(e)) => *n == e,
        (Valor::Texto(t), Dato::Texto(e)) => t.eq_ignore_ascii_case(e),
        _ => false,
    }
}

fn leer_ajustes(elemento: &'static Elemento, grupos: &[&[Regla]], ausente_es_desactivado: bool) -> Lectura {
    let mut tecnico: Vec<(&'static str, String)> = Vec::new();
    let (mut bloqueados, mut fallos) = (0, 0);
    for grupo in grupos {
        let (mut bloqueado, mut error) = (false, false);
        for regla in *grupo {
            let valor = leer_valor(regla);
            bloqueado |= cumple(&valor, regla.desactivado, ausente_es_desactivado);
            error |= matches!(valor, Valor::Error(_));
            let raiz = if regla.raiz == Raiz::Equipo { "HKLM" } else { "HKCU" };
            let actual = match valor {
                Valor::Ausente => "sin definir".to_string(),
                Valor::Numero(n) => n.to_string(),
                Valor::Texto(t) => t,
                Valor::Error(c) => format!("error {c}"),
            };
            let linea = ("Valor del registro", format!("{raiz}\\{}\\{} = {actual}", regla.clave, regla.valor));
            // Una misma entrada puede aceptar varios datos; basta con mostrarla una vez.
            if !tecnico.contains(&linea) {
                tecnico.push(linea);
            }
        }
        bloqueados += usize::from(bloqueado);
        fallos += usize::from(error && !bloqueado);
    }
    let (estado, texto) =
        resumir(bloqueados, grupos.len() - fallos, fallos, ["Permitido", "Bloqueado", "Bloqueado en parte"]);
    Lectura { elemento, estado, texto, tecnico }
}

/// Resume varias piezas en un estado. Una lectura fallida nunca se presenta como «desactivado».
fn resumir(desactivados: usize, total: usize, fallos: usize, textos: [&str; 3]) -> (Estado, String) {
    let [activo, desactivado, en_parte] = textos;
    if desactivados < total {
        (Estado::Activo, if desactivados == 0 { activo } else { en_parte }.into())
    } else if fallos > 0 {
        (Estado::SinDatos, "Sin datos".into())
    } else {
        (Estado::Desactivado, desactivado.into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const T: [&str; 3] = ["Permitido", "Bloqueado", "Bloqueado en parte"];

    #[test]
    fn resume_los_estados() {
        assert_eq!(resumir(0, 2, 0, T).1, "Permitido");
        assert_eq!(resumir(1, 2, 0, T), (Estado::Activo, "Bloqueado en parte".into()));
        assert_eq!(resumir(2, 2, 0, T).0, Estado::Desactivado);
    }

    #[test]
    fn un_fallo_de_lectura_no_cuenta_como_desactivado() {
        assert_eq!(resumir(0, 0, 1, T).0, Estado::SinDatos);
        assert_eq!(resumir(1, 1, 1, T).0, Estado::SinDatos);
    }

    #[test]
    fn el_valor_ausente_depende_del_ajuste() {
        assert!(!cumple(&Valor::Ausente, Dato::Numero(0), false));
        assert!(cumple(&Valor::Ausente, Dato::Numero(0), true));
        assert!(cumple(&Valor::Texto("deny".into()), Dato::Texto("Deny"), false));
        assert!(!cumple(&Valor::Numero(1), Dato::Numero(0), false));
        assert!(!cumple(&Valor::Error(5), Dato::Numero(0), true));
    }

    #[test]
    fn lee_este_equipo_sin_permisos_de_administrador() {
        let lecturas = leer().expect("lectura");
        assert!(lecturas.len() > 20, "solo {}", lecturas.len());
        assert!(lecturas.iter().all(|l| !l.tecnico.is_empty()));
    }
}
