//! Servicios, telemetría y funciones de IA que se pueden desactivar.

mod elementos;
mod lectura;

use crate::area::{AreaReversible, Modo, Propuesta};
use crate::cambio::{Accion, Copia, Paso, Raiz, Valor};
use crate::motor::INICIO_DESHABILITADO;
use crate::puertos::{Hecho, Sistema};

pub use elementos::CATALOGO;
pub use lectura::{Estado, Lectura};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categoria {
    Servicios,
    Telemetria,
    Ia,
}

impl Categoria {
    pub const TODAS: [Self; 3] = [Self::Servicios, Self::Telemetria, Self::Ia];

    pub fn clave(self) -> &'static str {
        match self {
            Self::Servicios => "servicios",
            Self::Telemetria => "telemetria",
            Self::Ia => "ia",
        }
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Servicios => "Servicios",
            Self::Telemetria => "Telemetría",
            Self::Ia => "Funciones de IA",
        }
    }

    pub fn descripcion(self) -> &'static str {
        match self {
            Self::Servicios => "Programas que Windows ejecuta en segundo plano y puedes desactivar.",
            Self::Telemetria => "Datos de uso y diagnóstico que Windows recopila o envía.",
            Self::Ia => "Funciones de inteligencia artificial de Windows y sus aplicaciones.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Riesgo {
    /// Poca gente lo echará en falta. Es lo único que muestra el modo sencillo.
    Bajo,
    /// Puede afectar a funciones que mucha gente usa. Solo en el modo avanzado.
    Medio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dato {
    Numero(u32),
    Texto(&'static str),
}

/// Un valor del registro y el dato que significa «desactivado».
#[derive(Clone, Copy, Debug)]
pub struct Regla {
    pub raiz: Raiz,
    pub clave: &'static str,
    pub valor: &'static str,
    pub desactivado: Dato,
}

#[derive(Clone, Copy, Debug)]
pub enum Mecanismo {
    Servicio(&'static str),
    /// Rutas completas de tareas programadas. Se ignoran las que no existan en este equipo.
    Tareas(&'static [&'static str]),
    /// Cada grupo es un ajuste; basta con que se cumpla una de sus reglas para darlo por bloqueado.
    Ajustes {
        grupos: &'static [&'static [Regla]],
        /// Windows lo trae desactivado cuando el valor no existe.
        ausente_es_desactivado: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Elemento {
    pub id: &'static str,
    pub categoria: Categoria,
    pub nombre: &'static str,
    pub que_hace: &'static str,
    pub pierdes: &'static str,
    pub riesgo: Riesgo,
    pub mecanismo: Mecanismo,
}

/// Elemento del catálogo con ese identificador.
pub fn buscar(id: &str) -> Option<&'static Elemento> {
    CATALOGO.iter().find(|e| e.id == id)
}

/// El área del catálogo. En las pruebas lleva otros elementos.
pub struct Catalogo(pub &'static [Elemento]);

impl Catalogo {
    pub const DE_WINDOWS: Self = Self(CATALOGO);

    /// Lee todos los elementos. Los que no existen en este equipo no aparecen.
    pub fn leer(&self, sistema: &Sistema) -> Result<Vec<Lectura>, String> {
        lectura::leer(self.0, sistema)
    }
}

impl AreaReversible for Catalogo {
    fn orden(&self) -> &'static str {
        "--aplicar"
    }

    fn modos(&self) -> &'static [Modo] {
        &[Modo::Desactivar]
    }

    fn reconoce(&self, id: &str) -> bool {
        self.0.iter().any(|e| e.id == id)
    }

    fn proponer<'a>(
        &'a self,
        _: Modo,
        ids: &'a [String],
        _: &str,
        sistema: &'a Sistema,
    ) -> Box<dyn Iterator<Item = Propuesta> + 'a> {
        Box::new(ids.iter().filter_map(|id| self.0.iter().find(|e| e.id == id)).map(|e| Propuesta {
            id: e.id.into(),
            nombre: e.nombre.into(),
            pasos: preparar(e, sistema).map_err(|e| e.motivo()),
        }))
    }
}

impl Dato {
    fn valor(self) -> Valor {
        match self {
            Self::Numero(n) => Valor::numero(n),
            Self::Texto(t) => Valor::texto(t),
        }
    }
}

fn cumple(regla: &Regla, s: &Sistema, ausente_es_desactivado: bool) -> Hecho<bool> {
    let actual = s.registro.leer(regla.raiz, regla.clave, regla.valor)?;
    Ok(actual.map_or(ausente_es_desactivado, |v| v == regla.desactivado.valor()))
}

fn preparar(e: &Elemento, s: &Sistema) -> Hecho<Vec<Paso>> {
    let mut pasos = Vec::new();
    match e.mecanismo {
        Mecanismo::Servicio(nombre) => {
            let actual = s.servicios.estado(nombre)?;
            if actual.inicio != INICIO_DESHABILITADO {
                let copia = Copia::Servicio {
                    nombre: nombre.into(),
                    inicio: actual.inicio,
                    diferido: actual.diferido,
                    en_marcha: actual.en_marcha,
                };
                pasos.push(Paso { copia, accion: Accion::Desactivar });
            }
        }
        Mecanismo::Tareas(rutas) => {
            for ruta in rutas {
                if s.tareas.habilitada(ruta)? == Some(true) {
                    pasos.push(Paso { copia: Copia::Tarea { ruta: (*ruta).into() }, accion: Accion::Desactivar });
                }
            }
        }
        Mecanismo::Ajustes { grupos, ausente_es_desactivado } => {
            for grupo in grupos {
                let mut bloqueado = false;
                for regla in *grupo {
                    bloqueado |= cumple(regla, s, ausente_es_desactivado)?;
                }
                if bloqueado {
                    continue;
                }
                // La primera regla de cada grupo es la que se escribe.
                let r = &grupo[0];
                pasos.push(Paso {
                    copia: s.copiar_valor(r.raiz, r.clave, r.valor)?,
                    accion: Accion::Escribir(r.desactivado.valor()),
                });
            }
        }
    }
    Ok(pasos)
}
