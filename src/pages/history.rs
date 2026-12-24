//! History page: see what was changed and undo it.

use super::{Cc, Page, PageView, Vc, dialog, fact, failure, message, msg, paragraph};
use crate::machine::{self, local_date};
use crate::request::{Environment, name_of};
use cleaner_core::engine::{Entry, Situation};
use windows_reactor::*;

pub enum Action {
    Loaded(Result<Vec<Entry>, String>),
    Undo(Vec<String>),
    /// Review "undo all".
    Review,
    Decide(ContentDialogResult),
}

pub struct HistoryPage {
    entries: Result<Vec<Entry>, String>,
    reviewing: bool,
}

impl Default for HistoryPage {
    fn default() -> Self {
        Self { entries: Ok(Vec::new()), reviewing: false }
    }
}

impl HistoryPage {
    fn undoable(&self) -> Vec<&Entry> {
        self.entries.iter().flatten().filter(|e| e.can_undo()).collect()
    }

    fn references(&self) -> Vec<String> {
        self.undoable().into_iter().map(Entry::reference).collect()
    }
}

impl Page for HistoryPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "history",
            title: "Historial",
            description: "Lo que has desactivado o quitado con esta aplicación. Deshacer deja cada elemento como estaba antes.",
            glyph: "\u{E81C}",
            group: None,
        }]
    }

    fn load() -> Option<Action> {
        Some(Action::Loaded(machine::history()))
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Loaded(entries) => self.entries = entries,
            Action::Undo(refs) => e.undo(refs, cx),
            Action::Review => self.reviewing = true,
            Action::Decide(result) => {
                self.reviewing = false;
                if result == ContentDialogResult::Primary {
                    e.undo(self.references(), cx);
                }
            }
        }
    }

    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<View> {
        let n = self.undoable().len();
        vec![
            Button::new()
                .is_enabled(!e.busy && n > 0)
                .on_click(cx.callback(|()| msg::<Self>(Action::Review)))
                .content(if n == 0 { "Deshacer todo".to_string() } else { format!("Deshacer todo ({n})") })
                .into(),
        ]
    }

    fn list(&self, _: &str, environment: &Environment, cx: &Vc) -> Vec<KeyedView> {
        let entries = match &self.entries {
            Ok(e) if e.is_empty() => {
                return message("Todavía no has desactivado nada. Cuando lo hagas, podrás deshacerlo desde aquí.");
            }
            Ok(e) => e,
            Err(m) => return failure("No se ha podido leer el historial", m),
        };
        entries
            .iter()
            .map(|e| {
                let situation = match e.situation {
                    Situation::Applied if e.removed => machine::area_of(&e.id).map_or("Quitado", |a| a.removed_label()),
                    Situation::Applied => "Desactivado",
                    Situation::Pending => "Sin confirmar: deshazlo para dejarlo como estaba",
                    Situation::Undone => "Deshecho",
                    Situation::Failed => "No se pudo cambiar y se dejó como estaba",
                };
                let name = name_of(e);
                let mut texts: Vec<View> = vec![
                    paragraph(name).into(),
                    paragraph(format!("{situation}. {}", local_date(e.date))).font_size(12.0).into(),
                ];
                texts.extend(
                    [&e.note, &e.error]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .map(|t| paragraph(t).font_size(12.0).into()),
                );
                let reference = e.reference();
                let mut children_of: Vec<View> =
                    vec![StackPanel::new().vertical_alignment(VerticalAlignment::Center).children(texts).into()];
                if e.can_undo() {
                    let r = reference.clone();
                    children_of.push(
                        Button::new()
                            .grid_column(1)
                            .is_enabled(!environment.busy)
                            .automation_name(format!("Deshacer {name}"))
                            .on_click(cx.callback(move |()| msg::<Self>(Action::Undo(vec![r.clone()]))))
                            .content("Deshacer")
                            .into(),
                    );
                }
                keyed(
                    reference,
                    Border::new()
                        .background(ThemeBrush::CardBackground)
                        .border_brush(ThemeBrush::CardStroke)
                        .border_thickness(1.0)
                        .corner_radius(4.0)
                        .padding(Thickness::xy(16.0, 12.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(12.0)
                                .children(children_of),
                        ),
                )
            })
            .collect()
    }

    /// List of what "undo all" will revert, so as not to do it blindly.
    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.reviewing {
            return None;
        }
        let entries = self.undoable();
        let mut body: Vec<View> =
            vec![paragraph("Todo esto volverá a estar como antes. Windows te pedirá permiso de administrador.").into()];
        body.extend(entries.iter().map(|e| {
            let done = if e.removed { "Quitado" } else { "Desactivado" };
            fact(name_of(e), format!("{done} el {}", local_date(e.date)))
        }));
        Some(dialog::<Self>("Deshacer todo", format!("Deshacer ({})", entries.len()), body, Action::Decide, cx))
    }
}
