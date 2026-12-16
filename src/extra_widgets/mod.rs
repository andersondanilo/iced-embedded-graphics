//! Widgets that iced does not have, inspired by
//! [LVGL](https://lvgl.io/docs/open/widgets) (ADR 0024).
//!
//! - [`arc`](mod@arc), [`gauge`](mod@gauge), [`led`](mod@led),
//!   [`spinner`](mod@spinner) and [`chart`](mod@chart) draw filled shapes:
//!   they work with any renderer that implements [`Renderer`], like the
//!   crate's [`Renderer`](crate::Renderer), and do not need the `canvas`
//!   feature.
//! - [`roller`](mod@roller) and the on-screen [`keyboard`](mod@keyboard)
//!   only draw quads and text: they work with any iced text renderer.
pub mod arc;
pub mod chart;
pub mod gauge;
pub mod keyboard;
pub mod led;
pub mod roller;
mod shape;
pub mod spinner;

pub use shape::{Cap, Path, Renderer};

pub use arc::{Arc, arc};
pub use chart::{Chart, chart};
pub use gauge::{Gauge, gauge};
pub use keyboard::{Keyboard, keyboard};
pub use led::{Led, led};
pub use roller::{Roller, roller};
pub use spinner::{Spinner, spinner};
