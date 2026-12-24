//! Paso a administrador: la ventana no tiene permisos y encarga los cambios a otra copia de la
//! aplicación, que solo acepta identificadores del catálogo.

use crate::cambios::{AccionInicio, Historial};
use crate::catalogo;
use crate::inicio::{self, Fuentes};
use crate::registro::{self, Sitios};
use crate::limpieza::{self, Balance, Bases, Encargo};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR, w};
use windows_registry::LOCAL_MACHINE;

/// Aquí deja el proceso con permisos el balance de la última limpieza para que lo lea la ventana.
const RUTA_LIMPIEZA: &str = r"SOFTWARE\LimpiadorWindows\Limpieza";
/// Margen bajo el máximo de Windows para una línea de órdenes.
const MAXIMO_ARGUMENTO: usize = 30_000;

const HECHO: i32 = 0;
const ORDEN_INVALIDA: i32 = 2;
const SIN_PERMISOS: i32 = 3;
const SIN_HISTORIAL: i32 = 4;

struct Manejador(HANDLE);

impl Drop for Manejador {
    fn drop(&mut self) {
        // SAFETY: identificador válido que solo se cierra aquí.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn token() -> windows::core::Result<Manejador> {
    let mut t = HANDLE::default();
    // SAFETY: consulta del propio proceso con variable de salida válida.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t)? };
    Ok(Manejador(t))
}

/// SID de la cuenta que usa la ventana.
pub fn sid_actual() -> windows::core::Result<String> {
    let t = token()?;
    let mut bytes = 0;
    // SAFETY: se pide el tamaño y se reserva memoria alineada; el texto lo libera LocalFree.
    unsafe {
        let _ = GetTokenInformation(t.0, TokenUser, None, 0, &mut bytes);
        let mut datos = vec![0u64; (bytes as usize).max(size_of::<TOKEN_USER>()).div_ceil(8)];
        GetTokenInformation(t.0, TokenUser, Some(datos.as_mut_ptr().cast()), bytes, &mut bytes)?;
        let mut texto = PWSTR::null();
        ConvertSidToStringSidW((*datos.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut texto)?;
        let sid = texto.to_string().unwrap_or_default();
        LocalFree(Some(HLOCAL(texto.0.cast())));
        Ok(sid)
    }
}

pub fn es_administrador() -> bool {
    let mut e = TOKEN_ELEVATION::default();
    let mut bytes = 0;
    token().is_ok_and(|t| {
        // SAFETY: la estructura corresponde a la información pedida.
        unsafe {
            GetTokenInformation(
                t.0,
                TokenElevation,
                Some((&raw mut e).cast()),
                size_of::<TOKEN_ELEVATION>() as u32,
                &mut bytes,
            )
        }
        .is_ok()
    }) && e.TokenIsElevated != 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fallo {
    /// No se aceptó el permiso de administrador.
    Rechazado,
    Otro(String),
}

pub fn pedir_aplicar(operacion: &str, ids: &[&str]) -> Result<(), Fallo> {
    let sid = sid_actual().map_err(|e| Fallo::Otro(e.message()))?;
    pedir(&format!("--aplicar {operacion} {sid} {}", ids.join(",")))
}

pub fn pedir_inicio(operacion: &str, accion: AccionInicio, ids: &[String]) -> Result<(), Fallo> {
    let sid = sid_actual().map_err(|e| Fallo::Otro(e.message()))?;
    let accion = if accion == AccionInicio::Quitar { "quitar" } else { "desactivar" };
    pedir(&format!("--inicio {accion} {operacion} {sid} {}", ids.join(",")))
}

pub fn pedir_restos(operacion: &str, ids: &[String]) -> Result<(), Fallo> {
    let sid = sid_actual().map_err(|e| Fallo::Otro(e.message()))?;
    let lista = ids.join(",");
    if lista.len() > MAXIMO_ARGUMENTO {
        return Err(Fallo::Otro("Hay demasiadas entradas elegidas. Quítalas en varias tandas.".into()));
    }
    pedir(&format!("--restos {operacion} {sid} {lista}"))
}

pub fn pedir_deshacer(referencias: &[String]) -> Result<(), Fallo> {
    pedir(&format!("--deshacer {}", referencias.join(",")))
}

pub fn pedir_limpieza(operacion: &str, encargos: &[Encargo]) -> Result<Balance, Fallo> {
    let lista = limpieza::a_argumento(encargos);
    if lista.len() > MAXIMO_ARGUMENTO {
        return Err(Fallo::Otro("Hay demasiados archivos del sistema elegidos uno a uno. Marca la categoría entera.".into()));
    }
    pedir(&format!("--limpiar {operacion} {lista}"))?;
    let error = |e: windows::core::Error| Fallo::Otro(format!("No se pudo leer el resultado. {}", e.message()));
    let k = LOCAL_MACHINE.open(RUTA_LIMPIEZA).map_err(error)?;
    if k.get_string("Operacion").map_err(error)? != operacion {
        return Err(Fallo::Otro("No se pudo leer el resultado.".into()));
    }
    Ok(Balance {
        bytes: k.get_u64("Bytes").map_err(error)?,
        borrados: k.get_u64("Borrados").map_err(error)?,
        omitidos: k.get_u64("Omitidos").map_err(error)?,
    })
}

fn guardar_balance(operacion: &str, b: Balance) -> windows::core::Result<()> {
    let k = LOCAL_MACHINE.create(RUTA_LIMPIEZA)?;
    k.set_u64("Bytes", b.bytes)?;
    k.set_u64("Borrados", b.borrados)?;
    k.set_u64("Omitidos", b.omitidos)?;
    k.set_string("Operacion", operacion)
}

/// Abre esta misma aplicación como administrador y espera a que termine.
fn pedir(parametros: &str) -> Result<(), Fallo> {
    let error = |e: windows::core::Error| Fallo::Otro(e.message());
    let ruta = std::env::current_exe().map_err(|e| Fallo::Otro(e.to_string()))?;
    let (ruta, parametros) = (HSTRING::from(ruta.as_os_str()), HSTRING::from(parametros));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS as _,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(ruta.as_ptr()),
        lpParameters: PCWSTR(parametros.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: las cadenas viven hasta el final y el proceso devuelto se cierra al soltarse.
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED as _).is_ok();
        let abierto = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        match abierto {
            Err(e) if e.code() == HRESULT::from(ERROR_CANCELLED) => return Err(Fallo::Rechazado),
            otro => otro.map_err(error)?,
        }
        let proceso = Manejador(info.hProcess);
        let mut codigo = 0;
        WaitForSingleObject(proceso.0, INFINITE);
        GetExitCodeProcess(proceso.0, &mut codigo).map_err(error)?;
        match codigo as i32 {
            HECHO => Ok(()),
            SIN_PERMISOS => Err(Fallo::Rechazado),
            SIN_HISTORIAL => Err(Fallo::Otro("No se pudo guardar o leer la copia del historial. El proceso se detuvo ahí.".into())),
            c => Err(Fallo::Otro(format!("El proceso con permisos terminó con el código {c}."))),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Orden {
    Aplicar { operacion: String, sid: String, ids: Vec<String> },
    Deshacer(Vec<(String, String)>),
    Inicio { accion: AccionInicio, operacion: String, sid: String, ids: Vec<String> },
    Restos { operacion: String, sid: String, ids: Vec<String> },
    Limpiar { operacion: String, encargos: Vec<Encargo> },
}

fn es_operacion(t: &str) -> bool {
    !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit())
}

fn es_sid(t: &str) -> bool {
    t.starts_with("S-1-") && t.len() < 190 && t[4..].bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

/// Lo que llega aquí se ejecuta con permisos, así que se comprueba todo antes de usarlo en rutas.
fn interpretar(args: &[String]) -> Option<Orden> {
    match args {
        [orden, operacion, sid, ids] if orden == "--aplicar" && es_operacion(operacion) && es_sid(sid) => {
            let ids: Vec<String> = ids.split(',').map(Into::into).collect();
            ids.iter().all(|id| catalogo::buscar(id).is_some()).then(|| Orden::Aplicar {
                operacion: operacion.clone(),
                sid: sid.clone(),
                ids,
            })
        }
        [orden, refs] if orden == "--deshacer" => refs
            .split(',')
            .map(|r| {
                let (operacion, id) = r.split_once('/')?;
                (es_operacion(operacion) && (catalogo::buscar(id).is_some() || inicio::es_identificador(id) || registro::es_identificador(id)))
                    .then(|| (operacion.into(), id.into()))
            })
            .collect::<Option<Vec<_>>>()
            .map(Orden::Deshacer),
        [orden, accion, operacion, sid, ids] if orden == "--inicio" && es_operacion(operacion) && es_sid(sid) => {
            let accion = match accion.as_str() {
                "desactivar" => AccionInicio::Desactivar,
                "quitar" => AccionInicio::Quitar,
                _ => return None,
            };
            let ids: Vec<String> = ids.split(',').map(Into::into).collect();
            ids.iter().all(|id| inicio::es_identificador(id)).then(|| Orden::Inicio {
                accion,
                operacion: operacion.clone(),
                sid: sid.clone(),
                ids,
            })
        }
        [orden, operacion, sid, ids] if orden == "--restos" && es_operacion(operacion) && es_sid(sid) => {
            let ids: Vec<String> = ids.split(',').map(Into::into).collect();
            ids.iter().all(|id| registro::es_identificador(id)).then(|| Orden::Restos {
                operacion: operacion.clone(),
                sid: sid.clone(),
                ids,
            })
        }
        [orden, operacion, lista] if orden == "--limpiar" && es_operacion(operacion) => {
            limpieza::de_argumento(lista).map(|encargos| Orden::Limpiar { operacion: operacion.clone(), encargos })
        }
        _ => None,
    }
}

/// Atiende un encargo de la ventana. Devuelve `None` si la aplicación se abrió de forma normal.
pub fn atender() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.first().is_some_and(|a| ["--aplicar", "--deshacer", "--limpiar", "--inicio", "--restos"].contains(&a.as_str())) {
        return None;
    }
    let Some(orden) = interpretar(&args) else { return Some(ORDEN_INVALIDA) };
    if !es_administrador() {
        return Some(SIN_PERMISOS);
    }
    let historial = Historial::del_equipo();
    let hecho = match orden {
        Orden::Aplicar { operacion, sid, ids } => {
            let elementos: Vec<_> = ids.iter().filter_map(|id| catalogo::buscar(id)).collect();
            historial.aplicar(&operacion, &sid, &elementos)
        }
        Orden::Deshacer(referencias) => historial.deshacer(&referencias),
        Orden::Inicio { accion, operacion, sid, ids } => {
            historial.cambiar_inicio(&operacion, &sid, accion, &ids, &Fuentes::de_windows(&sid))
        }
        Orden::Restos { operacion, sid, ids } => {
            historial.quitar_restos(&operacion, &sid, &ids, &Sitios::de_windows(&sid))
        }
        Orden::Limpiar { operacion, encargos } => {
            let balance = limpieza::atender(&encargos, &Bases::de_windows());
            guardar_balance(&operacion, balance).map_err(|e| e.message())
        }
    };
    Some(if hecho.is_ok() { HECHO } else { SIN_HISTORIAL })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn args(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| (*s).into()).collect()
    }

    #[test]
    fn acepta_solo_encargos_validos() {
        let sid = sid_actual().unwrap();
        assert!(interpretar(&args(&["--aplicar", "123", &sid, "TrkWks,copilot"])).is_some());
        assert!(interpretar(&args(&["--deshacer", "123/TrkWks,124/copilot"])).is_some());
        assert!(interpretar(&args(&["--limpiar", "123", "temporales-windows,windows-update"])).is_some());
        assert!(interpretar(&args(&["--inicio", "quitar", "123", &sid, "inicio-0123456789abcdef"])).is_some());
        for malo in [
            vec!["--aplicar", "123", sid.as_str(), "WinDefend"],
            vec!["--aplicar", "123", sid.as_str(), "TrkWks,"],
            vec!["--aplicar", r"..\x", sid.as_str(), "TrkWks"],
            vec!["--aplicar", "123", r"S-1-5\Software", "TrkWks"],
            vec!["--deshacer", r"1\2/TrkWks"],
            vec!["--deshacer", "123/WinDefend"],
            vec!["--deshacer", ""],
            vec!["--limpiar", "123", "papelera"],
            vec!["--restos", "123", sid.as_str(), "inicio-0123456789abcdef"],
            vec!["--inicio", "quitar", "123", sid.as_str(), "TrkWks"],
            vec!["--inicio", "borrar", "123", sid.as_str(), "inicio-0123456789abcdef"],
            vec!["--limpiar", "x", "temporales-windows"],
            vec!["--otra"],
        ] {
            assert_eq!(interpretar(&args(&malo)), None, "{malo:?}");
        }
    }
}
