//! Las páginas de la ventana. Una página nueva es un archivo aquí y una línea en `todas`.

mod catalogo;
mod historial;
mod inicio;
mod limpieza;
mod registro;

use crate::encargo::Entorno;
use crate::ventana::{Msg, Principal};
use std::any::{Any, TypeId};
use windows_reactor::*;

/// En el orden del menú.
pub fn todas() -> Vec<Box<dyn PaginaViva>> {
    vec![
        Box::new(catalogo::PaginaCatalogo::default()),
        Box::new(inicio::PaginaInicio::default()),
        Box::new(limpieza::PaginaLimpieza::default()),
        Box::new(registro::PaginaRegistro::default()),
        Box::new(historial::PaginaHistorial::default()),
    ]
}

/// Entrada del menú que reúne varias vistas.
#[derive(PartialEq, Eq)]
pub struct Grupo {
    pub clave: &'static str,
    pub titulo: &'static str,
    pub glifo: &'static str,
}

pub static LIMPIEZA: Grupo = Grupo { clave: "limpieza", titulo: "Limpieza", glifo: "\u{E74D}" };

/// Lo que se elige en el menú. Una página puede ofrecer varias vistas de los mismos datos.
pub struct Vista {
    pub clave: &'static str,
    pub titulo: &'static str,
    pub descripcion: &'static str,
    /// De Segoe Fluent Icons.
    pub glifo: &'static str,
    pub grupo: Option<&'static Grupo>,
}

pub type Vc = ViewContext<Principal>;
pub type Cc<'a> = ComponentContext<'a, Principal>;

pub trait Pagina: Default + 'static {
    /// Mensajes propios de la página. Se envían con [`msg`].
    type Accion: Send + 'static;

    fn vistas(&self) -> Vec<Vista>;
    fn botones(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<View>;
    fn lista(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView>;
    fn actualizar(&mut self, accion: Self::Accion, e: &mut Entorno, cx: &Cc);

    /// Mensaje fijo sobre la lista.
    fn aviso(&self, _e: &Entorno) -> Option<String> {
        None
    }

    /// Cuadro abierto para revisar antes de cambiar algo.
    fn revision(&self, _cx: &Vc) -> Option<ContentDialog> {
        None
    }

    /// Lee en segundo plano, al abrir la aplicación y después de cada cambio.
    fn leer() -> Option<Self::Accion> {
        None
    }

    /// Se va a leer todo otra vez.
    fn esperar(&mut self) {}

    /// Ha terminado un cambio de cualquier página.
    fn tras_un_cambio(&mut self, _cx: &Cc) {}
}

pub fn msg<P: Pagina>(accion: P::Accion) -> Msg {
    Msg::Pagina(TypeId::of::<P>(), Box::new(accion))
}

/// Lo mismo que [`Pagina`], para poder guardarlas juntas. No se implementa a mano.
pub trait PaginaViva {
    fn tipo(&self) -> TypeId;
    fn vistas(&self) -> Vec<Vista>;
    fn botones(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<View>;
    fn lista(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView>;
    fn actualizar(&mut self, accion: Box<dyn Any + Send>, e: &mut Entorno, cx: &Cc);
    fn aviso(&self, e: &Entorno) -> Option<String>;
    fn revision(&self, cx: &Vc) -> Option<ContentDialog>;
    fn lector(&self) -> fn() -> Option<Msg>;
    fn esperar(&mut self);
    fn tras_un_cambio(&mut self, cx: &Cc);
}

impl<P: Pagina> PaginaViva for P {
    fn tipo(&self) -> TypeId {
        TypeId::of::<P>()
    }
    fn vistas(&self) -> Vec<Vista> {
        Pagina::vistas(self)
    }
    fn botones(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        Pagina::botones(self, vista, e, cx)
    }
    fn lista(&self, vista: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        Pagina::lista(self, vista, e, cx)
    }
    fn actualizar(&mut self, accion: Box<dyn Any + Send>, e: &mut Entorno, cx: &Cc) {
        if let Ok(a) = accion.downcast() {
            Pagina::actualizar(self, *a, e, cx);
        }
    }
    fn aviso(&self, e: &Entorno) -> Option<String> {
        Pagina::aviso(self, e)
    }
    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        Pagina::revision(self, cx)
    }
    fn lector(&self) -> fn() -> Option<Msg> {
        || P::leer().map(msg::<P>)
    }
    fn esperar(&mut self) {
        Pagina::esperar(self);
    }
    fn tras_un_cambio(&mut self, cx: &Cc) {
        Pagina::tras_un_cambio(self, cx);
    }
}

// ---- Piezas comunes ------------------------------------------------------------------------

pub fn parrafo(texto: impl AsRef<str>) -> TextBlock {
    TextBlock::new().text(texto).text_wrapping(TextWrapping::Wrap)
}

pub fn dato(titulo: &str, texto: impl AsRef<str>) -> View {
    StackPanel::new()
        .children((
            parrafo(titulo).font_weight(FontWeight::SEMI_BOLD),
            parrafo(texto).is_text_selection_enabled(true),
        ))
        .into()
}

/// Lista vacía, con su explicación.
fn mensaje(texto: &str) -> Vec<KeyedView> {
    vec![keyed("mensaje", parrafo(texto).margin(Thickness::xy(0.0, 24.0)))]
}

fn fallo(titulo: &str, texto: impl AsRef<str>) -> Vec<KeyedView> {
    vec![keyed(
        "fallo",
        InfoBar::new()
            .severity(InfoBarSeverity::Error)
            .is_closable(false)
            .is_open(true)
            .title(titulo)
            .message(texto)
            .margin(Thickness::xy(0.0, 16.0)),
    )]
}

fn selector_de_modo(e: &Entorno, cx: &Vc) -> View {
    ComboBox::new()
        .automation_name("Modo")
        .items_source(["Modo sencillo", "Modo avanzado"])
        .selected_index(usize::from(e.avanzado))
        .on_selection_changed(cx.callback(Msg::Modo))
        .into()
}

/// Cuadro de revisión: siempre explica lo que se va a hacer y «Cancelar» es lo predeterminado.
fn cuadro<P: Pagina>(
    titulo: &str,
    boton: String,
    cuerpo: Vec<View>,
    cerrar: fn(ContentDialogResult) -> P::Accion,
    cx: &Vc,
) -> ContentDialog {
    ContentDialog::new()
        .title(titulo)
        .primary_button_text(boton)
        .close_button_text("Cancelar")
        .default_button(ContentDialogButton::Close)
        .is_open(true)
        .on_closed(cx.callback(move |r| msg::<P>(cerrar(r))))
        .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(cuerpo)))
}
