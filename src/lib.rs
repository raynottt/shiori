#![forbid(unsafe_code)]

//! Minimal application foundation for SHIORI.

pub mod app;
pub mod database;
pub mod storage;
pub mod theme;
pub mod ui;

/// Native application and window name.
pub const APP_NAME: &str = "SHIORI";
