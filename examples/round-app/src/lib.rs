//! Demo UIs for 240×240 round displays (e.g. the GC9A01 of the
//! ESP32-2424S012), shared by the desktop simulator (`cargo run -p simulator
//! --bin round`) and the firmware in `examples/esp32-2424s012`.
//!
//! - [`Thermostat`]: an [`arc`](iced_embedded_graphics::extra_widgets::arc)
//!   along the rim, buttons and a toggler.
//! - [`wifi::WifiSetup`]: two text inputs typed with the on-screen keyboard.
//! - [`extra_widgets::ExtraWidgets`]: a tour of the arc, gauge, LED,
//!   spinner, roller, chart, clock, status icons, list, spinbox, toast and
//!   calendar.
#![no_std]

extern crate alloc;

pub mod extra_widgets;
mod thermostat;
pub mod wifi;

pub use thermostat::{MAX, MIN, Message, Thermostat};

use embedded_graphics::pixelcolor::Rgb565;
use iced_embedded_graphics::core::{Font, Pixels};
use iced_embedded_graphics::fonts::fira_sans;
use iced_embedded_graphics::{DefaultFonts, Face, FontProvider, Renderer};

/// The width and height of the display, in pixels.
pub const SIZE: u32 = 240;

/// The renderer: RGB565 with [`RoundFonts`].
pub type R = Renderer<Rgb565, RoundFonts>;

/// The default fonts, plus Fira Sans 32 px for text of 28 px or more.
///
/// Only the sizes referenced here are linked into the firmware.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoundFonts;

impl FontProvider for RoundFonts {
    fn resolve(font: Font, size: Pixels) -> Face {
        if size.0 >= 28.0 && font.family != Font::MONOSPACE.family {
            Face::Gray(&fira_sans::REGULAR_32)
        } else {
            DefaultFonts::resolve(font, size)
        }
    }
}
