//! An on-screen keyboard for touch screens, round or rectangular.
//!
//! [`Keyboard`] wraps the content of a screen. When it is
//! [visible](Keyboard::visible) it takes the bottom of the screen, lays the
//! content out above it and turns taps on its keys into keyboard events
//! that it gives to the content, so the focused
//! [`text_input`](fn@iced_widget::text_input) types, deletes and submits as
//! with a physical keyboard (ADR 0018).
//!
//! The application decides when the keyboard is visible. Usually it shows
//! it while a text input is focused, with
//! [`on_focus_change`](Keyboard::on_focus_change):
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, column, text_input};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { NameChanged(String), Keyboard(bool) }
//! # struct Form { name: String, keyboard: bool }
//! use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};
//!
//! # impl Form {
//! fn view(&self) -> Element<'_, Message, Theme, R> {
//!     let form = column![
//!         text_input("Name", &self.name).on_input(Message::NameChanged),
//!     ];
//!
//!     keyboard(form)
//!         .shape(Shape::Round)
//!         .visible(self.keyboard)
//!         .on_focus_change(Message::Keyboard) // update: self.keyboard = focused
//!         .into()
//! }
//! # }
//! ```
//!
//! The keyboard has three pages: letters (with shift: tap once for one
//! capital, twice for caps lock), digits and symbols, and accented letters.
//! The hide key sends `Escape`, which unfocuses the text input.
//!
//! While the keyboard is shown, a finger dragged over the content scrolls
//! the [`scrollable`](fn@iced_widget::scrollable) under it, and the focused
//! input keeps the focus: put content that may not fit above the keyboard
//! in a scrollable. Touches on the content are delivered when the finger
//! lifts without moving (ADR 0019). A sideways drag that no horizontal
//! scrollable takes is left to the parent, so a
//! [`tile_view`](super::tile_view) around the keyboard still swipes
//! (ADR 0035).
mod layout;
mod pages;

pub use pages::{Page, Shift};

use layout::{Frame, Placed};
use pages::Action;

use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use iced_core::keyboard::key::{self, Key as KeyCode};
use iced_core::keyboard::{Location, Modifiers};
use iced_core::layout::{Limits, Node};
use iced_core::text::{LineHeight, Shaping, Wrapping};
use iced_core::widget::operation::{Focusable, Scrollable};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::{Id, Operation};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Vector, Widget, alignment, mouse,
    overlay, renderer, text, touch, window,
};

/// The characters of the keyboard icons, for the
/// [`ICON_FONT`](crate::ICON_FONT). Applications may use them too.
pub mod icon {
    /// A key cap with an ×: delete the previous character.
    pub const BACKSPACE: char = crate::text::icon::BACKSPACE;
    /// An arrow pointing up: shift.
    pub const SHIFT: char = crate::text::icon::SHIFT;
    /// An arrow pointing up over a bar: caps lock.
    pub const SHIFT_LOCK: char = crate::text::icon::SHIFT_LOCK;
    /// A return arrow: enter.
    pub const ENTER: char = crate::text::icon::ENTER;
    /// A triangle pointing down: hide the keyboard.
    pub const HIDE: char = crate::text::icon::ARROW_DOWN;
}

/// The shape of the screen the keyboard is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// A rectangular screen: rows span the whole width.
    #[default]
    Rectangle,
    /// A round screen, inscribed in the bounds of the [`Keyboard`]: each row
    /// is as wide as the circle allows, and the narrow bottom of the circle
    /// is left empty.
    Round,
}

/// Wraps `content` with an on-screen [`Keyboard`].
pub fn keyboard<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
) -> Keyboard<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    Keyboard::new(content)
}

/// An on-screen keyboard at the bottom of its content.
///
/// It fills the space it is given, which should be the whole screen. See
/// the [module documentation](self).
pub struct Keyboard<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    content: Element<'a, Message, Theme, Renderer>,
    visible: bool,
    shape: Shape,
    drag_to_scroll: bool,
    on_focus_change: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme, Renderer> Keyboard<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// Creates a hidden [`Keyboard`] wrapping `content`.
    pub fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        Self {
            content: content.into(),
            visible: false,
            shape: Shape::default(),
            drag_to_scroll: false,
            on_focus_change: None,
            class: Theme::default(),
        }
    }

    /// Sets whether the keyboard is shown.
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Sets whether a finger dragged over the content scrolls it even while
    /// the keyboard is hidden.
    ///
    /// While the keyboard is shown this is always the case (see the
    /// [module documentation](self)). Turned on, it also applies with the
    /// keyboard hidden, so a drag that starts on a button scrolls a list of
    /// buttons, which a `scrollable` alone does not do. Widgets in the
    /// content then only see taps: sliders and canvas drags stop working.
    /// Sideways drags that no horizontal scrollable takes are not claimed,
    /// so a parent such as a tile view can swipe.
    /// Off by default.
    pub fn drag_to_scroll(mut self, drag_to_scroll: bool) -> Self {
        self.drag_to_scroll = drag_to_scroll;
        self
    }

    /// Sets the [`Shape`] of the screen.
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the message produced when a widget of the content gains or
    /// loses focus, with whether one is focused.
    ///
    /// While the keyboard is hidden, tapping an already focused widget
    /// also produces `on_focus_change(true)`, so the keyboard can be shown
    /// again after the application hid it.
    pub fn on_focus_change(mut self, f: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_focus_change = Some(Box::new(f));
        self
    }

    /// Sets the style of the [`Keyboard`].
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the [`Keyboard`].
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

/// The state of a [`Keyboard`].
#[derive(Debug, Default)]
struct State {
    page: Page,
    shift: Shift,
    /// Whether a touch or click started on the keyboard and has not ended.
    tracking: bool,
    /// The key under the finger, if the touch started on it.
    pressed: Option<usize>,
    /// Whether a widget of the content was focused after the last event.
    focused: bool,
    /// A finger on the content while the keyboard is shown (or always,
    /// with `drag_to_scroll`).
    content_touch: Option<ContentTouch>,
}

/// A finger on the content while the keyboard is shown (or always, with
/// [`Keyboard::drag_to_scroll`]): a tap or a drag.
///
/// `text_input` unfocuses on any press outside it, so a press is held back
/// until the finger either lifts (a tap: the press and lift are delivered
/// then) or moves (a drag: it scrolls the content with wheel events, which
/// leave the focus alone).
#[derive(Debug, Clone, Copy)]
enum ContentTouch {
    /// Not moved yet.
    Pending { id: touch::Finger, start: Point },
    /// Scrolling the scrollable under `anchor`; the finger was at `last`.
    Dragging { anchor: Point, last: Point },
}

/// How far a finger must move on the content, in pixels, to scroll instead
/// of tap.
const DRAG_THRESHOLD: f32 = 6.0;

/// Finds out whether any widget is focused.
struct AnyFocused(bool);

impl Operation for AnyFocused {
    fn focusable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        self.0 |= state.is_focused();
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
}

impl<Message, Theme, Renderer> Keyboard<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    fn frame(&self, layout: Layout<'_>) -> Frame {
        Frame::new(self.shape, layout.bounds())
    }

    /// Gives an event to the content.
    #[allow(clippy::too_many_arguments)]
    fn forward(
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
            content_layout(layout),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    /// The horizontal scroll of the content's scrollables, added up.
    fn scrolled_x(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> f32 {
        struct Offsets(f32);

        impl Operation for Offsets {
            fn scrollable(
                &mut self,
                _id: Option<&Id>,
                _bounds: Rectangle,
                _content_bounds: Rectangle,
                translation: Vector,
                _state: &mut dyn Scrollable,
            ) {
                self.0 += translation.x;
            }

            fn traverse(
                &mut self,
                operate: &mut dyn FnMut(&mut dyn Operation),
            ) {
                operate(self);
            }
        }

        let mut offsets = Offsets(0.0);

        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            content_layout(layout),
            renderer,
            &mut offsets,
        );

        offsets.0
    }

    /// Gives the content a sequence of synthesized events, each in a fresh
    /// [`Shell`]: a widget capturing one (e.g. a button capturing a press)
    /// must still see the next (the release).
    #[allow(clippy::too_many_arguments)]
    fn forward_all(
        &mut self,
        tree: &mut Tree,
        events: impl IntoIterator<Item = (Event, mouse::Cursor)>,
        layout: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for (event, cursor) in events {
            let mut messages = Vec::new();
            let mut fresh = Shell::new(&mut messages);

            self.forward(
                tree, &event, layout, cursor, renderer, clipboard, &mut fresh,
                viewport,
            );

            shell.merge(fresh, core::convert::identity);
        }
    }

    /// Publishes `on_focus_change` if the focus of the content changed,
    /// or if `tapped` and a widget is focused while the keyboard is hidden.
    fn check_focus(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        tapped: bool,
    ) {
        let Some(on_focus_change) = &self.on_focus_change else {
            return;
        };

        let mut operation = AnyFocused(false);
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            content_layout(layout),
            renderer,
            &mut operation,
        );

        let focused = operation.0;
        let state = tree.state.downcast_mut::<State>();

        if focused != state.focused || (tapped && focused && !self.visible) {
            shell.publish(on_focus_change(focused));
        }

        state.focused = focused;
    }

    /// Acts on a tapped key: page and shift keys change the keyboard, the
    /// others are sent to the content as a key press and release.
    #[allow(clippy::too_many_arguments)]
    fn tap(
        &mut self,
        action: Action,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();

        let (key, text) = match action {
            Action::Shift => {
                state.shift = state.shift.next();
                return;
            }
            Action::Page(page) => {
                state.page = page;
                state.shift = Shift::Off;
                return;
            }
            Action::Char(c) => {
                let c = pages::shifted(c, state.shift);

                if state.shift == Shift::Once {
                    state.shift = Shift::Off;
                }

                let mut buffer = [0; 4];
                let text: &str = c.encode_utf8(&mut buffer);

                (KeyCode::Character(text.into()), Some(text.into()))
            }
            Action::Space => {
                (KeyCode::Named(key::Named::Space), Some(" ".into()))
            }
            Action::Backspace => (KeyCode::Named(key::Named::Backspace), None),
            Action::Enter => (KeyCode::Named(key::Named::Enter), None),
            Action::Hide => (KeyCode::Named(key::Named::Escape), None),
        };

        let physical_key =
            key::Physical::Unidentified(key::NativeCode::Unidentified);

        let pressed = Event::Keyboard(iced_core::keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key,
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text,
            repeat: false,
        });
        let released =
            Event::Keyboard(iced_core::keyboard::Event::KeyReleased {
                key: key.clone(),
                modified_key: key,
                physical_key,
                location: Location::Standard,
                modifiers: Modifiers::empty(),
            });

        self.forward_all(
            tree,
            [
                (pressed, mouse::Cursor::Unavailable),
                (released, mouse::Cursor::Unavailable),
            ],
            layout,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        self.check_focus(tree, layout, renderer, shell, false);
    }
}

impl<Message, Theme, Renderer> Keyboard<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    /// Handles a touch on the content as a tap or a drag (see
    /// [`ContentTouch`]). Returns whether the event was handled.
    #[allow(clippy::too_many_arguments)]
    fn touch_content(
        &mut self,
        event: touch::Event,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> bool {
        let state = tree.state.downcast_mut::<State>();

        match (event, state.content_touch) {
            (touch::Event::FingerPressed { id, position }, _) => {
                state.content_touch = Some(ContentTouch::Pending {
                    id,
                    start: position,
                });
            }
            (
                touch::Event::FingerMoved { position, .. },
                Some(ContentTouch::Pending { start, .. }),
            ) => {
                if start.distance(position) < DRAG_THRESHOLD {
                    // Not a drag yet: held back, and not claimed, so a
                    // parent may still take the finger.
                    return true;
                }

                let (dx, dy) = (position.x - start.x, position.y - start.y);

                if dx.abs() > dy.abs() {
                    // A sideways drag: only a horizontal scrollable takes
                    // it, found out by offering it the scroll.
                    let probe = Event::Mouse(mouse::Event::WheelScrolled {
                        delta: mouse::ScrollDelta::Pixels { x: dx, y: 0.0 },
                    });
                    let before = self.scrolled_x(tree, layout, renderer);
                    let mut messages = Vec::new();
                    let mut fresh = Shell::new(&mut messages);

                    self.forward(
                        tree,
                        &probe,
                        layout,
                        mouse::Cursor::Available(start),
                        renderer,
                        clipboard,
                        &mut fresh,
                        viewport,
                    );

                    // Captured is not enough (a scrollable captures its
                    // first scroll even when it does not move): it must
                    // have moved sideways. If not, the probe leaves no
                    // trace, capture included.
                    let taken =
                        self.scrolled_x(tree, layout, renderer) != before;

                    if taken {
                        shell.merge(fresh, core::convert::identity);
                    }

                    let state = tree.state.downcast_mut::<State>();

                    if taken {
                        state.content_touch = Some(ContentTouch::Dragging {
                            anchor: start,
                            last: position,
                        });
                        shell.capture_event();
                    } else {
                        // Left to the parent (a tile view swiping).
                        state.content_touch = None;
                    }

                    return true;
                }

                state.content_touch = Some(ContentTouch::Dragging {
                    anchor: start,
                    last: start,
                });

                return self.touch_content(
                    event, tree, layout, renderer, clipboard, shell, viewport,
                );
            }
            (
                touch::Event::FingerMoved { position, .. },
                Some(ContentTouch::Dragging { anchor, last }),
            ) => {
                state.content_touch = Some(ContentTouch::Dragging {
                    anchor,
                    last: position,
                });

                let scroll = Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels {
                        x: position.x - last.x,
                        y: position.y - last.y,
                    },
                });

                self.forward(
                    tree,
                    &scroll,
                    layout,
                    mouse::Cursor::Available(anchor),
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            }
            (
                touch::Event::FingerLifted { position, .. },
                Some(ContentTouch::Pending { id, start }),
            ) => {
                state.content_touch = None;

                let events = [
                    (
                        touch::Event::FingerPressed {
                            id,
                            position: start,
                        },
                        start,
                    ),
                    (touch::Event::FingerLifted { id, position }, position),
                ];

                self.forward_all(
                    tree,
                    events.map(|(event, at)| {
                        (Event::Touch(event), mouse::Cursor::Available(at))
                    }),
                    layout,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );

                self.check_focus(tree, layout, renderer, shell, true);
            }
            (
                touch::Event::FingerLifted { .. }
                | touch::Event::FingerLost { .. },
                Some(_),
            ) => {
                state.content_touch = None;
            }
            _ => return false,
        }

        shell.capture_event();
        true
    }
}

/// Whether the focus may have changed since the last event, besides by a
/// tap: a key press, or a new frame (the application may have focused a
/// widget with an operation).
fn changes_focus(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(_) | Event::Window(window::Event::RedrawRequested(_))
    )
}

/// The layout of the content: the only child of the keyboard's layout.
fn content_layout(layout: Layout<'_>) -> Layout<'_> {
    layout.children().next().expect("the content layout")
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Keyboard<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(core::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);

        let keyboard = if self.visible {
            Frame::new(self.shape, Rectangle::with_size(size)).height()
        } else {
            0.0
        };

        let content = self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &Limits::new(
                Size::ZERO,
                Size::new(size.width, (size.height - keyboard).max(0.0)),
            ),
        );

        Node::with_children(size, vec![content])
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
            content_layout(layout),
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
        let pointer = pointer(event, cursor);

        if !self.visible {
            let state = tree.state.downcast_mut::<State>();
            state.tracking = false;
            state.pressed = None;

            if self.drag_to_scroll {
                if let Event::Touch(touch) = event
                    && self.touch_content(
                        *touch, tree, layout, renderer, clipboard, shell,
                        viewport,
                    )
                {
                    return;
                }
            } else {
                state.content_touch = None;
            }

            self.forward(
                tree, event, layout, cursor, renderer, clipboard, shell,
                viewport,
            );

            let tapped = matches!(pointer, Some(Pointer::Pressed(_)));

            if tapped || changes_focus(event) {
                self.check_focus(tree, layout, renderer, shell, tapped);
            }

            return;
        }

        let frame = self.frame(layout);
        let area = frame.area();
        let state = tree.state.downcast_mut::<State>();

        match pointer {
            Some(Pointer::Pressed(position)) if area.contains(position) => {
                let keys = frame.keys(state.page);

                state.tracking = true;
                state.pressed = layout::hit(&keys, position);

                if state.pressed.is_some() {
                    shell.request_redraw();
                }

                shell.capture_event();
                return;
            }
            Some(Pointer::Moved(position)) if state.tracking => {
                // Sliding off the pressed key cancels it.
                if let Some(index) = state.pressed {
                    let keys = frame.keys(state.page);

                    if !keys[index].cell.contains(position) {
                        state.pressed = None;
                        shell.request_redraw();
                    }
                }

                shell.capture_event();
                return;
            }
            Some(Pointer::Released(position)) if state.tracking => {
                state.tracking = false;

                let pressed = state.pressed.take();
                let keys = frame.keys(state.page);

                shell.capture_event();

                let Some(index) = pressed else {
                    return;
                };

                shell.request_redraw();

                if position.is_some_and(|p| keys[index].cell.contains(p)) {
                    let action = keys[index].key.action;

                    if matches!(action, Action::Page(_) | Action::Shift) {
                        shell.invalidate_layout();
                    }

                    self.tap(
                        action, tree, layout, renderer, clipboard, shell,
                        viewport,
                    );
                }

                return;
            }
            _ => {}
        }

        if let Event::Touch(touch) = event
            && self.touch_content(
                *touch, tree, layout, renderer, clipboard, shell, viewport,
            )
        {
            return;
        }

        // The content never sees the cursor over the keyboard.
        let content_cursor = match cursor.position() {
            Some(position) if area.contains(position) => {
                mouse::Cursor::Unavailable
            }
            _ => cursor,
        };

        self.forward(
            tree,
            event,
            layout,
            content_cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        if matches!(pointer, Some(Pointer::Pressed(_))) || changes_focus(event)
        {
            self.check_focus(tree, layout, renderer, shell, false);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if self.visible {
            let frame = self.frame(layout);

            if let Some(position) = cursor.position()
                && frame.area().contains(position)
            {
                let state = tree.state.downcast_ref::<State>();

                return if layout::hit(&frame.keys(state.page), position)
                    .is_some()
                {
                    mouse::Interaction::Pointer
                } else {
                    mouse::Interaction::None
                };
            }
        }

        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout(layout),
            cursor,
            viewport,
            renderer,
        )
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
            content_layout(layout),
            cursor,
            viewport,
        );

        if !self.visible {
            return;
        }

        let state = tree.state.downcast_ref::<State>();
        let frame = self.frame(layout);
        let area = frame.area();
        let appearance = theme.style(&self.class);
        let keys = frame.keys(state.page);
        let font_size = libm::roundf(keys[0].face.height * 0.6);

        renderer.fill_quad(
            renderer::Quad {
                bounds: area,
                ..renderer::Quad::default()
            },
            appearance.background,
        );

        for (i, placed) in keys.iter().enumerate() {
            draw_key(
                renderer,
                &appearance,
                placed,
                state,
                state.pressed == Some(i),
                font_size,
                viewport,
            );
        }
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
            content_layout(layout),
            renderer,
            viewport,
            translation,
        )
    }
}

/// Draws the face and label of a key.
fn draw_key<Renderer>(
    renderer: &mut Renderer,
    style: &Style,
    placed: &Placed,
    state: &State,
    pressed: bool,
    font_size: f32,
    viewport: &Rectangle,
) where
    Renderer: text::Renderer<Font = Font>,
{
    let action = placed.key.action;
    let active = match action {
        Action::Shift => state.shift.is_active(),
        _ => false,
    };

    let background = if pressed {
        style.key_pressed
    } else if active {
        style.key_active
    } else if matches!(action, Action::Char(_) | Action::Space) {
        style.key
    } else {
        style.special_key
    };

    renderer.fill_quad(
        renderer::Quad {
            bounds: placed.face,
            border: Border {
                radius: style.border_radius.into(),
                ..Border::default()
            },
            ..renderer::Quad::default()
        },
        background,
    );

    let icon_size = libm::roundf(font_size * 1.1);
    let (label, font, size): (String, Font, f32) = match action {
        Action::Char(c) => {
            let mut label = String::new();
            label.push(pages::shifted(c, state.shift));
            (label, Font::DEFAULT, font_size)
        }
        Action::Space => return,
        Action::Backspace => {
            (icon::BACKSPACE.into(), crate::ICON_FONT, icon_size)
        }
        Action::Enter => (icon::ENTER.into(), crate::ICON_FONT, icon_size),
        Action::Hide => (icon::HIDE.into(), crate::ICON_FONT, icon_size),
        Action::Shift => {
            let icon = if state.shift == Shift::Locked {
                icon::SHIFT_LOCK
            } else {
                icon::SHIFT
            };
            (icon.into(), crate::ICON_FONT, icon_size)
        }
        Action::Page(page) => {
            let label = match page {
                Page::Letters => "ABC",
                Page::Symbols => "123",
                Page::Accents => "áç",
            };
            (label.into(), Font::DEFAULT, libm::roundf(font_size * 0.8))
        }
    };

    let color = if active || pressed {
        style.active_text_color
    } else {
        style.text_color
    };

    renderer.fill_text(
        text::Text {
            content: label,
            bounds: placed.face.size(),
            size: Pixels(size),
            line_height: LineHeight::default(),
            font,
            align_x: text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            shaping: Shaping::Basic,
            wrapping: Wrapping::None,
        },
        placed.face.center(),
        color,
        *viewport,
    );
}

impl<'a, Message, Theme, Renderer> From<Keyboard<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(keyboard: Keyboard<'a, Message, Theme, Renderer>) -> Self {
        Element::new(keyboard)
    }
}

/// The appearance of a [`Keyboard`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background behind the keys.
    pub background: Background,
    /// The background of character keys and space.
    pub key: Background,
    /// The background of the other keys (shift, backspace, pages...).
    pub special_key: Background,
    /// The background of an active shift key.
    pub key_active: Background,
    /// The background of the key under the finger.
    pub key_pressed: Background,
    /// The color of key labels.
    pub text_color: Color,
    /// The color of the labels of active and pressed keys.
    pub active_text_color: Color,
    /// The corner radius of the keys.
    pub border_radius: f32,
}

/// The theme catalog of a [`Keyboard`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`Keyboard`].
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

/// The default style of a [`Keyboard`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: palette.background.weakest.color.into(),
        key: palette.background.strong.color.into(),
        special_key: palette.background.weak.color.into(),
        key_active: palette.primary.base.color.into(),
        key_pressed: palette.primary.strong.color.into(),
        text_color: palette.background.base.text,
        active_text_color: palette.primary.base.text,
        border_radius: 4.0,
    }
}

#[cfg(test)]
mod tests;
