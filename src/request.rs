//! What the pages share, and requesting changes from the elevated process.

use crate::machine;
use crate::pages::Cc;
use crate::window::Msg;
use cleaner_core::area::{Mode, ReversibleArea};
use cleaner_core::catalog;
use cleaner_core::engine::{Entry, Situation, new_operation};
use cleaner_core::ports::Failure;
use windows_reactor::InfoBarSeverity;

pub struct Notice {
    pub severity: InfoBarSeverity,
    pub title: &'static str,
    pub message: String,
}

/// Window state that pages can see and change.
#[derive(Default)]
pub struct Environment {
    pub advanced: bool,
    pub query: String,
    /// A request is in progress.
    pub busy: bool,
    pub notice: Option<Notice>,
    /// How each page reads its data.
    pub loaders: Vec<fn() -> Option<Msg>>,
}

impl Environment {
    /// What is being searched for, ignoring case. Empty if there is no search.
    pub fn needle(&self) -> String {
        self.query.trim().to_lowercase()
    }

    /// Changes those items with administrator rights and reads everything again.
    pub fn change(&mut self, area: &'static dyn ReversibleArea, mode: Mode, ids: Vec<String>, cx: &Cc) {
        let operation = new_operation();
        let refs = ids.iter().map(|id| format!("{operation}/{id}")).collect();
        let task = if mode == Mode::Remove { Task::Remove } else { Task::Disable };
        self.request(refs, task, move |_| machine::request_change(area, mode, &operation, &ids), cx);
    }

    pub fn undo(&mut self, refs: Vec<String>, cx: &Cc) {
        self.request(refs, Task::Undo, machine::request_undo, cx);
    }

    fn request(
        &mut self,
        refs: Vec<String>,
        task: Task,
        ask: impl FnOnce(&[String]) -> Result<(), Failure> + Send + 'static,
        cx: &Cc,
    ) {
        if self.busy || refs.is_empty() {
            return;
        }
        self.busy = true;
        self.notice = None;
        let loaders = self.loaders.clone();
        // The task is delivered on its own; there is no need to be able to cancel it.
        let _ = cx.spawn_background(move |_| {
            let notice = notice_for(ask(&refs), &refs, task);
            Msg::Finished(notice, loaders.iter().filter_map(|l| l()).collect())
        });
    }
}

/// Name of a history entry. What is not in the catalog stores its own.
pub fn name_of(e: &Entry) -> &str {
    match catalog::find(&e.id) {
        Some(c) => c.name,
        None if e.name.is_empty() => &e.id,
        None => &e.name,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Task {
    Disable,
    Remove,
    Undo,
}

fn notice_for(done: Result<(), Failure>, refs: &[String], task: Task) -> Notice {
    match done {
        Ok(()) => summary(&machine::history(), refs, task),
        Err(Failure::Rejected) => Notice {
            severity: InfoBarSeverity::Informational,
            title: "No se ha cambiado nada",
            message: "Hace falta aceptar el permiso de administrador para continuar.".into(),
        },
        Err(Failure::Other(m)) => Notice {
            severity: InfoBarSeverity::Error,
            title: "No se ha podido completar",
            message: format!("{m} Consulta el historial para ver qué llegó a cambiar."),
        },
    }
}

fn plural(n: usize, one: &str, several: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {several}") }
}

/// Sums up what was written to the history, which is what really happened.
fn summary(entries: &Result<Vec<Entry>, String>, refs: &[String], task: Task) -> Notice {
    let undo = task == Task::Undo;
    let entries = match entries {
        Ok(e) => e,
        Err(m) => {
            return Notice {
                severity: InfoBarSeverity::Error,
                title: "No se pudo comprobar el resultado",
                message: m.clone(),
            };
        }
    };
    let (mut succeeded_count, mut lines) = (0, Vec::new());
    for e in entries.iter().filter(|e| refs.contains(&e.reference())) {
        let succeeded = e.situation == if undo { Situation::Undone } else { Situation::Applied };
        succeeded_count += usize::from(succeeded);
        let detail = if succeeded { &e.note } else { &e.error };
        if !succeeded || !detail.is_empty() {
            lines.push(format!("{}: {detail}", name_of(e)));
        }
    }
    let failures = refs.len().saturating_sub(succeeded_count);
    let sentence = match task {
        Task::Undo => plural(succeeded_count, "elemento restaurado.", "elementos restaurados."),
        Task::Remove => plural(succeeded_count, "entrada quitada.", "entradas quitadas."),
        Task::Disable => format!(
            "{} Algunos ajustes se notan al reiniciar o volver a iniciar sesión.",
            plural(succeeded_count, "elemento desactivado.", "elementos desactivados.")
        ),
    };
    lines.insert(0, sentence);
    let (severity, title) = match (failures, undo) {
        (0, false) => (InfoBarSeverity::Success, "Cambios aplicados"),
        (0, true) => (InfoBarSeverity::Success, "Cambios deshechos"),
        _ => (InfoBarSeverity::Warning, "No se ha podido completar todo"),
    };
    Notice { severity, title, message: lines.join("\n") }
}
