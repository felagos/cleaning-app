use crate::com::Com;
use crate::error::{no_existe, traducir};
use limpiador_nucleo::puertos::{Hecho, Tareas};
use std::cell::OnceCell;
use std::rc::Rc;
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_STATE_DISABLED, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

pub struct TareasWindows {
    // El orden importa: la carpeta debe liberarse antes de cerrar COM.
    raiz: OnceCell<windows::core::Result<ITaskFolder>>,
    _com: Rc<Com>,
}

impl TareasWindows {
    pub fn nuevo(com: Rc<Com>) -> Self {
        Self { raiz: OnceCell::new(), _com: com }
    }

    fn tarea(&self, ruta: &str) -> windows::core::Result<IRegisteredTask> {
        let conectar = || {
            // SAFETY: COM está iniciado en este hilo; conexión local estándar con parámetros vacíos.
            unsafe {
                let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                let vacio = VARIANT::default();
                s.Connect(&vacio, &vacio, &vacio, &vacio)?;
                s.GetFolder(&BSTR::from("\\"))
            }
        };
        let raiz = self.raiz.get_or_init(conectar).as_ref().map_err(Clone::clone)?;
        // SAFETY: interfaz COM válida en este hilo.
        unsafe { raiz.GetTask(&BSTR::from(ruta)) }
    }
}

impl Tareas for TareasWindows {
    fn habilitada(&self, ruta: &str) -> Hecho<Option<bool>> {
        // SAFETY: interfaz COM válida en este hilo.
        match self.tarea(ruta).and_then(|t| unsafe { t.State() }) {
            Ok(s) => Ok(Some(s != TASK_STATE_DISABLED)),
            Err(e) if no_existe(&e) => Ok(None),
            Err(e) => Err(traducir(e)),
        }
    }

    fn poner(&self, ruta: &str, habilitada: bool) -> Hecho<()> {
        // SAFETY: interfaz COM válida en este hilo.
        self.tarea(ruta).and_then(|t| unsafe { t.SetEnabled(VARIANT_BOOL::from(habilitada)) }).map_err(traducir)
    }
}
