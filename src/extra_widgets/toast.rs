//! A toast: a short notification over the screen that goes away by itself,
//! like LVGL's toast or Android's snackbar.
//!
//! Put it on top of the screen in a [`stack`](fn@iced_widget::stack) while
//! it is shown (a stack is as large as its first layer: make that the whole
//! screen). Unlike a [`message_box`](mod@super::message_box), it is not
//! modal: touches outside the toast reach what is behind it.
//!
//! The toast counts its time from the redraw events of the runtime, like the
//! [`spinner`](mod@super::spinner), and sends [`on_timeout`](Toast::on_timeout)
//! once its [`duration`](Toast::duration) is over, or when it is tapped. The
//! application then drops it from the view. Without `on_timeout`, it stays
//! until the application drops it. Showing another text restarts the time. It
//! does not fade: that would redraw the screen at every frame for little
//! gain on a slow display.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, stack, text};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { HideToast }
//! # struct Editor { saved: bool }
//! # impl Editor {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::core::time::Duration;
//! use iced_embedded_graphics::extra_widgets::toast;
//!
//! let mut screen = stack![text("Editor")];
//!
//! if self.saved {
//!     screen = screen.push(
//!         toast("Saved")
//!             .duration(Duration::from_secs(2))
//!             .on_timeout(Message::HideToast),
//!     );
//! }
//! # screen.into()
//! # }
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use iced_core::layout::{Limits, Node};
use iced_core::time::{Duration, Instant};
use iced_core::widget::Operation;
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Padding, Pixels, Rectangle, Shell, Size, Vector, Widget, alignment, mouse,
    overlay, renderer, window,
};
use iced_widget::{container, text};

/// The space between the toast and the edge of the screen.
const MARGIN: f32 = 12.0;

/// Creates a [`Toast`] showing `text`.
pub fn toast<'a, Message, Theme>(
    text: impl Into<String>,
) -> Toast<'a, Message, Theme>
where
    Theme: Catalog,
{
    Toast::new(text)
}

/// Where a [`Toast`] shows up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    /// At the top of the screen.
    Top,
    /// At the bottom of the screen.
    #[default]
    Bottom,
}

/// A notification that goes away by itself. See the
/// [module documentation](self).
pub struct Toast<'a, Message, Theme>
where
    Theme: Catalog,
{
    text: String,
    duration: Duration,
    on_timeout: Option<Message>,
    position: Position,
    max_width: f32,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme> Toast<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`Toast`] showing `text` for 3 seconds at the bottom of the
    /// screen, at most 200 wide.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            duration: Duration::from_secs(3),
            on_timeout: None,
            position: Position::default(),
            max_width: 200.0,
            class: Theme::default(),
        }
    }

    /// Sets how long the toast is shown (3 seconds by default).
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the message sent when the time is over, and when the toast is
    /// tapped, to take it away.
    pub fn on_timeout(mut self, message: Message) -> Self {
        self.on_timeout = Some(message);
        self
    }

    /// Sets whether the toast shows up at the top or the bottom of the
    /// screen (the bottom by default).
    pub fn position(mut self, position: Position) -> Self {
        self.position = position;
        self
    }

    /// Sets the widest the toast gets: longer texts go on another line.
    pub fn max_width(mut self, width: impl Into<Pixels>) -> Self {
        self.max_width = width.into().0.max(1.0);
        self
    }

    /// Sets the style of the toast.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the toast.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<'a, Message, Theme, Renderer> From<Toast<'a, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: Catalog + container::Catalog + iced_widget::text::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>:
        From<container::StyleFn<'a, Theme>>,
    Renderer: iced_core::text::Renderer<Font = Font> + 'a,
{
    fn from(toast: Toast<'a, Message, Theme>) -> Self {
        let class = Rc::new(toast.class);
        let key = key(&toast.text);

        let pill = container(text(toast.text))
            .padding(Padding::from([8.0, 14.0]))
            .max_width(toast.max_width)
            .style(move |theme: &Theme| {
                let style = Catalog::style(theme, &class);

                container::Style {
                    background: Some(style.background),
                    border: style.border,
                    text_color: Some(style.text_color),
                    ..container::Style::default()
                }
            });

        let screen = container(pill)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(MARGIN)
            .align_x(alignment::Horizontal::Center)
            .align_y(match toast.position {
                Position::Top => alignment::Vertical::Top,
                Position::Bottom => alignment::Vertical::Bottom,
            });

        Element::new(Timer {
            content: screen.into(),
            duration: toast.duration,
            on_timeout: toast.on_timeout,
            key,
        })
    }
}

/// A hash of a text (FNV-1a), to tell a new toast from the same one.
fn key(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Wraps the screen the toast is in: counts the time, and keeps the
/// touches over the toast itself from reaching what is behind it.
struct Timer<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    duration: Duration,
    on_timeout: Option<Message>,
    key: u64,
}

/// The state of a [`Timer`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The time of the first frame of the toast.
    start: Option<Instant>,
    /// The text it counted the time of.
    key: u64,
    /// Whether the time is over and `on_timeout` was sent.
    done: bool,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Timer<'_, Message, Theme, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            key: self.key,
            ..State::default()
        })
    }

    fn children(&self) -> Vec<Tree> {
        alloc::vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(core::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            limits,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<State>();

        // Another text is another toast: its time starts over.
        if state.key != self.key {
            *state = State {
                key: self.key,
                ..State::default()
            };
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            if state.done {
                return;
            }

            let start = *state.start.get_or_insert(*now);

            match start.checked_add(self.duration) {
                Some(end) if *now < end => shell.request_redraw_at(end),
                _ => {
                    state.done = true;

                    if let Some(message) = &self.on_timeout {
                        shell.publish(message.clone());
                    }
                }
            }

            return;
        }

        // The toast is the first child of the first child of the screen.
        let Some(toast) = layout.children().next() else {
            return;
        };

        let over = match pointer(event, cursor) {
            Some(Pointer::Pressed(point) | Pointer::Moved(point)) => {
                toast.bounds().contains(point)
            }
            Some(Pointer::Released(point)) => {
                point.is_some_and(|p| toast.bounds().contains(p))
            }
            None => false,
        };

        if !over {
            return;
        }

        if let (Some(Pointer::Pressed(_)), Some(message), false) =
            (pointer(event, cursor), &self.on_timeout, state.done)
        {
            state.done = true;
            shell.publish(message.clone());
        }

        shell.capture_event();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        match self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        ) {
            mouse::Interaction::None
                if self.on_timeout.is_some()
                    && layout.children().next().is_some_and(|toast| {
                        cursor.is_over(toast.bounds())
                    }) =>
            {
                mouse::Interaction::Pointer
            }
            interaction => interaction,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// The appearance of a [`Toast`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the toast.
    pub background: Background,
    /// The border of the toast.
    pub border: Border,
    /// The color of its text.
    pub text_color: Color,
}

/// The theme catalog of a [`Toast`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Toast`].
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

/// The default style of a [`Toast`], from the theme's palette: a rounded
/// pill, darker or lighter than the screen.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: palette.background.strong.color.into(),
        border: Border {
            radius: 8.0.into(),
            ..Border::default()
        },
        text_color: palette.background.strong.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb888;
    use iced_core::clipboard;
    use iced_core::touch::{self, Finger};
    use iced_runtime::user_interface::{Cache, UserInterface};

    type R = crate::Renderer<Rgb888>;

    fn frame(ms: u64) -> Event {
        Event::Window(window::Event::RedrawRequested(Instant::from_millis(ms)))
    }

    fn press(x: f32, y: f32) -> Event {
        Event::Touch(touch::Event::FingerPressed {
            id: Finger(0),
            position: iced_core::Point::new(x, y),
        })
    }

    /// Plays `events` on a toast of 2 seconds over a screen of 200 × 200.
    fn play(on_timeout: bool, events: &[Event]) -> usize {
        let mut renderer = R::new();
        let toast = toast::<u8, iced_widget::Theme>("Saved")
            .duration(Duration::from_secs(2));
        let toast = if on_timeout {
            toast.on_timeout(1)
        } else {
            toast
        };
        let element: Element<'_, u8, iced_widget::Theme, R> = toast.into();
        let mut ui = UserInterface::build(
            element,
            Size::new(200.0, 200.0),
            Cache::default(),
            &mut renderer,
        );
        let mut messages = Vec::new();

        for event in events {
            let _ = ui.update(
                core::slice::from_ref(event),
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
        }

        messages.len()
    }

    #[test]
    fn the_time_is_counted_from_the_first_frame() {
        // Shown at 5 s: due at 7 s.
        assert_eq!(play(true, &[frame(5000), frame(6900)]), 0);
        assert_eq!(play(true, &[frame(5000), frame(7000)]), 1);
        assert_eq!(play(true, &[frame(5000), frame(9000)]), 1);
    }

    #[test]
    fn it_times_out_once() {
        assert_eq!(
            play(true, &[frame(0), frame(2000), frame(2100), frame(9000)]),
            1
        );
    }

    #[test]
    fn without_a_message_it_stays() {
        assert_eq!(play(false, &[frame(0), frame(9000)]), 0);
    }

    #[test]
    fn a_tap_on_the_toast_dismisses_it() {
        // At the bottom, in the middle, above the margin of 12.
        assert_eq!(play(true, &[frame(0), press(100.0, 170.0)]), 1);
        // And only once, with the time over as well.
        assert_eq!(
            play(true, &[frame(0), press(100.0, 170.0), frame(9000)]),
            1
        );
        // The top, and the sides, are the screen behind.
        assert_eq!(play(true, &[frame(0), press(100.0, 20.0)]), 0);
        assert_eq!(play(true, &[frame(0), press(5.0, 170.0)]), 0);
    }

    #[test]
    fn texts_have_their_own_keys() {
        assert_eq!(key("Saved"), key("Saved"));
        assert_ne!(key("Saved"), key("Deleted"));
        assert_ne!(key(""), key("a"));
    }
}
