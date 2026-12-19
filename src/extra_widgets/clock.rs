//! An analog clock: a round face with ticks, numbers and hands for the
//! hours, the minutes and, optionally, the seconds.
//!
//! The widget shows the time it is given and keeps no clock of its own: the
//! application gets the time from its real-time clock (or counts it) and
//! updates the clock with a subscription, such as `time::every`
//! (ADR 0023). Without
//! a second hand once a minute is enough; with one, the screen is redrawn
//! once a second, and only the strips the hands cross are sent.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # struct Watch { hour: u8, minute: u8, second: u8 }
//! # impl Watch {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::clock;
//!
//! clock(self.hour, self.minute)
//!     .second(self.second)
//!     .numbers(true)
//!     .size(160)
//! # .into()
//! # }
//! # }
//! ```
use super::shape::{self, Cache, Cap, Path};

use alloc::boxed::Box;
use alloc::format;
use core::cell::RefCell;
use core::f32::consts::{FRAC_PI_2, TAU};
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Color, Element, Font, Layout, Length, Pixels, Point, Rectangle, Size,
    Widget, alignment, mouse, renderer,
};

/// The length of the ticks of the hours.
const TICK: f32 = 5.0;
/// The length of the ticks of the quarters.
const QUARTER: f32 = 8.0;

/// Creates a [`Clock`] showing `hour` (0 to 23, the face has 12) and
/// `minute`.
pub fn clock<'a, Theme>(hour: u8, minute: u8) -> Clock<'a, Theme>
where
    Theme: Catalog,
{
    Clock::new(hour, minute)
}

/// A round clock. See the [module documentation](self).
pub struct Clock<'a, Theme>
where
    Theme: Catalog,
{
    hour: u8,
    minute: u8,
    second: Option<u8>,
    ticks: bool,
    numbers: bool,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Clock<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Clock`] of 120 × 120 showing `hour` and `minute`, with
    /// ticks, without numbers and without a second hand.
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            hour,
            minute,
            second: None,
            ticks: true,
            numbers: false,
            width: Length::Fixed(120.0),
            height: Length::Fixed(120.0),
            class: Theme::default(),
        }
    }

    /// Shows a hand for the seconds (0 to 59).
    pub fn second(mut self, second: u8) -> Self {
        self.second = Some(second);
        self
    }

    /// Sets whether the 12 ticks of the hours are drawn (they are by
    /// default).
    pub fn ticks(mut self, ticks: bool) -> Self {
        self.ticks = ticks;
        self
    }

    /// Sets whether 12, 3, 6 and 9 are written on the face (they are not by
    /// default).
    pub fn numbers(mut self, numbers: bool) -> Self {
        self.numbers = numbers;
        self
    }

    /// Sets the width of the clock.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the clock.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the width and height of the clock; it is round, so it fits the
    /// smallest of them.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        let size = Length::Fixed(size.into().0);

        self.width = size;
        self.height = size;
        self
    }

    /// Sets the style of the clock.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the clock.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// How far around the face each hand is, in turns from twelve o'clock
    /// (0 to 1): the hours, the minutes and the seconds, if shown. The
    /// minute hand moves with the seconds and the hour hand with the
    /// minutes.
    fn turns(&self) -> (f32, f32, Option<f32>) {
        let minute = u32::from(self.minute.min(59));
        let second = u32::from(self.second.unwrap_or(0).min(59));
        let hour = u32::from(self.hour % 12);

        (
            (hour * 60 + minute) as f32 / 720.0,
            (minute * 60 + second) as f32 / 3600.0,
            self.second.map(|_| second as f32 / 60.0),
        )
    }
}

/// The parts of a [`Clock`] that do not move.
#[derive(Debug)]
struct Dial {
    face: Path,
    border: Path,
    ticks: Path,
    hub: Path,
}

/// The state of a [`Clock`]: its [`Dial`], and the center, the radius and
/// whether it has ticks, which it was built for.
#[derive(Debug, Default)]
struct State {
    dial: RefCell<Cache<(Point, f32, bool), Dial>>,
}

/// The angle of a position `turns` of the way around the face, in
/// radians: 0 points right, so twelve o'clock is a quarter turn back.
fn angle(turns: f32) -> f32 {
    turns * TAU - FRAC_PI_2
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Clock<'_, Theme>
where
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
        let radius = bounds.width.min(bounds.height) / 2.0;
        let rim = radius - 1.0;

        // What does not move is built once.
        let mut dial = tree.state.downcast_ref::<State>().dial.borrow_mut();
        let dial = dial.get((center, radius, self.ticks), || {
            let mut ticks = Path::new();

            if self.ticks {
                for hour in 0..12 {
                    let quarter = hour % 3 == 0;
                    let direction = shape::direction(angle(hour as f32 / 12.0));
                    let length = if quarter { QUARTER } else { TICK };

                    ticks.push_line(
                        shape::along(center, rim - 2.0 - length, direction),
                        shape::along(center, rim - 2.0, direction),
                        if quarter { 2.0 } else { 1.0 },
                    );
                }
            }

            Dial {
                face: Path::circle(center, rim),
                border: Path::arc(center, rim - 0.5, 1.0, 0.0, TAU, Cap::Butt),
                ticks,
                hub: Path::circle(center, (rim / 18.0).max(2.5)),
            }
        });

        if let Some(face) = style.face {
            renderer.fill_path(&dial.face, face);
        }

        renderer.fill_path(&dial.border, style.border);
        renderer.fill_path(&dial.ticks, style.ticks);

        if self.numbers {
            let size =
                Pixels(libm::roundf(renderer.default_size().0 * 2.0 / 3.0));
            let at = rim - 2.0 - QUARTER - 3.0 - size.0 * 0.6;

            for hour in [12_u8, 3, 6, 9] {
                renderer.fill_text(
                    text::Text {
                        content: format!("{hour}"),
                        bounds: Size::INFINITE,
                        size,
                        line_height: LineHeight::default(),
                        font: renderer.default_font(),
                        align_x: text::Alignment::Center,
                        align_y: alignment::Vertical::Center,
                        shaping: Shaping::Basic,
                        wrapping: Wrapping::None,
                    },
                    shape::at(center, at, angle(f32::from(hour % 12) / 12.0)),
                    style.labels,
                    *viewport,
                );
            }
        }

        let (hour, minute, second) = self.turns();
        // A hand is a line from a little behind the center to its tip.
        let hand = |turns: f32, length: f32, width: f32| {
            let direction = shape::direction(angle(turns));
            let tail = (rim * 0.12).max(3.0);

            Path::line(
                shape::along(center, -tail, direction),
                shape::along(center, length, direction),
                width,
            )
        };

        renderer.fill_path(
            &hand(hour, rim * 0.5, (rim / 15.0).max(3.0)),
            style.hands,
        );
        renderer.fill_path(
            &hand(minute, rim * 0.78, (rim / 25.0).max(2.0)),
            style.hands,
        );

        if let Some(second) = second {
            renderer.fill_path(&hand(second, rim * 0.85, 1.0), style.second);
        }

        renderer.fill_path(
            &dial.hub,
            if second.is_some() {
                style.second
            } else {
                style.hands
            },
        );
    }
}

impl<'a, Message, Theme, Renderer> From<Clock<'a, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Theme: Catalog + 'a,
    Renderer: super::Renderer + text::Renderer<Font = Font> + 'a,
{
    fn from(clock: Clock<'a, Theme>) -> Self {
        Element::new(clock)
    }
}

/// The appearance of a [`Clock`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the dial behind the hands, if any.
    pub face: Option<Color>,
    /// The color of the ring around the face.
    pub border: Color,
    /// The color of the ticks.
    pub ticks: Color,
    /// The color of the numbers.
    pub labels: Color,
    /// The color of the hands of the hours and minutes.
    pub hands: Color,
    /// The color of the hand of the seconds and of the hub over it.
    pub second: Color,
}

/// The theme catalog of a [`Clock`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Clock`].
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

/// The default style of a [`Clock`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        face: None,
        border: palette.background.strong.color,
        ticks: palette.background.base.text,
        labels: palette.background.base.text,
        hands: palette.background.base.text,
        second: palette.primary.base.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type C = Clock<'static, iced_widget::Theme>;

    #[test]
    fn hands_move_with_the_smaller_units() {
        // Half past three: the hour hand is halfway between 3 and 4.
        let (hour, minute, second) = C::new(3, 30).turns();

        assert_eq!(hour, 210.0 / 720.0);
        assert_eq!(minute, 0.5);
        assert_eq!(second, None);

        // The minute hand moves with the seconds.
        let (_, minute, second) = C::new(0, 15).second(30).turns();

        assert_eq!(minute, 930.0 / 3600.0);
        assert_eq!(second, Some(0.5));
    }

    #[test]
    fn the_face_has_twelve_hours_and_values_are_kept_in_range() {
        assert_eq!(C::new(15, 0).turns().0, C::new(3, 0).turns().0);
        assert_eq!(C::new(12, 0).turns().0, 0.0);
        assert_eq!(C::new(0, 99).turns().1, 59.0 / 60.0);
        assert!(C::new(0, 0).second(200).turns().2.unwrap() < 1.0);
    }

    #[test]
    fn twelve_points_up_and_three_points_right() {
        assert_eq!(angle(0.0), -FRAC_PI_2);
        assert!(angle(0.25).abs() < 1e-6);
        assert!((angle(0.5) - FRAC_PI_2).abs() < 1e-6);
    }
}
