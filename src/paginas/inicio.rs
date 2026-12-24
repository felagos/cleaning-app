//! Página de programas de inicio: elegir, revisar y desactivar o quitar.

use super::{Cc, Pagina, Vc, Vista, cuadro, dato, mensaje, msg, parrafo};
use crate::encargo::Entorno;
use crate::equipo::{self, INICIO};
use limpiador_nucleo::area::Modo;
use limpiador_nucleo::cambio::Raiz;
use limpiador_nucleo::inicio::{Lugar, Programa};
use limpiador_nucleo::puertos::Archivo;
use std::collections::HashSet;
use windows_reactor::*;

pub enum Accion {
    Leido(Vec<Programa>),
    Marcar(String, bool),
    Revisar(Modo),
    Decidir(ContentDialogResult),
}

#[derive(Default)]
pub struct PaginaInicio {
    programas: Vec<Programa>,
    marcados: HashSet<String>,
    revisando: Option<Modo>,
}

/// Entradas de Windows o del equipo cuyo efecto no se deduce del nombre.
fn aviso(p: &Programa) -> Option<&'static str> {
    match p.entrada.nombre.as_str() {
        "SecurityHealth" => Some(
            "Muestra el icono de Seguridad de Windows. Tu equipo seguirá protegido, pero verás menos avisos. Mejor dejarlo.",
        ),
        "RtkAudUService" => {
            Some("Gestiona funciones de audio de Realtek, como detectar los auriculares al conectarlos. Mejor dejarlo.")
        }
        _ => None,
    }
}

impl PaginaInicio {
    /// Seleccionados a los que se puede aplicar la acción.
    fn elegidos(&self, accion: Modo) -> Vec<&Programa> {
        self.programas
            .iter()
            .filter(|p| self.marcados.contains(&p.entrada.id))
            .filter(|p| match accion {
                Modo::Desactivar => p.entrada.activo,
                Modo::Quitar => p.entrada.se_puede_quitar(),
            })
            .collect()
    }

    fn tarjeta(&self, p: &Programa, ocupado: bool, cx: &Vc) -> KeyedView {
        let e = &p.entrada;
        let marcado = self.marcados.contains(&e.id);
        let estado = match (marcado, &p.archivo, e.activo) {
            (true, ..) => "Seleccionado",
            (_, Archivo::Falta, _) => "Ya no existe",
            (_, _, true) => "Activo",
            _ => "Desactivado",
        };
        // Una entrada desactivada de Microsoft Store no admite ninguna de las dos acciones.
        let disponible = e.activo || e.se_puede_quitar();
        let id = e.id.clone();
        let empresa = if p.empresa.is_empty() { "Empresa desconocida" } else { &p.empresa };
        let cabecera = Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .margin(Thickness::xy(0.0, 12.0))
            .children((
                CheckBox::new()
                    .is_checked(marcado)
                    .is_enabled(disponible && !ocupado)
                    .automation_name(format!("Seleccionar {}, {estado}", p.nombre))
                    .min_width(0.0)
                    .on_is_checked_changed(
                        cx.callback(move |v: Option<bool>| msg::<Self>(Accion::Marcar(id.clone(), v == Some(true)))),
                    ),
                StackPanel::new().grid_column(1).children((
                    parrafo(&p.nombre),
                    parrafo(match &e.lugar {
                        Lugar::Paquete { .. } => "Aplicación de Microsoft Store",
                        _ => empresa,
                    })
                    .font_size(12.0),
                )),
                TextBlock::new().text(estado).grid_column(2).vertical_alignment(VerticalAlignment::Center),
            ));
        let mut detalle = Vec::new();
        if let Some(t) = aviso(p) {
            detalle.push(dato("Antes de cambiarlo", t));
        }
        match p.archivo {
            Archivo::Falta => {
                detalle.push(dato("Estado", "El programa que abría ya no está en el equipo. Puedes quitar la entrada."))
            }
            Archivo::SinComprobar => {
                detalle.push(dato("Estado", "No se ha podido comprobar si el programa sigue en el equipo."))
            }
            Archivo::Existe => {}
        }
        let origen = match &e.lugar {
            Lugar::Registro { raiz: Raiz::Usuario, .. } => "Registro, solo para tu usuario",
            Lugar::Registro { .. } => "Registro, para todos los usuarios",
            Lugar::Carpeta { raiz: Raiz::Usuario, .. } => "Tu carpeta Inicio",
            Lugar::Carpeta { .. } => "Carpeta Inicio de todos los usuarios",
            Lugar::Paquete { .. } => "Microsoft Store. Solo se puede desactivar",
        };
        detalle.extend([dato("Origen", origen), dato("Entrada", &e.nombre), dato("Qué abre", &e.orden)]);
        keyed(
            e.id.clone(),
            Expander::new()
                .automation_name(format!("{}, {estado}", p.nombre))
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .header(cabecera)
                .content(StackPanel::new().spacing(12.0).children(detalle)),
        )
    }
}

impl Pagina for PaginaInicio {
    type Accion = Accion;

    fn vistas(&self) -> Vec<Vista> {
        vec![Vista {
            clave: "inicio",
            titulo: "Inicio",
            descripcion: "Lo que se abre solo al iniciar sesión. Desactivar o quitar una entrada no desinstala el programa.",
            glifo: "\u{E7E8}",
            grupo: None,
        }]
    }

    fn leer() -> Option<Accion> {
        Some(Accion::Leido(equipo::con_usuario(|sid, s| INICIO.programas(sid, s)).unwrap_or_default()))
    }

    fn actualizar(&mut self, accion: Accion, e: &mut Entorno, cx: &Cc) {
        match accion {
            Accion::Leido(programas) => {
                self.marcados.retain(|id| programas.iter().any(|p| p.entrada.id == *id));
                self.programas = programas;
            }
            Accion::Marcar(id, true) => {
                self.marcados.insert(id);
            }
            Accion::Marcar(id, false) => {
                self.marcados.remove(&id);
            }
            Accion::Revisar(modo) => self.revisando = Some(modo),
            Accion::Decidir(resultado) => {
                let Some(modo) = self.revisando.take() else { return };
                let ids: Vec<String> = self.elegidos(modo).iter().map(|p| p.entrada.id.clone()).collect();
                if resultado == ContentDialogResult::Primary && !e.ocupado && !ids.is_empty() {
                    self.marcados.clear();
                    e.cambiar(&INICIO, modo, ids, cx);
                }
            }
        }
    }

    fn botones(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<View> {
        let boton = |accion, texto: &str| {
            let n = self.elegidos(accion).len();
            Button::new()
                .is_enabled(!e.ocupado && n > 0)
                .on_click(cx.callback(move |()| msg::<Self>(Accion::Revisar(accion))))
                .content(if n == 0 { texto.to_string() } else { format!("{texto} ({n})") })
        };
        vec![
            boton(Modo::Desactivar, "Desactivar").style(ButtonStyle::Accent).into(),
            boton(Modo::Quitar, "Quitar de la lista").into(),
        ]
    }

    fn lista(&self, _: &str, e: &Entorno, cx: &Vc) -> Vec<KeyedView> {
        let q = e.consulta();
        let coincide = |p: &Programa| {
            q.is_empty() || [&p.nombre, &p.empresa, &p.entrada.nombre].iter().any(|t| t.to_lowercase().contains(&q))
        };
        let mut lista = Vec::new();
        for (activo, titulo) in [(true, "Activos"), (false, "Desactivados")] {
            let grupo: Vec<_> = self.programas.iter().filter(|p| p.entrada.activo == activo && coincide(p)).collect();
            if grupo.is_empty() {
                continue;
            }
            lista.push(keyed(
                titulo,
                TextBlock::new()
                    .text(format!("{titulo} ({})", grupo.len()))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .automation_heading_level(AutomationHeadingLevel::Level2)
                    .margin(Thickness::new(0.0, 20.0, 0.0, 4.0)),
            ));
            lista.extend(grupo.into_iter().map(|p| self.tarjeta(p, e.ocupado, cx)));
        }
        if lista.is_empty() {
            let texto = if q.is_empty() {
                "Ningún programa se abre al iniciar sesión."
            } else {
                "Nada coincide con la búsqueda. Prueba con otra palabra."
            };
            return mensaje(texto);
        }
        lista
    }

    fn revision(&self, cx: &Vc) -> Option<ContentDialog> {
        let accion = self.revisando?;
        let elegidos = self.elegidos(accion);
        let (titulo, boton, texto) = match accion {
            Modo::Desactivar => (
                "Desactivar en el inicio",
                "Desactivar",
                "No se abrirán solos al iniciar sesión. Podrás abrirlos tú cuando quieras.",
            ),
            Modo::Quitar => (
                "Quitar del inicio",
                "Quitar",
                "Su entrada desaparecerá de esta lista y del Administrador de tareas. El programa sigue instalado, y algunos vuelven a añadirse al abrirse o actualizarse.",
            ),
        };
        let mut cuerpo: Vec<View> = vec![
            parrafo(texto).into(),
            parrafo("Windows te pedirá permiso de administrador. Podrás deshacerlo desde Historial.").into(),
        ];
        cuerpo.extend(elegidos.iter().map(|p| match aviso(p) {
            Some(t) => dato(&p.nombre, t),
            None => dato(&p.nombre, if p.empresa.is_empty() { &p.entrada.nombre } else { &p.empresa }),
        }));
        Some(cuadro::<Self>(titulo, format!("{boton} ({})", elegidos.len()), cuerpo, Accion::Decidir, cx))
    }
}
