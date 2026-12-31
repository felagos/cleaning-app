//! Pieces shared by the pages. All the text goes through here, so that it grows as each user chose.

use crate::request::{Environment, Work};
use crate::window::{MainWindow, Msg};
use cleaner_i18n::tr;
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use windows_reactor::*;

pub type Vc = ViewContext<MainWindow>;

static TEXT_SIZE: AtomicU32 = AtomicU32::new(100);

/// Text size of what is drawn from now on, in percent.
pub fn set_text_size(percent: u32) {
    TEXT_SIZE.store(percent, Ordering::Relaxed);
}

/// The colors of the screen, for the few that WinUI does not offer by name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Light,
    Dark,
    /// A contrast theme of Windows: only its own colors may be used.
    Contrast,
}

static LOOK: AtomicU8 = AtomicU8::new(Look::Contrast as u8);

pub fn set_look(look: Look) {
    LOOK.store(look as u8, Ordering::Relaxed);
}

/// One of the two colors, which are those of WinUI for the same use.
fn by_look(light: Color, dark: Color) -> Brush {
    match LOOK.load(Ordering::Relaxed) {
        l if l == Look::Light as u8 => light.into(),
        l if l == Look::Dark as u8 => dark.into(),
        _ => ThemeBrush::PrimaryText.into(),
    }
}

fn success_color() -> Brush {
    by_look(Color::argb(255, 0x0f, 0x7b, 0x0f), Color::argb(255, 0x6c, 0xcb, 0x5f))
}

fn caution_color() -> Brush {
    by_look(Color::argb(255, 0x9d, 0x5d, 0x00), Color::argb(255, 0xfc, 0xe1, 0x00))
}

/// How much bigger the text is than normal.
pub fn scale() -> f64 {
    f64::from(TEXT_SIZE.load(Ordering::Relaxed)) / 100.0
}

// ---- Text ----------------------------------------------------------------------------------

thread_local! {
    /// What is being created will be enlarged as a whole, so its text must not grow by itself.
    static WHOLE: Cell<bool> = const { Cell::new(false) };
}

fn text_scale() -> f64 {
    if WHOLE.get() { 1.0 } else { scale() }
}

/// Creates something that is enlarged with its boxes and arrows, whose size WinUI does not let us
/// change. `width` is the room it fills once enlarged; without it, it takes what it needs. The text
/// of its controls must be a `TextBlock` from here.
pub fn enlarged(width: Option<f64>, create: impl FnOnce() -> View) -> View {
    if scale() == 1.0 {
        return create();
    }
    WHOLE.set(true);
    let view = create();
    WHOLE.set(false);
    match width {
        Some(w) => Viewbox::new()
            .horizontal_alignment(HorizontalAlignment::Left)
            .content(Border::new().width((w / scale()).max(1.0)).content(view))
            .into(),
        None => {
            // Only the height is known, and it is the one of the controls of a line.
            const LINE: f64 = 32.0;
            Viewbox::new()
                .horizontal_alignment(HorizontalAlignment::Left)
                .height(LINE * scale())
                .content(Border::new().height(LINE).content(view))
                .into()
        }
    }
}

fn sized(text: impl AsRef<str>, size: f64) -> TextBlock {
    TextBlock::new().text(text).font_size(size * text_scale()).text_wrapping(TextWrapping::Wrap)
}

pub fn paragraph(text: impl AsRef<str>) -> TextBlock {
    sized(text, 14.0)
}

/// Explanations and secondary data. Softer than the names, except with a contrast theme.
pub fn small(text: impl AsRef<str>) -> TextBlock {
    let soft = LOOK.load(Ordering::Relaxed) != Look::Contrast as u8;
    sized(text, 12.0).opacity(if soft { 0.8 } else { 1.0 })
}

/// Title of the open page.
pub fn page_title(text: &str) -> TextBlock {
    sized(text, 28.0).font_weight(FontWeight::SEMI_BOLD).automation_heading_level(AutomationHeadingLevel::Level1)
}

/// Title of a review dialog.
pub fn dialog_title(text: &str) -> TextBlock {
    sized(text, 20.0).font_weight(FontWeight::SEMI_BOLD).automation_heading_level(AutomationHeadingLevel::Level1)
}

/// Title of a group of cards.
fn group_title(text: impl AsRef<str>) -> TextBlock {
    paragraph(text).font_weight(FontWeight::SEMI_BOLD).automation_heading_level(AutomationHeadingLevel::Level2)
}

/// Goes before the cards of a group, with an explanation if the title is not enough.
pub fn group_header(title: impl AsRef<str>, note: &str) -> StackPanel {
    let mut texts: Vec<View> = vec![group_title(title).into()];
    if !note.is_empty() {
        texts.push(small(note).into());
    }
    StackPanel::new().margin(Thickness::new(0.0, 20.0, 0.0, 4.0)).children(texts)
}

/// Header of a group that can be folded.
pub fn folding_header(title: &str, note: &str, open: bool, on_click: Callback<()>) -> StackPanel {
    let arrow = glyph(if open { "\u{E70D}" } else { "\u{E76C}" }).font_size(12.0 * text_scale());
    let row = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((arrow.vertical_alignment(VerticalAlignment::Center), group_title(title)));
    let name = if open { tr!("common.fold", name = title) } else { tr!("common.unfold", name = title) };
    let button = Button::new()
        .style(ButtonStyle::Subtle)
        .automation_name(name)
        .padding(Thickness::xy(4.0, 4.0))
        .on_click(on_click)
        .content(row);
    let mut parts: Vec<View> = vec![button.into()];
    if open && !note.is_empty() {
        parts.push(small(note).into());
    }
    StackPanel::new().margin(Thickness::new(0.0, 16.0, 0.0, 4.0)).children(parts)
}

/// What the whole list is about, when the title of the page does not say it.
pub fn list_title(text: impl AsRef<str>) -> TextBlock {
    sized(text, 20.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .automation_heading_level(AutomationHeadingLevel::Level2)
        .margin(Thickness::new(0.0, 16.0, 0.0, 0.0))
}

pub fn fact(title: &str, text: impl AsRef<str>) -> View {
    StackPanel::new()
        .children((
            paragraph(title).font_weight(FontWeight::SEMI_BOLD),
            paragraph(text).is_text_selection_enabled(true),
        ))
        .into()
}

pub fn glyph(code: &str) -> TextBlock {
    TextBlock::new().text(code).font_family("Segoe Fluent Icons").font_size(16.0 * text_scale())
}

// ---- Layout --------------------------------------------------------------------------------

/// How the window is arranged. With larger text, it behaves as if it were narrower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The menu floats over the page and hides when it is closed. Otherwise it stays next to it.
    pub floating: bool,
    pub menu_open: bool,
    pub menu_width: f64,
    /// Margin at both sides of the page.
    pub margin: f64,
    /// Room for the page, without its margins.
    pub content: f64,
}

/// As in Windows Settings: wider, the status of an item would be too far from its name.
const WIDEST: f64 = 1000.0;

impl Layout {
    /// `asked` is whether the user wants the menu open. Until they say so, it depends on the room.
    pub fn new(width: f64, asked: Option<bool>) -> Self {
        // Width where WinUI hides the menu.
        const COMPACT: f64 = 641.0;
        // The least that is left for the page with the menu open.
        const PAGE: f64 = 300.0;
        let folded_menu = 48.0 * scale();
        let menu_width = (280.0 * scale()).min(width - 40.0);
        let room = width / scale();
        // With larger text the icons of the menu still fit, as long as the page has room.
        let floating = width < COMPACT || room < 480.0;
        let menu_open = asked.unwrap_or(width - menu_width - 2.0 * 56.0 >= PAGE * scale());
        let (margin, taken) = match (floating, menu_open) {
            (true, _) => (16.0, 0.0),
            (false, true) => (56.0, menu_width),
            (false, false) => (56.0, folded_menu),
        };
        Self { floating, menu_open, menu_width, margin, content: (width - taken - 2.0 * margin).min(WIDEST * scale()) }
    }

    /// There is more room than the page uses.
    pub fn widest(&self) -> bool {
        self.content >= WIDEST * scale()
    }

    /// There is no room for a status or a control next to its text: it goes below.
    pub fn stacked(&self) -> bool {
        self.content < 420.0 * scale()
    }
}

/// How many pieces fit in each row.
fn rows(widths: &[f64], room: f64) -> Vec<usize> {
    let (mut rows, mut used) = (Vec::new(), 0.0);
    for w in widths {
        match rows.last_mut() {
            Some(n) if used + SPACING + w <= room => {
                *n += 1;
                used += SPACING + w;
            }
            _ => {
                rows.push(1);
                used = *w;
            }
        }
    }
    rows
}

const SPACING: f64 = 8.0;

/// That of a text box, for what goes next to one.
fn row_height() -> f64 {
    (13.0 + 19.0 * scale()).ceil()
}

/// A control and, roughly, how much room it takes.
pub struct Control {
    view: View,
    width: f64,
    /// A list to choose from, which goes next to the search box.
    list: bool,
}

impl Control {
    /// `extra` is what surrounds the text.
    pub fn new(view: impl Into<View>, text: &str, extra: f64) -> Self {
        const LETTER: f64 = 7.6;
        Self { view: view.into(), width: text.chars().count() as f64 * LETTER * scale() + extra, list: false }
    }

    pub fn into_view(self) -> View {
        self.view
    }

    /// `longest` is the longest of its options.
    pub fn list(list: ComboBox, longest: &str) -> Self {
        Self { list: true, ..Self::new(choices(list), longest, 20.0) }
    }
}

/// Controls one after another, on as many rows as needed.
pub fn flow(controls: Vec<Control>, room: f64) -> StackPanel {
    let widths: Vec<f64> = controls.iter().map(|c| c.width).collect();
    let mut controls = controls.into_iter();
    let rows: Vec<View> = rows(&widths, room)
        .into_iter()
        .map(|n| {
            let row: Vec<View> = controls.by_ref().take(n).map(|c| c.view).collect();
            // On its own, it can use a second line if it is wider than the page.
            let orientation = if n == 1 { Orientation::Vertical } else { Orientation::Horizontal };
            StackPanel::new().orientation(orientation).spacing(SPACING).children(row).into()
        })
        .collect();
    StackPanel::new().spacing(SPACING).children(rows)
}

/// How a search box, the list next to it, if there is one, and the other buttons share the room.
#[derive(Debug, PartialEq)]
struct SearchRow {
    /// Its width, unless it takes all the room that is left: Windows knows to the pixel how much it is.
    search: Option<f64>,
    /// The list, or what there is, goes to the right of the search box, and not below.
    together: bool,
    /// The buttons go in that same row too.
    buttons_too: bool,
}

impl SearchRow {
    /// Only the search box adapts, between what its hint needs and what is easy to look at.
    fn new(list: Option<f64>, buttons: Option<f64>, room: f64) -> Self {
        let (least, most) = (240.0 * scale(), 400.0 * scale());
        let left = room - list.map_or(0.0, |l| SPACING + l);
        if left < least {
            return Self { search: None, together: false, buttons_too: false };
        }
        let with_buttons = buttons.map(|b| left - SPACING - b).filter(|l| *l >= least);
        Self {
            search: (with_buttons.unwrap_or(left) >= most).then_some(most),
            together: true,
            buttons_too: with_buttons.is_some(),
        }
    }
}

/// A search box followed by the controls of its page, the first of which may be a list to choose from. In one row or, if
/// they do not fit, one below another and as wide as the page. They only change place: created again, the search box
/// would lose the keyboard.
///
/// Without a search box, the buttons are in the same place of the tree: the one that was pressed is still there, and
/// keeps the keyboard, when its result brings the search box.
pub fn search_row(search: Option<AutoSuggestBox>, mut controls: Vec<Control>, room: f64) -> Grid {
    let grid = Grid::new().rows([GridLength::Auto, GridLength::Auto, GridLength::Auto]);
    let Some(search) = search else {
        let buttons = Border::new().margin(0.0).grid_row(0).grid_column_span(3).content(flow(controls, room));
        return grid
            .columns([GridLength::STAR, GridLength::Auto, GridLength::Auto])
            .keyed_children([keyed("buttons", buttons)]);
    };
    let list = controls.first().is_some_and(|c| c.list).then(|| controls.remove(0));
    let buttons: f64 = controls.iter().map(|c| c.width + SPACING).sum::<f64>() - SPACING;
    let row = SearchRow::new(list.as_ref().map(|l| l.width), (!controls.is_empty()).then_some(buttons), room);
    let sized = |width: Option<f64>| {
        // The list would be a little shorter.
        let view = Border::new().min_height(row_height());
        if let Some(w) = width { view.width(w) } else { view }
    };
    let place = |view: Border, beside: bool, column, line| {
        let (left, top) = if beside { (SPACING, 0.0) } else { (0.0, SPACING) };
        let view = view.margin(Thickness::new(left, top, 0.0, 0.0));
        if beside { view.grid_column(column) } else { view.grid_row(line).grid_column_span(3) }
    };
    let box_span = if row.together { 1 } else { 3 };
    let mut children = vec![keyed("search", sized(row.search).grid_column_span(box_span).content(search))];
    if let Some(list) = list {
        let width = row.together.then_some(list.width);
        children.push(keyed("list", place(sized(width).content(list.view), row.together, 1, 1)));
    }
    if !controls.is_empty() {
        children.push(keyed("buttons", place(Border::new().content(flow(controls, room)), row.buttons_too, 2, 2)));
    }
    let first = if row.search.is_some() { GridLength::Auto } else { GridLength::STAR };
    grid.columns([first, GridLength::Auto, GridLength::Auto]).keyed_children(children)
}

// ---- Controls ------------------------------------------------------------------------------

pub fn button(text: &str, enabled: bool, style: ButtonStyle, on_click: Callback<()>) -> Control {
    Control::new(Button::new().style(style).is_enabled(enabled).on_click(on_click).content(paragraph(text)), text, 26.0)
}

/// Reads again. It only has an icon: the rest of the row is for what is used more.
pub fn refresh_button(name: &str, enabled: bool, on_click: Callback<()>) -> Control {
    let view = Button::new()
        .is_enabled(enabled)
        .automation_name(name)
        .height(row_height())
        .on_click(on_click)
        .content(glyph("\u{E72C}"))
        .tooltip(name);
    Control::new(view, "", 24.0 + 16.0 * scale())
}

/// The shield of Windows, before the text of what needs administrator rights.
fn shield(text: TextBlock) -> StackPanel {
    let shield = glyph("\u{EA18}").vertical_alignment(VerticalAlignment::Center);
    StackPanel::new().orientation(Orientation::Horizontal).spacing(8.0).children((shield, text))
}

/// Same as [`button`], for what Windows asks permission for.
pub fn shield_button(text: &str, enabled: bool, style: ButtonStyle, on_click: Callback<()>) -> Control {
    let view = Button::new().style(style).is_enabled(enabled).on_click(on_click).content(shield(paragraph(text)));
    Control::new(view, text, 26.0 + 24.0 * scale())
}

/// Says in a dialog that Windows will ask for permission.
pub fn permission(text: &str) -> View {
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(12.0)
        .children((
            glyph("\u{EA18}").margin(Thickness::new(0.0, 2.0, 0.0, 0.0)),
            Border::new().grid_column(1).content(paragraph(text)),
        ))
        .into()
}

/// Height of the button that opens the menu, with its margins.
pub fn menu_button_height() -> f64 {
    36.0 * scale() + 4.0
}

/// Opens and closes the menu, in line with its icons.
pub fn menu_button(open: bool, on_click: Callback<()>) -> Button {
    Button::new()
        .style(ButtonStyle::Subtle)
        .automation_name(if open { tr!("menu.close") } else { tr!("menu.open") })
        .width(40.0 * scale())
        .height(36.0 * scale())
        .padding(0.0)
        .margin(Thickness::new(4.0 * scale(), 2.0, 0.0, 2.0))
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Top)
        .on_click(on_click)
        .content(glyph("\u{E700}"))
}

/// Adds how many items it applies to: "Review (3)".
pub fn with_count(text: &str, n: usize) -> String {
    if n == 0 { text.into() } else { format!("{text} ({n})") }
}

/// A list to choose from, with an arrow that grows like the text.
pub fn choices(list: ComboBox) -> View {
    if scale() == 1.0 {
        return list.into();
    }
    let arrow = glyph("\u{E70D}")
        .font_size(10.0 * scale())
        .is_hit_test_visible(false)
        .horizontal_alignment(HorizontalAlignment::Right)
        .vertical_alignment(VerticalAlignment::Center)
        .margin(Thickness::new(0.0, 0.0, 12.0, 0.0));
    Grid::new().children((list.horizontal_alignment(HorizontalAlignment::Stretch), arrow)).into()
}

/// What goes before the name of a card.
pub enum Mark {
    Check(CheckBox),
    /// It cannot be chosen, but others of its list can: the names line up.
    Room,
    /// A picture that says the same as the name.
    Picture(View),
    /// The same, after its box or the room for it.
    CheckPicture(Option<CheckBox>, View),
    Nothing,
}

/// The icon of a program, or a generic one. All of them take up the same room, so that the names line up.
pub fn program_icon(icon: Option<&EncodedImage>) -> View {
    const SIDE: f64 = 32.0;
    let picture: View = match icon {
        Some(icon) => Image::new().source_data(icon.clone()).stretch(Stretch::Uniform).into(),
        None => glyph("\u{ECAA}")
            .font_size(24.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    };
    Border::new().width(SIDE).height(SIDE).vertical_alignment(VerticalAlignment::Center).content(picture).into()
}

/// What can be chosen and opened: a box, a name with its explanation and a status.
pub struct Card<'a> {
    pub mark: Mark,
    pub name: &'a str,
    pub explanation: &'a str,
    pub status: &'a str,
    /// What can be done with it without opening it.
    pub action: Option<View>,
}

impl Card<'_> {
    pub fn view(self, stacked: bool) -> Grid {
        let mut texts: Vec<View> = vec![paragraph(self.name).into()];
        if !self.explanation.is_empty() {
            texts.push(small(self.explanation).into());
        }
        let status = (!self.status.is_empty()).then(|| paragraph(self.status));
        let beside = if stacked {
            texts.extend(status.map(|s| s.margin(Thickness::new(0.0, 4.0, 0.0, 0.0)).into()));
            // Below everything: next to a picture, its text might not fit.
            let below = self.action.map(|a| {
                Border::new()
                    .grid_row(1)
                    .grid_column_span(4)
                    .margin(Thickness::new(0.0, 8.0, 0.0, 0.0))
                    .content(a)
                    .into()
            });
            below.into_iter().collect()
        } else {
            let status = status.map(|s| s.grid_column(2).vertical_alignment(VerticalAlignment::Center).into());
            let action = self
                .action
                .map(|a| Border::new().grid_column(3).vertical_alignment(VerticalAlignment::Center).content(a).into());
            status.into_iter().chain(action).collect::<Vec<View>>()
        };
        let bare = matches!(self.mark, Mark::Nothing);
        let pictured = matches!(self.mark, Mark::Picture(_) | Mark::CheckPicture(..));
        let room = || Border::new().width(28.0);
        let check: View = match self.mark {
            Mark::Check(c) => c.min_width(0.0).into(),
            Mark::Room => room().into(),
            Mark::Picture(p) => p,
            Mark::CheckPicture(c, p) => StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(if stacked { 0.0 } else { 12.0 })
                .children(vec![c.map_or_else(|| room().into(), |c| c.min_width(0.0).into()), p])
                .into(),
            Mark::Nothing => Border::new().into(),
        };
        let mut children: Vec<View> = vec![check, StackPanel::new().grid_column(1).children(texts).into()];
        children.extend(beside);
        Grid::new()
            .rows([GridLength::Auto, GridLength::Auto])
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto, GridLength::Auto])
            // Every bit counts when there is little room.
            .column_spacing(if bare || stacked && !pictured { 0.0 } else { 12.0 })
            .children(children)
    }

    /// Header of something that opens to show its details.
    pub fn expander(self, stacked: bool) -> Expander {
        Expander::new()
            .automation_name(format!("{}, {}", self.name, self.status))
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Stretch)
            .header(self.view(stacked).margin(Thickness::xy(0.0, 12.0)))
    }
}

/// Allows again something disabled, from its details.
pub fn enable_button(name: &str, e: &Environment, on_click: Callback<()>) -> View {
    Button::new()
        .is_enabled(!e.busy)
        .automation_name(tr!("common.enableItem", name = name))
        .on_click(on_click)
        .content(shield(paragraph(tr!("common.enable"))))
        .into()
}

/// Box with the look of a card.
pub fn frame(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .corner_radius(4.0)
        .padding(Thickness::xy(16.0, 12.0))
        .content(content)
}

/// Text and, next to it or below, the control that goes with it.
pub fn beside(text: impl Into<View>, control: Option<View>, stacked: bool) -> View {
    let Some(control) = control else { return text.into() };
    if stacked {
        return StackPanel::new().spacing(12.0).children(vec![text.into(), control]).into();
    }
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(12.0)
        .children((
            Border::new().vertical_alignment(VerticalAlignment::Center).content(text),
            Border::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).content(control),
        ))
        .into()
}

/// How many items are chosen and what can be done with them. The main button goes last, at the edge of the page:
/// it does not move when the text of the others changes.
pub fn selection_bar(what: &str, note: Option<&str>, buttons: Vec<Control>, layout: &Layout) -> View {
    // The least that is left for the text next to the buttons.
    const TEXT: f64 = 160.0;
    let mut texts: Vec<View> = vec![paragraph(what).font_weight(FontWeight::SEMI_BOLD).into()];
    texts.extend(note.map(|n| small(n).into()));
    let taken: f64 = buttons.iter().map(|c| c.width + SPACING).sum();
    let stacked = taken + TEXT * scale() > layout.content;
    let buttons = flow(buttons, layout.content);
    beside(StackPanel::new().children(texts), Some(buttons.into()), stacked)
}

// ---- Notices -------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Information,
    Success,
    Warning,
    Error,
}

/// The WinUI one cannot enlarge its text. The shape and the name of the icon tell the severity
/// apart, not only its color.
pub fn notice(
    severity: Severity,
    title: &str,
    message: &str,
    undo: Option<Callback<()>>,
    close: Option<Callback<()>>,
) -> Border {
    let (icon, name, color) = match severity {
        Severity::Information => ("\u{E946}", tr!("notice.information"), ThemeBrush::AccentText.into()),
        Severity::Success => ("\u{E930}", tr!("notice.success"), success_color()),
        Severity::Warning => ("\u{E7BA}", tr!("notice.warning"), caution_color()),
        Severity::Error => ("\u{EA39}", tr!("notice.error"), Brush::from(ThemeBrush::SystemCritical)),
    };
    let mut texts: Vec<View> = Vec::new();
    if !title.is_empty() {
        texts.push(paragraph(title).font_weight(FontWeight::SEMI_BOLD).into());
    }
    if !message.is_empty() {
        texts.push(paragraph(message).is_text_selection_enabled(true).into());
    }
    texts.extend(undo.map(|on_click| {
        Button::new()
            .margin(Thickness::new(0.0, 8.0, 0.0, 0.0))
            .on_click(on_click)
            .content(shield(paragraph(tr!("history.undo"))))
            .into()
    }));
    let mut children: Vec<View> = vec![
        glyph(icon).foreground(color).automation_name(name).margin(Thickness::new(0.0, 2.0, 0.0, 0.0)).into(),
        StackPanel::new().grid_column(1).children(texts).into(),
    ];
    children.extend(close.map(|on_click| {
        Button::new()
            .grid_column(2)
            .style(ButtonStyle::Subtle)
            .automation_name(tr!("common.close"))
            .vertical_alignment(VerticalAlignment::Top)
            .on_click(on_click)
            .content(glyph("\u{E711}").font_size(12.0 * text_scale()))
            .into()
    }));
    frame(
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children(children),
    )
}

/// Something is being done. The bar moves even when there is no way to know how much is left.
pub fn working(work: &Work, stop: Option<Callback<()>>, stacked: bool) -> Border {
    let bar = ProgressBar::new().automation_name(work.title.as_str()).margin(Thickness::xy(0.0, 6.0));
    let bar = match work.share {
        Some(share) => bar.is_indeterminate(false).maximum(1.0).value(share),
        None => bar.is_indeterminate(true),
    };
    let text = StackPanel::new().children((
        paragraph(&work.title).font_weight(FontWeight::SEMI_BOLD),
        bar,
        paragraph(&work.detail),
    ));
    let button = work.stop.as_ref().zip(stop).map(|(stop, on_click)| {
        Button::new().is_enabled(!stop.asked).on_click(on_click).content(paragraph(tr!(stop.label))).into()
    });
    frame(beside(text, button, stacked))
}

/// Something is being read.
pub fn loading(text: &str) -> Vec<KeyedView> {
    let side = 32.0 * scale();
    let ring = ProgressRing::new().width(side).height(side).automation_name(text);
    let row = StackPanel::new().orientation(Orientation::Horizontal).spacing(12.0).margin(Thickness::xy(0.0, 24.0));
    vec![keyed("loading", row.children((ring, paragraph(text).vertical_alignment(VerticalAlignment::Center))))]
}

/// Something that may take long is being looked at. `name` says it to a screen reader.
pub fn searching(text: &str, name: &str) -> Vec<KeyedView> {
    let bar = ProgressBar::new().is_indeterminate(true).automation_name(name);
    let both = StackPanel::new().spacing(12.0).margin(Thickness::xy(0.0, 24.0)).children((paragraph(text), bar));
    vec![keyed("searching", both)]
}

/// Empty list, with its explanation.
pub fn message(text: &str) -> Vec<KeyedView> {
    vec![keyed("message", paragraph(text).margin(Thickness::xy(0.0, 24.0)))]
}

/// The search leaves nothing. It is cleared from here too.
pub fn no_match(cx: &Vc) -> Vec<KeyedView> {
    let clear = Button::new()
        .horizontal_alignment(HorizontalAlignment::Left)
        .on_click(cx.callback(|()| Msg::ClearSearch))
        .content(paragraph(tr!("common.clearSearch")));
    let both = StackPanel::new().spacing(12.0).margin(Thickness::xy(0.0, 24.0));
    vec![keyed("no-match", both.children((paragraph(tr!("common.noMatch")), clear)))]
}

pub fn failure(title: &str, text: &str) -> Vec<KeyedView> {
    vec![keyed("failure", notice(Severity::Error, title, text, None, None).margin(Thickness::xy(0.0, 16.0)))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_move_to_another_row_when_they_do_not_fit() {
        assert_eq!(rows(&[100.0, 100.0, 100.0], 316.0), [3]);
        assert_eq!(rows(&[100.0, 100.0, 100.0], 315.0), [2, 1]);
        assert_eq!(rows(&[500.0, 10.0], 100.0), [1, 1], "one too wide still gets its own row");
        assert!(rows(&[], 100.0).is_empty());
    }

    #[test]
    fn the_search_box_adapts_and_the_list_does_not() {
        let row = |search, together, buttons_too| SearchRow { search, together, buttons_too };
        assert_eq!(SearchRow::new(Some(300.0), None, 1000.0), row(Some(400.0), true, false));
        assert_eq!(SearchRow::new(Some(300.0), None, 600.0), row(None, true, false), "up to the edge of the page");
        assert_eq!(SearchRow::new(Some(300.0), None, 548.0), row(None, true, false));
        assert_eq!(SearchRow::new(Some(300.0), None, 547.0), row(None, false, false), "both as wide as the page");
        assert_eq!(SearchRow::new(Some(300.0), Some(120.0), 700.0), row(None, true, true));
        assert_eq!(SearchRow::new(Some(300.0), Some(120.0), 600.0), row(None, true, false), "the buttons go below");
        assert_eq!(SearchRow::new(None, Some(200.0), 700.0), row(Some(400.0), true, true), "there may be no list");
        assert_eq!(SearchRow::new(None, Some(200.0), 440.0), row(Some(400.0), true, false));
    }

    #[test]
    fn a_narrow_window_folds_the_menu() {
        let menu = |w| (Layout::new(w, None).floating, Layout::new(w, None).menu_open);
        assert_eq!(menu(1120.0), (false, true));
        assert_eq!(menu(800.0), (false, true));
        assert_eq!(menu(680.0), (false, false));
        assert_eq!(menu(480.0), (true, false));
        assert!(!Layout::new(480.0, None).stacked() && Layout::new(400.0, None).stacked());
    }

    #[test]
    fn a_very_wide_window_does_not_stretch_the_page() {
        assert_eq!(Layout::new(2560.0, None).content, WIDEST);
        assert!(Layout::new(1120.0, None).content < WIDEST);
    }

    #[test]
    fn an_open_menu_makes_room_for_itself() {
        let content = |asked| Layout::new(800.0, Some(asked)).content;
        assert_eq!(content(false) - content(true), 280.0 - 48.0);
        let floating = |asked| Layout::new(600.0, Some(asked)).content;
        assert_eq!(floating(false), floating(true));
    }
}
