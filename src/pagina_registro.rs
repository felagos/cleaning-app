//! Página de limpieza del registro: buscar, elegir, revisar y quitar.

use crate::{Msg, Principal, dato, parrafo};
use limpiador_windows::registro::{Resto, Seccion};
use std::collections::HashSet;
use windows_reactor::*;

pub enum AccionRegistro {
    Buscar,
    Encontrado(Vec<Resto>),
    Marcar(String, bool),
    MarcarSeccion(Seccion, bool),
    Revisar,
    Decidir(ContentDialogResult),
}

#[derive(Default)]
pub struct Registro {
    /// `None` hasta la primera búsqueda.
    pub restos: Option<Vec<Resto>>,
    pub buscando: bool,
    pub marcados: HashSet<String>,
    pub revisando: bool,
}

pub const DESCRIPCION: &str = "Entradas que apuntan a archivos que ya no existen. Quitarlas pone orden, pero no libera espacio apreciable ni acelera el equipo.";

impl Registro {
    pub fn recibir(&mut self, restos: Vec<Resto>) {
        self.marcados.retain(|id| restos.iter().any(|r| r.id == *id));
        self.restos = Some(restos);
        self.buscando = false;
    }

    fn todos(&self) -> &[Resto] {
        self.restos.as_deref().unwrap_or_default()
    }

    pub fn elegidos(&self) -> Vec<&Resto> {
        self.todos().iter().filter(|r| self.marcados.contains(&r.id)).collect()
    }

    pub fn marcar_seccion(&mut self, seccion: Seccion, si: bool) {
        let ids: Vec<_> = self.todos().iter().filter(|r| r.seccion == seccion).map(|r| r.id.clone()).collect();
        for id in ids {
            if si {
                self.marcados.insert(id);
            } else {
                self.marcados.remove(&id);
            }
        }
    }

    pub fn botones(&self, avanzado: bool, ocupado: bool, cx: &ViewContext<Principal>) -> Vec<View> {
        if !avanzado {
            return Vec::new();
        }
        let libre = !ocupado && !self.buscando;
        let buscar = Button::new()
            .is_enabled(libre)
            .on_click(cx.callback(|()| Msg::Registro(AccionRegistro::Buscar)));
        if self.restos.is_none() {
            return vec![buscar.style(ButtonStyle::Accent).content("Buscar").into()];
        }
        let n = self.elegidos().len();
        vec![
            buscar.content("Volver a buscar").into(),
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(libre && n > 0)
                .on_click(cx.callback(|()| Msg::Registro(AccionRegistro::Revisar)))
                .content(if n == 0 { "Revisar".to_string() } else { format!("Revisar ({n})") })
                .into(),
        ]
    }

    pub fn lista(&self, avanzado: bool, ocupado: bool, busqueda: &str, cx: &ViewContext<Principal>) -> Vec<KeyedView> {
        let mensaje = |t: &str| vec![keyed("mensaje", parrafo(t).margin(Thickness::xy(0.0, 24.0)))];
        if !avanzado {
            return mensaje("Esta sección es para usuarios que conocen el registro. Elige «Modo avanzado» para usarla.");
        }
        if self.buscando {
            return vec![keyed(
                "buscando",
                ProgressBar::new().is_indeterminate(true).automation_name("Buscando").margin(Thickness::xy(0.0, 24.0)),
            )];
        }
        let Some(restos) = &self.restos else {
            return mensaje("Pulsa «Buscar» para comprobar el registro y los accesos directos. La búsqueda no cambia nada.");
        };
        if restos.is_empty() {
            return mensaje("No se ha encontrado ninguna entrada rota.");
        }
        let q = busqueda.trim().to_lowercase();
        let mut lista = Vec::new();
        for s in Seccion::TODAS {
            let grupo: Vec<_> = restos
                .iter()
                .filter(|r| r.seccion == s)
                .filter(|r| q.is_empty() || r.nombre.to_lowercase().contains(&q) || r.falta.to_lowercase().contains(&q))
                .collect();
            if !grupo.is_empty() {
                lista.push(self.tarjeta(s, &grupo, ocupado, cx));
            }
        }
        if lista.is_empty() {
            return mensaje("Nada coincide con la búsqueda. Prueba con otra palabra.");
        }
        lista
    }

    fn tarjeta(&self, s: Seccion, grupo: &[&Resto], ocupado: bool, cx: &ViewContext<Principal>) -> KeyedView {
        let total = self.todos().iter().filter(|r| r.seccion == s).count();
        let elegidos = self.elegidos().iter().filter(|r| r.seccion == s).count();
        let marca = match elegidos {
            0 => Some(false),
            n if n == total => Some(true),
            _ => None,
        };
        let cuenta = if total == 1 { "1 entrada".to_string() } else { format!("{total} entradas") };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(marca)
                    .is_enabled(!ocupado)
                    .automation_name(format!("Seleccionar {}, {cuenta}", s.titulo()))
                    .min_width(0.0)
                    .on_click(cx.callback(move |()| {
                        Msg::Registro(AccionRegistro::MarcarSeccion(s, marca != Some(true)))
                    })),
                StackPanel::new().grid_column(1).children((parrafo(s.titulo()), parrafo(s.que_es()).font_size(12.0))),
                TextBlock::new().text(&cuenta).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let filas = grupo.iter().map(|r| {
            let id = r.id.clone();
            keyed(
                r.id.clone(),
                Grid::new().columns([GridLength::Auto, GridLength::STAR]).column_spacing(12.0).children((
                    CheckBox::new()
                        .is_checked(self.marcados.contains(&r.id))
                        .is_enabled(!ocupado)
                        .automation_name(format!("Seleccionar {}", r.nombre))
                        .min_width(0.0)
                        .on_is_checked_changed(cx.callback(move |v: Option<bool>| {
                            Msg::Registro(AccionRegistro::Marcar(id.clone(), v == Some(true)))
                        })),
                    StackPanel::new().grid_column(1).children((
                        parrafo(&r.nombre),
                        parrafo(format!("Falta: {}", r.falta)).font_size(12.0),
                        parrafo(format!("Está en: {}", r.lugar())).font_size(12.0),
                    )),
                )),
            )
        });
        keyed(
            s.titulo(),
            Expander::new()
                .automation_name(format!("{}, {cuenta}", s.titulo()))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).keyed_children(filas)),
        )
    }

    pub fn revision(&self, cx: &ViewContext<Principal>) -> ContentDialog {
        let elegidos = self.elegidos();
        let mut cuerpo: Vec<View> = vec![
            parrafo("Windows te pedirá permiso de administrador. Antes de quitar cada entrada se guarda una copia y podrás recuperarla desde Historial.").into(),
        ];
        cuerpo.extend(elegidos.iter().map(|r| dato(&r.nombre, format!("{}. Falta: {}", r.seccion.titulo(), r.falta))));
        ContentDialog::new()
            .title("Quitar entradas rotas")
            .primary_button_text(format!("Quitar ({})", elegidos.len()))
            .close_button_text("Cancelar")
            .default_button(ContentDialogButton::Close)
            .is_open(true)
            .on_closed(cx.callback(|r: ContentDialogResult| Msg::Registro(AccionRegistro::Decidir(r))))
            .content(ScrollViewer::new().content(StackPanel::new().spacing(12.0).children(cuerpo)))
    }
}
