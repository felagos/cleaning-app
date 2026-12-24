//! Aplicar y deshacer. Cada cambio guarda antes el estado exacto, así que siempre hay vuelta atrás.
//! No sabe qué áreas existen: trabaja con lo que propongan.

use crate::area::{AreaReversible, Modo, Propuesta};
use crate::cambio::{Accion, Copia, Paso, Raiz, Valor};
use crate::puertos::{Almacen, Causa, ErrorSistema, Hecho, Sistema};
use std::time::{SystemTime, UNIX_EPOCH};

type Resultado<T> = Result<T, String>;
/// Aviso que acompaña a un cambio bien hecho.
type Nota = Option<&'static str>;

/// Tipos de inicio de un servicio, con los números de Windows.
pub const INICIO_AUTOMATICO: u32 = 2;
pub const INICIO_MANUAL: u32 = 3;
pub const INICIO_DESHABILITADO: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacion {
    /// Se guardó la copia, pero el cambio no llegó a confirmarse. Se puede deshacer.
    Pendiente,
    Aplicado,
    Deshecho,
    /// No se pudo aplicar y se dejó como estaba.
    Fallido,
}

impl Situacion {
    const TODAS: [(Self, &str); 4] = [
        (Self::Pendiente, "pendiente"),
        (Self::Aplicado, "aplicado"),
        (Self::Deshecho, "deshecho"),
        (Self::Fallido, "fallido"),
    ];

    pub fn a_texto(self) -> &'static str {
        Self::TODAS.iter().find(|(s, _)| *s == self).map_or("pendiente", |(_, t)| t)
    }

    /// Lo que no se entiende se trata como pendiente, que se puede deshacer.
    pub fn de_texto(texto: &str) -> Self {
        Self::TODAS.iter().find(|(_, t)| *t == texto).map_or(Self::Pendiente, |(s, _)| *s)
    }
}

/// Un cambio en el historial.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entrada {
    pub operacion: String,
    pub id: String,
    /// Nombre guardado para lo que no está en el catálogo.
    pub nombre: String,
    /// La entrada se quitó, en lugar de solo desactivarse.
    pub quitado: bool,
    pub situacion: Situacion,
    /// Segundos desde 1970, en UTC.
    pub fecha: u64,
    /// Usuario al que pertenece lo que se cambió.
    pub sid: String,
    pub copias: Vec<String>,
    pub nota: String,
    pub error: String,
}

impl Entrada {
    pub fn se_puede_deshacer(&self) -> bool {
        matches!(self.situacion, Situacion::Aplicado | Situacion::Pendiente)
    }

    pub fn referencia(&self) -> String {
        format!("{}/{}", self.operacion, self.id)
    }
}

/// Lo que cambia en una entrada al terminar. Lo que no se indica queda como estaba.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cierre {
    pub situacion: Option<Situacion>,
    pub nota: Option<String>,
    pub error: Option<String>,
}

fn ahora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Identificador que ordena las operaciones por fecha.
pub fn nueva_operacion() -> String {
    format!("{:015}", SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()))
}

// ---- Aplicar -------------------------------------------------------------------------------

/// Aplica lo que proponga el área. El resultado de cada elemento queda en el historial; solo
/// devuelve error si no se puede guardar la copia, y en ese caso no se cambia nada más.
pub fn aplicar(
    area: &dyn AreaReversible,
    modo: Modo,
    operacion: &str,
    sid: &str,
    ids: &[String],
    sistema: &Sistema,
    almacen: &dyn Almacen,
) -> Resultado<()> {
    for propuesta in area.proponer(modo, ids, sid, sistema) {
        ejecutar(propuesta, modo, operacion, sid, sistema, almacen)?;
    }
    Ok(())
}

fn ejecutar(
    propuesta: Propuesta,
    modo: Modo,
    operacion: &str,
    sid: &str,
    sistema: &Sistema,
    almacen: &dyn Almacen,
) -> Resultado<()> {
    // Una copia que no se pueda volver a leer no sirve: mejor no cambiar nada.
    let exacta = |p: &Paso| Copia::de_texto(&p.copia.a_texto()).as_ref() == Some(&p.copia);
    let pasos = match propuesta.pasos {
        Ok(p) if p.is_empty() => return Ok(()),
        Ok(p) if p.iter().all(exacta) => Ok(p),
        Ok(_) => Err("No se puede guardar una copia exacta.".to_string()),
        Err(m) => Err(m),
    };
    let copias: Vec<Copia> = pasos.iter().flatten().map(|p| p.copia.clone()).collect();
    almacen.guardar(&Entrada {
        operacion: operacion.into(),
        id: propuesta.id.clone(),
        nombre: propuesta.nombre,
        quitado: modo == Modo::Quitar,
        situacion: Situacion::Pendiente,
        fecha: ahora(),
        sid: sid.into(),
        copias: copias.iter().map(Copia::a_texto).collect(),
        nota: String::new(),
        error: String::new(),
    })?;
    let cierre = match pasos {
        Ok(p) => aplicar_pasos(&p, &copias, sistema),
        Err(m) => Cierre { situacion: Some(Situacion::Fallido), error: Some(m), nota: None },
    };
    almacen.cerrar(operacion, &propuesta.id, &cierre)
}

/// Todo o nada: si una pieza falla, se deshace lo que ya se había cambiado del elemento.
fn aplicar_pasos(pasos: &[Paso], copias: &[Copia], sistema: &Sistema) -> Cierre {
    let mut nota = None;
    for (i, paso) in pasos.iter().enumerate() {
        match hacer(paso, sistema) {
            Ok(n) => nota = nota.or(n),
            Err(e) => {
                // La pieza que falló no llegó a cambiar; se limpia por si quedó algo a medias.
                let _ = restaurar(&copias[i..=i], sistema);
                let (situacion, error) = match restaurar(&copias[..i], sistema) {
                    Ok(_) => (Situacion::Fallido, e.motivo()),
                    Err(m) => {
                        (Situacion::Pendiente, format!("{} Además, no se pudo dejar todo como estaba. {m}", e.motivo()))
                    }
                };
                return Cierre { situacion: Some(situacion), error: Some(error), nota: None };
            }
        }
    }
    Cierre { situacion: Some(Situacion::Aplicado), nota: nota.map(Into::into), error: None }
}

fn hacer(paso: &Paso, s: &Sistema) -> Hecho<Nota> {
    match (&paso.copia, &paso.accion) {
        (Copia::Servicio { nombre, .. }, Accion::Desactivar) => {
            s.servicios.poner_inicio(nombre, INICIO_DESHABILITADO)?;
            // Parar es un extra: con el inicio deshabilitado, el servicio ya no volverá a arrancar.
            return Ok((!s.servicios.parar(nombre)).then_some("Se detendrá al reiniciar el equipo."));
        }
        (Copia::Tarea { ruta }, Accion::Desactivar) => s.tareas.poner(ruta, false),
        (Copia::Valor { raiz, clave, valor, .. }, Accion::Escribir(dato)) => {
            s.registro.escribir(*raiz, clave, valor, dato)
        }
        (Copia::Valor { raiz, clave, valor, .. }, Accion::Quitar) => s.registro.quitar_valor(*raiz, clave, valor),
        (Copia::Clave { raiz, clave, .. }, Accion::Quitar) => s.registro.borrar(*raiz, clave),
        (Copia::ServicioEntero { nombre, .. }, Accion::Quitar) => s.servicios.eliminar(nombre),
        (Copia::Archivo { ruta, bytes }, Accion::Quitar) => s.archivos.quitar_acceso(ruta, bytes),
        _ => Err(ErrorSistema::nuevo("Ese cambio no se puede hacer en este elemento.")),
    }
    .map(|()| None)
}

// ---- Deshacer ------------------------------------------------------------------------------

/// Deja cada elemento como estaba. Las referencias son `(operación, elemento)`. `para` crea el
/// sistema del usuario que indique cada entrada.
pub fn deshacer(
    referencias: &[(String, String)],
    para: &dyn Fn(&str) -> Sistema,
    almacen: &dyn Almacen,
) -> Resultado<()> {
    let mut abierto: Option<(String, Sistema)> = None;
    for (operacion, id) in referencias {
        let entrada = almacen.abrir(operacion, id)?;
        if !entrada.se_puede_deshacer() {
            continue;
        }
        let (sid, sistema) = match abierto.take() {
            Some(a) if a.0 == entrada.sid => a,
            otro => {
                // Se cierra el anterior antes de abrir otro en el mismo hilo.
                drop(otro);
                (entrada.sid.clone(), para(&entrada.sid))
            }
        };
        let copias: Option<Vec<Copia>> = entrada.copias.iter().map(|l| Copia::de_texto(l)).collect();
        let hecho = copias
            .filter(|c| !c.is_empty())
            .ok_or_else(|| "La copia guardada está dañada.".to_string())
            .and_then(|c| restaurar(&c, &sistema));
        let cierre = match hecho {
            Ok(nota) => Cierre {
                situacion: Some(Situacion::Deshecho),
                nota: Some(nota.unwrap_or_default().into()),
                error: Some(String::new()),
            },
            Err(m) => Cierre { error: Some(m), ..Default::default() },
        };
        almacen.cerrar(operacion, id, &cierre)?;
        abierto = Some((sid, sistema));
    }
    Ok(())
}

/// Restaura todas las piezas, aunque alguna falle, y cuenta lo que haya ocurrido.
fn restaurar(copias: &[Copia], s: &Sistema) -> Resultado<Nota> {
    let (mut errores, mut nota) = (Vec::new(), None);
    for copia in copias.iter().rev() {
        let hecho = match copia {
            Copia::Servicio { nombre, inicio, diferido, en_marcha } => {
                restaurar_servicio(nombre, *inicio, *diferido, *en_marcha, s)
            }
            Copia::ServicioEntero { nombre, contenido } => {
                // Si un programa lo ha vuelto a instalar, se respeta el suyo.
                if s.servicios.existe(nombre) {
                    Ok(None)
                } else {
                    s.servicios.recrear(nombre, contenido).map(|()| None)
                }
            }
            Copia::Clave { raiz, clave, contenido } => {
                // Igual que con los servicios.
                if s.registro.existe(*raiz, clave) {
                    Ok(None)
                } else {
                    contenido
                        .iter()
                        .try_for_each(|h| {
                            let destino =
                                if h.clave.is_empty() { clave.clone() } else { format!("{clave}\\{}", h.clave) };
                            s.registro.crear(*raiz, &destino)?;
                            h.valores.iter().try_for_each(|(n, v)| s.registro.escribir(*raiz, &destino, n, v))
                        })
                        .map(|()| None)
                }
            }
            Copia::Archivo { ruta, bytes } => s.archivos.devolver_acceso(ruta, bytes).map(|()| None),
            Copia::Tarea { ruta } => match s.tareas.poner(ruta, true) {
                // Si Windows ha retirado la tarea, no queda nada que restaurar.
                Err(e) if e.causa == Causa::NoExiste => Ok(Some("Alguna tarea ya no existe en Windows.")),
                otro => otro.map(|()| None),
            },
            Copia::Valor { raiz, clave, valor, tramos, previo } => {
                restaurar_valor(*raiz, clave, valor, *tramos, previo.as_ref(), s).map(|()| None)
            }
        };
        match hecho {
            Ok(n) => nota = nota.or(n),
            Err(e) => errores.push(e.motivo()),
        }
    }
    if errores.is_empty() { Ok(nota) } else { Err(errores.join(" ")) }
}

fn restaurar_servicio(nombre: &str, inicio: u32, diferido: bool, en_marcha: bool, s: &Sistema) -> Hecho<Nota> {
    s.servicios.poner_inicio(nombre, inicio)?;
    // Solo si hace falta: escribirlo siempre dejaría en el registro un valor que antes no estaba.
    if inicio == INICIO_AUTOMATICO && s.servicios.estado(nombre)?.diferido != diferido {
        s.servicios.poner_diferido(nombre, diferido)?;
    }
    let arranca = !en_marcha || s.servicios.arrancar(nombre).is_ok();
    Ok((!arranca).then_some("Windows lo iniciará cuando lo necesite o al reiniciar."))
}

fn restaurar_valor(
    raiz: Raiz,
    clave: &str,
    valor: &str,
    tramos: usize,
    previo: Option<&Valor>,
    s: &Sistema,
) -> Hecho<()> {
    if let Some(dato) = previo {
        return s.registro.escribir(raiz, clave, valor, dato);
    }
    match s.registro.quitar_valor(raiz, clave, valor) {
        Err(e) if e.causa != Causa::NoExiste => return Err(e),
        _ => {}
    }
    // Quita las claves que creamos, siempre que nadie haya guardado nada en ellas.
    let partes: Vec<_> = clave.split('\\').collect();
    for n in (tramos.max(1) + 1..=partes.len()).rev() {
        let tramo = partes[..n].join("\\");
        if !s.registro.existe(raiz, &tramo) {
            continue;
        }
        if !s.registro.subclaves(raiz, &tramo)?.is_empty() || !s.registro.valores(raiz, &tramo)?.is_empty() {
            break;
        }
        s.registro.borrar(raiz, &tramo)?;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::catalogo::{Catalogo, Categoria, Dato, Elemento, Mecanismo, Regla, Riesgo};
    use crate::memoria::Memoria;
    use crate::puertos::{EstadoServicio, Registro as _};

    const fn elemento(id: &'static str, mecanismo: Mecanismo) -> Elemento {
        Elemento {
            id,
            categoria: Categoria::Telemetria,
            nombre: "Prueba",
            que_hace: "Prueba.",
            pierdes: "Nada.",
            riesgo: Riesgo::Bajo,
            mecanismo,
        }
    }

    const fn regla(clave: &'static str) -> Regla {
        Regla { raiz: Raiz::Equipo, clave, valor: "V", desactivado: Dato::Numero(0) }
    }

    static ELEMENTOS: &[Elemento] = &[
        elemento("servicio", Mecanismo::Servicio("S")),
        elemento("tareas", Mecanismo::Tareas(&[r"\Una", r"\NoExiste"])),
        elemento(
            "ajustes",
            Mecanismo::Ajustes { grupos: &[&[regla(r"A\Nueva")], &[regla(r"A\B")]], ausente_es_desactivado: false },
        ),
        elemento(
            "prohibido",
            Mecanismo::Ajustes { grupos: &[&[regla(r"A\C")], &[regla("Prohibida")]], ausente_es_desactivado: false },
        ),
    ];
    const AREA: Catalogo = Catalogo(ELEMENTOS);

    fn aplicar_a(area: &dyn AreaReversible, modo: Modo, m: &Memoria, operacion: &str, ids: &[&str]) {
        let ids: Vec<String> = ids.iter().map(|i| (*i).into()).collect();
        aplicar(area, modo, operacion, "S-1-0", &ids, &m.sistema(), m).unwrap();
    }

    fn deshacer_todo(m: &Memoria) {
        let refs: Vec<_> = m.historial().into_iter().map(|e| (e.operacion, e.id)).collect();
        deshacer(&refs, &|_| m.sistema(), m).unwrap();
    }

    #[test]
    fn el_equipo_vuelve_exactamente_a_como_estaba() {
        let m = Memoria::default();
        m.poner_servicio("S", EstadoServicio { inicio: INICIO_AUTOMATICO, diferido: true, en_marcha: true });
        m.poner_tarea(r"\Una", true);
        m.escribir(Raiz::Equipo, r"A\B", "V", &Valor::texto("antes")).unwrap();
        let antes = m.foto();
        aplicar_a(&AREA, Modo::Desactivar, &m, "1", &["servicio", "tareas", "ajustes"]);
        assert!(m.historial().iter().all(|e| e.situacion == Situacion::Aplicado && !e.quitado && e.nota.is_empty()));
        assert_eq!(m.sistema().registro.leer(Raiz::Equipo, r"A\Nueva", "V").unwrap(), Some(Valor::numero(0)));
        // Repetirlo no hace nada: ya está desactivado.
        aplicar_a(&AREA, Modo::Desactivar, &m, "2", &["servicio", "tareas", "ajustes"]);
        assert_eq!(m.historial().len(), 3);
        deshacer_todo(&m);
        assert!(m.historial().iter().all(|e| e.situacion == Situacion::Deshecho));
        assert_eq!(m.foto(), antes);
    }

    #[test]
    fn si_una_pieza_falla_se_restaura_el_elemento_entero() {
        let m = Memoria::default();
        m.escribir(Raiz::Equipo, "A", "De otro", &Valor::numero(1)).unwrap();
        m.proteger("Prohibida");
        let antes = m.foto();
        aplicar_a(&AREA, Modo::Desactivar, &m, "1", &["prohibido"]);
        let e = m.historial().remove(0);
        assert_eq!((e.situacion, e.error.as_str()), (Situacion::Fallido, "Windows no permite cambiarlo."));
        assert!(!e.se_puede_deshacer());
        assert_eq!(m.foto(), antes);
    }

    #[test]
    fn una_copia_danada_no_se_restaura_a_medias() {
        let m = Memoria::default();
        aplicar_a(&AREA, Modo::Desactivar, &m, "1", &["ajustes"]);
        let mut e = m.historial().remove(0);
        e.copias.push("basura".into());
        m.guardar(&e).unwrap();
        let antes = m.foto();
        deshacer_todo(&m);
        assert_eq!(m.historial()[0].situacion, Situacion::Aplicado);
        assert_eq!(m.historial()[0].error, "La copia guardada está dañada.");
        assert_eq!(m.foto(), antes);
    }

    #[test]
    fn las_situaciones_guardadas_no_cambian() {
        assert_eq!(Situacion::TODAS.map(|(_, t)| t), ["pendiente", "aplicado", "deshecho", "fallido"]);
        assert!(Situacion::TODAS.iter().all(|(s, t)| Situacion::de_texto(t) == *s && s.a_texto() == *t));
    }

    /// Un área que el resto del núcleo no conoce. Si para que funcione hay que tocar el motor, las
    /// órdenes u otra área, la separación se ha roto.
    #[test]
    fn un_area_nueva_no_obliga_a_cambiar_nada_mas() {
        use crate::ordenes::{Orden, atender, interpretar};
        use crate::puertos::{Buzon, Limpiador};

        struct Menu;
        impl AreaReversible for Menu {
            fn orden(&self) -> &'static str {
                "--menu"
            }
            fn modos(&self) -> &'static [Modo] {
                &[Modo::Quitar]
            }
            fn reconoce(&self, id: &str) -> bool {
                id == "menu-abrir"
            }
            fn proponer<'a>(
                &'a self,
                _: Modo,
                ids: &'a [String],
                _: &str,
                s: &'a Sistema,
            ) -> Box<dyn Iterator<Item = Propuesta> + 'a> {
                Box::new(ids.iter().map(|id| {
                    Propuesta {
                        id: id.clone(),
                        nombre: "Abrir con".into(),
                        pasos: s
                            .copiar_clave(Raiz::Usuario, r"Menu\Abrir")
                            .map(|copia| vec![Paso { copia, accion: Accion::Quitar }])
                            .map_err(|e| e.motivo()),
                    }
                }))
            }
        }
        struct Nada;
        impl Limpiador for Nada {
            fn analizar(&self, _: &'static crate::limpieza::Zona, _: &dyn Fn() -> bool) -> crate::limpieza::Hallazgo {
                unreachable!()
            }
            fn borrar(&self, _: &[crate::limpieza::Pieza]) -> crate::limpieza::Balance {
                unreachable!()
            }
        }
        impl Buzon for Nada {
            fn dejar(&self, _: &str, _: crate::limpieza::Balance) -> Resultado<()> {
                unreachable!()
            }
            fn recoger(&self, _: &str) -> Resultado<crate::limpieza::Balance> {
                unreachable!()
            }
        }

        static AREAS: &crate::ordenes::Areas = &[&Catalogo::DE_WINDOWS, &Menu];
        let m = Memoria::default();
        m.escribir(Raiz::Usuario, r"Menu\Abrir\Orden", "", &Valor::texto("x.exe")).unwrap();
        let antes = m.foto();
        let encargar = |t: &str| {
            let orden: Option<Orden> = interpretar(&t.split(' ').map(Into::into).collect::<Vec<_>>(), AREAS);
            atender(orden.expect(t), &|_| m.sistema(), &m, &Nada, &Nada).unwrap();
        };
        encargar("--menu 1 S-1-0 menu-abrir");
        assert!(!m.existe(Raiz::Usuario, r"Menu\Abrir") && m.historial()[0].quitado);
        encargar("--deshacer 1/menu-abrir");
        assert_eq!(m.foto(), antes);
    }
}
