//! Prueba técnica: ¿se puede construir la pantalla principal con WinUI 3 desde Rust?
//!
//! Todos los datos son de ejemplo. No lee ni modifica servicios, tareas ni registro.

#![windows_subsystem = "windows"]

use std::rc::Rc;
use windows_reactor::*;

#[derive(Clone, Copy, PartialEq)]
enum Categoria {
    Servicios,
    Telemetria,
    Ia,
}

impl Categoria {
    const TODAS: [Self; 3] = [Self::Servicios, Self::Telemetria, Self::Ia];

    fn tag(self) -> &'static str {
        match self {
            Self::Servicios => "servicios",
            Self::Telemetria => "telemetria",
            Self::Ia => "ia",
        }
    }

    fn titulo(self) -> &'static str {
        match self {
            Self::Servicios => "Servicios",
            Self::Telemetria => "Telemetría",
            Self::Ia => "Funciones de IA",
        }
    }

    fn icono(self) -> &'static str {
        match self {
            Self::Servicios => "\u{E713}",
            Self::Telemetria => "\u{E9D9}",
            Self::Ia => "\u{E99A}",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Estado {
    Activo,
    Detenido,
    Desactivado,
}

impl Estado {
    const TODOS: [Self; 3] = [Self::Activo, Self::Detenido, Self::Desactivado];

    fn grupo(self) -> &'static str {
        match self {
            Self::Activo => "Activos",
            Self::Detenido => "Detenidos",
            Self::Desactivado => "Desactivados",
        }
    }

    fn texto(self) -> &'static str {
        match self {
            Self::Activo => "Activo",
            Self::Detenido => "Detenido",
            Self::Desactivado => "Desactivado",
        }
    }
}

struct Elemento {
    id: &'static str,
    categoria: Categoria,
    nombre: &'static str,
    resumen: &'static str,
    pierdes: &'static str,
    riesgo_bajo: bool,
    estado: Estado,
    marcado: bool,
}

#[rustfmt::skip]
fn ejemplos() -> Vec<Elemento> {
    use Categoria::*;
    use Estado::*;
    let e = |id, categoria, nombre, resumen, pierdes, riesgo_bajo, estado| Elemento {
        id, categoria, nombre, resumen, pierdes, riesgo_bajo, estado, marcado: false,
    };
    vec![
        e("StiSvc", Servicios, "Escáneres y cámaras antiguas", "Importa imágenes desde un escáner.", "No podrás escanear desde Windows.", true, Activo),
        e("TrkWks", Servicios, "Seguimiento de accesos directos", "Repara accesos a archivos que cambian de sitio.", "Algunos accesos directos dejarán de repararse solos.", true, Activo),
        e("PhoneSvc", Servicios, "Enlace con el teléfono", "Gestiona el estado de las llamadas.", "Las funciones de llamadas pueden dejar de funcionar.", false, Activo),
        e("MapsBroker", Servicios, "Mapas sin conexión", "Actualiza los mapas descargados.", "Los mapas descargados no se actualizarán.", true, Detenido),
        e("InventorySvc", Telemetria, "Inventario y compatibilidad", "Recoge datos de apps y compatibilidad.", "Habrá menos avisos de compatibilidad antes de actualizar.", false, Activo),
        e("WerSvc", Telemetria, "Informes de errores", "Envía información cuando una app falla.", "Los fallos no se enviarán a Microsoft.", true, Detenido),
        e("DiagTrack", Telemetria, "Datos de diagnóstico", "Recopila y envía datos de uso.", "Se dejarán de enviar datos por este servicio.", true, Desactivado),
        e("Recall", Ia, "Recall", "Guarda capturas para buscar en tu actividad.", "No podrás buscar en capturas anteriores.", true, Desactivado),
        e("PaintCocreator", Ia, "IA de Paint", "Genera y edita imágenes con IA.", "Las funciones de IA de Paint no estarán disponibles.", true, Activo),
    ]
}

enum Msg {
    Navegar(Option<Rc<str>>),
    Buscar(Rc<str>),
    Modo(Option<usize>),
    Marcar(&'static str, bool),
    Revisar,
    Cerrar(ContentDialogResult),
}

struct Principal {
    categoria: Categoria,
    busqueda: Rc<str>,
    avanzado: bool,
    revisando: bool,
    elementos: Vec<Elemento>,
}

impl Principal {
    fn visible(&self, e: &Elemento) -> bool {
        let q = self.busqueda.to_lowercase();
        e.categoria == self.categoria
            && (self.avanzado || e.riesgo_bajo)
            && (q.is_empty()
                || e.nombre.to_lowercase().contains(&q)
                || (self.avanzado && e.id.to_lowercase().contains(&q)))
    }

    fn tarjeta(&self, e: &Elemento, cx: &ViewContext<Self>) -> KeyedView {
        let id = e.id;
        let casilla = CheckBox::new()
            .is_checked(e.marcado)
            .is_enabled(e.estado != Estado::Desactivado)
            .automation_name(format!("Desactivar {}", e.nombre))
            .min_width(0.0)
            .on_is_checked_changed(cx.callback(move |v: Option<bool>| Msg::Marcar(id, v == Some(true))));
        let estado = if e.marcado { "Se desactivará" } else { e.estado.texto() };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                casilla,
                StackPanel::new().grid_column(1).children((
                    TextBlock::new().text(e.nombre).text_wrapping(TextWrapping::Wrap),
                    TextBlock::new().text(e.resumen).font_size(12.0).text_wrapping(TextWrapping::Wrap),
                )),
                TextBlock::new()
                    .text(estado)
                    .grid_column(2)
                    .vertical_alignment(VerticalAlignment::Center),
            ));
        let mut detalle = vec![
            dato("Qué pierdes", e.pierdes),
            dato("Riesgo", if e.riesgo_bajo { "Bajo" } else { "Medio: revísalo antes" }),
            dato("Cómo volver atrás", "Desde Historial, con el estado que tenía antes."),
        ];
        if self.avanzado {
            detalle.push(dato("Nombre técnico", e.id));
        }
        keyed(
            e.id,
            Expander::new()
                .automation_name(e.nombre)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).children(detalle)),
        )
    }
}

fn dato(titulo: &str, texto: &str) -> View {
    StackPanel::new()
        .children((
            TextBlock::new().text(titulo).font_weight(FontWeight::SEMI_BOLD),
            TextBlock::new().text(texto).text_wrapping(TextWrapping::Wrap),
        ))
        .into()
}

impl Component for Principal {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), _: &ComponentContext<Self>) -> Self {
        Self {
            categoria: Categoria::Servicios,
            busqueda: Rc::from(""),
            avanzado: false,
            revisando: false,
            elementos: ejemplos(),
        }
    }

    fn update(&mut self, msg: Msg, _: &ComponentContext<Self>) {
        match msg {
            Msg::Navegar(tag) => {
                let destino = Categoria::TODAS.into_iter().find(|c| Some(c.tag()) == tag.as_deref());
                if let Some(c) = destino {
                    self.categoria = c;
                }
            }
            Msg::Buscar(texto) => self.busqueda = texto,
            Msg::Modo(i) => self.avanzado = i == Some(1),
            Msg::Marcar(id, v) => {
                if let Some(e) = self.elementos.iter_mut().find(|e| e.id == id) {
                    e.marcado = v;
                }
            }
            Msg::Revisar => self.revisando = true,
            Msg::Cerrar(resultado) => {
                self.revisando = false;
                if resultado == ContentDialogResult::Primary {
                    // Solo cambia el ejemplo en memoria.
                    for e in self.elementos.iter_mut().filter(|e| e.marcado) {
                        e.estado = Estado::Desactivado;
                        e.marcado = false;
                    }
                }
            }
        }
    }

    fn view(&self, _: &(), cx: &mut ViewContext<Self>) -> View {
        cx.window_visuals(
            WindowVisuals::new()
                .backdrop(SystemBackdrop::Mica)
                .client_size(1120.0, 720.0)
                .constraints(WindowConstraints {
                    min_width: Some(480.0),
                    min_height: Some(400.0),
                    ..Default::default()
                }),
        );

        let marcados: Vec<_> = self.elementos.iter().filter(|e| e.marcado).collect();
        let ocultos = marcados.iter().filter(|e| !self.avanzado && !e.riesgo_bajo).count();
        let boton = match marcados.len() {
            0 => "Revisar cambios".to_string(),
            1 => "Revisar 1 cambio".to_string(),
            n => format!("Revisar {n} cambios"),
        };

        let mut lista = Vec::new();
        for estado in Estado::TODOS {
            let grupo: Vec<_> = self
                .elementos
                .iter()
                .filter(|e| e.estado == estado && self.visible(e))
                .collect();
            if grupo.is_empty() {
                continue;
            }
            lista.push(keyed(
                estado.grupo(),
                TextBlock::new()
                    .text(estado.grupo())
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .margin(Thickness::new(0.0, 16.0, 0.0, 4.0)),
            ));
            lista.extend(grupo.into_iter().map(|e| self.tarjeta(e, cx)));
        }
        if lista.is_empty() {
            lista.push(keyed(
                "vacio",
                TextBlock::new()
                    .text("Ningún elemento coincide. Cambia la búsqueda o usa el modo avanzado.")
                    .text_wrapping(TextWrapping::Wrap)
                    .margin(Thickness::xy(0.0, 24.0)),
            ));
        }

        let acciones = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .margin(Thickness::new(0.0, 12.0, 0.0, 0.0))
            .children((
                ComboBox::new()
                    .automation_name("Modo")
                    .items_source(["Modo sencillo", "Modo avanzado"])
                    .selected_index(usize::from(self.avanzado))
                    .on_selection_changed(cx.callback(Msg::Modo)),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .is_enabled(!marcados.is_empty())
                    .on_click(cx.callback(|()| Msg::Revisar))
                    .content(boton),
            ));
        let aviso = InfoBar::new()
            .severity(InfoBarSeverity::Informational)
            .is_closable(false)
            .is_open(ocultos > 0)
            .message(if ocultos == 1 {
                "Hay 1 cambio pendiente que solo se ve en el modo avanzado.".to_string()
            } else {
                format!("Hay {ocultos} cambios pendientes que solo se ven en el modo avanzado.")
            });

        let pagina = ScrollViewer::new().content(
            StackPanel::new()
                .max_width(1000.0)
                .margin(Thickness::new(56.0, 8.0, 56.0, 32.0))
                .children((
                    TextBlock::new()
                        .text("Prueba técnica con datos de ejemplo. No cambia nada en tu equipo.")
                        .text_wrapping(TextWrapping::Wrap),
                    acciones,
                    aviso,
                    StackPanel::new().spacing(4.0).keyed_children(lista),
                )),
        );

        let menu: Vec<View> = Categoria::TODAS
            .into_iter()
            .map(|c| {
                NavigationViewItem::new()
                    .tag(c.tag())
                    .icon(Icon::font(c.icono()))
                    .is_selected(c == self.categoria)
                    .content(c.titulo())
                    .into()
            })
            .collect();

        let resumen: Vec<View> = marcados.iter().map(|e| dato(e.nombre, e.pierdes)).collect();
        let dialogo = ContentDialog::new()
            .title("Revisar cambios")
            .primary_button_text("Aplicar en el ejemplo")
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Close)
            .is_open(self.revisando)
            .on_closed(cx.callback(Msg::Cerrar))
            .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(resumen)));

        let nav = NavigationView::new()
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .always_show_header(true)
            .header(
                TextBlock::new()
                    .text(self.categoria.titulo())
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level1),
            )
            .open_pane_length(280.0)
            .pane_header(
                AutoSuggestBox::new()
                    .placeholder_text("Buscar")
                    .automation_name("Buscar en la lista")
                    .query_icon(Icon::symbol(Symbol::Find))
                    .text(self.busqueda.as_ref())
                    .margin(Thickness::xy(12.0, 8.0))
                    .on_text_changed(cx.callback(Msg::Buscar)),
            )
            .menu_items(menu)
            .on_selected_tag_changed(cx.callback(Msg::Navegar))
            .content(pagina)
            .content_dialog(dialogo);
        cx.window_frame("Prueba WinUI 3", nav)
    }
}

fn main() {
    if let Err(error) = App::run_component::<Principal>(()) {
        // Sin consola visible, el motivo del fallo queda junto al ejecutable.
        let _ = std::fs::write("error-arranque.txt", format!("{error:?}"));
        std::process::exit(1);
    }
}
