//! A chart of one or more series of values, as lines or bars, over a grid,
//! like LVGL's chart.
//!
//! ```rust,ignore
//! use iced_embedded_graphics::extra_widgets::chart;
//!
//! chart()
//!     .series(&self.temperatures, Color::from_rgb8(0xff, 0x8a, 0x3d))
//!     .range(10.0..=30.0)
//!     .height(80)
//! ```
use super::shape::Path;

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::widget::tree::Tree;
use iced_core::{
    Background, Border, Color, Element, Layout, Length, Pixels, Point,
    Rectangle, Size, Widget, mouse, renderer,
};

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
    series: Vec<(&'a [f32], Color)>,
    kind: Kind,
    range: Option<RangeInclusive<f32>>,
    divisions: (u16, u16),
    line_width: f32,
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
            width: Length::Fill,
            height: Length::Fixed(100.0),
            class: Theme::default(),
        }
    }

    /// Adds a series of `values` drawn in `color`. Values that are not
    /// finite leave a gap.
    pub fn series(mut self, values: &'a [f32], color: Color) -> Self {
        self.series.push((values, color));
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

    /// The range of values shown, never empty.
    fn bounds(&self) -> (f32, f32) {
        let (min, max) = match &self.range {
            Some(range) => (*range.start(), *range.end()),
            None => self
                .series
                .iter()
                .flat_map(|(values, _)| values.iter().copied())
                .filter(|v| v.is_finite())
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), v| {
                    (min.min(v), max.max(v))
                }),
        };

        if min < max {
            (min, max)
        } else {
            let middle = if min.is_finite() { min } else { 0.0 };
            (middle - 1.0, middle + 1.0)
        }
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
    Renderer: super::Renderer,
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

        let padding = style.border.width + self.line_width.max(2.0);
        let area = bounds.shrink(padding);

        if area.width <= 0.0 || area.height <= 0.0 {
            return;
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

                    for (i, &value) in values.iter().enumerate() {
                        if value.is_finite() {
                            run.push(Point::new(
                                x(i, values.len(), area.x, area.width),
                                scale.y(value),
                            ));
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
                    for (i, &value) in values.iter().enumerate() {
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
    Renderer: super::Renderer + 'a,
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
        assert_eq!(chart.bounds(), (-1.0, 7.0));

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
}
