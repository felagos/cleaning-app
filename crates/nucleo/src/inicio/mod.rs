//! Programas que arrancan al iniciar sesión.
//!
//! Desactivar usa el mismo registro que el Administrador de tareas (`StartupApproved`), así que los
//! dos muestran siempre lo mismo. Quitar borra la entrada, nunca el programa.

use crate::area::{AreaReversible, Modo, Propuesta, es_identificador, identificador};
use crate::cambio::{Accion, Copia, Paso, Raiz, Valor};
use crate::programas::programa_de;
use crate::puertos::{Archivo, ErrorSistema, Hecho, Sistema};
use std::path::PathBuf;

const PREFIJO: &str = "inicio";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const RUN_32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APROBADOS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PAQUETES: &str = r"SOFTWARE\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel";
const PERFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
const CARPETA: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Dónde está declarada la entrada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lugar {
    Registro {
        raiz: Raiz,
        clave: String,
    },
    Carpeta {
        raiz: Raiz,
        ruta: PathBuf,
    },
    /// Aplicación de Microsoft Store: se puede desactivar, pero no tiene entrada que quitar.
    Paquete {
        clave: String,
    },
}

#[derive(Clone, Debug)]
pub struct Entrada {
    pub id: String,
    /// Nombre del valor, del archivo o de la tarea.
    pub nombre: String,
    pub lugar: Lugar,
    pub activo: bool,
    /// Nombre para mostrar si el de la entrada no se entiende.
    pub visible: String,
    pub orden: String,
    /// Clave donde Windows guarda si está permitido. El valor se llama como la entrada.
    aprobacion: Option<(Raiz, String)>,
    /// Referencia al nombre traducido de una aplicación de Microsoft Store.
    recurso: String,
}

impl Entrada {
    fn nueva(lugar: Lugar, nombre: String, visible: String, orden: String, aprobados: &str) -> Self {
        let (origen, aprobacion) = match &lugar {
            Lugar::Registro { raiz, clave } => {
                let sub = if clave.contains("WOW6432Node") { "Run32" } else { "Run" };
                (format!("r{}|{clave}", raiz.huella()), Some((*raiz, format!("{aprobados}\\{sub}"))))
            }
            Lugar::Carpeta { raiz, .. } => {
                (format!("c{}", raiz.huella()), Some((*raiz, format!("{aprobados}\\StartupFolder"))))
            }
            Lugar::Paquete { clave } => (format!("p|{clave}"), None),
        };
        let id = identificador(PREFIJO, &format!("{origen}|{nombre}"));
        Self { id, nombre, lugar, activo: true, visible, orden, aprobacion, recurso: String::new() }
    }

    pub fn se_puede_quitar(&self) -> bool {
        match self.lugar {
            Lugar::Registro { .. } => true,
            // Solo accesos directos: un programa copiado dentro de la carpeta sería el original.
            Lugar::Carpeta { .. } => es_acceso(&self.nombre),
            Lugar::Paquete { .. } => false,
        }
    }
}

fn es_acceso(nombre: &str) -> bool {
    let n = nombre.to_lowercase();
    n.ends_with(".lnk") || n.ends_with(".url")
}

/// Dónde buscar. En las pruebas apunta a claves y carpetas propias.
#[derive(Clone, Debug, Default)]
pub struct Fuentes {
    pub registro: Vec<(Raiz, String)>,
    pub carpetas: Vec<(Raiz, PathBuf)>,
    pub paquetes: bool,
    /// Clave de la que cuelgan los permisos para arrancar.
    pub aprobados: String,
}

impl Fuentes {
    /// Las rutas salen de claves que solo cambia un administrador, porque también las usa el
    /// proceso con permisos.
    fn de_windows(sid: &str, s: &Sistema) -> Self {
        let carpeta = |clave: &str, valor: &str| {
            let texto = s.registro.leer(Raiz::Equipo, clave, valor).ok()??.como_texto()?;
            Some(PathBuf::from(s.programas.expandir(&texto)))
        };
        let perfil = carpeta(&format!("{PERFILES}\\{sid}"), "ProfileImagePath")
            .map(|r| (Raiz::Usuario, r.join(r"AppData\Roaming").join(CARPETA)));
        let comun = carpeta(PERFILES, "ProgramData").map(|r| (Raiz::Equipo, r.join(CARPETA)));
        Self {
            registro: vec![(Raiz::Usuario, RUN.into()), (Raiz::Equipo, RUN.into()), (Raiz::Equipo, RUN_32.into())],
            carpetas: perfil.into_iter().chain(comun).collect(),
            paquetes: true,
            aprobados: APROBADOS.into(),
        }
    }
}

/// El área de programas de inicio. Sin fuentes propias, mira donde lo hace Windows.
#[derive(Default)]
pub struct Inicio(pub Option<Fuentes>);

impl Inicio {
    pub const DE_WINDOWS: Self = Self(None);

    /// Todo lo que arranca para ese usuario. Solo lee.
    pub fn listar(&self, sid: &str, s: &Sistema) -> Vec<Entrada> {
        match &self.0 {
            Some(f) => listar(f, s),
            None => listar(&Fuentes::de_windows(sid, s), s),
        }
    }

    /// Lista completa para la ventana, por nombre.
    pub fn programas(&self, sid: &str, s: &Sistema) -> Vec<Programa> {
        let mut lista: Vec<_> = self.listar(sid, s).into_iter().map(|e| describir(e, s)).collect();
        lista.sort_by_key(|p| p.nombre.to_lowercase());
        lista
    }
}

impl AreaReversible for Inicio {
    fn orden(&self) -> &'static str {
        "--inicio"
    }

    fn modos(&self) -> &'static [Modo] {
        &[Modo::Desactivar, Modo::Quitar]
    }

    fn reconoce(&self, id: &str) -> bool {
        es_identificador(PREFIJO, id)
    }

    fn al_quitar(&self) -> &'static str {
        "Quitado del inicio"
    }

    fn proponer<'a>(
        &'a self,
        modo: Modo,
        ids: &'a [String],
        sid: &str,
        sistema: &'a Sistema,
    ) -> Box<dyn Iterator<Item = Propuesta> + 'a> {
        let entradas = self.listar(sid, sistema).into_iter().filter(|e| ids.contains(&e.id));
        Box::new(entradas.map(move |e| {
            Propuesta {
                pasos: match modo {
                    Modo::Desactivar => desactivar(&e, sistema),
                    Modo::Quitar => quitar(&e, sistema),
                }
                .map_err(|e| e.motivo()),
                id: e.id,
                nombre: e.visible,
            }
        }))
    }
}

fn desactivar(e: &Entrada, s: &Sistema) -> Hecho<Vec<Paso>> {
    if !e.activo {
        return Ok(Vec::new());
    }
    // Las aplicaciones de Microsoft Store guardan un estado; 1 es «desactivado por el usuario».
    let (raiz, clave, valor, dato) = match (&e.lugar, &e.aprobacion) {
        (Lugar::Paquete { clave }, _) => (Raiz::Usuario, clave, "State", Valor::numero(1)),
        (_, Some((raiz, clave))) => (*raiz, clave, e.nombre.as_str(), Valor::binario(marca_desactivado())),
        (_, None) => return Err(ErrorSistema::nuevo("No se puede desactivar.")),
    };
    Ok(vec![Paso { copia: s.copiar_valor(raiz, clave, valor)?, accion: Accion::Escribir(dato) }])
}

fn quitar(e: &Entrada, s: &Sistema) -> Hecho<Vec<Paso>> {
    if !e.se_puede_quitar() {
        return Err(ErrorSistema::nuevo("Esta entrada solo se puede desactivar."));
    }
    let mut pasos = Vec::new();
    match &e.lugar {
        Lugar::Registro { raiz, clave } => pasos.push(s.copiar_valor(*raiz, clave, &e.nombre)?),
        Lugar::Carpeta { ruta, .. } => pasos.push(s.copiar_acceso(ruta)?),
        Lugar::Paquete { .. } => {}
    }
    // La marca de permitido ya no tiene sentido sin la entrada.
    if let Some((raiz, clave)) = &e.aprobacion {
        let copia = s.copiar_valor(*raiz, clave, &e.nombre)?;
        if matches!(&copia, Copia::Valor { previo: Some(_), .. }) {
            pasos.push(copia);
        }
    }
    Ok(pasos.into_iter().map(|copia| Paso { copia, accion: Accion::Quitar }).collect())
}

/// Valor que escribe Windows al desactivar: una marca y la fecha.
fn marca_desactivado() -> Vec<u8> {
    let ahora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // FILETIME cuenta en unidades de 100 ns desde 1601.
    let ft = (ahora.as_secs() + 11_644_473_600) * 10_000_000 + u64::from(ahora.subsec_nanos() / 100);
    let mut v = vec![3, 0, 0, 0];
    v.extend(ft.to_le_bytes());
    v
}

/// El primer byte es impar cuando está desactivado. Sin valor, está permitido.
fn permitido(e: &Entrada, s: &Sistema) -> bool {
    e.aprobacion
        .as_ref()
        .and_then(|(raiz, clave)| s.registro.leer(*raiz, clave, &e.nombre).ok()?)
        .is_none_or(|v| v.bytes.first().is_none_or(|b| b & 1 == 0))
}

fn listar(fuentes: &Fuentes, s: &Sistema) -> Vec<Entrada> {
    let mut entradas = Vec::new();
    for (raiz, clave) in &fuentes.registro {
        for (nombre, valor) in s.registro.valores(*raiz, clave).into_iter().flatten() {
            let Some(orden) = valor.como_texto() else { continue };
            if nombre.is_empty() || orden.trim().is_empty() {
                continue;
            }
            let lugar = Lugar::Registro { raiz: *raiz, clave: clave.clone() };
            entradas.push(Entrada::nueva(lugar, nombre.clone(), nombre, orden, &fuentes.aprobados));
        }
    }
    for (raiz, carpeta) in &fuentes.carpetas {
        for f in s.archivos.hijos(carpeta) {
            if f.nombre.eq_ignore_ascii_case("desktop.ini") || !f.es_archivo {
                continue;
            }
            let visible = f.nombre.rsplit_once('.').map_or(f.nombre.as_str(), |(n, _)| n).to_string();
            let orden = f.ruta.display().to_string();
            let lugar = Lugar::Carpeta { raiz: *raiz, ruta: f.ruta };
            entradas.push(Entrada::nueva(lugar, f.nombre, visible, orden, &fuentes.aprobados));
        }
    }
    for e in &mut entradas {
        e.activo = permitido(e, s);
    }
    if fuentes.paquetes {
        entradas.extend(paquetes(s));
    }
    entradas
}

/// `Nombre_versión_arquitectura_recurso_editor` pertenece a la familia `Nombre_editor`.
fn familia_de(paquete: &str) -> Option<String> {
    let (nombre, resto) = paquete.split_once('_')?;
    let (_, editor) = resto.rsplit_once('_')?;
    Some(format!("{nombre}_{editor}"))
}

fn paquetes(s: &Sistema) -> Vec<Entrada> {
    let mut entradas = Vec::new();
    let datos = format!("{PAQUETES}\\SystemAppData");
    let repositorio = format!(r"{PAQUETES}\Repository\Packages");
    let claves = |clave: &str| s.registro.subclaves(Raiz::Usuario, clave).unwrap_or_default();
    let leer = |clave: &str, valor: &str| s.registro.leer(Raiz::Usuario, clave, valor).ok().flatten();
    let nombres = claves(&repositorio);
    for familia in claves(&datos) {
        // Quedan datos de aplicaciones ya desinstaladas.
        let Some(paquete) = nombres.iter().find(|n| familia_de(n).is_some_and(|f| f.eq_ignore_ascii_case(&familia)))
        else {
            continue;
        };
        let completo = familia.split('_').next().unwrap_or(&familia);
        let recurso = leer(&format!("{repositorio}\\{paquete}"), "DisplayName")
            .and_then(|v| v.como_texto())
            .map(|t| match t.strip_prefix("ms-resource:") {
                // Algunas guardan solo la clave, sin decir de qué paquete es.
                Some(clave) if !clave.starts_with('/') => {
                    format!("@{{{paquete}?ms-resource://{completo}/resources/{clave}}}")
                }
                _ => t,
            })
            .unwrap_or_default();
        for tarea in claves(&format!("{datos}\\{familia}")) {
            let clave = format!(r"{datos}\{familia}\{tarea}");
            let activo = match leer(&clave, "State").and_then(|v| v.como_numero()) {
                Some(0 | 1) => false,
                Some(2) => true,
                // 3 y 4: lo decide una política y aquí no se puede cambiar.
                _ => continue,
            };
            let visible = completo.split_once('.').map_or(completo, |(_, n)| n).to_string();
            let mut e = Entrada::nueva(Lugar::Paquete { clave }, tarea, visible, completo.into(), "");
            e.activo = activo;
            e.recurso.clone_from(&recurso);
            entradas.push(e);
        }
    }
    entradas
}

// ---- Datos para mostrar --------------------------------------------------------------------

/// Una entrada con lo que hace falta para decidir.
#[derive(Clone, Debug)]
pub struct Programa {
    pub entrada: Entrada,
    pub nombre: String,
    pub empresa: String,
    pub archivo: Archivo,
}

fn describir(entrada: Entrada, s: &Sistema) -> Programa {
    let ruta = match &entrada.lugar {
        Lugar::Registro { .. } => programa_de(&entrada.orden, &*s.programas),
        Lugar::Carpeta { ruta, .. } if es_acceso(&entrada.nombre) => s.programas.destino_de_acceso(ruta),
        Lugar::Carpeta { ruta, .. } => Some(ruta.clone()),
        Lugar::Paquete { .. } => None,
    };
    let archivo = match (&entrada.lugar, &ruta) {
        (Lugar::Paquete { .. }, _) => Archivo::Existe,
        (_, Some(r)) => s.archivos.estado(r),
        (_, None) => Archivo::SinComprobar,
    };
    let (descripcion, empresa) = ruta.as_deref().and_then(|r| s.programas.version(r)).unwrap_or_default();
    // La descripción del programa se entiende mejor que el nombre interno, salvo si es genérica:
    // el arranque de Discord, por ejemplo, se describe como «Update».
    const GENERICAS: [&str; 6] = ["update", "updater", "launcher", "setup", "installer", "squirrel"];
    let nombre = match entrada.lugar {
        Lugar::Paquete { .. } => s.programas.traducir(&entrada.recurso).unwrap_or_else(|| entrada.visible.clone()),
        Lugar::Registro { .. } if entrada.nombre == "SecurityHealth" => "Icono de Seguridad de Windows".into(),
        Lugar::Registro { .. }
            if !descripcion.is_empty() && !GENERICAS.contains(&descripcion.to_lowercase().as_str()) =>
        {
            descripcion
        }
        _ => entrada.visible.clone(),
    };
    Programa { nombre, empresa, archivo, entrada }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Identificador que ya está en el historial de la versión 0.1.0.
    #[test]
    fn los_identificadores_guardados_no_cambian() {
        let lugar = Lugar::Registro { raiz: Raiz::Usuario, clave: RUN.into() };
        let e = Entrada::nueva(lugar, "LimpiadorPruebaInicio".into(), String::new(), String::new(), APROBADOS);
        assert_eq!(e.id, "inicio-95c3e88190bba29e");
        let id = |lugar| Entrada::nueva(lugar, "x.lnk".into(), String::new(), String::new(), APROBADOS).id;
        assert_eq!(id(Lugar::Carpeta { raiz: Raiz::Equipo, ruta: PathBuf::new() }), "inicio-71bdc751b367957a");
        assert_eq!(id(Lugar::Registro { raiz: Raiz::Equipo, clave: RUN_32.into() }), "inicio-c9aa85ef2d5da1ef");
        assert_eq!(id(Lugar::Paquete { clave: r"A\B".into() }), "inicio-d8959f7431ab776f");
    }

    #[test]
    fn deduce_la_familia_de_un_paquete() {
        assert_eq!(familia_de("A.B_1.2.3.0_x64__cv1g").as_deref(), Some("A.B_cv1g"));
        assert_eq!(familia_de("raro"), None);
    }
}
