//! The window frame: menu, notices and review dialogs. It does not know what each page does.

use crate::pages::{self, DynPage, Group, PageView, paragraph};
use crate::request::{Environment, Notice};
use std::any::{Any, TypeId};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::PCWSTR;
use windows_reactor::*;

const APP_NAME: &str = "Limpiador de Windows";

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
    Narrow(bool),
    IconSet,
}

pub struct MainWindow {
    pages: Vec<Box<dyn DynPage>>,
    /// Key of the open view.
    page_view: &'static str,
    environment: Environment,
    narrow: bool,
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

    fn menu(&self) -> Vec<View> {
        let mut menu: Vec<View> = Vec::new();
        let mut group: Option<(&Group, Vec<View>)> = None;
        let close = |g: Option<(&Group, Vec<View>)>, menu: &mut Vec<View>| {
            if let Some((g, children)) = g {
                let item = menu_item(g.key, g.title, g.glyph);
                menu.push(item.selects_on_invoked(false).is_expanded(true).menu_items(children).into());
            }
        };
        for v in self.pages.iter().flat_map(|p| p.page_views()) {
            let item: View = menu_item(v.key, v.title, v.glyph).is_selected(self.page_view == v.key).into();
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
        menu
    }
}

impl Component for MainWindow {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let pages = pages::all_pages();
        let mut this = Self {
            page_view: pages[0].page_views()[0].key,
            environment: Environment { loaders: pages.iter().map(|p| p.loader()).collect(), ..Default::default() },
            pages,
            narrow: false,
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
        match msg {
            Msg::Page(page_type, action) => {
                if let Some(p) = self.pages.iter_mut().find(|p| p.page_type() == page_type) {
                    p.update(action, &mut self.environment, cx);
                }
            }
            Msg::Loaded(readings) => readings.into_iter().for_each(|m| self.update(m, cx)),
            Msg::Finished(notice, readings) => {
                self.environment.busy = false;
                self.environment.notice = Some(notice);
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
            Msg::Mode(i) => self.environment.advanced = i == Some(1),
            Msg::Narrow(narrow) => self.narrow = narrow,
            Msg::IconSet => {}
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new().backdrop(SystemBackdrop::Mica).client_size(1120.0, 760.0).constraints(
                WindowConstraints { min_width: Some(480.0), min_height: Some(400.0), ..Default::default() },
            ),
        );

        let (open_view, page_view) = self.open_view();
        let mut notices = Vec::new();
        if self.environment.busy {
            notices.push(keyed(
                "busy",
                InfoBar::new()
                    .severity(InfoBarSeverity::Informational)
                    .is_closable(false)
                    .is_open(true)
                    .title("Trabajando")
                    .message("Acepta el permiso de administrador si Windows lo pide. Puede tardar unos segundos, o más si hay muchos archivos."),
            ));
        }
        if let Some(a) = &self.environment.notice {
            notices.push(keyed(
                "result",
                InfoBar::new()
                    .severity(a.severity)
                    .is_open(true)
                    .title(a.title)
                    .message(&a.message)
                    .on_closed(cx.callback(|()| Msg::CloseNotice)),
            ));
        }
        if let Some(text) = open_view.notice(&self.environment) {
            notices.push(keyed(
                "page",
                InfoBar::new().severity(InfoBarSeverity::Informational).is_closable(false).is_open(true).message(text),
            ));
        }
        let actions = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .margin(Thickness::new(0.0, 12.0, 0.0, 8.0))
            .children(open_view.buttons(self.page_view, &self.environment, cx));
        // Same margin WinUI gives the title at each width, so that they line up.
        let side_margin = if self.narrow { 16.0 } else { 56.0 };
        let page = ScrollViewer::new().content(
            StackPanel::new().margin(Thickness::new(side_margin, 4.0, side_margin, 32.0)).children((
                paragraph(page_view.description),
                actions,
                StackPanel::new().spacing(4.0).keyed_children(notices),
                StackPanel::new().spacing(4.0).keyed_children(open_view.list(self.page_view, &self.environment, cx)),
            )),
        );
        let dialog = self.pages.iter().find_map(|p| p.review(cx));
        let nav =
            NavigationView::new()
                .is_settings_visible(false)
                .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
                .open_pane_length(280.0)
                .always_show_header(true)
                .header(
                    TextBlock::new()
                        .text(page_view.title)
                        .font_size(28.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .automation_heading_level(AutomationHeadingLevel::Level1),
                )
                .pane_header(
                    AutoSuggestBox::new()
                        .placeholder_text("Buscar")
                        .automation_name("Buscar en la lista")
                        .query_icon(Icon::symbol(Symbol::Find))
                        .text(&self.environment.query)
                        .margin(Thickness::xy(12.0, 8.0))
                        .on_text_changed(cx.callback(|t: Rc<str>| Msg::Search(t.to_string()))),
                )
                .menu_items(self.menu())
                .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navigate(t.map(|t| t.to_string()))))
                .on_display_mode_changed(cx.callback(|m: NavigationViewDisplayMode| {
                    Msg::Narrow(matches!(m, NavigationViewDisplayMode::Minimal))
                }))
                .content(page)
                .content_dialog(dialog.unwrap_or_else(|| ContentDialog::new().is_open(false)));
        cx.window_frame(APP_NAME, nav)
    }
}
