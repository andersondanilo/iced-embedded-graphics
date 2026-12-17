//! A tab view: a bar of tabs with a page under each, like LVGL's tab view.
//! Tap a tab, or swipe the page, to change page.
//!
//! The application keeps the current tab: tapping another tab, or swiping
//! past a quarter of the page, sends the message of [`tab_view`]'s
//! `on_change` with its index. The pages are those of a
//! [`tile_view`](mod@super::tile_view), without the dots, so a drag on a page
//! that uses it (an [`arc`](mod@super::arc), a [`roller`](mod@super::roller)...)
//! moves that, not the pages. Turn the swiping off with
//! [`swipe`](TabView::swipe) to change page with the tabs only.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, center, text};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Tab(usize) }
//! # struct Home { tab: usize }
//! # impl Home {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::tab_view;
//!
//! tab_view(self.tab, Message::Tab)
//!     .push("Lights", center(text("Lights")))
//!     .push("Climate", center(text("Climate")))
//! #   .into()
//! # }
//! # }
//! ```
use super::tile_view::{self, tile_view};
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Clipboard, Color, Element, Event, Font, Layout, Length, Pixels,
    Point, Rectangle, Shell, Size, Widget, alignment, mouse, renderer,
};
use iced_widget::column;

/// The height of the line under the current tab.
const UNDERLINE: f32 = 2.0;

/// Creates an empty [`TabView`] showing the tab `current`; `on_change` is
/// called with the tab the user goes to. Add tabs with
/// [`push`](TabView::push).
pub fn tab_view<'a, Message, Theme, Renderer>(
    current: usize,
    on_change: impl Fn(usize) -> Message + 'a,
) -> TabView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    TabView::new(current, on_change)
}

/// Where the bar of tabs is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    /// Above the pages.
    #[default]
    Top,
    /// Under the pages.
    Bottom,
}

/// Tabs and their pages. See the [module documentation](self).
pub struct TabView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    tabs: Vec<(String, Element<'a, Message, Theme, Renderer>)>,
    current: usize,
    on_change: Rc<dyn Fn(usize) -> Message + 'a>,
    position: Position,
    bar_height: Option<f32>,
    text_size: Option<Pixels>,
    swipe: bool,
    width: Length,
    height: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme, Renderer> TabView<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// Creates an empty [`TabView`] showing the tab `current`, filling the
    /// space it is given, with the bar on top and swiping on.
    pub fn new(
        current: usize,
        on_change: impl Fn(usize) -> Message + 'a,
    ) -> Self {
        Self {
            tabs: Vec::new(),
            current,
            on_change: Rc::new(on_change),
            position: Position::default(),
            bar_height: None,
            text_size: None,
            swipe: true,
            width: Length::Fill,
            height: Length::Fill,
            class: Theme::default(),
        }
    }

    /// Adds a tab with the text on the bar and the page under it, after the
    /// others.
    pub fn push(
        mut self,
        label: impl Into<String>,
        page: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        self.tabs.push((label.into(), page.into()));
        self
    }

    /// Sets whether the bar is above or under the pages (above by default).
    pub fn bar(mut self, position: Position) -> Self {
        self.position = position;
        self
    }

    /// Sets the height of the bar (the text size plus 16 by default).
    pub fn bar_height(mut self, height: impl Into<Pixels>) -> Self {
        self.bar_height = Some(height.into().0.max(1.0));
        self
    }

    /// Sets the size of the text of the tabs.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets whether a finger swipes the pages (it does by default).
    pub fn swipe(mut self, swipe: bool) -> Self {
        self.swipe = swipe;
        self
    }

    /// Sets the width of the tab view.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the tab view.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the style of the tab view.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the tab view.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<'a, Message, Theme, Renderer> From<TabView<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + tile_view::Catalog + 'a,
    Renderer: super::Renderer + text::Renderer<Font = Font> + 'a,
{
    fn from(tab_view: TabView<'a, Message, Theme, Renderer>) -> Self {
        let (labels, pages): (Vec<String>, Vec<_>) =
            tab_view.tabs.into_iter().unzip();

        let bar = Element::new(TabBar {
            labels,
            current: tab_view.current,
            on_change: Rc::clone(&tab_view.on_change),
            height: tab_view.bar_height,
            text_size: tab_view.text_size,
            position: tab_view.position,
            class: tab_view.class,
        });

        let on_change = tab_view.on_change;
        let pages = Element::from(
            tile_view(tab_view.current, move |page| on_change(page))
                .indicator(false)
                .swipe(tab_view.swipe)
                .extend(pages),
        );

        let children = match tab_view.position {
            Position::Top => [bar, pages],
            Position::Bottom => [pages, bar],
        };

        column(children)
            .width(tab_view.width)
            .height(tab_view.height)
            .into()
    }
}

/// The tab under `x`, in a bar of `count` equal tabs at `bounds`.
fn tab_at(bounds: Rectangle, count: usize, x: f32) -> Option<usize> {
    if count == 0 || bounds.width <= 0.0 {
        return None;
    }

    let tab = ((x - bounds.x) / (bounds.width / count as f32)) as usize;

    Some(tab.min(count - 1))
}

/// The bar of tabs.
struct TabBar<'a, Message, Theme>
where
    Theme: Catalog,
{
    labels: Vec<String>,
    current: usize,
    on_change: Rc<dyn Fn(usize) -> Message + 'a>,
    height: Option<f32>,
    text_size: Option<Pixels>,
    position: Position,
    class: Theme::Class<'a>,
}

/// The state of a [`TabBar`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The tab under the finger.
    pressed: Option<usize>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for TabBar<'_, Message, Theme>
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

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let size = self.text_size.unwrap_or_else(|| renderer.default_size());
        let height = self.height.unwrap_or_else(|| libm::roundf(size.0 + 16.0));

        layout::atomic(limits, Length::Fill, Length::Fixed(height))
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
        let bounds = layout.bounds();
        let count = self.labels.len();
        let state = tree.state.downcast_mut::<State>();

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) if bounds.contains(point) => {
                state.pressed = tab_at(bounds, count, point.x);
                shell.request_redraw();
                shell.capture_event();
            }
            Some(Pointer::Moved(point)) => {
                // Sliding off the pressed tab cancels it.
                if let Some(tab) = state.pressed
                    && (!bounds.contains(point)
                        || tab_at(bounds, count, point.x) != Some(tab))
                {
                    state.pressed = None;
                    shell.request_redraw();
                }
            }
            Some(Pointer::Released(point)) => {
                if let Some(tab) = state.pressed.take() {
                    shell.request_redraw();
                    shell.capture_event();

                    if tab != self.current
                        && point.is_some_and(|p| {
                            bounds.contains(p)
                                && tab_at(bounds, count, p.x) == Some(tab)
                        })
                    {
                        shell.publish((self.on_change)(tab));
                    }
                }
            }
            _ => {}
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
        if cursor.is_over(layout.bounds()) {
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
        let pressed = tree.state.downcast_ref::<State>().pressed;
        let size = self.text_size.unwrap_or_else(|| renderer.default_size());
        let font = renderer.default_font();
        let count = self.labels.len();

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..renderer::Quad::default()
            },
            style.background,
        );

        if count == 0 {
            return;
        }

        let width = bounds.width / count as f32;

        for (i, label) in self.labels.iter().enumerate() {
            let tab = Rectangle::new(
                Point::new(bounds.x + i as f32 * width, bounds.y),
                Size::new(width, bounds.height),
            );
            let current = i == self.current;

            if pressed == Some(i) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: tab,
                        ..renderer::Quad::default()
                    },
                    style.pressed,
                );
            }

            if current {
                // The line is on the side of the pages.
                let y = match self.position {
                    Position::Top => tab.y + tab.height - UNDERLINE,
                    Position::Bottom => tab.y,
                };

                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle::new(
                            Point::new(tab.x, y),
                            Size::new(tab.width, UNDERLINE),
                        ),
                        ..renderer::Quad::default()
                    },
                    style.active_color,
                );
            }

            renderer.fill_text(
                text::Text {
                    content: label.clone(),
                    bounds: tab.size(),
                    size,
                    line_height: LineHeight::default(),
                    font,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                },
                tab.center(),
                if current {
                    style.active_color
                } else {
                    style.text_color
                },
                *viewport,
            );
        }
    }
}

/// The appearance of a [`TabView`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the bar.
    pub background: Background,
    /// The color of the names of the tabs.
    pub text_color: Color,
    /// The color of the name of the current tab and the line under it.
    pub active_color: Color,
    /// The background of the tab under the finger.
    pub pressed: Background,
}

/// The theme catalog of a [`TabView`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`TabView`].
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

/// The default style of a [`TabView`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        background: palette.background.weak.color.into(),
        text_color: palette.background.weak.text.scale_alpha(0.7),
        active_color: palette.primary.base.color,
        pressed: palette.background.strong.color.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_the_bar() {
        let bar = Rectangle::new(Point::new(10.0, 0.0), Size::new(150.0, 32.0));

        assert_eq!(tab_at(bar, 3, 10.0), Some(0));
        assert_eq!(tab_at(bar, 3, 59.0), Some(0));
        assert_eq!(tab_at(bar, 3, 61.0), Some(1));
        assert_eq!(tab_at(bar, 3, 159.9), Some(2));
        // At the very end, still in the last tab.
        assert_eq!(tab_at(bar, 3, 160.0), Some(2));
        assert_eq!(tab_at(bar, 0, 20.0), None);
    }

    mod touch {
        use super::*;
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::clipboard;
        use iced_core::touch::{self, Finger};
        use iced_runtime::user_interface::{Cache, UserInterface};
        use iced_widget::text;

        type R = crate::Renderer<Rgb888>;

        fn finger(
            x: f32,
            y: f32,
            what: fn(Finger, Point) -> touch::Event,
        ) -> Event {
            Event::Touch(what(Finger(0), Point::new(x, y)))
        }

        fn press(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerPressed {
                id,
                position,
            })
        }

        fn drag(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerMoved {
                id,
                position,
            })
        }

        fn lift(x: f32, y: f32) -> Event {
            finger(x, y, |id, position| touch::Event::FingerLifted {
                id,
                position,
            })
        }

        /// Plays `events` on a tab view of 150 × 100 with three tabs of 50
        /// and a bar of 32, with the second tab current.
        fn play(
            position: Position,
            swipe: bool,
            events: &[Event],
        ) -> Vec<usize> {
            let mut renderer = R::new();
            let element: Element<'_, usize, iced_widget::Theme, R> =
                tab_view(1, |tab| tab)
                    .push("One", text("1"))
                    .push("Two", text("2"))
                    .push("Three", text("3"))
                    .bar_height(32)
                    .bar(position)
                    .swipe(swipe)
                    .into();
            let mut ui = UserInterface::build(
                element,
                Size::new(150.0, 100.0),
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

            messages
        }

        #[test]
        fn a_tap_on_a_tab_goes_to_it() {
            let tap =
                |x, y| play(Position::Top, true, &[press(x, y), lift(x, y)]);

            assert_eq!(tap(20.0, 16.0), [0]);
            assert_eq!(tap(130.0, 16.0), [2]);
            // The current tab, and the page.
            assert!(tap(75.0, 16.0).is_empty());
            assert!(tap(130.0, 60.0).is_empty());
        }

        #[test]
        fn the_bar_can_be_under_the_pages() {
            let tap =
                |x, y| play(Position::Bottom, true, &[press(x, y), lift(x, y)]);

            assert_eq!(tap(20.0, 84.0), [0]);
            assert!(tap(20.0, 16.0).is_empty(), "that is the page now");
        }

        #[test]
        fn sliding_off_a_tab_cancels_the_tap() {
            let slid =
                [press(20.0, 16.0), drag(130.0, 16.0), lift(130.0, 16.0)];

            assert!(play(Position::Top, true, &slid).is_empty());
        }

        #[test]
        fn a_swipe_on_the_page_changes_page_unless_it_is_off() {
            let swipe = [
                press(120.0, 60.0),
                drag(80.0, 60.0),
                drag(40.0, 60.0),
                lift(10.0, 60.0),
            ];

            // Left from the second tab: the third.
            assert_eq!(play(Position::Top, true, &swipe), [2]);
            assert!(play(Position::Top, false, &swipe).is_empty());
        }
    }
}
