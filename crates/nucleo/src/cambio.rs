//! Un cambio y la copia que permite deshacerlo. El texto de las copias se guarda en el equipo del
//! usuario: cambiar su formato impediría deshacer lo que ya hizo.

use crate::puertos::{ErrorSistema, Hecho, Sistema};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raiz {
    Equipo,
    Usuario,
}

impl Raiz {
    fn a_texto(self) -> &'static str {
        if self == Self::Equipo { "equipo" } else { "usuario" }
    }

    fn de_texto(texto: &str) -> Option<Self> {
        match texto {
            "equipo" => Some(Self::Equipo),
            "usuario" => Some(Self::Usuario),
            _ => None,
        }
    }

    /// Forma parte del texto del que salen los identificadores guardados: no se puede cambiar.
    pub(crate) fn huella(self) -> &'static str {
        if self == Self::Equipo { "Equipo" } else { "Usuario" }
    }

    pub fn abreviada(self) -> &'static str {
        if self == Self::Equipo { "HKLM" } else { "HKCU" }
    }
}

/// Tipo y bytes exactos de un valor del registro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Valor {
    pub tipo: u32,
    pub bytes: Vec<u8>,
}

impl Valor {
    pub const TEXTO: u32 = 1;
    pub const TEXTO_CON_VARIABLES: u32 = 2;
    pub const BINARIO: u32 = 3;
    pub const NUMERO: u32 = 4;
    pub const LISTA: u32 = 7;

    pub fn numero(n: u32) -> Self {
        Self { tipo: Self::NUMERO, bytes: n.to_le_bytes().to_vec() }
    }

    pub fn texto(t: &str) -> Self {
        Self { tipo: Self::TEXTO, bytes: t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
    }

    pub fn binario(bytes: Vec<u8>) -> Self {
        Self { tipo: Self::BINARIO, bytes }
    }

    fn letras(&self) -> Vec<u16> {
        self.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect()
    }

    pub fn como_numero(&self) -> Option<u32> {
        (self.tipo == Self::NUMERO).then(|| self.bytes.as_slice().try_into().ok().map(u32::from_le_bytes))?
    }

    pub fn como_texto(&self) -> Option<String> {
        if ![Self::TEXTO, Self::TEXTO_CON_VARIABLES].contains(&self.tipo) {
            return None;
        }
        let letras = self.letras();
        let fin = letras.iter().rposition(|c| *c != 0).map_or(0, |i| i + 1);
        String::from_utf16(&letras[..fin]).ok()
    }

    pub fn como_lista(&self) -> Vec<String> {
        if self.tipo != Self::LISTA {
            return self.como_texto().into_iter().collect();
        }
        self.letras().split(|c| *c == 0).take_while(|t| !t.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// Una clave (relativa a la copiada) y sus valores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hoja {
    pub clave: String,
    pub valores: Vec<(String, Valor)>,
}

impl Hoja {
    fn a_texto(&self) -> String {
        let mut t = a_hex(self.clave.as_bytes());
        for (nombre, v) in &self.valores {
            t.push_str(&format!("|{}:{}:{}", a_hex(nombre.as_bytes()), v.tipo, a_hex(&v.bytes)));
        }
        t
    }

    fn de_texto(texto: &str) -> Option<Self> {
        let leer = |h: &str| String::from_utf8(de_hex(h)?).ok();
        let mut partes = texto.split('|');
        let clave = leer(partes.next()?)?;
        let valores = partes
            .map(|p| match p.split(':').collect::<Vec<_>>().as_slice() {
                [nombre, tipo, bytes] => {
                    Some((leer(nombre)?, Valor { tipo: tipo.parse().ok()?, bytes: de_hex(bytes)? }))
                }
                _ => None,
            })
            .collect::<Option<_>>()?;
        Some(Self { clave, valores })
    }
}

fn hojas_a_texto(hojas: &[Hoja]) -> String {
    hojas.iter().map(Hoja::a_texto).collect::<Vec<_>>().join(";")
}

fn hojas_de_texto(texto: &str) -> Option<Vec<Hoja>> {
    texto.split(';').map(Hoja::de_texto).collect()
}

/// Estado anterior de una pieza, suficiente para dejarla como estaba.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copia {
    Servicio {
        nombre: String,
        inicio: u32,
        diferido: bool,
        en_marcha: bool,
    },
    Tarea {
        ruta: String,
    },
    Valor {
        raiz: Raiz,
        clave: String,
        valor: String,
        /// Cuántos tramos de la clave ya existían; los demás los creamos nosotros.
        tramos: usize,
        /// Nada si el valor no existía.
        previo: Option<Valor>,
    },
    /// Acceso directo, con su contenido.
    Archivo {
        ruta: PathBuf,
        bytes: Vec<u8>,
    },
    /// Una clave entera. Las subclaves van después de la que las contiene.
    Clave {
        raiz: Raiz,
        clave: String,
        contenido: Vec<Hoja>,
    },
    /// Un servicio completo, con todo lo que guarda su clave.
    ServicioEntero {
        nombre: String,
        contenido: Vec<Hoja>,
    },
}

impl Copia {
    pub fn a_texto(&self) -> String {
        match self {
            Self::Servicio { nombre, inicio, diferido, en_marcha } => {
                format!("servicio\t{nombre}\t{inicio}\t{}\t{}", u8::from(*diferido), u8::from(*en_marcha))
            }
            Self::Tarea { ruta } => format!("tarea\t{ruta}"),
            Self::Valor { raiz, clave, valor, tramos, previo } => {
                let previo = match previo {
                    None => "ausente".to_string(),
                    Some(v) => format!("{}:{}", v.tipo, a_hex(&v.bytes)),
                };
                format!("valor\t{}\t{clave}\t{valor}\t{tramos}\t{previo}", raiz.a_texto())
            }
            Self::Clave { raiz, clave, contenido } => {
                format!("clave\t{}\t{clave}\t{}", raiz.a_texto(), hojas_a_texto(contenido))
            }
            Self::ServicioEntero { nombre, contenido } => {
                format!("servicio-entero\t{nombre}\t{}", hojas_a_texto(contenido))
            }
            Self::Archivo { ruta, bytes } => format!("archivo\t{}\t{}", ruta.display(), a_hex(bytes)),
        }
    }

    pub fn de_texto(linea: &str) -> Option<Self> {
        let campos: Vec<_> = linea.split('\t').collect();
        Some(match campos.as_slice() {
            ["servicio", nombre, inicio, diferido, en_marcha] => Self::Servicio {
                nombre: (*nombre).into(),
                inicio: inicio.parse().ok()?,
                diferido: *diferido == "1",
                en_marcha: *en_marcha == "1",
            },
            ["clave", raiz, clave, hojas] => {
                Self::Clave { raiz: Raiz::de_texto(raiz)?, clave: (*clave).into(), contenido: hojas_de_texto(hojas)? }
            }
            ["servicio-entero", nombre, hojas] => {
                Self::ServicioEntero { nombre: (*nombre).into(), contenido: hojas_de_texto(hojas)? }
            }
            ["archivo", ruta, hex] => Self::Archivo { ruta: ruta.into(), bytes: de_hex(hex)? },
            ["tarea", ruta] => Self::Tarea { ruta: (*ruta).into() },
            ["valor", raiz, clave, valor, tramos, previo] => Self::Valor {
                raiz: Raiz::de_texto(raiz)?,
                clave: (*clave).into(),
                valor: (*valor).into(),
                tramos: tramos.parse().ok()?,
                previo: match previo.split_once(':') {
                    None if *previo == "ausente" => None,
                    None => return None,
                    Some((tipo, hex)) => Some(Valor { tipo: tipo.parse().ok()?, bytes: de_hex(hex)? }),
                },
            },
            _ => return None,
        })
    }
}

pub(crate) fn a_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn de_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.is_ascii() {
        return None;
    }
    (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect()
}

/// Qué hay que hacer con una pieza, una vez copiada.
#[derive(Clone, Debug)]
pub enum Accion {
    /// Deshabilitar el servicio o la tarea.
    Desactivar,
    /// Escribir este dato en el valor del registro.
    Escribir(Valor),
    /// Borrar lo que se ha copiado.
    Quitar,
}

/// Una pieza por cambiar y cómo estaba.
#[derive(Clone, Debug)]
pub struct Paso {
    pub copia: Copia,
    pub accion: Accion,
}

// ---- Copias --------------------------------------------------------------------------------

/// Dónde guarda Windows los servicios.
pub const SERVICIOS: &str = r"SYSTEM\CurrentControlSet\Services";
const MAXIMO_CLAVE: usize = 256 * 1024;

/// Copias que las áreas necesitan para preparar sus pasos.
impl Sistema {
    fn tramos_existentes(&self, raiz: Raiz, clave: &str) -> usize {
        let partes: Vec<_> = clave.split('\\').collect();
        (1..=partes.len()).rev().find(|n| self.registro.existe(raiz, &partes[..*n].join("\\"))).unwrap_or(0)
    }

    pub fn copiar_valor(&self, raiz: Raiz, clave: &str, valor: &str) -> Hecho<Copia> {
        Ok(Copia::Valor {
            raiz,
            clave: clave.into(),
            valor: valor.into(),
            tramos: self.tramos_existentes(raiz, clave),
            previo: self.registro.leer(raiz, clave, valor)?,
        })
    }

    fn copiar_hojas(&self, raiz: Raiz, clave: &str) -> Hecho<Vec<Hoja>> {
        fn recorrer(
            s: &Sistema,
            raiz: Raiz,
            clave: &str,
            rel: &str,
            hojas: &mut Vec<Hoja>,
            total: &mut usize,
        ) -> Hecho<()> {
            let valores = s.registro.valores(raiz, clave)?;
            *total += rel.len() + valores.iter().map(|(n, v)| n.len() + v.bytes.len()).sum::<usize>();
            if *total > MAXIMO_CLAVE {
                return Err(ErrorSistema::nuevo("La clave es demasiado grande para guardar una copia."));
            }
            hojas.push(Hoja { clave: rel.into(), valores });
            for sub in s.registro.subclaves(raiz, clave)? {
                let siguiente = if rel.is_empty() { sub.clone() } else { format!("{rel}\\{sub}") };
                recorrer(s, raiz, &format!("{clave}\\{sub}"), &siguiente, hojas, total)?;
            }
            Ok(())
        }
        let mut hojas = Vec::new();
        recorrer(self, raiz, clave, "", &mut hojas, &mut 0)?;
        Ok(hojas)
    }

    pub fn copiar_clave(&self, raiz: Raiz, clave: &str) -> Hecho<Copia> {
        Ok(Copia::Clave { raiz, clave: clave.into(), contenido: self.copiar_hojas(raiz, clave)? })
    }

    pub fn copiar_acceso(&self, ruta: &Path) -> Hecho<Copia> {
        Ok(Copia::Archivo { ruta: ruta.into(), bytes: self.archivos.leer_acceso(ruta)? })
    }

    /// Solo si está parado: uno en marcha tiene programa y no es un resto.
    pub fn copiar_servicio(&self, nombre: &str) -> Hecho<Copia> {
        if self.servicios.estado(nombre)?.en_marcha {
            return Err(ErrorSistema::nuevo("El servicio está en marcha."));
        }
        let contenido = self.copiar_hojas(Raiz::Equipo, &format!("{SERVICIOS}\\{nombre}"))?;
        Ok(Copia::ServicioEntero { nombre: nombre.into(), contenido })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_copias_se_leen_igual_que_se_escriben() {
        let v = |tipo, bytes: &[u8]| Valor { tipo, bytes: bytes.to_vec() };
        for c in [
            Copia::Servicio { nombre: "X".into(), inicio: 2, diferido: true, en_marcha: false },
            Copia::Tarea { ruta: r"\A b\C".into() },
            Copia::Archivo { ruta: r"C:\A b\ñ.lnk".into(), bytes: vec![0, 9, 255] },
            Copia::Clave {
                raiz: Raiz::Usuario,
                clave: r"A\B".into(),
                contenido: vec![
                    Hoja {
                        clave: String::new(),
                        valores: vec![(String::new(), v(1, &[0])), ("a|b:c;\t".into(), v(3, &[]))],
                    },
                    Hoja { clave: "Sub".into(), valores: vec![] },
                ],
            },
            Copia::Valor { raiz: Raiz::Equipo, clave: r"A\B".into(), valor: "V".into(), tramos: 1, previo: None },
            Copia::Valor {
                raiz: Raiz::Usuario,
                clave: "A".into(),
                valor: "V".into(),
                tramos: 1,
                previo: Some(v(3, &[0, 255, 16])),
            },
        ] {
            assert_eq!(Copia::de_texto(&c.a_texto()), Some(c));
        }
        assert_eq!(Copia::de_texto("servicio\tX"), None);
        assert_eq!(Copia::de_texto("valor\tequipo\tA\tV\t1\tbasura"), None);
    }

    /// Copias guardadas por la versión 0.1.0. Si esto falla, los cambios ya hechos no se podrían deshacer.
    #[test]
    fn el_formato_guardado_no_cambia() {
        for linea in [
            "servicio\tTrkWks\t2\t0\t1",
            "tarea\t\\Microsoft\\Windows\\Feedback\\Siuf\\DmClient",
            "valor\tequipo\tSOFTWARE\\Microsoft\\appDiagnostics\tValue\t7\t1:41006c006c006f0077000000",
            "valor\tusuario\tSOFTWARE\\Run\tX\t7\tausente",
            "archivo\tC:\\A b\\x.lnk\t00ff",
            "clave\tusuario\tA\\B\t|56:1:4100;537562",
            "servicio-entero\tX\t|54797065:4:10000000;506172616d6574657273",
        ] {
            assert_eq!(Copia::de_texto(linea).map(|c| c.a_texto()).as_deref(), Some(linea));
        }
    }

    #[test]
    fn interpreta_los_valores_del_registro() {
        assert_eq!(Valor::texto("ñ").como_texto().as_deref(), Some("ñ"));
        assert_eq!(Valor::numero(7).como_numero(), Some(7));
        assert_eq!((Valor::numero(7).como_texto(), Valor::texto("7").como_numero()), (None, None));
        let bytes = "a\0b\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(Valor { tipo: Valor::LISTA, bytes }.como_lista(), ["a", "b"]);
    }
}
