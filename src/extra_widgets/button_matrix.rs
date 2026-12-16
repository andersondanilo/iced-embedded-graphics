//! A button matrix: rows of labeled buttons in a single widget, like
//! LVGL's button matrix. Cheaper than many separate buttons, it suits
//! number pads, segmented controls and toolbars.
//!
//! Buttons are numbered in reading order, from 0. A button can be wider
//! than the others of its row, disabled, or shown as selected.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::Theme;
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Digit(usize) }
//! # fn view<'a>() -> Element<'a, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::button_matrix;
//!
//! const PAD: &[&[&str]] = &[&["1", "2", "3"], &["4", "5", "6"], &["0", "OK"]];
//!
//! button_matrix(PAD, Message::Digit)
//!     // "OK" is twice as wide as "0".
//!     .button_width(10, 2)
//! #   .into()
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::vec::Vec;
use iced_core::layout::{self, Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Pixels, Point, Rectangle, Shell, Size, Widget, alignment, mouse, renderer,
};

/// Creates a [`ButtonMatrix`] with the labels of `rows`; `on_press` is
/// called with the number of the pressed button.
pub fn button_matrix<'a, Message, Theme>(
    rows: &'a [&'a [&'a str]],
    on_press: impl Fn(usize) -> Message + 'a,
) -> ButtonMatrix<'a, Message, Theme>
where
    Theme: Catalog,
{
    ButtonMatrix::new(rows, on_press)
}

/// Rows of labeled buttons. See the [module documentation](self).
pub struct ButtonMatrix<'a, Message, Theme>
where
    Theme: Catalog,
{
    rows: &'a [&'a [&'a str]],
    on_press: Box<dyn Fn(usize) -> Message + 'a>,
    selected: Option<usize>,
    widths: Vec<(usize, u16)>,
    disabled: Vec<usize>,
    text_size: Option<Pixels>,
    row_height: Option<f32>,
    spacing: f32,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme> ButtonMatrix<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`ButtonMatrix`] with the labels of `rows`; `on_press` is
    /// called with the number of the pressed button.
    pub fn new(
        rows: &'a [&'a [&'a str]],
        on_press: impl Fn(usize) -> Message + 'a,
    ) -> Self {
        Self {
            rows,
            on_press: Box::new(on_press),
            selected: None,
            widths: Vec::new(),
            disabled: Vec::new(),
            text_size: None,
            row_height: None,
            spacing: 4.0,
            width: Length::Fill,
            class: Theme::default(),
        }
    }

    /// Shows the button `index` as selected (checked), e.g. the current
    /// choice of a segmented control.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Makes the button `index` `units` times as wide as a button of width
    /// 1 (the default) in its row.
    pub fn button_width(mut self, index: usize, units: u16) -> Self {
        self.widths.push((index, units.max(1)));
        self
    }

    /// Disables the button `index`: it cannot be pressed.
    pub fn disabled(mut self, index: usize) -> Self {
        self.disabled.push(index);
        self
    }

    /// Sets the text size of the labels.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets the height of each row (the text size plus 16 by default).
    pub fn row_height(mut self, height: impl Into<Pixels>) -> Self {
        self.row_height = Some(height.into().0);
        self
    }

    /// Sets the space between buttons (4 by default).
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = spacing.into().0;
        self
    }

    /// Sets the width of the matrix (it fills the space by default).
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the matrix.
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the matrix.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn size<Renderer: text::Renderer>(&self, renderer: &Renderer) -> Pixels {
        self.text_size.unwrap_or_else(|| renderer.default_size())
    }

    fn height_of_rows<Renderer: text::Renderer>(
        &self,
        renderer: &Renderer,
    ) -> f32 {
        self.row_height
            .unwrap_or_else(|| libm::roundf(self.size(renderer).0 + 16.0))
    }

    fn units(&self, index: usize) -> u16 {
        self.widths
            .iter()
            .rev()
            .find(|(i, _)| *i == index)
            .map_or(1, |(_, units)| *units)
    }

    /// The bounds of every button, in reading order.
    fn cells(&self, bounds: Rectangle, row_height: f32) -> Vec<Rectangle> {
        let mut cells = Vec::new();
        let mut index = 0;

        for (r, labels) in self.rows.iter().enumerate() {
            let y = bounds.y + r as f32 * (row_height + self.spacing);
            let total: u32 = (index..index + labels.len())
                .map(|i| u32::from(self.units(i)))
                .sum();
            let gaps = labels.len().saturating_sub(1) as f32 * self.spacing;
            let unit = (bounds.width - gaps).max(0.0) / total.max(1) as f32;
            let mut x = bounds.x;

            for _ in labels.iter() {
                let width = unit * f32::from(self.units(index));

                cells.push(Rectangle::new(
                    Point::new(x, y),
                    Size::new(width, row_height),
                ));

                x += width + self.spacing;
                index += 1;
            }
        }

        cells
    }

    fn labels(&self) -> impl Iterator<Item = &'a str> + 'a {
        self.rows.iter().flat_map(|row| row.iter().copied())
    }

    fn enabled(&self, index: usize) -> bool {
        !self.disabled.contains(&index)
    }
}

/// The button under `point`, if any.
fn hit(cells: &[Rectangle], point: Point) -> Option<usize> {
    cells.iter().position(|cell| cell.contains(point))
}

/// The state of a [`ButtonMatrix`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    /// The button under the finger.
    pressed: Option<usize>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for ButtonMatrix<'_, Message, Theme>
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
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let rows = self.rows.len() as f32;
        let height = rows * self.height_of_rows(renderer)
            + (rows - 1.0).max(0.0) * self.spacing;

        layout::atomic(limits, self.width, height)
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
        let cells = self.cells(layout.bounds(), self.height_of_rows(renderer));
        let state = tree.state.downcast_mut::<State>();

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) => {
                if let Some(index) =
                    hit(&cells, point).filter(|&i| self.enabled(i))
                {
                    state.pressed = Some(index);
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Some(Pointer::Moved(point)) => {
                // Sliding off the pressed button cancels it.
                if let Some(index) = state.pressed
                    && !cells[index].contains(point)
                {
                    state.pressed = None;
                    shell.request_redraw();
                }
            }
            Some(Pointer::Released(point)) => {
                if let Some(index) = state.pressed.take() {
                    shell.request_redraw();
                    shell.capture_event();

                    if point.is_some_and(|p| cells[index].contains(p)) {
                        shell.publish((self.on_press)(index));
                    }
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
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let cells = self.cells(layout.bounds(), self.height_of_rows(renderer));

        match cursor.position().and_then(|p| hit(&cells, p)) {
            Some(index) if self.enabled(index) => mouse::Interaction::Pointer,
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
        let cells = self.cells(layout.bounds(), self.height_of_rows(renderer));
        let pressed = tree.state.downcast_ref::<State>().pressed;
        let hovered = cursor.position().and_then(|p| hit(&cells, p));
        let size = self.size(renderer);
        let font = renderer.default_font();

        for (index, (cell, label)) in
            cells.iter().zip(self.labels()).enumerate()
        {
            let status = if !self.enabled(index) {
                Status::Disabled
            } else if pressed == Some(index) {
                Status::Pressed
            } else if self.selected == Some(index) {
                Status::Selected
            } else if hovered == Some(index) {
                Status::Hovered
            } else {
                Status::Active
            };

            let style = theme.style(&self.class, status);

            renderer.fill_quad(
                renderer::Quad {
                    bounds: *cell,
                    border: style.border,
                    ..renderer::Quad::default()
                },
                style.background,
            );

            renderer.fill_text(
                text::Text {
                    content: label.into(),
                    bounds: cell.size(),
                    size,
                    line_height: LineHeight::default(),
                    font,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: Shaping::Basic,
                    wrapping: Wrapping::None,
                },
                cell.center(),
                style.text_color,
                *viewport,
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> From<ButtonMatrix<'a, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(matrix: ButtonMatrix<'a, Message, Theme>) -> Self {
        Element::new(matrix)
    }
}

/// The status of a button of a [`ButtonMatrix`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Can be pressed.
    Active,
    /// The cursor is over it.
    Hovered,
    /// The finger is on it.
    Pressed,
    /// It is the [`selected`](ButtonMatrix::selected) one.
    Selected,
    /// It cannot be pressed.
    Disabled,
}

/// The appearance of a button of a [`ButtonMatrix`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the button.
    pub background: Background,
    /// The color of its label.
    pub text_color: Color,
    /// Its border.
    pub border: Border,
}

/// The theme catalog of a [`ButtonMatrix`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`ButtonMatrix`].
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

/// The default style of a [`ButtonMatrix`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme, status: Status) -> Style {
    let palette = theme.extended_palette();
    let (background, text_color) = match status {
        Status::Active => {
            (palette.background.weak.color, palette.background.weak.text)
        }
        Status::Hovered => (
            palette.background.strong.color,
            palette.background.strong.text,
        ),
        Status::Pressed => {
            (palette.primary.strong.color, palette.primary.strong.text)
        }
        Status::Selected => {
            (palette.primary.base.color, palette.primary.base.text)
        }
        Status::Disabled => (
            palette.background.weak.color,
            palette.background.weak.text.scale_alpha(0.4),
        ),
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

    const PAD: &[&[&str]] = &[&["1", "2", "3"], &["0", "OK"]];

    fn matrix() -> ButtonMatrix<'static, usize, iced_widget::Theme> {
        ButtonMatrix::new(PAD, |i| i).spacing(4).button_width(4, 2)
    }

    #[test]
    fn buttons_share_their_row_by_units() {
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(104.0, 100.0));
        let cells = matrix().cells(bounds, 20.0);

        assert_eq!(cells.len(), 5);
        // Three buttons of 32 with two gaps of 4.
        assert_eq!(
            cells[1],
            Rectangle::new(Point::new(36.0, 0.0), Size::new(32.0, 20.0))
        );
        // "0" takes one third of 100, "OK" two thirds.
        assert_eq!(cells[3].width, 100.0 / 3.0);
        assert_eq!(cells[4].x, 100.0 / 3.0 + 4.0);
        assert_eq!(cells[4].y, 24.0);
        assert_eq!(hit(&cells, Point::new(90.0, 30.0)), Some(4));
        assert_eq!(hit(&cells, Point::new(34.0, 10.0)), None, "a gap");
    }

    #[test]
    fn labels_are_in_reading_order() {
        let m = matrix().disabled(2);

        assert_eq!(m.labels().collect::<Vec<_>>(), ["1", "2", "3", "0", "OK"]);
        assert!(!m.enabled(2));
        assert!(m.enabled(4));
    }

    #[test]
    fn taps_press_enabled_buttons() {
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::clipboard;
        use iced_core::touch::{self, Finger};
        use iced_runtime::user_interface::{Cache, UserInterface};

        let mut renderer = crate::Renderer::<Rgb888>::new();
        let element: Element<'_, usize, iced_widget::Theme, _> =
            matrix().disabled(2).row_height(20).into();
        let mut ui = UserInterface::build(
            element,
            Size::new(104.0, 44.0),
            Cache::default(),
            &mut renderer,
        );

        let mut messages = Vec::new();
        let mut gesture = |points: &[(f32, f32)]| {
            let id = Finger(0);
            let at = |(x, y)| Point::new(x, y);
            let mut events = Vec::new();

            events.push(Event::Touch(touch::Event::FingerPressed {
                id,
                position: at(points[0]),
            }));
            for &point in &points[1..] {
                events.push(Event::Touch(touch::Event::FingerMoved {
                    id,
                    position: at(point),
                }));
            }
            events.push(Event::Touch(touch::Event::FingerLifted {
                id,
                position: at(points[points.len() - 1]),
            }));

            let _ = ui.update(
                &events,
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
        };

        gesture(&[(50.0, 10.0)]);
        gesture(&[(90.0, 34.0)]);
        // Disabled.
        gesture(&[(90.0, 10.0)]);
        // Slides off "1" before lifting.
        gesture(&[(10.0, 10.0), (10.0, 30.0)]);

        assert_eq!(messages, [1, 4]);
    }
}
