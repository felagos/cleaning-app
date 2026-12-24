//! Página del catálogo: servicios, telemetría y funciones de IA. Las tres vistas comparten la
//! selección, así que se puede revisar todo junto.

use super::{Cc, Pagina, Vc, Vista, cuadro, dato, fallo, mensaje, msg, parrafo, selector_de_modo};
use crate::encargo::Entorno;
use crate::equipo::{self, CATALOGO};
use crate::ventana::Msg;
use limpiador_nucleo::area::Modo;
use limpiador_nucleo::catalogo::{Categoria, Estado, Lectura, Mecanismo, Riesgo};
use std::collections::HashSet;
use windows_reactor::*;

const GRUPOS: [(Estado, &str, &str); 4] = [
    (Estado::Activo, "Activos", ""),
    (Estado::Detenido, "Detenidos", "No están en marcha, pero Windows puede iniciarlos cuando quiera."),
    (Estado::Desactivado, "Desactivados", ""),
    (Estado::SinDatos, "Sin datos", "Windows no ha permitido leer su estado."),
];

pub enum Accion {
    Leido(Result<Vec<Lectura>, String>),
    Marcar(&'static str, bool),
    Revisar,
    Decidir(ContentDialogResult),
}

#[derive(Default)]
enum Datos {
    #[default]
    Cargando,
    Listos(Vec<Lectura>),
    Fallo(String),
}

#[derive(Default)]
pub struct PaginaCatalogo {
    datos: Datos,
    marcados: HashSet<&'static str>,
    revisando: bool,
}

fn glifo(c: Categoria) -> &'static str {
    match c {
        Categoria::Servicios => "\u{E713}",
        Categoria::Telemetria => "\u{E9D9}",
        Categoria::Ia => "\u{E99A}",
    }
}

fn desactivable(l: &Lectura) -> bool {
    matches!(l.estado, Estado::Activo | Estado::Detenido)
}

fn en_modo(l: &Lectura, e: &Entorno) -> bool {
    e.avanzado || l.elemento.riesgo == Riesgo::Bajo
}

impl PaginaCatalogo {
    fn lecturas(&self) -> &[Lectura] {
        match &self.datos {
            Datos::Listos(l) => l,
            _ => &[],
        }
    }

    fn visible(&self, l: &Lectura, vista: &str, e: &Entorno) -> bool {
        let q = e.consulta();
        let contiene = |t: &str| t.to_lowercase().contains(&q);
        l.elemento.categoria.clave() == vista
            && en_modo(l, e)
            && (q.is_empty()
                || contiene(l.elemento.nombre)
                || contiene(l.elemento.que_hace)
                || (e.avanzado && l.tecnico.iter().any(|(_, v)| contiene(v))))
    }

    fn tarjeta(&self, l: &Lectura, entorno: &Entorno, cx: &Vc) -> KeyedView {
        let el = l.elemento;
        let id = el.id;
        let marcado = self.marcados.contains(id);
        let estado = if marcado { "Seleccionado" } else { &l.texto };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(marcado)
                    .is_enabled(desactivable(l) && !entorno.ocupado)
                    .automation_name(format!("Seleccionar {}, {}", el.nombre, l.texto))
                    .min_width(0.0)
                    .on_is_checked_changed(cx.callback(move |v: Option<bool>| msg::<Self>(Accion::Marcar(id, v == Some(true))))),
                StackPanel::new().grid_column(1).children((
                    parrafo(el.nombre),
                    parrafo(el.que_hace).font_size(12.0),
                )),
                TextBlock::new().text(estado).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let riesgo = match el.riesgo {
            Riesgo::Bajo => "Bajo. Poca gente lo echa en falta.",
            Riesgo::Medio => "Medio. Comprueba antes que no usas lo que depende de él.",
        };
        let mut detalle = vec![dato("Qué pierdes al desactivarlo", el.pierdes), dato("Riesgo", riesgo)];
        if entorno.avanzado {
            detalle.extend(l.tecnico.iter().map(|(t, v)| dato(t, v)));
        }
        keyed(
            id,
            Expander::new()
                .automation_name(format!("{}, {}", el.nombre, l.texto))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).children(detalle)),
        )
    }
}

impl Pagina for PaginaCatalogo {
    type Accion = Accion;

    fn vistas(&self) -> Vec<Vista> {
        let vista = |c: Categoria| Vista {
            clave: c.clave(),
            titulo: c.titulo(),
            descripcion: c.descripcion(),
            glifo: glifo(c),
            grupo: None,
        };
        Categoria::TODAS.map(vista).into()
    }

    fn leer() -> Option<Accion> {
        Some(Accion::Leido(equipo::con_usuario(|_, s| CATALOGO.leer(s)).and_then(|l| l)))
    }

    fn esperar(&mut self) {
        self.datos = Datos::Cargando;
    }

    fn actualizar(&mut self, accion: Accion, e: &mut Entorno, cx: &Cc) {
        match accion {
            Accion::Leido(Ok(l)) => {
                // Lo que ya no se puede desactivar deja de estar seleccionado.
                self.marcados.retain(|id| l.iter().any(|l| l.elemento.id == *id && desactivable(l)));
                self.datos = Datos::Listos(l);
            }
            Accion::Leido(Err(m)) => self.datos = Datos::Fallo(m),
            Accion::Marcar(id, true) => {
                self.marcados.insert(id);
            }
            Accion::Marcar(id, false) => {
                self.marcados.remove(id);
            }
            Accion::Revisar => self.revisando = true,
            Accion::Decidir(resultado) => {
                self.revisando = false;
                if resultado == ContentDialogResult::Primary {
                    let ids = self.marcados.iter().map(|id| (*id).into()).collect();
                    e.cambiar(&CATALOGO, Modo::Desactivar, ids, cx);
                }
            }
        }
    }

    fn botones(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        let listos = matches!(self.datos, Datos::Listos(_));
        let total = self.marcados.len();
        vec![
            selector_de_modo(e, cx),
            Button::new()
                .is_enabled(!e.ocupado && !matches!(self.datos, Datos::Cargando))
                .on_click(cx.callback(|()| Msg::Actualizar))
                .content("Volver a leer")
                .into(),
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(listos && !e.ocupado && total > 0)
                .on_click(cx.callback(|()| msg::<Self>(Accion::Revisar)))
                .content(if total == 0 { "Revisar".to_string() } else { format!("Revisar ({total})") })
                .into(),
        ]
    }

    fn aviso(&self, e: &Entorno) -> Option<String> {
        let marcados = self.lecturas().iter().filter(|l| self.marcados.contains(l.elemento.id));
        match marcados.filter(|l| !en_modo(l, e)).count() {
            0 => None,
            1 => Some("Hay 1 elemento seleccionado que solo se ve en el modo avanzado.".into()),
            n => Some(format!("Hay {n} elementos seleccionados que solo se ven en el modo avanzado.")),
        }
    }

    fn lista(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        match &self.datos {
            Datos::Cargando => {
                return vec![keyed(
                    "cargando",
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .margin(Thickness::xy(0.0, 24.0))
                        .children((ProgressRing::new().automation_name("Cargando"), "Leyendo el estado de Windows"))
                )];
            }
            Datos::Fallo(motivo) => {
                return fallo(
                    "No se ha podido leer el estado de Windows",
                    format!("{motivo} Pulsa «Volver a leer» para intentarlo de nuevo."),
                );
            }
            Datos::Listos(_) => {}
        }
        let mut lista = Vec::new();
        for (estado, titulo, nota) in GRUPOS {
            let grupo: Vec<_> = self.lecturas().iter().filter(|l| l.estado == estado && self.visible(l, vista, e)).collect();
            if grupo.is_empty() {
                continue;
            }
            let mut cabecera: Vec<View> = vec![
                TextBlock::new()
                    .text(format!("{titulo} ({})", grupo.len()))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .into(),
            ];
            if !nota.is_empty() {
                cabecera.push(parrafo(nota).font_size(12.0).into());
            }
            lista.push(keyed(
                titulo,
                StackPanel::new().margin(Thickness::new(0.0, 20.0, 0.0, 4.0)).children(cabecera),
            ));
            lista.extend(grupo.into_iter().map(|l| self.tarjeta(l, e, cx)));
        }
        if lista.is_empty() {
            let texto = match (e.consulta().is_empty(), e.avanzado) {
                (false, false) => "Nada coincide con la búsqueda. Prueba con otra palabra o con el modo avanzado.",
                (false, true) => "Nada coincide con la búsqueda. Prueba con otra palabra.",
                (true, false) => "No hay elementos de riesgo bajo aquí. El modo avanzado muestra el resto.",
                (true, true) => "Este equipo no tiene elementos de esta categoría.",
            };
            return mensaje(texto);
        }
        lista
    }

    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.revisando {
            return None;
        }
        let mut cuerpo = vec![
            parrafo("Windows te pedirá permiso de administrador. Antes de cada cambio se guarda el estado actual y podrás deshacerlo desde Historial.").into(),
        ];
        cuerpo.extend(self.lecturas().iter().filter(|l| self.marcados.contains(l.elemento.id)).map(|l| {
            let despues = match l.elemento.mecanismo {
                Mecanismo::Ajustes { .. } => "bloqueado",
                _ => "desactivado",
            };
            dato(
                l.elemento.nombre,
                format!("Ahora: {}. Después: {despues}. {}", l.texto.to_lowercase(), l.elemento.pierdes),
            )
        }));
        let boton = format!("Desactivar ({})", self.marcados.len());
        Some(cuadro::<Self>("Revisar cambios", boton, cuerpo, Accion::Decidir, cx))
    }
}
