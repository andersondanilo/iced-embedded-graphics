//! An LED: a round light that glows, dims or goes dark, like LVGL's LED.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # use iced_embedded_graphics::widget::row;
//! # struct Status { connected: bool }
//! # impl Status {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::led;
//!
//! row![
//!     led().on(self.connected),
//!     led().color(Color::from_rgb8(0xff, 0x40, 0x40)).brightness(0.5),
//! ]
//! # .into()
//! # }
//! # }
//! ```
use super::shape::{Cache, Path};

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::cell::RefCell;
use iced_core::layout::{self, Limits, Node};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Color, Element, Layout, Length, Pixels, Point, Rectangle, Size, Widget,
    mouse, renderer,
};

/// The glow is drawn as this many circles of falling opacity.
const GLOW_RINGS: u8 = 3;
/// The opacity each glow circle adds at full brightness.
const GLOW_ALPHA: f32 = 0.18;
/// How much light an LED that is off still shows.
const OFF: f32 = 0.3;

/// Creates a lit [`Led`].
pub fn led<'a, Theme>() -> Led<'a, Theme>
where
    Theme: Catalog,
{
    Led::new()
}

/// A round light. See the [module documentation](self).
pub struct Led<'a, Theme>
where
    Theme: Catalog,
{
    brightness: f32,
    color: Option<Color>,
    size: f32,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Led<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a lit [`Led`] of 16 × 16.
    pub fn new() -> Self {
        Self {
            brightness: 1.0,
            color: None,
            size: 16.0,
            class: Theme::default(),
        }
    }

    /// Turns the LED fully on or off.
    pub fn on(mut self, on: bool) -> Self {
        self.brightness = if on { 1.0 } else { 0.0 };
        self
    }

    /// Sets the brightness, from 0 (off) to 1 (fully on).
    pub fn brightness(mut self, brightness: f32) -> Self {
        self.brightness = brightness.clamp(0.0, 1.0);
        self
    }

    /// Sets the color of the light, instead of the one of the style.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the width and height of the LED, glow included. The light
    /// itself is 70% of it.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into().0.max(1.0);
        self
    }

    /// Sets the style of the LED.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the LED.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<Theme> Default for Led<'_, Theme>
where
    Theme: Catalog,
{
    fn default() -> Self {
        Self::new()
    }
}

/// The color of the light at `brightness`: from a dark shade of `color`
/// when off to `color` when fully on.
fn shade(color: Color, brightness: f32) -> Color {
    let light = OFF + (1.0 - OFF) * brightness;

    Color {
        r: color.r * light,
        g: color.g * light,
        b: color.b * light,
        a: color.a,
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Led<'_, Theme>
where
    Theme: Catalog,
    Renderer: super::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.size), Length::Fixed(self.size))
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        layout::atomic(limits, self.size, self.size)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let color = self.color.unwrap_or(theme.style(&self.class).color);
        let center = bounds.center();
        let outer = bounds.width.min(bounds.height) / 2.0;
        let radius = outer * 0.7;

        // The circles only depend on where the LED is: the glow rings from
        // the outside in, then the LED itself.
        let mut circles = tree.state.downcast_ref::<State>().borrow_mut();
        let circles = circles.get((center, outer), || {
            let glow = outer - radius;

            (1..=GLOW_RINGS)
                .rev()
                .map(|ring| {
                    radius + glow * f32::from(ring) / f32::from(GLOW_RINGS)
                })
                .chain([radius])
                .map(|r| Path::circle(center, r))
                .collect()
        });

        let Some((led, rings)) = circles.split_last() else {
            return;
        };

        if self.brightness > 0.0 {
            for ring in rings {
                renderer.fill_path(
                    ring,
                    color.scale_alpha(GLOW_ALPHA * self.brightness),
                );
            }
        }

        renderer.fill_path(led, shade(color, self.brightness));
    }
}

/// The state of an [`Led`]: its circles, and the center and the radius they
/// were built for.
type State = RefCell<Cache<(Point, f32), Vec<Path>>>;

impl<'a, Message, Theme, Renderer> From<Led<'a, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Theme: Catalog + 'a,
    Renderer: super::Renderer + 'a,
{
    fn from(led: Led<'a, Theme>) -> Self {
        Element::new(led)
    }
}

/// The appearance of a [`Led`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the light when it is fully on.
    pub color: Color,
}

/// The theme catalog of a [`Led`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Led`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme) -> Style + 'a>;

impl Catalog for iced_widget::Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        class(self)
    }
}

/// The default style of a [`Led`]: the theme's primary color.
pub fn default(theme: &iced_widget::Theme) -> Style {
    Style {
        color: theme.extended_palette().primary.base.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leds_dim_towards_a_dark_shade() {
        let red = Color::from_rgb(1.0, 0.0, 0.0);

        assert_eq!(shade(red, 1.0), red);
        assert_eq!(shade(red, 0.0), Color::from_rgb(OFF, 0.0, 0.0));
    }
}
