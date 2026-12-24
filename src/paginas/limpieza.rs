//! Páginas de limpieza: analizar, elegir, revisar y borrar.

use super::{Cc, LIMPIEZA, Pagina, Vc, Vista, cuadro, dato, mensaje, msg, parrafo, selector_de_modo};
use crate::encargo::{Aviso, Entorno};
use crate::equipo::{self, LimpiadorWindows};
use limpiador_nucleo::limpieza::{self, Apartado, Balance, Encargo, Hallazgo, Objetivo, Pieza, tamano};
use limpiador_nucleo::motor::nueva_operacion;
use limpiador_nucleo::puertos::{Fallo, Limpiador as _};
use std::collections::{HashMap, HashSet};
use windows_reactor::*;

/// Filas que se muestran al abrir una categoría. Las más grandes van primero.
const FILAS: usize = 100;

pub enum Accion {
    Analizar,
    Cancelar,
    Analizado(Vec<Hallazgo>),
    Abrir(&'static str, bool),
    MarcarZona(&'static str, bool),
    Marcar(&'static str, usize, bool),
    MarcarRegenerables(Apartado),
    Quitar(Apartado),
    Revisar(Apartado),
    Decidir(ContentDialogResult),
    Terminado(Aviso, Vec<Hallazgo>),
}

#[derive(Default)]
enum Fase {
    #[default]
    SinAnalizar,
    Analizando,
    Lista,
}

#[derive(Default)]
pub struct PaginaLimpieza {
    fase: Fase,
    tarea: Option<ComponentTask>,
    hallazgos: Vec<Hallazgo>,
    /// Posiciones elegidas dentro de cada zona.
    marcadas: HashMap<&'static str, HashSet<usize>>,
    abiertas: HashSet<&'static str>,
    revisando: Option<Apartado>,
}

fn unidades(n: u64) -> String {
    if n == 1 { "1 elemento".into() } else { format!("{n} elementos") }
}

fn frase(b: Balance) -> String {
    let mut t = if b.bytes > 0 {
        format!("Se han liberado {} ({}).", tamano(b.bytes), unidades(b.borrados))
    } else {
        format!("Se han borrado {}.", unidades(b.borrados))
    };
    match b.omitidos {
        0 => {}
        1 => t.push_str(" Se ha dejado 1 elemento que estaba en uso o protegido."),
        n => t.push_str(&format!(" Se han dejado {n} elementos que estaban en uso o protegidos.")),
    }
    t
}

/// Borra lo del usuario en este proceso y encarga lo del sistema al que tiene permisos.
fn limpiar(propias: &[Pieza], encargos: &[Encargo]) -> Aviso {
    let mut total = Balance::default();
    let mut problema = None;
    // Primero el permiso, para no pedirlo por sorpresa después de un borrado largo.
    if !encargos.is_empty() {
        match equipo::pedir_limpieza(&nueva_operacion(), encargos) {
            Ok(b) => total.sumar(b),
            Err(Fallo::Rechazado) => {
                problema = Some("No se ha tocado lo que está en carpetas de Windows, porque no se aceptó el permiso.".to_string());
            }
            Err(Fallo::Otro(m)) => problema = Some(m),
        }
    }
    total.sumar(LimpiadorWindows::de_este_equipo().borrar(propias));
    let (gravedad, titulo) = match (&problema, total.omitidos) {
        (Some(_), _) if total.borrados == 0 => (InfoBarSeverity::Informational, "No se ha borrado nada"),
        (Some(_), _) => (InfoBarSeverity::Warning, "Limpieza incompleta"),
        (None, 0) => (InfoBarSeverity::Success, "Limpieza terminada"),
        (None, _) if total.borrados == 0 => (InfoBarSeverity::Warning, "No se ha podido borrar nada"),
        (None, _) => (InfoBarSeverity::Success, "Limpieza terminada"),
    };
    let mut mensaje = frase(total);
    if let Some(p) = problema {
        mensaje = format!("{p} {mensaje}");
    }
    Aviso { gravedad, titulo, mensaje }
}

const VISTAS: [(Apartado, &str); 2] = [(Apartado::Archivos, "archivos"), (Apartado::Rastros, "rastros")];

fn apartado_de(vista: &str) -> Apartado {
    VISTAS.iter().find(|(_, clave)| *clave == vista).map_or(Apartado::Archivos, |(a, _)| *a)
}

fn analizar(cancelado: &(dyn Fn() -> bool + Sync)) -> Vec<Hallazgo> {
    limpieza::analizar(&LimpiadorWindows::de_este_equipo(), cancelado)
}

impl PaginaLimpieza {
    fn vaciar(&mut self) {
        self.hallazgos.clear();
        self.marcadas.clear();
    }

    fn recibir(&mut self, hallazgos: Vec<Hallazgo>) {
        self.vaciar();
        self.hallazgos = hallazgos;
        self.tarea = None;
        self.fase = Fase::Lista;
    }

    fn marcar_zona(&mut self, zona: &'static str, si: bool) {
        let total = self.hallazgos.iter().find(|h| h.zona.id == zona).map_or(0, |h| h.piezas.len());
        if si {
            self.marcadas.insert(zona, (0..total).collect());
        } else {
            self.marcadas.remove(zona);
        }
    }

    fn marcada(&self, zona: &str, i: usize) -> bool {
        self.marcadas.get(zona).is_some_and(|m| m.contains(&i))
    }

    /// Lo elegido en un apartado, zona a zona.
    fn elegidas(&self, apartado: Apartado) -> Vec<(&Hallazgo, Vec<&Pieza>)> {
        self.hallazgos
            .iter()
            .filter(|h| h.zona.apartado == apartado)
            .map(|h| {
                let p = h.piezas.iter().enumerate().filter(|(i, _)| self.marcada(h.zona.id, *i)).map(|(_, p)| p);
                (h, p.collect::<Vec<_>>())
            })
            .filter(|(_, p)| !p.is_empty())
            .collect()
    }

    /// Zonas que se muestran. Lo elegido se ve siempre, aunque el modo sencillo lo ocultaría.
    fn visibles(&self, apartado: Apartado, avanzado: bool, busqueda: &str) -> Vec<&Hallazgo> {
        let q = busqueda.trim().to_lowercase();
        let mut v: Vec<_> = self
            .hallazgos
            .iter()
            .filter(|h| {
                let z = h.zona;
                z.apartado == apartado
                    && (avanzado || !z.avanzado || self.marcadas.get(z.id).is_some_and(|m| !m.is_empty()))
                    && (q.is_empty()
                        || z.nombre.to_lowercase().contains(&q)
                        || z.que_es.to_lowercase().contains(&q)
                        || h.piezas.iter().any(|p| p.nombre.to_lowercase().contains(&q)))
            })
            .collect();
        v.sort_by_key(|h| std::cmp::Reverse(h.bytes()));
        v
    }

    fn tarjeta(&self, h: &Hallazgo, ocupado: bool, busqueda: &str, cx: &Vc) -> KeyedView {
        let (z, id) = (h.zona, h.zona.id);
        let elegidas = self.marcadas.get(id).map_or(0, HashSet::len);
        let marca = match elegidas {
            0 => Some(false),
            n if n == h.piezas.len() => Some(true),
            _ => None,
        };
        let desconocido = h.piezas.iter().any(|p| p.objetivo == Objetivo::ZonaEntera);
        let medida = if desconocido {
            "Tamaño desconocido".to_string()
        } else if z.apartado == Apartado::Rastros {
            unidades(h.piezas.iter().map(|p| p.elementos).sum())
        } else {
            tamano(h.bytes())
        };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(marca)
                    .is_enabled(!ocupado)
                    .automation_name(format!("Seleccionar {}, {medida}", z.nombre))
                    .min_width(0.0)
                    // Con una parte elegida, el clic completa la selección.
                    .on_click(cx.callback(move |()| msg::<Self>(Accion::MarcarZona(id, marca != Some(true))))),
                StackPanel::new().grid_column(1).children((parrafo(z.nombre), parrafo(z.que_es).font_size(12.0))),
                TextBlock::new().text(&medida).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let abierta = self.abiertas.contains(id);
        let mut detalle = vec![keyed("consecuencia", dato("Qué pasa al borrarlo", z.consecuencia))];
        if z.sistema {
            detalle.push(keyed("permiso", dato("Permiso", "Windows te pedirá permiso de administrador.")));
        }
        // Solo se crean las filas de lo que está abierto: puede haber miles de archivos.
        if abierta {
            detalle.extend(self.filas(h, ocupado, busqueda, cx));
        }
        keyed(
            id,
            Expander::new()
                .automation_name(format!("{}, {medida}", z.nombre))
                .is_expanded(abierta)
                .on_is_expanded_changed(cx.callback(move |si: bool| msg::<Self>(Accion::Abrir(id, si))))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).keyed_children(detalle)),
        )
    }

    fn filas(&self, h: &Hallazgo, ocupado: bool, busqueda: &str, cx: &Vc) -> Vec<KeyedView> {
        let id = h.zona.id;
        let q = busqueda.trim().to_lowercase();
        // La búsqueda filtra los archivos si alguno coincide; si solo coincide la categoría, salen todos.
        let coinciden: Vec<_> = h
            .piezas
            .iter()
            .enumerate()
            .filter(|(_, p)| q.is_empty() || p.nombre.to_lowercase().contains(&q))
            .collect();
        let piezas = if coinciden.is_empty() { h.piezas.iter().enumerate().collect() } else { coinciden };
        let mut filas = vec![keyed(
            "titulo",
            TextBlock::new().text("Elegir uno a uno").font_weight(FontWeight::SEMI_BOLD),
        )];
        filas.extend(piezas.iter().take(FILAS).map(|&(i, p)| {
            let medida = match (&p.objetivo, h.zona.apartado) {
                (Objetivo::ZonaEntera, _) => String::new(),
                (_, Apartado::Rastros) if p.bytes == 0 => unidades(p.elementos),
                _ => tamano(p.bytes),
            };
            let mut textos: Vec<View> = vec![parrafo(&p.nombre).into()];
            if !p.lugar.is_empty() {
                textos.push(parrafo(&p.lugar).font_size(12.0).into());
            }
            keyed(
                format!("pieza-{i}"),
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        CheckBox::new()
                            .is_checked(self.marcada(id, i))
                            .is_enabled(!ocupado)
                            .automation_name(format!("Seleccionar {}, {medida}", p.nombre))
                            .min_width(0.0)
                            .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                                msg::<Self>(Accion::Marcar(id, i, v == Some(true)))
                            })),
                        StackPanel::new().grid_column(1).children(textos),
                        TextBlock::new().text(&medida).grid_column(2).vertical_alignment(VerticalAlignment::Center),
                    )),
            )
        }));
        if piezas.len() > FILAS {
            filas.push(keyed(
                "resto",
                parrafo(format!(
                    "Se muestran los {FILAS} más grandes de {}. Usa la búsqueda para encontrar otro.",
                    piezas.len()
                ))
                .font_size(12.0),
            ));
        }
        filas
    }
}

impl Pagina for PaginaLimpieza {
    type Accion = Accion;

    fn vistas(&self) -> Vec<Vista> {
        let vista = |(apartado, clave)| {
            let (titulo, glifo, descripcion) = match apartado {
                Apartado::Archivos => (
                    "Archivos",
                    "\u{E8B7}",
                    "Archivos que ocupan espacio y puedes borrar. Lo que borres no se puede recuperar.",
                ),
                Apartado::Rastros => (
                    "Rastros",
                    "\u{E890}",
                    "Listas de lo que has abierto y buscado. Borrarlas protege tu privacidad, pero no libera espacio ni se puede deshacer.",
                ),
            };
            Vista { clave, titulo, descripcion, glifo, grupo: Some(&LIMPIEZA) }
        };
        VISTAS.map(vista).into()
    }

    fn actualizar(&mut self, accion: Accion, e: &mut Entorno, cx: &Cc) {
        match accion {
            Accion::Analizar => {
                self.vaciar();
                self.fase = Fase::Analizando;
                e.aviso = None;
                self.tarea = Some(cx.spawn_background(|ficha| {
                    msg::<Self>(Accion::Analizado(analizar(&|| ficha.is_cancelled())))
                }));
            }
            Accion::Cancelar => {
                if let Some(t) = self.tarea.take() {
                    t.cancel();
                }
                self.fase = Fase::SinAnalizar;
            }
            Accion::Analizado(h) => self.recibir(h),
            Accion::Abrir(zona, si) => {
                if si {
                    self.abiertas.insert(zona);
                } else {
                    self.abiertas.remove(zona);
                }
            }
            Accion::MarcarZona(zona, si) => self.marcar_zona(zona, si),
            Accion::Marcar(zona, i, si) => {
                let m = self.marcadas.entry(zona).or_default();
                if si {
                    m.insert(i);
                } else {
                    m.remove(&i);
                }
            }
            Accion::MarcarRegenerables(apartado) => {
                let zonas: Vec<_> = self
                    .hallazgos
                    .iter()
                    .filter(|h| h.zona.apartado == apartado && h.zona.se_regenera && !h.zona.avanzado)
                    .map(|h| h.zona.id)
                    .collect();
                for z in zonas {
                    self.marcar_zona(z, true);
                }
            }
            Accion::Quitar(apartado) => {
                self.marcadas.retain(|z, _| limpieza::buscar(z).is_some_and(|z| z.apartado != apartado));
            }
            Accion::Revisar(apartado) => self.revisando = Some(apartado),
            Accion::Decidir(resultado) => {
                let Some(apartado) = self.revisando.take() else { return };
                if resultado != ContentDialogResult::Primary || e.ocupado {
                    return;
                }
                let (mut propias, mut encargos) = (Vec::new(), Vec::new());
                for (h, elegidas) in self.elegidas(apartado) {
                    if !h.zona.sistema {
                        propias.extend(elegidas.into_iter().cloned());
                        continue;
                    }
                    let entera = elegidas.len() == h.piezas.len()
                        || elegidas.iter().any(|p| p.objetivo == Objetivo::ZonaEntera);
                    let rutas = elegidas.iter().filter_map(|p| match &p.objetivo {
                        Objetivo::Ruta(r) => Some(r.clone()),
                        _ => None,
                    });
                    encargos.push(Encargo { zona: h.zona.id.into(), rutas: (!entera).then(|| rutas.collect()) });
                }
                if propias.is_empty() && encargos.is_empty() {
                    return;
                }
                e.ocupado = true;
                e.aviso = None;
                let _ = cx.spawn_background(move |_| {
                    let aviso = limpiar(&propias, &encargos);
                    msg::<Self>(Accion::Terminado(aviso, analizar(&|| false)))
                });
            }
            Accion::Terminado(aviso, h) => {
                self.recibir(h);
                e.ocupado = false;
                e.aviso = Some(aviso);
            }
        }
    }
    fn botones(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        let apartado = apartado_de(vista);
        let modo = selector_de_modo(e, cx);
        if matches!(self.fase, Fase::Analizando) {
            return vec![
                modo,
                Button::new().on_click(cx.callback(|()| msg::<Self>(Accion::Cancelar))).content("Cancelar").into(),
            ];
        }
        let listo = matches!(self.fase, Fase::Lista);
        let analizar = Button::new()
            .is_enabled(!e.ocupado)
            .on_click(cx.callback(|()| msg::<Self>(Accion::Analizar)))
            .content(if listo { "Volver a analizar" } else { "Analizar" });
        if !listo {
            return vec![modo, analizar.style(ButtonStyle::Accent).into()];
        }
        let elegidas = self.elegidas(apartado);
        let mut botones = vec![modo, analizar.into()];
        if !elegidas.is_empty() {
            botones.push(
                Button::new()
                    .is_enabled(!e.ocupado)
                    .on_click(cx.callback(move |()| msg::<Self>(Accion::Quitar(apartado))))
                    .content("Quitar selección")
                    .into(),
            );
        } else if self.visibles(apartado, e.avanzado, "").iter().any(|h| h.zona.se_regenera && !h.zona.avanzado) {
            botones.push(
                Button::new()
                    .is_enabled(!e.ocupado)
                    .on_click(cx.callback(move |()| msg::<Self>(Accion::MarcarRegenerables(apartado))))
                    .content("Seleccionar lo que se regenera")
                    .into(),
            );
        }
        let bytes: u64 = elegidas.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let texto = if elegidas.is_empty() {
            "Revisar".to_string()
        } else if bytes > 0 {
            format!("Revisar ({})", tamano(bytes))
        } else {
            format!("Revisar ({})", elegidas.iter().map(|(_, p)| p.len()).sum::<usize>())
        };
        botones.push(
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(!e.ocupado && !elegidas.is_empty())
                .on_click(cx.callback(move |()| msg::<Self>(Accion::Revisar(apartado))))
                .content(texto)
                .into(),
        );
        botones
    }

    fn lista(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        match self.fase {
            Fase::SinAnalizar => {
                return mensaje("Pulsa «Analizar» para ver qué se puede borrar. El análisis no cambia nada.");
            }
            Fase::Analizando => {
                return vec![keyed(
                    "analizando",
                    StackPanel::new().spacing(12.0).margin(Thickness::xy(0.0, 24.0)).children((
                        parrafo("Midiendo carpetas. Puede tardar un poco si hay muchos archivos."),
                        ProgressBar::new().is_indeterminate(true).automation_name("Analizando"),
                    )),
                )];
            }
            Fase::Lista => {}
        }
        let zonas = self.visibles(apartado_de(vista), e.avanzado, &e.busqueda);
        if zonas.is_empty() {
            return mensaje(if e.consulta().is_empty() {
                "No hay nada que limpiar aquí."
            } else {
                "Nada coincide con la búsqueda. Prueba con otra palabra."
            });
        }
        zonas.into_iter().map(|h| self.tarjeta(h, e.ocupado, &e.busqueda, cx)).collect()
    }

    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        let apartado = self.revisando?;
        let elegidas = self.elegidas(apartado);
        let bytes: u64 = elegidas.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let mut cuerpo: Vec<View> = vec![
            InfoBar::new()
                .severity(InfoBarSeverity::Warning)
                .is_closable(false)
                .is_open(true)
                .title("Esto no se puede deshacer")
                .message("Lo que borres no irá a la Papelera ni al Historial.")
                .into(),
        ];
        if elegidas.iter().any(|(h, _)| h.zona.sistema) {
            cuerpo.push(parrafo("Windows te pedirá permiso de administrador para borrar en sus carpetas.").into());
        }
        cuerpo.extend(elegidas.iter().map(|(h, p)| {
            let peso: u64 = p.iter().map(|p| p.bytes).sum();
            let mut titulo = h.zona.nombre.to_string();
            if p.len() < h.piezas.len() {
                titulo.push_str(&format!(": {} de {}", p.len(), h.piezas.len()));
            }
            if p.iter().any(|p| p.objetivo == Objetivo::ZonaEntera) {
                titulo.push_str(" (tamaño desconocido)");
            } else if peso > 0 {
                titulo.push_str(&format!(" ({})", tamano(peso)));
            }
            dato(&titulo, h.zona.consecuencia)
        }));
        let boton = if bytes > 0 { format!("Borrar {}", tamano(bytes)) } else { "Borrar".into() };
        Some(cuadro::<Self>("Revisar lo que se va a borrar", boton, cuerpo, Accion::Decidir, cx))
    }
}
