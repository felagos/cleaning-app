//! Lo que el núcleo necesita de fuera.

use crate::cambio::{Hoja, Raiz, Valor};
use crate::limpieza::{Balance, Hallazgo, Pieza, Zona};
use crate::motor::{Cierre, Entrada};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Causa {
    NoExiste,
    Denegado,
    Otra,
}

/// Fallo de una operación del sistema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorSistema {
    pub causa: Causa,
    pub codigo: u32,
    pub mensaje: String,
}

impl ErrorSistema {
    pub fn nuevo(mensaje: &str) -> Self {
        Self { causa: Causa::Otra, codigo: 0, mensaje: mensaje.into() }
    }

    /// Explicación para el usuario.
    pub fn motivo(&self) -> String {
        if self.causa == Causa::Denegado { "Windows no permite cambiarlo.".into() } else { self.mensaje.clone() }
    }
}

pub type Hecho<T> = Result<T, ErrorSistema>;

/// El registro de Windows. `Raiz::Usuario` es la rama del usuario para el que se creó el adaptador.
pub trait Registro {
    fn existe(&self, raiz: Raiz, clave: &str) -> bool;
    /// `None` si no existe la clave o el valor.
    fn leer(&self, raiz: Raiz, clave: &str, valor: &str) -> Hecho<Option<Valor>>;
    fn valores(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<(String, Valor)>>;
    fn subclaves(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<String>>;
    fn crear(&self, raiz: Raiz, clave: &str) -> Hecho<()>;
    /// Crea la clave si hace falta.
    fn escribir(&self, raiz: Raiz, clave: &str, valor: &str, dato: &Valor) -> Hecho<()>;
    fn quitar_valor(&self, raiz: Raiz, clave: &str, valor: &str) -> Hecho<()>;
    /// Borra la clave con todo lo que contiene.
    fn borrar(&self, raiz: Raiz, clave: &str) -> Hecho<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstadoServicio {
    /// Tipo de inicio, con los números de Windows.
    pub inicio: u32,
    pub diferido: bool,
    pub en_marcha: bool,
}

#[derive(Clone, Debug)]
pub struct DetalleServicio {
    pub inicio: u32,
    pub en_marcha: bool,
    pub visible: String,
    pub ruta: String,
    /// `None` si Windows no deja consultarlo.
    pub dependientes_activos: Option<Vec<String>>,
}

pub trait Servicios {
    /// Comprueba que se puede consultar el Administrador de servicios.
    fn comprobar(&self) -> Hecho<()>;
    fn existe(&self, nombre: &str) -> bool;
    fn estado(&self, nombre: &str) -> Hecho<EstadoServicio>;
    /// Para mostrarlo. `None` si no está instalado del todo.
    fn detalle(&self, nombre: &str) -> Hecho<Option<DetalleServicio>>;
    fn poner_inicio(&self, nombre: &str, inicio: u32) -> Hecho<()>;
    fn poner_diferido(&self, nombre: &str, diferido: bool) -> Hecho<()>;
    /// Pide la parada y espera un poco. Devuelve si ha terminado parado.
    fn parar(&self, nombre: &str) -> bool;
    /// No es un error que ya estuviera en marcha.
    fn arrancar(&self, nombre: &str) -> Hecho<()>;
    fn eliminar(&self, nombre: &str) -> Hecho<()>;
    /// Lo vuelve a crear, sin esperar a reiniciar, con todos los valores de su clave.
    fn recrear(&self, nombre: &str, contenido: &[Hoja]) -> Hecho<()>;
}

pub trait Tareas {
    /// `None` si la tarea no existe; en otro caso, si está habilitada.
    fn habilitada(&self, ruta: &str) -> Hecho<Option<bool>>;
    fn poner(&self, ruta: &str, habilitada: bool) -> Hecho<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Archivo {
    Existe,
    Falta,
    /// Está en un disco que ahora no está conectado o no se ha podido comprobar.
    SinComprobar,
}

#[derive(Clone, Debug)]
pub struct Hijo {
    pub ruta: PathBuf,
    pub nombre: String,
    pub es_archivo: bool,
    pub es_carpeta: bool,
    pub es_enlace: bool,
}

pub trait Archivos {
    fn estado(&self, ruta: &Path) -> Archivo;
    fn hijos(&self, carpeta: &Path) -> Vec<Hijo>;
    /// Contenido de un acceso directo. Falla si la ruta lleva en realidad a otro sitio.
    fn leer_acceso(&self, ruta: &Path) -> Hecho<Vec<u8>>;
    /// Solo lo borra si sigue conteniendo lo esperado.
    fn quitar_acceso(&self, ruta: &Path, esperado: &[u8]) -> Hecho<()>;
    /// Si ya existe otro en su lugar, lo respeta.
    fn devolver_acceso(&self, ruta: &Path, bytes: &[u8]) -> Hecho<()>;
}

/// Lo que Windows sabe de los programas instalados.
pub trait Programas {
    /// Sustituye las variables de entorno, como `%windir%`.
    fn expandir(&self, texto: &str) -> String;
    fn destino_de_acceso(&self, acceso: &Path) -> Option<PathBuf>;
    /// Descripción y empresa que declara un ejecutable.
    fn version(&self, ruta: &Path) -> Option<(String, String)>;
    /// Nombre en el idioma del usuario a partir de una referencia `@{paquete?ms-resource:…}`.
    fn traducir(&self, recurso: &str) -> Option<String>;
}

/// El equipo visto por un usuario. Se crea en el hilo que lo usa.
pub struct Sistema {
    pub registro: Box<dyn Registro>,
    pub servicios: Box<dyn Servicios>,
    pub tareas: Box<dyn Tareas>,
    pub archivos: Box<dyn Archivos>,
    pub programas: Box<dyn Programas>,
}

/// Dónde se guarda el historial. Los errores ya vienen explicados para el usuario.
pub trait Almacen {
    /// De la más reciente a la más antigua.
    fn leer(&self) -> Result<Vec<Entrada>, String>;
    fn abrir(&self, operacion: &str, id: &str) -> Result<Entrada, String>;
    /// Guarda la entrada con su copia. Si falla, no se debe cambiar nada.
    fn guardar(&self, entrada: &Entrada) -> Result<(), String>;
    fn cerrar(&self, operacion: &str, id: &str, cierre: &Cierre) -> Result<(), String>;
}

pub enum Fallo {
    /// No se aceptó el permiso de administrador.
    Rechazado,
    Otro(String),
}

/// Ejecuta una orden con permisos de administrador y espera a que termine.
pub trait Elevador {
    fn pedir(&self, argumentos: &str) -> Result<(), Fallo>;
}

/// Mide y borra archivos y rastros. No tiene vuelta atrás.
pub trait Limpiador: Sync {
    fn analizar(&self, zona: &'static Zona, cancelado: &dyn Fn() -> bool) -> Hallazgo;
    fn borrar(&self, piezas: &[Pieza]) -> Balance;
}

/// Por aquí devuelve el proceso con permisos el resultado de una limpieza.
pub trait Buzon {
    fn dejar(&self, operacion: &str, balance: Balance) -> Result<(), String>;
    fn recoger(&self, operacion: &str) -> Result<Balance, String>;
}
