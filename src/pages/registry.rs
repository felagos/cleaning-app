//! Registry cleanup page: search, choose, review and remove.

use super::{CLEANUP, Cc, Page, PageView, Vc, dialog, fact, message, mode_selector, msg, paragraph};
use crate::machine::{self, REGISTRY};
use crate::request::Environment;
use cleaner_core::area::Mode;
use cleaner_core::registry::{Leftover, LeftoverKind};
use std::collections::HashSet;
use windows_reactor::*;

pub enum Action {
    Search,
    Found(Vec<Leftover>),
    Select(String, bool),
    SelectSection(LeftoverKind, bool),
    Review,
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct RegistryPage {
    /// `None` until the first search.
    leftovers: Option<Vec<Leftover>>,
    searching: bool,
    selected_ids: HashSet<String>,
    reviewing: bool,
}

fn search() -> Action {
    Action::Found(machine::for_current_user(|sid, s| REGISTRY.search(sid, s)).unwrap_or_default())
}

impl RegistryPage {
    fn begin(&mut self, cx: &Cc) {
        self.searching = true;
        let _ = cx.spawn_background(|_| msg::<Self>(search()));
    }

    fn every_leftover(&self) -> &[Leftover] {
        self.leftovers.as_deref().unwrap_or_default()
    }

    fn chosen(&self) -> Vec<&Leftover> {
        self.every_leftover().iter().filter(|r| self.selected_ids.contains(&r.id)).collect()
    }

    fn select_section(&mut self, kind: LeftoverKind, on: bool) {
        let ids: Vec<_> = self.every_leftover().iter().filter(|r| r.kind == kind).map(|r| r.id.clone()).collect();
        for id in ids {
            if on {
                self.selected_ids.insert(id);
            } else {
                self.selected_ids.remove(&id);
            }
        }
    }

    fn card(&self, s: LeftoverKind, group: &[&Leftover], busy: bool, cx: &Vc) -> KeyedView {
        let total = self.every_leftover().iter().filter(|r| r.kind == s).count();
        let chosen = self.chosen().iter().filter(|r| r.kind == s).count();
        let mark = match chosen {
            0 => Some(false),
            n if n == total => Some(true),
            _ => None,
        };
        let account = if total == 1 { "1 entrada".to_string() } else { format!("{total} entradas") };
        let header = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(mark)
                    .is_enabled(!busy)
                    .automation_name(format!("Seleccionar {}, {account}", s.title()))
                    .min_width(0.0)
                    .on_click(cx.callback(move |()| msg::<Self>(Action::SelectSection(s, mark != Some(true))))),
                StackPanel::new()
                    .grid_column(1)
                    .children((paragraph(s.title()), paragraph(s.what_it_is()).font_size(12.0))),
                TextBlock::new().text(&account).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let rows =
            group.iter().map(|r| {
                let id = r.id.clone();
                keyed(
                    r.id.clone(),
                    Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(12.0).children((
                        CheckBox::new()
                            .is_checked(self.selected_ids.contains(&r.id))
                            .is_enabled(!busy)
                            .automation_name(format!("Seleccionar {}", r.name))
                            .min_width(0.0)
                            .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                                msg::<Self>(Action::Select(id.clone(), v == Some(true)))
                            })),
                        StackPanel::new().grid_column(1).children((
                            paragraph(&r.name),
                            paragraph(format!("Falta: {}", r.missing)).font_size(12.0),
                            paragraph(format!("Está en: {}", r.location())).font_size(12.0),
                        )),
                    )),
                )
            });
        keyed(
            s.title(),
            Expander::new()
                .automation_name(format!("{}, {account}", s.title()))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(header)
                .content(StackPanel::new().spacing(12.0).keyed_children(rows)),
        )
    }
}

impl Page for RegistryPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "registry",
            title: "Registro",
            description: "Entradas que apuntan a archivos que ya no existen. Quitarlas pone orden, pero no libera espacio apreciable ni acelera el equipo.",
            glyph: "\u{E74C}",
            group: Some(&CLEANUP),
        }]
    }

    /// What was just removed or recovered changes the list, if there was one.
    fn after_change(&mut self, cx: &Cc) {
        if self.leftovers.is_some() {
            self.begin(cx);
        }
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Search => {
                e.notice = None;
                self.begin(cx);
            }
            Action::Found(leftovers) => {
                self.selected_ids.retain(|id| leftovers.iter().any(|r| r.id == *id));
                self.leftovers = Some(leftovers);
                self.searching = false;
            }
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(&id);
            }
            Action::SelectSection(s, on) => self.select_section(s, on),
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    let ids = self.chosen().iter().map(|r| r.id.clone()).collect();
                    e.change(&REGISTRY, Mode::Remove, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<View> {
        let mode = mode_selector(e, cx);
        if !e.advanced {
            return vec![mode];
        }
        let unused_drive = !e.busy && !self.searching;
        let search = Button::new().is_enabled(unused_drive).on_click(cx.callback(|()| msg::<Self>(Action::Search)));
        if self.leftovers.is_none() {
            return vec![mode, search.style(ButtonStyle::Accent).content("Buscar").into()];
        }
        let n = self.chosen().len();
        vec![
            mode,
            search.content("Volver a buscar").into(),
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(unused_drive && n > 0)
                .on_click(cx.callback(|()| msg::<Self>(Action::Review)))
                .content(if n == 0 { "Revisar".to_string() } else { format!("Revisar ({n})") })
                .into(),
        ]
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        if !e.advanced {
            return message(
                "Esta sección es para usuarios que conocen el registro. Elige «Modo avanzado» para usarla.",
            );
        }
        if self.searching {
            return vec![keyed(
                "searching",
                ProgressBar::new().is_indeterminate(true).automation_name("Buscando").margin(Thickness::xy(0.0, 24.0)),
            )];
        }
        let Some(leftovers) = &self.leftovers else {
            return message(
                "Pulsa «Buscar» para comprobar el registro y los accesos directos. La búsqueda no cambia nada.",
            );
        };
        if leftovers.is_empty() {
            return message("No se ha encontrado ninguna entrada rota.");
        }
        let q = e.needle();
        let mut list = Vec::new();
        for s in LeftoverKind::ALL {
            let group: Vec<_> = leftovers
                .iter()
                .filter(|r| r.kind == s)
                .filter(|r| q.is_empty() || r.name.to_lowercase().contains(&q) || r.missing.to_lowercase().contains(&q))
                .collect();
            if !group.is_empty() {
                list.push(self.card(s, &group, e.busy, cx));
            }
        }
        if list.is_empty() {
            return message("Nada coincide con la búsqueda. Prueba con otra palabra.");
        }
        list
    }

    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.reviewing {
            return None;
        }
        let chosen = self.chosen();
        let mut body: Vec<View> = vec![
            paragraph("Windows te pedirá permiso de administrador. Antes de quitar cada entrada se guarda una copia y podrás recuperarla desde Historial.").into(),
        ];
        body.extend(chosen.iter().map(|r| fact(&r.name, format!("{}. Falta: {}", r.kind.title(), r.missing))));
        let button = format!("Quitar ({})", chosen.len());
        Some(dialog::<Self>("Quitar entradas rotas", button, body, Action::Decide, cx))
    }
}
