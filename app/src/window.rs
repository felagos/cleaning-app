//! The window frame: menu, notices and review dialogs. It does not know what each page does.

use crate::machine::UserPreferences;
use crate::native;
use crate::pages::{self, DynPage, Group, PageView, Review};
use crate::request::{Environment, Notice};
use crate::ui::{self, Look, page_title, paragraph, scale};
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
    /// What was read, or several things at once.
    Several(Vec<Msg>),
    Finished(Notice, Vec<Msg>),
    CloseNotice,
    /// Undo what the notice says was done.
    UndoNotice,
    Refresh,
    ClearSelection,
    Navigate(Option<String>),
    Search(String),
    ClearSearch,
    /// Select what the open view can select at once.
    SelectMany,
    Placed(WindowPlacement),
    Scheme(ColorScheme),
    /// The user closes the window while something is being done.
    AskToClose,
    Close(ContentDialogResult),
    Resize(WindowSize),
    /// The menu opened or closed, for whatever reason.
    MenuOpen(bool),
    ToggleMenu,
    /// Go to the search box of the view, if it has one.
    Find,
    IconSet,
    /// What had the keyboard was created again and is already on the screen.
    RestoreFocus,
}

pub struct MainWindow {
    pages: Vec<Box<dyn DynPage>>,
    /// Key of the open view.
    page_view: &'static str,
    environment: Environment,
    /// The button of the menu, always present: results are announced from it.
    menu_button: ElementRef<Button>,
    /// The search box of the open view, if it has one.
    search: ElementRef<AutoSuggestBox>,
    restoring: Option<ComponentTimer>,
    /// Where the window was the last time.
    placement: Option<WindowPlacement>,
    scheme: ColorScheme,
    /// The question about closing the window is open.
    closing: bool,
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

fn closing_question(answer: Callback<ContentDialogResult>) -> Review {
    let body = vec![paragraph(tr!("closing.detail")).into(), paragraph(tr!("closing.elevated")).into()];
    pages::question(tr!("closing.title"), tr!("closing.close"), tr!("closing.wait"), false, body, answer)
}

fn menu_item(key: &str, title: &str, glyph: &str) -> NavigationViewItem {
    NavigationViewItem::new().tag(key).icon(Icon::font(glyph)).content(title)
}

impl MainWindow {
    fn load_all(&mut self, cx: &ComponentContext<Self>) {
        for p in &mut self.pages {
            p.wait_for_data();
        }
        self.environment.reload(cx);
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
        for (i, v) in self.pages.iter().flat_map(|p| p.page_views()).enumerate() {
            // The first one leaves room for the button of the menu. The header of the menu would, but not when folded.
            let top = if i == 0 { ui::menu_button_height() } else { 0.0 };
            let item = menu_item(v.key, tr!(v.title), v.glyph).is_selected(self.page_view == v.key);
            let item: View = item.margin(Thickness::new(0.0, top, 0.0, 0.0)).into();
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
            menu_button: ElementRef::new(),
            search: ElementRef::new(),
            restoring: None,
            placement: UserPreferences::of_this_user()
                .window()
                .filter(|([_, _, width, height], _)| (100..20_000).contains(width) && (100..20_000).contains(height))
                .map(|([x, y, width, height], maximized)| WindowPlacement { x, y, width, height, maximized }),
            scheme: ColorScheme::default(),
            closing: false,
        };
        this.environment.page = this.page_view;
        this.load_all(cx);
        // Without a window only the icon would be lost; the application works the same.
        let _ = cx.run_window(|window| {
            set_icon(HWND(window.as_raw()));
            native::watch_closing(HWND(window.as_raw()));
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
            Msg::Several(all) => all.into_iter().for_each(|m| self.update(m, cx)),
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
                if self.environment.visible_notice().is_some() && !self.environment.busy {
                    let undo = self.environment.notice.as_mut().map(|n| std::mem::take(&mut n.undo));
                    self.environment.undo(undo.unwrap_or_default(), cx);
                }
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
                // The button that had the keyboard is gone.
                let _ = self.search.request_focus();
            }
            Msg::Navigate(key) => {
                let mut page_views = self.pages.iter().flat_map(|p| p.page_views());
                let found = page_views.find(|v| Some(v.key) == key.as_deref()).map(|v| v.key);
                if let Some(v) = found.filter(|v| *v != self.page_view) {
                    self.page_view = v;
                    self.environment.page = v;
                    self.environment.query.clear();
                }
            }
            Msg::Search(text) => self.environment.query = text,
            Msg::ClearSearch => {
                self.environment.query.clear();
                // The button that had the keyboard is gone.
                let _ = self.search.request_focus();
            }
            Msg::SelectMany => {
                let key = self.page_view;
                if let Some(p) = self.pages.iter_mut().find(|p| p.page_views().iter().any(|v| v.key == key)) {
                    p.select_many(key, &self.environment);
                }
            }
            Msg::Placed(p) => {
                UserPreferences::of_this_user().save_window([p.x, p.y, p.width, p.height], p.maximized);
            }
            Msg::Scheme(scheme) => self.scheme = scheme,
            Msg::AskToClose => self.closing = true,
            Msg::Close(answer) => {
                self.closing = false;
                if answer == ContentDialogResult::Primary {
                    let _ = cx.close_window();
                }
            }
            Msg::Resize(size) => {
                self.environment.width = size.width;
                self.environment.height = size.height;
                self.environment.settled = true;
            }
            Msg::MenuOpen(open) => self.environment.open_menu(open),
            Msg::ToggleMenu => self.environment.open_menu(!self.environment.layout().menu_open),
            Msg::Find => {
                let _ = self.search.request_focus();
            }
            Msg::IconSet => {}
            Msg::RestoreFocus => {
                self.restoring = None;
                self.environment.settled = true;
                let _ = self.environment.focus.request_focus();
            }
        }
        // It ended on its own: there is nothing left to ask about.
        self.closing &= self.environment.busy;
        if self.environment.drawing != drawing {
            // An element only accepts the keyboard once it is laid out.
            self.restoring = Some(cx.set_timeout(Duration::from_millis(100), Msg::RestoreFocus));
        }
        if let Some(text) = self.environment.announcement.take() {
            let _ = self.menu_button.request_notification(announcement(text));
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        ui::set_look(match self.scheme {
            _ if native::high_contrast() => Look::Contrast,
            ColorScheme::Light => Look::Light,
            ColorScheme::Dark => Look::Dark,
        });
        native::before_closing(self.environment.busy, cx.callback(|()| Msg::AskToClose));
        let visuals = WindowVisuals::new();
        cx.window_visuals(
            match self.placement {
                Some(p) => visuals.initial_placement(p),
                None => visuals,
            }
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
        cx.on_window_placement(cx.callback(Msg::Placed));
        cx.on_color_scheme(cx.callback(Msg::Scheme));

        let e = &self.environment;
        let layout = e.layout();
        let (open_view, page_view) = self.open_view();
        let mut notices = Vec::new();
        let working = e.busy.then(|| {
            let stop = e.working.stop.as_ref().map(|s| s.action);
            let stop = stop.map(|action| cx.callback(move |()| action()));
            ui::working(&e.working, stop, layout.stacked())
        });
        if let Some(a) = e.visible_notice() {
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
            ui::selection_bar(&s.what, s.note.as_deref(), buttons, &layout)
        });
        let controls = open_view.buttons(self.page_view, e, cx);
        // Without controls, there is nothing to separate from the description.
        let empty = controls.is_empty() && page_view.search.is_none();
        let around = Thickness::new(0.0, if empty { 0.0 } else { 12.0 }, 0.0, 8.0);
        let search = page_view.search.map(|hint| {
            AutoSuggestBox::new()
                .placeholder_text(tr!(hint))
                .automation_name(tr!(hint))
                .query_icon(Icon::symbol(Symbol::Find))
                .text(&e.query)
                .element_ref(&self.search)
                .on_text_changed(cx.callback(|t: Rc<str>| Msg::Search(t.to_string())))
        });
        let actions = ui::search_row(search, controls, layout.content).margin(around);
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
        let dialog = match self.closing {
            true => Some(closing_question(cx.callback(Msg::Close))),
            false => self.pages.iter().find_map(|p| p.review(&self.environment, cx)),
        };
        // A dialog without a title of its own has no name for a screen reader.
        let title = dialog.as_ref().and_then(|d| d.unnamed.clone());
        let announcer = self.menu_button.clone();
        cx.use_effect("dialog", title.clone(), move || {
            if let Some(title) = title {
                let _ = announcer.request_notification(announcement(title));
            }
            None
        });
        // The button of WinUI that opens the menu cannot grow with the text, so there is another over its place.
        // Without it, WinUI moves the title up to where it was.
        let title_margin = if layout.floating { 40.0 } else { 0.0 };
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
            .menu_items(menu)
            .footer_menu_items(last)
            .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navigate(t.map(|t| t.to_string()))))
            .content(page);
        // The controls only take a new text size when they are created.
        let drawing = e.drawing;
        let nav = nav.is_pane_toggle_button_visible(false).on_is_pane_open_changed(cx.callback(Msg::MenuOpen));
        let nav_view = nav.content_dialog(dialog.map_or_else(|| ContentDialog::new().is_open(false), |d| d.view));
        let menu_button = ui::menu_button(layout.menu_open, cx.callback(|()| Msg::ToggleMenu));
        let rows = [
            keyed(format!("drawing-{drawing}"), nav_view),
            keyed("menu-button", menu_button.element_ref(&self.menu_button)),
        ];
        let content = Grid::new().keyed_children(rows);
        let send = cx.callback(|m: Msg| m);
        // With something typed, these keys belong to the search box.
        let typing = !e.query.is_empty();
        let can_undo = !typing && !e.busy && e.visible_notice().is_some_and(|n| !n.undo.is_empty());
        let idle = !e.busy;
        // In menu order, with what goes at its end last.
        let views = || self.pages.iter().flat_map(|p| p.page_views());
        let first = views().filter(|v| !v.at_the_end);
        let order: Vec<&str> = first.chain(views().filter(|v| v.at_the_end)).map(|v| v.key).collect();
        let shortcuts = RoutedCallback::new(move |k: KeyEventInfo| {
            const F5: VirtualKey = VirtualKey(0x74);
            const DIGITS: std::ops::RangeInclusive<u32> = 0x31..=0x39;
            send.call(match (k.key, k.modifiers) {
                (VirtualKey::F, InputModifiers::CONTROL) => Msg::Find,
                (F5, InputModifiers::NONE) => Msg::Refresh,
                (VirtualKey::ESCAPE, InputModifiers::NONE) if typing => Msg::ClearSearch,
                (VirtualKey::A, InputModifiers::CONTROL) if !typing && idle => Msg::SelectMany,
                (VirtualKey::Z, InputModifiers::CONTROL) if can_undo => Msg::UndoNotice,
                (VirtualKey(d), InputModifiers::CONTROL) if DIGITS.contains(&d) => {
                    let Some(key) = order.get((d - DIGITS.start()) as usize) else { return false };
                    Msg::Navigate(Some((*key).to_string()))
                }
                _ => return false,
            });
            true
        });
        cx.window_frame(tr!("app.name"), Border::new().on_preview_key_down(shortcuts).content(content))
    }
}
