//! Cleanup pages: analyze, choose, review and delete.

use super::{CLEANUP, Cc, Page, PageView, Vc, dialog, fact, message, mode_selector, msg, paragraph};
use crate::machine::{self, WindowsCleaner};
use crate::request::{Environment, Notice};
use cleaner_core::cleanup::{self, Balance, CleanupRequest, Finding, Piece, Section, Target, readable_size};
use cleaner_core::engine::new_operation;
use cleaner_core::ports::{Cleaner as _, Failure};
use std::collections::{HashMap, HashSet};
use windows_reactor::*;

/// Rows shown when opening a category. The largest go first.
const ROWS: usize = 100;

pub enum Action {
    Analyze,
    Cancel,
    Analyzed(Vec<Finding>),
    Open(&'static str, bool),
    SelectZone(&'static str, bool),
    Select(&'static str, usize, bool),
    SelectRegenerable(Section),
    Remove(Section),
    Review(Section),
    Decide(ContentDialogResult),
    Finished(Notice, Vec<Finding>),
}

#[derive(Default)]
enum Phase {
    #[default]
    NotAnalyzed,
    Analyzing,
    Ready,
}

#[derive(Default)]
pub struct CleanupPage {
    phase: Phase,
    task: Option<ComponentTask>,
    findings: Vec<Finding>,
    /// Positions chosen inside each zone.
    selected_by_zone: HashMap<&'static str, HashSet<usize>>,
    expanded: HashSet<&'static str>,
    reviewing: Option<Section>,
}

fn count_items(n: u64) -> String {
    if n == 1 { "1 elemento".into() } else { format!("{n} elementos") }
}

fn describe_balance(b: Balance) -> String {
    let mut t = if b.bytes > 0 {
        format!("Se han liberado {} ({}).", readable_size(b.bytes), count_items(b.deleted))
    } else {
        format!("Se han borrado {}.", count_items(b.deleted))
    };
    match b.skipped {
        0 => {}
        1 => t.push_str(" Se ha dejado 1 elemento que estaba en uso o protegido."),
        n => t.push_str(&format!(" Se han dejado {n} elementos que estaban en uso o protegidos.")),
    }
    t
}

/// Deletes the user's files in this process and asks the elevated one for the system's.
fn clean(own_pieces: &[Piece], requests: &[CleanupRequest]) -> Notice {
    let mut total = Balance::default();
    let mut problem = None;
    // Permission first, so as not to ask for it by surprise after a long deletion.
    if !requests.is_empty() {
        match machine::request_cleanup(&new_operation(), requests) {
            Ok(b) => total.add_up(b),
            Err(Failure::Rejected) => {
                problem = Some(
                    "No se ha tocado lo que está en carpetas de Windows, porque no se aceptó el permiso.".to_string(),
                );
            }
            Err(Failure::Other(m)) => problem = Some(m),
        }
    }
    total.add_up(WindowsCleaner::for_this_machine().delete(own_pieces));
    let (severity, title) = match (&problem, total.skipped) {
        (Some(_), _) if total.deleted == 0 => (InfoBarSeverity::Informational, "No se ha borrado nada"),
        (Some(_), _) => (InfoBarSeverity::Warning, "Limpieza incompleta"),
        (None, 0) => (InfoBarSeverity::Success, "Limpieza terminada"),
        (None, _) if total.deleted == 0 => (InfoBarSeverity::Warning, "No se ha podido borrar nada"),
        (None, _) => (InfoBarSeverity::Success, "Limpieza terminada"),
    };
    let mut message = describe_balance(total);
    if let Some(p) = problem {
        message = format!("{p} {message}");
    }
    Notice { severity, title, message }
}

const VIEWS: [(Section, &str); 2] = [(Section::Files, "files"), (Section::Traces, "traces")];

fn section_of(page_view: &str) -> Section {
    VIEWS.iter().find(|(_, key)| *key == page_view).map_or(Section::Files, |(a, _)| *a)
}

fn analyze(cancelled: &(dyn Fn() -> bool + Sync)) -> Vec<Finding> {
    cleanup::analyze(&WindowsCleaner::for_this_machine(), cancelled)
}

impl CleanupPage {
    fn clear_findings(&mut self) {
        self.findings.clear();
        self.selected_by_zone.clear();
    }

    fn receive(&mut self, findings: Vec<Finding>) {
        self.clear_findings();
        self.findings = findings;
        self.task = None;
        self.phase = Phase::Ready;
    }

    fn select_zone(&mut self, zone: &'static str, on: bool) {
        let total = self.findings.iter().find(|h| h.zone.id == zone).map_or(0, |h| h.pieces.len());
        if on {
            self.selected_by_zone.insert(zone, (0..total).collect());
        } else {
            self.selected_by_zone.remove(zone);
        }
    }

    fn is_selected(&self, zone: &str, i: usize) -> bool {
        self.selected_by_zone.get(zone).is_some_and(|m| m.contains(&i))
    }

    /// What was chosen in a section, zone by zone.
    fn selected_pieces(&self, section: Section) -> Vec<(&Finding, Vec<&Piece>)> {
        self.findings
            .iter()
            .filter(|h| h.zone.section == section)
            .map(|h| {
                let p = h.pieces.iter().enumerate().filter(|(i, _)| self.is_selected(h.zone.id, *i)).map(|(_, p)| p);
                (h, p.collect::<Vec<_>>())
            })
            .filter(|(_, p)| !p.is_empty())
            .collect()
    }

    /// Zones shown. Whatever is chosen is always visible, even if the simple mode would hide it.
    fn visible_zones(&self, section: Section, advanced: bool, query: &str) -> Vec<&Finding> {
        let q = query.trim().to_lowercase();
        let mut v: Vec<_> = self
            .findings
            .iter()
            .filter(|h| {
                let z = h.zone;
                z.section == section
                    && (advanced || !z.advanced || self.selected_by_zone.get(z.id).is_some_and(|m| !m.is_empty()))
                    && (q.is_empty()
                        || z.name.to_lowercase().contains(&q)
                        || z.what_it_is.to_lowercase().contains(&q)
                        || h.pieces.iter().any(|p| p.name.to_lowercase().contains(&q)))
            })
            .collect();
        v.sort_by_key(|h| std::cmp::Reverse(h.bytes()));
        v
    }

    fn card(&self, h: &Finding, busy: bool, query: &str, cx: &Vc) -> KeyedView {
        let (z, id) = (h.zone, h.zone.id);
        let selected_pieces = self.selected_by_zone.get(id).map_or(0, HashSet::len);
        let mark = match selected_pieces {
            0 => Some(false),
            n if n == h.pieces.len() => Some(true),
            _ => None,
        };
        let unknown = h.pieces.iter().any(|p| p.target == Target::WholeZone);
        let measure = if unknown {
            "Tamaño desconocido".to_string()
        } else if z.section == Section::Traces {
            count_items(h.pieces.iter().map(|p| p.items).sum())
        } else {
            readable_size(h.bytes())
        };
        let header = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(mark)
                    .is_enabled(!busy)
                    .automation_name(format!("Seleccionar {}, {measure}", z.name))
                    .min_width(0.0)
                    // With a part chosen, clicking completes the selection.
                    .on_click(cx.callback(move |()| msg::<Self>(Action::SelectZone(id, mark != Some(true))))),
                StackPanel::new().grid_column(1).children((paragraph(z.name), paragraph(z.what_it_is).font_size(12.0))),
                TextBlock::new().text(&measure).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let open_view = self.expanded.contains(id);
        let mut detail = vec![keyed("consequence", fact("Qué pasa al borrarlo", z.consequence))];
        if z.system {
            detail.push(keyed("permission", fact("Permiso", "Windows te pedirá permiso de administrador.")));
        }
        // Rows are only created for what is open: there may be thousands of files.
        if open_view {
            detail.extend(self.rows(h, busy, query, cx));
        }
        keyed(
            id,
            Expander::new()
                .automation_name(format!("{}, {measure}", z.name))
                .is_expanded(open_view)
                .on_is_expanded_changed(cx.callback(move |on: bool| msg::<Self>(Action::Open(id, on))))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(header)
                .content(StackPanel::new().spacing(12.0).keyed_children(detail)),
        )
    }

    fn rows(&self, h: &Finding, busy: bool, query: &str, cx: &Vc) -> Vec<KeyedView> {
        let id = h.zone.id;
        let q = query.trim().to_lowercase();
        // The search filters the files if any matches; if only the category does, they are all shown.
        let matching: Vec<_> =
            h.pieces.iter().enumerate().filter(|(_, p)| q.is_empty() || p.name.to_lowercase().contains(&q)).collect();
        let pieces = if matching.is_empty() { h.pieces.iter().enumerate().collect() } else { matching };
        let mut rows =
            vec![keyed("title", TextBlock::new().text("Elegir uno a uno").font_weight(FontWeight::SEMI_BOLD))];
        rows.extend(pieces.iter().take(ROWS).map(|&(i, p)| {
            let measure = match (&p.target, h.zone.section) {
                (Target::WholeZone, _) => String::new(),
                (_, Section::Traces) if p.bytes == 0 => count_items(p.items),
                _ => readable_size(p.bytes),
            };
            let mut texts: Vec<View> = vec![paragraph(&p.name).into()];
            if !p.location.is_empty() {
                texts.push(paragraph(&p.location).font_size(12.0).into());
            }
            keyed(
                format!("piece-{i}"),
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        CheckBox::new()
                            .is_checked(self.is_selected(id, i))
                            .is_enabled(!busy)
                            .automation_name(format!("Seleccionar {}, {measure}", p.name))
                            .min_width(0.0)
                            .on_is_checked_changed(
                                cx.callback(move |v: Option<bool>| msg::<Self>(Action::Select(id, i, v == Some(true)))),
                            ),
                        StackPanel::new().grid_column(1).children(texts),
                        TextBlock::new().text(&measure).grid_column(2).vertical_alignment(VerticalAlignment::Center),
                    )),
            )
        }));
        if pieces.len() > ROWS {
            rows.push(keyed(
                "rest",
                paragraph(format!(
                    "Se muestran los {ROWS} más grandes de {}. Usa la búsqueda para encontrar otro.",
                    pieces.len()
                ))
                .font_size(12.0),
            ));
        }
        rows
    }
}

impl Page for CleanupPage {
    type Action = Action;

    fn page_views(&self) -> Vec<PageView> {
        let page_view = |(section, key)| {
            let (title, glyph, description) = match section {
                Section::Files => (
                    "Archivos",
                    "\u{E8B7}",
                    "Archivos que ocupan espacio y puedes borrar. Lo que borres no se puede recuperar.",
                ),
                Section::Traces => (
                    "Rastros",
                    "\u{E890}",
                    "Listas de lo que has abierto y buscado. Borrarlas protege tu privacidad, pero no libera espacio ni se puede deshacer.",
                ),
            };
            PageView { key, title, description, glyph, group: Some(&CLEANUP) }
        };
        VIEWS.map(page_view).into()
    }

    fn update(&mut self, action: Action, e: &mut Environment, cx: &Cc) {
        match action {
            Action::Analyze => {
                self.clear_findings();
                self.phase = Phase::Analyzing;
                e.notice = None;
                self.task = Some(cx.spawn_background(|info_file| {
                    msg::<Self>(Action::Analyzed(analyze(&|| info_file.is_cancelled())))
                }));
            }
            Action::Cancel => {
                if let Some(t) = self.task.take() {
                    t.cancel();
                }
                self.phase = Phase::NotAnalyzed;
            }
            Action::Analyzed(h) => self.receive(h),
            Action::Open(zone, on) => {
                if on {
                    self.expanded.insert(zone);
                } else {
                    self.expanded.remove(zone);
                }
            }
            Action::SelectZone(zone, on) => self.select_zone(zone, on),
            Action::Select(zone, i, on) => {
                let m = self.selected_by_zone.entry(zone).or_default();
                if on {
                    m.insert(i);
                } else {
                    m.remove(&i);
                }
            }
            Action::SelectRegenerable(section) => {
                let zones: Vec<_> = self
                    .findings
                    .iter()
                    .filter(|h| h.zone.section == section && h.zone.regenerates && !h.zone.advanced)
                    .map(|h| h.zone.id)
                    .collect();
                for z in zones {
                    self.select_zone(z, true);
                }
            }
            Action::Remove(section) => {
                self.selected_by_zone.retain(|z, _| cleanup::find(z).is_some_and(|z| z.section != section));
            }
            Action::Review(section) => self.reviewing = Some(section),
            Action::Decide(result) => {
                let Some(section) = self.reviewing.take() else { return };
                if result != ContentDialogResult::Primary || e.busy {
                    return;
                }
                let (mut own_pieces, mut requests) = (Vec::new(), Vec::new());
                for (h, selected_pieces) in self.selected_pieces(section) {
                    if !h.zone.system {
                        own_pieces.extend(selected_pieces.into_iter().cloned());
                        continue;
                    }
                    let whole = selected_pieces.len() == h.pieces.len()
                        || selected_pieces.iter().any(|p| p.target == Target::WholeZone);
                    let paths = selected_pieces.iter().filter_map(|p| match &p.target {
                        Target::FilePath(r) => Some(r.clone()),
                        _ => None,
                    });
                    requests.push(CleanupRequest { zone: h.zone.id.into(), paths: (!whole).then(|| paths.collect()) });
                }
                if own_pieces.is_empty() && requests.is_empty() {
                    return;
                }
                e.busy = true;
                e.notice = None;
                let _ = cx.spawn_background(move |_| {
                    let notice = clean(&own_pieces, &requests);
                    msg::<Self>(Action::Finished(notice, analyze(&|| false)))
                });
            }
            Action::Finished(notice, h) => {
                self.receive(h);
                e.busy = false;
                e.notice = Some(notice);
            }
        }
    }
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<View> {
        let section = section_of(page_view);
        let mode = mode_selector(e, cx);
        if matches!(self.phase, Phase::Analyzing) {
            return vec![
                mode,
                Button::new().on_click(cx.callback(|()| msg::<Self>(Action::Cancel))).content("Cancelar").into(),
            ];
        }
        let ready = matches!(self.phase, Phase::Ready);
        let analyze = Button::new()
            .is_enabled(!e.busy)
            .on_click(cx.callback(|()| msg::<Self>(Action::Analyze)))
            .content(if ready { "Volver a analizar" } else { "Analizar" });
        if !ready {
            return vec![mode, analyze.style(ButtonStyle::Accent).into()];
        }
        let selected_pieces = self.selected_pieces(section);
        let mut buttons = vec![mode, analyze.into()];
        if !selected_pieces.is_empty() {
            buttons.push(
                Button::new()
                    .is_enabled(!e.busy)
                    .on_click(cx.callback(move |()| msg::<Self>(Action::Remove(section))))
                    .content("Quitar selección")
                    .into(),
            );
        } else if self.visible_zones(section, e.advanced, "").iter().any(|h| h.zone.regenerates && !h.zone.advanced) {
            buttons.push(
                Button::new()
                    .is_enabled(!e.busy)
                    .on_click(cx.callback(move |()| msg::<Self>(Action::SelectRegenerable(section))))
                    .content("Seleccionar lo que se regenera")
                    .into(),
            );
        }
        let bytes: u64 = selected_pieces.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let text = if selected_pieces.is_empty() {
            "Revisar".to_string()
        } else if bytes > 0 {
            format!("Revisar ({})", readable_size(bytes))
        } else {
            format!("Revisar ({})", selected_pieces.iter().map(|(_, p)| p.len()).sum::<usize>())
        };
        buttons.push(
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(!e.busy && !selected_pieces.is_empty())
                .on_click(cx.callback(move |()| msg::<Self>(Action::Review(section))))
                .content(text)
                .into(),
        );
        buttons
    }

    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        match self.phase {
            Phase::NotAnalyzed => {
                return message("Pulsa «Analizar» para ver qué se puede borrar. El análisis no cambia nada.");
            }
            Phase::Analyzing => {
                return vec![keyed(
                    "analyzing",
                    StackPanel::new().spacing(12.0).margin(Thickness::xy(0.0, 24.0)).children((
                        paragraph("Midiendo carpetas. Puede tardar un poco si hay muchos archivos."),
                        ProgressBar::new().is_indeterminate(true).automation_name("Analizando"),
                    )),
                )];
            }
            Phase::Ready => {}
        }
        let zones = self.visible_zones(section_of(page_view), e.advanced, &e.query);
        if zones.is_empty() {
            return message(if e.needle().is_empty() {
                "No hay nada que limpiar aquí."
            } else {
                "Nada coincide con la búsqueda. Prueba con otra palabra."
            });
        }
        zones.into_iter().map(|h| self.card(h, e.busy, &e.query, cx)).collect()
    }

    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        let section = self.reviewing?;
        let selected_pieces = self.selected_pieces(section);
        let bytes: u64 = selected_pieces.iter().flat_map(|(_, p)| p).map(|p| p.bytes).sum();
        let mut body: Vec<View> = vec![
            InfoBar::new()
                .severity(InfoBarSeverity::Warning)
                .is_closable(false)
                .is_open(true)
                .title("Esto no se puede deshacer")
                .message("Lo que borres no irá a la Papelera ni al Historial.")
                .into(),
        ];
        if selected_pieces.iter().any(|(h, _)| h.zone.system) {
            body.push(paragraph("Windows te pedirá permiso de administrador para borrar en sus carpetas.").into());
        }
        body.extend(selected_pieces.iter().map(|(h, p)| {
            let weight: u64 = p.iter().map(|p| p.bytes).sum();
            let mut title = h.zone.name.to_string();
            if p.len() < h.pieces.len() {
                title.push_str(&format!(": {} de {}", p.len(), h.pieces.len()));
            }
            if p.iter().any(|p| p.target == Target::WholeZone) {
                title.push_str(" (tamaño desconocido)");
            } else if weight > 0 {
                title.push_str(&format!(" ({})", readable_size(weight)));
            }
            fact(&title, h.zone.consequence)
        }));
        let button = if bytes > 0 { format!("Borrar {}", readable_size(bytes)) } else { "Borrar".into() };
        Some(dialog::<Self>("Revisar lo que se va a borrar", button, body, Action::Decide, cx))
    }
}
