//! Catalog page: services, telemetry and AI features. The three views share the selection, so
//! everything can be reviewed together.

use super::{Cc, Page, PageView, Vc, dialog, fact, failure, message, mode_selector, msg, paragraph};
use crate::machine::{self, CATALOG};
use crate::request::Environment;
use crate::window::Msg;
use cleaner_core::area::Mode;
use cleaner_core::catalog::{Category, Mechanism, Reading, Risk, Status};
use std::collections::HashSet;
use windows_reactor::*;

const GROUPS: [(Status, &str, &str); 4] = [
    (Status::Active, "Activos", ""),
    (Status::Stopped, "Detenidos", "No están en marcha, pero Windows puede iniciarlos cuando quiera."),
    (Status::Disabled, "Desactivados", ""),
    (Status::NoData, "Sin datos", "Windows no ha permitido leer su estado."),
];

pub enum Action {
    Loaded(Result<Vec<Reading>, String>),
    Select(&'static str, bool),
    Review,
    Decide(ContentDialogResult),
}

#[derive(Default)]
enum Contents {
    #[default]
    Loading,
    Ready(Vec<Reading>),
    Failure(String),
}

#[derive(Default)]
pub struct CatalogPage {
    contents: Contents,
    selected_ids: HashSet<&'static str>,
    reviewing: bool,
}

fn glyph(c: Category) -> &'static str {
    match c {
        Category::Services => "\u{E713}",
        Category::Telemetry => "\u{E9D9}",
        Category::Ai => "\u{E99A}",
    }
}

fn can_be_disabled(l: &Reading) -> bool {
    matches!(l.status, Status::Active | Status::Stopped)
}

fn shown_in_mode(l: &Reading, e: &Environment) -> bool {
    e.advanced || l.item.risk == Risk::Low
}

impl CatalogPage {
    fn readings(&self) -> &[Reading] {
        match &self.contents {
            Contents::Ready(l) => l,
            _ => &[],
        }
    }

    fn visible(&self, l: &Reading, page_view: &str, e: &Environment) -> bool {
        let q = e.needle();
        let contains_query = |t: &str| t.to_lowercase().contains(&q);
        l.item.category.key() == page_view
            && shown_in_mode(l, e)
            && (q.is_empty()
                || contains_query(l.item.name)
                || contains_query(l.item.what_it_does)
                || (e.advanced && l.technical.iter().any(|(_, v)| contains_query(v))))
    }

    fn card(&self, l: &Reading, environment: &Environment, cx: &Vc) -> KeyedView {
        let el = l.item;
        let id = el.id;
        let selected = self.selected_ids.contains(id);
        let status = if selected { "Seleccionado" } else { &l.text };
        let header = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(selected)
                    .is_enabled(can_be_disabled(l) && !environment.busy)
                    .automation_name(format!("Seleccionar {}, {}", el.name, l.text))
                    .min_width(0.0)
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, v == Some(true)))),
                    ),
                StackPanel::new()
                    .grid_column(1)
                    .children((paragraph(el.name), paragraph(el.what_it_does).font_size(12.0))),
                TextBlock::new().text(status).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let risk = match el.risk {
            Risk::Low => "Bajo. Poca gente lo echa en falta.",
            Risk::Medium => "Medio. Comprueba antes que no usas lo que depende de él.",
        };
        let mut detail = vec![fact("Qué pierdes al desactivarlo", el.what_you_lose), fact("Riesgo", risk)];
        if environment.advanced {
            detail.extend(l.technical.iter().map(|(t, v)| fact(t, v)));
        }
        keyed(
            id,
            Expander::new()
                .automation_name(format!("{}, {}", el.name, l.text))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(header)
                .content(StackPanel::new().spacing(12.0).children(detail)),
        )
    }
}

impl Page for CatalogPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        let page_view = |c: Category| PageView {
            key: c.key(),
            title: c.title(),
            description: c.description(),
            glyph: glyph(c),
            group: None,
        };
        Category::ALL.map(page_view).into()
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::for_current_user(|_, s| CATALOG.read(s)).and_then(|l| l)))
    }

    fn wait_for_data(&mut self) {
        self.contents = Contents::Loading;
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(Ok(l)) => {
                // What can no longer be disabled stops being selected.
                self.selected_ids.retain(|id| l.iter().any(|l| l.item.id == *id && can_be_disabled(l)));
                self.contents = Contents::Ready(l);
            }
            Action::Loaded(Err(m)) => self.contents = Contents::Failure(m),
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(id);
            }
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    let ids = self.selected_ids.iter().map(|id| (*id).into()).collect();
                    e.change(&CATALOG, Mode::Disable, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<View> {
        let is_ready = matches!(self.contents, Contents::Ready(_));
        let total = self.selected_ids.len();
        vec![
            mode_selector(e, cx),
            Button::new()
                .is_enabled(!e.busy && !matches!(self.contents, Contents::Loading))
                .on_click(cx.callback(|()| Msg::Refresh))
                .content("Volver a leer")
                .into(),
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(is_ready && !e.busy && total > 0)
                .on_click(cx.callback(|()| msg::<Self>(Action::Review)))
                .content(if total == 0 { "Revisar".to_string() } else { format!("Revisar ({total})") })
                .into(),
        ]
    }

    fn notice(&self, e: &Environment) -> Option<String> {
        let selected_ids = self.readings().iter().filter(|l| self.selected_ids.contains(l.item.id));
        match selected_ids.filter(|l| !shown_in_mode(l, e)).count() {
            0 => None,
            1 => Some("Hay 1 elemento seleccionado que solo se ve en el modo avanzado.".into()),
            n => Some(format!("Hay {n} elementos seleccionados que solo se ven en el modo avanzado.")),
        }
    }

    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match &self.contents {
            Contents::Loading => {
                return vec![keyed(
                    "loading",
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .margin(Thickness::xy(0.0, 24.0))
                        .children((ProgressRing::new().automation_name("Cargando"), "Leyendo el estado de Windows")),
                )];
            }
            Contents::Failure(reason) => {
                return failure(
                    "No se ha podido leer el estado de Windows",
                    format!("{reason} Pulsa «Volver a leer» para intentarlo de nuevo."),
                );
            }
            Contents::Ready(_) => {}
        }
        let mut list = Vec::new();
        for (status, title, note) in GROUPS {
            let group: Vec<_> =
                self.readings().iter().filter(|l| l.status == status && self.visible(l, page_view, e)).collect();
            if group.is_empty() {
                continue;
            }
            let mut header: Vec<View> = vec![
                TextBlock::new()
                    .text(format!("{title} ({})", group.len()))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .into(),
            ];
            if !note.is_empty() {
                header.push(paragraph(note).font_size(12.0).into());
            }
            list.push(keyed(title, StackPanel::new().margin(Thickness::new(0.0, 20.0, 0.0, 4.0)).children(header)));
            list.extend(group.into_iter().map(|l| self.card(l, e, cx)));
        }
        if list.is_empty() {
            let text = match (e.needle().is_empty(), e.advanced) {
                (false, false) => "Nada coincide con la búsqueda. Prueba con otra palabra o con el modo avanzado.",
                (false, true) => "Nada coincide con la búsqueda. Prueba con otra palabra.",
                (true, false) => "No hay elementos de riesgo bajo aquí. El modo avanzado muestra el resto.",
                (true, true) => "Este equipo no tiene elementos de esta categoría.",
            };
            return message(text);
        }
        list
    }

    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.reviewing {
            return None;
        }
        let mut body = vec![
            paragraph("Windows te pedirá permiso de administrador. Antes de cada cambio se guarda el estado actual y podrás deshacerlo desde Historial.").into(),
        ];
        body.extend(self.readings().iter().filter(|l| self.selected_ids.contains(l.item.id)).map(|l| {
            let after = match l.item.mechanism {
                Mechanism::Settings { .. } => "bloqueado",
                _ => "desactivado",
            };
            fact(l.item.name, format!("Ahora: {}. Después: {after}. {}", l.text.to_lowercase(), l.item.what_you_lose))
        }));
        let button = format!("Desactivar ({})", self.selected_ids.len());
        Some(dialog::<Self>("Revisar cambios", button, body, Action::Decide, cx))
    }
}
