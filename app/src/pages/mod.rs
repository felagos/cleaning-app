//! The pages of the window. A new page is a file here and a line in `all_pages`.

mod catalog;
mod cleanup;
mod history;
mod programs;
mod registry;
mod settings;
mod startup;
mod summary;

use crate::request::Environment;
use crate::ui::{Control, Vc, dialog_title, paragraph, scale};
use crate::window::{MainWindow, Msg};
use cleaner_i18n::tr;
use std::any::{Any, TypeId};
use windows_reactor::*;

/// In menu order.
pub fn all_pages() -> Vec<Box<dyn DynPage>> {
    vec![
        Box::new(summary::SummaryPage),
        Box::new(cleanup::CleanupPage::default()),
        Box::new(registry::RegistryPage::default()),
        Box::new(programs::ProgramsPage::default()),
        Box::new(catalog::CatalogPage::default()),
        Box::new(startup::StartupPage::default()),
        Box::new(history::HistoryPage::default()),
        Box::new(settings::SettingsPage),
    ]
}

/// Menu entry that gathers several views. Titles and descriptions are translation keys.
#[derive(PartialEq, Eq)]
pub struct Group {
    pub key: &'static str,
    pub title: &'static str,
    pub glyph: &'static str,
}

pub static CLEANUP: Group = Group { key: "cleanup", title: "menu.cleanup", glyph: "\u{E74D}" };

/// What is chosen in the menu. A page may offer several views of the same data.
#[derive(Default)]
pub struct PageView {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// From Segoe Fluent Icons.
    pub glyph: &'static str,
    pub group: Option<&'static Group>,
    /// What to type in its search box, which goes before its controls. Without it, there is nothing to search.
    pub search: Option<&'static str>,
    /// Apart from the rest, at the bottom of the menu.
    pub at_the_end: bool,
}

pub type Cc<'a> = ComponentContext<'a, MainWindow>;

use catalog::page_view as category_view;

pub trait Page: Default + 'static {
    /// Messages of the page itself. They are sent with [`msg`].
    type Action: Send + 'static;

    fn page_views(&self) -> Vec<PageView>;
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<Control>;
    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView>;
    fn update(&mut self, action: Self::Action, e: &mut Environment, cx: &Cc);

    /// What is chosen, for the bar that goes with it. `None` if nothing is.
    fn selection(&self, _page_view: &str, _e: &Environment, _cx: &Vc) -> Option<Selection> {
        None
    }

    fn clear_selection(&mut self, _page_view: &str) {}

    /// Selects what can be selected without looking at it one by one.
    fn select_many(&mut self, _page_view: &str, _e: &Environment) {}

    /// Reads again what it shows. Returns false if everything has to be read.
    fn refresh(&mut self, _e: &mut Environment, _cx: &Cc) -> bool {
        false
    }

    /// Dialog open to review before changing something.
    fn review(&self, _e: &Environment, _cx: &Vc) -> Option<Review> {
        None
    }

    /// Reads in the background, when the application opens and after each change.
    fn load() -> Option<Self::Action> {
        None
    }

    /// Everything is about to be read again.
    fn wait_for_data(&mut self) {}

    /// A change from any page has finished.
    fn after_change(&mut self, _e: &mut Environment, _cx: &Cc) {}
}

pub fn msg<P: Page>(action: P::Action) -> Msg {
    Msg::Page(TypeId::of::<P>(), Box::new(action))
}

/// Same as [`Page`], so that they can be kept together. It is not implemented by hand.
pub trait DynPage {
    fn page_type(&self) -> TypeId;
    fn page_views(&self) -> Vec<PageView>;
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<Control>;
    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView>;
    fn update(&mut self, action: Box<dyn Any + Send>, e: &mut Environment, cx: &Cc);
    fn selection(&self, page_view: &str, e: &Environment, cx: &Vc) -> Option<Selection>;
    fn clear_selection(&mut self, page_view: &str);
    fn select_many(&mut self, page_view: &str, e: &Environment);
    fn refresh(&mut self, e: &mut Environment, cx: &Cc) -> bool;
    fn review(&self, e: &Environment, cx: &Vc) -> Option<Review>;
    fn loader(&self) -> fn() -> Option<Msg>;
    fn wait_for_data(&mut self);
    fn after_change(&mut self, e: &mut Environment, cx: &Cc);
}

impl<P: Page> DynPage for P {
    fn page_type(&self) -> TypeId {
        TypeId::of::<P>()
    }
    fn page_views(&self) -> Vec<PageView> {
        Page::page_views(self)
    }
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<Control> {
        Page::buttons(self, page_view, e, cx)
    }
    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView> {
        Page::list(self, page_view, e, cx)
    }
    fn update(&mut self, action: Box<dyn Any + Send>, e: &mut Environment, cx: &Cc) {
        if let Ok(a) = action.downcast() {
            Page::update(self, *a, e, cx);
        }
    }
    fn selection(&self, page_view: &str, e: &Environment, cx: &Vc) -> Option<Selection> {
        Page::selection(self, page_view, e, cx)
    }
    fn clear_selection(&mut self, page_view: &str) {
        Page::clear_selection(self, page_view);
    }
    fn select_many(&mut self, page_view: &str, e: &Environment) {
        Page::select_many(self, page_view, e);
    }
    fn refresh(&mut self, e: &mut Environment, cx: &Cc) -> bool {
        Page::refresh(self, e, cx)
    }
    fn review(&self, e: &Environment, cx: &Vc) -> Option<Review> {
        Page::review(self, e, cx)
    }
    fn loader(&self) -> fn() -> Option<Msg> {
        || P::load().map(msg::<P>)
    }
    fn wait_for_data(&mut self) {
        Page::wait_for_data(self);
    }
    fn after_change(&mut self, e: &mut Environment, cx: &Cc) {
        Page::after_change(self, e, cx);
    }
}

/// What is chosen in a view and what can be done with it.
pub struct Selection {
    /// How much is chosen, in words.
    pub what: String,
    /// Where the chosen items that are out of sight are.
    pub note: Option<String>,
    /// The main one goes last.
    pub actions: Vec<Control>,
}

fn chosen_items(n: usize) -> String {
    tr!("common.chosen", count = n)
}

/// Notice about what was chosen but the search hides.
fn hidden_by_search(n: usize) -> Option<String> {
    (n > 0).then(|| tr!("common.hidden", count = n))
}

/// Review dialog, open.
pub struct Review {
    pub view: ContentDialog,
    /// Its title, if it is not where a screen reader looks for it.
    pub unnamed: Option<String>,
}

/// It always explains what is about to happen. Going on is the default only if there is a way back.
fn dialog<P: Page>(
    title: &str,
    button: &str,
    way_back: bool,
    body: Vec<View>,
    close: fn(ContentDialogResult) -> P::Action,
    cx: &Vc,
) -> Review {
    question(title, button, tr!("common.cancel"), way_back, body, cx.callback(move |r| msg::<P>(close(r))))
}

/// Same as [`dialog`], for the window too.
pub fn question(
    title: &str,
    button: &str,
    cancel: &str,
    way_back: bool,
    mut body: Vec<View>,
    close: Callback<ContentDialogResult>,
) -> Review {
    let mut view = ContentDialog::new();
    // WinUI cannot enlarge the title of its dialogs, so then it goes with the content.
    let enlarged = scale() > 1.0;
    if enlarged {
        body.insert(0, dialog_title(title).into());
    } else {
        view = view.title(title);
    }
    let view = view
        .primary_button_text(button)
        .close_button_text(cancel)
        .default_button(if way_back { ContentDialogButton::Primary } else { ContentDialogButton::Close })
        .is_open(true)
        .on_closed(close)
        .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(body)));
    Review { view, unnamed: enlarged.then(|| title.to_string()) }
}

/// Width for the content of a dialog.
fn room_in_dialog(e: &Environment) -> f64 {
    (e.width - 32.0).min(548.0 * scale().min(1.5)) - 48.0
}

/// Same as [`dialog`], with a second way to go on. The buttons of a WinUI dialog share its width, so
/// when their texts do not fit they go one below another. Until it is `ready` those are off, so
/// the focus goes to "Cancel".
fn choice_dialog<P: Page>(
    title: &str,
    answers: [&str; 2],
    mut body: Vec<View>,
    ready: bool,
    close: fn(ContentDialogResult) -> P::Action,
    e: &Environment,
    cx: &Vc,
) -> Review {
    let [primary, secondary] = answers;
    let widest = answers.map(|t| t.chars().count()).into_iter().max().unwrap_or_default() as f64;
    let stacked = (widest * 7.3 * scale() + 24.0) * 3.0 + 16.0 > room_in_dialog(e);
    if stacked {
        for (text, answer) in [(primary, ContentDialogResult::Primary), (secondary, ContentDialogResult::Secondary)] {
            let press = Button::new()
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .is_enabled(ready)
                .on_click(cx.callback(move |()| msg::<P>(close(answer))))
                .content(paragraph(text).text_alignment(TextAlignment::Center));
            body.push(press.into());
        }
    }
    let mut review = dialog::<P>(title, if stacked { "" } else { primary }, false, body, close, cx);
    if !stacked {
        review.view = review.view.secondary_button_text(secondary);
    }
    review
}
