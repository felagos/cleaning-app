use limpiador_nucleo::ordenes::codigo;
use limpiador_nucleo::puertos::{Elevador, Fallo};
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
/// Abre esta misma aplicación como administrador. Windows pide permiso al usuario.
pub struct Runas;

impl Elevador for Runas {
    fn pedir(&self, argumentos: &str) -> Result<(), Fallo> {
        pedir(argumentos)
    }
}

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
        let mut salida = 0;
        WaitForSingleObject(proceso.0, INFINITE);
        GetExitCodeProcess(proceso.0, &mut salida).map_err(error)?;
        match salida as i32 {
            codigo::HECHO => Ok(()),
            codigo::SIN_PERMISOS => Err(Fallo::Rechazado),
            codigo::SIN_HISTORIAL => {
                Err(Fallo::Otro("No se pudo guardar o leer la copia del historial. El proceso se detuvo ahí.".into()))
            }
            c => Err(Fallo::Otro(format!("El proceso con permisos terminó con el código {c}."))),
        }
    }
}
