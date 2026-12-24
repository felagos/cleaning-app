//! El armazón de la ventana: menú, avisos y cuadros de revisión. No sabe qué hace cada página.

use crate::encargo::{Aviso, Entorno};
use crate::paginas::{self, Grupo, PaginaViva, Vista, parrafo};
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

const NOMBRE: &str = "Limpiador de Windows";

pub enum Msg {
    /// Acción de una página, que se identifica por su tipo.
    Pagina(TypeId, Box<dyn Any + Send>),
    Leido(Vec<Msg>),
    Terminado(Aviso, Vec<Msg>),
    CerrarAviso,
    Actualizar,
    Navegar(Option<String>),
    Buscar(String),
    Modo(Option<usize>),
    Ancho(bool),
    IconoPuesto,
}

pub struct Principal {
    paginas: Vec<Box<dyn PaginaViva>>,
    /// Clave de la vista abierta.
    vista: &'static str,
    entorno: Entorno,
    estrecha: bool,
}

/// Pone en la ventana el icono incrustado en el ejecutable, con el tamaño que pide cada uso.
fn poner_icono(ventana: HWND) {
    // SAFETY: la ventana es válida durante la llamada y Windows gestiona los iconos compartidos.
    unsafe {
        let Ok(modulo) = GetModuleHandleW(PCWSTR::null()) else { return };
        let ppp = GetDpiForWindow(ventana);
        for (uso, medida) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let lado = GetSystemMetricsForDpi(medida, ppp);
            let recurso = PCWSTR(std::ptr::without_provenance(1));
            if let Ok(icono) = LoadImageW(Some(modulo.into()), recurso, IMAGE_ICON, lado, lado, LR_SHARED) {
                SendMessageW(ventana, WM_SETICON, Some(WPARAM(uso as usize)), Some(LPARAM(icono.0 as isize)));
            }
        }
    }
}

fn elemento_de_menu(clave: &str, titulo: &str, glifo: &str) -> NavigationViewItem {
    NavigationViewItem::new().tag(clave).icon(Icon::font(glifo)).content(titulo)
}

impl Principal {
    fn leer(&mut self, cx: &ComponentContext<Self>) {
        for p in &mut self.paginas {
            p.esperar();
        }
        let lectores = self.entorno.lectores.clone();
        // La tarea se entrega sola; no hace falta poder cancelarla.
        let _ = cx.spawn_background(move |_| Msg::Leido(lectores.iter().filter_map(|l| l()).collect()));
    }

    fn abierta(&self) -> (&dyn PaginaViva, Vista) {
        self.paginas
            .iter()
            .find_map(|p| Some((&**p, p.vistas().into_iter().find(|v| v.clave == self.vista)?)))
            .expect("la vista abierta sale siempre de las páginas")
    }

    fn menu(&self) -> Vec<View> {
        let mut menu: Vec<View> = Vec::new();
        let mut grupo: Option<(&Grupo, Vec<View>)> = None;
        let cerrar = |g: Option<(&Grupo, Vec<View>)>, menu: &mut Vec<View>| {
            if let Some((g, hijos)) = g {
                let item = elemento_de_menu(g.clave, g.titulo, g.glifo);
                menu.push(item.selects_on_invoked(false).is_expanded(true).menu_items(hijos).into());
            }
        };
        for v in self.paginas.iter().flat_map(|p| p.vistas()) {
            let item: View =
                elemento_de_menu(v.clave, v.titulo, v.glifo).is_selected(self.vista == v.clave).into();
            // Las vistas seguidas del mismo grupo van juntas.
            match (v.grupo, &mut grupo) {
                (Some(g), Some((actual, hijos))) if g == *actual => hijos.push(item),
                (Some(g), _) => cerrar(grupo.replace((g, vec![item])), &mut menu),
                (None, _) => {
                    cerrar(grupo.take(), &mut menu);
                    menu.push(item);
                }
            }
        }
        cerrar(grupo, &mut menu);
        menu
    }
}

impl Component for Principal {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let paginas = paginas::todas();
        let mut yo = Self {
            vista: paginas[0].vistas()[0].clave,
            entorno: Entorno { lectores: paginas.iter().map(|p| p.lector()).collect(), ..Default::default() },
            paginas,
            estrecha: false,
        };
        yo.leer(cx);
        // Sin ventana solo se perdería el icono; la aplicación funciona igual.
        let _ = cx.run_window(|ventana| {
            poner_icono(HWND(ventana.as_raw()));
            Msg::IconoPuesto
        });
        yo
    }

    fn update(&mut self, msg: Msg, cx: &ComponentContext<Self>) {
        match msg {
            Msg::Pagina(tipo, accion) => {
                if let Some(p) = self.paginas.iter_mut().find(|p| p.tipo() == tipo) {
                    p.actualizar(accion, &mut self.entorno, cx);
                }
            }
            Msg::Leido(lecturas) => lecturas.into_iter().for_each(|m| self.update(m, cx)),
            Msg::Terminado(aviso, lecturas) => {
                self.entorno.ocupado = false;
                self.entorno.aviso = Some(aviso);
                lecturas.into_iter().for_each(|m| self.update(m, cx));
                for p in &mut self.paginas {
                    p.tras_un_cambio(cx);
                }
            }
            Msg::CerrarAviso => self.entorno.aviso = None,
            Msg::Actualizar => self.leer(cx),
            Msg::Navegar(clave) => {
                let mut vistas = self.paginas.iter().flat_map(|p| p.vistas());
                let nueva = vistas.find(|v| Some(v.clave) == clave.as_deref()).map(|v| v.clave);
                // El resultado de una página no tiene sentido en otra.
                if let Some(v) = nueva.filter(|v| *v != self.vista) {
                    self.vista = v;
                    self.entorno.aviso = None;
                }
            }
            Msg::Buscar(texto) => self.entorno.busqueda = texto,
            Msg::Modo(i) => self.entorno.avanzado = i == Some(1),
            Msg::Ancho(estrecha) => self.estrecha = estrecha,
            Msg::IconoPuesto => {}
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new()
                .backdrop(SystemBackdrop::Mica)
                .client_size(1120.0, 760.0)
                .constraints(WindowConstraints {
                    min_width: Some(480.0),
                    min_height: Some(400.0),
                    ..Default::default()
                }),
        );

        let (abierta, vista) = self.abierta();
        let mut avisos = Vec::new();
        if self.entorno.ocupado {
            avisos.push(keyed(
                "ocupado",
                InfoBar::new()
                    .severity(InfoBarSeverity::Informational)
                    .is_closable(false)
                    .is_open(true)
                    .title("Trabajando")
                    .message("Acepta el permiso de administrador si Windows lo pide. Puede tardar unos segundos, o más si hay muchos archivos."),
            ));
        }
        if let Some(a) = &self.entorno.aviso {
            avisos.push(keyed(
                "resultado",
                InfoBar::new()
                    .severity(a.gravedad)
                    .is_open(true)
                    .title(a.titulo)
                    .message(&a.mensaje)
                    .on_closed(cx.callback(|()| Msg::CerrarAviso)),
            ));
        }
        if let Some(texto) = abierta.aviso(&self.entorno) {
            avisos.push(keyed(
                "pagina",
                InfoBar::new().severity(InfoBarSeverity::Informational).is_closable(false).is_open(true).message(texto),
            ));
        }
        let acciones = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .margin(Thickness::new(0.0, 12.0, 0.0, 8.0))
            .children(abierta.botones(self.vista, &self.entorno, cx));
        // Mismo margen que aplica WinUI al título en cada ancho, para que queden alineados.
        let lateral = if self.estrecha { 16.0 } else { 56.0 };
        let pagina = ScrollViewer::new().content(
            StackPanel::new().margin(Thickness::new(lateral, 4.0, lateral, 32.0)).children((
                parrafo(vista.descripcion),
                acciones,
                StackPanel::new().spacing(4.0).keyed_children(avisos),
                StackPanel::new().spacing(4.0).keyed_children(abierta.lista(self.vista, &self.entorno, cx)),
            )),
        );
        let cuadro = self.paginas.iter().find_map(|p| p.revision(cx));
        let nav = NavigationView::new()
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .open_pane_length(280.0)
            .always_show_header(true)
            .header(
                TextBlock::new()
                    .text(vista.titulo)
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level1),
            )
            .pane_header(
                AutoSuggestBox::new()
                    .placeholder_text("Buscar")
                    .automation_name("Buscar en la lista")
                    .query_icon(Icon::symbol(Symbol::Find))
                    .text(&self.entorno.busqueda)
                    .margin(Thickness::xy(12.0, 8.0))
                    .on_text_changed(cx.callback(|t: Rc<str>| Msg::Buscar(t.to_string()))),
            )
            .menu_items(self.menu())
            .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navegar(t.map(|t| t.to_string()))))
            .on_display_mode_changed(
                cx.callback(|m: NavigationViewDisplayMode| Msg::Ancho(matches!(m, NavigationViewDisplayMode::Minimal))),
            )
            .content(pagina)
            .content_dialog(cuadro.unwrap_or_else(|| ContentDialog::new().is_open(false)));
        cx.window_frame(NOMBRE, nav)
    }
}
