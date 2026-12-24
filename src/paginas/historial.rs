//! Página del historial: ver lo que se ha cambiado y deshacerlo.

use super::{Cc, Pagina, Vc, Vista, cuadro, dato, fallo, mensaje, msg, parrafo};
use crate::encargo::{Entorno, nombre_de};
use crate::equipo::{self, fecha_local};
use limpiador_nucleo::motor::{Entrada, Situacion};
use windows_reactor::*;

pub enum Accion {
    Leido(Result<Vec<Entrada>, String>),
    Deshacer(Vec<String>),
    /// Revisar «Deshacer todo».
    Revisar,
    Decidir(ContentDialogResult),
}

pub struct PaginaHistorial {
    entradas: Result<Vec<Entrada>, String>,
    revisando: bool,
}

impl Default for PaginaHistorial {
    fn default() -> Self {
        Self { entradas: Ok(Vec::new()), revisando: false }
    }
}

impl PaginaHistorial {
    fn deshacibles(&self) -> Vec<&Entrada> {
        self.entradas.iter().flatten().filter(|e| e.se_puede_deshacer()).collect()
    }

    fn referencias(&self) -> Vec<String> {
        self.deshacibles().into_iter().map(Entrada::referencia).collect()
    }
}

impl Pagina for PaginaHistorial {
    type Accion = Accion;

    fn vistas(&self) -> Vec<Vista> {
        vec![Vista {
            clave: "historial",
            titulo: "Historial",
            descripcion: "Lo que has desactivado o quitado con esta aplicación. Deshacer deja cada elemento como estaba antes.",
            glifo: "\u{E81C}",
            grupo: None,
        }]
    }

    fn leer() -> Option<Accion> {
        Some(Accion::Leido(equipo::historial()))
    }

    fn actualizar(&mut self, accion: Accion, e: &mut Entorno, cx: &Cc) {
        match accion {
            Accion::Leido(entradas) => self.entradas = entradas,
            Accion::Deshacer(refs) => e.deshacer(refs, cx),
            Accion::Revisar => self.revisando = true,
            Accion::Decidir(resultado) => {
                self.revisando = false;
                if resultado == ContentDialogResult::Primary {
                    e.deshacer(self.referencias(), cx);
                }
            }
        }
    }

    fn botones(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        let n = self.deshacibles().len();
        vec![
            Button::new()
                .is_enabled(!e.ocupado && n > 0)
                .on_click(cx.callback(|()| msg::<Self>(Accion::Revisar)))
                .content(if n == 0 { "Deshacer todo".to_string() } else { format!("Deshacer todo ({n})") })
                .into(),
        ]
    }

    fn lista(&self, _: &str, entorno: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        let entradas = match &self.entradas {
            Ok(e) if e.is_empty() => {
                return mensaje("Todavía no has desactivado nada. Cuando lo hagas, podrás deshacerlo desde aquí.");
            }
            Ok(e) => e,
            Err(m) => return fallo("No se ha podido leer el historial", m),
        };
        entradas
            .iter()
            .map(|e| {
                let situacion = match e.situacion {
                    Situacion::Aplicado if e.quitado => equipo::area_de(&e.id).map_or("Quitado", |a| a.al_quitar()),
                    Situacion::Aplicado => "Desactivado",
                    Situacion::Pendiente => "Sin confirmar: deshazlo para dejarlo como estaba",
                    Situacion::Deshecho => "Deshecho",
                    Situacion::Fallido => "No se pudo cambiar y se dejó como estaba",
                };
                let nombre = nombre_de(e);
                let mut textos: Vec<View> = vec![
                    parrafo(nombre).into(),
                    parrafo(format!("{situacion}. {}", fecha_local(e.fecha))).font_size(12.0).into(),
                ];
                textos.extend(
                    [&e.nota, &e.error]
                        .into_iter()
                        .filter(|t| !t.is_empty())
                        .map(|t| parrafo(t).font_size(12.0).into()),
                );
                let referencia = e.referencia();
                let mut hijos: Vec<View> =
                    vec![StackPanel::new().vertical_alignment(VerticalAlignment::Center).children(textos).into()];
                if e.se_puede_deshacer() {
                    let r = referencia.clone();
                    hijos.push(
                        Button::new()
                            .grid_column(1)
                            .is_enabled(!entorno.ocupado)
                            .automation_name(format!("Deshacer {nombre}"))
                            .on_click(cx.callback(move |()| msg::<Self>(Accion::Deshacer(vec![r.clone()]))))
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

    /// Lista de lo que revertirá «Deshacer todo», para no hacerlo a ciegas.
    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.revisando {
            return None;
        }
        let entradas = self.deshacibles();
        let mut cuerpo: Vec<View> =
            vec![parrafo("Todo esto volverá a estar como antes. Windows te pedirá permiso de administrador.").into()];
        cuerpo.extend(entradas.iter().map(|e| {
            let hecho = if e.quitado { "Quitado" } else { "Desactivado" };
            dato(nombre_de(e), format!("{hecho} el {}", fecha_local(e.fecha)))
        }));
        Some(cuadro::<Self>("Deshacer todo", format!("Deshacer ({})", entradas.len()), cuerpo, Accion::Decidir, cx))
    }
}
