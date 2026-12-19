//! Status icons for a status bar: a [`battery`], a [`wifi`] and a
//! [`signal`] strength indicator, drawn with filled shapes at any size, in
//! the color of the text of the theme.
//!
//! They share one [`Style`]: the parts that are lit use `color`, the others
//! `inactive`, and a battery that is low turns `low`.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, row};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # struct Status { rssi: u8, battery: f32, charging: bool }
//! # impl Status {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::{battery, signal, wifi};
//!
//! row![
//!     signal(self.rssi),
//!     wifi(2),
//!     battery(self.battery).charging(self.charging),
//! ]
//! .spacing(8)
//! # .into()
//! # }
//! # }
//! ```
use super::shape::{Cache, Cap, Path};

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use iced_core::layout::{self, Limits, Node};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Color, Degrees, Element, Layout, Length, Pixels, Point, Rectangle, Size,
    Widget, mouse, renderer,
};

/// The most bars or arcs an indicator has.
const MAX_BARS: u8 = 8;

/// Creates a [`Battery`] filled up to `level`, from 0 to 1.
pub fn battery<'a, Theme>(level: f32) -> Battery<'a, Theme>
where
    Theme: Catalog,
{
    Battery::new(level)
}

/// Creates a [`Wifi`] indicator with `strength` arcs lit.
pub fn wifi<'a, Theme>(strength: u8) -> Wifi<'a, Theme>
where
    Theme: Catalog,
{
    Wifi::new(strength)
}

/// Creates a [`Signal`] indicator with `strength` bars lit.
pub fn signal<'a, Theme>(strength: u8) -> Signal<'a, Theme>
where
    Theme: Catalog,
{
    Signal::new(strength)
}

/// A battery. See the [module documentation](self).
pub struct Battery<'a, Theme>
where
    Theme: Catalog,
{
    level: f32,
    charging: bool,
    low: f32,
    width: f32,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Battery<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Battery`] of 24 × 12 filled up to `level`, from 0 (empty)
    /// to 1 (full).
    pub fn new(level: f32) -> Self {
        Self {
            level: if level.is_nan() {
                0.0
            } else {
                level.clamp(0.0, 1.0)
            },
            charging: false,
            low: 0.2,
            width: 24.0,
            class: Theme::default(),
        }
    }

    /// Shows a lightning bolt over the battery.
    pub fn charging(mut self, charging: bool) -> Self {
        self.charging = charging;
        self
    }

    /// Sets the level up to which the battery is shown as low, with the
    /// `low` color of the style (0.2 by default).
    pub fn low(mut self, level: f32) -> Self {
        self.low = level;
        self
    }

    /// Sets the width of the battery; it is half as high.
    pub fn size(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into().0.max(6.0);
        self
    }

    /// What the shapes depend on, besides the bounds and the style.
    fn key(&self) -> [f32; 3] {
        [self.level, f32::from(u8::from(self.charging)), self.low]
    }

    fn dimensions(&self) -> Size {
        Size::new(self.width, libm::roundf(self.width / 2.0))
    }

    fn shapes(&self, bounds: Rectangle, style: &Style) -> Vec<(Path, Color)> {
        let Rectangle {
            x,
            y,
            width: w,
            height: h,
        } = bounds;
        let cap = libm::roundf(h / 6.0).max(2.0);
        let body = w - cap;
        let t = libm::roundf(h / 8.0).max(1.0);
        let at = Point::new;

        // The outline is four lines (a filled path has no holes) and the
        // cap, all of one color.
        let mut frame = Path::new();
        frame.push_line(at(x, y + t / 2.0), at(x + body, y + t / 2.0), t);
        frame.push_line(
            at(x, y + h - t / 2.0),
            at(x + body, y + h - t / 2.0),
            t,
        );
        frame.push_line(at(x + t / 2.0, y), at(x + t / 2.0, y + h), t);
        frame.push_line(
            at(x + body - t / 2.0, y),
            at(x + body - t / 2.0, y + h),
            t,
        );
        frame.push_polygon([
            at(x + body, y + h / 4.0),
            at(x + w, y + h / 4.0),
            at(x + w, y + h * 3.0 / 4.0),
            at(x + body, y + h * 3.0 / 4.0),
        ]);

        let mut shapes = vec![(frame, style.color)];

        let inset = t + 1.0;
        let inner = body - 2.0 * inset;
        let fill = libm::roundf(inner * self.level);

        if fill > 0.0 {
            let color = if self.level <= self.low {
                style.low
            } else {
                style.color
            };

            shapes.push((
                Path::polygon([
                    at(x + inset, y + inset),
                    at(x + inset + fill, y + inset),
                    at(x + inset + fill, y + h - inset),
                    at(x + inset, y + h - inset),
                ]),
                color,
            ));
        }

        if self.charging {
            // The bolt is a hole in the fill, or drawn over the empty part.
            let center = at(x + body / 2.0, y + h / 2.0);
            let s = h * 0.32;
            let bolt = [
                (0.2, -1.0),
                (-0.6, 0.1),
                (-0.05, 0.1),
                (-0.2, 1.0),
                (0.6, -0.1),
                (0.05, -0.1),
            ]
            .map(|(u, v)| at(center.x + u * s, center.y + v * s));
            let color = if self.level >= 0.5 {
                style.bolt
            } else {
                style.color
            };

            shapes.push((Path::polygon(bolt), color));
        }

        shapes
    }
}

/// A Wi-Fi indicator: a dot and arcs around it. See the
/// [module documentation](self).
pub struct Wifi<'a, Theme>
where
    Theme: Catalog,
{
    strength: u8,
    arcs: u8,
    width: f32,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Wifi<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Wifi`] indicator of 20 × 15 with 3 arcs, of which
    /// `strength` are lit: 0 lights only the dot.
    pub fn new(strength: u8) -> Self {
        Self {
            strength,
            arcs: 3,
            width: 20.0,
            class: Theme::default(),
        }
    }

    /// Sets the number of arcs, from 1 to 8 (3 by default).
    pub fn arcs(mut self, arcs: u8) -> Self {
        self.arcs = arcs.clamp(1, MAX_BARS);
        self
    }

    /// Sets the width of the indicator; it is three quarters as high.
    pub fn size(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into().0.max(8.0);
        self
    }

    /// What the shapes depend on, besides the bounds and the style.
    fn key(&self) -> [f32; 3] {
        [f32::from(self.strength), f32::from(self.arcs), 0.0]
    }

    fn dimensions(&self) -> Size {
        Size::new(self.width, libm::roundf(self.width * 0.75))
    }

    fn shapes(&self, bounds: Rectangle, style: &Style) -> Vec<(Path, Color)> {
        let Rectangle {
            x,
            y,
            width: w,
            height: h,
        } = bounds;
        let dot = (w / 10.0).max(1.5);
        let t = libm::roundf(w / 10.0).max(2.0);
        let center = Point::new(x + w / 2.0, y + h - dot);

        // The arcs fan out over a quarter turn around "up" (270°). The
        // outermost one touches the top and the sides of the bounds.
        let (from, to) = (Degrees(225.0), Degrees(315.0));
        let reach = (h - dot - t / 2.0)
            .min((w / 2.0 - t / 2.0) / core::f32::consts::FRAC_1_SQRT_2);
        let first = (dot * 2.0 + 2.0 + t / 2.0).min(reach);

        let mut lit = Path::circle(center, dot);
        let mut unlit = Path::new();

        for i in 1..=self.arcs {
            let radius = if self.arcs > 1 {
                first
                    + (reach - first) * f32::from(i - 1)
                        / f32::from(self.arcs - 1)
            } else {
                reach
            };
            let path = if i <= self.strength {
                &mut lit
            } else {
                &mut unlit
            };

            path.push_arc(center, radius, t, from, to, Cap::Butt);
        }

        vec![(unlit, style.inactive), (lit, style.color)]
    }
}

/// A signal strength indicator: bars of rising height. See the
/// [module documentation](self).
pub struct Signal<'a, Theme>
where
    Theme: Catalog,
{
    strength: u8,
    bars: u8,
    width: f32,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Signal<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Signal`] indicator of 20 × 16 with 4 bars, of which
    /// `strength` are lit.
    pub fn new(strength: u8) -> Self {
        Self {
            strength,
            bars: 4,
            width: 20.0,
            class: Theme::default(),
        }
    }

    /// Sets the number of bars, from 1 to 8 (4 by default).
    pub fn bars(mut self, bars: u8) -> Self {
        self.bars = bars.clamp(1, MAX_BARS);
        self
    }

    /// Sets the width of the indicator; it is four fifths as high.
    pub fn size(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into().0.max(8.0);
        self
    }

    /// What the shapes depend on, besides the bounds and the style.
    fn key(&self) -> [f32; 3] {
        [f32::from(self.strength), f32::from(self.bars), 0.0]
    }

    fn dimensions(&self) -> Size {
        Size::new(self.width, libm::roundf(self.width * 0.8))
    }

    fn shapes(&self, bounds: Rectangle, style: &Style) -> Vec<(Path, Color)> {
        let Rectangle {
            x,
            y,
            width: w,
            height: h,
        } = bounds;
        let n = f32::from(self.bars);
        // Whole pixel bars with a gap of half a bar, centered; too many bars
        // for the width are thinner than a pixel instead.
        let fit = w / (1.5 * n - 0.5);
        let whole = libm::floorf(fit).max(1.0);
        let whole_gap = libm::floorf(whole / 2.0).max(1.0);
        let (bar, gap) = if n * whole + (n - 1.0) * whole_gap <= w {
            (whole, whole_gap)
        } else {
            (fit, fit / 2.0)
        };
        let start =
            x + libm::floorf((w - n * bar - (n - 1.0) * gap) / 2.0).max(0.0);

        let mut lit = Path::new();
        let mut unlit = Path::new();

        for i in 1..=self.bars {
            let left = start + f32::from(i - 1) * (bar + gap);
            let top = y + h - libm::roundf(h * f32::from(i) / n).max(2.0);
            let path = if i <= self.strength {
                &mut lit
            } else {
                &mut unlit
            };

            path.push_polygon([
                Point::new(left, top),
                Point::new(left + bar, top),
                Point::new(left + bar, y + h),
                Point::new(left, y + h),
            ]);
        }

        vec![(unlit, style.inactive), (lit, style.color)]
    }
}

/// The state of an indicator: its shapes, and the bounds, the style and
/// the values (see `key`) they were built for.
type State = RefCell<Cache<(Rectangle, Style, [f32; 3]), Vec<(Path, Color)>>>;

/// Implements what the three indicators have in common: styling, layout,
/// drawing the shapes and conversion to an element.
macro_rules! indicator {
    ($name:ident) => {
        impl<'a, Theme> $name<'a, Theme>
        where
            Theme: Catalog,
        {
            /// Sets the style of the indicator.
            pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
            where
                Theme::Class<'a>: From<StyleFn<'a, Theme>>,
            {
                self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
                self
            }

            /// Sets the style class of the indicator.
            pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
                self.class = class.into();
                self
            }
        }

        impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
            for $name<'_, Theme>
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
                let size = self.dimensions();

                Size::new(Length::Fixed(size.width), Length::Fixed(size.height))
            }

            fn layout(
                &mut self,
                _tree: &mut Tree,
                _renderer: &Renderer,
                limits: &Limits,
            ) -> Node {
                let size = self.dimensions();

                layout::atomic(
                    limits,
                    Length::Fixed(size.width),
                    Length::Fixed(size.height),
                )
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
                let style = theme.style(&self.class);
                let bounds = layout.bounds();

                // The shapes are only built again when what they show
                // (or where, or in which colors) changes.
                let mut shapes =
                    tree.state.downcast_ref::<State>().borrow_mut();
                let shapes = shapes.get((bounds, style, self.key()), || {
                    self.shapes(bounds, &style)
                });

                for (path, color) in shapes {
                    if !path.is_empty() {
                        renderer.fill_path(path, *color);
                    }
                }
            }
        }

        impl<'a, Message, Theme, Renderer> From<$name<'a, Theme>>
            for Element<'a, Message, Theme, Renderer>
        where
            Theme: Catalog + 'a,
            Renderer: super::Renderer + 'a,
        {
            fn from(indicator: $name<'a, Theme>) -> Self {
                Element::new(indicator)
            }
        }
    };
}

indicator!(Battery);
indicator!(Wifi);
indicator!(Signal);

/// The appearance of a [`Battery`], a [`Wifi`] and a [`Signal`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of what is lit: the battery and its level, the dot and the
    /// arcs or bars up to the strength.
    pub color: Color,
    /// The color of the arcs or bars above the strength.
    pub inactive: Color,
    /// The color of the level of a battery that is low.
    pub low: Color,
    /// The color of the lightning bolt over a charging battery that is at
    /// least half full: that of the screen behind, so the bolt looks cut
    /// out.
    pub bolt: Color,
}

/// The theme catalog of the indicators.
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for the indicators.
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

/// The default style of the indicators, from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        color: palette.background.base.text,
        inactive: palette.background.strong.color,
        low: palette.danger.base.color,
        bolt: palette.background.base.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Th = iced_widget::Theme;

    fn style() -> Style {
        default(&Th::Dark)
    }

    fn inside(shapes: &[(Path, Color)], bounds: Rectangle) -> bool {
        shapes.iter().flat_map(|(path, _)| path.points()).all(|p| {
            p.x >= bounds.x - 0.01
                && p.y >= bounds.y - 0.01
                && p.x <= bounds.x + bounds.width + 0.01
                && p.y <= bounds.y + bounds.height + 0.01
        })
    }

    fn bounds(size: Size) -> Rectangle {
        Rectangle::new(Point::new(5.0, 7.0), size)
    }

    #[test]
    fn shapes_stay_in_the_bounds_at_any_size() {
        for width in [8.0, 13.0, 20.0, 24.0, 40.0, 97.0] {
            let battery = Battery::<Th>::new(0.7).charging(true).size(width);
            let wifi = Wifi::<Th>::new(2).size(width);
            let signal = Signal::<Th>::new(3).size(width);

            for bars in 1..=MAX_BARS {
                let b = bounds(
                    Signal::<Th>::new(0).bars(bars).size(width).dimensions(),
                );
                let signal = Signal::<Th>::new(1).bars(bars).size(width);

                assert!(inside(&signal.shapes(b, &style()), b), "{bars} bars");
            }

            for arcs in 1..=MAX_BARS {
                let wifi = Wifi::<Th>::new(1).arcs(arcs).size(width);
                let b = bounds(wifi.dimensions());

                assert!(
                    inside(&wifi.shapes(b, &style()), b),
                    "{arcs} arcs at {width}"
                );
            }

            let b = bounds(battery.dimensions());
            assert!(inside(&battery.shapes(b, &style()), b), "battery {width}");
            let b = bounds(wifi.dimensions());
            assert!(inside(&wifi.shapes(b, &style()), b), "wifi {width}");
            let b = bounds(signal.dimensions());
            assert!(inside(&signal.shapes(b, &style()), b), "signal {width}");
        }
    }

    #[test]
    fn the_battery_fills_up_to_its_level() {
        let size = Battery::<Th>::new(0.0).dimensions();
        let b = bounds(size);
        let right = |level| {
            let shapes = Battery::<Th>::new(level).shapes(b, &style());

            shapes.get(1).map(|(path, color)| {
                let x = path.points().iter().map(|p| p.x).fold(0.0, f32::max);

                (x, *color)
            })
        };

        assert_eq!(right(0.0), None);

        let (half, _) = right(0.5).unwrap();
        let (full, _) = right(1.0).unwrap();

        assert!(half < full);
        assert!(full < b.x + b.width - 2.0, "the fill stays in the body");
    }

    #[test]
    fn a_low_battery_turns_low_and_the_bolt_follows_the_fill() {
        let b = bounds(Battery::<Th>::new(0.0).dimensions());
        let colors = |battery: Battery<'_, Th>| -> Vec<Color> {
            battery
                .shapes(b, &style())
                .iter()
                .map(|(_, c)| *c)
                .collect()
        };

        assert_eq!(colors(Battery::new(0.1))[1], style().low);
        assert_eq!(colors(Battery::new(0.8))[1], style().color);
        assert_eq!(colors(Battery::new(0.8).low(0.9))[1], style().low);
        // Charging adds the bolt: cut out of a full battery, drawn over an
        // empty one.
        assert_eq!(colors(Battery::new(0.8).charging(true))[2], style().bolt);
        assert_eq!(colors(Battery::new(0.0).charging(true))[1], style().color);
        // Levels out of range or not numbers are safe.
        assert_eq!(Battery::<Th>::new(3.0).level, 1.0);
        assert_eq!(Battery::<Th>::new(f32::NAN).level, 0.0);
    }

    #[test]
    fn strength_lights_the_first_arcs_and_bars() {
        let contours = |shapes: Vec<(Path, Color)>| -> (usize, usize) {
            (shapes[0].0.ends().len(), shapes[1].0.ends().len())
        };

        let signal = |strength| {
            let s = Signal::<Th>::new(strength);

            contours(s.shapes(bounds(s.dimensions()), &style()))
        };

        assert_eq!(signal(0), (4, 0));
        assert_eq!(signal(3), (1, 3));
        assert_eq!(signal(9), (0, 4));

        // The dot is always lit, and each arc is one contour (butt caps).
        let wifi = |strength| {
            let w = Wifi::<Th>::new(strength);

            contours(w.shapes(bounds(w.dimensions()), &style()))
        };

        assert_eq!(wifi(0), (3, 1));
        assert_eq!(wifi(2), (1, 3));
    }

    #[test]
    fn signal_bars_rise_and_have_whole_pixel_widths() {
        let s = Signal::<Th>::new(4);
        let b = Rectangle::new(Point::new(0.0, 0.0), s.dimensions());
        let shapes = s.shapes(b, &style());
        let points = shapes[1].0.points();

        // Four quads: the tops rise from left to right.
        let tops: Vec<f32> = points
            .chunks(4)
            .map(|bar| bar.iter().map(|p| p.y).fold(f32::MAX, f32::min))
            .collect();

        assert_eq!(tops.len(), 4);
        assert!(tops.windows(2).all(|pair| pair[0] > pair[1]), "{tops:?}");
        assert!(points.iter().all(|p| p.x == libm::roundf(p.x)));
    }
}
