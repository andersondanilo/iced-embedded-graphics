//! A gauge: a round scale with ticks, labels, colored sections and a
//! needle pointing at a value, like LVGL's scale with a needle.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # struct Car { speed: f32 }
//! # impl Car {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::gauge;
//!
//! gauge(0.0..=120.0, self.speed)
//!     .ticks(6, 4)
//!     .section(90.0..=120.0, Color::from_rgb8(0xe0, 0x40, 0x40))
//!     .size(160)
//! #   .into()
//! # }
//! # }
//! ```
use super::shape::{self, Cache, Cap, Path};

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::f32::consts::TAU;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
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

/// Creates a [`Gauge`] showing `value` in `range`. The value can be any
/// number type: `f32`, `u8`, `i32`...
pub fn gauge<'a, T, Theme>(
    range: RangeInclusive<T>,
    value: T,
) -> Gauge<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    Gauge::new(range, value)
}

/// A round scale with a needle. See the [module documentation](self).
pub struct Gauge<'a, T, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    value: T,
    start: f32,
    sweep: f32,
    major: u16,
    minor: u16,
    labels: bool,
    label_size: Option<Pixels>,
    format: Option<Box<dyn Fn(f64) -> String + 'a>>,
    sections: Vec<(RangeInclusive<T>, Color)>,
    needle: bool,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, T, Theme> Gauge<'a, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
{
    /// Creates a [`Gauge`] showing `value` in `range`.
    ///
    /// The scale starts at the bottom left (135°) and turns three quarters
    /// of a circle clockwise, with 5 major intervals of 4 minor ticks.
    pub fn new(range: RangeInclusive<T>, value: T) -> Self {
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
    pub fn format(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Colors the part of the rim for `range`, e.g. a red zone.
    pub fn section(mut self, range: RangeInclusive<T>, color: Color) -> Self {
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
    fn angle(&self, value: impl Into<f64>) -> f32 {
        let (min, max) = self.bounds();
        let fraction = if max > min {
            ((value.into() - min) / (max - min)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        self.start + self.sweep * fraction
    }

    fn bounds(&self) -> (f64, f64) {
        ((*self.range.start()).into(), (*self.range.end()).into())
    }

    fn label(&self, value: f64) -> String {
        match &self.format {
            Some(format) => format(value),
            None => super::format_value(value),
        }
    }
}

/// What the [`Dial`] of a [`Gauge`] is built from.
#[derive(Debug, PartialEq)]
struct Key {
    center: Point,
    side: f32,
    start: f32,
    sweep: f32,
    major: u16,
    minor: u16,
    /// The angles of the ends of each section.
    sections: Vec<[f32; 2]>,
}

/// The parts of a [`Gauge`] that do not move.
#[derive(Debug)]
struct Dial {
    face: Path,
    sections: Vec<Path>,
    minor_ticks: Path,
    ticks: Path,
    hub: Path,
}

/// The state of a [`Gauge`].
#[derive(Debug, Default)]
struct State {
    dial: RefCell<Cache<Key, Dial>>,
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Gauge<'_, T, Theme>
where
    T: Copy + Into<f64>,
    Theme: Catalog,
    Renderer: super::Renderer + text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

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
        tree: &Tree,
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
        let rim = side / 2.0 - 2.0;

        // What does not move is built once: the face, the sections and
        // the ticks only depend on where the gauge is and on its scale.
        let key = Key {
            center,
            side,
            start: self.start,
            sweep: self.sweep,
            major: self.major,
            minor: self.minor,
            sections: self
                .sections
                .iter()
                .map(|(range, _)| {
                    [self.angle(*range.start()), self.angle(*range.end())]
                })
                .collect(),
        };

        let mut dial = tree.state.downcast_ref::<State>().dial.borrow_mut();
        let dial = dial.get(key, || {
            let mut ticks = Path::new();
            let mut minor_ticks = Path::new();
            let count = u32::from(self.major) * (u32::from(self.minor) + 1);

            for i in 0..=count {
                let angle = self.start + self.sweep * i as f32 / count as f32;
                let major = i % (u32::from(self.minor) + 1) == 0;
                let length = if major { MAJOR } else { MINOR };
                let path = if major { &mut ticks } else { &mut minor_ticks };

                let direction = shape::direction(angle);

                path.push_line(
                    shape::along(center, rim - length, direction),
                    shape::along(center, rim, direction),
                    if major { 2.0 } else { 1.0 },
                );
            }

            Dial {
                face: Path::circle(center, side / 2.0),
                sections: self
                    .sections
                    .iter()
                    .map(|(range, _)| {
                        Path::arc(
                            center,
                            rim - SECTION / 2.0,
                            SECTION,
                            self.angle(*range.start()),
                            self.angle(*range.end()),
                            Cap::Butt,
                        )
                    })
                    .collect(),
                minor_ticks,
                ticks,
                hub: Path::circle(center, (rim * 0.06).max(4.0)),
            }
        });

        if let Some(face) = style.face {
            renderer.fill_path(&dial.face, face);
        }

        for (path, (_, color)) in dial.sections.iter().zip(&self.sections) {
            renderer.fill_path(path, *color);
        }

        renderer.fill_path(&dial.minor_ticks, style.minor_ticks);
        renderer.fill_path(&dial.ticks, style.ticks);

        if self.labels {
            let size = self.label_size.unwrap_or_else(|| {
                Pixels(libm::roundf(renderer.default_size().0 * 2.0 / 3.0))
            });
            let radius = rim - MAJOR - 3.0 - size.0 * 0.7;
            let (min, max) = self.bounds();

            for i in 0..=self.major {
                let value =
                    min + (max - min) * f64::from(i) / f64::from(self.major);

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
            let direction = shape::direction(angle);
            let tip = shape::along(center, rim - MAJOR - 2.0, direction);
            let tail = shape::along(center, -(rim * 0.12).max(4.0), direction);
            let (cos, sin) = direction.cos_sin();
            let across = Vector::new(-sin, cos);
            let side = |point: Point, half: f32| {
                (point + across * half, point - across * half)
            };
            let (tip_left, tip_right) = side(tip, 0.75);
            let (tail_left, tail_right) = side(tail, 2.5);

            renderer.fill_path(
                &Path::polygon([tail_left, tip_left, tip_right, tail_right]),
                style.needle,
            );
            renderer.fill_path(&dial.hub, style.needle);
        }
    }
}

impl<'a, T, Message, Theme, Renderer> From<Gauge<'a, T, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: Copy + Into<f64> + 'a,
    Theme: Catalog + 'a,
    Renderer: super::Renderer + text::Renderer<Font = Font> + 'a,
{
    fn from(gauge: Gauge<'a, T, Theme>) -> Self {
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
    fn values_map_to_angles_and_clamp() {
        let gauge = Gauge::<'_, f32, iced_widget::Theme>::new(0.0..=100.0, 0.0)
            .angles(0.0, core::f32::consts::PI);

        assert_eq!(gauge.angle(0.0), 0.0);
        assert_eq!(gauge.angle(100_u8), core::f32::consts::PI);
        assert!(
            (gauge.angle(50.0) - core::f32::consts::FRAC_PI_2).abs() < 1e-6
        );
        assert_eq!(gauge.angle(200.0), core::f32::consts::PI);
        assert_eq!(gauge.angle(-5.0), 0.0);
    }
}
