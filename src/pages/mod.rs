//! The pages of the window. A new page is a file here and a line in `all_pages`.

mod catalog;
mod cleanup;
mod history;
mod registry;
mod startup;

use crate::request::Environment;
use crate::window::{MainWindow, Msg};
use std::any::{Any, TypeId};
use windows_reactor::*;

/// In menu order.
pub fn all_pages() -> Vec<Box<dyn DynPage>> {
    vec![
        Box::new(catalog::CatalogPage::default()),
        Box::new(startup::StartupPage::default()),
        Box::new(cleanup::CleanupPage::default()),
        Box::new(registry::RegistryPage::default()),
        Box::new(history::HistoryPage::default()),
    ]
}

/// Menu entry that gathers several views.
#[derive(PartialEq, Eq)]
pub struct Group {
    pub key: &'static str,
    pub title: &'static str,
    pub glyph: &'static str,
}

pub static CLEANUP: Group = Group { key: "cleanup", title: "Limpieza", glyph: "\u{E74D}" };

/// What is chosen in the menu. A page may offer several views of the same data.
pub struct PageView {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// From Segoe Fluent Icons.
    pub glyph: &'static str,
    pub group: Option<&'static Group>,
}

pub type Vc = ViewContext<MainWindow>;
pub type Cc<'a> = ComponentContext<'a, MainWindow>;

pub trait Page: Default + 'static {
    /// Messages of the page itself. They are sent with [`msg`].
    type Action: Send + 'static;

    fn page_views(&self) -> Vec<PageView>;
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<View>;
    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView>;
    fn update(&mut self, action: Self::Action, e: &mut Environment, cx: &Cc);

    /// Fixed message above the list.
    fn notice(&self, _e: &Environment) -> Option<String> {
        None
    }

    /// Dialog open to review before changing something.
    fn review(&self, _cx: &Vc) -> Option<ContentDialog> {
        None
    }

    /// Reads in the background, when the application opens and after each change.
    fn load() -> Option<Self::Action> {
        None
    }

    /// Everything is about to be read again.
    fn wait_for_data(&mut self) {}

    /// A change from any page has finished.
    fn after_change(&mut self, _cx: &Cc) {}
}

pub fn msg<P: Page>(action: P::Action) -> Msg {
    Msg::Page(TypeId::of::<P>(), Box::new(action))
}

/// Same as [`Page`], so that they can be kept together. It is not implemented by hand.
pub trait DynPage {
    fn page_type(&self) -> TypeId;
    fn page_views(&self) -> Vec<PageView>;
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<View>;
    fn list(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<KeyedView>;
    fn update(&mut self, action: Box<dyn Any + Send>, e: &mut Environment, cx: &Cc);
    fn notice(&self, e: &Environment) -> Option<String>;
    fn review(&self, cx: &Vc) -> Option<ContentDialog>;
    fn loader(&self) -> fn() -> Option<Msg>;
    fn wait_for_data(&mut self);
    fn after_change(&mut self, cx: &Cc);
}

impl<P: Page> DynPage for P {
    fn page_type(&self) -> TypeId {
        TypeId::of::<P>()
    }
    fn page_views(&self) -> Vec<PageView> {
        Page::page_views(self)
    }
    fn buttons(&self, page_view: &str, e: &Environment, cx: &Vc) -> Vec<View> {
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
    fn notice(&self, e: &Environment) -> Option<String> {
        Page::notice(self, e)
    }
    fn review(&self, cx: &Vc) -> Option<ContentDialog> {
        Page::review(self, cx)
    }
    fn loader(&self) -> fn() -> Option<Msg> {
        || P::load().map(msg::<P>)
    }
    fn wait_for_data(&mut self) {
        Page::wait_for_data(self);
    }
    fn after_change(&mut self, cx: &Cc) {
        Page::after_change(self, cx);
    }
}

// ---- Shared pieces -------------------------------------------------------------------------

pub fn paragraph(text: impl AsRef<str>) -> TextBlock {
    TextBlock::new().text(text).text_wrapping(TextWrapping::Wrap)
}

pub fn fact(title: &str, text: impl AsRef<str>) -> View {
    StackPanel::new()
        .children((
            paragraph(title).font_weight(FontWeight::SEMI_BOLD),
            paragraph(text).is_text_selection_enabled(true),
        ))
        .into()
}

/// Empty list, with its explanation.
fn message(text: &str) -> Vec<KeyedView> {
    vec![keyed("message", paragraph(text).margin(Thickness::xy(0.0, 24.0)))]
}

fn failure(title: &str, text: impl AsRef<str>) -> Vec<KeyedView> {
    vec![keyed(
        "failure",
        InfoBar::new()
            .severity(InfoBarSeverity::Error)
            .is_closable(false)
            .is_open(true)
            .title(title)
            .message(text)
            .margin(Thickness::xy(0.0, 16.0)),
    )]
}

fn mode_selector(e: &Environment, cx: &Vc) -> View {
    ComboBox::new()
        .automation_name("Modo")
        .items_source(["Modo sencillo", "Modo avanzado"])
        .selected_index(usize::from(e.advanced))
        .on_selection_changed(cx.callback(Msg::Mode))
        .into()
}

/// Review dialog: it always explains what is about to happen, and cancelling is the default.
fn dialog<P: Page>(
    title: &str,
    button: String,
    body: Vec<View>,
    close: fn(ContentDialogResult) -> P::Action,
    cx: &Vc,
) -> ContentDialog {
    ContentDialog::new()
        .title(title)
        .primary_button_text(button)
        .close_button_text("Cancelar")
        .default_button(ContentDialogButton::Close)
        .is_open(true)
        .on_closed(cx.callback(move |r| msg::<P>(close(r))))
        .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(body)))
}
