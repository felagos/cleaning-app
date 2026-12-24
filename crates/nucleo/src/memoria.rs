//! Un equipo de mentira. Sirve para probar el núcleo sin tocar el de verdad.

use crate::cambio::{Hoja, Raiz, SERVICIOS, Valor};
use crate::motor::{Cierre, Entrada};
use crate::puertos::{
    Almacen, Archivo, Archivos, Causa, DetalleServicio, ErrorSistema, EstadoServicio, Hecho, Hijo, Programas, Registro,
    Servicios, Sistema, Tareas,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

type Clave = (bool, String);

/// Copiarlo no duplica los datos: todas las copias son el mismo equipo.
#[derive(Clone, Default)]
pub struct Memoria(Rc<Datos>);

#[derive(Default)]
struct Datos {
    claves: RefCell<BTreeMap<Clave, BTreeMap<String, Valor>>>,
    /// Escribir en esta clave da un error de permiso.
    protegida: RefCell<Option<String>>,
    servicios: RefCell<BTreeMap<String, EstadoServicio>>,
    tareas: RefCell<BTreeMap<String, bool>>,
    archivos: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    historial: RefCell<BTreeMap<(String, String), Entrada>>,
}

fn no_existe<T>() -> Hecho<T> {
    Err(ErrorSistema { causa: Causa::NoExiste, codigo: 2, mensaje: "No existe.".into() })
}

fn en(raiz: Raiz, clave: &str) -> Clave {
    (raiz == Raiz::Equipo, clave.to_lowercase())
}

impl Memoria {
    pub fn sistema(&self) -> Sistema {
        Sistema {
            registro: Box::new(self.clone()),
            servicios: Box::new(self.clone()),
            tareas: Box::new(self.clone()),
            archivos: Box::new(self.clone()),
            programas: Box::new(self.clone()),
        }
    }

    pub fn proteger(&self, clave: &str) {
        *self.0.protegida.borrow_mut() = Some(clave.to_lowercase());
    }

    pub fn poner_servicio(&self, nombre: &str, estado: EstadoServicio) {
        self.0.servicios.borrow_mut().insert(nombre.into(), estado);
    }

    pub fn poner_tarea(&self, ruta: &str, habilitada: bool) {
        self.0.tareas.borrow_mut().insert(ruta.into(), habilitada);
    }

    pub fn historial(&self) -> Vec<Entrada> {
        self.0.historial.borrow().values().rev().cloned().collect()
    }

    /// Todo lo que se puede cambiar, para comparar antes y después.
    pub fn foto(&self) -> String {
        format!("{:?}{:?}{:?}{:?}", self.0.claves, self.0.servicios, self.0.tareas, self.0.archivos)
    }
}

impl Registro for Memoria {
    fn existe(&self, raiz: Raiz, clave: &str) -> bool {
        self.0.claves.borrow().contains_key(&en(raiz, clave))
    }

    fn leer(&self, raiz: Raiz, clave: &str, valor: &str) -> Hecho<Option<Valor>> {
        Ok(self.0.claves.borrow().get(&en(raiz, clave)).and_then(|k| k.get(valor).cloned()))
    }

    fn valores(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<(String, Valor)>> {
        let claves = self.0.claves.borrow();
        let Some(k) = claves.get(&en(raiz, clave)) else { return no_existe() };
        Ok(k.iter().map(|(n, v)| (n.clone(), v.clone())).collect())
    }

    fn subclaves(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<String>> {
        if !Registro::existe(self, raiz, clave) {
            return no_existe();
        }
        let (equipo, prefijo) = en(raiz, &format!("{clave}\\"));
        let claves = self.0.claves.borrow();
        Ok(claves
            .keys()
            .filter(|(e, _)| *e == equipo)
            .filter_map(|(_, k)| k.strip_prefix(&prefijo).filter(|r| !r.contains('\\')).map(Into::into))
            .collect())
    }

    fn crear(&self, raiz: Raiz, clave: &str) -> Hecho<()> {
        if self.0.protegida.borrow().as_ref().is_some_and(|p| clave.to_lowercase().starts_with(p)) {
            return Err(ErrorSistema { causa: Causa::Denegado, codigo: 5, mensaje: "Denegado.".into() });
        }
        let partes: Vec<_> = clave.split('\\').collect();
        for n in 1..=partes.len() {
            self.0.claves.borrow_mut().entry(en(raiz, &partes[..n].join("\\"))).or_default();
        }
        Ok(())
    }

    fn escribir(&self, raiz: Raiz, clave: &str, valor: &str, dato: &Valor) -> Hecho<()> {
        self.crear(raiz, clave)?;
        self.0.claves.borrow_mut().entry(en(raiz, clave)).or_default().insert(valor.into(), dato.clone());
        Ok(())
    }

    fn quitar_valor(&self, raiz: Raiz, clave: &str, valor: &str) -> Hecho<()> {
        let quitado = self.0.claves.borrow_mut().get_mut(&en(raiz, clave)).and_then(|k| k.remove(valor));
        if quitado.is_some() { Ok(()) } else { no_existe() }
    }

    fn borrar(&self, raiz: Raiz, clave: &str) -> Hecho<()> {
        let (equipo, propia) = en(raiz, clave);
        let dentro = format!("{propia}\\");
        self.0.claves.borrow_mut().retain(|(e, k), _| *e != equipo || (*k != propia && !k.starts_with(&dentro)));
        Ok(())
    }
}

impl Servicios for Memoria {
    fn comprobar(&self) -> Hecho<()> {
        Ok(())
    }

    fn existe(&self, nombre: &str) -> bool {
        self.0.servicios.borrow().contains_key(nombre)
    }

    fn estado(&self, nombre: &str) -> Hecho<EstadoServicio> {
        self.0.servicios.borrow().get(nombre).copied().map_or_else(no_existe, Ok)
    }

    fn detalle(&self, nombre: &str) -> Hecho<Option<DetalleServicio>> {
        Ok(self.0.servicios.borrow().get(nombre).map(|s| DetalleServicio {
            inicio: s.inicio,
            en_marcha: s.en_marcha,
            visible: nombre.into(),
            ruta: String::new(),
            dependientes_activos: Some(Vec::new()),
        }))
    }

    fn poner_inicio(&self, nombre: &str, inicio: u32) -> Hecho<()> {
        self.cambiar(nombre, |s| s.inicio = inicio)
    }

    fn poner_diferido(&self, nombre: &str, diferido: bool) -> Hecho<()> {
        self.cambiar(nombre, |s| s.diferido = diferido)
    }

    fn parar(&self, nombre: &str) -> bool {
        self.cambiar(nombre, |s| s.en_marcha = false).is_ok()
    }

    fn arrancar(&self, nombre: &str) -> Hecho<()> {
        self.cambiar(nombre, |s| s.en_marcha = true)
    }

    fn eliminar(&self, nombre: &str) -> Hecho<()> {
        self.0.servicios.borrow_mut().remove(nombre);
        self.borrar(Raiz::Equipo, &format!("{SERVICIOS}\\{nombre}"))
    }

    fn recrear(&self, nombre: &str, contenido: &[Hoja]) -> Hecho<()> {
        for h in contenido {
            let clave = format!("{SERVICIOS}\\{nombre}\\{}", h.clave);
            let clave = clave.trim_end_matches('\\');
            self.crear(Raiz::Equipo, clave)?;
            for (n, v) in &h.valores {
                self.escribir(Raiz::Equipo, clave, n, v)?;
            }
        }
        let numero = |n| Registro::leer(self, Raiz::Equipo, &format!("{SERVICIOS}\\{nombre}"), n).ok()??.como_numero();
        let inicio = numero("Start").unwrap_or_default();
        let diferido = numero("DelayedAutostart") == Some(1);
        self.poner_servicio(nombre, EstadoServicio { inicio, diferido, en_marcha: false });
        Ok(())
    }
}

impl Memoria {
    fn cambiar(&self, nombre: &str, cambio: impl FnOnce(&mut EstadoServicio)) -> Hecho<()> {
        self.0.servicios.borrow_mut().get_mut(nombre).map_or_else(no_existe, |s| {
            cambio(s);
            Ok(())
        })
    }
}

impl Tareas for Memoria {
    fn habilitada(&self, ruta: &str) -> Hecho<Option<bool>> {
        Ok(self.0.tareas.borrow().get(ruta).copied())
    }

    fn poner(&self, ruta: &str, habilitada: bool) -> Hecho<()> {
        self.0.tareas.borrow_mut().get_mut(ruta).map_or_else(no_existe, |t| {
            *t = habilitada;
            Ok(())
        })
    }
}

impl Archivos for Memoria {
    fn estado(&self, ruta: &Path) -> Archivo {
        match (ruta.is_absolute(), self.0.archivos.borrow().contains_key(ruta)) {
            (false, _) => Archivo::SinComprobar,
            (true, true) => Archivo::Existe,
            (true, false) => Archivo::Falta,
        }
    }

    fn hijos(&self, carpeta: &Path) -> Vec<Hijo> {
        let archivos = self.0.archivos.borrow();
        let hijos = archivos.keys().filter(|r| r.parent() == Some(carpeta));
        hijos
            .map(|r| Hijo {
                ruta: r.clone(),
                nombre: r.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                es_archivo: true,
                es_carpeta: false,
                es_enlace: false,
            })
            .collect()
    }

    fn leer_acceso(&self, ruta: &Path) -> Hecho<Vec<u8>> {
        self.0.archivos.borrow().get(ruta).cloned().map_or_else(no_existe, Ok)
    }

    fn quitar_acceso(&self, ruta: &Path, esperado: &[u8]) -> Hecho<()> {
        if self.leer_acceso(ruta)? != esperado {
            return Err(ErrorSistema::nuevo("Ha cambiado."));
        }
        self.0.archivos.borrow_mut().remove(ruta);
        Ok(())
    }

    fn devolver_acceso(&self, ruta: &Path, bytes: &[u8]) -> Hecho<()> {
        self.0.archivos.borrow_mut().entry(ruta.into()).or_insert_with(|| bytes.into());
        Ok(())
    }
}

impl Programas for Memoria {
    fn expandir(&self, texto: &str) -> String {
        texto.replace("%windir%", r"C:\Windows")
    }

    /// El contenido de un acceso es, sin más, su destino.
    fn destino_de_acceso(&self, acceso: &Path) -> Option<PathBuf> {
        let bytes = self.0.archivos.borrow().get(acceso).cloned()?;
        String::from_utf8(bytes).ok().filter(|t| !t.is_empty()).map(PathBuf::from)
    }

    fn version(&self, _: &Path) -> Option<(String, String)> {
        None
    }

    fn traducir(&self, recurso: &str) -> Option<String> {
        (!recurso.is_empty()).then(|| recurso.into())
    }
}

impl Almacen for Memoria {
    fn leer(&self) -> Result<Vec<Entrada>, String> {
        Ok(self.historial())
    }

    fn abrir(&self, operacion: &str, id: &str) -> Result<Entrada, String> {
        let entrada = self.0.historial.borrow().get(&(operacion.into(), id.into())).cloned();
        entrada.ok_or_else(|| "No está en el historial.".into())
    }

    fn guardar(&self, entrada: &Entrada) -> Result<(), String> {
        let clave = (entrada.operacion.clone(), entrada.id.clone());
        self.0.historial.borrow_mut().insert(clave, entrada.clone());
        Ok(())
    }

    fn cerrar(&self, operacion: &str, id: &str, cierre: &Cierre) -> Result<(), String> {
        let mut historial = self.0.historial.borrow_mut();
        let e = historial.get_mut(&(operacion.into(), id.into())).ok_or("No está en el historial.")?;
        e.situacion = cierre.situacion.unwrap_or(e.situacion);
        if let Some(n) = &cierre.nota {
            e.nota.clone_from(n);
        }
        if let Some(m) = &cierre.error {
            e.error.clone_from(m);
        }
        Ok(())
    }
}
