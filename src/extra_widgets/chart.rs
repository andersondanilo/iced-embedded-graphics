//! A chart of one or more series of values, as lines or bars, over a grid,
//! like LVGL's chart.
//!
//! A series can be a slice, a `Vec`, an array or a `VecDeque`: keep a
//! sliding window of samples in a `VecDeque` and push new ones at the back.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # use std::collections::VecDeque;
//! # struct Weather { temperatures: VecDeque<f32> }
//! # impl Weather {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::chart;
//!
//! chart()
//!     .series(&self.temperatures, Color::from_rgb8(0xff, 0x8a, 0x3d))
//!     .range(10.0..=30.0)
//!     .labels(true)
//!     .height(80)
//! #   .into()
//! # }
//! # }
//! ```
use super::shape::Path;

use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Paragraph as _, Shaping, Wrapping};
use iced_core::widget::tree::Tree;
use iced_core::{
    Background, Border, Color, Element, Font, Layout, Length, Pixels, Point,
    Rectangle, Size, Widget, alignment, mouse, renderer,
};

/// The space between the labels and the plot.
const LABEL_GAP: f32 = 4.0;

/// The values of a series: one or two slices, one after the other (the two
/// halves of a `VecDeque`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Values<'a> {
    front: &'a [f32],
    back: &'a [f32],
}

impl<'a> Values<'a> {
    /// The values of `front`, then those of `back`.
    pub fn new(front: &'a [f32], back: &'a [f32]) -> Self {
        Self { front, back }
    }

    /// The number of values.
    pub fn len(&self) -> usize {
        self.front.len() + self.back.len()
    }

    /// Returns `true` if there are no values.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The values, in order.
    pub fn iter(&self) -> impl Iterator<Item = f32> + 'a {
        self.front.iter().chain(self.back).copied()
    }
}

impl<'a> From<&'a [f32]> for Values<'a> {
    fn from(values: &'a [f32]) -> Self {
        Self::new(values, &[])
    }
}

impl<'a, const N: usize> From<&'a [f32; N]> for Values<'a> {
    fn from(values: &'a [f32; N]) -> Self {
        Self::new(values, &[])
    }
}

impl<'a> From<&'a Vec<f32>> for Values<'a> {
    fn from(values: &'a Vec<f32>) -> Self {
        Self::new(values, &[])
    }
}

impl<'a> From<&'a VecDeque<f32>> for Values<'a> {
    fn from(values: &'a VecDeque<f32>) -> Self {
        let (front, back) = values.as_slices();
        Self::new(front, back)
    }
}

/// Creates an empty [`Chart`]; add series with [`Chart::series`].
pub fn chart<'a, Theme>() -> Chart<'a, Theme>
where
    Theme: Catalog,
{
    Chart::new()
}

/// How a [`Chart`] draws its series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Lines through the values.
    #[default]
    Line,
    /// A bar for each value, side by side for each series.
    Bar,
}

/// A chart of series of values. See the [module documentation](self).
pub struct Chart<'a, Theme>
where
    Theme: Catalog,
{
    series: Vec<(Values<'a>, Color)>,
    kind: Kind,
    range: Option<RangeInclusive<f32>>,
    divisions: (u16, u16),
    line_width: f32,
    points: Option<f32>,
    labels: bool,
    label_size: Option<Pixels>,
    format: Option<Box<dyn Fn(f64) -> String + 'a>>,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Chart<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates an empty line [`Chart`] filling the width, 100 high, with 3
    /// horizontal and 5 vertical division lines.
    pub fn new() -> Self {
        Self {
            series: Vec::new(),
            kind: Kind::default(),
            range: None,
            divisions: (3, 5),
            line_width: 2.0,
            points: None,
            labels: false,
            label_size: None,
            format: None,
            width: Length::Fill,
            height: Length::Fixed(100.0),
            class: Theme::default(),
        }
    }

    /// Adds a series of `values` drawn in `color`: a slice, an array, a
    /// `Vec` or a `VecDeque` of `f32`. Values that are not finite leave a
    /// gap.
    pub fn series(
        mut self,
        values: impl Into<Values<'a>>,
        color: Color,
    ) -> Self {
        self.series.push((values.into(), color));
        self
    }

    /// Marks each value of a [`Kind::Line`] chart with a dot of `radius`.
    pub fn points(mut self, radius: impl Into<Pixels>) -> Self {
        self.points = Some(radius.into().0).filter(|r| *r > 0.0);
        self
    }

    /// Writes the values of the top, the bottom and the horizontal
    /// division lines on the left.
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

    /// Sets the [`Kind`] of chart.
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the range of values from the bottom to the top of the chart.
    /// By default it goes from the smallest to the largest value shown.
    pub fn range(mut self, range: RangeInclusive<f32>) -> Self {
        self.range = Some(range);
        self
    }

    /// Sets the number of horizontal and vertical division lines.
    pub fn divisions(mut self, horizontal: u16, vertical: u16) -> Self {
        self.divisions = (horizontal, vertical);
        self
    }

    /// Sets the width of the lines of a [`Kind::Line`] chart (2 by
    /// default).
    pub fn line_width(mut self, width: impl Into<Pixels>) -> Self {
        self.line_width = width.into().0.max(0.5);
        self
    }

    /// Sets the width of the chart.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the chart.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the style of the chart.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the chart.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The range of values shown, never empty. Without a fixed range, it
    /// spans the values plus 5% above and below, so that lines do not
    /// touch the edges.
    fn bounds(&self) -> (f32, f32) {
        let (min, max) = match &self.range {
            Some(range) => (*range.start(), *range.end()),
            None => {
                let (min, max) = self
                    .series
                    .iter()
                    .flat_map(|(values, _)| values.iter())
                    .filter(|v| v.is_finite())
                    .fold(
                        (f32::INFINITY, f32::NEG_INFINITY),
                        |(min, max), v| (min.min(v), max.max(v)),
                    );
                let margin = (max - min) * 0.05;

                (min - margin, max + margin)
            }
        };

        if min < max {
            (min, max)
        } else {
            let middle = if min.is_finite() { min } else { 0.0 };
            (middle - 1.0, middle + 1.0)
        }
    }

    /// The labels on the left, from the top: `(y as a fraction of the
    /// height, text)`.
    fn label_texts(&self) -> Vec<(f32, String)> {
        if !self.labels {
            return Vec::new();
        }

        let (min, max) = self.bounds();
        let lines = self.divisions.0 + 1;

        (0..=lines)
            .map(|i| {
                let fraction = f32::from(i) / f32::from(lines);
                let value = f64::from(max - (max - min) * fraction);
                let text = match &self.format {
                    Some(format) => format(value),
                    None => super::format_value(value),
                };

                (fraction, text)
            })
            .collect()
    }
}

impl<Theme> Default for Chart<'_, Theme>
where
    Theme: Catalog,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Maps values to vertical positions in an area.
#[derive(Debug, Clone, Copy)]
struct Scale {
    min: f32,
    max: f32,
    top: f32,
    height: f32,
}

impl Scale {
    fn y(self, value: f32) -> f32 {
        let fraction =
            ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0);

        self.top + self.height * (1.0 - fraction)
    }
}

/// The x of the value `i` of `count` across `width` from `left`.
fn x(i: usize, count: usize, left: f32, width: f32) -> f32 {
    if count < 2 {
        left + width / 2.0
    } else {
        left + width * i as f32 / (count - 1) as f32
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Chart<'_, Theme>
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
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let style = theme.style(&self.class);

        if style.background.is_some() || style.border.width > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: style.border,
                    ..renderer::Quad::default()
                },
                style.background.unwrap_or(Color::TRANSPARENT.into()),
            );
        }

        let padding = style.border.width
            + self.line_width.max(2.0).max(self.points.unwrap_or(0.0));
        let mut area = bounds.shrink(padding);

        let labels = self.label_texts();
        let label_size = self.label_size.unwrap_or_else(|| {
            Pixels(libm::roundf(renderer.default_size().0 * 2.0 / 3.0))
        });
        let font = renderer.default_font();
        let text = |content| text::Text {
            content,
            bounds: Size::INFINITE,
            size: label_size,
            line_height: LineHeight::default(),
            font,
            align_x: text::Alignment::Right,
            align_y: alignment::Vertical::Center,
            shaping: Shaping::Basic,
            wrapping: Wrapping::None,
        };

        if !labels.is_empty() {
            let widest = labels
                .iter()
                .map(|(_, label)| {
                    Renderer::Paragraph::with_text(text(label.as_str()))
                        .min_width()
                })
                .fold(0.0, f32::max);
            let gap = libm::ceilf(widest) + LABEL_GAP;

            // Room for half a label above the top and below the bottom.
            let half = label_size.0 * 0.65 - padding;
            area = Rectangle::new(
                Point::new(area.x + gap, area.y + half.max(0.0)),
                Size::new(area.width - gap, area.height - 2.0 * half.max(0.0)),
            );
        }

        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        for (fraction, label) in &labels {
            renderer.fill_text(
                text(label.as_str()).with_content(label.clone()),
                Point::new(area.x - LABEL_GAP, area.y + area.height * fraction),
                style.labels,
                bounds,
            );
        }

        let (horizontal, vertical) = self.divisions;
        let line = |renderer: &mut Renderer, bounds: Rectangle| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    ..renderer::Quad::default()
                },
                style.grid,
            );
        };

        for i in 1..=horizontal {
            let y =
                area.y + area.height * f32::from(i) / f32::from(horizontal + 1);
            line(
                renderer,
                Rectangle::new(
                    Point::new(area.x, libm::floorf(y)),
                    Size::new(area.width, 1.0),
                ),
            );
        }

        for i in 1..=vertical {
            let x =
                area.x + area.width * f32::from(i) / f32::from(vertical + 1);
            line(
                renderer,
                Rectangle::new(
                    Point::new(libm::floorf(x), area.y),
                    Size::new(1.0, area.height),
                ),
            );
        }

        let (min, max) = self.bounds();
        let scale = Scale {
            min,
            max,
            top: area.y,
            height: area.height,
        };

        match self.kind {
            Kind::Line => {
                for (values, color) in &self.series {
                    let mut path = Path::new();
                    let mut run = Vec::new();

                    for (i, value) in values.iter().enumerate() {
                        if value.is_finite() {
                            let point = Point::new(
                                x(i, values.len(), area.x, area.width),
                                scale.y(value),
                            );

                            if let Some(radius) = self.points {
                                path.push_circle(point, radius);
                            }

                            run.push(point);
                        } else {
                            path.push_polyline(&run, self.line_width);
                            run.clear();
                        }
                    }

                    path.push_polyline(&run, self.line_width);
                    renderer.fill_path(&path, *color);
                }
            }
            Kind::Bar => {
                let count = self
                    .series
                    .iter()
                    .map(|(values, _)| values.len())
                    .max()
                    .unwrap_or(0);

                if count == 0 {
                    return;
                }

                let slot = area.width / count as f32;
                let group = slot * 0.7;
                let bar = group / self.series.len() as f32;
                let base = scale.y(0.0_f32.clamp(min, max));

                for (k, (values, color)) in self.series.iter().enumerate() {
                    for (i, value) in values.iter().enumerate() {
                        if !value.is_finite() {
                            continue;
                        }

                        let y = scale.y(value);
                        let left = area.x
                            + slot * i as f32
                            + (slot - group) / 2.0
                            + bar * k as f32;

                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle::new(
                                    Point::new(left, y.min(base)),
                                    Size::new(bar, (y - base).abs()),
                                ),
                                ..renderer::Quad::default()
                            },
                            *color,
                        );
                    }
                }
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<Chart<'a, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Theme: Catalog + 'a,
    Renderer: super::Renderer + text::Renderer<Font = Font> + 'a,
{
    fn from(chart: Chart<'a, Theme>) -> Self {
        Element::new(chart)
    }
}

/// The appearance of a [`Chart`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the chart, if any.
    pub background: Option<Background>,
    /// The border around the chart.
    pub border: Border,
    /// The color of the division lines.
    pub grid: Color,
    /// The color of the labels.
    pub labels: Color,
}

/// The theme catalog of a [`Chart`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Chart`].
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

/// The default style of a [`Chart`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: Some(palette.background.weak.color.into()),
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        grid: palette.background.strong.color,
        labels: palette.background.weak.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type C = Chart<'static, iced_widget::Theme>;

    #[test]
    fn values_map_to_heights_and_clamp() {
        let scale = Scale {
            min: 10.0,
            max: 30.0,
            top: 5.0,
            height: 100.0,
        };

        assert_eq!(scale.y(30.0), 5.0);
        assert_eq!(scale.y(10.0), 105.0);
        assert_eq!(scale.y(20.0), 55.0);
        assert_eq!(scale.y(50.0), 5.0);
        assert_eq!(scale.y(0.0), 105.0);
    }

    #[test]
    fn ranges_come_from_the_values_by_default() {
        let chart = C::new()
            .series(&[3.0, f32::NAN, 7.0], Color::BLACK)
            .series(&[-1.0], Color::BLACK);
        // From -1 to 7, plus 5% of 8 above and below.
        assert_eq!(chart.bounds(), (-1.4, 7.4));

        assert_eq!(C::new().bounds(), (-1.0, 1.0));
        assert_eq!(C::new().series(&[4.0], Color::BLACK).bounds(), (3.0, 5.0));
        assert_eq!(
            C::new()
                .series(&[4.0], Color::BLACK)
                .range(0.0..=10.0)
                .bounds(),
            (0.0, 10.0)
        );
    }

    #[test]
    fn values_spread_across_the_width() {
        assert_eq!(x(0, 5, 10.0, 100.0), 10.0);
        assert_eq!(x(4, 5, 10.0, 100.0), 110.0);
        assert_eq!(x(0, 1, 10.0, 100.0), 60.0);
    }

    #[test]
    fn deques_chain_their_halves() {
        let mut deque = VecDeque::from([1.0, 2.0, 3.0]);
        let _ = deque.pop_front();
        deque.push_back(4.0);

        let values = Values::from(&deque);
        assert_eq!(values.len(), 3);
        assert_eq!(values.iter().collect::<Vec<_>>(), [2.0, 3.0, 4.0]);
    }

    #[test]
    fn labels_follow_the_division_lines() {
        let chart = C::new().range(0.0..=30.0).divisions(2, 0).labels(true);
        let labels = chart.label_texts();

        assert_eq!(
            labels.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>(),
            ["30", "20", "10", "0"]
        );
        assert_eq!(labels[1].0, 1.0 / 3.0);
        assert!(C::new().label_texts().is_empty());
    }
}
