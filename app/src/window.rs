//! The window frame: menu, notices and review dialogs. It does not know what each page does.

use crate::pages::{self, DynPage, Group, PageView};
use crate::request::{Environment, Notice};
use crate::ui::{self, flow, page_title, paragraph, scale};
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
    /// Undo what the notice says was done.
    UndoNotice,
    Refresh,
    ClearSelection,
    Navigate(Option<String>),
    Search(String),
    Resize(WindowSize),
    /// The menu opened or closed, for whatever reason.
    MenuOpen(bool),
    ToggleMenu,
    /// Go to the search box of the view or, if it has none, to that of the menu, opening the menu if needed.
    Find,
    FocusSearch,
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
    /// The one of the open view, if it has it.
    page_search: ElementRef<AutoSuggestBox>,
    restoring: Option<ComponentTimer>,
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
            environment: Environment::new(SIZE, pages.iter().map(|p| p.loader()).collect()),
            pages,
            search: ElementRef::new(),
            page_search: ElementRef::new(),
            restoring: None,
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
            Msg::Loaded(readings) => {
                readings.into_iter().for_each(|m| self.update(m, cx));
                self.environment.overview.read = true;
            }
            Msg::Finished(notice, readings) => {
                self.environment.busy = false;
                self.environment.show(notice);
                readings.into_iter().for_each(|m| self.update(m, cx));
                for p in &mut self.pages {
                    p.after_change(&mut self.environment, cx);
                }
            }
            Msg::CloseNotice => self.environment.notice = None,
            Msg::UndoNotice => {
                let undo = self.environment.notice.as_mut().map(|n| std::mem::take(&mut n.undo));
                self.environment.undo(undo.unwrap_or_default(), cx);
            }
            Msg::Refresh if self.environment.busy => {}
            Msg::Refresh => {
                let page = self.pages.iter_mut().find(|p| p.page_views().iter().any(|v| v.key == self.page_view));
                if !page.is_some_and(|p| p.refresh(&mut self.environment, cx)) {
                    self.load_all(cx);
                }
            }
            Msg::ClearSelection => {
                let key = self.page_view;
                if let Some(p) = self.pages.iter_mut().find(|p| p.page_views().iter().any(|v| v.key == key)) {
                    p.clear_selection(key);
                }
            }
            Msg::Navigate(key) => {
                let mut page_views = self.pages.iter().flat_map(|p| p.page_views());
                let found = page_views.find(|v| Some(v.key) == key.as_deref()).map(|v| v.key);
                // The result of one page makes no sense on another.
                if let Some(v) = found.filter(|v| *v != self.page_view) {
                    self.page_view = v;
                    self.environment.notice = None;
                    self.environment.query.clear();
                }
            }
            Msg::Search(text) => self.environment.query = text,
            Msg::Resize(size) => {
                self.environment.width = size.width;
                self.environment.height = size.height;
                self.environment.settled = true;
            }
            Msg::MenuOpen(open) => self.environment.open_menu(open),
            Msg::ToggleMenu => self.environment.open_menu(!self.environment.layout().menu_open),
            Msg::Find if self.open_view().1.search.is_some() => {
                let _ = self.page_search.request_focus();
            }
            Msg::Find => {
                self.environment.open_menu(true);
                self.restoring = Some(cx.set_timeout(Duration::from_millis(250), Msg::FocusSearch));
            }
            Msg::FocusSearch => {
                self.restoring = None;
                let _ = self.search.request_focus();
            }
            Msg::IconSet => {}
            Msg::RestoreFocus => {
                self.restoring = None;
                self.environment.settled = true;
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

        cx.on_window_size(cx.callback(Msg::Resize));

        let e = &self.environment;
        let layout = e.layout();
        let (open_view, page_view) = self.open_view();
        let mut notices = Vec::new();
        let working = e.busy.then(|| {
            let stop = e.working.stop.as_ref().map(|s| s.action);
            let stop = stop.map(|action| cx.callback(move |()| action()));
            ui::working(&e.working, stop, layout.stacked())
        });
        if let Some(a) = &e.notice {
            let close = cx.callback(|()| Msg::CloseNotice);
            let undo = (!a.undo.is_empty() && !e.busy).then(|| cx.callback(|()| Msg::UndoNotice));
            let result = ui::notice(a.severity, a.title, &a.message, undo, Some(close));
            // A long one moves on its own: the list stays in sight.
            let result: View = if e.fixed_buttons() {
                ScrollViewer::new().max_height(180.0 * scale()).content(result).into()
            } else {
                result.into()
            };
            notices.push(keyed("result", result));
        }
        let selection = open_view.selection(self.page_view, e, cx).map(|s| {
            let clear = cx.callback(|()| Msg::ClearSelection);
            let mut buttons = vec![ui::button(tr!("cleanup.clearSelection"), !e.busy, ButtonStyle::Default, clear)];
            buttons.extend(s.actions);
            ui::selection_bar(s.count, s.note.as_deref(), buttons, &layout)
        });
        // With the menu closed, the search box is out of sight, unless the view has its own.
        if !e.query.trim().is_empty() && !layout.menu_open && page_view.search.is_none() {
            let clear = Button::new()
                .on_click(cx.callback(|()| Msg::Search(String::new())))
                .content(paragraph(tr!("common.clearSearch")));
            let text = paragraph(tr!("common.filtering", text = e.query.trim()));
            notices.push(keyed("filter", ui::frame(ui::beside(text, Some(clear.into()), layout.stacked()))));
        }
        let typed = cx.callback(|t: Rc<str>| Msg::Search(t.to_string()));
        let search_box = move |hint: &str| {
            AutoSuggestBox::new()
                .placeholder_text(hint)
                .query_icon(Icon::symbol(Symbol::Find))
                .text(&e.query)
                .on_text_changed(typed.clone())
        };
        let controls = open_view.buttons(self.page_view, e, cx);
        let around = Thickness::new(0.0, 12.0, 0.0, 8.0);
        let actions: View = match page_view.search {
            Some(hint) => {
                let own = search_box(tr!(hint)).element_ref(&self.page_search).automation_name(tr!(hint));
                ui::search_row(own, controls, layout.content).margin(around).into()
            }
            None => flow(controls, layout.content).margin(around).into(),
        };
        // Same margin WinUI gives the title at each width, so that they line up.
        let margin = |top, bottom| Thickness::new(layout.margin, top, layout.margin, bottom);
        // No wider than what is easy to read across.
        let column = || match layout.widest() {
            true => StackPanel::new().width(layout.content).horizontal_alignment(HorizontalAlignment::Left),
            false => StackPanel::new(),
        };
        let selection = if e.fixed_selection() {
            selection.map(|s| {
                Border::new()
                    .background(ThemeBrush::CardBackground)
                    .border_brush(ThemeBrush::CardStroke)
                    .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                    .padding(margin(12.0, 12.0))
                    .content(column().children((s,)))
            })
        } else {
            notices.extend(selection.map(|s| keyed("selection", s)));
            None
        };
        let above = column().children((
            paragraph(tr!(page_view.description)),
            actions,
            StackPanel::new().spacing(4.0).keyed_children(notices),
        ));
        let list = column().spacing(4.0).keyed_children(open_view.list(self.page_view, e, cx));
        // What is being done stays in sight, even where the buttons move with the list.
        let gap = if e.fixed_buttons() { 0.0 } else { 8.0 };
        let working = working.map(|w| w.margin(margin(gap, 8.0)));
        // Each view starts from its top.
        let key = page_view.key;
        let page = if e.fixed_buttons() {
            let list = ScrollViewer::new().grid_row(3).content(list.margin(margin(0.0, 32.0)));
            let mut rows = vec![keyed("above", above.margin(margin(4.0, 4.0)))];
            rows.extend(working.map(|w| keyed("working", w.grid_row(1))));
            rows.push(keyed("line", Border::new().grid_row(2).height(1.0).background(ThemeBrush::CardStroke)));
            // Before the list, so that the keyboard gets there without going through all of it.
            rows.extend(selection.map(|s| keyed("selection", s.grid_row(4))));
            rows.push(keyed(format!("list-{key}"), list));
            Grid::new()
                .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto, GridLength::STAR, GridLength::Auto])
                .keyed_children(rows)
        } else {
            let all = StackPanel::new().margin(margin(4.0, 32.0)).children((above, list));
            let mut rows: Vec<_> = working.map(|w| keyed("working", w)).into_iter().collect();
            rows.extend(selection.map(|s| keyed("selection", s.grid_row(2))));
            rows.push(keyed(format!("page-{key}"), ScrollViewer::new().grid_row(1).content(all)));
            Grid::new().rows([GridLength::Auto, GridLength::STAR, GridLength::Auto]).keyed_children(rows)
        };
        let dialog = self.pages.iter().find_map(|p| p.review(&self.environment, cx));
        // A dialog without a title of its own has no name for a screen reader.
        let title = dialog.as_ref().and_then(|d| d.unnamed.clone());
        let search = self.search.clone();
        cx.use_effect("dialog", title.clone(), move || {
            if let Some(title) = title {
                let _ = search.request_notification(announcement(title));
            }
            None
        });
        // The button of WinUI that opens the menu cannot grow. With larger text, there is another over its place.
        let own_button = scale() > 1.0;
        // Without its button, WinUI moves the title over the place it had.
        let title_margin = if own_button && layout.floating { 40.0 } else { 0.0 };
        let above_menu = if own_button { ui::menu_button_height() } else { 0.0 };
        let (menu, last) = self.menu();
        let nav = NavigationView::new()
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .pane_display_mode(if layout.floating {
                NavigationViewPaneDisplayMode::LeftMinimal
            } else {
                NavigationViewPaneDisplayMode::Left
            })
            .is_pane_open(layout.menu_open)
            .open_pane_length(layout.menu_width)
            .always_show_header(true)
            .header(page_title(tr!(page_view.title)).margin(Thickness::new(title_margin, 0.0, 0.0, 0.0)))
            .pane_header(
                search_box(tr!("common.search"))
                    .element_ref(&self.search)
                    .automation_name(tr!("common.searchList"))
                    .margin(Thickness::new(12.0, 8.0 + above_menu, 12.0, 8.0)),
            )
            .menu_items(menu)
            .footer_menu_items(last)
            .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navigate(t.map(|t| t.to_string()))))
            .content(page);
        // The controls only take a new text size when they are created.
        let drawing = e.drawing;
        let nav = nav.is_pane_toggle_button_visible(!own_button).on_is_pane_open_changed(cx.callback(Msg::MenuOpen));
        let nav_view = nav.content_dialog(dialog.map_or_else(|| ContentDialog::new().is_open(false), |d| d.view));
        let mut rows = vec![keyed(format!("drawing-{drawing}"), nav_view)];
        if own_button {
            rows.push(keyed("menu-button", ui::menu_button(layout.menu_open, cx.callback(|()| Msg::ToggleMenu))));
        }
        let content = Grid::new().keyed_children(rows);
        let (find, refresh) = (cx.callback(|()| Msg::Find), cx.callback(|()| Msg::Refresh));
        let shortcuts = RoutedCallback::new(move |k: KeyEventInfo| {
            const F: VirtualKey = VirtualKey(0x46);
            const F5: VirtualKey = VirtualKey(0x74);
            match (k.key, k.modifiers) {
                (F, InputModifiers::CONTROL) => find.call(()),
                (F5, InputModifiers::NONE) => refresh.call(()),
                _ => return false,
            }
            true
        });
        cx.window_frame(tr!("app.name"), Border::new().on_preview_key_down(shortcuts).content(content))
    }
}
