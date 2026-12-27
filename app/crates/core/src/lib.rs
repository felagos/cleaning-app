//! Core of the application: what can be changed, how it is decided and how it is undone.
//!
//! It does not call Windows. Whatever it needs from outside goes through the [`ports`], which another
//! crate implements. Each feature of the application is a folder:
//!
//! * those that change something recoverable implement [`area::ReversibleArea`];
//! * [`cleanup`] deletes with no way back, so it follows its own path.

pub mod area;
pub mod catalog;
pub mod change;
pub mod cleanup;
pub mod commands;
pub mod engine;
#[cfg(any(test, feature = "memory"))]
pub mod memory;
pub mod message;
pub mod ports;
pub mod preferences;
mod programs;
pub mod registry;
pub mod startup;
pub mod uninstall;
