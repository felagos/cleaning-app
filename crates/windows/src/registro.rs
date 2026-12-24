use crate::error::{no_existe, traducir};
use limpiador_nucleo::cambio::{Raiz, Valor};
use limpiador_nucleo::puertos::{Hecho, Registro};
use windows_registry::{Key, LOCAL_MACHINE, Type, USERS, Value};

pub struct RegistroWindows {
    sid: String,
}

pub fn valor(v: &Value) -> Valor {
    Valor { tipo: v.ty().into(), bytes: v.to_vec() }
}

impl RegistroWindows {
    pub fn nuevo(sid: &str) -> Self {
        Self { sid: sid.into() }
    }

    /// Raíz y ruta reales de una clave.
    fn rama(&self, raiz: Raiz, clave: &str) -> (&'static Key, String) {
        match raiz {
            Raiz::Equipo => (LOCAL_MACHINE, clave.into()),
            Raiz::Usuario => (USERS, format!("{}\\{clave}", self.sid)),
        }
    }

    fn abrir(&self, raiz: Raiz, clave: &str) -> windows::core::Result<Key> {
        let (base, ruta) = self.rama(raiz, clave);
        base.open(ruta)
    }
}

impl Registro for RegistroWindows {
    fn existe(&self, raiz: Raiz, clave: &str) -> bool {
        self.abrir(raiz, clave).is_ok()
    }

    fn leer(&self, raiz: Raiz, clave: &str, nombre: &str) -> Hecho<Option<Valor>> {
        match self.abrir(raiz, clave).and_then(|k| k.get_value(nombre)) {
            Ok(v) => Ok(Some(valor(&v))),
            Err(e) if no_existe(&e) => Ok(None),
            Err(e) => Err(traducir(e)),
        }
    }

    fn valores(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<(String, Valor)>> {
        let k = self.abrir(raiz, clave).map_err(traducir)?;
        Ok(k.values().map_err(traducir)?.map(|(n, v)| (n, valor(&v))).collect())
    }

    fn subclaves(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<String>> {
        let k = self.abrir(raiz, clave).map_err(traducir)?;
        Ok(k.keys().map_err(traducir)?.collect())
    }

    fn crear(&self, raiz: Raiz, clave: &str) -> Hecho<()> {
        let (base, ruta) = self.rama(raiz, clave);
        base.create(ruta).map(drop).map_err(traducir)
    }

    fn escribir(&self, raiz: Raiz, clave: &str, nombre: &str, dato: &Valor) -> Hecho<()> {
        let (base, ruta) = self.rama(raiz, clave);
        base.create(ruta).and_then(|k| k.set_bytes(nombre, Type::from(dato.tipo), &dato.bytes)).map_err(traducir)
    }

    fn quitar_valor(&self, raiz: Raiz, clave: &str, nombre: &str) -> Hecho<()> {
        let (base, ruta) = self.rama(raiz, clave);
        base.options().read().write().open(ruta).and_then(|k| k.remove_value(nombre)).map_err(traducir)
    }

    fn borrar(&self, raiz: Raiz, clave: &str) -> Hecho<()> {
        let (base, ruta) = self.rama(raiz, clave);
        base.remove_tree(ruta).map_err(traducir)
    }
}
