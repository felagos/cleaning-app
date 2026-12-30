//! First page: what is worth looking at on this machine, and where. The other pages publish what they
//! read in [`Overview`](crate::request::Overview).

use super::cleanup::{Action as Cleanup, CleanupPage};
use super::registry::{Action as Registry, RegistryPage};
use super::{Cc, Page, PageView, category_view, msg};
use crate::request::{Counts, Environment, Files, Leftovers};
use crate::ui::{Control, Vc, beside, frame, glyph, group_title, loading, message, paragraph, scale, small};
use crate::window::Msg;
use cleaner_core::catalog::Category;
use cleaner_i18n::{size, tr};
use windows_reactor::*;

#[derive(Default)]
pub struct SummaryPage;

/// The key of the text of a button and what it does.
type Press = (&'static str, fn() -> Msg);

struct Row {
    /// View it opens.
    key: &'static str,
    title: &'static str,
    glyph: &'static str,
    text: String,
    /// There is something to do.
    pending: bool,
    /// What its button does, instead of opening the view.
    action: Option<Press>,
}

/// What stands out about a category, and whether it is worth a visit.
fn describe(c: Counts) -> (String, bool) {
    match c {
        Counts { low: 1.., .. } => (tr!("summary.low", count = c.low), true),
        Counts { medium: 1.., .. } => (tr!("summary.medium", count = c.medium), false),
        Counts { read: 0, .. } => (tr!("services.none").into(), false),
        _ => (tr!("summary.nothingActive").into(), false),
    }
}

fn rows(e: &Environment) -> Vec<Row> {
    let o = &e.overview;
    let mut rows: Vec<Row> = Category::ALL
        .into_iter()
        .map(|c| {
            let v = category_view(c);
            let (text, pending) = match o.categories {
                Some(all) => describe(all[c as usize]),
                None => (tr!("services.notRead").into(), true),
            };
            Row { key: v.key, title: v.title, glyph: v.glyph, text, pending, action: None }
        })
        .collect();
    rows.push(Row {
        key: "startup",
        title: "startup.title",
        glyph: "\u{E7E8}",
        text: if o.startup > 0 { tr!("summary.startup", count = o.startup) } else { tr!("startup.none").into() },
        pending: o.startup > 0,
        action: None,
    });
    let bytes = if let Files::Ready(bytes) = o.files { bytes } else { 0 };
    let (text, action): (String, Option<Press>) = match o.files {
        Files::NotAnalyzed => {
            (tr!("summary.files").into(), Some(("cleanup.analyze", || msg::<CleanupPage>(Cleanup::Analyze))))
        }
        Files::Analyzing => {
            (tr!("cleanup.measuring").into(), Some(("common.cancel", || msg::<CleanupPage>(Cleanup::Cancel))))
        }
        Files::Ready(_) if bytes == 0 => (tr!("cleanup.none").into(), None),
        Files::Ready(_) => (tr!("cleanup.total", size = size(bytes)), None),
    };
    let pending = bytes > 0 || !matches!(o.files, Files::Ready(_));
    rows.push(Row { key: "files", title: "files.title", glyph: "\u{E8B7}", text, pending, action });
    // It takes a second, but it is never urgent.
    let (text, action): (String, Option<Press>) = match o.leftovers {
        Leftovers::NotSearched => {
            (tr!("registry.start").into(), Some(("registry.search", || msg::<RegistryPage>(Registry::Search))))
        }
        Leftovers::Searching => (tr!("registry.searching").into(), None),
        Leftovers::Found(0) => (tr!("registry.none").into(), None),
        Leftovers::Found(n) => (tr!("registry.found", count = n), None),
    };
    rows.push(Row { key: "registry", title: "registry.title", glyph: "\u{E74C}", text, pending: false, action });
    let changes = o.undoable.len();
    rows.push(Row {
        key: "history",
        title: "history.title",
        glyph: "\u{E81C}",
        text: if changes > 0 { tr!("summary.changes", count = changes) } else { tr!("history.none").into() },
        pending: false,
        action: None,
    });
    rows
}

/// `compact` puts everything on one line, if it fits.
fn line(row: Row, compact: bool, e: &Environment, cx: &Vc) -> View {
    let title = tr!(row.title);
    let stacked = e.layout().stacked();
    let texts: View = if compact && !stacked {
        Grid::new()
            // The explanations line up.
            .columns([GridLength::Pixel(150.0 * scale()), GridLength::STAR])
            .column_spacing(12.0)
            .children((
                paragraph(title).vertical_alignment(VerticalAlignment::Center),
                small(row.text).grid_column(1).vertical_alignment(VerticalAlignment::Center),
            ))
            .into()
    } else {
        StackPanel::new().children((paragraph(title), small(row.text))).into()
    };
    let text = Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(16.0).children((
        glyph(row.glyph).vertical_alignment(VerticalAlignment::Center),
        Border::new().grid_column(1).content(texts),
    ));
    let button = match row.action {
        Some((text, action)) => {
            let text = tr!(text);
            Button::new()
                .is_enabled(!e.busy)
                .on_click(cx.callback(move |()| action()))
                .automation_name(format!("{text}, {title}"))
                .content(text)
        }
        None => {
            let key = row.key;
            Button::new()
                .on_click(cx.callback(move |()| Msg::Navigate(Some(key.into()))))
                .automation_name(tr!("summary.openItem", name = title))
                .content(tr!("summary.open"))
        }
    };
    beside(text, Some(button.into()), stacked)
}

/// What is not urgent takes up a single card.
fn together(rows: Vec<Row>, e: &Environment, cx: &Vc) -> View {
    let lines = rows.into_iter().enumerate().map(|(i, r)| {
        let line = Border::new().padding(Thickness::xy(16.0, 6.0)).content(line(r, true, e, cx));
        if i == 0 {
            return line.into();
        }
        line.border_brush(ThemeBrush::CardStroke).border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0)).into()
    });
    let lines: Vec<View> = lines.collect();
    frame(StackPanel::new().children(lines)).padding(Thickness::xy(0.0, 4.0)).into()
}

impl Page for SummaryPage {
    type Action = ();

    fn page_views(&self) -> Vec<PageView> {
        vec![PageView {
            key: "summary",
            title: "summary.title",
            description: "summary.description",
            glyph: "\u{E80F}",
            ..Default::default()
        }]
    }

    fn update(&mut self, (): (), _: &mut Environment, _: &Cc) {}

    fn buttons(&self, _: &str, _: &Environment, _: &Vc) -> Vec<Control> {
        Vec::new()
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        if !e.overview.read {
            return loading(tr!("services.loading"));
        }
        let q = e.needle();
        let (pending, rest): (Vec<_>, Vec<_>) = rows(e)
            .into_iter()
            .filter(|r| q.is_empty() || tr!(r.title).to_lowercase().contains(&q))
            .partition(|r| r.pending);
        let mut list = Vec::new();
        let title = |key| keyed(key, group_title(tr!(key)).margin(Thickness::new(0.0, 20.0, 0.0, 4.0)));
        if !pending.is_empty() {
            list.push(title("summary.pending"));
            list.extend(pending.into_iter().map(|r| keyed(r.key, frame(line(r, false, e, cx)))));
        }
        if !rest.is_empty() {
            list.push(title("summary.rest"));
            list.push(keyed("rest", together(rest, e, cx)));
        }
        if list.is_empty() { message(tr!("common.noMatch")) } else { list }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_active_with_low_risk_asks_for_attention() {
        let pending = |low, medium, read| describe(Counts { low, medium, read }).1;
        assert!(pending(2, 0, 5) && pending(1, 3, 5));
        assert!(!pending(0, 3, 5) && !pending(0, 0, 5) && !pending(0, 0, 0));
    }
}
