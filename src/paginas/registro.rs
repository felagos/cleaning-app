//! Página de limpieza del registro: buscar, elegir, revisar y quitar.

use super::{Cc, LIMPIEZA, Pagina, Vc, Vista, cuadro, dato, mensaje, msg, parrafo, selector_de_modo};
use crate::encargo::Entorno;
use crate::equipo::{self, REGISTRO};
use limpiador_nucleo::area::Modo;
use limpiador_nucleo::registro::{Resto, Seccion};
use std::collections::HashSet;
use windows_reactor::*;

pub enum Accion {
    Buscar,
    Encontrado(Vec<Resto>),
    Marcar(String, bool),
    MarcarSeccion(Seccion, bool),
    Revisar,
    Decidir(ContentDialogResult),
}

#[derive(Default)]
pub struct PaginaRegistro {
    /// `None` hasta la primera búsqueda.
    restos: Option<Vec<Resto>>,
    buscando: bool,
    marcados: HashSet<String>,
    revisando: bool,
}

fn buscar() -> Accion {
    Accion::Encontrado(equipo::con_usuario(|sid, s| REGISTRO.buscar(sid, s)).unwrap_or_default())
}

impl PaginaRegistro {
    fn empezar(&mut self, cx: &Cc) {
        self.buscando = true;
        let _ = cx.spawn_background(|_| msg::<Self>(buscar()));
    }

    fn todos(&self) -> &[Resto] {
        self.restos.as_deref().unwrap_or_default()
    }

    fn elegidos(&self) -> Vec<&Resto> {
        self.todos().iter().filter(|r| self.marcados.contains(&r.id)).collect()
    }

    fn marcar_seccion(&mut self, seccion: Seccion, si: bool) {
        let ids: Vec<_> = self.todos().iter().filter(|r| r.seccion == seccion).map(|r| r.id.clone()).collect();
        for id in ids {
            if si {
                self.marcados.insert(id);
            } else {
                self.marcados.remove(&id);
            }
        }
    }

    fn tarjeta(&self, s: Seccion, grupo: &[&Resto], ocupado: bool, cx: &Vc) -> KeyedView {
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
                    .on_click(cx.callback(move |()| msg::<Self>(Accion::MarcarSeccion(s, marca != Some(true))))),
                StackPanel::new().grid_column(1).children((parrafo(s.titulo()), parrafo(s.que_es()).font_size(12.0))),
                TextBlock::new().text(&cuenta).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let filas =
            grupo.iter().map(|r| {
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
                                msg::<Self>(Accion::Marcar(id.clone(), v == Some(true)))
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
}

impl Pagina for PaginaRegistro {
    type Accion = Accion;

    fn vistas(&self) -> Vec<Vista> {
        vec![Vista {
            clave: "registro",
            titulo: "Registro",
            descripcion: "Entradas que apuntan a archivos que ya no existen. Quitarlas pone orden, pero no libera espacio apreciable ni acelera el equipo.",
            glifo: "\u{E74C}",
            grupo: Some(&LIMPIEZA),
        }]
    }

    /// Lo que se acaba de quitar o recuperar cambia la lista, si ya se había buscado.
    fn tras_un_cambio(&mut self, cx: &Cc) {
        if self.restos.is_some() {
            self.empezar(cx);
        }
    }

    fn actualizar(&mut self, accion: Accion, e: &mut Entorno, cx: &Cc) {
        match accion {
            Accion::Buscar => {
                e.aviso = None;
                self.empezar(cx);
            }
            Accion::Encontrado(restos) => {
                self.marcados.retain(|id| restos.iter().any(|r| r.id == *id));
                self.restos = Some(restos);
                self.buscando = false;
            }
            Accion::Marcar(id, true) => {
                self.marcados.insert(id);
            }
            Accion::Marcar(id, false) => {
                self.marcados.remove(&id);
            }
            Accion::MarcarSeccion(s, si) => self.marcar_seccion(s, si),
            Accion::Revisar => self.revisando = true,
            Accion::Decidir(resultado) => {
                self.revisando = false;
                if resultado == ContentDialogResult::Primary {
                    let ids = self.elegidos().iter().map(|r| r.id.clone()).collect();
                    e.cambiar(&REGISTRO, Modo::Quitar, ids, cx);
                }
            }
        }
    }

    fn botones(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        let modo = selector_de_modo(e, cx);
        if !e.avanzado {
            return vec![modo];
        }
        let libre = !e.ocupado && !self.buscando;
        let buscar = Button::new().is_enabled(libre).on_click(cx.callback(|()| msg::<Self>(Accion::Buscar)));
        if self.restos.is_none() {
            return vec![modo, buscar.style(ButtonStyle::Accent).content("Buscar").into()];
        }
        let n = self.elegidos().len();
        vec![
            modo,
            buscar.content("Volver a buscar").into(),
            Button::new()
                .style(ButtonStyle::Accent)
                .is_enabled(libre && n > 0)
                .on_click(cx.callback(|()| msg::<Self>(Accion::Revisar)))
                .content(if n == 0 { "Revisar".to_string() } else { format!("Revisar ({n})") })
                .into(),
        ]
    }

    fn lista(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        if !e.avanzado {
            return mensaje(
                "Esta sección es para usuarios que conocen el registro. Elige «Modo avanzado» para usarla.",
            );
        }
        if self.buscando {
            return vec![keyed(
                "buscando",
                ProgressBar::new().is_indeterminate(true).automation_name("Buscando").margin(Thickness::xy(0.0, 24.0)),
            )];
        }
        let Some(restos) = &self.restos else {
            return mensaje(
                "Pulsa «Buscar» para comprobar el registro y los accesos directos. La búsqueda no cambia nada.",
            );
        };
        if restos.is_empty() {
            return mensaje("No se ha encontrado ninguna entrada rota.");
        }
        let q = e.consulta();
        let mut lista = Vec::new();
        for s in Seccion::TODAS {
            let grupo: Vec<_> = restos
                .iter()
                .filter(|r| r.seccion == s)
                .filter(|r| q.is_empty() || r.nombre.to_lowercase().contains(&q) || r.falta.to_lowercase().contains(&q))
                .collect();
            if !grupo.is_empty() {
                lista.push(self.tarjeta(s, &grupo, e.ocupado, cx));
            }
        }
        if lista.is_empty() {
            return mensaje("Nada coincide con la búsqueda. Prueba con otra palabra.");
        }
        lista
    }

    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        if !self.revisando {
            return None;
        }
        let elegidos = self.elegidos();
        let mut cuerpo: Vec<View> = vec![
            parrafo("Windows te pedirá permiso de administrador. Antes de quitar cada entrada se guarda una copia y podrás recuperarla desde Historial.").into(),
        ];
        cuerpo.extend(elegidos.iter().map(|r| dato(&r.nombre, format!("{}. Falta: {}", r.seccion.titulo(), r.falta))));
        let boton = format!("Quitar ({})", elegidos.len());
        Some(cuadro::<Self>("Quitar entradas rotas", boton, cuerpo, Accion::Decidir, cx))
    }
}
