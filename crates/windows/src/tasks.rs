use crate::com::Com;
use crate::error::{not_found, translate};
use cleaner_core::ports::{SysResult, Tasks};
use std::cell::OnceCell;
use std::rc::Rc;
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_STATE_DISABLED, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

pub struct WindowsTasks {
    // Order matters: the folder must be released before closing COM.
    root: OnceCell<windows::core::Result<ITaskFolder>>,
    _com: Rc<Com>,
}

impl WindowsTasks {
    pub fn new(com: Rc<Com>) -> Self {
        Self { root: OnceCell::new(), _com: com }
    }

    fn task(&self, path: &str) -> windows::core::Result<IRegisteredTask> {
        let connect = || {
            // SAFETY: COM is initialized on this thread; standard local connection with empty parameters.
            unsafe {
                let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                let empty = VARIANT::default();
                s.Connect(&empty, &empty, &empty, &empty)?;
                s.GetFolder(&BSTR::from("\\"))
            }
        };
        let root = self.root.get_or_init(connect).as_ref().map_err(Clone::clone)?;
        // SAFETY: valid COM interface on this thread.
        unsafe { root.GetTask(&BSTR::from(path)) }
    }
}

impl Tasks for WindowsTasks {
    fn enabled(&self, path: &str) -> SysResult<Option<bool>> {
        // SAFETY: valid COM interface on this thread.
        match self.task(path).and_then(|t| unsafe { t.State() }) {
            Ok(s) => Ok(Some(s != TASK_STATE_DISABLED)),
            Err(e) if not_found(&e) => Ok(None),
            Err(e) => Err(translate(e)),
        }
    }

    fn set_enabled(&self, path: &str, enabled: bool) -> SysResult<()> {
        // SAFETY: valid COM interface on this thread.
        self.task(path).and_then(|t| unsafe { t.SetEnabled(VARIANT_BOOL::from(enabled)) }).map_err(translate)
    }
}
