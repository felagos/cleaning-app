//! First page: what is worth looking at on this machine, and where. The other pages publish what they
//! read in [`Overview`](crate::request::Overview).

use super::cleanup::{Action as Cleanup, CleanupPage};
use super::registry::{Action as Registry, RegistryPage};
use super::{Cc, Page, PageView, category_view, msg};
use crate::request::{Counts, Environment, Files, Leftovers, Read, Starting};
use crate::ui::{
    Control, Vc, beside, button, frame, glyph, group_header, loading, paragraph, scale, small, with_count,
};
use crate::window::Msg;
use cleaner_core::catalog::Category;
use cleaner_i18n::{size, tr};
use windows_reactor::*;

#[derive(Default)]
pub struct SummaryPage;

/// The key of the text of a button and what it does.
type Press = (&'static str, fn() -> Msg);

const ANALYZE: Press = ("cleanup.analyze", || msg::<CleanupPage>(Cleanup::Analyze));
const SEARCH: Press = ("registry.search", || msg::<RegistryPage>(Registry::Search));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// There is something to do.
    Pending,
    /// Nobody has looked yet.
    Unchecked,
    Fine,
}

struct Row {
    /// View it opens.
    key: &'static str,
    title: &'static str,
    glyph: &'static str,
    text: String,
    state: State,
    /// What its button does, instead of opening the view.
    action: Option<Press>,
}

/// What stands out about a category, and whether it is worth a visit.
fn describe(c: Counts) -> (String, State) {
    match c {
        Counts { low: 1.., .. } => (tr!("summary.low", count = c.low), State::Pending),
        Counts { medium: 1.., .. } => (tr!("summary.medium", count = c.medium), State::Fine),
        Counts { read: 0, .. } => (tr!("services.none").into(), State::Fine),
        _ => (tr!("summary.nothingActive").into(), State::Fine),
    }
}

/// Only what is not better left alone asks for attention.
fn describe_startup(s: Starting) -> (String, State) {
    match s {
        Starting { active: 0, .. } => (tr!("startup.none").into(), State::Fine),
        Starting { active, better_left } if active == better_left => {
            (tr!("summary.startupFine", count = active), State::Fine)
        }
        Starting { active, .. } => (tr!("summary.startup", count = active), State::Pending),
    }
}

/// What something enabled again goes first: it is what the user already decided about.
fn with_what_came_back(back: usize, (text, state): (String, State)) -> (String, State) {
    match back {
        0 => (text, state),
        n => (format!("{} {text}", tr!("summary.back", count = n)), State::Pending),
    }
}

fn describe_files(files: &Files) -> (String, State, Option<Press>) {
    match *files {
        Files::NotAnalyzed => (tr!("summary.files").into(), State::Unchecked, Some(ANALYZE)),
        Files::Analyzing => {
            let cancel: Press = ("common.cancel", || msg::<CleanupPage>(Cleanup::Cancel));
            (tr!("cleanup.measuring").into(), State::Unchecked, Some(cancel))
        }
        Files::Ready { recommended: 0, apart: 0 } => (tr!("cleanup.none").into(), State::Fine, None),
        Files::Ready { recommended: 0, apart } => (tr!("summary.filesApart", size = size(apart)), State::Fine, None),
        Files::Ready { recommended, apart: 0 } => {
            (tr!("cleanup.total", size = size(recommended)), State::Pending, None)
        }
        Files::Ready { recommended, apart } => {
            let text = tr!("summary.filesBoth", size = size(recommended), apart = size(apart));
            (text, State::Pending, None)
        }
    }
}

fn rows(e: &Environment) -> Vec<Row> {
    let o = &e.overview;
    let mut rows: Vec<Row> = Category::ALL
        .into_iter()
        .map(|c| {
            let v = category_view(c);
            let found = match &o.categories {
                Read::Ready(all) => describe(all[c as usize]),
                _ => (tr!("services.notRead").into(), State::Pending),
            };
            let (text, state) = with_what_came_back(o.back_in(v.key), found);
            Row { key: v.key, title: v.title, glyph: v.glyph, text, state, action: None }
        })
        .collect();
    let found = match o.startup {
        Read::Ready(s) => describe_startup(s),
        _ => (tr!("startup.notRead").into(), State::Pending),
    };
    let (text, state) = with_what_came_back(o.back_in("startup"), found);
    rows.push(Row { key: "startup", title: "startup.title", glyph: "\u{E7E8}", text, state, action: None });
    let (text, state, action) = describe_files(&o.files);
    rows.push(Row { key: "files", title: "files.title", glyph: "\u{E8B7}", text, state, action });
    // The same analysis finds them, but whether to delete them is up to each user.
    let (text, state) = match o.files {
        Files::Ready { .. } if o.traces == 0 => (tr!("cleanup.none").to_string(), State::Fine),
        Files::Ready { .. } => (with_count(tr!("traces.found"), o.traces), State::Fine),
        _ => (tr!("summary.traces").into(), State::Unchecked),
    };
    rows.push(Row { key: "traces", title: "traces.title", glyph: "\u{E890}", text, state, action: None });
    // It takes a second, but it is never urgent.
    let (text, state, action): (String, State, Option<Press>) = match o.leftovers {
        Leftovers::NotSearched => (tr!("summary.registry").into(), State::Unchecked, Some(SEARCH)),
        Leftovers::Searching => (tr!("registry.searching").into(), State::Unchecked, None),
        Leftovers::Found(0) => (tr!("registry.none").into(), State::Fine, None),
        Leftovers::Found(n) => (tr!("registry.found", count = n), State::Fine, None),
    };
    rows.push(Row { key: "registry", title: "registry.title", glyph: "\u{E74C}", text, state, action });
    let (text, state) = match o.programs {
        Read::Waiting => (tr!("programs.loading").into(), State::Fine),
        Read::Failed => (tr!("programs.notRead").into(), State::Pending),
        Read::Ready(n) => (tr!("summary.programs", count = n), State::Fine),
    };
    rows.push(Row { key: "programs", title: "programs.title", glyph: "\u{E71D}", text, state, action: None });
    let changes = o.undoable.len();
    rows.push(Row {
        key: "history",
        title: "history.title",
        glyph: "\u{E81C}",
        text: if changes > 0 { tr!("summary.changes", count = changes) } else { tr!("summary.noChanges").into() },
        state: State::Fine,
        action: None,
    });
    rows
}

/// What a row says. `compact` puts everything on one line, if it fits.
fn texts(row: &Row, compact: bool, e: &Environment) -> Grid {
    let title = tr!(row.title);
    let texts: View = if compact && !e.layout().stacked() {
        Grid::new()
            // The explanations line up.
            .columns([GridLength::Pixel(150.0 * scale()), GridLength::STAR])
            .column_spacing(12.0)
            .children((
                paragraph(title).vertical_alignment(VerticalAlignment::Center),
                small(&row.text).grid_column(1).vertical_alignment(VerticalAlignment::Center),
            ))
            .into()
    } else {
        StackPanel::new().children((paragraph(title), small(&row.text))).into()
    };
    Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(16.0).children((
        glyph(row.glyph).vertical_alignment(VerticalAlignment::Center),
        Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(texts),
    ))
}

/// A row that opens its view, wherever it is pressed. One with something else to do only has a button for it.
fn line(row: &Row, compact: bool, e: &Environment, cx: &Vc) -> View {
    let title = tr!(row.title);
    let padding = Thickness::xy(16.0, if compact { 8.0 } else { 12.0 });
    let text = texts(row, compact, e);
    if let Some((label, action)) = row.action {
        let label = tr!(label);
        let button = Button::new()
            .is_enabled(!e.busy)
            .on_click(cx.callback(move |()| action()))
            .automation_name(format!("{label}, {title}"))
            .content(paragraph(label));
        let line = beside(text, Some(button.into()), e.layout().stacked());
        return if compact { Border::new().padding(padding).content(line).into() } else { frame(line).into() };
    }
    let arrow = glyph("\u{E76C}").font_size(12.0 * scale());
    let key = row.key;
    Button::new()
        .style(if compact { ButtonStyle::Subtle } else { ButtonStyle::Default })
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .padding(padding)
        .automation_name(format!("{title}. {}", row.text))
        .on_click(cx.callback(move |()| Msg::Navigate(Some(key.into()))))
        .content(beside(text, Some(arrow.into()), false))
        .into()
}

/// What is not urgent takes up a single card.
fn together(rows: &[&Row], e: &Environment, cx: &Vc) -> View {
    let lines = rows.iter().enumerate().map(|(i, r)| {
        let line = Border::new().content(line(r, true, e, cx));
        if i > 0 {
            let above = Thickness::new(0.0, 1.0, 0.0, 0.0);
            return keyed(r.key, line.border_brush(ThemeBrush::CardStroke).border_thickness(above));
        }
        keyed(r.key, line)
    });
    let lines: Vec<KeyedView> = lines.collect();
    frame(StackPanel::new().keyed_children(lines)).padding(0.0).into()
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

    /// Looks at everything that has not been looked at. It changes nothing.
    fn buttons(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        let files = matches!(e.overview.files, Files::NotAnalyzed);
        let registry = matches!(e.overview.leftovers, Leftovers::NotSearched);
        if !files || !registry || !e.overview.is_read() {
            return Vec::new();
        }
        let all = cx.callback(|()| Msg::Several(vec![ANALYZE.1(), SEARCH.1()]));
        vec![button(tr!("summary.analyzeAll"), !e.busy, ButtonStyle::Accent, all)]
    }

    fn list(&self, _: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        if !e.overview.is_read() {
            return loading(tr!("services.loading"));
        }
        let rows = rows(e);
        let mut list = Vec::new();
        for (state, key) in [
            (State::Pending, "summary.pending"),
            (State::Unchecked, "summary.unchecked"),
            (State::Fine, "summary.rest"),
        ] {
            let (group, _): (Vec<_>, Vec<_>) = rows.iter().partition(|r| r.state == state);
            if group.is_empty() {
                continue;
            }
            list.push(keyed(key, group_header(tr!(key), "")));
            if state == State::Pending {
                list.extend(group.into_iter().map(|r| keyed(r.key, line(r, false, e, cx))));
            } else {
                list.push(keyed(format!("{key}-all"), together(&group, e, cx)));
            }
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_active_with_low_risk_asks_for_attention() {
        let pending = |low, medium, read| describe(Counts { low, medium, read }).1 == State::Pending;
        assert!(pending(2, 0, 5) && pending(1, 3, 5));
        assert!(!pending(0, 3, 5) && !pending(0, 0, 5) && !pending(0, 0, 0));
    }

    #[test]
    fn what_is_better_left_alone_does_not_ask_for_attention() {
        let state = |active, better_left| describe_startup(Starting { active, better_left }).1;
        assert_eq!((state(0, 0), state(2, 2), state(3, 2)), (State::Fine, State::Fine, State::Pending));
        let state = |recommended, apart| describe_files(&Files::Ready { recommended, apart }).1;
        assert_eq!((state(0, 9), state(1, 9)), (State::Fine, State::Pending));
    }

    #[test]
    fn what_came_back_always_asks_for_attention() {
        let (text, state) = with_what_came_back(1, ("rest".into(), State::Fine));
        assert!(state == State::Pending && text.ends_with(" rest"));
        assert_eq!(with_what_came_back(0, ("rest".into(), State::Fine)).1, State::Fine);
    }
}
