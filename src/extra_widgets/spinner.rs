//! A spinner: an arc turning around a circle while something is busy,
//! like LVGL's spinner.
//!
//! It animates on its own from the redraw events of the runtime: show it
//! while a task runs and drop it from the view when the task is done.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # use iced_embedded_graphics::widget::{column, text};
//! # struct Wifi { connecting: bool }
//! # impl Wifi {
//! # fn view(&self) -> Element<'_, (), Theme, R> {
//! use iced_embedded_graphics::extra_widgets::spinner;
//!
//! let mut content = column![text("Wi-Fi")];
//!
//! if self.connecting {
//!     content = content.push(spinner().size(40));
//! }
//! # content.into()
//! # }
//! # }
//! ```
use super::shape::{self, ArcCache, Cap};

use alloc::boxed::Box;
use core::cell::RefCell;
use core::f32::consts::TAU;
use iced_core::layout::{self, Limits, Node};
use iced_core::time::{Duration, Instant};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Clipboard, Color, Degrees, Element, Event, Layout, Length, Pixels, Radians,
    Rectangle, Shell, Size, Widget, mouse, renderer, window,
};

/// Creates a [`Spinner`].
pub fn spinner<'a, Theme>() -> Spinner<'a, Theme>
where
    Theme: Catalog,
{
    Spinner::new()
}

/// An arc turning around a circle. See the [module documentation](self).
pub struct Spinner<'a, Theme>
where
    Theme: Catalog,
{
    size: f32,
    thickness: f32,
    arc_length: f32,
    period: Duration,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Spinner<'a, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Spinner`] of 32 × 32 whose quarter-circle arc turns once
    /// per second.
    pub fn new() -> Self {
        Self {
            size: 32.0,
            thickness: 4.0,
            arc_length: Radians::from(Degrees(90.0)).0,
            period: Duration::from_secs(1),
            class: Theme::default(),
        }
    }

    /// Sets the width and height of the spinner.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into().0.max(1.0);
        self
    }

    /// Sets the thickness of the track and the arc (4 by default).
    pub fn thickness(mut self, thickness: impl Into<Pixels>) -> Self {
        self.thickness = thickness.into().0.max(1.0);
        self
    }

    /// Sets the length of the turning arc (90° by default).
    pub fn arc_length(mut self, length: impl Into<Radians>) -> Self {
        self.arc_length = length.into().0.clamp(0.0, TAU);
        self
    }

    /// Sets the time of a whole turn (1 second by default, from 1 ms to an
    /// hour).
    pub fn period(mut self, period: Duration) -> Self {
        self.period =
            period.clamp(Duration::from_millis(1), Duration::from_secs(3600));
        self
    }

    /// Sets the style of the spinner.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the spinner.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The radius of the middle of the track.
    fn radius(&self) -> f32 {
        ((self.size - self.thickness) / 2.0).max(0.5)
    }

    /// The angle step of the arc: the spinner turns by whole steps, so the
    /// vertices of the arc stay on the angle grid of its circle.
    fn step(&self) -> f32 {
        shape::step(self.radius() + self.thickness / 2.0)
    }
}

impl<Theme> Default for Spinner<'_, Theme>
where
    Theme: Catalog,
{
    fn default() -> Self {
        Self::new()
    }
}

/// The step of the turn `elapsed` microseconds into it, for `steps` steps
/// per `period` microseconds, and the time from the start of the turn at
/// which the next step begins.
fn turn(elapsed: u64, period: u64, steps: u64) -> (u64, u64) {
    let into = elapsed % period;
    let step = into * steps / period;
    let next = ((step + 1) * period).div_ceil(steps);

    (step, elapsed - into + next)
}

/// The state of a [`Spinner`].
#[derive(Debug, Default)]
struct State {
    /// The time of the first frame.
    start: Option<Instant>,
    /// The current step of the turn.
    step: u64,
    /// The paths of the last frame: the track is always the same, and the
    /// arc is built in the buffers of the one before.
    track: RefCell<ArcCache>,
    arc: RefCell<ArcCache>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Spinner<'_, Theme>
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

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Event::Window(window::Event::RedrawRequested(now)) = event else {
            return;
        };

        let state = tree.state.downcast_mut::<State>();
        let start = *state.start.get_or_insert(*now);
        let period = self.period.as_micros() as u64;
        let steps = libm::roundf(TAU / self.step()) as u64;
        let (step, next) =
            turn(now.duration_since(start).as_micros() as u64, period, steps);

        state.step = step;

        if let Some(next) = start.checked_add(Duration::from_micros(next)) {
            shell.request_redraw_at(next);
        }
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
        let center = layout.bounds().center();
        let radius = self.radius();
        let step = self.step();
        let state = tree.state.downcast_ref::<State>();

        if let Some(track) = style.track {
            renderer.fill_path(
                state.track.borrow_mut().arc(
                    center,
                    radius,
                    self.thickness,
                    0.0,
                    TAU,
                    Cap::Butt,
                ),
                track,
            );
        }

        // Both ends on the angle grid; the head starts at the top.
        let quarter = libm::roundf(TAU / 4.0 / step);
        let head = (state.step as f32 - quarter) * step;
        let tail = head - libm::roundf(self.arc_length / step) * step;

        renderer.fill_path(
            state.arc.borrow_mut().arc(
                center,
                radius,
                self.thickness,
                tail,
                head,
                Cap::Round,
            ),
            style.arc,
        );
    }
}

impl<'a, Message, Theme, Renderer> From<Spinner<'a, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Theme: Catalog + 'a,
    Renderer: super::Renderer + 'a,
{
    fn from(spinner: Spinner<'a, Theme>) -> Self {
        Element::new(spinner)
    }
}

/// The appearance of a [`Spinner`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the circle the arc turns around, if any.
    pub track: Option<Color>,
    /// The color of the turning arc.
    pub arc: Color,
}

/// The theme catalog of a [`Spinner`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Spinner`].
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

/// The default style of a [`Spinner`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        track: Some(palette.background.strong.color),
        arc: palette.primary.base.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_go_by_whole_steps() {
        // 60 steps per second.
        assert_eq!(turn(0, 1_000_000, 60), (0, 16_667));
        assert_eq!(turn(16_666, 1_000_000, 60), (0, 16_667));
        assert_eq!(turn(16_667, 1_000_000, 60), (1, 33_334));
        // The second turn starts over.
        assert_eq!(turn(1_000_000, 1_000_000, 60), (0, 1_016_667));
        assert_eq!(turn(1_999_999, 1_000_000, 60), (59, 2_000_000));
    }

    #[test]
    fn the_next_step_is_always_later() {
        for elapsed in (0..3_000_000).step_by(7_919) {
            let (_, next) = turn(elapsed, 1_000_000, 48);
            assert!(next > elapsed, "{elapsed}");
        }
    }
}
