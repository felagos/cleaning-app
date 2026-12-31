//! A make-believe machine, to test the core without touching the real one.

use crate::change::{KeyNode, RegValue, Root, SERVICES};
use crate::engine::{Entry, Outcome};
use crate::message::Message;
use crate::ports::{
    Cause, Child, FileState, Files, HistoryStore, Programs, Registry, ServiceDetail, ServiceState, Services, SysResult,
    System, SystemError, Tasks,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Full path on the only drive of that machine: this is the one place where it is written. It has nothing to do with
/// those of the real one, so a test that looked at them by mistake would fail.
macro_rules! on_drive {
    ($rest:literal) => {
        concat!(r"X:\", $rest)
    };
}
pub(crate) use on_drive;

type RegKey = (bool, String);

/// Cloning it does not duplicate the data: every clone is the same machine.
#[derive(Clone, Default)]
pub struct Memory(Rc<Contents>);

#[derive(Default)]
struct Contents {
    keys: RefCell<BTreeMap<RegKey, BTreeMap<String, RegValue>>>,
    /// Writing to this key, or deleting it, fails with an access error.
    protected: RefCell<Option<String>>,
    services: RefCell<BTreeMap<String, ServiceState>>,
    tasks: RefCell<BTreeMap<String, bool>>,
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    history: RefCell<BTreeMap<(String, String), Entry>>,
}

fn not_found<T>() -> SysResult<T> {
    Err(SystemError { cause: Cause::NotFound, code: 2, message: Message::raw("Not found.") })
}

fn at(root: Root, key: &str) -> RegKey {
    (root == Root::Machine, key.to_lowercase())
}

impl Memory {
    pub fn system(&self) -> System {
        System {
            registry: Box::new(self.clone()),
            services: Box::new(self.clone()),
            tasks: Box::new(self.clone()),
            files: Box::new(self.clone()),
            programs: Box::new(self.clone()),
        }
    }

    pub fn protect(&self, key: &str) {
        *self.0.protected.borrow_mut() = Some(key.to_lowercase());
    }

    pub fn add_service(&self, name: &str, status: ServiceState) {
        self.0.services.borrow_mut().insert(name.into(), status);
    }

    pub fn add_task(&self, path: &str, enabled: bool) {
        self.0.tasks.borrow_mut().insert(path.into(), enabled);
    }

    pub fn history(&self) -> Vec<Entry> {
        self.0.history.borrow().values().rev().cloned().collect()
    }

    /// Everything that can change, to compare before and after.
    pub fn snapshot(&self) -> String {
        format!("{:?}{:?}{:?}{:?}", self.0.keys, self.0.services, self.0.tasks, self.0.files)
    }
}

impl Registry for Memory {
    fn exists(&self, root: Root, key: &str) -> bool {
        self.0.keys.borrow().contains_key(&at(root, key))
    }

    fn read(&self, root: Root, key: &str, value: &str) -> SysResult<Option<RegValue>> {
        Ok(self.0.keys.borrow().get(&at(root, key)).and_then(|k| k.get(value).cloned()))
    }

    fn values(&self, root: Root, key: &str) -> SysResult<Vec<(String, RegValue)>> {
        let keys = self.0.keys.borrow();
        let Some(k) = keys.get(&at(root, key)) else { return not_found() };
        Ok(k.iter().map(|(n, v)| (n.clone(), v.clone())).collect())
    }

    fn subkeys(&self, root: Root, key: &str) -> SysResult<Vec<String>> {
        if !Registry::exists(self, root, key) {
            return not_found();
        }
        let (machine, prefix) = at(root, &format!("{key}\\"));
        let keys = self.0.keys.borrow();
        Ok(keys
            .keys()
            .filter(|(e, _)| *e == machine)
            .filter_map(|(_, k)| k.strip_prefix(&prefix).filter(|r| !r.contains('\\')).map(Into::into))
            .collect())
    }

    fn create(&self, root: Root, key: &str) -> SysResult<()> {
        if self.0.protected.borrow().as_ref().is_some_and(|p| key.to_lowercase().starts_with(p)) {
            return Err(SystemError { cause: Cause::Denied, code: 5, message: Message::raw("Denied.") });
        }
        let parts: Vec<_> = key.split('\\').collect();
        for n in 1..=parts.len() {
            self.0.keys.borrow_mut().entry(at(root, &parts[..n].join("\\"))).or_default();
        }
        Ok(())
    }

    fn write(&self, root: Root, key: &str, value: &str, data: &RegValue) -> SysResult<()> {
        self.create(root, key)?;
        self.0.keys.borrow_mut().entry(at(root, key)).or_default().insert(value.into(), data.clone());
        Ok(())
    }

    fn remove_value(&self, root: Root, key: &str, value: &str) -> SysResult<()> {
        let removed = self.0.keys.borrow_mut().get_mut(&at(root, key)).and_then(|k| k.remove(value));
        if removed.is_some() { Ok(()) } else { not_found() }
    }

    fn delete(&self, root: Root, key: &str) -> SysResult<()> {
        let (machine, own) = at(root, key);
        let inside = format!("{own}\\");
        let is_inside = |k: &str| k == own || k.starts_with(&inside);
        let Some(protected) = self.0.protected.borrow().clone().filter(|p| is_inside(p)) else {
            self.0.keys.borrow_mut().retain(|(e, k), _| *e != machine || !is_inside(k));
            return Ok(());
        };
        // Like Windows: it deletes what it can and leaves the rest halfway.
        self.0.keys.borrow_mut().retain(|(e, k), values| {
            if *e != machine || !is_inside(k) || k.starts_with(&protected) {
                return true;
            }
            values.clear();
            protected.starts_with(&format!("{k}\\"))
        });
        Err(SystemError { cause: Cause::Denied, code: 5, message: Message::raw("Denied.") })
    }
}

impl Services for Memory {
    fn check(&self) -> SysResult<()> {
        Ok(())
    }

    fn exists(&self, name: &str) -> bool {
        self.0.services.borrow().contains_key(name)
    }

    fn status(&self, name: &str) -> SysResult<ServiceState> {
        self.0.services.borrow().get(name).copied().map_or_else(not_found, Ok)
    }

    fn detail(&self, name: &str) -> SysResult<Option<ServiceDetail>> {
        Ok(self.0.services.borrow().get(name).map(|s| ServiceDetail {
            start_type: s.start_type,
            running: s.running,
            visible: name.into(),
            path: String::new(),
            active_dependents: Some(Vec::new()),
        }))
    }

    fn set_start_type(&self, name: &str, start_type: u32) -> SysResult<()> {
        self.change(name, |s| s.start_type = start_type)
    }

    fn set_delayed(&self, name: &str, delayed: bool) -> SysResult<()> {
        self.change(name, |s| s.delayed = delayed)
    }

    fn stop(&self, name: &str) -> bool {
        self.change(name, |s| s.running = false).is_ok()
    }

    fn start(&self, name: &str) -> SysResult<()> {
        self.change(name, |s| s.running = true)
    }

    fn delete_service(&self, name: &str) -> SysResult<()> {
        self.0.services.borrow_mut().remove(name);
        self.delete(Root::Machine, &format!("{SERVICES}\\{name}"))
    }

    fn recreate(&self, name: &str, content: &[KeyNode]) -> SysResult<()> {
        for h in content {
            let key = format!("{SERVICES}\\{name}\\{}", h.key);
            let key = key.trim_end_matches('\\');
            self.create(Root::Machine, key)?;
            for (n, v) in &h.values {
                self.write(Root::Machine, key, n, v)?;
            }
        }
        let number = |n| Registry::read(self, Root::Machine, &format!("{SERVICES}\\{name}"), n).ok()??.as_number();
        let start_type = number("Start").unwrap_or_default();
        let delayed = number("DelayedAutostart") == Some(1);
        self.add_service(name, ServiceState { start_type, delayed, running: false });
        Ok(())
    }
}

impl Memory {
    fn change(&self, name: &str, change: impl FnOnce(&mut ServiceState)) -> SysResult<()> {
        self.0.services.borrow_mut().get_mut(name).map_or_else(not_found, |s| {
            change(s);
            Ok(())
        })
    }
}

impl Tasks for Memory {
    fn enabled(&self, path: &str) -> SysResult<Option<bool>> {
        Ok(self.0.tasks.borrow().get(path).copied())
    }

    fn set_enabled(&self, path: &str, enabled: bool) -> SysResult<()> {
        self.0.tasks.borrow_mut().get_mut(path).map_or_else(not_found, |t| {
            *t = enabled;
            Ok(())
        })
    }
}

impl Files for Memory {
    fn status(&self, path: &Path) -> FileState {
        match (path.is_absolute(), self.0.files.borrow().keys().any(|f| f.starts_with(path))) {
            (false, _) => FileState::Unchecked,
            (true, true) => FileState::Exists,
            (true, false) => FileState::Missing,
        }
    }

    fn children_of(&self, folder: &Path) -> Vec<Child> {
        let files = self.0.files.borrow();
        // A folder exists while it has something inside.
        let children: BTreeSet<PathBuf> = files
            .keys()
            .filter_map(|f| f.strip_prefix(folder).ok()?.components().next())
            .map(|c| folder.join(c))
            .collect();
        children
            .into_iter()
            .map(|path| Child {
                name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                is_regular_file: files.contains_key(&path),
                is_folder: !files.contains_key(&path),
                is_link: false,
                path,
            })
            .collect()
    }

    fn folder_size(&self, folder: &Path) -> Option<u64> {
        let files = self.0.files.borrow();
        let inside: Vec<_> = files.iter().filter(|(f, _)| f.starts_with(folder) && *f != folder).collect();
        (!inside.is_empty()).then(|| inside.iter().map(|(_, b)| b.len() as u64).sum())
    }

    fn read_shortcut(&self, path: &Path) -> SysResult<Vec<u8>> {
        self.0.files.borrow().get(path).cloned().map_or_else(not_found, Ok)
    }

    fn remove_shortcut(&self, path: &Path, expected: &[u8]) -> SysResult<()> {
        if self.read_shortcut(path)? != expected {
            return Err(SystemError::new("errors.shortcutChanged"));
        }
        self.0.files.borrow_mut().remove(path);
        Ok(())
    }

    fn restore_shortcut(&self, path: &Path, bytes: &[u8]) -> SysResult<()> {
        self.0.files.borrow_mut().entry(path.into()).or_insert_with(|| bytes.into());
        Ok(())
    }
}

impl Programs for Memory {
    fn expand(&self, text: &str) -> String {
        text.replace("%windir%", on_drive!("Windows"))
    }

    /// The content of a shortcut is simply its target.
    fn shortcut_target(&self, shortcut: &Path) -> Option<PathBuf> {
        let bytes = self.0.files.borrow().get(shortcut).cloned()?;
        String::from_utf8(bytes).ok().filter(|t| !t.is_empty()).map(PathBuf::from)
    }

    fn version(&self, _: &Path) -> Option<(String, String)> {
        None
    }

    fn translate(&self, resource: &str) -> Option<String> {
        (!resource.is_empty()).then(|| resource.into())
    }

    /// The image is simply where it comes from. Uninstallers have none.
    fn icon(&self, path: &Path, position: i32, _: u16) -> Option<Vec<u8>> {
        let text = format!("{},{position}", path.display());
        (Files::status(self, path) == FileState::Exists && !text.contains("unins")).then(|| text.into_bytes())
    }

    fn app_icon(&self, family: &str, _: u16) -> Option<Vec<u8>> {
        Some(family.into())
    }
}

impl HistoryStore for Memory {
    fn read(&self) -> Result<Vec<Entry>, Message> {
        Ok(self.history())
    }

    fn open(&self, operation: &str, id: &str) -> Result<Entry, Message> {
        let entry = self.0.history.borrow().get(&(operation.into(), id.into())).cloned();
        entry.ok_or_else(|| Message::raw("Not in the history."))
    }

    fn save(&self, entry: &Entry) -> Result<(), Message> {
        let key = (entry.operation.clone(), entry.id.clone());
        self.0.history.borrow_mut().insert(key, entry.clone());
        Ok(())
    }

    fn close(&self, operation: &str, id: &str, outcome: &Outcome) -> Result<(), Message> {
        let mut history = self.0.history.borrow_mut();
        let e = history.get_mut(&(operation.into(), id.into())).ok_or_else(|| Message::raw("Not in the history."))?;
        e.situation = outcome.situation.unwrap_or(e.situation);
        if let Some(n) = &outcome.note {
            e.note.clone_from(n);
        }
        if let Some(m) = &outcome.error {
            e.error.clone_from(m);
        }
        Ok(())
    }
}
