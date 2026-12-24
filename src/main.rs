//! Ventana principal. Se ejecuta sin permisos: los cambios los hace otra copia de la aplicación
//! abierta como administrador (véase `elevacion`).

#![windows_subsystem = "windows"]

mod pagina_inicio;
mod pagina_limpieza;
mod pagina_registro;

use limpiador_windows::cambios::{self, AccionInicio, Entrada, Historial, Situacion};
use limpiador_windows::catalogo::{self, Categoria, Mecanismo, Riesgo};
use limpiador_windows::elevacion::{self, Fallo};
use limpiador_windows::inicio::{self, Programa};
use limpiador_windows::limpieza::Apartado;
use limpiador_windows::registro;
use limpiador_windows::sistema::{self, Estado, Lectura};
use pagina_inicio::Inicio;
use pagina_limpieza::{Accion, Limpieza};
use pagina_registro::{AccionRegistro, Registro};
use std::collections::HashSet;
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

const GRUPOS: [(Estado, &str, &str); 4] = [
    (Estado::Activo, "Activos", ""),
    (Estado::Detenido, "Detenidos", "No están en marcha, pero Windows puede iniciarlos cuando quiera."),
    (Estado::Desactivado, "Desactivados", ""),
    (Estado::SinDatos, "Sin datos", "Windows no ha permitido leer su estado."),
];

const HISTORIAL: &str = "historial";
const INICIO: &str = "inicio";
const REGISTRO: &str = "registro";

type Lecturas = Result<Vec<Lectura>, String>;
type Entradas = Result<Vec<Entrada>, String>;

struct Aviso {
    gravedad: InfoBarSeverity,
    titulo: &'static str,
    mensaje: String,
}

/// Página que se está viendo.
#[derive(Clone, Copy, PartialEq)]
enum Vista {
    Catalogo(Categoria),
    Inicio,
    Limpieza(Apartado),
    Registro,
    Historial,
}

const APARTADOS: [(Apartado, &str, &str, &str); 2] = [
    (Apartado::Archivos, "archivos", "Archivos", "\u{E8B7}"),
    (Apartado::Rastros, "rastros", "Rastros", "\u{E890}"),
];

enum Msg {
    Limpieza(Accion),
    Registro(AccionRegistro),
    RevisarDeshacer,
    DecidirDeshacer(ContentDialogResult),
    Leido(Lecturas, Entradas, Vec<Programa>),
    MarcarInicio(String, bool),
    RevisarInicio(AccionInicio),
    DecidirInicio(ContentDialogResult),
    Aplicar,
    Deshacer(Vec<String>),
    Terminado(Aviso, Lecturas, Entradas, Vec<Programa>),
    CerrarAviso,
    Actualizar,
    Navegar(Option<String>),
    Buscar(String),
    Modo(Option<usize>),
    Marcar(&'static str, bool),
    Revisar,
    CerrarRevision(ContentDialogResult),
    Ancho(bool),
    IconoPuesto,
}

enum Datos {
    Cargando,
    Listos(Vec<Lectura>),
    Fallo(String),
}

struct Principal {
    datos: Datos,
    historial: Entradas,
    /// Hay un encargo en marcha con permisos de administrador.
    ocupado: bool,
    aviso: Option<Aviso>,
    vista: Vista,
    inicio: Inicio,
    limpieza: Limpieza,
    registro: Registro,
    /// Se está revisando «Deshacer todo».
    deshaciendo: bool,
    limpieza_abierta: bool,
    busqueda: String,
    avanzado: bool,
    marcados: HashSet<&'static str>,
    revisando: bool,
    estrecha: bool,
}

fn icono(c: Categoria) -> Icon {
    Icon::font(match c {
        Categoria::Servicios => "\u{E713}",
        Categoria::Telemetria => "\u{E9D9}",
        Categoria::Ia => "\u{E99A}",
    })
}

/// Nombre de una entrada del historial. Lo que no es del catálogo guarda el suyo.
fn nombre_de(e: &Entrada) -> &str {
    match catalogo::buscar(&e.id) {
        Some(c) => c.nombre,
        None if e.nombre.is_empty() => &e.id,
        None => &e.nombre,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tarea {
    Desactivar,
    Quitar,
    Deshacer,
}

fn plural(n: usize, uno: &str, varios: &str) -> String {
    if n == 1 { format!("1 {uno}") } else { format!("{n} {varios}") }
}

/// Resume lo que quedó escrito en el historial, que es lo que de verdad ocurrió.
fn resumen(entradas: &Entradas, refs: &[String], tarea: Tarea) -> Aviso {
    let deshacer = tarea == Tarea::Deshacer;
    let entradas = match entradas {
        Ok(e) => e,
        Err(m) => {
            return Aviso { gravedad: InfoBarSeverity::Error, titulo: "No se pudo comprobar el resultado", mensaje: m.clone() };
        }
    };
    let (mut hechos, mut lineas) = (0, Vec::new());
    for e in entradas.iter().filter(|e| refs.contains(&e.referencia())) {
        let bien = e.situacion == if deshacer { Situacion::Deshecho } else { Situacion::Aplicado };
        hechos += usize::from(bien);
        let detalle = if bien { &e.nota } else { &e.error };
        if !bien || !detalle.is_empty() {
            lineas.push(format!("{}: {detalle}", nombre_de(e)));
        }
    }
    let fallos = refs.len().saturating_sub(hechos);
    let frase = match tarea {
        Tarea::Deshacer => plural(hechos, "elemento restaurado.", "elementos restaurados."),
        Tarea::Quitar => plural(hechos, "entrada quitada.", "entradas quitadas."),
        Tarea::Desactivar => format!(
            "{} Algunos ajustes se notan al reiniciar o volver a iniciar sesión.",
            plural(hechos, "elemento desactivado.", "elementos desactivados.")
        ),
    };
    lineas.insert(0, frase);
    let (gravedad, titulo) = match (fallos, deshacer) {
        (0, false) => (InfoBarSeverity::Success, "Cambios aplicados"),
        (0, true) => (InfoBarSeverity::Success, "Cambios deshechos"),
        _ => (InfoBarSeverity::Warning, "No se ha podido completar todo"),
    };
    Aviso { gravedad, titulo, mensaje: lineas.join("\n") }
}

fn encargo(hecho: Result<(), Fallo>, refs: &[String], tarea: Tarea) -> Msg {
    let entradas = Historial::del_equipo().leer();
    let aviso = match hecho {
        Ok(()) => resumen(&entradas, refs, tarea),
        Err(Fallo::Rechazado) => Aviso {
            gravedad: InfoBarSeverity::Informational,
            titulo: "No se ha cambiado nada",
            mensaje: "Hace falta aceptar el permiso de administrador para continuar.".into(),
        },
        Err(Fallo::Otro(m)) => {
            Aviso { gravedad: InfoBarSeverity::Error, titulo: "No se ha podido completar", mensaje: format!("{m} Consulta el historial para ver qué llegó a cambiar.") }
        }
    };
    Msg::Terminado(aviso, sistema::leer(), entradas, inicio::programas())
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

fn parrafo(texto: impl AsRef<str>) -> TextBlock {
    TextBlock::new().text(texto).text_wrapping(TextWrapping::Wrap)
}

fn dato(titulo: &str, texto: impl AsRef<str>) -> View {
    StackPanel::new()
        .children((
            parrafo(titulo).font_weight(FontWeight::SEMI_BOLD),
            parrafo(texto).is_text_selection_enabled(true),
        ))
        .into()
}

fn desactivable(l: &Lectura) -> bool {
    matches!(l.estado, Estado::Activo | Estado::Detenido)
}

impl Principal {
    fn leer(&mut self, cx: &ComponentContext<Self>) {
        self.datos = Datos::Cargando;
        // La tarea se entrega sola; no hace falta poder cancelarla.
        let _ = cx.spawn_background(|_| Msg::Leido(sistema::leer(), Historial::del_equipo().leer(), inicio::programas()));
    }

    fn recibir(&mut self, lecturas: Lecturas, historial: Entradas, programas: Vec<Programa>) {
        self.inicio.recibir(programas);
        self.historial = historial;
        self.datos = match lecturas {
            Ok(l) => {
                // Lo que ya no se puede desactivar deja de estar seleccionado.
                self.marcados.retain(|id| l.iter().any(|l| l.elemento.id == *id && desactivable(l)));
                Datos::Listos(l)
            }
            Err(m) => Datos::Fallo(m),
        };
    }

    fn buscar_restos(&mut self, cx: &ComponentContext<Self>) {
        self.registro.buscando = true;
        let _ = cx.spawn_background(|_| Msg::Registro(AccionRegistro::Encontrado(registro::analizar())));
    }

    fn actualizar_registro(&mut self, accion: AccionRegistro, cx: &ComponentContext<Self>) {
        match accion {
            AccionRegistro::Buscar => {
                self.aviso = None;
                self.buscar_restos(cx);
            }
            AccionRegistro::Encontrado(restos) => self.registro.recibir(restos),
            AccionRegistro::Marcar(id, true) => {
                self.registro.marcados.insert(id);
            }
            AccionRegistro::Marcar(id, false) => {
                self.registro.marcados.remove(&id);
            }
            AccionRegistro::MarcarSeccion(s, si) => self.registro.marcar_seccion(s, si),
            AccionRegistro::Revisar => self.registro.revisando = true,
            AccionRegistro::Decidir(resultado) => {
                self.registro.revisando = false;
                let ids: Vec<String> = self.registro.elegidos().iter().map(|r| r.id.clone()).collect();
                if resultado != ContentDialogResult::Primary || self.ocupado || ids.is_empty() {
                    return;
                }
                self.ocupado = true;
                self.aviso = None;
                let _ = cx.spawn_background(move |_| {
                    let operacion = cambios::nueva_operacion();
                    let refs: Vec<_> = ids.iter().map(|id| format!("{operacion}/{id}")).collect();
                    encargo(elevacion::pedir_restos(&operacion, &ids), &refs, Tarea::Quitar)
                });
            }
        }
    }

    /// Lista de lo que revertirá «Deshacer todo», para no hacerlo a ciegas.
    fn revision_deshacer(&self, cx: &ViewContext<Self>) -> ContentDialog {
        let entradas: Vec<_> = self.historial.iter().flatten().filter(|e| e.se_puede_deshacer()).collect();
        let mut cuerpo: Vec<View> =
            vec![parrafo("Todo esto volverá a estar como antes. Windows te pedirá permiso de administrador.").into()];
        cuerpo.extend(entradas.iter().map(|e| {
            let hecho = if e.quitado { "Quitado" } else { "Desactivado" };
            dato(nombre_de(e), format!("{hecho} el {}", sistema::fecha_local(e.fecha)))
        }));
        ContentDialog::new()
            .title("Deshacer todo")
            .primary_button_text(format!("Deshacer ({})", entradas.len()))
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Close)
            .is_open(true)
            .on_closed(cx.callback(Msg::DecidirDeshacer))
            .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(cuerpo)))
    }

    fn deshacibles(&self) -> Vec<String> {
        self.historial.iter().flatten().filter(|e| e.se_puede_deshacer()).map(Entrada::referencia).collect()
    }

    fn lecturas(&self) -> &[Lectura] {
        match &self.datos {
            Datos::Listos(l) => l,
            _ => &[],
        }
    }

    fn en_modo(&self, l: &Lectura) -> bool {
        self.avanzado || l.elemento.riesgo == Riesgo::Bajo
    }

    fn visible(&self, l: &Lectura) -> bool {
        let q = self.busqueda.trim().to_lowercase();
        let contiene = |t: &str| t.to_lowercase().contains(&q);
        self.vista == Vista::Catalogo(l.elemento.categoria)
            && self.en_modo(l)
            && (q.is_empty()
                || contiene(l.elemento.nombre)
                || contiene(l.elemento.que_hace)
                || (self.avanzado && l.tecnico.iter().any(|(_, v)| contiene(v))))
    }

    fn tarjeta(&self, l: &Lectura, cx: &ViewContext<Self>) -> KeyedView {
        let e = l.elemento;
        let id = e.id;
        let marcado = self.marcados.contains(id);
        let estado = if marcado { "Seleccionado" } else { &l.texto };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(marcado)
                    .is_enabled(desactivable(l) && !self.ocupado)
                    .automation_name(format!("Seleccionar {}, {}", e.nombre, l.texto))
                    .min_width(0.0)
                    .on_is_checked_changed(cx.callback(move |v: Option<bool>| Msg::Marcar(id, v == Some(true)))),
                StackPanel::new().grid_column(1).children((
                    parrafo(e.nombre),
                    parrafo(e.que_hace).font_size(12.0),
                )),
                TextBlock::new().text(estado).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let riesgo = match e.riesgo {
            Riesgo::Bajo => "Bajo. Poca gente lo echa en falta.",
            Riesgo::Medio => "Medio. Comprueba antes que no usas lo que depende de él.",
        };
        let mut detalle = vec![dato("Qué pierdes al desactivarlo", e.pierdes), dato("Riesgo", riesgo)];
        if self.avanzado {
            detalle.extend(l.tecnico.iter().map(|(t, v)| dato(t, v)));
        }
        keyed(
            id,
            Expander::new()
                .automation_name(format!("{}, {}", e.nombre, l.texto))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).children(detalle)),
        )
    }

    fn lista(&self, cx: &ViewContext<Self>) -> Vec<KeyedView> {
        let aviso = |clave: &'static str, vista: View| vec![keyed(clave, vista)];
        match &self.datos {
            Datos::Cargando => {
                return aviso(
                    "cargando",
                    StackPanel::new()
                        .orientation(Orientation::Horizontal)
                        .spacing(12.0)
                        .margin(Thickness::xy(0.0, 24.0))
                        .children((ProgressRing::new().automation_name("Cargando"), "Leyendo el estado de Windows"))
                        .into(),
                );
            }
            Datos::Fallo(motivo) => {
                return aviso(
                    "fallo",
                    InfoBar::new()
                        .severity(InfoBarSeverity::Error)
                        .is_closable(false)
                        .is_open(true)
                        .title("No se ha podido leer el estado de Windows")
                        .message(format!("{motivo} Pulsa «Volver a leer» para intentarlo de nuevo."))
                        .margin(Thickness::xy(0.0, 16.0))
                        .into(),
                );
            }
            Datos::Listos(_) => {}
        }
        let mut lista = Vec::new();
        for (estado, titulo, nota) in GRUPOS {
            let grupo: Vec<_> = self.lecturas().iter().filter(|l| l.estado == estado && self.visible(l)).collect();
            if grupo.is_empty() {
                continue;
            }
            let mut cabecera: Vec<View> = vec![
                TextBlock::new()
                    .text(format!("{titulo} ({})", grupo.len()))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .into(),
            ];
            if !nota.is_empty() {
                cabecera.push(parrafo(nota).font_size(12.0).into());
            }
            lista.push(keyed(
                titulo,
                StackPanel::new().margin(Thickness::new(0.0, 20.0, 0.0, 4.0)).children(cabecera),
            ));
            lista.extend(grupo.into_iter().map(|l| self.tarjeta(l, cx)));
        }
        if lista.is_empty() {
            let texto = match (self.busqueda.trim().is_empty(), self.avanzado) {
                (false, false) => "Nada coincide con la búsqueda. Prueba con otra palabra o con el modo avanzado.",
                (false, true) => "Nada coincide con la búsqueda. Prueba con otra palabra.",
                (true, false) => "No hay elementos de riesgo bajo aquí. El modo avanzado muestra el resto.",
                (true, true) => "Este equipo no tiene elementos de esta categoría.",
            };
            lista.push(keyed("vacio", parrafo(texto).margin(Thickness::xy(0.0, 24.0))));
        }
        lista
    }

    fn historial(&self, cx: &ViewContext<Self>) -> Vec<KeyedView> {
        let entradas = match &self.historial {
            Ok(e) if e.is_empty() => {
                return vec![keyed(
                    "sin-historial",
                    parrafo("Todavía no has desactivado nada. Cuando lo hagas, podrás deshacerlo desde aquí.")
                        .margin(Thickness::xy(0.0, 24.0)),
                )];
            }
            Ok(e) => e,
            Err(m) => {
                return vec![keyed(
                    "fallo-historial",
                    InfoBar::new()
                        .severity(InfoBarSeverity::Error)
                        .is_closable(false)
                        .is_open(true)
                        .title("No se ha podido leer el historial")
                        .message(m),
                )];
            }
        };
        entradas
            .iter()
            .map(|e| {
                let situacion = match e.situacion {
                    Situacion::Aplicado if e.id.starts_with("inicio-") && e.quitado => "Quitado del inicio",
                    Situacion::Aplicado if e.quitado => "Quitado del registro o de los accesos directos",
                    Situacion::Aplicado => "Desactivado",
                    Situacion::Pendiente => "Sin confirmar: deshazlo para dejarlo como estaba",
                    Situacion::Deshecho => "Deshecho",
                    Situacion::Fallido => "No se pudo cambiar y se dejó como estaba",
                };
                let nombre = nombre_de(e);
                let mut textos: Vec<View> = vec![
                    parrafo(nombre).into(),
                    parrafo(format!("{situacion}. {}", sistema::fecha_local(e.fecha))).font_size(12.0).into(),
                ];
                textos.extend(
                    [&e.nota, &e.error].into_iter().filter(|t| !t.is_empty()).map(|t| parrafo(t).font_size(12.0).into()),
                );
                let referencia = e.referencia();
                let mut hijos: Vec<View> = vec![
                    StackPanel::new().vertical_alignment(VerticalAlignment::Center).children(textos).into(),
                ];
                if e.se_puede_deshacer() {
                    let r = referencia.clone();
                    hijos.push(
                        Button::new()
                            .grid_column(1)
                            .is_enabled(!self.ocupado)
                            .automation_name(format!("Deshacer {nombre}"))
                            .on_click(cx.callback(move |()| Msg::Deshacer(vec![r.clone()])))
                            .content("Deshacer")
                            .into(),
                    );
                }
                keyed(
                    referencia,
                    Border::new()
                        .background(ThemeBrush::CardBackground)
                        .border_brush(ThemeBrush::CardStroke)
                        .border_thickness(1.0)
                        .corner_radius(4.0)
                        .padding(Thickness::xy(16.0, 12.0))
                        .content(
                            Grid::new()
                                .columns([GridLength::STAR, GridLength::Auto])
                                .column_spacing(12.0)
                                .children(hijos),
                        ),
                )
            })
            .collect()
    }

    fn revision(&self, cx: &ViewContext<Self>) -> ContentDialog {
        let mut cuerpo = vec![
            parrafo("Windows te pedirá permiso de administrador. Antes de cada cambio se guarda el estado actual y podrás deshacerlo desde Historial.").into(),
        ];
        cuerpo.extend(self.lecturas().iter().filter(|l| self.marcados.contains(l.elemento.id)).map(|l| {
            let despues = match l.elemento.mecanismo {
                Mecanismo::Ajustes { .. } => "bloqueado",
                _ => "desactivado",
            };
            dato(
                l.elemento.nombre,
                format!("Ahora: {}. Después: {despues}. {}", l.texto.to_lowercase(), l.elemento.pierdes),
            )
        }));
        ContentDialog::new()
            .title("Revisar cambios")
            .primary_button_text(format!("Desactivar ({})", self.marcados.len()))
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Close)
            .is_open(self.revisando)
            .on_closed(cx.callback(Msg::CerrarRevision))
            .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(cuerpo)))
    }
}

impl Component for Principal {
    type Input = ();
    type Message = Msg;

    fn create(_: &(), cx: &ComponentContext<Self>) -> Self {
        let mut yo = Self {
            datos: Datos::Cargando,
            historial: Ok(Vec::new()),
            ocupado: false,
            aviso: None,
            vista: Vista::Catalogo(Categoria::Servicios),
            inicio: Inicio::default(),
            limpieza: Limpieza::default(),
            registro: Registro::default(),
            deshaciendo: false,
            limpieza_abierta: true,
            busqueda: String::new(),
            avanzado: false,
            marcados: HashSet::new(),
            revisando: false,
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
            Msg::Leido(lecturas, historial, programas) => self.recibir(lecturas, historial, programas),
            Msg::MarcarInicio(id, true) => {
                self.inicio.marcados.insert(id);
            }
            Msg::MarcarInicio(id, false) => {
                self.inicio.marcados.remove(&id);
            }
            Msg::RevisarInicio(accion) => self.inicio.revisando = Some(accion),
            Msg::DecidirInicio(resultado) => {
                let Some(accion) = self.inicio.revisando.take() else { return };
                let ids: Vec<String> = self.inicio.elegidos(accion).iter().map(|p| p.entrada.id.clone()).collect();
                if resultado != ContentDialogResult::Primary || self.ocupado || ids.is_empty() {
                    return;
                }
                self.ocupado = true;
                self.aviso = None;
                self.inicio.marcados.clear();
                let _ = cx.spawn_background(move |_| {
                    let operacion = cambios::nueva_operacion();
                    let refs: Vec<_> = ids.iter().map(|id| format!("{operacion}/{id}")).collect();
                    let tarea = if accion == AccionInicio::Quitar { Tarea::Quitar } else { Tarea::Desactivar };
                    encargo(elevacion::pedir_inicio(&operacion, accion, &ids), &refs, tarea)
                });
            }
            Msg::Aplicar => {
                let ids: Vec<&'static str> = self.marcados.iter().copied().collect();
                if self.ocupado || ids.is_empty() {
                    return;
                }
                self.ocupado = true;
                self.aviso = None;
                let _ = cx.spawn_background(move |_| {
                    let operacion = cambios::nueva_operacion();
                    let refs: Vec<_> = ids.iter().map(|id| format!("{operacion}/{id}")).collect();
                    encargo(elevacion::pedir_aplicar(&operacion, &ids), &refs, Tarea::Desactivar)
                });
            }
            Msg::Deshacer(refs) => {
                if self.ocupado || refs.is_empty() {
                    return;
                }
                self.ocupado = true;
                self.aviso = None;
                let _ = cx.spawn_background(move |_| encargo(elevacion::pedir_deshacer(&refs), &refs, Tarea::Deshacer));
            }
            Msg::Terminado(aviso, lecturas, historial, programas) => {
                self.ocupado = false;
                self.aviso = Some(aviso);
                self.recibir(lecturas, historial, programas);
                // Lo que se acaba de quitar o recuperar cambia la lista del registro.
                if self.registro.restos.is_some() {
                    self.buscar_restos(cx);
                }
            }
            Msg::CerrarAviso => self.aviso = None,
            Msg::Actualizar => self.leer(cx),
            Msg::Navegar(clave) => {
                let clave = clave.as_deref();
                let anterior = self.vista;
                if clave == Some(HISTORIAL) {
                    self.vista = Vista::Historial;
                } else if clave == Some(REGISTRO) {
                    self.vista = Vista::Registro;
                } else if clave == Some(INICIO) {
                    self.vista = Vista::Inicio;
                } else if let Some(c) = Categoria::TODAS.into_iter().find(|c| Some(c.clave()) == clave) {
                    self.vista = Vista::Catalogo(c);
                } else if let Some((a, ..)) = APARTADOS.into_iter().find(|(_, t, ..)| Some(*t) == clave) {
                    self.vista = Vista::Limpieza(a);
                }
                // El resultado de una página no tiene sentido en otra.
                if self.vista != anterior {
                    self.aviso = None;
                }
            }
            Msg::Limpieza(accion) => self.actualizar_limpieza(accion, cx),
            Msg::Registro(accion) => self.actualizar_registro(accion, cx),
            Msg::RevisarDeshacer => self.deshaciendo = true,
            Msg::DecidirDeshacer(resultado) => {
                self.deshaciendo = false;
                if resultado == ContentDialogResult::Primary {
                    self.update(Msg::Deshacer(self.deshacibles()), cx);
                }
            }
            Msg::Buscar(texto) => self.busqueda = texto,
            Msg::Modo(i) => self.avanzado = i == Some(1),
            Msg::Marcar(id, true) => {
                self.marcados.insert(id);
            }
            Msg::Marcar(id, false) => {
                self.marcados.remove(id);
            }
            Msg::Revisar => self.revisando = true,
            Msg::CerrarRevision(resultado) => {
                self.revisando = false;
                if resultado == ContentDialogResult::Primary {
                    self.update(Msg::Aplicar, cx);
                }
            }
            Msg::IconoPuesto => {}
            Msg::Ancho(estrecha) => self.estrecha = estrecha,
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

        let listos = matches!(self.datos, Datos::Listos(_));
        let total = self.marcados.len();
        let ocultos = self
            .lecturas()
            .iter()
            .filter(|l| self.marcados.contains(l.elemento.id) && !self.en_modo(l))
            .count();

        let fila = |hijos: Vec<View>| {
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .margin(Thickness::new(0.0, 12.0, 0.0, 8.0))
                .children(hijos)
        };
        let modo = || -> View {
            ComboBox::new()
                .automation_name("Modo")
                .items_source(["Modo sencillo", "Modo avanzado"])
                .selected_index(usize::from(self.avanzado))
                .on_selection_changed(cx.callback(Msg::Modo))
                .into()
        };
        let acciones = if self.vista == Vista::Inicio {
            fila(self.inicio.botones(self.ocupado, cx))
        } else if self.vista == Vista::Registro {
            let mut botones = vec![modo()];
            botones.extend(self.registro.botones(self.avanzado, self.ocupado, cx));
            fila(botones)
        } else if let Vista::Limpieza(apartado) = self.vista {
            let mut botones = vec![modo()];
            botones.extend(self.limpieza.botones(apartado, self.avanzado, self.ocupado, cx));
            fila(botones)
        } else if self.vista == Vista::Historial {
            let refs = self.deshacibles();
            let texto = if refs.is_empty() { "Deshacer todo".to_string() } else { format!("Deshacer todo ({})", refs.len()) };
            fila(vec![
                Button::new()
                    .is_enabled(!self.ocupado && !refs.is_empty())
                    .on_click(cx.callback(|()| Msg::RevisarDeshacer))
                    .content(texto)
                    .into(),
            ])
        } else {
            fila(vec![
                modo(),
                Button::new()
                    .is_enabled(!self.ocupado && !matches!(self.datos, Datos::Cargando))
                    .on_click(cx.callback(|()| Msg::Actualizar))
                    .content("Volver a leer")
                    .into(),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .is_enabled(listos && !self.ocupado && total > 0)
                    .on_click(cx.callback(|()| Msg::Revisar))
                    .content(if total == 0 { "Revisar".to_string() } else { format!("Revisar ({total})") })
                    .into(),
            ])
        };

        let mut avisos = Vec::new();
        if self.ocupado {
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
        if let Some(a) = &self.aviso {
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
        if matches!(self.vista, Vista::Catalogo(_)) && ocultos > 0 {
            avisos.push(keyed(
                "ocultos",
                InfoBar::new().severity(InfoBarSeverity::Informational).is_closable(false).is_open(true).message(
                    if ocultos == 1 {
                        "Hay 1 elemento seleccionado que solo se ve en el modo avanzado.".to_string()
                    } else {
                        format!("Hay {ocultos} elementos seleccionados que solo se ven en el modo avanzado.")
                    },
                ),
            ));
        }

        let (titulo, descripcion, lista) = match self.vista {
            Vista::Catalogo(c) => (c.titulo(), c.descripcion(), self.lista(cx)),
            Vista::Limpieza(a) => (
                if a == Apartado::Archivos { "Archivos" } else { "Rastros" },
                Limpieza::descripcion(a),
                self.limpieza.lista(a, self.avanzado, self.ocupado, &self.busqueda, cx),
            ),
            Vista::Inicio => ("Inicio", pagina_inicio::DESCRIPCION, self.inicio.lista(self.ocupado, &self.busqueda, cx)),
            Vista::Registro => (
                "Registro",
                pagina_registro::DESCRIPCION,
                self.registro.lista(self.avanzado, self.ocupado, &self.busqueda, cx),
            ),
            Vista::Historial => (
                "Historial",
                "Lo que has desactivado o quitado con esta aplicación. Deshacer deja cada elemento como estaba antes.",
                self.historial(cx),
            ),
        };
        // Mismo margen que aplica WinUI al título en cada ancho, para que queden alineados.
        let lateral = if self.estrecha { 16.0 } else { 56.0 };
        let pagina = ScrollViewer::new().content(
            StackPanel::new().margin(Thickness::new(lateral, 4.0, lateral, 32.0)).children((
                parrafo(descripcion),
                acciones,
                StackPanel::new().spacing(4.0).keyed_children(avisos),
                StackPanel::new().spacing(4.0).keyed_children(lista),
            )),
        );

        let mut menu: Vec<View> = Categoria::TODAS
            .into_iter()
            .map(|c| {
                NavigationViewItem::new()
                    .tag(c.clave())
                    .icon(icono(c))
                    .is_selected(self.vista == Vista::Catalogo(c))
                    .content(c.titulo())
                    .into()
            })
            .collect();
        menu.push(
            NavigationViewItem::new()
                .tag(INICIO)
                .icon(Icon::font("\u{E7E8}"))
                .is_selected(self.vista == Vista::Inicio)
                .content("Inicio")
                .into(),
        );
        let mut hijos: Vec<View> = APARTADOS
            .into_iter()
            .map(|(a, clave, nombre, glifo)| {
                NavigationViewItem::new()
                    .tag(clave)
                    .icon(Icon::font(glifo))
                    .is_selected(self.vista == Vista::Limpieza(a))
                    .content(nombre)
                    .into()
            })
            .collect();
        hijos.push(
            NavigationViewItem::new()
                .tag(REGISTRO)
                .icon(Icon::font("\u{E74C}"))
                .is_selected(self.vista == Vista::Registro)
                .content("Registro")
                .into(),
        );
        menu.push(
            NavigationViewItem::new()
                .tag("limpieza")
                .icon(Icon::font("\u{E74D}"))
                .selects_on_invoked(false)
                .is_expanded(self.limpieza_abierta)
                .content("Limpieza")
                .menu_items(hijos)
                .into(),
        );
        menu.push(
            NavigationViewItem::new()
                .tag(HISTORIAL)
                .icon(Icon::font("\u{E81C}"))
                .is_selected(self.vista == Vista::Historial)
                .content("Historial")
                .into(),
        );

        let nav = NavigationView::new()
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .open_pane_length(280.0)
            .always_show_header(true)
            .header(
                TextBlock::new()
                    .text(titulo)
                    .font_size(28.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level1),
            )
            .pane_header(
                AutoSuggestBox::new()
                    .placeholder_text("Buscar")
                    .automation_name("Buscar en la lista")
                    .query_icon(Icon::symbol(Symbol::Find))
                    .text(&self.busqueda)
                    .margin(Thickness::xy(12.0, 8.0))
                    .on_text_changed(cx.callback(|t: Rc<str>| Msg::Buscar(t.to_string()))),
            )
            .menu_items(menu)
            .on_selected_tag_changed(cx.callback(|t: Option<Rc<str>>| Msg::Navegar(t.map(|t| t.to_string()))))
            .on_display_mode_changed(
                cx.callback(|m: NavigationViewDisplayMode| Msg::Ancho(matches!(m, NavigationViewDisplayMode::Minimal))),
            )
            .content(pagina)
            .content_dialog(match self.inicio.revisando {
                Some(accion) => self.inicio.revision(accion, cx),
                None if self.deshaciendo => self.revision_deshacer(cx),
                None if self.registro.revisando => self.registro.revision(cx),
                None if self.limpieza.revisando() => self.limpieza.revision(cx),
                None => self.revision(cx),
            });
        cx.window_frame(NOMBRE, nav)
    }
}

fn main() {
    if let Some(codigo) = elevacion::atender() {
        std::process::exit(codigo);
    }
    if let Err(error) = App::run_component::<Principal>(()) {
        // No hay consola: el motivo queda en la carpeta temporal.
        let ruta = std::env::temp_dir().join("limpiador-windows-error.txt");
        let _ = std::fs::write(ruta, format!("{error:?}"));
        std::process::exit(1);
    }
}
