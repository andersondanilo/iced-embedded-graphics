//! A roller: a scroll wheel of options with the selected one in the
//! middle, like LVGL's roller.
//!
//! Drag it up or down with a finger and lift it to select the option in the
//! middle, tap an option above or below to select it, or use the mouse
//! wheel. It does not wrap around.
//!
//! ```rust,ignore
//! use iced_embedded_graphics::extra_widgets::roller;
//!
//! roller(&MONTHS, self.month, Message::MonthSelected).visible_rows(5)
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use iced_core::layout::{Limits, Node};
use iced_core::text::{self, LineHeight, Paragraph as _, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Widget, alignment, mouse, renderer,
};

/// How far (in logical pixels) a finger moves before a tap becomes a drag.
const SLOP: f32 = 4.0;
/// The horizontal padding around the options.
const PADDING: f32 = 12.0;

/// Creates a [`Roller`] of `options` with `selected` in the middle.
/// `on_select` is called with the option selected by the user.
pub fn roller<'a, T, Message, Theme>(
    options: &'a [T],
    selected: Option<&T>,
    on_select: impl Fn(T) -> Message + 'a,
) -> Roller<'a, T, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    Theme: Catalog,
{
    Roller::new(options, selected, on_select)
}

/// A scroll wheel of options. See the [module documentation](self).
pub struct Roller<'a, T, Message, Theme>
where
    Theme: Catalog,
{
    options: &'a [T],
    selected: Option<usize>,
    on_select: Box<dyn Fn(T) -> Message + 'a>,
    rows: usize,
    text_size: Option<Pixels>,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, T, Message, Theme> Roller<'a, T, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    Theme: Catalog,
{
    /// Creates a [`Roller`] of `options` showing three rows, as wide as the
    /// widest option.
    pub fn new(
        options: &'a [T],
        selected: Option<&T>,
        on_select: impl Fn(T) -> Message + 'a,
    ) -> Self {
        Self {
            options,
            selected: selected.and_then(|selected| {
                options.iter().position(|o| o == selected)
            }),
            on_select: Box::new(on_select),
            rows: 3,
            text_size: None,
            width: Length::Shrink,
            class: Theme::default(),
        }
    }

    /// Sets the number of visible rows. Even numbers are rounded up so
    /// that the selected option is in the middle.
    pub fn visible_rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1) | 1;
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

    fn size<Renderer: text::Renderer>(&self, renderer: &Renderer) -> Pixels {
        self.text_size.unwrap_or_else(|| renderer.default_size())
    }

    /// The scroll position (from the top of the first option) that puts the
    /// selected option in the middle.
    fn resting_scroll(&self, row: f32) -> f32 {
        self.selected.unwrap_or(0) as f32 * row
    }

    fn max_scroll(&self, row: f32) -> f32 {
        self.options.len().saturating_sub(1) as f32 * row
    }
}

/// The height of a row for text of `size`.
fn row_height(size: Pixels) -> f32 {
    libm::roundf(size.0 * 1.3 + 8.0)
}

/// The option closest to the middle at `scroll`.
fn nearest(scroll: f32, row: f32, count: usize) -> usize {
    (libm::roundf(scroll / row).max(0.0) as usize).min(count.saturating_sub(1))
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

/// The state of a [`Roller`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    drag: Option<Drag>,
}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Roller<'_, T, Message, Theme>
where
    T: ToString + PartialEq + Clone,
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
            .options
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
        if self.options.is_empty() {
            return;
        }

        let bounds = layout.bounds();
        let row = row_height(self.size(renderer));
        let state = tree.state.downcast_mut::<State>();

        let selected = match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) if bounds.contains(point) => {
                let scroll = self.resting_scroll(row);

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
                    drag.scroll =
                        (drag.start - dy).clamp(0.0, self.max_scroll(row));
                    shell.request_redraw();
                }

                shell.capture_event();
                return;
            }
            Some(Pointer::Released(point)) => {
                let Some(drag) = state.drag.take() else {
                    return;
                };

                shell.request_redraw();
                shell.capture_event();

                if drag.moved {
                    nearest(drag.scroll, row, self.options.len())
                } else if let Some(point) =
                    point.filter(|p| bounds.contains(*p))
                {
                    self.tapped(bounds, row, point)
                } else {
                    return;
                }
            }
            _ => match event {
                Event::Mouse(mouse::Event::WheelScrolled { delta })
                    if cursor.is_over(bounds) =>
                {
                    let y = match delta {
                        mouse::ScrollDelta::Lines { y, .. }
                        | mouse::ScrollDelta::Pixels { y, .. } => *y,
                    };

                    shell.capture_event();

                    let current = self.selected.unwrap_or(0);

                    if y > 0.0 {
                        current.saturating_sub(1)
                    } else if y < 0.0 {
                        (current + 1).min(self.options.len() - 1)
                    } else {
                        return;
                    }
                }
                _ => return,
            },
        };

        if Some(selected) != self.selected {
            shell.publish((self.on_select)(self.options[selected].clone()));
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
        let middle = bounds.y + (self.rows / 2) as f32 * row;

        let scroll = match tree.state.downcast_ref::<State>().drag {
            Some(drag) => drag.scroll,
            None => self.resting_scroll(row),
        };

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

        let current = nearest(scroll, row, self.options.len());

        // Only the options that may show: the rows around the middle.
        let first =
            libm::floorf(scroll / row) as isize - (self.rows / 2) as isize - 1;
        let last = first + self.rows as isize + 2;

        for i in first.max(0)..last.min(self.options.len() as isize) {
            let i = i as usize;
            let top = middle + i as f32 * row - scroll;
            let label: String = self.options[i].to_string();

            renderer.fill_text(
                text::Text {
                    content: label,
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
                if i == current {
                    style.selected_text_color
                } else {
                    style.text_color
                },
                clip,
            );
        }
    }
}

impl<T, Message, Theme> Roller<'_, T, Message, Theme>
where
    T: ToString + PartialEq + Clone,
    Theme: Catalog,
{
    /// The option tapped at `point`.
    fn tapped(&self, bounds: Rectangle, row: f32, point: Point) -> usize {
        let tapped = libm::floorf((point.y - bounds.y) / row) as isize;
        let offset = tapped - (self.rows / 2) as isize;
        let index = self.selected.unwrap_or(0) as isize + offset;

        index.clamp(0, self.options.len() as isize - 1) as usize
    }
}

impl<'a, T, Message, Theme, Renderer> From<Roller<'a, T, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    T: ToString + PartialEq + Clone + 'a,
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(roller: Roller<'a, T, Message, Theme>) -> Self {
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

    const ROW: f32 = 28.0;

    fn roller(
        rows: usize,
        selected: usize,
    ) -> Roller<'static, u8, u8, iced_widget::Theme> {
        Roller::new(&[0, 1, 2, 3, 4, 5, 6], Some(&(selected as u8)), |o| o)
            .visible_rows(rows)
    }

    #[test]
    fn scrolls_snap_to_the_nearest_option() {
        assert_eq!(nearest(0.0, ROW, 7), 0);
        assert_eq!(nearest(ROW * 1.4, ROW, 7), 1);
        assert_eq!(nearest(ROW * 1.6, ROW, 7), 2);
        assert_eq!(nearest(-ROW, ROW, 7), 0);
        assert_eq!(nearest(ROW * 20.0, ROW, 7), 6);
    }

    #[test]
    fn taps_select_rows_around_the_middle() {
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(80.0, ROW * 5.0));
        let roller = roller(5, 3);

        // Rows 0..5 show options 1..=5, the middle one is 3.
        assert_eq!(roller.tapped(bounds, ROW, Point::new(10.0, 2.0)), 1);
        assert_eq!(roller.tapped(bounds, ROW, Point::new(10.0, ROW * 2.5)), 3);
        assert_eq!(roller.tapped(bounds, ROW, Point::new(10.0, ROW * 4.5)), 5);

        // Rows past the ends clamp.
        let roller = self::roller(5, 0);
        assert_eq!(roller.tapped(bounds, ROW, Point::new(10.0, 2.0)), 0);
    }

    #[test]
    fn even_row_counts_round_up() {
        assert_eq!(roller(4, 0).rows, 5);
        assert_eq!(roller(0, 0).rows, 1);
    }
}
