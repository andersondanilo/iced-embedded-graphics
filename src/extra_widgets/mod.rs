//! Widgets inspired by [LVGL](https://lvgl.io/docs/open/widgets) that
//! iced does not have, drawn with filled [`Path`]s (ADR 0024).
//!
//! They work with any renderer that implements [`Renderer`], like the
//! crate's [`Renderer`](crate::Renderer), and do not need the `canvas`
//! feature.
pub mod arc;
pub mod chart;
pub mod gauge;
pub mod led;
pub mod roller;
mod shape;
pub mod spinner;

pub use shape::{Cap, Path, Renderer};

pub use arc::{Arc, arc};
pub use chart::{Chart, chart};
pub use gauge::{Gauge, gauge};
pub use led::{Led, led};
pub use roller::{Roller, roller};
pub use spinner::{Spinner, spinner};
