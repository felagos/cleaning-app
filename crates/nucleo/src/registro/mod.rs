//! Entradas del registro y accesos directos que apuntan a algo que ya no existe.
//!
//! Solo se ofrece lo que se puede comprobar: una ruta completa, en un disco conectado, que falta.
//! Ante la duda (disco desconectado, red, falta de permiso, orden que no se entiende) no se ofrece.

mod busqueda;

use crate::area::{AreaReversible, Modo, Propuesta, es_identificador, identificador};
use crate::cambio::{Accion, Paso, Raiz, SERVICIOS};
use crate::puertos::{Hecho, Sistema};
use std::path::PathBuf;

const PREFIJO: &str = "resto";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Seccion {
    Desinstaladores,
    Rutas,
    Accesos,
    Compartidas,
    Sonidos,
    Ayuda,
    Servicios,
}

impl Seccion {
    pub const TODAS: [Self; 7] = [
        Self::Servicios,
        Self::Desinstaladores,
        Self::Rutas,
        Self::Accesos,
        Self::Compartidas,
        Self::Sonidos,
        Self::Ayuda,
    ];

    pub fn titulo(self) -> &'static str {
        match self {
            Self::Desinstaladores => "Programas ya desinstalados",
            Self::Rutas => "Rutas de programas",
            Self::Accesos => "Accesos directos rotos",
            Self::Compartidas => "Archivos compartidos",
            Self::Sonidos => "Sonidos",
            Self::Ayuda => "Archivos de ayuda",
            Self::Servicios => "Servicios sin programa",
        }
    }

    pub fn que_es(self) -> &'static str {
        match self {
            Self::Desinstaladores => "Siguen en la lista de aplicaciones instaladas, pero no queda nada de ellos.",
            Self::Rutas => "Nombres cortos para abrir programas que ya no están.",
            Self::Accesos => "Iconos del escritorio y del menú Inicio cuyo programa o archivo falta.",
            Self::Compartidas => "Cuenta de programas que usan un archivo que ya no existe.",
            Self::Sonidos => "Sonidos de Windows cuyo archivo falta.",
            Self::Ayuda => "Ubicaciones de ayudas antiguas que ya no existen.",
            Self::Servicios => "Restos de programas desinstalados. No pueden arrancar y nada depende de ellos.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objetivo {
    /// La clave entera, con todo lo que contiene.
    Clave {
        raiz: Raiz,
        clave: String,
    },
    Valor {
        raiz: Raiz,
        clave: String,
        valor: String,
    },
    Acceso(PathBuf),
    /// Servicio completo, por su nombre interno.
    Servicio(String),
}

#[derive(Clone, Debug)]
pub struct Resto {
    pub id: String,
    pub seccion: Seccion,
    pub nombre: String,
    /// Lo que falta en el equipo.
    pub falta: String,
    pub objetivo: Objetivo,
}

impl Resto {
    fn nuevo(seccion: Seccion, nombre: String, falta: String, objetivo: Objetivo) -> Self {
        let origen = match &objetivo {
            Objetivo::Clave { raiz, clave } => format!("{}|{clave}", raiz.huella()),
            Objetivo::Valor { raiz, clave, valor } => format!("{}|{clave}|{valor}", raiz.huella()),
            Objetivo::Acceso(r) => r.display().to_string(),
            Objetivo::Servicio(n) => format!("servicio|{n}"),
        };
        Self { id: identificador(PREFIJO, &origen), seccion, nombre, falta, objetivo }
    }

    pub fn lugar(&self) -> String {
        match &self.objetivo {
            Objetivo::Clave { raiz, clave } | Objetivo::Valor { raiz, clave, .. } => {
                format!("{}\\{clave}", raiz.abreviada())
            }
            Objetivo::Acceso(r) => r.display().to_string(),
            Objetivo::Servicio(n) => format!("servicio {n}"),
        }
    }
}

/// Dónde buscar cada cosa. En las pruebas son claves y carpetas propias.
#[derive(Clone, Debug, Default)]
pub struct Sitios {
    pub desinstaladores: Vec<(Raiz, String)>,
    pub rutas: Vec<(Raiz, String)>,
    pub compartidas: Vec<(Raiz, String)>,
    pub sonidos: Vec<(Raiz, String)>,
    pub ayuda: Vec<(Raiz, String)>,
    pub accesos: Vec<PathBuf>,
    pub servicios: Option<(Raiz, String)>,
}

impl Sitios {
    /// Como en `inicio`, las carpetas salen de claves que solo cambia un administrador.
    fn de_windows(sid: &str, s: &Sistema) -> Self {
        const V: &str = r"Microsoft\Windows\CurrentVersion";
        const PERFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        const MENU: &str = r"Microsoft\Windows\Start Menu";
        let equipo = |c: String| (Raiz::Equipo, c);
        let usuario = |c: String| (Raiz::Usuario, c);
        let carpeta = |clave: &str, valor: &str| {
            let texto = s.registro.leer(Raiz::Equipo, clave, valor).ok()??.como_texto()?;
            Some(PathBuf::from(s.programas.expandir(&texto)))
        };
        let mut accesos = Vec::new();
        if let Some(p) = carpeta(&format!("{PERFILES}\\{sid}"), "ProfileImagePath") {
            accesos.extend([p.join("Desktop"), p.join(r"AppData\Roaming").join(MENU)]);
        }
        accesos.extend(carpeta(PERFILES, "Public").map(|p| p.join("Desktop")));
        accesos.extend(carpeta(PERFILES, "ProgramData").map(|p| p.join(MENU)));
        Self {
            desinstaladores: vec![
                equipo(format!(r"SOFTWARE\{V}\Uninstall")),
                equipo(format!(r"SOFTWARE\WOW6432Node\{V}\Uninstall")),
                usuario(format!(r"SOFTWARE\{V}\Uninstall")),
            ],
            // La rama de 32 bits es la misma: Windows la comparte.
            rutas: vec![equipo(format!(r"SOFTWARE\{V}\App Paths")), usuario(format!(r"SOFTWARE\{V}\App Paths"))],
            compartidas: vec![
                equipo(format!(r"SOFTWARE\{V}\SharedDLLs")),
                equipo(format!(r"SOFTWARE\WOW6432Node\{V}\SharedDLLs")),
            ],
            sonidos: vec![usuario(r"AppEvents\Schemes\Apps".into())],
            ayuda: ["", r"WOW6432Node\"]
                .into_iter()
                .flat_map(|w| ["Help", "HTML Help"].map(|h| equipo(format!(r"SOFTWARE\{w}Microsoft\Windows\{h}"))))
                .collect(),
            accesos,
            servicios: Some(equipo(SERVICIOS.into())),
        }
    }
}

/// El área de restos. Sin sitios propios, busca en los de Windows.
#[derive(Default)]
pub struct Registro(pub Option<Sitios>);

impl Registro {
    pub const DE_WINDOWS: Self = Self(None);

    /// Todo lo que apunta a algo que falta, por nombre. Solo lee.
    pub fn buscar(&self, sid: &str, s: &Sistema) -> Vec<Resto> {
        let mut restos = match &self.0 {
            Some(sitios) => busqueda::buscar(sitios, s),
            None => busqueda::buscar(&Sitios::de_windows(sid, s), s),
        };
        restos.sort_by_key(|r| r.nombre.to_lowercase());
        restos
    }
}

impl AreaReversible for Registro {
    fn orden(&self) -> &'static str {
        "--restos"
    }

    fn modos(&self) -> &'static [Modo] {
        &[Modo::Quitar]
    }

    fn reconoce(&self, id: &str) -> bool {
        es_identificador(PREFIJO, id)
    }

    fn al_quitar(&self) -> &'static str {
        "Quitado del registro o de los accesos directos"
    }

    /// Se buscan de nuevo, así que si algo ha reaparecido no se toca.
    fn proponer<'a>(
        &'a self,
        _: Modo,
        ids: &'a [String],
        sid: &str,
        sistema: &'a Sistema,
    ) -> Box<dyn Iterator<Item = Propuesta> + 'a> {
        let restos = self.buscar(sid, sistema).into_iter().filter(|r| ids.contains(&r.id));
        Box::new(restos.map(|r| Propuesta {
            pasos: quitar(&r.objetivo, sistema).map_err(|e| e.motivo()),
            id: r.id,
            nombre: r.nombre,
        }))
    }
}

fn quitar(objetivo: &Objetivo, s: &Sistema) -> Hecho<Vec<Paso>> {
    let copia = match objetivo {
        Objetivo::Clave { raiz, clave } => s.copiar_clave(*raiz, clave),
        Objetivo::Valor { raiz, clave, valor } => s.copiar_valor(*raiz, clave, valor),
        Objetivo::Acceso(ruta) => s.copiar_acceso(ruta),
        Objetivo::Servicio(nombre) => s.copiar_servicio(nombre),
    }?;
    Ok(vec![Paso { copia, accion: Accion::Quitar }])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cambiarlos impediría deshacer lo que ya se quitó.
    #[test]
    fn los_identificadores_guardados_no_cambian() {
        let id = |o| Resto::nuevo(Seccion::Rutas, String::new(), String::new(), o).id;
        assert_eq!(id(Objetivo::Clave { raiz: Raiz::Usuario, clave: r"A\B".into() }), "resto-754a2431c7122c0a");
        assert_eq!(
            id(Objetivo::Valor { raiz: Raiz::Equipo, clave: "A".into(), valor: "V".into() }),
            "resto-a99ff262f4aaec69"
        );
        assert_eq!(id(Objetivo::Acceso(r"C:\x.lnk".into())), "resto-abbfdab1696c4ad1");
        assert_eq!(id(Objetivo::Servicio("X".into())), "resto-2a40a080a1a74cb1");
    }
}
