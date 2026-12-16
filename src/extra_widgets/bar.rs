//! A bar: a value, or a range of values, as a filled part of a track,
//! horizontal or vertical, like LVGL's bar.
//!
//! Unlike iced's progress bar, the indicator can start anywhere: at a
//! second value (a range, e.g. today's low and high temperatures), or at
//! zero for values around a center.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, column};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # struct Weather { low: f32, high: f32, wind: i8 }
//! # impl Weather {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::bar;
//!
//! column![
//!     // From the low to the high of the day.
//!     bar(-10.0..=40.0, self.high).start(self.low),
//!     // Around zero, left or right.
//!     bar(-50..=50, self.wind).start(0),
//! ]
//! # .into()
//! # }
//! # }
//! ```
use alloc::boxed::Box;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::widget::tree::Tree;
use iced_core::{
    Background, Border, Element, Layout, Length, Point, Rectangle, Size,
    Widget, mouse, renderer,
};

/// Creates a horizontal [`Bar`] filled from the minimum of `range` to
/// `value`. The value can be any number type.
pub fn bar<'a, T, Theme>(
    range: RangeInclusive<T>,
    value: T,
) -> Bar<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    Bar::new(range, value)
}

/// A value or a range of values on a track. See the
/// [module documentation](self).
pub struct Bar<'a, T, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    value: T,
    start: Option<T>,
    vertical: bool,
    length: Length,
    girth: Length,
    class: Theme::Class<'a>,
}

impl<'a, T, Theme> Bar<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    /// The default girth of a bar.
    pub const DEFAULT_GIRTH: f32 = 10.0;

    /// Creates a horizontal [`Bar`] filled from the minimum of `range` to
    /// `value`.
    pub fn new(range: RangeInclusive<T>, value: T) -> Self {
        Self {
            range,
            value,
            start: None,
            vertical: false,
            length: Length::Fill,
            girth: Length::Fixed(Self::DEFAULT_GIRTH),
            class: Theme::default(),
        }
    }

    /// Fills the bar from `start` instead of the minimum: the indicator
    /// goes from `start` to the value, whichever is larger.
    pub fn start(mut self, start: T) -> Self {
        self.start = Some(start);
        self
    }

    /// Makes the bar vertical, filled from the bottom.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Sets the length of the bar: its width, or its height if vertical
    /// (fills the space by default).
    pub fn length(mut self, length: impl Into<Length>) -> Self {
        self.length = length.into();
        self
    }

    /// Sets the girth of the bar: its height, or its width if vertical (10
    /// by default).
    pub fn girth(mut self, girth: impl Into<Length>) -> Self {
        self.girth = girth.into();
        self
    }

    /// Sets the style of the bar.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the bar.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The filled part, as fractions of the track from its start (left or
    /// bottom).
    fn filled(&self) -> (f32, f32) {
        let min: f64 = (*self.range.start()).into();
        let max: f64 = (*self.range.end()).into();
        let fraction = |value: T| {
            if max > min {
                ((value.into() - min) / (max - min)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            }
        };

        let value = fraction(self.value);
        let start = self.start.map_or(0.0, fraction);

        (start.min(value), start.max(value))
    }

    fn size(&self) -> (Length, Length) {
        if self.vertical {
            (self.girth, self.length)
        } else {
            (self.length, self.girth)
        }
    }
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Bar<'_, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
    Renderer: iced_core::Renderer,
{
    fn size(&self) -> Size<Length> {
        let (width, height) = self.size();

        Size::new(width, height)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let (width, height) = self.size();

        layout::atomic(limits, width, height)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let style = theme.style(&self.class);

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: style.border,
                ..renderer::Quad::default()
            },
            style.background,
        );

        let (from, to) = self.filled();

        if to <= from {
            return;
        }

        let indicator = if self.vertical {
            let bottom = bounds.y + bounds.height;

            Rectangle::new(
                Point::new(bounds.x, bottom - bounds.height * to),
                Size::new(bounds.width, bounds.height * (to - from)),
            )
        } else {
            Rectangle::new(
                Point::new(bounds.x + bounds.width * from, bounds.y),
                Size::new(bounds.width * (to - from), bounds.height),
            )
        };

        renderer.fill_quad(
            renderer::Quad {
                bounds: indicator,
                border: Border {
                    radius: style.border.radius,
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            style.indicator,
        );
    }
}

impl<'a, T, Message, Theme, Renderer> From<Bar<'a, T, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: Copy + Into<f64> + 'a,
    Theme: Catalog + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    fn from(bar: Bar<'a, T, Theme>) -> Self {
        Element::new(bar)
    }
}

/// The appearance of a [`Bar`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the track.
    pub background: Background,
    /// The background of the filled part.
    pub indicator: Background,
    /// The border of the track; its radius also rounds the filled part.
    pub border: Border,
}

/// The theme catalog of a [`Bar`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Bar`].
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

/// The default style of a [`Bar`], from the theme's palette: like iced's
/// progress bar.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: palette.background.strong.color.into(),
        indicator: palette.primary.base.color.into(),
        border: Border {
            radius: (Bar::<f32, iced_widget::Theme>::DEFAULT_GIRTH / 2.0)
                .into(),
            ..Border::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type B = Bar<'static, f32, iced_widget::Theme>;

    #[test]
    fn bars_fill_from_the_minimum_or_the_start() {
        assert_eq!(B::new(0.0..=10.0, 4.0).filled(), (0.0, 0.4));
        assert_eq!(B::new(0.0..=10.0, 4.0).start(8.0).filled(), (0.4, 0.8));
        assert_eq!(B::new(-5.0..=5.0, -2.5).start(0.0).filled(), (0.25, 0.5));
        assert_eq!(B::new(0.0..=10.0, 20.0).start(-3.0).filled(), (0.0, 1.0));
        assert_eq!(B::new(1.0..=1.0, 1.0).filled(), (0.0, 0.0));
    }

    #[test]
    fn integer_bars() {
        let bar = Bar::<'_, i8, iced_widget::Theme>::new(-50..=50, 25).start(0);

        assert_eq!(bar.filled(), (0.5, 0.75));
    }
}
