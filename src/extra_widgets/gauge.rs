//! A gauge: a round scale with ticks, labels, colored sections and a
//! needle pointing at a value, like LVGL's scale with a needle.
//!
//! ```rust,ignore
//! use iced_embedded_graphics::extra_widgets::gauge;
//!
//! gauge(0.0..=120.0, self.speed)
//!     .ticks(6, 4)
//!     .section(90.0..=120.0, Color::from_rgb8(0xe0, 0x40, 0x40))
//!     .size(160)
//! ```
use super::shape::{self, Cap, Path};

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::f32::consts::TAU;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::Tree;
use iced_core::{
    Color, Degrees, Element, Font, Layout, Length, Pixels, Point, Radians,
    Rectangle, Size, Vector, Widget, alignment, mouse, renderer,
};

/// The length of the major ticks.
const MAJOR: f32 = 10.0;
/// The length of the minor ticks.
const MINOR: f32 = 5.0;
/// The width of the colored sections along the rim.
const SECTION: f32 = 4.0;

/// Creates a [`Gauge`] showing `value` in `range`.
pub fn gauge<'a, Theme>(
    range: RangeInclusive<f32>,
    value: f32,
) -> Gauge<'a, Theme>
where
    Theme: Catalog,
{
    Gauge::new(range, value)
}

/// A round scale with a needle. See the [module documentation](self).
pub struct Gauge<'a, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<f32>,
    value: f32,
    start: f32,
    sweep: f32,
    major: u16,
    minor: u16,
    labels: bool,
    label_size: Option<Pixels>,
    format: Option<Box<dyn Fn(f32) -> String + 'a>>,
    sections: Vec<(RangeInclusive<f32>, Color)>,
    needle: bool,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Gauge<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Gauge`] showing `value` in `range`.
    ///
    /// The scale starts at the bottom left (135°) and turns three quarters
    /// of a circle clockwise, with 5 major intervals of 4 minor ticks.
    pub fn new(range: RangeInclusive<f32>, value: f32) -> Self {
        Self {
            range,
            value,
            start: Radians::from(Degrees(135.0)).0,
            sweep: Radians::from(Degrees(270.0)).0,
            major: 5,
            minor: 4,
            labels: true,
            label_size: None,
            format: None,
            sections: Vec::new(),
            needle: true,
            width: Length::Fixed(120.0),
            height: Length::Fixed(120.0),
            class: Theme::default(),
        }
    }

    /// Sets where the scale starts (0 points right, angles grow clockwise)
    /// and how far it turns.
    pub fn angles(
        mut self,
        start: impl Into<Radians>,
        sweep: impl Into<Radians>,
    ) -> Self {
        self.start = start.into().0;
        self.sweep = sweep.into().0.clamp(0.0, TAU);
        self
    }

    /// Sets the number of major intervals (a labeled major tick at each
    /// end) and the number of minor ticks in each of them.
    pub fn ticks(mut self, major: u16, minor: u16) -> Self {
        self.major = major.max(1);
        self.minor = minor;
        self
    }

    /// Sets whether the major ticks are labeled (they are by default).
    pub fn labels(mut self, labels: bool) -> Self {
        self.labels = labels;
        self
    }

    /// Sets the text size of the labels (2/3 of the default text size by
    /// default).
    pub fn label_size(mut self, size: impl Into<Pixels>) -> Self {
        self.label_size = Some(size.into());
        self
    }

    /// Sets how the labels are written (whole numbers, or one decimal, by
    /// default).
    pub fn format(mut self, format: impl Fn(f32) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Colors the part of the rim for `range`, e.g. a red zone.
    pub fn section(mut self, range: RangeInclusive<f32>, color: Color) -> Self {
        self.sections.push((range, color));
        self
    }

    /// Sets whether the needle is drawn (it is by default).
    pub fn needle(mut self, needle: bool) -> Self {
        self.needle = needle;
        self
    }

    /// Sets the width of the gauge. The scale is a circle that fits the
    /// bounds.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the gauge.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the width and height of the gauge.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        let size = size.into().0;
        self.width = Length::Fixed(size);
        self.height = Length::Fixed(size);
        self
    }

    /// Sets the style of the gauge.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the gauge.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The angle of a value on the scale.
    fn angle(&self, value: f32) -> f32 {
        let (min, max) = (*self.range.start(), *self.range.end());
        let fraction = if max > min {
            ((value - min) / (max - min)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.start + self.sweep * fraction
    }

    fn label(&self, value: f32) -> String {
        match &self.format {
            Some(format) => format(value),
            None => format_value(value),
        }
    }
}

/// Writes whole numbers without decimals and others with one.
fn format_value(value: f32) -> String {
    // Adding zero turns -0 into 0.
    let rounded = libm::roundf(value) + 0.0;

    if (value - rounded).abs() < 0.05 {
        alloc::format!("{rounded:.0}")
    } else {
        alloc::format!("{value:.1}")
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Gauge<'_, Theme>
where
    Theme: Catalog,
    Renderer: super::Renderer + text::Renderer<Font = Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        layout::atomic(limits, self.width, self.height)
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
        let center = bounds.center();
        let side = bounds.width.min(bounds.height);

        if let Some(face) = style.face {
            renderer.fill_path(&Path::circle(center, side / 2.0), face);
        }

        let rim = side / 2.0 - 2.0;

        for (range, color) in &self.sections {
            renderer.fill_path(
                &Path::arc(
                    center,
                    rim - SECTION / 2.0,
                    SECTION,
                    self.angle(*range.start()),
                    self.angle(*range.end()),
                    Cap::Butt,
                ),
                *color,
            );
        }

        let mut ticks = Path::new();
        let mut minor_ticks = Path::new();
        let count = u32::from(self.major) * (u32::from(self.minor) + 1);

        for i in 0..=count {
            let angle = self.start + self.sweep * i as f32 / count as f32;
            let major = i % (u32::from(self.minor) + 1) == 0;
            let length = if major { MAJOR } else { MINOR };
            let path = if major { &mut ticks } else { &mut minor_ticks };

            path.push_line(
                shape::at(center, rim - length, angle),
                shape::at(center, rim, angle),
                if major { 2.0 } else { 1.0 },
            );
        }

        renderer.fill_path(&minor_ticks, style.minor_ticks);
        renderer.fill_path(&ticks, style.ticks);

        if self.labels {
            let size = self.label_size.unwrap_or_else(|| {
                Pixels(libm::roundf(renderer.default_size().0 * 2.0 / 3.0))
            });
            let radius = rim - MAJOR - 3.0 - size.0 * 0.7;
            let (min, max) = (*self.range.start(), *self.range.end());

            for i in 0..=self.major {
                let value =
                    min + (max - min) * f32::from(i) / f32::from(self.major);

                // A full turn would write the last label over the first.
                if i == self.major && self.sweep >= TAU - 1e-3 {
                    break;
                }

                renderer.fill_text(
                    text::Text {
                        content: self.label(value),
                        bounds: Size::INFINITE,
                        size,
                        line_height: LineHeight::default(),
                        font: renderer.default_font(),
                        align_x: text::Alignment::Center,
                        align_y: alignment::Vertical::Center,
                        shaping: Shaping::Basic,
                        wrapping: Wrapping::None,
                    },
                    shape::at(center, radius, self.angle(value)),
                    style.labels,
                    *viewport,
                );
            }
        }

        if self.needle {
            let angle = self.angle(self.value);
            let tip = shape::at(center, rim - MAJOR - 2.0, angle);
            let tail = shape::at(center, -(rim * 0.12).max(4.0), angle);
            let across = Vector::new(-libm::sinf(angle), libm::cosf(angle));
            let side = |point: Point, half: f32| {
                (point + across * half, point - across * half)
            };
            let (tip_left, tip_right) = side(tip, 0.75);
            let (tail_left, tail_right) = side(tail, 2.5);

            renderer.fill_path(
                &Path::polygon([tail_left, tip_left, tip_right, tail_right]),
                style.needle,
            );
            renderer.fill_path(
                &Path::circle(center, (rim * 0.06).max(4.0)),
                style.needle,
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> From<Gauge<'a, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Theme: Catalog + 'a,
    Renderer: super::Renderer + text::Renderer<Font = Font> + 'a,
{
    fn from(gauge: Gauge<'a, Theme>) -> Self {
        Element::new(gauge)
    }
}

/// The appearance of a [`Gauge`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the dial behind the scale, if any.
    pub face: Option<Color>,
    /// The color of the major ticks.
    pub ticks: Color,
    /// The color of the minor ticks.
    pub minor_ticks: Color,
    /// The color of the labels.
    pub labels: Color,
    /// The color of the needle and its hub.
    pub needle: Color,
}

/// The theme catalog of a [`Gauge`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Gauge`].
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

/// The default style of a [`Gauge`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        face: None,
        ticks: palette.background.base.text,
        minor_ticks: palette.background.strong.color,
        labels: palette.background.base.text,
        needle: palette.primary.base.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_drop_needless_decimals() {
        assert_eq!(format_value(20.0), "20");
        assert_eq!(format_value(-0.01), "0");
        assert_eq!(format_value(2.5), "2.5");
    }

    #[test]
    fn values_map_to_angles_and_clamp() {
        let gauge = Gauge::<'_, iced_widget::Theme>::new(0.0..=100.0, 0.0)
            .angles(0.0, core::f32::consts::PI);

        assert_eq!(gauge.angle(0.0), 0.0);
        assert!(
            (gauge.angle(50.0) - core::f32::consts::FRAC_PI_2).abs() < 1e-6
        );
        assert_eq!(gauge.angle(200.0), core::f32::consts::PI);
        assert_eq!(gauge.angle(-5.0), 0.0);
    }
}
