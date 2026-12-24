//! El contrato que cumple cada función que cambia algo recuperable.

use crate::cambio::Paso;
use crate::puertos::Sistema;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    Desactivar,
    Quitar,
}

impl Modo {
    pub(crate) fn a_texto(self) -> &'static str {
        if self == Self::Quitar { "quitar" } else { "desactivar" }
    }

    pub(crate) fn de_texto(texto: &str) -> Option<Self> {
        [Self::Desactivar, Self::Quitar].into_iter().find(|m| m.a_texto() == texto)
    }
}

/// Lo que un área quiere cambiar en uno de sus elementos.
pub struct Propuesta {
    pub id: String,
    pub nombre: String,
    /// Sin pasos, ya estaba como se pide y no se toca. Si es un error, consta en el historial.
    pub pasos: Result<Vec<Paso>, String>,
}

/// Una función de la aplicación. Solo propone cambios: copiarlos, aplicarlos, anotarlos y
/// deshacerlos es siempre cosa del [`motor`](crate::motor).
pub trait AreaReversible: Sync {
    /// Argumento que la identifica ante el proceso con permisos, como `--aplicar`.
    fn orden(&self) -> &'static str;

    fn modos(&self) -> &'static [Modo];

    /// Si un identificador puede ser suyo. Lo comprueba el proceso con permisos antes de nada, así
    /// que debe rechazar todo lo que no conozca. Dos áreas no pueden reconocer el mismo.
    fn reconoce(&self, id: &str) -> bool;

    /// Cómo se cuenta en el historial que algo suyo se ha quitado.
    fn al_quitar(&self) -> &'static str {
        "Quitado"
    }

    /// Busca de nuevo los elementos y prepara sus pasos. De fuera solo llega el identificador.
    ///
    /// Es un iterador para que cada elemento se copie justo antes de cambiarlo, cuando los
    /// anteriores ya están cambiados.
    fn proponer<'a>(
        &'a self,
        modo: Modo,
        ids: &'a [String],
        sid: &str,
        sistema: &'a Sistema,
    ) -> Box<dyn Iterator<Item = Propuesta> + 'a>;
}

/// Identificador estable a partir de lo que distingue a un elemento. FNV-1a de 64 bits: solo
/// distingue entradas, no protege nada.
pub fn identificador(prefijo: &str, texto: &str) -> String {
    let h = texto
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{prefijo}-{h:016x}")
}

pub fn es_identificador(prefijo: &str, texto: &str) -> bool {
    texto
        .strip_prefix(prefijo)
        .and_then(|t| t.strip_prefix('-'))
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_identificadores_son_estables_y_validos() {
        let a = identificador("inicio", "rUsuario|Run|Steam");
        assert_eq!(a, identificador("inicio", "rusuario|run|STEAM"));
        assert_ne!(a, identificador("inicio", "rEquipo|Run|Steam"));
        assert!(es_identificador("inicio", &a) && !es_identificador("resto", &a));
        assert!(!es_identificador("inicio", r"inicio-..\..\aaaaaaaaaa") && !es_identificador("inicio", "TrkWks"));
        // Así está en el historial de la versión 0.1.0.
        assert_eq!(identificador("resto", "servicio|X"), "resto-2a40a080a1a74cb1");
    }
}
