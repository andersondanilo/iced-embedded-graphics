//! Widgets that iced does not have, inspired by
//! [LVGL](https://lvgl.io/docs/open/widgets) (ADR 0024).
//!
//! - [`arc`](mod@arc), [`clock`](mod@clock), [`gauge`](mod@gauge),
//!   [`led`](mod@led),
//!   [`spinner`](mod@spinner), [`chart`](mod@chart),
//!   [`tile_view`](mod@tile_view), [`tab_view`](mod@tab_view) and the status
//!   icons of
//!   [`indicator`](mod@indicator) draw filled shapes:
//!   they work with any renderer that implements [`Renderer`], like the
//!   crate's [`Renderer`](crate::Renderer), and do not need the `canvas`
//!   feature.
//! - [`bar`](mod@bar), [`button_matrix`](mod@button_matrix),
//!   [`calendar`](mod@calendar), [`list`](mod@list),
//!   [`message_box`](mod@message_box), [`toast`](mod@toast),
//!   [`roller`](mod@roller), [`scale`](mod@scale), [`spinbox`](mod@spinbox) and the on-screen
//!   [`keyboard`](mod@keyboard) only draw quads and text: they work with any
//!   iced (text) renderer.
pub mod arc;
pub mod bar;
pub mod button_matrix;
pub mod calendar;
pub mod chart;
pub mod clock;
pub mod gauge;
pub mod indicator;
pub mod keyboard;
pub mod led;
pub mod list;
pub mod message_box;
pub mod roller;
pub mod scale;
mod shape;
pub mod spinbox;
pub mod spinner;
pub mod tab_view;
pub mod tile_view;
pub mod toast;

pub use shape::{Cap, Path, Renderer};

pub use arc::{Arc, arc};
pub use bar::{Bar, bar};
pub use button_matrix::{ButtonMatrix, button_matrix};
pub use calendar::{Calendar, calendar};
pub use chart::{Chart, chart};
pub use clock::{Clock, clock};
pub use gauge::{Gauge, gauge};
pub use indicator::{Battery, Signal, Wifi, battery, signal, wifi};
pub use keyboard::{Keyboard, keyboard};
pub use led::{Led, led};
pub use list::{List, list};
pub use message_box::{MessageBox, message_box};
pub use roller::{Roller, roller};
pub use scale::{Scale, scale};
pub use spinbox::{Spinbox, spinbox};
pub use spinner::{Spinner, spinner};
pub use tab_view::{TabView, tab_view};
pub use tile_view::{TileView, tile_view};
pub use toast::{Toast, toast};

/// Converts a value computed in `f64` to the value type of a widget:
/// exactly for floats, rounded to the nearest for integers (a plain
/// conversion would truncate them).
pub(crate) fn number<T>(value: f64) -> Option<T>
where
    T: Copy + Into<f64> + num_traits::FromPrimitive,
{
    let converted = T::from_f64(value)?;
    let error = libm::fabs(converted.into() - value);

    if error <= 1e-6 * libm::fabs(value).max(1.0) {
        Some(converted)
    } else {
        T::from_f64(libm::round(value))
    }
}

/// Writes whole numbers without decimals and others with one: the
/// default labels of gauges and charts.
pub(crate) fn format_value(value: f64) -> alloc::string::String {
    // Adding zero turns -0 into 0.
    let rounded = libm::round(value) + 0.0;

    if libm::fabs(value - rounded) < 0.05 {
        alloc::format!("{rounded:.0}")
    } else {
        alloc::format!("{value:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::{format_value, number};

    #[test]
    fn labels_drop_needless_decimals() {
        assert_eq!(format_value(20.0), "20");
        assert_eq!(format_value(-0.01), "0");
        assert_eq!(format_value(2.5), "2.5");
    }

    #[test]
    fn numbers_convert_exactly_or_round() {
        assert_eq!(number::<f32>(0.3), Some(0.3));
        assert_eq!(number::<u8>(5.6), Some(6));
        assert_eq!(number::<u8>(5.4), Some(5));
        assert_eq!(number::<i32>(-2.5), Some(-3));
        assert_eq!(number::<u8>(300.0), None);
    }
}
