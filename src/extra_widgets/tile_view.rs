//! A tile view: pages side by side, one on screen at a time, swiped with a
//! finger, like LVGL's tile view. Dots at the bottom show the current page.
//!
//! The application keeps the current page: swiping past a quarter of the
//! width sends the message of [`tile_view`]'s `on_change` with the next or previous
//! page, and the pages settle into place.
//!
//! A horizontal drag only swipes when the page does not use it: dragging an
//! [`arc`](mod@super::arc) or a [`roller`](mod@super::roller) moves them,
//! not the pages. A swipe that starts on a button cancels the button.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, text};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Page(usize) }
//! # struct App { page: usize }
//! # impl App {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::tile_view;
//!
//! tile_view(self.page, Message::Page)
//!     .push(text("Home"))
//!     .push(text("Settings"))
//! #   .into()
//! # }
//! # }
//! ```
use super::shape::Path;
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::vec::Vec;
use iced_core::layout::{Limits, Node};
use iced_core::time::{Duration, Instant};
use iced_core::widget::Operation;
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Clipboard, Color, Element, Event, Layout, Length, Point, Rectangle, Shell,
    Size, Vector, Widget, mouse, overlay, renderer, touch, window,
};

/// How far (in logical pixels) a finger moves before a drag becomes a
/// swipe.
const SLOP: f32 = 8.0;
/// How long the pages take to settle.
const SETTLE: Duration = Duration::from_millis(200);
/// The radius of the dots.
const DOT: f32 = 3.0;
/// The distance between the centers of the dots.
const DOT_SPACING: f32 = 10.0;

/// Creates an empty [`TileView`] showing the page `current`; `on_change`
/// is called with the page swiped to. Add pages with
/// [`push`](TileView::push).
pub fn tile_view<'a, Message, Theme, Renderer>(
    current: usize,
    on_change: impl Fn(usize) -> Message + 'a,
) -> TileView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    TileView::new(current, on_change)
}

/// Pages swiped with a finger. See the [module documentation](self).
pub struct TileView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    tiles: Vec<Element<'a, Message, Theme, Renderer>>,
    current: usize,
    on_change: Box<dyn Fn(usize) -> Message + 'a>,
    indicator: bool,
    swipe: bool,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme, Renderer> TileView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// Creates an empty [`TileView`] showing the page `current`, filling
    /// the space it is given.
    pub fn new(
        current: usize,
        on_change: impl Fn(usize) -> Message + 'a,
    ) -> Self {
        Self {
            tiles: Vec::new(),
            current,
            on_change: Box::new(on_change),
            indicator: true,
            swipe: true,
            width: Length::Fill,
            height: Length::Fill,
            class: Theme::default(),
        }
    }

    /// Adds a page, after the others.
    pub fn push(
        mut self,
        tile: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        self.tiles.push(tile.into());
        self
    }

    /// Adds pages, after the others.
    pub fn extend(
        mut self,
        tiles: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        self.tiles.extend(tiles);
        self
    }

    /// Sets whether the dots at the bottom are shown (they are by default).
    pub fn indicator(mut self, indicator: bool) -> Self {
        self.indicator = indicator;
        self
    }

    /// Sets whether a finger swipes the pages (it does by default). Without
    /// it, the pages only change when the application changes the current
    /// one, as in a [`tab_view`](mod@super::tab_view).
    pub fn swipe(mut self, swipe: bool) -> Self {
        self.swipe = swipe;
        self
    }

    /// Sets the width of the tile view.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the tile view.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the style of the tile view.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the tile view.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// The current page, within the pages.
    fn current(&self) -> usize {
        self.current.min(self.tiles.len().saturating_sub(1))
    }

    /// The horizontal position of the pages, from the left of the first:
    /// following the finger, settling, or resting on the current page.
    fn scroll(&self, state: &State, width: f32) -> f32 {
        let rest = self.current() as f32 * width;

        match (state.swipe, state.settle) {
            (Some(swipe), _) => swipe.page as f32 * width - swipe.dx,
            (None, Some(settle)) => {
                settle.from + (rest - settle.from) * ease(settle.progress)
            }
            (None, None) => rest,
        }
    }
}

/// Eases out: fast at first, slowing down at the end.
fn ease(progress: f32) -> f32 {
    let rest = 1.0 - progress.clamp(0.0, 1.0);

    1.0 - rest * rest * rest
}

/// The page to settle on after swiping `dx` from `page`.
fn target(page: usize, count: usize, dx: f32, width: f32) -> usize {
    if dx < -width / 4.0 && page + 1 < count {
        page + 1
    } else if dx > width / 4.0 && page > 0 {
        page - 1
    } else {
        page
    }
}

/// A finger that went down on the tile view.
#[derive(Debug, Clone, Copy)]
struct Press {
    origin: Point,
}

/// A swipe in progress.
#[derive(Debug, Clone, Copy)]
struct Swipe {
    /// The page it started on.
    page: usize,
    origin: f32,
    /// How far the finger moved, with resistance past the first and last
    /// pages.
    dx: f32,
}

/// The pages moving into place.
#[derive(Debug, Clone, Copy)]
struct Settle {
    /// The scroll position it starts from.
    from: f32,
    start: Option<Instant>,
    progress: f32,
}

/// The state of a [`TileView`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    press: Option<Press>,
    swipe: Option<Swipe>,
    settle: Option<Settle>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for TileView<'_, Message, Theme, Renderer>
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

    fn children(&self) -> Vec<Tree> {
        self.tiles.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.tiles);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let size = limits.resolve(self.width, self.height, Size::ZERO);
        let tiles = self
            .tiles
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(tile, tree)| {
                tile.as_widget_mut().layout(
                    tree,
                    renderer,
                    &Limits::new(Size::ZERO, size),
                )
            })
            .collect();

        Node::with_children(size, tiles)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((tile, tree), layout) in self
            .tiles
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            tile.as_widget_mut()
                .operate(tree, layout, renderer, operation);
        }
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
        if self.tiles.is_empty() {
            return;
        }

        let bounds = layout.bounds();
        let width = bounds.width.max(1.0);
        let count = self.tiles.len();
        let current = self.current();
        let state = *tree.state.downcast_ref::<State>();

        let mut forward =
            |tiles: &mut Vec<Element<'_, _, _, _>>,
             tree: &mut Tree,
             event: &Event,
             cursor: mouse::Cursor,
             shell: &mut Shell<'_, Message>| {
                let layout = layout.children().nth(current).expect("a layout");

                tiles[current].as_widget_mut().update(
                    &mut tree.children[current],
                    event,
                    layout,
                    cursor,
                    renderer,
                    clipboard,
                    shell,
                    viewport,
                );
            };

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<State>();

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

            forward(&mut self.tiles, tree, event, cursor, shell);
            return;
        }

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) if bounds.contains(point) => {
                let state = tree.state.downcast_mut::<State>();

                if self.swipe {
                    state.press = Some(Press { origin: point });
                }

                state.settle = None;
            }
            Some(Pointer::Moved(point)) if state.swipe.is_some() => {
                let Some(mut swipe) = state.swipe else {
                    return;
                };

                let mut dx = point.x - swipe.origin;

                // Resistance past the first and the last page.
                if (swipe.page == 0 && dx > 0.0)
                    || (swipe.page + 1 == count && dx < 0.0)
                {
                    dx /= 3.0;
                }

                swipe.dx = dx;
                tree.state.downcast_mut::<State>().swipe = Some(swipe);
                shell.request_redraw();
                shell.capture_event();
                return;
            }
            Some(Pointer::Released(_)) if state.swipe.is_some() => {
                let Some(swipe) = state.swipe else {
                    return;
                };

                let page = target(swipe.page, count, swipe.dx, width);
                let state = tree.state.downcast_mut::<State>();

                state.swipe = None;
                state.press = None;
                state.settle = Some(Settle {
                    from: swipe.page as f32 * width - swipe.dx,
                    start: None,
                    progress: 0.0,
                });

                if page != current {
                    shell.publish((self.on_change)(page));
                }

                shell.request_redraw();
                shell.capture_event();
                return;
            }
            _ => {}
        }

        forward(&mut self.tiles, tree, event, cursor, shell);

        let Some(Pointer::Moved(point)) = pointer(event, cursor) else {
            if matches!(pointer(event, cursor), Some(Pointer::Released(_))) {
                tree.state.downcast_mut::<State>().press = None;
            }

            return;
        };

        let Some(press) = tree.state.downcast_ref::<State>().press else {
            return;
        };

        // The page used the drag (an arc, a roller, a scrollable...).
        if shell.is_event_captured() {
            tree.state.downcast_mut::<State>().press = None;
            return;
        }

        let (dx, dy) = (point.x - press.origin.x, point.y - press.origin.y);

        if dx.abs() <= SLOP || dx.abs() <= dy.abs() {
            return;
        }

        // A swipe: the page must forget the press, so that a button under
        // the finger is not pressed when it lifts.
        let cancel = match event {
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                Event::Touch(touch::Event::FingerLost {
                    id: *id,
                    position: *position,
                })
            }
            _ => {
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            }
        };

        forward(
            &mut self.tiles,
            tree,
            &cancel,
            mouse::Cursor::Unavailable,
            shell,
        );

        let state = tree.state.downcast_mut::<State>();
        state.press = None;
        state.swipe = Some(Swipe {
            page: current,
            origin: press.origin.x,
            dx: 0.0,
        });

        shell.request_redraw();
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
        let state = tree.state.downcast_ref::<State>();

        if state.swipe.is_some() {
            return mouse::Interaction::Grabbing;
        }

        let current = self.current();

        match (self.tiles.get(current), layout.children().nth(current)) {
            (Some(tile), Some(layout)) => tile.as_widget().mouse_interaction(
                &tree.children[current],
                layout,
                cursor,
                viewport,
                renderer,
            ),
            _ => mouse::Interaction::None,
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
        let bounds = layout.bounds();
        let width = bounds.width.max(1.0);
        let state = tree.state.downcast_ref::<State>();
        let scroll = self.scroll(state, width);

        renderer.with_layer(bounds, |renderer| {
            for (i, ((tile, tree), layout)) in self
                .tiles
                .iter()
                .zip(&tree.children)
                .zip(layout.children())
                .enumerate()
            {
                let offset = i as f32 * width - scroll;

                if offset.abs() >= width {
                    continue;
                }

                let cursor = if offset == 0.0 {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                };

                renderer.with_translation(
                    Vector::new(offset, 0.0),
                    |renderer| {
                        tile.as_widget().draw(
                            tree, renderer, theme, style, layout, cursor,
                            viewport,
                        );
                    },
                );
            }
        });

        if !self.indicator || self.tiles.len() < 2 {
            return;
        }

        let style = theme.style(&self.class);
        let shown = libm::roundf(scroll / width).max(0.0) as usize;
        let count = self.tiles.len() as f32;
        let left = bounds.center_x() - (count - 1.0) * DOT_SPACING / 2.0;
        let y = bounds.y + bounds.height - style.indicator_margin;

        for i in 0..self.tiles.len() {
            let center = Point::new(left + i as f32 * DOT_SPACING, y);

            renderer.fill_path(
                &Path::circle(center, DOT),
                if i == shown {
                    style.active_dot
                } else {
                    style.dot
                },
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
        let current = self.current();
        let layout = layout.children().nth(current)?;

        self.tiles.get_mut(current)?.as_widget_mut().overlay(
            tree.children.get_mut(current)?,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<TileView<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: super::Renderer + 'a,
{
    fn from(tile_view: TileView<'a, Message, Theme, Renderer>) -> Self {
        Element::new(tile_view)
    }
}

/// The appearance of a [`TileView`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color of the dots of the other pages.
    pub dot: Color,
    /// The color of the dot of the page shown.
    pub active_dot: Color,
    /// The distance from the bottom to the center of the dots.
    pub indicator_margin: f32,
}

/// The theme catalog of a [`TileView`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`TileView`].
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

/// The default style of a [`TileView`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        dot: palette.background.strong.color,
        active_dot: palette.primary.base.color,
        indicator_margin: 8.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swipes_past_a_quarter_turn_the_page() {
        assert_eq!(target(1, 3, -70.0, 240.0), 2);
        assert_eq!(target(1, 3, -50.0, 240.0), 1);
        assert_eq!(target(1, 3, 70.0, 240.0), 0);
        // No page before the first or after the last.
        assert_eq!(target(0, 3, 200.0, 240.0), 0);
        assert_eq!(target(2, 3, -200.0, 240.0), 2);
    }

    #[test]
    fn swipes_turn_pages_and_cancel_buttons() {
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::touch::Finger;
        use iced_core::{clipboard, window::RedrawRequest};
        use iced_runtime::user_interface::{Cache, State as Ui, UserInterface};
        use iced_widget::{button, text};

        #[derive(Debug, Clone, PartialEq)]
        enum Message {
            Page(usize),
            Pressed,
        }

        let mut renderer = crate::Renderer::<Rgb888>::new();
        let element: Element<'_, Message, iced_widget::Theme, _> =
            tile_view(0, Message::Page)
                .push(
                    button(text("Press"))
                        .on_press(Message::Pressed)
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .push(text("Two"))
                .into();
        let mut ui = UserInterface::build(
            element,
            Size::new(240.0, 100.0),
            Cache::default(),
            &mut renderer,
        );

        let mut messages = Vec::new();
        let mut send = |events: &[Event]| {
            // Like the runtime, the cursor follows the finger.
            let cursor = events
                .iter()
                .rev()
                .find_map(|event| match event {
                    Event::Touch(
                        touch::Event::FingerPressed { position, .. }
                        | touch::Event::FingerMoved { position, .. }
                        | touch::Event::FingerLifted { position, .. },
                    ) => Some(mouse::Cursor::Available(*position)),
                    _ => None,
                })
                .unwrap_or(mouse::Cursor::Unavailable);

            match ui
                .update(
                    events,
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                )
                .0
            {
                Ui::Updated { redraw_request, .. } => redraw_request,
                Ui::Outdated => RedrawRequest::Wait,
            }
        };
        let finger = |x: f32| (Finger(0), Point::new(x, 50.0));
        let press = |x| {
            let (id, position) = finger(x);
            Event::Touch(touch::Event::FingerPressed { id, position })
        };
        let moved = |x| {
            let (id, position) = finger(x);
            Event::Touch(touch::Event::FingerMoved { id, position })
        };
        let lift = |x| {
            let (id, position) = finger(x);
            Event::Touch(touch::Event::FingerLifted { id, position })
        };
        let frame = |ms| {
            Event::Window(window::Event::RedrawRequested(
                Instant::ZERO + Duration::from_millis(ms),
            ))
        };

        // A tap presses the button.
        let _ = send(&[press(120.0), lift(120.0)]);
        // A swipe to the left turns the page, without pressing it.
        let _ = send(&[press(200.0), moved(150.0), moved(100.0), lift(100.0)]);

        assert_eq!(send(&[frame(0)]), RedrawRequest::NextFrame);
        assert_eq!(send(&[frame(300)]), RedrawRequest::Wait, "settled");
        assert_eq!(messages, [Message::Pressed, Message::Page(1)]);
    }
}
