//! Startup programs page: choose, review and disable or remove.

use super::{Cc, Page, PageView, Vc, dialog, fact, message, msg, paragraph};
use crate::machine::{self, STARTUP};
use crate::request::Environment;
use cleaner_core::area::Mode;
use cleaner_core::change::Root;
use cleaner_core::ports::FileState;
use cleaner_core::startup::{Location, Program};
use std::collections::HashSet;
use windows_reactor::*;

pub enum Action {
    Loaded(Vec<Program>),
    Select(String, bool),
    Review(Mode),
    Decide(ContentDialogResult),
}

#[derive(Default)]
pub struct StartupPage {
    programs: Vec<Program>,
    selected_ids: HashSet<String>,
    reviewing: Option<Mode>,
}

/// Windows or hardware entries whose effect cannot be deduced from the name.
fn notice(p: &Program) -> Option<&'static str> {
    match p.entry.name.as_str() {
        "SecurityHealth" => Some(
            "Muestra el icono de Seguridad de Windows. Tu equipo seguirá protegido, pero verás menos avisos. Mejor dejarlo.",
        ),
        "RtkAudUService" => {
            Some("Gestiona funciones de audio de Realtek, como detectar los auriculares al conectarlos. Mejor dejarlo.")
        }
        _ => None,
    }
}

impl StartupPage {
    /// Selected ones the action can be applied to.
    fn chosen(&self, action: Mode) -> Vec<&Program> {
        self.programs
            .iter()
            .filter(|p| self.selected_ids.contains(&p.entry.id))
            .filter(|p| match action {
                Mode::Disable => p.entry.active,
                Mode::Remove => p.entry.can_remove(),
            })
            .collect()
    }

    fn card(&self, p: &Program, busy: bool, cx: &Vc) -> KeyedView {
        let e = &p.entry;
        let selected = self.selected_ids.contains(&e.id);
        let status = match (selected, &p.file, e.active) {
            (true, ..) => "Seleccionado",
            (_, FileState::Missing, _) => "Ya no existe",
            (_, _, true) => "Activo",
            _ => "Desactivado",
        };
        // A disabled Microsoft Store entry supports neither action.
        let available = e.active || e.can_remove();
        let id = e.id.clone();
        let company = if p.company.is_empty() { "Empresa desconocida" } else { &p.company };
        let header = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(selected)
                    .is_enabled(available && !busy)
                    .automation_name(format!("Seleccionar {}, {status}", p.name))
                    .min_width(0.0)
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id.clone(), v == Some(true)))),
                    ),
                StackPanel::new().grid_column(1).children((
                    paragraph(&p.name),
                    paragraph(match &e.location {
                        Location::Package { .. } => "Aplicación de Microsoft Store",
                        _ => company,
                    })
                    .font_size(12.0),
                )),
                TextBlock::new().text(status).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let mut detail = Vec::new();
        if let Some(t) = notice(p) {
            detail.push(fact("Antes de cambiarlo", t));
        }
        match p.file {
            FileState::Missing => {
                detail.push(fact("Estado", "El programa que abría ya no está en el equipo. Puedes quitar la entrada."))
            }
            FileState::Unchecked => {
                detail.push(fact("Estado", "No se ha podido comprobar si el programa sigue en el equipo."))
            }
            FileState::Exists => {}
        }
        let source = match &e.location {
            Location::Registry { root: Root::User, .. } => "Registro, solo para tu usuario",
            Location::Registry { .. } => "Registro, para todos los usuarios",
            Location::Folder { root: Root::User, .. } => "Tu carpeta Inicio",
            Location::Folder { .. } => "Carpeta Inicio de todos los usuarios",
            Location::Package { .. } => "Microsoft Store. Solo se puede desactivar",
        };
        detail.extend([fact("Origen", source), fact("Entrada", &e.name), fact("Qué abre", &e.command)]);
        keyed(
            e.id.clone(),
            Expander::new()
                .automation_name(format!("{}, {status}", p.name))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(header)
                .content(StackPanel::new().spacing(12.0).children(detail)),
        )
    }
}

impl Page for StartupPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "startup",
            title: "Inicio",
            description: "Lo que se abre solo al iniciar sesión. Desactivar o quitar una entrada no desinstala el programa.",
            glyph: "\u{E7E8}",
            group: None,
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::for_current_user(|sid, s| STARTUP.programs(sid, s)).unwrap_or_default()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(programs) => {
                self.selected_ids.retain(|id| programs.iter().any(|p| p.entry.id == *id));
                self.programs = programs;
            }
            Action::Select(id, true) => {
                self.selected_ids.insert(id);
            }
            Action::Select(id, false) => {
                self.selected_ids.remove(&id);
            }
            Action::Review(mode) => self.reviewing = Some(mode),
            Action::Decide(result) => {
                let Some(mode) = self.reviewing.take() else { return };
                let ids: Vec<String> = self.chosen(mode).iter().map(|p| p.entry.id.clone()).collect();
                if result == ContentDialogResult::Primary && !e.busy && !ids.is_empty() {
                    self.selected_ids.clear();
                    e.change(&STARTUP, mode, ids, cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<View> {
        let button = |action, text: &str| {
            let n = self.chosen(action).len();
            Button::new()
                .is_enabled(!e.busy && n > 0)
                .on_click(cx.callback(move |()| msg::<Self>(Action::Review(action))))
                .content(if n == 0 { text.to_string() } else { format!("{text} ({n})") })
        };
        vec![
            button(Mode::Disable, "Desactivar").style(ButtonStyle::Accent).into(),
            button(Mode::Remove, "Quitar de la lista").into(),
        ]
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let q = e.needle();
        let matches_query = |p: &Program| {
            q.is_empty() || [&p.name, &p.company, &p.entry.name].iter().any(|t| t.to_lowercase().contains(&q))
        };
        let mut list = Vec::new();
        for (active, title) in [(true, "Activos"), (false, "Desactivados")] {
            let group: Vec<_> = self.programs.iter().filter(|p| p.entry.active == active && matches_query(p)).collect();
            if group.is_empty() {
                continue;
            }
            list.push(keyed(
                title,
                TextBlock::new()
                    .text(format!("{title} ({})", group.len()))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .margin(Thickness::new(0.0, 20.0, 0.0, 4.0)),
            ));
            list.extend(group.into_iter().map(|p| self.card(p, e.busy, cx)));
        }
        if list.is_empty() {
            let text = if q.is_empty() {
                "Ningún programa se abre al iniciar sesión."
            } else {
                "Nada coincide con la búsqueda. Prueba con otra palabra."
            };
            return message(text);
        }
        list
    }

    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        let action = self.reviewing?;
        let chosen = self.chosen(action);
        let (title, button, text) = match action {
            Mode::Disable => (
                "Desactivar en el inicio",
                "Desactivar",
                "No se abrirán solos al iniciar sesión. Podrás abrirlos tú cuando quieras.",
            ),
            Mode::Remove => (
                "Quitar del inicio",
                "Quitar",
                "Su entrada desaparecerá de esta lista y del Administrador de tareas. El programa sigue instalado, y algunos vuelven a añadirse al abrirse o actualizarse.",
            ),
        };
        let mut body: Vec<View> = vec![
            paragraph(text).into(),
            paragraph("Windows te pedirá permiso de administrador. Podrás deshacerlo desde Historial.").into(),
        ];
        body.extend(chosen.iter().map(|p| match notice(p) {
            Some(t) => fact(&p.name, t),
            None => fact(&p.name, if p.company.is_empty() { &p.entry.name } else { &p.company }),
        }));
        Some(dialog::<Self>(title, format!("{button} ({})", chosen.len()), body, Action::Decide, cx))
    }
}
