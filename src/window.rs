//! The window frame: menu, notices and review dialogs. It does not know what each page does.

use crate::pages::{self, DynPage, Group, PageView};
use crate::request::{Environment, Notice};
use crate::ui::{self, Severity, flow, page_title, paragraph, scale};
use cleaner_core::preferences::Theme;
use cleaner_i18n::tr;
use std::any::{Any, TypeId};
use std::rc::Rc;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::PCWSTR;
use windows_reactor::*;

const SIZE: (f64, f64) = (1120.0, 760.0);

pub enum Msg {
    /// Action of a page, identified by its type.
    Page(TypeId, Box<dyn Any + Send>),
    Loaded(Vec<Msg>),
    Finished(Notice, Vec<Msg>),
    CloseNotice,
    Refresh,
    Navigate(Option<String>),
    Search(String),
    Mode(Option<usize>),
    Resize(f64),
    /// The menu opened or closed, for whatever reason.
    MenuOpen(bool),
    ToggleMenu,
    IconSet,
    /// What had the keyboard was created again and is already on the screen.
    RestoreFocus,
}

pub struct MainWindow {
    pages: Vec<Box<dyn DynPage>>,
    /// Key of the open view.
    page_view: &'static str,
    environment: Environment,
    /// The search box, always present: results are announced from it.
    search: ElementRef<AutoSuggestBox>,
    restoring: Option<ComponentTimer>,
    menu_open: bool,
    /// What was asked with the button. Until then, WinUI decides by the width of the window.
    menu_asked: Option<bool>,
}

/// Gives the window the icon embedded in the executable, at the size each use requires.
fn set_icon(window: HWND) {
    // SAFETY: the window is valid during the call and Windows manages shared icons.
    unsafe {
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else { return };
        let dpi = GetDpiForWindow(window);
        for (usage, measure) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let side = GetSystemMetricsForDpi(measure, dpi);
            let resource = PCWSTR(std::ptr::without_provenance(1));
            if let Ok(icon) = LoadImageW(Some(module.into()), resource, IMAGE_ICON, side, side, LR_SHARED) {
                SendMessageW(window, WM_SETICON, Some(WPARAM(usage as usize)), Some(LPARAM(icon.0 as isize)));
            }
        }
    }
}

/// For screen readers. WinUI rejects it without an identifier.
fn announcement(text: String) -> AutomationNotification {
    AutomationNotification::new(text)
        .activity_id("result")
        .processing(AutomationNotificationProcessing::ImportantMostRecent)
}

fn menu_item(key: &str, title: &str, glyph: &str) -> NavigationViewItem {
    NavigationViewItem::new().tag(key).icon(Icon::font(glyph)).content(title)
}

impl MainWindow {
    fn load_all(&mut self, cx: &ComponentContext<Self>) {
        for p in &mut self.pages {
            p.wait_for_data();
        }
        let loaders = self.environment.loaders.clone();
        // The task is delivered on its own; there is no need to be able to cancel it.
        let _ = cx.spawn_background(move |_| Msg::Loaded(loaders.iter().filter_map(|l| l()).collect()));
    }

    fn open_view(&self) -> (&dyn DynPage, PageView) {
        self.pages
            .iter()
            .find_map(|p| Some((&**p, p.page_views().into_iter().find(|v| v.key == self.page_view)?)))
            .expect("the open view always comes from the pages")
    }

    /// The menu and what goes at its end.
    fn menu(&self) -> (Vec<View>, Vec<View>) {
        let mut last = Vec::new();
        let mut menu: Vec<View> = Vec::new();
        let mut group: Option<(&Group, Vec<View>)> = None;
        let close = |g: Option<(&Group, Vec<View>)>, menu: &mut Vec<View>| {
            if let Some((g, children)) = g {
                let item = menu_item(g.key, tr!(g.title), g.glyph);
                menu.push(item.selects_on_invoked(false).is_expanded(true).menu_items(children).into());
            }
        };
        for v in self.pages.iter().flat_map(|p| p.page_views()) {
            let item: View = menu_item(v.key, tr!(v.title), v.glyph).is_selected(self.page_view == v.key).into();
            if v.at_the_end {
                last.push(item);
                continue;
            }
            // Consecutive views of the same group go together.
            match (v.group, &mut group) {
                (Some(g), Some((current, children))) if g == *current => children.push(item),
                (Some(g), _) => close(group.replace((g, vec![item])), &mut menu),
                (None, _) => {
                    close(group.take(), &mut menu);
                    menu.push(item);
                }
            }
        }
        close(group, &mut menu);
        (menu, last)
    }
}

impl Component for MainWindow {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let pages = pages::all_pages();
        let mut this = Self {
            page_view: pages[0].page_views()[0].key,
            environment: Environment::new(SIZE.0, pages.iter().map(|p| p.loader()).collect()),
            pages,
            search: ElementRef::new(),
            restoring: None,
            menu_open: true,
            menu_asked: None,
        };
        this.load_all(cx);
        // Without a window only the icon would be lost; the application works the same.
        let _ = cx.run_window(|window| {
            set_icon(HWND(window.as_raw()));
            Msg::IconSet
        });
        this
    }

    fn update(&mut self, msg: Msg, cx: &ComponentContext<Self>) {
        let drawing = self.environment.drawing;
        match msg {
            Msg::Page(page_type, action) => {
                if let Some(p) = self.pages.iter_mut().find(|p| p.page_type() == page_type) {
                    p.update(action, &mut self.environment, cx);
                }
            }
            Msg::Loaded(readings) => readings.into_iter().for_each(|m| self.update(m, cx)),
            Msg::Finished(notice, readings) => {
                self.environment.busy = false;
                self.environment.show(notice);
                readings.into_iter().for_each(|m| self.update(m, cx));
                for p in &mut self.pages {
                    p.after_change(cx);
                }
            }
            Msg::CloseNotice => self.environment.notice = None,
            Msg::Refresh => self.load_all(cx),
            Msg::Navigate(key) => {
                let mut page_views = self.pages.iter().flat_map(|p| p.page_views());
                let found = page_views.find(|v| Some(v.key) == key.as_deref()).map(|v| v.key);
                // The result of one page makes no sense on another.
                if let Some(v) = found.filter(|v| *v != self.page_view) {
                    self.page_view = v;
                    self.environment.notice = None;
                }
            }
            Msg::Search(text) => self.environment.query = text,
            Msg::Mode(Some(i)) => self.environment.advanced = i == 1,
            Msg::Mode(None) => {}
            Msg::Resize(width) => self.environment.width = width,
            Msg::MenuOpen(open) => {
                self.menu_open = open;
                self.menu_asked = self.menu_asked.map(|_| open);
            }
            Msg::ToggleMenu => {
                self.menu_open = !self.menu_open;
                self.menu_asked = Some(self.menu_open);
            }
            Msg::IconSet => {}
            Msg::RestoreFocus => {
                self.restoring = None;
                let _ = self.environment.focus.request_focus();
            }
        }
        if self.environment.drawing != drawing {
            // An element only accepts the keyboard once it is laid out.
            self.restoring = Some(cx.set_timeout(Duration::from_millis(100), Msg::RestoreFocus));
        }
        if let Some(text) = self.environment.announcement.take() {
            let _ = self.search.request_notification(announcement(text));
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new()
                .backdrop(SystemBackdrop::Mica)
                .client_size(SIZE.0, SIZE.1)
                .theme(match self.environment.preferences().theme {
                    None => WindowTheme::System,
                    Some(Theme::Light) => WindowTheme::Light,
                    Some(Theme::Dark) => WindowTheme::Dark,
                })
                .constraints(WindowConstraints {
                    min_width: Some(480.0),
                    min_height: Some(400.0),
                    ..Default::default()
                }),
        );

        cx.on_window_size(cx.callback(|s: WindowSize| Msg::Resize(s.width)));

        let e = &self.environment;
        let layout = e.layout();
        let (open_view, page_view) = self.open_view();
        let mut notices = Vec::new();
        if e.busy {
            let detail = tr!("notice.workingDetail");
            notices.push(keyed("busy", ui::notice(Severity::Information, tr!("notice.working"), detail, None)));
        }
        if let Some(a) = &e.notice {
            let close = cx.callback(|()| Msg::CloseNotice);
            notices.push(keyed("result", ui::notice(a.severity, a.title, &a.message, Some(close))));
        }
        if let Some(text) = open_view.notice(e) {
            notices.push(keyed("page", ui::notice(Severity::Information, "", &text, None)));
        }
        let actions =
            flow(open_view.buttons(self.page_view, e, cx), layout.content).margin(Thickness::new(0.0, 12.0, 0.0, 8.0));
        // Same margin WinUI gives the title at each width, so that they line up.
        let page = ScrollViewer::new().content(
            StackPanel::new().margin(Thickness::new(layout.margin, 4.0, layout.margin, 32.0)).children((
                paragraph(tr!(page_view.description)),
                actions,
                StackPanel::new().spacing(4.0).keyed_children(notices),
                StackPanel::new().spacing(4.0).keyed_children(open_view.list(self.page_view, e, cx)),
            )),
        );
        let dialog = self.pages.iter().find_map(|p| p.review(cx));
        // A dialog without a title of its own has no name for a screen reader.
        let title = dialog.as_ref().and_then(|d| d.unnamed.clone());
        let search = self.search.clone();
        cx.use_effect("dialog", title.clone(), move || {
            if let Some(title) = title {
                let _ = search.request_notification(announcement(title));
            }
            None
        });
        // The button of WinUI that opens the menu cannot grow. With larger text, there is another above.
        let own_button = scale() > 1.0;
        // Without its button, WinUI moves the title over the place it had.
        let folded = layout.menu == NavigationViewPaneDisplayMode::LeftMinimal;
        let title_margin = if own_button && folded { 40.0 } else { 0.0 };
        let (menu, last) = self.menu();
        let nav = NavigationView::new()
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .pane_display_mode(layout.menu)
            .open_pane_length(layout.menu_width)
            .always_show_header(true)
            .header(page_title(tr!(page_view.title)).margin(Thickness::new(title_margin, 0.0, 0.0, 0.0)))
            .pane_header(
                AutoSuggestBox::new()
                    .element_ref(&self.search)
                    .placeholder_text(tr!("common.search"))
                    .automation_name(tr!("common.searchList"))
                    .query_icon(Icon::symbol(Symbol::Find))
                    .text(&e.query)
                    .margin(Thickness::xy(12.0, 8.0))
                    .on_text_changed(cx.callback(|t: Rc<str>| Msg::Search(t.to_string()))),
            )
            .menu_items(menu)
            .footer_menu_items(last)
            .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navigate(t.map(|t| t.to_string()))))
            .content(page);
        // The controls only take a new text size when they are created.
        let drawing = e.drawing;
        let nav = nav.is_pane_toggle_button_visible(!own_button).on_is_pane_open_changed(cx.callback(Msg::MenuOpen));
        let nav = match self.menu_asked {
            Some(open) => nav.is_pane_open(open),
            None => nav,
        };
        let nav_view =
            nav.grid_row(1).content_dialog(dialog.map_or_else(|| ContentDialog::new().is_open(false), |d| d.view));
        let mut rows = vec![keyed(format!("drawing-{drawing}"), nav_view)];
        if own_button {
            rows.push(keyed("menu-button", ui::menu_button(self.menu_open, cx.callback(|()| Msg::ToggleMenu))));
        }
        let content = Grid::new().rows([GridLength::Auto, GridLength::STAR]).keyed_children(rows);
        cx.window_frame(tr!("app.name"), content)
    }
}
