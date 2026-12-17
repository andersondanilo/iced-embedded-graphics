//! A list: rows of text with an optional icon and detail, under section
//! headers, like LVGL's list. Tap a row to send its message.
//!
//! A row does not take the finger when it goes down: it only sends its
//! message when the finger lifts close to where it went down, on the same
//! row. A drag on a row therefore reaches the
//! [`scrollable`](fn@iced_widget::scrollable) the list is in, or the
//! [`tile_view`](mod@super::tile_view) it is a page of, which a list of
//! buttons cannot do (ADR 0020). Icons are any widget, such as an
//! [`indicator`](mod@super::indicator) or a [`led`](mod@super::led); they
//! get the events of the list, so a [`spinner`](mod@super::spinner) turns.
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, scrollable};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Network(usize), Bluetooth }
//! # struct Settings { network: usize }
//! # impl Settings {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::{list, list::item, wifi};
//!
//! scrollable(
//!     list()
//!         .header("Networks")
//!         .push(
//!             item("Home")
//!                 .icon(wifi(3))
//!                 .selected(self.network == 0)
//!                 .on_press(Message::Network(0)),
//!         )
//!         .push(
//!             item("Office")
//!                 .icon(wifi(1))
//!                 .selected(self.network == 1)
//!                 .on_press(Message::Network(1)),
//!         )
//!         .header("Devices")
//!         .push(item("Bluetooth").detail("Off").on_press(Message::Bluetooth)),
//! )
//! # .into()
//! # }
//! # }
//! ```
use crate::pointer::{Pointer, pointer};

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use iced_core::layout::{Limits, Node};
use iced_core::text::{self, LineHeight, Shaping, Wrapping};
use iced_core::widget::Operation;
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Clipboard, Color, Element, Event, Font, Layout, Length, Pixels,
    Point, Rectangle, Shell, Size, Vector, Widget, alignment, font, mouse,
    overlay, renderer, window,
};

/// How far (in logical pixels) a finger may move and still tap a row.
const SLOP: f32 = 8.0;
/// The space left and right of the content of a row, and between the icon
/// and the label.
const PAD: f32 = 10.0;

/// Creates an empty [`List`]. Add rows with [`push`](List::push) and
/// [`header`](List::header).
pub fn list<'a, Message, Theme, Renderer>() -> List<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    List::new()
}

/// Creates an [`Item`] with a label, to [`push`](List::push) to a
/// [`List`].
pub fn item<'a, Message, Theme, Renderer>(
    label: impl Into<String>,
) -> Item<'a, Message, Theme, Renderer> {
    Item::new(label)
}

/// A row of a [`List`], made with [`item`].
pub struct Item<'a, Message, Theme, Renderer> {
    label: String,
    detail: Option<String>,
    icon: Option<Element<'a, Message, Theme, Renderer>>,
    on_press: Option<Message>,
    selected: bool,
}

impl<'a, Message, Theme, Renderer> Item<'a, Message, Theme, Renderer> {
    /// Creates an [`Item`] with a label. Without
    /// [`on_press`](Self::on_press), it cannot be tapped and looks disabled.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: None,
            icon: None,
            on_press: None,
            selected: false,
        }
    }

    /// Sets a text on the right of the row, in a dimmer color.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets a widget on the left of the label. It is as high as the row
    /// without its margins.
    pub fn icon(
        mut self,
        icon: impl Into<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the message sent when the row is tapped.
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Sets whether the row is the selected one.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// What a row of a list shows.
enum Row<Message> {
    Header(String),
    Item {
        label: String,
        detail: Option<String>,
        /// The index of its icon among the icons of the list.
        icon: Option<usize>,
        on_press: Option<Message>,
        selected: bool,
    },
}

impl<Message> Row<Message> {
    fn enabled(&self) -> bool {
        matches!(
            self,
            Row::Item {
                on_press: Some(_),
                ..
            }
        )
    }
}

/// Rows of text. See the [module documentation](self).
pub struct List<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    rows: Vec<Row<Message>>,
    icons: Vec<Element<'a, Message, Theme, Renderer>>,
    row_height: Option<f32>,
    text_size: Option<Pixels>,
    dividers: bool,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme, Renderer> List<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// Creates an empty [`List`] as wide as it can be, with dividers.
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            icons: Vec::new(),
            row_height: None,
            text_size: None,
            dividers: true,
            width: Length::Fill,
            class: Theme::default(),
        }
    }

    /// Adds a section header, after the other rows.
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.rows.push(Row::Header(header.into()));
        self
    }

    /// Adds a row, after the others.
    pub fn push(mut self, item: Item<'a, Message, Theme, Renderer>) -> Self {
        let icon = item.icon.map(|icon| {
            self.icons.push(icon);
            self.icons.len() - 1
        });

        self.rows.push(Row::Item {
            label: item.label,
            detail: item.detail,
            icon,
            on_press: item.on_press,
            selected: item.selected,
        });
        self
    }

    /// Adds rows, after the others.
    pub fn extend(
        self,
        items: impl IntoIterator<Item = Item<'a, Message, Theme, Renderer>>,
    ) -> Self {
        items.into_iter().fold(self, Self::push)
    }

    /// Sets the height of the rows (the text size plus 20 by default).
    pub fn row_height(mut self, height: impl Into<Pixels>) -> Self {
        self.row_height = Some(height.into().0.max(1.0));
        self
    }

    /// Sets the size of the text.
    pub fn text_size(mut self, size: impl Into<Pixels>) -> Self {
        self.text_size = Some(size.into());
        self
    }

    /// Sets whether a line separates the rows (it does by default).
    pub fn dividers(mut self, dividers: bool) -> Self {
        self.dividers = dividers;
        self
    }

    /// Sets the width of the list (it fills the space by default).
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the list.
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the list.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<Message, Theme, Renderer> Default for List<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<Message, Theme, Renderer> List<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
    Renderer: text::Renderer,
{
    fn text_pixels(&self, renderer: &Renderer) -> Pixels {
        self.text_size.unwrap_or_else(|| renderer.default_size())
    }

    fn row_height_of(&self, renderer: &Renderer) -> f32 {
        self.row_height.unwrap_or_else(|| {
            libm::roundf(self.text_pixels(renderer).0 + 20.0)
        })
    }

    /// The geometry of the list: its row height, header height and the
    /// size of its icons.
    fn metrics(&self, renderer: &Renderer) -> Metrics {
        let row = self.row_height_of(renderer);

        Metrics {
            row,
            header: libm::roundf(self.text_pixels(renderer).0 + 10.0).min(row),
            icon: libm::roundf(row * 0.6),
        }
    }
}

/// The sizes of the parts of a list.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Metrics {
    row: f32,
    header: f32,
    icon: f32,
}

impl<Message, Theme, Renderer> List<'_, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// The area of every row of a list in `bounds`, from the top.
    fn areas(&self, bounds: Rectangle, metrics: Metrics) -> Vec<Rectangle> {
        let mut y = bounds.y;

        self.rows
            .iter()
            .map(|row| {
                let height = match row {
                    Row::Header(_) => metrics.header,
                    Row::Item { .. } => metrics.row,
                };
                let area = Rectangle::new(
                    Point::new(bounds.x, y),
                    Size::new(bounds.width, height),
                );

                y += height;
                area
            })
            .collect()
    }

    /// The width taken on the left of the labels by the icons: the same in
    /// every row, so that the labels line up.
    fn icon_column(&self, metrics: Metrics) -> f32 {
        if self.icons.is_empty() {
            0.0
        } else {
            metrics.icon + PAD
        }
    }
}

/// The row under `point`, if any.
fn hit(areas: &[Rectangle], point: Point) -> Option<usize> {
    areas.iter().position(|area| area.contains(point))
}

/// Whether two points are close enough to be the same tap.
fn near(a: Point, b: Point) -> bool {
    let (dx, dy) = (a.x - b.x, a.y - b.y);

    dx * dx + dy * dy <= SLOP * SLOP
}

/// A finger that went down on a row that can be tapped.
#[derive(Debug, Clone, Copy)]
struct Press {
    row: usize,
    origin: Point,
}

/// The state of a [`List`].
#[derive(Debug, Clone, Copy, Default)]
struct State {
    press: Option<Press>,
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for List<'_, Message, Theme, Renderer>
where
    Message: Clone,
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
        self.icons.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.icons);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &Limits,
    ) -> Node {
        let metrics = self.metrics(renderer);
        let height: f32 = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Header(_) => metrics.header,
                Row::Item { .. } => metrics.row,
            })
            .sum();
        let size = limits.resolve(
            self.width,
            Length::Shrink,
            Size::new(160.0, height),
        );
        let size = Size::new(size.width, height);

        // The icons, in the order of the rows that have one.
        let mut y = 0.0;
        let mut icons: Vec<Option<f32>> = alloc::vec![None; self.icons.len()];

        for row in &self.rows {
            match row {
                Row::Header(_) => y += metrics.header,
                Row::Item { icon, .. } => {
                    if let Some(icon) = icon {
                        icons[*icon] = Some(y);
                    }

                    y += metrics.row;
                }
            }
        }

        let nodes = self
            .icons
            .iter_mut()
            .zip(&mut tree.children)
            .zip(icons)
            .map(|((icon, tree), y)| {
                let node = icon.as_widget_mut().layout(
                    tree,
                    renderer,
                    &Limits::new(
                        Size::ZERO,
                        Size::new(metrics.icon, metrics.icon),
                    ),
                );
                let at = Point::new(
                    PAD,
                    y.unwrap_or(0.0) + (metrics.row - node.size().height) / 2.0,
                );

                node.move_to(at)
            })
            .collect();

        Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((icon, tree), layout) in self
            .icons
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            icon.as_widget_mut()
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
        for ((icon, tree), layout) in self
            .icons
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            icon.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell,
                viewport,
            );
        }

        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            return;
        }

        let areas = self.areas(layout.bounds(), self.metrics(renderer));
        let state = tree.state.downcast_mut::<State>();

        match pointer(event, cursor) {
            Some(Pointer::Pressed(point)) => {
                // An icon that took the finger keeps it.
                if shell.is_event_captured() {
                    return;
                }

                state.press = hit(&areas, point)
                    .filter(|&row| self.rows[row].enabled())
                    .map(|row| Press { row, origin: point });

                if state.press.is_some() {
                    shell.request_redraw();
                }
            }
            Some(Pointer::Moved(point)) => {
                // A drag is not a tap: leave it to whoever scrolls.
                if let Some(press) = state.press
                    && !near(press.origin, point)
                {
                    state.press = None;
                    shell.request_redraw();
                }
            }
            Some(Pointer::Released(point)) => {
                let Some(press) = state.press.take() else {
                    return;
                };

                shell.request_redraw();

                if let Some(point) = point
                    && near(press.origin, point)
                    && areas[press.row].contains(point)
                    && let Row::Item {
                        on_press: Some(message),
                        ..
                    } = &self.rows[press.row]
                {
                    shell.publish(message.clone());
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
        let areas = self.areas(layout.bounds(), self.metrics(renderer));

        match cursor.position().and_then(|p| hit(&areas, p)) {
            Some(row) if self.rows[row].enabled() => {
                mouse::Interaction::Pointer
            }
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
        let metrics = self.metrics(renderer);
        let areas = self.areas(layout.bounds(), metrics);
        let pressed = tree.state.downcast_ref::<State>().press.map(|p| p.row);
        let hovered = cursor.position().and_then(|p| hit(&areas, p));
        let size = self.text_pixels(renderer);
        let font = renderer.default_font();
        let column = self.icon_column(metrics);
        let last = self.rows.len().saturating_sub(1);

        // Only the rows that are on screen.
        for (i, (row, area)) in self.rows.iter().zip(&areas).enumerate() {
            if area.intersection(viewport).is_none() {
                continue;
            }

            let (status, label, detail) = match row {
                Row::Header(label) => (Status::Header, label, None),
                Row::Item {
                    label,
                    detail,
                    on_press,
                    selected,
                    ..
                } => {
                    let status = if on_press.is_none() {
                        Status::Disabled
                    } else if pressed == Some(i) {
                        Status::Pressed
                    } else if *selected {
                        Status::Selected
                    } else if hovered == Some(i) {
                        Status::Hovered
                    } else {
                        Status::Active
                    };

                    (status, label, detail.as_ref())
                }
            };
            let look = theme.style(&self.class, status);

            if !matches!(look.background, Background::Color(c) if c.a == 0.0) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: *area,
                        ..renderer::Quad::default()
                    },
                    look.background,
                );
            }

            let center_y = area.y + area.height / 2.0;
            let bold = Font {
                weight: font::Weight::Bold,
                ..font
            };
            let mut write = |content: &str,
                             x: f32,
                             align: text::Alignment,
                             width: f32,
                             font: Font,
                             color: Color| {
                renderer.fill_text(
                    text::Text {
                        content: content.into(),
                        bounds: Size::new(width.max(0.0), area.height),
                        size,
                        line_height: LineHeight::default(),
                        font,
                        align_x: align,
                        align_y: alignment::Vertical::Center,
                        shaping: Shaping::Basic,
                        wrapping: Wrapping::None,
                    },
                    Point::new(x, center_y),
                    color,
                    *viewport,
                );
            };

            let left = area.x + PAD;
            let right = area.x + area.width - PAD;

            if let Some(detail) = detail {
                write(
                    detail,
                    right,
                    text::Alignment::Right,
                    right - left,
                    font,
                    look.detail_color,
                );
            }

            let is_header = status == Status::Header;
            let start = if is_header { left } else { left + column };

            write(
                label,
                start,
                text::Alignment::Left,
                right - start,
                if is_header { bold } else { font },
                look.text_color,
            );

            if self.dividers && !is_header && i != last {
                // Not under a header either: the next row starts a section.
                if !matches!(self.rows.get(i + 1), Some(Row::Header(_))) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle::new(
                                Point::new(left, area.y + area.height - 1.0),
                                Size::new(right - left, 1.0),
                            ),
                            ..renderer::Quad::default()
                        },
                        look.divider,
                    );
                }
            }
        }

        for ((icon, tree), layout) in
            self.icons.iter().zip(&tree.children).zip(layout.children())
        {
            icon.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        let children: Vec<_> = self
            .icons
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .filter_map(|((icon, tree), layout)| {
                icon.as_widget_mut().overlay(
                    tree,
                    layout,
                    renderer,
                    viewport,
                    translation,
                )
            })
            .collect();

        (!children.is_empty())
            .then(|| overlay::Group::with_children(children).overlay())
    }
}

impl<'a, Message, Theme, Renderer> From<List<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: Catalog + 'a,
    Renderer: text::Renderer<Font = Font> + 'a,
{
    fn from(list: List<'a, Message, Theme, Renderer>) -> Self {
        Element::new(list)
    }
}

/// The status of a row of a [`List`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A row that can be tapped.
    Active,
    /// A row with the cursor over it.
    Hovered,
    /// A row with the finger on it.
    Pressed,
    /// The [`selected`](Item::selected) row.
    Selected,
    /// A row without a message.
    Disabled,
    /// A section header.
    Header,
}

/// The appearance of a row of a [`List`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the row.
    pub background: Background,
    /// The color of its label.
    pub text_color: Color,
    /// The color of its detail.
    pub detail_color: Color,
    /// The color of the line under it.
    pub divider: Color,
}

/// The theme catalog of a [`List`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`List`].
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

/// The default style of a [`List`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme, status: Status) -> Style {
    let palette = theme.extended_palette();
    let text = palette.background.base.text;
    let (background, text_color, detail_color) = match status {
        Status::Active => (Color::TRANSPARENT, text, text.scale_alpha(0.6)),
        Status::Hovered => (
            palette.background.weak.color,
            palette.background.weak.text,
            palette.background.weak.text.scale_alpha(0.6),
        ),
        Status::Pressed => (
            palette.background.strong.color,
            palette.background.strong.text,
            palette.background.strong.text.scale_alpha(0.6),
        ),
        Status::Selected => (
            palette.primary.base.color,
            palette.primary.base.text,
            palette.primary.base.text.scale_alpha(0.75),
        ),
        Status::Disabled => (
            Color::TRANSPARENT,
            text.scale_alpha(0.4),
            text.scale_alpha(0.3),
        ),
        Status::Header => (
            Color::TRANSPARENT,
            palette.primary.base.color,
            palette.primary.base.color,
        ),
    };

    Style {
        background: background.into(),
        text_color,
        detail_color,
        divider: palette.background.strong.color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type L = List<
        'static,
        u8,
        iced_widget::Theme,
        crate::Renderer<embedded_graphics::pixelcolor::Rgb888>,
    >;
    type I = Item<
        'static,
        u8,
        iced_widget::Theme,
        crate::Renderer<embedded_graphics::pixelcolor::Rgb888>,
    >;

    const METRICS: Metrics = Metrics {
        row: 30.0,
        header: 20.0,
        icon: 18.0,
    };

    fn sample() -> L {
        L::new()
            .header("A")
            .push(I::new("one").on_press(1))
            .push(I::new("two").on_press(2))
            .push(I::new("three"))
    }

    #[test]
    fn rows_stack_with_their_own_heights() {
        let areas = sample().areas(
            Rectangle::new(Point::new(5.0, 10.0), Size::new(100.0, 500.0)),
            METRICS,
        );

        assert_eq!(areas.len(), 4);
        assert_eq!(areas[0].height, 20.0);
        assert_eq!(areas[1].y, 30.0);
        assert_eq!(areas[3].y, 90.0);
        assert!(areas.iter().all(|a| a.x == 5.0 && a.width == 100.0));
        assert_eq!(hit(&areas, Point::new(10.0, 70.0)), Some(2));
        assert_eq!(hit(&areas, Point::new(10.0, 500.0)), None);
    }

    #[test]
    fn only_items_with_a_message_can_be_tapped() {
        let list = sample();

        assert!(!list.rows[0].enabled(), "a header");
        assert!(list.rows[1].enabled());
        assert!(!list.rows[3].enabled(), "no message");
    }

    #[test]
    fn labels_line_up_when_any_row_has_an_icon() {
        let plain = sample();
        let with_icon =
            sample().push(I::new("four").icon(crate::extra_widgets::led()));

        assert_eq!(plain.icon_column(METRICS), 0.0);
        assert_eq!(with_icon.icon_column(METRICS), 28.0);
        assert_eq!(with_icon.icons.len(), 1);
    }

    #[test]
    fn a_tap_is_a_press_and_a_lift_close_together() {
        let a = Point::new(10.0, 10.0);

        assert!(near(a, Point::new(14.0, 14.0)));
        assert!(!near(a, Point::new(10.0, 19.0)));
    }

    mod touch {
        use super::*;
        use embedded_graphics::pixelcolor::Rgb888;
        use iced_core::clipboard;
        use iced_core::touch::{self, Finger};
        use iced_runtime::user_interface::{Cache, UserInterface};
        use iced_widget::text;

        #[derive(Debug, Clone, PartialEq)]
        enum Msg {
            Row(u8),
            Page(usize),
        }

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

        fn rows() -> List<'static, Msg, iced_widget::Theme, R> {
            list()
                .row_height(30)
                .header("Header")
                .push(item("one").on_press(Msg::Row(1)))
                .push(item("two").on_press(Msg::Row(2)))
                .push(item("three"))
        }

        fn play(
            element: Element<'static, Msg, iced_widget::Theme, R>,
            events: &[Event],
        ) -> Vec<Msg> {
            let mut renderer = R::new();
            let mut ui = UserInterface::build(
                element,
                Size::new(120.0, 200.0),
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

        // The header is 26 high (16 + 10 clamped to the 30 of a row), then
        // "one" is from 26 to 56, "two" from 56 to 86 and "three" up to 116.

        #[test]
        fn a_tap_on_a_row_sends_its_message() {
            let tap = |y| play(rows().into(), &[press(50.0, y), lift(50.0, y)]);

            assert_eq!(tap(40.0), [Msg::Row(1)]);
            assert_eq!(tap(70.0), [Msg::Row(2)]);
            assert!(tap(100.0).is_empty(), "no message");
            assert!(tap(10.0).is_empty(), "a header");
            assert!(tap(150.0).is_empty(), "below the rows");
        }

        #[test]
        fn a_drag_is_not_a_tap() {
            // Far from where it went down, on another row...
            let drag_down =
                [press(50.0, 40.0), drag(50.0, 60.0), lift(50.0, 70.0)];
            assert!(play(rows().into(), &drag_down).is_empty());

            // ...or lifted back where it started after a long way.
            let there_and_back = [
                press(50.0, 40.0),
                drag(50.0, 80.0),
                drag(50.0, 41.0),
                lift(50.0, 41.0),
            ];
            assert!(play(rows().into(), &there_and_back).is_empty());

            // A finger that wobbles is still a tap.
            let wobble =
                [press(50.0, 40.0), drag(52.0, 42.0), lift(52.0, 42.0)];
            assert_eq!(play(rows().into(), &wobble), [Msg::Row(1)]);
        }

        #[test]
        fn a_row_does_not_take_the_drag_from_a_tile_view() {
            use crate::extra_widgets::tile_view;

            let view = || -> Element<'static, Msg, iced_widget::Theme, R> {
                tile_view(0, Msg::Page)
                    .push(rows())
                    .push(text("page"))
                    .into()
            };
            let swipe = [
                press(100.0, 40.0),
                drag(80.0, 40.0),
                drag(50.0, 40.0),
                drag(10.0, 40.0),
                lift(10.0, 40.0),
            ];

            // The pages change, and the row is not tapped.
            assert_eq!(play(view(), &swipe), [Msg::Page(1)]);
        }
    }
}
