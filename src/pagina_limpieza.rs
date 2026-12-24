//! Páginas de limpieza: analizar, elegir, revisar y borrar.

use crate::{Aviso, Msg, Principal, dato, parrafo};
use limpiador_windows::cambios::nueva_operacion;
use limpiador_windows::elevacion::{self, Fallo};
use limpiador_windows::limpieza::{self, Apartado, Balance, Encargo, Hallazgo, Objetivo, Pieza, tamano};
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
pub struct Limpieza {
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
        match elevacion::pedir_limpieza(&nueva_operacion(), encargos) {
            Ok(b) => total.sumar(b),
            Err(Fallo::Rechazado) => {
                problema = Some("No se ha tocado lo que está en carpetas de Windows, porque no se aceptó el permiso.".to_string());
            }
            Err(Fallo::Otro(m)) => problema = Some(m),
        }
    }
    total.sumar(limpieza::borrar(propias));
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

impl Principal {
    pub fn actualizar_limpieza(&mut self, accion: Accion, cx: &ComponentContext<Self>) {
        let l = &mut self.limpieza;
        match accion {
            Accion::Analizar => {
                l.vaciar();
                l.fase = Fase::Analizando;
                self.aviso = None;
                l.tarea = Some(cx.spawn_background(|ficha| {
                    Msg::Limpieza(Accion::Analizado(limpieza::analizar(&|| ficha.is_cancelled())))
                }));
            }
            Accion::Cancelar => {
                if let Some(t) = l.tarea.take() {
                    t.cancel();
                }
                l.fase = Fase::SinAnalizar;
            }
            Accion::Analizado(h) => l.recibir(h),
            Accion::Abrir(zona, si) => {
                if si {
                    l.abiertas.insert(zona);
                } else {
                    l.abiertas.remove(zona);
                }
            }
            Accion::MarcarZona(zona, si) => l.marcar_zona(zona, si),
            Accion::Marcar(zona, i, si) => {
                let m = l.marcadas.entry(zona).or_default();
                if si {
                    m.insert(i);
                } else {
                    m.remove(&i);
                }
            }
            Accion::MarcarRegenerables(apartado) => {
                let zonas: Vec<_> = l
                    .hallazgos
                    .iter()
                    .filter(|h| h.zona.apartado == apartado && h.zona.se_regenera && !h.zona.avanzado)
                    .map(|h| h.zona.id)
                    .collect();
                for z in zonas {
                    l.marcar_zona(z, true);
                }
            }
            Accion::Quitar(apartado) => {
                l.marcadas.retain(|z, _| limpieza::buscar(z).is_some_and(|z| z.apartado != apartado));
            }
            Accion::Revisar(apartado) => l.revisando = Some(apartado),
            Accion::Decidir(resultado) => {
                let Some(apartado) = l.revisando.take() else { return };
                if resultado != ContentDialogResult::Primary || self.ocupado {
                    return;
                }
                let (mut propias, mut encargos) = (Vec::new(), Vec::new());
                for (h, elegidas) in l.elegidas(apartado) {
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
                self.ocupado = true;
                self.aviso = None;
                let _ = cx.spawn_background(move |_| {
                    let aviso = limpiar(&propias, &encargos);
                    Msg::Limpieza(Accion::Terminado(aviso, limpieza::analizar(&|| false)))
                });
            }
            Accion::Terminado(aviso, h) => {
                l.recibir(h);
                self.ocupado = false;
                self.aviso = Some(aviso);
            }
        }
    }
}

impl Limpieza {
    pub fn descripcion(apartado: Apartado) -> &'static str {
        match apartado {
            Apartado::Archivos => "Archivos que ocupan espacio y puedes borrar. Lo que borres no se puede recuperar.",
            Apartado::Rastros => {
                "Listas de lo que has abierto y buscado. Borrarlas protege tu privacidad, pero no libera espacio ni se puede deshacer."
            }
        }
    }

    pub fn revisando(&self) -> bool {
        self.revisando.is_some()
    }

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

    pub fn botones(&self, apartado: Apartado, avanzado: bool, ocupado: bool, cx: &ViewContext<Principal>) -> Vec<View> {
        if matches!(self.fase, Fase::Analizando) {
            return vec![
                Button::new().on_click(cx.callback(|()| Msg::Limpieza(Accion::Cancelar))).content("Cancelar").into(),
            ];
        }
        let listo = matches!(self.fase, Fase::Lista);
        let analizar = Button::new()
            .is_enabled(!ocupado)
            .on_click(cx.callback(|()| Msg::Limpieza(Accion::Analizar)))
            .content(if listo { "Volver a analizar" } else { "Analizar" });
        if !listo {
            return vec![analizar.style(ButtonStyle::Accent).into()];
        }
        let elegidas = self.elegidas(apartado);
        let mut botones = vec![analizar.into()];
        if !elegidas.is_empty() {
            botones.push(
                Button::new()
                    .is_enabled(!ocupado)
                    .on_click(cx.callback(move |()| Msg::Limpieza(Accion::Quitar(apartado))))
                    .content("Quitar selección")
                    .into(),
            );
        } else if self.visibles(apartado, avanzado, "").iter().any(|h| h.zona.se_regenera && !h.zona.avanzado) {
            botones.push(
                Button::new()
                    .is_enabled(!ocupado)
                    .on_click(cx.callback(move |()| Msg::Limpieza(Accion::MarcarRegenerables(apartado))))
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
                .is_enabled(!ocupado && !elegidas.is_empty())
                .on_click(cx.callback(move |()| Msg::Limpieza(Accion::Revisar(apartado))))
                .content(texto)
                .into(),
        );
        botones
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

    pub fn lista(
        &self,
        apartado: Apartado,
        avanzado: bool,
        ocupado: bool,
        busqueda: &str,
        cx: &ViewContext<Principal>,
    ) -> Vec<KeyedView> {
        let mensaje = |t: &str| vec![keyed("mensaje", parrafo(t).margin(Thickness::xy(0.0, 24.0)))];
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
        let zonas = self.visibles(apartado, avanzado, busqueda);
        if zonas.is_empty() {
            return mensaje(if busqueda.trim().is_empty() {
                "No hay nada que limpiar aquí."
            } else {
                "Nada coincide con la búsqueda. Prueba con otra palabra."
            });
        }
        zonas.into_iter().map(|h| self.tarjeta(h, ocupado, busqueda, cx)).collect()
    }

    fn tarjeta(&self, h: &Hallazgo, ocupado: bool, busqueda: &str, cx: &ViewContext<Principal>) -> KeyedView {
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
                    .on_click(cx.callback(move |()| Msg::Limpieza(Accion::MarcarZona(id, marca != Some(true))))),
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
                .on_is_expanded_changed(cx.callback(move |si: bool| Msg::Limpieza(Accion::Abrir(id, si))))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).keyed_children(detalle)),
        )
    }

    fn filas(&self, h: &Hallazgo, ocupado: bool, busqueda: &str, cx: &ViewContext<Principal>) -> Vec<KeyedView> {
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
                                Msg::Limpieza(Accion::Marcar(id, i, v == Some(true)))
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

    pub fn revision(&self, cx: &ViewContext<Principal>) -> ContentDialog {
        let apartado = self.revisando.unwrap_or(Apartado::Archivos);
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
        ContentDialog::new()
            .title("Revisar lo que se va a borrar")
            .primary_button_text(if bytes > 0 { format!("Borrar {}", tamano(bytes)) } else { "Borrar".into() })
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Close)
            .is_open(self.revisando.is_some())
            .on_closed(cx.callback(|r: ContentDialogResult| Msg::Limpieza(Accion::Decidir(r))))
            .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(cuerpo)))
    }
}
