//! An [`embedded-graphics`] renderer for [iced-nostd], the `no_std` fork of
//! [iced] for microcontrollers.
//!
//! The [`Renderer`] records what widgets draw into a display list and
//! [presents](Renderer::present) it to any `embedded-graphics`
//! [`DrawTarget`](embedded_graphics::draw_target::DrawTarget), strip by strip,
//! through a buffer you provide. A full framebuffer is not needed.
//!
//! [`embedded-graphics`]: https://docs.rs/embedded-graphics
//! [iced-nostd]: https://crates.io/crates/iced_nostd_core
//! [iced]: https://iced.rs
#![no_std]

extern crate alloc;

mod color;
mod convert;
mod damage;
pub mod extra_widgets;
#[cfg(feature = "canvas")]
pub mod geometry;
mod gradient;
#[cfg(feature = "image")]
mod image;
pub mod keyboard;
mod pointer;
mod primitive;
mod quad;
mod raster;
mod renderer;
mod text;
mod touch;

#[cfg(test)]
mod test_display;

pub use color::DisplayColor;
pub use renderer::Renderer;
pub use text::{
    DefaultFonts, Face, FontProvider, GrayFont, ICON_FONT, Paragraph, closest,
};
pub use touch::TouchTracker;

/// Fonts bundled with the crate.
pub mod fonts {
    pub use crate::text::fira_sans;
}

pub use embedded_graphics;
pub use iced_core as core;
pub use iced_runtime as runtime;
pub use iced_widget as widget;

#[cfg(feature = "canvas")]
pub use iced_graphics as graphics;
