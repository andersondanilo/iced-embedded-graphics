//! A Wi-Fi setup screen: a network name and a password typed with the
//! on-screen keyboard.
//!
//! The keyboard is shown while a text input is focused (through
//! `on_focus_change`). With the keyboard up, the form is in the top of the
//! circle and scrolls by dragging it, without unfocusing the input. Enter on
//! the network hides the keyboard and Enter on the password connects.
use alloc::format;
use alloc::string::String;

use iced_embedded_graphics::core::{Element, Length, alignment};
use iced_embedded_graphics::keyboard::{Shape, keyboard};
use iced_embedded_graphics::runtime::Program;
use iced_embedded_graphics::widget::scrollable::{Direction, Scrollbar};
use iced_embedded_graphics::widget::{
    Theme, button, column, container, scrollable, text, text_input,
};

use crate::R;

/// The Wi-Fi setup screen.
#[derive(Debug, Default)]
pub struct WifiSetup {
    /// The network name.
    pub network: String,
    /// The password.
    pub password: String,
    /// Whether the keyboard is shown.
    pub keyboard: bool,
    /// The network a connection was requested to, if any.
    pub connecting: Option<String>,
}

/// The messages of the [`WifiSetup`].
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// The network name was edited.
    NetworkChanged(String),
    /// The password was edited.
    PasswordChanged(String),
    /// A text input gained (`true`) or lost (`false`) the focus.
    Focus(bool),
    /// Enter was pressed in the network name.
    NetworkSubmitted,
    /// Connect was pressed (or Enter in the password).
    Connect,
}

impl Program for WifiSetup {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) {
        match message {
            Message::NetworkChanged(network) => self.network = network,
            Message::PasswordChanged(password) => self.password = password,
            Message::Focus(focused) => self.keyboard = focused,
            Message::NetworkSubmitted => self.keyboard = false,
            Message::Connect => {
                self.keyboard = false;

                if !self.network.is_empty() {
                    self.connecting = Some(self.network.clone());
                }
            }
        }
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let network = text_input("Network", &self.network)
            .on_input(Message::NetworkChanged)
            .on_submit(Message::NetworkSubmitted)
            .width(150);
        let password = text_input("Password", &self.password)
            .secure(true)
            .on_input(Message::PasswordChanged)
            .on_submit(Message::Connect)
            .width(150);

        let status = match &self.connecting {
            Some(network) => format!("Connecting to {network}…"),
            None => String::from("Tap a field to type"),
        };

        let form = column![
            text("Wi-Fi").size(20),
            network,
            password,
            button(text("Connect").center().width(Length::Fill))
                .width(150)
                .on_press_maybe(
                    (!self.network.is_empty()).then_some(Message::Connect),
                ),
            text(status).size(12),
        ]
        .spacing(if self.keyboard { 4 } else { 6 })
        .padding([8, 0])
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Center);

        // With the keyboard up only the top 106 px are left: the form
        // scrolls by dragging it. The scrollbar would be outside the circle.
        let content = container(
            scrollable(form)
                .direction(Direction::Vertical(Scrollbar::hidden()))
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(alignment::Vertical::Center);

        keyboard(content)
            .shape(Shape::Round)
            .visible(self.keyboard)
            .on_focus_change(Message::Focus)
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}
