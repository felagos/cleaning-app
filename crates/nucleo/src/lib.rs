//! Núcleo de la aplicación: qué se puede cambiar, cómo se decide y cómo se deshace.
//!
//! No llama a Windows. Lo que necesita de fuera lo pide a través de los [`puertos`], y otro crate
//! los implementa. Cada función de la aplicación es una carpeta:
//!
//! * las que cambian algo que se puede recuperar implementan [`area::AreaReversible`];
//! * la [`limpieza`] borra sin vuelta atrás, así que tiene su propio camino.

pub mod area;
pub mod cambio;
pub mod catalogo;
pub mod inicio;
pub mod limpieza;
#[cfg(any(test, feature = "memoria"))]
pub mod memoria;
pub mod motor;
pub mod ordenes;
mod programas;
pub mod puertos;
pub mod registro;
