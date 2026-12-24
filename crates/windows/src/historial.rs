use crate::error::no_existe;
use crate::registro::valor;
use limpiador_nucleo::limpieza::Balance;
use limpiador_nucleo::motor::{Cierre, Entrada, Situacion};
use limpiador_nucleo::puertos::{Almacen, Buzon};
use windows::core::Error;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

const RUTA_HISTORIAL: &str = r"SOFTWARE\LimpiadorWindows\Historial";
const RUTA_LIMPIEZA: &str = r"SOFTWARE\LimpiadorWindows\Limpieza";

/// Está en `HKLM`: todos pueden leerlo, pero solo un administrador puede escribirlo, de modo que un
/// programa sin permisos no puede alterar lo que se restaurará.
pub struct Historial {
    raiz: &'static Key,
    ruta: String,
}

impl Historial {
    pub fn del_equipo() -> Self {
        Self { raiz: LOCAL_MACHINE, ruta: RUTA_HISTORIAL.into() }
    }

    /// Historial aparte para las pruebas.
    pub fn de_prueba(equipo: bool, ruta: &str) -> Self {
        Self { raiz: if equipo { LOCAL_MACHINE } else { CURRENT_USER }, ruta: ruta.into() }
    }

    /// Borra este historial. Solo lo usan las pruebas.
    pub fn borrar_prueba(self) -> windows::core::Result<()> {
        assert!(self.ruta != RUTA_HISTORIAL, "el historial real no se borra");
        self.raiz.remove_tree(&self.ruta)
    }

    fn clave(&self, operacion: &str, id: &str) -> String {
        format!("{}\\{operacion}\\{id}", self.ruta)
    }
}

fn entrada(k: &Key, operacion: &str, id: &str) -> Entrada {
    let texto = |n: &str| k.get_string(n).unwrap_or_default();
    Entrada {
        operacion: operacion.into(),
        id: id.into(),
        nombre: texto("Nombre"),
        quitado: texto("Accion") == "quitar",
        situacion: Situacion::de_texto(&texto("Situacion")),
        fecha: k.get_u64("Fecha").unwrap_or_default(),
        sid: texto("Sid"),
        copias: k.get_value("Copia").map(|v| valor(&v).como_lista()).unwrap_or_default(),
        nota: texto("Nota"),
        error: texto("Error"),
    }
}

impl Almacen for Historial {
    fn leer(&self) -> Result<Vec<Entrada>, String> {
        let error = |e: Error| format!("No se pudo leer el historial. {}", e.message());
        let base = match self.raiz.open(&self.ruta) {
            Ok(k) => k,
            Err(e) if no_existe(&e) => return Ok(Vec::new()),
            Err(e) => return Err(error(e)),
        };
        let mut entradas = Vec::new();
        for operacion in base.keys().map_err(error)? {
            let clave = base.open(&operacion).map_err(error)?;
            for id in clave.keys().map_err(error)? {
                entradas.push(entrada(&clave.open(&id).map_err(error)?, &operacion, &id));
            }
        }
        entradas.sort_by(|a, b| b.operacion.cmp(&a.operacion).then_with(|| a.id.cmp(&b.id)));
        Ok(entradas)
    }

    fn abrir(&self, operacion: &str, id: &str) -> Result<Entrada, String> {
        let k = self.raiz.open(self.clave(operacion, id));
        k.map(|k| entrada(&k, operacion, id)).map_err(|e| format!("No se pudo usar el historial. {}", e.message()))
    }

    fn guardar(&self, e: &Entrada) -> Result<(), String> {
        let escribir = || {
            let k = self.raiz.create(self.clave(&e.operacion, &e.id))?;
            k.set_string("Situacion", e.situacion.a_texto())?;
            k.set_u64("Fecha", e.fecha)?;
            k.set_string("Sid", &e.sid)?;
            k.set_string("Nombre", &e.nombre)?;
            k.set_string("Accion", if e.quitado { "quitar" } else { "desactivar" })?;
            if !e.copias.is_empty() {
                k.set_multi_string("Copia", &e.copias.iter().map(String::as_str).collect::<Vec<_>>())?;
            }
            Ok(())
        };
        escribir().map_err(|e: Error| format!("No se pudo guardar la copia. {}", e.message()))
    }

    fn cerrar(&self, operacion: &str, id: &str, cierre: &Cierre) -> Result<(), String> {
        let escribir = || {
            let k = self.raiz.options().read().write().open(self.clave(operacion, id))?;
            if let Some(n) = &cierre.nota {
                k.set_string("Nota", n)?;
            }
            if let Some(m) = &cierre.error {
                k.set_string("Error", m)?;
            }
            // Al final: es lo que da el cambio por terminado.
            cierre.situacion.map_or(Ok(()), |s| k.set_string("Situacion", s.a_texto()))
        };
        escribir().map_err(|e| format!("No se pudo usar el historial. {}", e.message()))
    }
}

/// El balance de la última limpieza, en `HKLM` por lo mismo que el historial.
pub struct BuzonRegistro;

impl Buzon for BuzonRegistro {
    fn dejar(&self, operacion: &str, b: Balance) -> Result<(), String> {
        let escribir = || {
            let k = LOCAL_MACHINE.create(RUTA_LIMPIEZA)?;
            k.set_u64("Bytes", b.bytes)?;
            k.set_u64("Borrados", b.borrados)?;
            k.set_u64("Omitidos", b.omitidos)?;
            k.set_string("Operacion", operacion)
        };
        escribir().map_err(|e| e.message())
    }

    fn recoger(&self, operacion: &str) -> Result<Balance, String> {
        let leer = || {
            let k = LOCAL_MACHINE.open(RUTA_LIMPIEZA)?;
            let balance = Balance {
                bytes: k.get_u64("Bytes")?,
                borrados: k.get_u64("Borrados")?,
                omitidos: k.get_u64("Omitidos")?,
            };
            Ok((k.get_string("Operacion")?, balance))
        };
        match leer() {
            Ok((o, balance)) if o == operacion => Ok(balance),
            Ok(_) => Err("No se pudo leer el resultado.".into()),
            Err(e) => Err(format!("No se pudo leer el resultado. {}", Error::message(&e))),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cambiarlas dejaría sin deshacer lo que ya está guardado.
    #[test]
    fn las_rutas_guardadas_no_cambian() {
        assert_eq!(RUTA_HISTORIAL, r"SOFTWARE\LimpiadorWindows\Historial");
        assert_eq!(RUTA_LIMPIEZA, r"SOFTWARE\LimpiadorWindows\Limpieza");
    }
}
