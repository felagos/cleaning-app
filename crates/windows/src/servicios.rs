use crate::error::{es, traducir};
use limpiador_nucleo::cambio::{Hoja, SERVICIOS};
use limpiador_nucleo::puertos::{DetalleServicio, EstadoServicio, Hecho, Servicios};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST,
};
use windows::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService, CreateServiceW, DeleteService,
    ENUM_SERVICE_STATUSW, ENUM_SERVICE_TYPE, EnumDependentServicesW, OpenSCManagerW, OpenServiceW,
    QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatus, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE, SERVICE_ACTIVE, SERVICE_CHANGE_CONFIG,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
    SERVICE_ENUMERATE_DEPENDENTS, SERVICE_ERROR, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS,
    SERVICE_START, SERVICE_START_TYPE, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED, StartServiceW,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR};
use windows_registry::{LOCAL_MACHINE, Type};

pub struct ServiciosWindows;

impl Servicios for ServiciosWindows {
    fn comprobar(&self) -> Hecho<()> {
        Servicio::gestor(SC_MANAGER_CONNECT as _).map(drop).map_err(traducir)
    }

    fn existe(&self, nombre: &str) -> bool {
        Servicio::abrir(nombre, SERVICE_QUERY_STATUS as _).is_ok()
    }

    fn estado(&self, nombre: &str) -> Hecho<EstadoServicio> {
        let leer = || {
            let s = Servicio::abrir(nombre, (SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS) as _)?;
            Ok(EstadoServicio { inicio: s.configuracion()?.0, diferido: s.diferido()?, en_marcha: s.en_marcha()? })
        };
        leer().map_err(|e: windows::core::Error| traducir(e))
    }

    fn detalle(&self, nombre: &str) -> Hecho<Option<DetalleServicio>> {
        let basicos = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
        // Algunos servicios no dejan consultar sus dependientes a un usuario normal.
        let abierto = Servicio::abrir(nombre, (basicos | SERVICE_ENUMERATE_DEPENDENTS) as _)
            .or_else(|e| if es(&e, &[ERROR_ACCESS_DENIED]) { Servicio::abrir(nombre, basicos as _) } else { Err(e) });
        let leer = |s: Servicio| {
            let (inicio, ruta, visible) = s.configuracion()?;
            let en_marcha = s.en_marcha()?;
            Ok(DetalleServicio {
                inicio,
                en_marcha,
                visible,
                ruta,
                dependientes_activos: s.dependientes_activos().ok(),
            })
        };
        match abierto.and_then(leer) {
            Ok(d) => Ok(Some(d)),
            // El segundo es una clave incompleta: figura en el registro, pero no está instalado del todo.
            Err(e) if es(&e, &[ERROR_SERVICE_DOES_NOT_EXIST, ERROR_FILE_NOT_FOUND]) => Ok(None),
            Err(e) => Err(traducir(e)),
        }
    }

    fn poner_inicio(&self, nombre: &str, inicio: u32) -> Hecho<()> {
        Servicio::abrir(nombre, SERVICE_CHANGE_CONFIG as _)
            .and_then(|s| s.poner_inicio(SERVICE_START_TYPE(inicio)))
            .map_err(traducir)
    }

    fn poner_diferido(&self, nombre: &str, diferido: bool) -> Hecho<()> {
        Servicio::abrir(nombre, SERVICE_CHANGE_CONFIG as _).and_then(|s| s.poner_diferido(diferido)).map_err(traducir)
    }

    fn parar(&self, nombre: &str) -> bool {
        Servicio::abrir(nombre, (SERVICE_STOP | SERVICE_QUERY_STATUS) as _).is_ok_and(|s| s.parar())
    }

    fn arrancar(&self, nombre: &str) -> Hecho<()> {
        let arranque = Servicio::abrir(nombre, SERVICE_START as _)
            // SAFETY: servicio abierto con permiso de inicio y sin argumentos.
            .and_then(|s| unsafe { StartServiceW(s.0, None) });
        match arranque {
            Err(e) if !es(&e, &[ERROR_SERVICE_ALREADY_RUNNING]) => Err(traducir(e)),
            _ => Ok(()),
        }
    }

    fn eliminar(&self, nombre: &str) -> Hecho<()> {
        const BORRAR: u32 = 0x0001_0000;
        // SAFETY: servicio abierto con permiso para eliminarlo.
        Servicio::abrir(nombre, BORRAR).and_then(|s| unsafe { DeleteService(s.0) }).map_err(traducir)
    }

    fn recrear(&self, nombre: &str, contenido: &[Hoja]) -> Hecho<()> {
        devolver_servicio(nombre, contenido).map_err(traducir)
    }
}

/// Memoria alineada para las estructuras de longitud variable del Administrador de servicios.
fn memoria(bytes: usize) -> Vec<u64> {
    vec![0; bytes.div_ceil(8)]
}

fn texto(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Windows devuelve cadenas terminadas en nulo dentro de la memoria reservada.
    unsafe { p.to_string() }.unwrap_or_default()
}

struct Servicio(SC_HANDLE);

impl Drop for Servicio {
    fn drop(&mut self) {
        // SAFETY: identificador válido que solo se cierra aquí.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

impl Servicio {
    fn gestor(permisos: u32) -> windows::core::Result<Self> {
        // SAFETY: parámetros nulos permitidos; el identificador se cierra al soltarse.
        unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), permisos) }.map(Self)
    }

    fn abrir(nombre: &str, permisos: u32) -> windows::core::Result<Self> {
        let gestor = Self::gestor(SC_MANAGER_CONNECT as _)?;
        // SAFETY: el gestor está abierto y el nombre vive durante la llamada.
        unsafe { OpenServiceW(gestor.0, &HSTRING::from(nombre), permisos) }.map(Self)
    }

    fn en_marcha(&self) -> windows::core::Result<bool> {
        let mut s = SERVICE_STATUS::default();
        // SAFETY: estructura de salida válida.
        unsafe { QueryServiceStatus(self.0, &mut s)? };
        Ok(s.dwCurrentState != SERVICE_STOPPED)
    }

    /// Tipo de inicio, ruta del programa y nombre visible.
    fn configuracion(&self) -> windows::core::Result<(u32, String, String)> {
        let mut bytes = 0;
        // SAFETY: la primera llamada solo pregunta el tamaño; la segunda usa memoria de ese tamaño.
        unsafe {
            let _ = QueryServiceConfigW(self.0, None, 0, &mut bytes);
            let mut datos = memoria((bytes as usize).max(size_of::<QUERY_SERVICE_CONFIGW>()));
            let capacidad = (datos.len() * 8) as u32;
            let config = datos.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            QueryServiceConfigW(self.0, Some(config), capacidad, &mut bytes)?;
            let c = &*config;
            Ok((c.dwStartType.0, texto(c.lpBinaryPathName), texto(c.lpDisplayName)))
        }
    }

    fn dependientes_activos(&self) -> windows::core::Result<Vec<String>> {
        let (mut bytes, mut total) = (0, 0);
        // SAFETY: igual que en la configuración, primero el tamaño y después los datos.
        unsafe {
            if EnumDependentServicesW(self.0, SERVICE_ACTIVE, None, 0, &mut bytes, &mut total).is_ok() {
                return Ok(Vec::new());
            }
            let mut datos = memoria(bytes as usize);
            let capacidad = (datos.len() * 8) as u32;
            let lista = datos.as_mut_ptr().cast::<ENUM_SERVICE_STATUSW>();
            EnumDependentServicesW(self.0, SERVICE_ACTIVE, Some(lista), capacidad, &mut bytes, &mut total)?;
            Ok(std::slice::from_raw_parts(lista, total as usize).iter().map(|s| texto(s.lpDisplayName)).collect())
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
        unsafe { ChangeServiceConfig2W(self.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some((&raw const info).cast())) }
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

/// Lo crea a través de Windows, para que exista sin reiniciar, y después repone cada valor.
fn devolver_servicio(nombre: &str, contenido: &[Hoja]) -> windows::core::Result<()> {
    let danada = || {
        windows::core::Error::new(HRESULT(0x8000_4005_u32 as i32), "La copia guardada del servicio está incompleta.")
    };
    let raiz = contenido.iter().find(|h| h.clave.is_empty()).ok_or_else(danada)?;
    let buscar =
        |n: &str| raiz.valores.iter().find(|(v, ..)| v.eq_ignore_ascii_case(n)).map(|(_, b)| b.bytes.as_slice());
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
        let gestor = Servicio::gestor(SC_MANAGER_CREATE_SERVICE as _)?;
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
    let clave = format!("{}\\{nombre}", SERVICIOS);
    for h in contenido {
        let ruta = if h.clave.is_empty() { clave.clone() } else { format!("{clave}\\{}", h.clave) };
        let k = LOCAL_MACHINE.create(ruta)?;
        for (n, v) in &h.valores {
            k.set_bytes(n, Type::from(v.tipo), &v.bytes)?;
        }
    }
    // Un nombre visible igual al interno puede no figurar en el original.
    if buscar("DisplayName").is_none() {
        let _ = LOCAL_MACHINE.options().read().write().open(&clave).and_then(|k| k.remove_value("DisplayName"));
    }
    Ok(())
}
