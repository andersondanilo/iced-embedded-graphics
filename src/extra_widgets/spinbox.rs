//! A spinbox: a number between a minus and a plus button, like LVGL's
//! spinbox. Tap a button to step the value down or up, hold it to repeat.
//!
//! The application keeps the value: each step sends the new one to
//! [`spinbox`]'s `on_change`, clamped to the range (or wrapped around it,
//! with [`wrap`](Spinbox::wrap)). A button that would go past the range is
//! disabled. Holding a button waits 400 ms and then repeats every 100 ms,
//! driven by the redraw events of the runtime, like the
//! [`spinner`](mod@super::spinner).
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, column, text};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Target(f32), Minutes(u8) }
//! # struct Oven { target: f32, minutes: u8 }
//! # impl Oven {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::spinbox;
//!
//! column![
//!     spinbox(160.0..=250.0, self.target, Message::Target).step(5.0),
//!     spinbox(0..=59, self.minutes, Message::Minutes).wrap(true),
//! ]
//! # .into()
//! # }
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::string::String;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::time::{Duration, Instant};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Widget, alignment, mouse, renderer,
    window,
};
use num_traits::FromPrimitive;

/// How long a button is held before it starts to repeat.
const FIRST_REPEAT: Duration = Duration::from_millis(400);
/// How long between repeats.
const REPEAT: Duration = Duration::from_millis(100);
/// The space between the buttons and the value.
const GAP: f32 = 2.0;

/// Creates a [`Spinbox`] for `value` in `range`; `on_change` is called with
/// each new value. The value can be any number type: `f32`, `u8`, `i32`...
pub fn spinbox<'a, T, Message, Theme>(
    range: RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> Spinbox<'a, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive,
    Theme: Catalog,
{
    Spinbox::new(range, value, on_change)
}

/// A number with a button on each side. See the
/// [module documentation](self).
pub struct Spinbox<'a, T, Message, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    value: T,
    step: f64,
    wrap: bool,
    on_change: Box<dyn Fn(T) -> Message + 'a>,
    format: Option<Box<dyn Fn(f64) -> String + 'a>>,
    text_size: Option<Pixels>,
    height: Option<f32>,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, T, Message, Theme> Spinbox<'a, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive,
    Theme: Catalog,
{
    /// Creates a [`Spinbox`] for `value` in `range`, with a step of 1.
    pub fn new(
        range: RangeInclusive<T>,
        value: T,
        on_change: impl Fn(T) -> Message + 'a,
    ) -> Self {
        Self {
            range,
            value,
            step: 1.0,
            wrap: false,
            on_change: Box::new(on_change),
            format: None,
            text_size: None,
            height: None,
            width: Length::Fixed(140.0),
            class: Theme::default(),
        }
    }

    /// Sets how much a tap on a button changes the value (1 by default).
    /// Steps that are not positive are ignored.
    pub fn step(mut self, step: T) -> Self {
        let step = step.into();

        if step > 0.0 {
            self.step = step;
        }

        self
    }

    /// Sets whether the value goes around from one end of the range to the
    /// other, like the minutes of a timer (it stops at the ends by default).
    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }

    /// Sets how the value is written. By default it has as many decimals as
    /// the step needs, up to 3.
    pub fn format(mut self, format: impl Fn(f64) -> String + 'a) -> Self {
        self.format = Some(Box::new(format));
        self
    }

    /// Sets the size of the text.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets the height of the spinbox, which is also the width of its
    /// buttons (the text size plus 16 by default).
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = Some(height.into().0.max(1.0));
        self
    }

    /// Sets the width of the spinbox (140 by default).
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the spinbox.
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the spinbox.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn bounds(&self) -> (f64, f64) {
        ((*self.range.start()).into(), (*self.range.end()).into())
    }

    /// The value after a step to `side`: `None` if there is nowhere to go.
    fn stepped(&self, side: Side) -> Option<T> {
        let (min, max) = self.bounds();
        let value: f64 = self.value.into();
        let next = match side {
            Side::Minus => value - self.step,
            Side::Plus => value + self.step,
        };

        let next = if self.wrap {
            // Past one end, in at the other.
            if next < min {
                max
            } else if next > max {
                min
            } else {
                next
            }
        } else {
            next.clamp(min, max)
        };

        let next = super::number::<T>(next)?;

        // A range of a single value, or no change at the end of the range.
        (libm::fabs(next.into() - value) > 1e-9).then_some(next)
    }

    fn enabled(&self, side: Side) -> bool {
        self.stepped(side).is_some()
    }

    fn label(&self) -> String {
        let value = self.value.into();

        match &self.format {
            Some(format) => format(value),
            None => {
                let decimals = decimals(self.step);

                alloc::format!("{value:.decimals$}")
            }
        }
    }

    fn text_pixels<Renderer: text::Renderer>(
        &self,
        renderer: &Renderer,
    ) -> Pixels {
        self.text_size.unwrap_or_else(|| renderer.default_size())
    }

    fn height_of<Renderer: text::Renderer>(&self, renderer: &Renderer) -> f32 {
        self.height.unwrap_or_else(|| {
            libm::roundf(self.text_pixels(renderer).0 + 16.0)
        })
    }
}

/// The decimals needed to write multiples of `step`, up to 3.
fn decimals(step: f64) -> usize {
    let mut scale = 1.0;

    for decimals in 0..3 {
        if libm::fabs(step * scale - libm::round(step * scale)) < 1e-6 {
            return decimals;
        }

        scale *= 10.0;
    }

    3
}

/// One of the two buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Minus,
    Plus,
}

/// The areas of the minus button, the value and the plus button of a
/// spinbox in `bounds`.
fn areas(bounds: Rectangle) -> [Rectangle; 3] {
    let button = bounds.height.min((bounds.width - 2.0 * GAP) / 2.0).max(0.0);
    let value = (bounds.width - 2.0 * button - 2.0 * GAP).max(0.0);
    let at = |x: f32, width: f32| {
        Rectangle::new(
            Point::new(bounds.x + x, bounds.y),
            Size::new(width, bounds.height),
        )
    };

    [
        at(0.0, button),
        at(button + GAP, value),
        at(bounds.width - button, button),
    ]
}

fn hit(bounds: Rectangle, point: Point) -> Option<Side> {
    let [minus, _, plus] = areas(bounds);

    if minus.contains(point) {
        Some(Side::Minus)
    } else if plus.contains(point) {
        Some(Side::Plus)
    } else {
        None
    }
}

/// When a held button repeats.
#[derive(Debug, Clone, Copy, Default)]
enum Repeat {
    /// Nothing is held, or it cannot repeat any more.
    #[default]
    Idle,
    /// A button was just pressed: the delay starts at the next frame.
    Armed,
    /// The next step is due at this time.
    At(Instant),
}

/// The state of a [`Spinbox`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The button under the finger.
    pressed: Option<Side>,
    repeat: Repeat,
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Spinbox<'_, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive,
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        layout::atomic(
            limits,
            self.width,
            Length::Fixed(self.height_of(renderer)),
        )
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let Some(side) = state.pressed else {
                return;
            };

            let due = match state.repeat {
                Repeat::Idle => return,
                Repeat::Armed => now.checked_add(FIRST_REPEAT),
                Repeat::At(at) if *now < at => Some(at),
                Repeat::At(at) => {
                    // The value only goes one step per frame, however late
                    // the frame is.
                    match self.stepped(side) {
                        Some(value) => {
                            shell.publish((self.on_change)(value));
                            // Late frames do not make it catch up.
                            at.checked_add(REPEAT).and_then(|next| {
                                if next > *now {
                                    Some(next)
                                } else {
                                    now.checked_add(REPEAT)
                                }
                            })
                        }
                        None => None,
                    }
                }
            };

            match due {
                Some(at) => {
                    state.repeat = Repeat::At(at);
                    shell.request_redraw_at(at);
                }
                None => state.repeat = Repeat::Idle,
            }

            return;
        }

        let bounds = layout.bounds();

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) => {
                if let Some(side) = hit(bounds, point)
                    && let Some(value) = self.stepped(side)
                {
                    state.pressed = Some(side);
                    state.repeat = Repeat::Armed;
                    shell.publish((self.on_change)(value));
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Some(Pointer::Moved(point)) => {
                // Sliding off the pressed button stops it.
                if let Some(side) = state.pressed
                    && hit(bounds, point) != Some(side)
                {
                    state.pressed = None;
                    state.repeat = Repeat::Idle;
                    shell.request_redraw();
                }
            }
            Some(Pointer::Released(_)) => {
                let held = state.pressed.take().is_some();

                if held {
                    state.repeat = Repeat::Idle;
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            None => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        match cursor.position().and_then(|p| hit(layout.bounds(), p)) {
            Some(side) if self.enabled(side) => mouse::Interaction::Pointer,
            Some(_) => mouse::Interaction::NotAllowed,
            None => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let [minus, value, plus] = areas(bounds);
        let pressed = tree.state.downcast_ref::<State>().pressed;
        let hovered = cursor.position().and_then(|p| hit(bounds, p));

        let status = |side| {
            if !self.enabled(side) {
                Status::Disabled
            } else if pressed == Some(side) {
                Status::Pressed
            } else if hovered == Some(side) {
                Status::Hovered
            } else {
                Status::Active
            }
        };

        for (side, area) in [(Side::Minus, minus), (Side::Plus, plus)] {
            let style = theme.style(&self.class, status(side));

            renderer.fill_quad(
                renderer::Quad {
                    bounds: area,
                    border: style.border,
                    ..renderer::Quad::default()
                },
                style.background,
            );

            // The sign: a bar, and another across it for the plus.
            let long = libm::roundf(area.width.min(area.height) * 0.4).max(2.0);
            let thick = libm::roundf(area.height / 12.0).max(2.0);
            let center = area.center();
            let bar = |width: f32, height: f32| renderer::Quad {
                bounds: Rectangle::new(
                    Point::new(
                        libm::roundf(center.x - width / 2.0),
                        libm::roundf(center.y - height / 2.0),
                    ),
                    Size::new(width, height),
                ),
                ..renderer::Quad::default()
            };

            renderer.fill_quad(bar(long, thick), style.text_color);

            if side == Side::Plus {
                renderer.fill_quad(bar(thick, long), style.text_color);
            }
        }

        let style = theme.style(&self.class, Status::Value);

        renderer.fill_quad(
            renderer::Quad {
                bounds: value,
                border: style.border,
                ..renderer::Quad::default()
            },
            style.background,
        );

        renderer.fill_text(
            text::Text {
                content: self.label(),
                bounds: value.size(),
                size: self.text_pixels(renderer),
                line_height: LineHeight::default(),
                font: renderer.default_font(),
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                shaping: Shaping::Basic,
                wrapping: Wrapping::None,
            },
            value.center(),
            style.text_color,
            *viewport,
        );
    }
}

impl<'a, T, Message, Theme, Renderer> From<Spinbox<'a, T, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: Copy + Into<f64> + FromPrimitive + 'a,
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(spinbox: Spinbox<'a, T, Message, Theme>) -> Self {
        Element::new(spinbox)
    }
}

/// The status of a part of a [`Spinbox`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A button that can be pressed.
    Active,
    /// A button with the cursor over it.
    Hovered,
    /// A button with the finger on it.
    Pressed,
    /// A button that cannot go any further.
    Disabled,
    /// The value between the buttons.
    Value,
}

/// The appearance of a part of a [`Spinbox`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the part.
    pub background: Background,
    /// The color of the value, or of the sign of a button.
    pub text_color: Color,
    /// The border of the part.
    pub border: Border,
}

/// The theme catalog of a [`Spinbox`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`Spinbox`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

impl Catalog for iced_widget::Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// The default style of a [`Spinbox`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme, status: Status) -> Style {
    let palette = theme.extended_palette();
    let (background, text_color) = match status {
        Status::Active => {
            (palette.primary.base.color, palette.primary.base.text)
        }
        Status::Hovered => {
            (palette.primary.strong.color, palette.primary.strong.text)
        }
        Status::Pressed => {
            (palette.primary.weak.color, palette.primary.weak.text)
        }
        Status::Disabled => (
            palette.background.weak.color,
            palette.background.weak.text.scale_alpha(0.4),
        ),
        Status::Value => {
            (palette.background.weak.color, palette.background.weak.text)
        }
    };

    Style {
        background: background.into(),
        text_color,
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type S<T> = Spinbox<'static, T, T, iced_widget::Theme>;

    fn spin<T>(range: RangeInclusive<T>, value: T) -> S<T>
    where
        T: Copy + Into<f64> + FromPrimitive,
    {
        Spinbox::new(range, value, |v| v)
    }

    #[test]
    fn steps_stop_at_the_ends() {
        let s = spin(0..=10, 9).step(5);

        assert_eq!(s.stepped(Side::Plus), Some(10));
        assert_eq!(s.stepped(Side::Minus), Some(4));
        assert_eq!(spin(0..=10, 10).stepped(Side::Plus), None);
        assert_eq!(spin(0..=10, 0).stepped(Side::Minus), None);
        assert!(!spin(0..=10, 10).enabled(Side::Plus));
        assert!(spin(0..=10, 10).enabled(Side::Minus));
        assert_eq!(spin(3..=3, 3).stepped(Side::Plus), None);
    }

    #[test]
    fn wrapping_goes_round_the_range() {
        assert_eq!(spin(0..=59, 59).wrap(true).stepped(Side::Plus), Some(0));
        assert_eq!(spin(0..=59, 0).wrap(true).stepped(Side::Minus), Some(59));
        assert_eq!(spin(0..=59, 30).wrap(true).stepped(Side::Plus), Some(31));
        // Buttons never go grey.
        assert!(spin(0..=59, 59).wrap(true).enabled(Side::Plus));
    }

    #[test]
    fn floats_step_by_fractions() {
        let s = spin(0.0..=1.0, 0.5).step(0.25);

        assert_eq!(s.stepped(Side::Plus), Some(0.75));
        assert_eq!(
            spin(0.0..=1.0, 0.9).step(0.25).stepped(Side::Plus),
            Some(1.0)
        );
        // A step that is not positive is ignored.
        assert_eq!(spin(0..=9, 1).step(0).step, 1.0);
    }

    #[test]
    fn values_are_written_with_the_decimals_of_the_step() {
        assert_eq!(decimals(1.0), 0);
        assert_eq!(decimals(0.5), 1);
        assert_eq!(decimals(0.25), 2);
        assert_eq!(decimals(0.125), 3);
        assert_eq!(decimals(0.0001), 3);

        assert_eq!(spin(0..=9, 4).label(), "4");
        assert_eq!(spin(0.0..=9.0, 4.0).step(0.5).label(), "4.0");
        assert_eq!(
            spin(0..=9, 4).format(|v| alloc::format!("{v}°")).label(),
            "4°"
        );
    }

    #[test]
    fn the_buttons_are_square_and_the_value_takes_the_rest() {
        let [minus, value, plus] = areas(Rectangle::new(
            Point::new(10.0, 20.0),
            Size::new(140.0, 30.0),
        ));

        assert_eq!(
            minus,
            Rectangle::new(Point::new(10.0, 20.0), Size::new(30.0, 30.0))
        );
        assert_eq!(
            plus,
            Rectangle::new(Point::new(120.0, 20.0), Size::new(30.0, 30.0))
        );
        assert_eq!(value.x, 42.0);
        assert_eq!(value.width, 76.0);

        // Too narrow for that: the buttons shrink, the value goes away.
        let [minus, value, plus] =
            areas(Rectangle::new(Point::ORIGIN, Size::new(40.0, 30.0)));

        assert_eq!((minus.width, value.width, plus.width), (18.0, 0.0, 18.0));
    }

    mod touch {
        use super::*;
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::clipboard;
        use iced_core::touch::{self, Finger};
        use iced_runtime::user_interface::{Cache, UserInterface};

        fn at(x: f32, y: f32) -> Point {
            Point::new(x, y)
        }

        fn press(x: f32, y: f32) -> Event {
            Event::Touch(touch::Event::FingerPressed {
                id: Finger(0),
                position: at(x, y),
            })
        }

        fn lift(x: f32, y: f32) -> Event {
            Event::Touch(touch::Event::FingerLifted {
                id: Finger(0),
                position: at(x, y),
            })
        }

        fn frame(ms: u64) -> Event {
            Event::Window(window::Event::RedrawRequested(Instant::from_millis(
                ms,
            )))
        }

        /// Plays `events` on a 140 × 30 spinbox of 0 to 10 that shows
        /// `value`, and returns the values it sent.
        fn play(value: u8, events: &[Event]) -> alloc::vec::Vec<u8> {
            let mut renderer = crate::Renderer::<Rgb888>::new();
            let element: Element<'_, u8, iced_widget::Theme, _> =
                spin(0..=10_u8, value).height(30).into();
            let mut ui = UserInterface::build(
                element,
                Size::new(140.0, 30.0),
                Cache::default(),
                &mut renderer,
            );
            let mut messages = alloc::vec::Vec::new();

            for event in events {
                let _ = ui.update(
                    core::slice::from_ref(event),
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
            }

            messages
        }

        #[test]
        fn a_tap_steps_once() {
            assert_eq!(play(5, &[press(15.0, 15.0), lift(15.0, 15.0)]), [4]);
            assert_eq!(play(5, &[press(125.0, 15.0), lift(125.0, 15.0)]), [6]);
            // On the value, or on a button that cannot go on: nothing.
            assert!(play(5, &[press(70.0, 15.0), lift(70.0, 15.0)]).is_empty());
            assert!(
                play(10, &[press(125.0, 15.0), lift(125.0, 15.0)]).is_empty()
            );
        }

        #[test]
        fn a_held_button_repeats_after_a_delay() {
            let held = [
                press(125.0, 15.0),
                frame(1000),
                // Before the first repeat is due.
                frame(1300),
                frame(1400),
                frame(1450),
                frame(1500),
                lift(125.0, 15.0),
                // Nothing after the finger is lifted.
                frame(1700),
                frame(1900),
            ];

            // The tap, then the repeats due at 1400 and 1500.
            assert_eq!(play(2, &held), [3, 3, 3]);
        }

        #[test]
        fn sliding_off_stops_the_repeat() {
            let slid = [
                press(125.0, 15.0),
                frame(0),
                Event::Touch(touch::Event::FingerMoved {
                    id: Finger(0),
                    position: at(70.0, 15.0),
                }),
                frame(400),
                frame(500),
            ];

            assert_eq!(play(2, &slid), [3]);
        }

        #[test]
        fn a_held_button_stops_at_the_end_of_the_range() {
            let held = [
                press(125.0, 15.0),
                frame(0),
                frame(400),
                frame(500),
                frame(600),
            ];

            // From 9: the tap reaches 10, but the value does not change in
            // this test, so the repeats keep stepping from 9.
            assert_eq!(play(9, &held), [10, 10, 10, 10]);
            // From 10 nothing can be pressed.
            assert!(play(10, &held).is_empty());
        }
    }
}
