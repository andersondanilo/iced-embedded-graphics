//! A roller: a scroll wheel of options with the selected one in the
//! middle, like LVGL's roller.
//!
//! Drag it up or down with a finger and lift it to select the option that
//! settles in the middle, tap an option above or below to select it, or use
//! the mouse wheel. With [`infinite`](Roller::infinite), the options wrap
//! around.
//!
//! ```rust
//! # use iced_embedded_graphics::core::{Color, Element};
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { MonthSelected(&'static str) }
//! # const MONTHS: [&str; 3] = ["January", "February", "March"];
//! # struct Calendar { month: &'static str }
//! # impl Calendar {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::roller;
//!
//! roller(MONTHS, Some(self.month), Message::MonthSelected).visible_rows(5)
//! #   .into()
//! # }
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::string::ToString;
use core::borrow::Borrow;
use core::marker::PhantomData;
use iced_core::layout::{Limits, Node};
use iced_core::text::{self, LineHeight, Paragraph as _, Shaping, Wrapping};
use iced_core::time::{Duration, Instant};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Widget, alignment, mouse, renderer,
    window,
};

/// How far (in logical pixels) a finger moves before a tap becomes a drag.
const SLOP: f32 = 4.0;
/// The horizontal padding around the options.
const PADDING: f32 = 12.0;
/// How long the options take to settle on the selected one.
const SETTLE: Duration = Duration::from_millis(150);

/// Creates a [`Roller`] of `options` with `selected` in the middle.
/// `on_select` is called with the option selected by the user.
///
/// Like iced's pick list, `options` is anything that borrows as a slice: an
/// array, a `Vec`, a slice...
pub fn roller<'a, T, L, V, Message, Theme>(
    options: L,
    selected: Option<V>,
    on_select: impl Fn(T) -> Message + 'a,
) -> Roller<'a, T, L, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    V: Borrow<T>,
    Theme: Catalog,
{
    Roller::new(options, selected, on_select)
}

/// A scroll wheel of options. See the [module documentation](self).
pub struct Roller<'a, T, L, Message, Theme>
where
    Theme: Catalog,
{
    options: L,
    selected: Option<usize>,
    on_select: Box<dyn Fn(T) -> Message + 'a>,
    rows: usize,
    infinite: bool,
    text_size: Option<Pixels>,
    width: Length,
    class: Theme::Class<'a>,
    _option: PhantomData<T>,
}

impl<'a, T, L, Message, Theme> Roller<'a, T, L, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
    Theme: Catalog,
{
    /// Creates a [`Roller`] of `options` showing three rows, as wide as the
    /// widest option.
    pub fn new<V: Borrow<T>>(
        options: L,
        selected: Option<V>,
        on_select: impl Fn(T) -> Message + 'a,
    ) -> Self {
        let selected = selected.and_then(|selected| {
            options
                .borrow()
                .iter()
                .position(|option| option == selected.borrow())
        });

        Self {
            options,
            selected,
            on_select: Box::new(on_select),
            rows: 3,
            infinite: false,
            text_size: None,
            width: Length::Shrink,
            class: Theme::default(),
            _option: PhantomData,
        }
    }

    /// Sets the number of visible rows. Even numbers are rounded up so
    /// that the selected option is in the middle.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1) | 1;
        self
    }

    /// Makes the options wrap around: after the last comes the first.
    pub fn infinite(mut self, infinite: bool) -> Self {
        self.infinite = infinite;
        self
    }

    /// Sets the text size of the options.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets the width of the roller.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the roller.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the roller.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn options(&self) -> &[T] {
        self.options.borrow()
    }

    fn size<Renderer: text::Renderer>(&self, renderer: &Renderer) -> Pixels {
        self.text_size.unwrap_or_else(|| renderer.default_size())
    }

    fn wheel(&self, row: f32) -> Wheel {
        Wheel {
            row,
            count: self.options().len(),
            infinite: self.infinite,
        }
    }

    /// The scroll position shown: following the finger, settling on the
    /// selected option, or resting on it.
    fn scroll(&self, state: &State, row: f32) -> f32 {
        let wheel = self.wheel(row);
        let rest = self.selected.unwrap_or(0) as f32 * row;

        match (state.drag, state.settle) {
            (Some(drag), _) => drag.scroll,
            (None, Some(settle)) => {
                let to = wheel.closest(rest, settle.from);

                settle.from + (to - settle.from) * ease(settle.progress)
            }
            (None, None) => rest,
        }
    }
}

/// The geometry of the options of a roller.
#[derive(Debug, Clone, Copy)]
struct Wheel {
    row: f32,
    count: usize,
    infinite: bool,
}

impl Wheel {
    /// The option at `index` rows from the first one, if any.
    fn option(self, index: i64) -> Option<usize> {
        if self.count == 0 {
            None
        } else if self.infinite {
            Some(index.rem_euclid(self.count as i64) as usize)
        } else {
            usize::try_from(index).ok().filter(|&i| i < self.count)
        }
    }

    /// The option closest to the middle at `scroll`.
    fn nearest(self, scroll: f32) -> usize {
        let index = libm::roundf(scroll / self.row) as i64;

        self.option(index).unwrap_or(if index < 0 {
            0
        } else {
            self.count.saturating_sub(1)
        })
    }

    /// Keeps a dragged scroll position within the options.
    fn clamp(self, scroll: f32) -> f32 {
        if self.infinite {
            scroll
        } else {
            scroll.clamp(0.0, self.count.saturating_sub(1) as f32 * self.row)
        }
    }

    /// The position of `scroll` (a resting position) closest to `from`:
    /// options that wrap around can be reached in both directions.
    fn closest(self, scroll: f32, from: f32) -> f32 {
        if !self.infinite || self.count == 0 {
            return scroll;
        }

        let turn = self.count as f32 * self.row;

        scroll + libm::roundf((from - scroll) / turn) * turn
    }
}

/// Eases out: fast at first, slowing down at the end.
fn ease(progress: f32) -> f32 {
    let rest = 1.0 - progress.clamp(0.0, 1.0);

    1.0 - rest * rest * rest
}

/// The height of a row for text of `size`.
fn row_height(size: Pixels) -> f32 {
    libm::roundf(size.0 * 1.3 + 8.0)
}

/// A drag in progress.
#[derive(Debug, Clone, Copy)]
struct Drag {
    /// Where the finger went down.
    origin: f32,
    /// The scroll position when it went down.
    start: f32,
    /// The current scroll position.
    scroll: f32,
    /// Whether the finger moved far enough to scroll.
    moved: bool,
}

/// The options moving to the selected one.
#[derive(Debug, Clone, Copy)]
struct Settle {
    /// The scroll position it starts from.
    from: f32,
    /// The time of its first frame.
    start: Option<Instant>,
    /// From 0 to 1.
    progress: f32,
}

/// The state of a [`Roller`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    drag: Option<Drag>,
    settle: Option<Settle>,
}

impl State {
    /// Starts settling from `from` on the selected option.
    fn settle(&mut self, from: f32, shell: &mut Shell<'_, impl Sized>) {
        self.settle = Some(Settle {
            from,
            start: None,
            progress: 0.0,
        });
        shell.request_redraw();
    }
}

impl<'a, T, L, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Roller<'a, T, L, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    L: Borrow<[T]> + 'a,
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
        let size = self.size(renderer);
        let height = row_height(size) * self.rows as f32;

        let widest = self
            .options()
            .iter()
            .map(|option| {
                let label = option.to_string();

                Renderer::Paragraph::with_text(text::Text {
                    content: label.as_str(),
                    bounds: Size::INFINITE,
                    size,
                    line_height: LineHeight::default(),
                    font: renderer.default_font(),
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                })
                .min_width()
            })
            .fold(0.0, f32::max);

        let size = limits.resolve(
            self.width,
            Length::Fixed(height),
            Size::new(libm::ceilf(widest) + 2.0 * PADDING, height),
        );

        Node::new(size)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let count = self.options().len();

        if count == 0 {
            return;
        }

        let bounds = layout.bounds();
        let row = row_height(self.size(renderer));
        let wheel = self.wheel(row);
        let scroll = self.scroll(tree.state.downcast_ref::<State>(), row);
        let state = tree.state.downcast_mut::<State>();

        let selected = match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) if bounds.contains(point) => {
                // Catch the options where they are, even while settling.
                state.settle = None;
                state.drag = Some(Drag {
                    origin: point.y,
                    start: scroll,
                    scroll,
                    moved: false,
                });
                shell.capture_event();
                return;
            }
            Some(Pointer::Moved(point)) => {
                let Some(drag) = &mut state.drag else {
                    return;
                };

                let dy = point.y - drag.origin;
                drag.moved |= dy.abs() > SLOP;

                if drag.moved {
                    drag.scroll = wheel.clamp(drag.start - dy);
                    shell.request_redraw();
                }

                shell.capture_event();
                return;
            }
            Some(Pointer::Released(point)) => {
                let Some(drag) = state.drag.take() else {
                    return;
                };

                shell.capture_event();
                state.settle(drag.scroll, shell);

                if drag.moved {
                    wheel.nearest(drag.scroll)
                } else if let Some(point) =
                    point.filter(|p| bounds.contains(*p))
                {
                    let tapped = libm::floorf((point.y - bounds.y) / row)
                        as i64
                        - (self.rows / 2) as i64;
                    let middle = libm::roundf(drag.scroll / row) as i64;

                    wheel.option(middle + tapped).unwrap_or(if tapped < 0 {
                        0
                    } else {
                        count - 1
                    })
                } else {
                    return;
                }
            }
            _ => match event {
                Event::Window(window::Event::RedrawRequested(now)) => {
                    if let Some(settle) = &mut state.settle {
                        let start = *settle.start.get_or_insert(*now);
                        let elapsed = now.duration_since(start);

                        if elapsed >= SETTLE {
                            state.settle = None;
                        } else {
                            settle.progress =
                                elapsed.as_secs_f32() / SETTLE.as_secs_f32();
                            shell.request_redraw();
                        }
                    }

                    return;
                }
                Event::Mouse(mouse::Event::WheelScrolled { delta })
                    if cursor.is_over(bounds) =>
                {
                    let y = match delta {
                        mouse::ScrollDelta::Lines { y, .. }
                        | mouse::ScrollDelta::Pixels { y, .. } => *y,
                    };

                    shell.capture_event();

                    let current = wheel.nearest(scroll) as i64;
                    let step = if y > 0.0 {
                        -1
                    } else if y < 0.0 {
                        1
                    } else {
                        return;
                    };

                    state.settle(scroll, shell);
                    wheel.option(current + step).unwrap_or(current as usize)
                }
                _ => return,
            },
        };

        if Some(selected) != self.selected {
            shell.publish((self.on_select)(self.options()[selected].clone()));
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree
            .state
            .downcast_ref::<State>()
            .drag
            .is_some_and(|d| d.moved)
        {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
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
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let style = theme.style(&self.class);
        let size = self.size(renderer);
        let row = row_height(size);
        let wheel = self.wheel(row);
        let middle = bounds.y + (self.rows / 2) as f32 * row;
        let scroll = self.scroll(tree.state.downcast_ref::<State>(), row);

        if let Some(background) = style.background {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: style.border,
                    ..renderer::Quad::default()
                },
                background,
            );
        }

        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle::new(
                    Point::new(bounds.x, middle),
                    Size::new(bounds.width, row),
                ),
                border: Border {
                    radius: style.border.radius,
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            style.selected_background,
        );

        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };

        let current = libm::roundf(scroll / row) as i64;

        // Only the rows around the middle can show.
        let first =
            libm::floorf(scroll / row) as i64 - (self.rows / 2) as i64 - 1;

        for index in first..first + self.rows as i64 + 3 {
            let Some(option) = wheel.option(index) else {
                continue;
            };

            let top = middle + index as f32 * row - scroll;

            renderer.fill_text(
                text::Text {
                    content: self.options()[option].to_string(),
                    bounds: Size::new(bounds.width, row),
                    size,
                    line_height: LineHeight::default(),
                    font: renderer.default_font(),
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                },
                Point::new(bounds.center_x(), top + row / 2.0),
                if index == current {
                    style.selected_text_color
                } else {
                    style.text_color
                },
                clip,
            );
        }
    }
}

impl<'a, T, L, Message, Theme, Renderer> From<Roller<'a, T, L, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(roller: Roller<'a, T, L, Message, Theme>) -> Self {
        Element::new(roller)
    }
}

/// The appearance of a [`Roller`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background behind the options, if any.
    pub background: Option<Background>,
    /// The border around the roller; its radius also rounds the band of
    /// the selected option.
    pub border: Border,
    /// The band behind the option in the middle.
    pub selected_background: Background,
    /// The color of the options.
    pub text_color: Color,
    /// The color of the option in the middle.
    pub selected_text_color: Color,
}

/// The theme catalog of a [`Roller`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Roller`].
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

/// The default style of a [`Roller`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: Some(palette.background.weak.color.into()),
        border: Border {
            radius: 6.0.into(),
            ..Border::default()
        },
        selected_background: palette.primary.base.color.into(),
        text_color: palette.background.weak.text,
        selected_text_color: palette.primary.base.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;

    const ROW: f32 = 28.0;

    fn wheel(infinite: bool) -> Wheel {
        Wheel {
            row: ROW,
            count: 7,
            infinite,
        }
    }

    #[test]
    fn scrolls_snap_to_the_nearest_option() {
        let w = wheel(false);

        assert_eq!(w.nearest(0.0), 0);
        assert_eq!(w.nearest(ROW * 1.4), 1);
        assert_eq!(w.nearest(ROW * 1.6), 2);
        assert_eq!(w.nearest(-ROW), 0);
        assert_eq!(w.nearest(ROW * 20.0), 6);
        assert_eq!(w.clamp(-5.0), 0.0);
        assert_eq!(w.clamp(ROW * 9.0), ROW * 6.0);
    }

    #[test]
    fn infinite_wheels_wrap_around() {
        let w = wheel(true);

        assert_eq!(w.nearest(-ROW), 6);
        assert_eq!(w.nearest(ROW * 8.0), 1);
        assert_eq!(w.option(-8), Some(6));
        assert_eq!(w.clamp(-500.0), -500.0);
        // From just above the first option, the last one is a row up.
        assert_eq!(w.closest(6.0 * ROW, -10.0), -ROW);
        assert_eq!(wheel(false).closest(6.0 * ROW, -10.0), 6.0 * ROW);
    }

    #[test]
    fn settling_eases_out() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!(ease(0.5) > 0.8);
    }

    #[test]
    fn options_borrow_as_slices() {
        let owned = Roller::<'_, u8, Vec<u8>, u8, iced_widget::Theme>::new(
            vec![1, 2, 3],
            Some(2),
            |o| o,
        );
        assert_eq!(owned.selected, Some(1));

        let array = Roller::<'_, &str, [&str; 2], (), iced_widget::Theme>::new(
            ["a", "b"],
            Some(&"b"),
            |_| (),
        )
        .visible_rows(4);
        assert_eq!(array.selected, Some(1));
        assert_eq!(array.rows, 5);
    }

    #[test]
    fn released_options_settle_then_stop_redrawing() {
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::touch::{self, Finger};
        use iced_core::{clipboard, window::RedrawRequest};
        use iced_runtime::user_interface::{Cache, State as Ui, UserInterface};

        let mut renderer = crate::Renderer::<Rgb888>::new();
        let element: Element<'_, u8, iced_widget::Theme, _> =
            Roller::new([0_u8, 1, 2, 3, 4], Some(2), |o| o).into();
        let mut ui = UserInterface::build(
            element,
            Size::new(80.0, 200.0),
            Cache::default(),
            &mut renderer,
        );

        let finger = |event| Event::Touch(event);
        let at = |y| Point::new(20.0, y);
        let mut messages = Vec::new();
        let mut redraw = |ui: &mut UserInterface<'_, u8, _, _>,
                          renderer: &mut _,
                          events: &[Event]| {
            match ui
                .update(
                    events,
                    mouse::Cursor::Unavailable,
                    renderer,
                    &mut clipboard::Null,
                    &mut messages,
                )
                .0
            {
                Ui::Updated { redraw_request, .. } => redraw_request,
                Ui::Outdated => RedrawRequest::Wait,
            }
        };

        // Drag up by a bit more than a row and lift.
        let _ = redraw(
            &mut ui,
            &mut renderer,
            &[
                finger(touch::Event::FingerPressed {
                    id: Finger(0),
                    position: at(40.0),
                }),
                finger(touch::Event::FingerMoved {
                    id: Finger(0),
                    position: at(10.0),
                }),
                finger(touch::Event::FingerLifted {
                    id: Finger(0),
                    position: at(10.0),
                }),
            ],
        );

        let frame = |ms| {
            Event::Window(window::Event::RedrawRequested(
                Instant::ZERO + Duration::from_millis(ms),
            ))
        };

        assert_eq!(
            redraw(&mut ui, &mut renderer, &[frame(0)]),
            RedrawRequest::NextFrame
        );
        assert_eq!(
            redraw(&mut ui, &mut renderer, &[frame(100)]),
            RedrawRequest::NextFrame
        );
        assert_eq!(
            redraw(&mut ui, &mut renderer, &[frame(200)]),
            RedrawRequest::Wait,
            "settled"
        );
        assert_eq!(messages, [3]);
    }
}
