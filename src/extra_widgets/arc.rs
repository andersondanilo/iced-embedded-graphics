//! An arc: a value along a circular track, dragged with a finger.
//!
//! Like LVGL's arc, it draws a background track, an indicator from the
//! start of the track to the value and a knob at the value. Put a label in
//! its middle with a [`stack`](fn@iced_widget::stack).
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { VolumeChanged(f32) }
//! # struct Player { volume: f32 }
//! # impl Player {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::arc;
//!
//! arc(0.0..=100.0, self.volume)
//!     .on_change(Message::VolumeChanged)
//!     .step(1.0)
//!     .size(160)
//! #   .into()
//! # }
//! # }
//! ```
use super::shape::{self, ArcCache, Cap, Path};
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use core::cell::RefCell;
use core::f32::consts::TAU;
use core::ops::RangeInclusive;
use iced_core::layout::{self, Limits, Node};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Clipboard, Color, Degrees, Element, Event, Layout, Length, Pixels, Point,
    Radians, Rectangle, Shell, Size, Widget, mouse, renderer,
};
use num_traits::FromPrimitive;

/// How far from the track (in logical pixels) a press still grabs it.
const SLOP: f32 = 12.0;
/// The knob is this much larger than the track on each side.
const KNOB_PADDING: f32 = 3.0;

/// Creates an [`Arc`] for `value` in `range`.
///
/// Like iced's slider, the value can be any number type: `f32`, `u8`,
/// `i32`...
pub fn arc<'a, T, Message, Theme>(
    range: RangeInclusive<T>,
    value: T,
) -> Arc<'a, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive,
    Theme: Catalog,
{
    Arc::new(range, value)
}

/// Where the indicator of an [`Arc`] starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// From the start of the track (the minimum) to the value.
    #[default]
    Normal,
    /// From the end of the track (the minimum) back to the value.
    Reverse,
    /// From the middle of the track to the value: for values around a
    /// center, like a balance.
    Symmetrical,
}

/// A value along a circular track. See the [module documentation](self).
pub struct Arc<'a, T, Message, Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    value: T,
    step: Option<T>,
    on_change: Option<Box<dyn Fn(T) -> Message + 'a>>,
    on_release: Option<Message>,
    start: f32,
    sweep: f32,
    mode: Mode,
    width: Length,
    height: Length,
    thickness: f32,
    knob: bool,
    class: Theme::Class<'a>,
}

impl<'a, T, Message, Theme> Arc<'a, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive,
    Theme: Catalog,
{
    /// Creates an [`Arc`] for `value` in `range`.
    ///
    /// The track starts at the bottom left (135°) and turns three quarters
    /// of a circle clockwise. Without [`on_change`](Self::on_change), the
    /// arc only shows the value; with its knob, it looks disabled.
    pub fn new(range: RangeInclusive<T>, value: T) -> Self {
        Self {
            range,
            value,
            step: None,
            on_change: None,
            on_release: None,
            start: Radians::from(Degrees(135.0)).0,
            sweep: Radians::from(Degrees(270.0)).0,
            mode: Mode::default(),
            width: Length::Fixed(120.0),
            height: Length::Fixed(120.0),
            thickness: 10.0,
            knob: true,
            class: Theme::default(),
        }
    }

    /// Makes the arc draggable: `on_change` is called with each new value.
    pub fn on_change(mut self, on_change: impl Fn(T) -> Message + 'a) -> Self {
        self.on_change = Some(Box::new(on_change));
        self
    }

    /// Makes the arc draggable if `on_change` is `Some`, and disabled
    /// otherwise.
    pub fn on_change_maybe(
        mut self,
        on_change: Option<impl Fn(T) -> Message + 'a>,
    ) -> Self {
        self.on_change =
            on_change.map(|f| Box::new(f) as Box<dyn Fn(T) -> Message + 'a>);
        self
    }

    /// Sets the message published when the finger lifts after a drag.
    pub fn on_release(mut self, message: Message) -> Self {
        self.on_release = Some(message);
        self
    }

    /// Rounds dragged values to multiples of `step` from the minimum. By
    /// default, values change continuously (by whole numbers for integer
    /// types).
    pub fn step(mut self, step: T) -> Self {
        self.step = (step.into() > 0.0).then_some(step);
        self
    }

    /// Sets where the track starts (0 points right, angles grow clockwise)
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

    /// Sets the [`Mode`] of the indicator.
    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the width of the arc. The track is a circle that fits the
    /// bounds.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the arc.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the width and height of the arc.
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        let size = size.into().0;
        self.width = Length::Fixed(size);
        self.height = Length::Fixed(size);
        self
    }

    /// Sets the thickness of the track (10 by default).
    pub fn thickness(mut self, thickness: impl Into<Pixels>) -> Self {
        self.thickness = thickness.into().0.max(1.0);
        self
    }

    /// Sets whether the knob is drawn at the value (it is by default).
    pub fn knob(mut self, knob: bool) -> Self {
        self.knob = knob;
        self
    }

    /// Sets the style of the arc.
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the arc.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The value as a fraction of the range, from 0 to 1.
    fn fraction(&self) -> f32 {
        let (min, max) = self.bounds();

        if max > min {
            ((self.value.into() - min) / (max - min)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    fn bounds(&self) -> (f64, f64) {
        ((*self.range.start()).into(), (*self.range.end()).into())
    }

    /// The position of a fraction along the track, from 0 (start) to 1.
    fn position(&self, fraction: f32) -> f32 {
        match self.mode {
            Mode::Reverse => 1.0 - fraction,
            Mode::Normal | Mode::Symmetrical => fraction,
        }
    }

    /// The center and the radius of the middle of the track.
    fn circle(&self, bounds: Rectangle) -> (Point, f32) {
        let side = bounds.width.min(bounds.height);
        let margin = if self.knob {
            self.thickness / 2.0 + KNOB_PADDING
        } else {
            self.thickness / 2.0
        };

        (bounds.center(), (side / 2.0 - margin).max(1.0))
    }

    /// Whether `point` is close enough to the track to grab it.
    fn grabs(&self, bounds: Rectangle, point: Point) -> bool {
        let (center, radius) = self.circle(bounds);
        let distance = center.distance(point);

        bounds.contains(point)
            && (distance - radius).abs() <= self.thickness / 2.0 + SLOP
    }

    /// The value under `point` while dragging.
    fn value_at(
        &self,
        bounds: Rectangle,
        point: Point,
        state: &mut State,
    ) -> T {
        let (center, _) = self.circle(bounds);
        let angle = libm::atan2f(point.y - center.y, point.x - center.x);
        let position = position_at(angle, self.start, self.sweep, state.last);
        let fraction = f64::from(self.position(position));
        let (min, max) = self.bounds();
        let mut value = min + fraction * (max - min);

        if let Some(step) = self.step {
            let step = step.into();
            value = min + libm::round((value - min) / step) * step;
        }

        state.last = Some(position);

        super::number(value.clamp(min, max.max(min))).unwrap_or(self.value)
    }
}

/// Maps an angle (radians, y down) to a position along a track from
/// `start` turning `sweep`, from 0 to 1.
///
/// Angles in the gap of the track snap to the closest end. While dragging
/// (`last` is the previous position) the position does not jump across the
/// gap from one end to the other.
pub(crate) fn position_at(
    angle: f32,
    start: f32,
    sweep: f32,
    last: Option<f32>,
) -> f32 {
    let mut offset = libm::fmodf(angle - start, TAU);

    if offset < 0.0 {
        offset += TAU;
    }

    let position = if sweep <= 0.0 {
        0.0
    } else if offset <= sweep {
        offset / sweep
    } else if offset - sweep < TAU - offset {
        1.0
    } else {
        0.0
    };

    match last {
        Some(last) if (position - last).abs() > 0.5 => {
            if last > 0.5 {
                1.0
            } else {
                0.0
            }
        }
        _ => position,
    }
}

/// The state of an [`Arc`].
#[derive(Debug, Default)]
struct State {
    dragging: bool,
    /// The last dragged position along the track.
    last: Option<f32>,
    /// The paths of the last frame: the track is always the same, and the
    /// indicator only changes with the value.
    track: RefCell<ArcCache>,
    indicator: RefCell<ArcCache>,
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Arc<'_, T, Message, Theme>
where
    T: Copy + Into<f64> + FromPrimitive + PartialEq,
    Message: Clone,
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
        let Some(on_change) = &self.on_change else {
            return;
        };

        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();

        let point = match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) if self.grabs(bounds, point) => {
                state.dragging = true;
                state.last = None;
                shell.request_redraw();
                point
            }
            Some(Pointer::Moved(point)) if state.dragging => point,
            Some(Pointer::Released(_)) if state.dragging => {
                state.dragging = false;
                state.last = None;

                if let Some(message) = &self.on_release {
                    shell.publish(message.clone());
                }

                shell.request_redraw();
                shell.capture_event();
                return;
            }
            _ => return,
        };

        let value = self.value_at(bounds, point, state);

        if value != self.value {
            shell.publish(on_change(value));
        }

        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.on_change.is_none() {
            return mouse::Interaction::None;
        }

        if tree.state.downcast_ref::<State>().dragging {
            mouse::Interaction::Grabbing
        } else if cursor
            .position()
            .is_some_and(|p| self.grabs(layout.bounds(), p))
        {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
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
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let (center, radius) = self.circle(bounds);
        let state = tree.state.downcast_ref::<State>();
        let dragging = state.dragging;

        let status = if self.on_change.is_none() {
            // A knob invites dragging: without `on_change`, it is disabled.
            if self.knob {
                Status::Disabled
            } else {
                Status::Active
            }
        } else if dragging {
            Status::Dragged
        } else if cursor.position().is_some_and(|p| self.grabs(bounds, p)) {
            Status::Hovered
        } else {
            Status::Active
        };

        let style = theme.style(&self.class, status);
        let angle = |position: f32| self.start + self.sweep * position;

        renderer.fill_path(
            state.track.borrow_mut().arc(
                center,
                radius,
                self.thickness,
                angle(0.0),
                angle(1.0),
                Cap::Round,
            ),
            style.track,
        );

        let position = self.position(self.fraction());
        let (from, to) = match self.mode {
            Mode::Normal => (0.0, position),
            Mode::Reverse => (position, 1.0),
            Mode::Symmetrical => (position.min(0.5), position.max(0.5)),
        };

        if to > from {
            renderer.fill_path(
                state.indicator.borrow_mut().arc(
                    center,
                    radius,
                    self.thickness,
                    angle(from),
                    angle(to),
                    Cap::Round,
                ),
                style.indicator,
            );
        }

        if self.knob {
            renderer.fill_path(
                &Path::circle(
                    shape::at(center, radius, angle(position)),
                    self.thickness / 2.0 + KNOB_PADDING,
                ),
                style.knob,
            );
        }
    }
}

impl<'a, T, Message, Theme, Renderer> From<Arc<'a, T, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: Copy + Into<f64> + FromPrimitive + PartialEq + 'a,
    Message: Clone + 'a,
    Theme: Catalog + 'a,
    Renderer: super::Renderer + 'a,
{
    fn from(arc: Arc<'a, T, Message, Theme>) -> Self {
        Element::new(arc)
    }
}

/// The interaction status of an [`Arc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Not touched.
    Active,
    /// The cursor is over the track.
    Hovered,
    /// The track is being dragged.
    Dragged,
    /// The arc has a knob but no [`on_change`](Arc::on_change).
    Disabled,
}

/// The appearance of an [`Arc`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the whole track.
    pub track: Color,
    /// The color of the indicator, over the track.
    pub indicator: Color,
    /// The color of the knob.
    pub knob: Color,
}

/// The theme catalog of an [`Arc`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for an [`Arc`].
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

/// The default style of an [`Arc`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme, status: Status) -> Style {
    let palette = theme.extended_palette();

    Style {
        track: palette.background.strong.color,
        indicator: match status {
            Status::Active => palette.primary.base.color,
            Status::Hovered | Status::Dragged => palette.primary.strong.color,
            Status::Disabled => palette.primary.base.color.scale_alpha(0.5),
        },
        knob: match status {
            Status::Disabled => palette.background.strong.text,
            _ => palette.primary.base.text,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    const START: f32 = 0.75 * PI;
    const SWEEP: f32 = 1.5 * PI;

    #[test]
    fn angles_map_to_positions() {
        assert_eq!(position_at(START, START, SWEEP, None), 0.0);
        assert!((position_at(1.5 * PI, START, SWEEP, None) - 0.5).abs() < 1e-5);
        // Up is -π/2 with atan2.
        assert!(
            (position_at(-0.5 * PI, START, SWEEP, None) - 0.5).abs() < 1e-5
        );
        assert!(
            (position_at(0.25 * PI, START, SWEEP, None) - 1.0).abs() < 1e-5
        );
    }

    #[test]
    fn the_gap_snaps_to_the_closest_end() {
        // The gap is at the bottom, between 45° and 135°.
        assert_eq!(position_at(0.3 * PI, START, SWEEP, None), 1.0);
        assert_eq!(position_at(0.7 * PI, START, SWEEP, None), 0.0);
    }

    #[test]
    fn drags_do_not_jump_across_the_gap() {
        // From the maximum, past the gap, to just after the start.
        assert_eq!(position_at(0.8 * PI, START, SWEEP, Some(0.98)), 1.0);
        assert_eq!(position_at(0.2 * PI, START, SWEEP, Some(0.02)), 0.0);
    }

    #[test]
    fn values_follow_steps_and_modes() {
        let arc = Arc::<'_, f32, (), iced_widget::Theme>::new(0.0..=10.0, 3.0)
            .step(2.0)
            .size(100);
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));
        let mut state = State::default();

        // Straight up is the middle of the track: 5, rounded to 4 or 6.
        let value = arc.value_at(bounds, Point::new(50.0, 2.0), &mut state);
        assert!(value == 4.0 || value == 6.0, "{value}");

        let reverse = arc.mode(Mode::Reverse);
        let mut state = State::default();
        // The bottom left end is the maximum in reverse.
        let value =
            reverse.value_at(bounds, Point::new(10.0, 90.0), &mut state);
        assert_eq!(value, 10.0);
    }

    #[test]
    fn integer_values_round_to_the_nearest() {
        let arc =
            Arc::<'_, u8, (), iced_widget::Theme>::new(0..=10, 0).size(100);
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));

        // Straight up is 5; a little to the right of it rounds to 5 or 6,
        // never truncates to 5 from 5.9.
        let value =
            arc.value_at(bounds, Point::new(50.0, 2.0), &mut State::default());
        assert_eq!(value, 5);

        let value =
            arc.value_at(bounds, Point::new(58.0, 3.0), &mut State::default());
        let exact = 5.0 + 10.0 * libm::atan2f(8.0, 47.0) / (1.5 * PI);
        assert_eq!(value, libm::roundf(exact) as u8, "{exact}");
    }
}
