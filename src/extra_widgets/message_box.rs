//! A message box: a modal dialog over the screen with a title, a text and
//! buttons, like LVGL's message box.
//!
//! Put it on top of the screen in a [`stack`](fn@iced_widget::stack) while
//! it is open (a stack is as large as its first layer: make that the whole
//! screen). Its backdrop dims the screen and blocks touches and clicks
//! from reaching what is behind; tapping the backdrop sends
//! [`on_close`](MessageBox::on_close).
//!
//! ```rust
//! # use iced_embedded_graphics::core::Element;
//! # use iced_embedded_graphics::widget::{Theme, stack, text};
//! # type R = iced_embedded_graphics::Renderer<
//! #     iced_embedded_graphics::embedded_graphics::pixelcolor::Rgb565,
//! # >;
//! # #[derive(Debug, Clone)]
//! # enum Message { Delete, Cancel }
//! # struct Files { confirm: bool }
//! # impl Files {
//! # fn view(&self) -> Element<'_, Message, Theme, R> {
//! use iced_embedded_graphics::extra_widgets::message_box;
//!
//! let mut screen = stack![text("Files")];
//!
//! if self.confirm {
//!     screen = screen.push(
//!         message_box("Delete?", "The file will be lost.")
//!             .button("Cancel", Message::Cancel)
//!             .button("Delete", Message::Delete)
//!             .on_close(Message::Cancel),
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
use iced_core::widget::Operation;
use iced_core::widget::tree::{self, Tree};
use iced_core::{
    Background, Border, Clipboard, Color, Element, Event, Font, Layout, Length,
    Rectangle, Shell, Size, Vector, Widget, font, mouse, overlay, renderer,
};
use iced_widget::{Space, button, center, column, container, row, stack, text};

/// Creates a [`MessageBox`] with a title and a text.
pub fn message_box<'a, Message, Theme>(
    title: impl Into<String>,
    text: impl Into<String>,
) -> MessageBox<'a, Message, Theme>
where
    Theme: Catalog,
{
    MessageBox::new(title, text)
}

/// A modal dialog. See the [module documentation](self).
pub struct MessageBox<'a, Message, Theme>
where
    Theme: Catalog,
{
    title: String,
    text: String,
    buttons: Vec<(String, Message)>,
    on_close: Option<Message>,
    width: Length,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme> MessageBox<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// Creates a [`MessageBox`] with a title and a text, 200 wide.
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            buttons: Vec::new(),
            on_close: None,
            width: Length::Fixed(200.0),
            class: Theme::default(),
        }
    }

    /// Adds a button at the bottom, from left to right, that sends
    /// `message`.
    pub fn button(
        mut self,
        label: impl Into<String>,
        message: Message,
    ) -> Self {
        self.buttons.push((label.into(), message));
        self
    }

    /// Sets the message sent when the backdrop around the dialog is
    /// tapped. Without it, only the buttons close the dialog.
    pub fn on_close(mut self, message: Message) -> Self {
        self.on_close = Some(message);
        self
    }

    /// Sets the width of the dialog.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the style of the message box.
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the message box.
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<'a, Message, Theme, Renderer> From<MessageBox<'a, Message, Theme>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: Catalog
        + container::Catalog
        + button::Catalog
        + iced_widget::text::Catalog
        + 'a,
    <Theme as container::Catalog>::Class<'a>:
        From<container::StyleFn<'a, Theme>>,
    Renderer: iced_core::text::Renderer<Font = Font> + 'a,
{
    fn from(message_box: MessageBox<'a, Message, Theme>) -> Self {
        let class = Rc::new(message_box.class);
        let style = {
            let class = Rc::clone(&class);
            move |theme: &Theme| Catalog::style(theme, &class)
        };

        let title = text(message_box.title).font(Font {
            weight: font::Weight::Bold,
            ..Font::DEFAULT
        });
        let buttons =
            row(message_box.buttons.into_iter().map(|(label, message)| {
                button(text(label).center().width(Length::Fill))
                    .on_press(message)
                    .width(Length::Fill)
                    .into()
            }))
            .spacing(8);

        let dialog = container(
            column![title, text(message_box.text), buttons].spacing(10),
        )
        .padding(12)
        .width(message_box.width)
        .style({
            let style = style.clone();
            move |theme: &Theme| {
                let style = style(theme);

                container::Style {
                    background: Some(style.background),
                    border: style.border,
                    text_color: Some(style.text_color),
                    ..container::Style::default()
                }
            }
        });

        let backdrop = container(Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &Theme| container::Style {
                background: Some(style(theme).backdrop.into()),
                ..container::Style::default()
            });

        stack![
            Shield::new(backdrop, message_box.on_close),
            center(Shield::new(dialog, None)),
        ]
        .into()
    }
}

/// Wraps content and keeps the touches and clicks over it from reaching the
/// widgets behind, sending `on_press` when one is not handled by the
/// content.
struct Shield<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    on_press: Option<Message>,
}

impl<'a, Message, Theme, Renderer> Shield<'a, Message, Theme, Renderer> {
    fn new(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        on_press: Option<Message>,
    ) -> Self {
        Self {
            content: content.into(),
            on_press,
        }
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Shield<'_, Message, Theme, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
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
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        );

        if shell.is_event_captured() {
            return;
        }

        let bounds = layout.bounds();
        let over = match pointer(event, cursor) {
            Some(Pointer::Pressed(point) | Pointer::Moved(point)) => {
                bounds.contains(point)
            }
            Some(Pointer::Released(point)) => {
                point.is_some_and(|p| bounds.contains(p))
            }
            None => {
                matches!(
                    event,
                    Event::Mouse(mouse::Event::WheelScrolled { .. })
                ) && cursor.is_over(bounds)
            }
        };

        if !over {
            return;
        }

        if let (Some(Pointer::Pressed(_)), Some(message)) =
            (pointer(event, cursor), &self.on_press)
        {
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
        match self
            .content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
        {
            mouse::Interaction::None
                if self.on_press.is_some()
                    && cursor.is_over(layout.bounds()) =>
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<Shield<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: 'a,
    Renderer: iced_core::Renderer + 'a,
{
    fn from(shield: Shield<'a, Message, Theme, Renderer>) -> Self {
        Element::new(shield)
    }
}

/// The appearance of a [`MessageBox`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color over the screen behind the dialog; usually translucent.
    pub backdrop: Color,
    /// The background of the dialog.
    pub background: Background,
    /// The border of the dialog.
    pub border: Border,
    /// The color of the title and the text.
    pub text_color: Color,
}

/// The theme catalog of a [`MessageBox`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A styling function for a [`MessageBox`].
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

/// The default style of a [`MessageBox`], from the theme's palette.
pub fn default(theme: &iced_widget::Theme) -> Style {
    let palette = theme.extended_palette();

    Style {
        backdrop: Color::BLACK.scale_alpha(0.6),
        background: palette.background.weak.color.into(),
        border: Border {
            radius: 8.0.into(),
            width: 1.0,
            color: palette.background.strong.color,
        },
        text_color: palette.background.weak.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb888;
    use iced_core::touch::{self, Finger};
    use iced_core::{Point, clipboard};
    use iced_runtime::user_interface::{Cache, UserInterface};

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Behind,
        Cancel,
        Delete,
    }

    #[test]
    fn the_backdrop_blocks_taps_and_closes() {
        let mut renderer = crate::Renderer::<Rgb888>::new();
        let screen = button(text("Behind"))
            .on_press(Message::Behind)
            .width(Length::Fill)
            .height(Length::Fill);
        let element: Element<'_, Message, iced_widget::Theme, _> = stack![
            screen,
            message_box("Delete?", "It will be lost.")
                .button("Cancel", Message::Cancel)
                .button("Delete", Message::Delete)
                .on_close(Message::Cancel),
        ]
        .into();
        let mut ui = UserInterface::build(
            element,
            Size::new(240.0, 160.0),
            Cache::default(),
            &mut renderer,
        );

        let mut tap = |x, y| {
            let mut messages = Vec::new();
            let (id, position) = (Finger(0), Point::new(x, y));
            let _ = ui.update(
                &[
                    Event::Touch(touch::Event::FingerPressed { id, position }),
                    Event::Touch(touch::Event::FingerLifted { id, position }),
                ],
                mouse::Cursor::Available(position),
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            messages
        };

        // The backdrop, over the button behind it: closes, never presses it.
        assert_eq!(tap(5.0, 5.0), [Message::Cancel]);
        // The text of the dialog: nothing.
        assert_eq!(tap(120.0, 72.0), []);
        // The dialog's buttons.
        assert_eq!(tap(170.0, 104.0), [Message::Delete]);
        assert_eq!(tap(70.0, 104.0), [Message::Cancel]);
    }
}
