//! A scale: a straight ruler with ticks, labels and colored sections,
//! horizontal or vertical, like LVGL's scale. The straight sibling of the
//! [`gauge`](mod@super::gauge), to put next to a [`bar`](mod@super::bar) or
//! a [`chart`](mod@super::chart).
//!
//! The ticks are 1 and 2 pixel quads at whole pixel positions, so a scale
//! is crisp on any screen. Labels that would stick out of the scale (the
//! first and last) are aligned to its ends instead of centered on their tick.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::{Theme, column};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # struct Tank { level: f32 }
//! # impl Tank {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::{bar, scale};
//!
//! column![
//!     bar(0.0..=100.0, self.level),
//!     scale(0.0..=100.0)
//!         .ticks(5, 1)
//!         .section(80.0..=100.0, Color::from_rgb8(0xe0, 0x40, 0x40)),
//! ]
//! # .into()
//! # }
//! # }
//! ```
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::Tree;
use iced_core::{
    Color, Element, Font, Layout, Length, Pixels, Point, Rectangle, Size,
    Widget, alignment, mouse, renderer,
};

/// The length of the major ticks.
const MAJOR: f32 = 6.0;
/// The length of the minor ticks.
const MINOR: f32 = 3.0;
/// The space between the ticks and the labels.
const GAP: f32 = 2.0;
/// The width of the colored sections along the line.
const SECTION: f32 = 3.0;
/// How many label heights a vertical scale makes room for next to its
/// ticks: enough for 4 characters.
const LABEL_WIDTH: f32 = 2.5;

/// Creates a horizontal [`Scale`] of `range`. The values can be any number
/// type: `f32`, `u8`, `i32`...
pub fn scale<'a, T, Theme>(range: RangeInclusive<T>) -> Scale<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    Scale::new(range)
}

/// A straight scale. See the [module documentation](self).
pub struct Scale<'a, T, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    major: u16,
    minor: u16,
    labels: bool,
    label_size: Option<Pixels>,
    format: Option<Box<dyn Fn(f64) -> String + 'a>>,
    sections: Vec<(RangeInclusive<T>, Color)>,
    vertical: bool,
    mirrored: bool,
    length: Length,
    class: Theme::Class<'a>,
}

impl<'a, T, Theme> Scale<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    /// Creates a horizontal [`Scale`] of `range`, as wide as it can be, with
    /// 5 major intervals of 4 minor ticks, labels below the line.
    pub fn new(range: RangeInclusive<T>) -> Self {
        Self {
            range,
            major: 5,
            minor: 4,
            labels: true,
            label_size: None,
            format: None,
            sections: Vec::new(),
            vertical: false,
            mirrored: false,
            length: Length::Fill,
            class: Theme::default(),
        }
    }

    /// Sets the number of major intervals (labeled, with long ticks) and of
    /// minor ticks in each of them.
    pub fn ticks(mut self, major: u16, minor: u16) -> Self {
        self.major = major.max(1);
        self.minor = minor;
        self
    }

    /// Sets whether the labels are shown (they are by default).
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Sets the size of the labels (two thirds of the default text size by
    /// default).
    pub fn label_size(mut self, size: impl Into<Pixels>) -> Self {
        self.label_size = Some(size.into());
        self
    }

    /// Sets how values are written as labels (whole numbers without
    /// decimals and others with one by default).
    pub fn format(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Adds a colored section along the line.
    pub fn section(mut self, range: RangeInclusive<T>, color: Color) -> Self {
        self.sections.push((range, color));
        self
    }

    /// Makes the scale vertical: the minimum is at the bottom and the labels
    /// are on the left of the line.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Puts the ticks and labels on the other side of the line: above it
    /// for a horizontal scale, on its right for a vertical one.
    pub fn mirrored(mut self) -> Self {
        self.mirrored = true;
        self
    }

    /// Sets the length of the scale: its width, or its height if it is
    /// [vertical](Self::vertical).
    pub fn length(mut self, length: impl Into<Length>) -> Self {
        self.length = length.into();
        self
    }

    /// Sets the style of the scale.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the scale.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn bounds(&self) -> (f64, f64) {
        ((*self.range.start()).into(), (*self.range.end()).into())
    }

    /// Where `value` is along a scale `length` pixels long, from its
    /// minimum end, rounded to a whole pixel and kept in the scale.
    fn position(&self, value: impl Into<f64>, length: f32) -> f32 {
        let (min, max) = self.bounds();
        let fraction = if max > min {
            ((value.into() - min) / (max - min)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        libm::roundf(length * fraction)
    }

    fn label(&self, value: f64) -> String {
        match &self.format {
            Some(format) => format(value),
            None => super::format_value(value),
        }
    }

    /// The size of the labels, given the default text size.
    fn label_pixels(&self, default: Pixels) -> f32 {
        self.label_size
            .unwrap_or_else(|| Pixels(libm::roundf(default.0 * 2.0 / 3.0)))
            .0
    }

    /// The extent of the scale across its line, given the default text size.
    fn depth(&self, default: Pixels) -> f32 {
        if !self.labels {
            return MAJOR;
        }

        let label = self.label_pixels(default);

        MAJOR
            + GAP
            + if self.vertical {
                libm::ceilf(label * LABEL_WIDTH)
            } else {
                libm::ceilf(label * 1.2)
            }
    }

    /// The area of a mark centered at `along` pixels from the minimum end
    /// of the line, `thickness` wide along the scale and `depth` deep from
    /// the line across it.
    fn mark(
        &self,
        bounds: Rectangle,
        along: f32,
        thickness: f32,
        depth: f32,
    ) -> Rectangle {
        if self.vertical {
            let y = (bounds.y + bounds.height - along - thickness / 2.0)
                .clamp(bounds.y, bounds.y + bounds.height - thickness);
            let x = if self.mirrored {
                bounds.x
            } else {
                bounds.x + bounds.width - depth
            };

            Rectangle::new(Point::new(x, y), Size::new(depth, thickness))
        } else {
            let x = (bounds.x + along - thickness / 2.0)
                .clamp(bounds.x, bounds.x + bounds.width - thickness);
            let y = if self.mirrored {
                bounds.y + bounds.height - depth
            } else {
                bounds.y
            };

            Rectangle::new(Point::new(x, y), Size::new(thickness, depth))
        }
    }
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Scale<'_, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    fn size(&self) -> Size<Length> {
        if self.vertical {
            Size::new(Length::Shrink, self.length)
        } else {
            Size::new(self.length, Length::Shrink)
        }
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let depth = Length::Fixed(self.depth(renderer.default_size()));

        if self.vertical {
            layout::atomic(limits, depth, self.length)
        } else {
            layout::atomic(limits, self.length, depth)
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let style = theme.style(&self.class);
        let length = if self.vertical {
            bounds.height
        } else {
            bounds.width
        };
        let quad = |renderer: &mut Renderer, area: Rectangle, color: Color| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: area,
                    ..renderer::Quad::default()
                },
                color,
            );
        };

        quad(
            renderer,
            self.mark(bounds, length / 2.0, length, 1.0),
            style.line,
        );

        for (range, color) in &self.sections {
            let from = self.position(*range.start(), length);
            let to = self.position(*range.end(), length);

            quad(
                renderer,
                self.mark(bounds, (from + to) / 2.0, to - from, SECTION),
                *color,
            );
        }

        let count = u32::from(self.major) * (u32::from(self.minor) + 1);

        for i in 0..=count {
            let major = i % (u32::from(self.minor) + 1) == 0;
            let along = libm::roundf(length * i as f32 / count as f32);
            let (thickness, depth, color) = if major {
                (2.0, MAJOR, style.ticks)
            } else {
                (1.0, MINOR, style.minor_ticks)
            };

            quad(renderer, self.mark(bounds, along, thickness, depth), color);
        }

        if !self.labels {
            return;
        }

        let size = Pixels(self.label_pixels(renderer.default_size()));
        let (min, max) = self.bounds();

        for i in 0..=self.major {
            let value =
                min + (max - min) * f64::from(i) / f64::from(self.major);
            let along = self.position(value, length);
            let (first, last) = (i == 0, i == self.major);

            let (point, align_x, align_y) = if self.vertical {
                let x = if self.mirrored {
                    bounds.x + MAJOR + GAP
                } else {
                    bounds.x + bounds.width - MAJOR - GAP
                };

                (
                    Point::new(x, bounds.y + bounds.height - along),
                    if self.mirrored {
                        text::Alignment::Left
                    } else {
                        text::Alignment::Right
                    },
                    if first {
                        alignment::Vertical::Bottom
                    } else if last {
                        alignment::Vertical::Top
                    } else {
                        alignment::Vertical::Center
                    },
                )
            } else {
                let y = if self.mirrored {
                    bounds.y + bounds.height - MAJOR - GAP
                } else {
                    bounds.y + MAJOR + GAP
                };

                (
                    Point::new(bounds.x + along, y),
                    if first {
                        text::Alignment::Left
                    } else if last {
                        text::Alignment::Right
                    } else {
                        text::Alignment::Center
                    },
                    if self.mirrored {
                        alignment::Vertical::Bottom
                    } else {
                        alignment::Vertical::Top
                    },
                )
            };

            renderer.fill_text(
                text::Text {
                    content: self.label(value),
                    bounds: Size::INFINITE,
                    size,
                    line_height: LineHeight::default(),
                    font: renderer.default_font(),
                    align_x,
                    align_y,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                },
                point,
                style.labels,
                *viewport,
            );
        }
    }
}

impl<'a, T, Message, Theme, Renderer> From<Scale<'a, T, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: Copy + Into<f64> + 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(scale: Scale<'a, T, Theme>) -> Self {
        Element::new(scale)
    }
}

/// The appearance of a [`Scale`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the line the ticks stand on.
    pub line: Color,
    /// The color of the major ticks.
    pub ticks: Color,
    /// The color of the minor ticks.
    pub minor_ticks: Color,
    /// The color of the labels.
    pub labels: Color,
}

/// The theme catalog of a [`Scale`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Scale`].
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

/// The default style of a [`Scale`], from the theme's palette: like the
/// [`gauge`](super::gauge::default)'s.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        line: palette.background.strong.color,
        ticks: palette.background.base.text,
        minor_ticks: palette.background.strong.color,
        labels: palette.background.base.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type S = Scale<'static, f32, iced_widget::Theme>;

    #[test]
    fn values_map_to_whole_pixels_and_clamp() {
        let scale = S::new(0.0..=100.0);

        assert_eq!(scale.position(0.0, 200.0), 0.0);
        assert_eq!(scale.position(50.0, 200.0), 100.0);
        assert_eq!(scale.position(33.3, 200.0), 67.0);
        assert_eq!(scale.position(500.0, 200.0), 200.0);
        assert_eq!(scale.position(-5.0, 200.0), 0.0);
        assert_eq!(S::new(1.0..=1.0).position(1.0, 200.0), 0.0);
    }

    #[test]
    fn marks_stay_inside_the_scale() {
        let bounds =
            Rectangle::new(Point::new(10.0, 20.0), Size::new(100.0, 30.0));
        let scale = S::new(0.0..=1.0);

        // A tick at the start sticks to the left edge, not out of it.
        assert_eq!(
            scale.mark(bounds, 0.0, 2.0, MAJOR),
            Rectangle::new(Point::new(10.0, 20.0), Size::new(2.0, MAJOR))
        );
        assert_eq!(
            scale.mark(bounds, 100.0, 2.0, MAJOR).x,
            bounds.x + bounds.width - 2.0
        );

        // A mirrored scale stands on the bottom edge.
        assert_eq!(scale.mirrored().mark(bounds, 50.0, 1.0, MAJOR).y, 44.0);
    }

    #[test]
    fn vertical_scales_grow_upwards() {
        let bounds =
            Rectangle::new(Point::new(0.0, 0.0), Size::new(30.0, 100.0));
        let scale = S::new(0.0..=1.0).vertical();

        assert_eq!(scale.mark(bounds, 0.0, 1.0, 1.0).y, 99.0);
        assert_eq!(scale.mark(bounds, 100.0, 1.0, 1.0).y, 0.0);
        // The line is on the right.
        assert_eq!(scale.mark(bounds, 50.0, 1.0, 1.0).x, 29.0);
    }

    #[test]
    fn labels_make_room() {
        let default = Pixels(16.0);

        assert_eq!(S::new(0.0..=1.0).labels(false).depth(default), MAJOR);
        assert!(S::new(0.0..=1.0).depth(default) > MAJOR + GAP);
        assert!(
            S::new(0.0..=1.0).vertical().depth(default)
                > S::new(0.0..=1.0).depth(default)
        );
    }
}
