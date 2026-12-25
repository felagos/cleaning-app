use crate::error::{not_found, translate};
use cleaner_core::change::{RegValue, Root};
use cleaner_core::ports::{Registry, SysResult};
use windows_registry::{Key, LOCAL_MACHINE, Type, USERS, Value};

pub struct WindowsRegistry {
    sid: String,
}

pub fn value(v: &Value) -> RegValue {
    RegValue { value_type: v.ty().into(), bytes: v.to_vec() }
}

impl WindowsRegistry {
    pub fn new(sid: &str) -> Self {
        Self { sid: sid.into() }
    }

    /// Actual root and path of a key.
    fn branch(&self, root: Root, key: &str) -> (&'static Key, String) {
        match root {
            Root::Machine => (LOCAL_MACHINE, key.into()),
            Root::User => (USERS, format!("{}\\{key}", self.sid)),
        }
    }

    fn open(&self, root: Root, key: &str) -> windows::core::Result<Key> {
        let (base, path) = self.branch(root, key);
        base.open(path)
    }
}

impl Registry for WindowsRegistry {
    fn exists(&self, root: Root, key: &str) -> bool {
        self.open(root, key).is_ok()
    }

    fn read(&self, root: Root, key: &str, name: &str) -> SysResult<Option<RegValue>> {
        match self.open(root, key).and_then(|k| k.get_value(name)) {
            Ok(v) => Ok(Some(value(&v))),
            Err(e) if not_found(&e) => Ok(None),
            Err(e) => Err(translate(e)),
        }
    }

    fn values(&self, root: Root, key: &str) -> SysResult<Vec<(String, RegValue)>> {
        let k = self.open(root, key).map_err(translate)?;
        Ok(k.values().map_err(translate)?.map(|(n, v)| (n, value(&v))).collect())
    }

    fn subkeys(&self, root: Root, key: &str) -> SysResult<Vec<String>> {
        let k = self.open(root, key).map_err(translate)?;
        Ok(k.keys().map_err(translate)?.collect())
    }

    fn create(&self, root: Root, key: &str) -> SysResult<()> {
        let (base, path) = self.branch(root, key);
        base.create(path).map(drop).map_err(translate)
    }

    fn write(&self, root: Root, key: &str, name: &str, data: &RegValue) -> SysResult<()> {
        let (base, path) = self.branch(root, key);
        base.create(path).and_then(|k| k.set_bytes(name, Type::from(data.value_type), &data.bytes)).map_err(translate)
    }

    fn remove_value(&self, root: Root, key: &str, name: &str) -> SysResult<()> {
        let (base, path) = self.branch(root, key);
        base.options().read().write().open(path).and_then(|k| k.remove_value(name)).map_err(translate)
    }

    fn delete(&self, root: Root, key: &str) -> SysResult<()> {
        let (base, path) = self.branch(root, key);
        base.remove_tree(path).map_err(translate)
    }
}
