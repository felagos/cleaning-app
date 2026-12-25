use crate::error::{is, translate};
use cleaner_core::change::{KeyNode, SERVICES};
use cleaner_core::ports::{ServiceDetail, ServiceState, Services, SysResult, SystemError};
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
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows_registry::{LOCAL_MACHINE, Type};

pub struct WindowsServices;

impl Services for WindowsServices {
    fn check(&self) -> SysResult<()> {
        Service::manager(SC_MANAGER_CONNECT as _).map(drop).map_err(translate)
    }

    fn exists(&self, name: &str) -> bool {
        Service::open(name, SERVICE_QUERY_STATUS as _).is_ok()
    }

    fn status(&self, name: &str) -> SysResult<ServiceState> {
        let read = || {
            let s = Service::open(name, (SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS) as _)?;
            Ok(ServiceState { start_type: s.configuration()?.0, delayed: s.delayed()?, running: s.running()? })
        };
        read().map_err(|e: windows::core::Error| translate(e))
    }

    fn detail(&self, name: &str) -> SysResult<Option<ServiceDetail>> {
        let basic = SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS;
        // Some services do not let a regular user query their dependents.
        let open_system = Service::open(name, (basic | SERVICE_ENUMERATE_DEPENDENTS) as _)
            .or_else(|e| if is(&e, &[ERROR_ACCESS_DENIED]) { Service::open(name, basic as _) } else { Err(e) });
        let read = |s: Service| {
            let (start_type, path, visible) = s.configuration()?;
            let running = s.running()?;
            Ok(ServiceDetail { start_type, running, visible, path, active_dependents: s.active_dependents().ok() })
        };
        match open_system.and_then(read) {
            Ok(d) => Ok(Some(d)),
            // The second one is an incomplete key: it is in the registry, but not fully installed.
            Err(e) if is(&e, &[ERROR_SERVICE_DOES_NOT_EXIST, ERROR_FILE_NOT_FOUND]) => Ok(None),
            Err(e) => Err(translate(e)),
        }
    }

    fn set_start_type(&self, name: &str, start_type: u32) -> SysResult<()> {
        Service::open(name, SERVICE_CHANGE_CONFIG as _)
            .and_then(|s| s.set_start_type(SERVICE_START_TYPE(start_type)))
            .map_err(translate)
    }

    fn set_delayed(&self, name: &str, delayed: bool) -> SysResult<()> {
        Service::open(name, SERVICE_CHANGE_CONFIG as _).and_then(|s| s.set_delayed(delayed)).map_err(translate)
    }

    fn stop(&self, name: &str) -> bool {
        Service::open(name, (SERVICE_STOP | SERVICE_QUERY_STATUS) as _).is_ok_and(|s| s.stop())
    }

    fn start(&self, name: &str) -> SysResult<()> {
        let started = Service::open(name, SERVICE_START as _)
            // SAFETY: service opened with start access and no arguments.
            .and_then(|s| unsafe { StartServiceW(s.0, None) });
        match started {
            Err(e) if !is(&e, &[ERROR_SERVICE_ALREADY_RUNNING]) => Err(translate(e)),
            _ => Ok(()),
        }
    }

    fn delete_service(&self, name: &str) -> SysResult<()> {
        const DELETE: u32 = 0x0001_0000;
        // SAFETY: service opened with delete access.
        Service::open(name, DELETE).and_then(|s| unsafe { DeleteService(s.0) }).map_err(translate)
    }

    fn recreate(&self, name: &str, content: &[KeyNode]) -> SysResult<()> {
        recreate_service(name, content)
    }
}

/// Aligned memory for the variable-length structures of the Service Control Manager.
fn memory(bytes: usize) -> Vec<u64> {
    vec![0; bytes.div_ceil(8)]
}

fn text(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: Windows returns null-terminated strings inside the reserved memory.
    unsafe { p.to_string() }.unwrap_or_default()
}

struct Service(SC_HANDLE);

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: valid handle that is only closed here.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

impl Service {
    fn manager(access: u32) -> windows::core::Result<Self> {
        // SAFETY: null parameters are allowed; the handle is closed on drop.
        unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access) }.map(Self)
    }

    fn open(name: &str, access: u32) -> windows::core::Result<Self> {
        let manager = Self::manager(SC_MANAGER_CONNECT as _)?;
        // SAFETY: the manager is open and the name lives during the call.
        unsafe { OpenServiceW(manager.0, &HSTRING::from(name), access) }.map(Self)
    }

    fn running(&self) -> windows::core::Result<bool> {
        let mut s = SERVICE_STATUS::default();
        // SAFETY: valid output structure.
        unsafe { QueryServiceStatus(self.0, &mut s)? };
        Ok(s.dwCurrentState != SERVICE_STOPPED)
    }

    /// Start type, program path and display name.
    fn configuration(&self) -> windows::core::Result<(u32, String, String)> {
        let mut bytes = 0;
        // SAFETY: the first call only asks for the size; the second uses memory of that size.
        unsafe {
            let _ = QueryServiceConfigW(self.0, None, 0, &mut bytes);
            let mut buffer = memory((bytes as usize).max(size_of::<QUERY_SERVICE_CONFIGW>()));
            let capacity = (buffer.len() * 8) as u32;
            let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
            QueryServiceConfigW(self.0, Some(config), capacity, &mut bytes)?;
            let c = &*config;
            Ok((c.dwStartType.0, text(c.lpBinaryPathName), text(c.lpDisplayName)))
        }
    }

    fn active_dependents(&self) -> windows::core::Result<Vec<String>> {
        let (mut bytes, mut total) = (0, 0);
        // SAFETY: as with the configuration, first the size and then the data.
        unsafe {
            if EnumDependentServicesW(self.0, SERVICE_ACTIVE, None, 0, &mut bytes, &mut total).is_ok() {
                return Ok(Vec::new());
            }
            let mut buffer = memory(bytes as usize);
            let capacity = (buffer.len() * 8) as u32;
            let list = buffer.as_mut_ptr().cast::<ENUM_SERVICE_STATUSW>();
            EnumDependentServicesW(self.0, SERVICE_ACTIVE, Some(list), capacity, &mut bytes, &mut total)?;
            Ok(std::slice::from_raw_parts(list, total as usize).iter().map(|s| text(s.lpDisplayName)).collect())
        }
    }

    fn delayed(&self) -> windows::core::Result<bool> {
        let mut buffer = [0u8; size_of::<SERVICE_DELAYED_AUTO_START_INFO>()];
        let mut bytes = 0;
        // SAFETY: the memory has the exact size of the structure.
        unsafe { QueryServiceConfig2W(self.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&mut buffer), &mut bytes)? };
        Ok(buffer.iter().any(|b| *b != 0))
    }

    fn set_start_type(&self, start_type: SERVICE_START_TYPE) -> windows::core::Result<()> {
        let null = PCWSTR::null();
        // SAFETY: it only changes the start type; the rest is left as is.
        unsafe {
            ChangeServiceConfigW(
                self.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                start_type,
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                null,
                null,
                None,
                null,
                null,
                null,
                null,
            )
        }
    }

    fn set_delayed(&self, delayed: bool) -> windows::core::Result<()> {
        let info = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed.into() };
        // SAFETY: the structure matches the requested level.
        unsafe { ChangeServiceConfig2W(self.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some((&raw const info).cast())) }
    }

    /// Asks it to stop and waits a little. Returns whether it ended up stopped.
    fn stop(&self) -> bool {
        let mut s = SERVICE_STATUS::default();
        // SAFETY: valid output structure.
        if unsafe { ControlService(self.0, SERVICE_CONTROL_STOP, &mut s) }.is_err() {
            return self.running().is_ok_and(|m| !m);
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if self.running().is_ok_and(|m| !m) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        false
    }
}

/// Creates it through Windows, so that it exists without restarting, and then puts back each value.
fn recreate_service(name: &str, content: &[KeyNode]) -> SysResult<()> {
    let damaged = || SystemError::new("errors.serviceCopyIncomplete");
    let root = content.iter().find(|h| h.key.is_empty()).ok_or_else(damaged)?;
    let find = |n: &str| root.values.iter().find(|(v, ..)| v.eq_ignore_ascii_case(n)).map(|(_, b)| b.bytes.as_slice());
    let number = |n: &str| find(n).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes).ok_or_else(damaged);
    let text = |n: &str| -> Option<HSTRING> {
        let units: Vec<u16> = find(n)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        Some(HSTRING::from_wide(units.split(|c| *c == 0).next().unwrap_or_default()))
    };
    // Windows keeps dependencies, group and delayed start in memory: if they were only written to the
    // registry, it would ignore them until the next restart.
    let list = |n: &str| -> Vec<Vec<u16>> {
        let units: Vec<u16> =
            find(n).unwrap_or_default().chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        units.split(|c| *c == 0).filter(|t| !t.is_empty()).map(<[u16]>::to_vec).collect()
    };
    let mut dependencies = Vec::new();
    for d in list("DependOnService") {
        dependencies.extend(d);
        dependencies.push(0);
    }
    for g in list("DependOnGroup") {
        // This is how Windows tells a group from a service.
        dependencies.push(u16::from(b'+'));
        dependencies.extend(g);
        dependencies.push(0);
    }
    let no_dependencies = dependencies.is_empty();
    dependencies.push(0);
    let group = text("Group").filter(|g| !g.is_empty());
    let program = text("ImagePath").ok_or_else(damaged)?;
    // System accounts have no password; the others are never offered.
    let account = text("ObjectName").ok_or_else(damaged)?;
    let null = PCWSTR::null();
    // SAFETY: all the strings live during the call and the handles are closed on drop.
    unsafe {
        let manager = Service::manager(SC_MANAGER_CREATE_SERVICE as _).map_err(translate)?;
        let _service = Service(
            CreateServiceW(
                manager.0,
                &HSTRING::from(name),
                &text("DisplayName").unwrap_or_else(|| HSTRING::from(name)),
                SERVICE_QUERY_STATUS as _,
                ENUM_SERVICE_TYPE(number("Type")?),
                SERVICE_START_TYPE(number("Start")?),
                SERVICE_ERROR(number("ErrorControl")?),
                &program,
                group.as_ref().map_or(null, |g| PCWSTR(g.as_ptr())),
                None,
                if no_dependencies { null } else { PCWSTR(dependencies.as_ptr()) },
                &account,
                null,
            )
            .map_err(translate)?,
        );
    }
    if number("DelayedAutostart").is_ok_and(|v| v != 0) {
        Service::open(name, SERVICE_CHANGE_CONFIG as _).and_then(|s| s.set_delayed(true)).map_err(translate)?;
    }
    let key = format!("{}\\{name}", SERVICES);
    for h in content {
        let path = if h.key.is_empty() { key.clone() } else { format!("{key}\\{}", h.key) };
        let k = LOCAL_MACHINE.create(path).map_err(translate)?;
        for (n, v) in &h.values {
            k.set_bytes(n, Type::from(v.value_type), &v.bytes).map_err(translate)?;
        }
    }
    // A display name equal to the internal one may be absent from the original.
    if find("DisplayName").is_none() {
        let _ = LOCAL_MACHINE.options().read().write().open(&key).and_then(|k| k.remove_value("DisplayName"));
    }
    Ok(())
}
