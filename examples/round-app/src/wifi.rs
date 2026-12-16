//! A Wi-Fi setup screen: a network name and a password typed with the
//! on-screen keyboard.
//!
//! The keyboard is shown while a text input is focused (through
//! `on_focus_change`). With the keyboard up, the form is in the top of the
//! circle. The screen is taller than the circle (a list of nearby networks
//! follows the form): drag it to scroll, which with the keyboard up does
//! not unfocus the input.
//!
//! Enter on the network moves the focus to the password with a widget
//! operation task, and Enter on the password (or Connect) starts a
//! simulated connection: a task that completes after 2 seconds.
use alloc::format;
use alloc::string::String;

use iced_embedded_graphics::core::time::Duration;
use iced_embedded_graphics::core::{Element, Length, Padding, alignment};
use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};
use iced_embedded_graphics::runtime::futures::time;
use iced_embedded_graphics::runtime::widget::operation;
use iced_embedded_graphics::runtime::{Program, Task};
use iced_embedded_graphics::widget::scrollable::{Direction, Scrollbar};
use iced_embedded_graphics::widget::{
    Theme, button, column, scrollable, text, text_input,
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
    /// The network the (simulated) connection succeeded to, if any.
    pub connected: Option<String>,
}

/// How long the simulated connection takes.
pub const CONNECTION_TIME: Duration = Duration::from_secs(2);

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
    /// A network of the [`NEARBY`] list was tapped.
    NetworkSelected(&'static str),
    /// The connection to a network succeeded.
    Connected(String),
}

/// The networks listed under the form, as a scan would find them.
pub const NEARBY: &[&str] = &[
    "home",
    "Office",
    "Café Corner",
    "Library",
    "Neighbor 5G",
    "TP-Link_2.4",
    "Hotel Lobby",
    "Bus Wi-Fi",
];

/// The ids of the text inputs, for widget operations.
const NETWORK: &str = "network";
const PASSWORD: &str = "password";

impl Program for WifiSetup {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NetworkChanged(network) => self.network = network,
            Message::PasswordChanged(password) => self.password = password,
            Message::Focus(focused) => self.keyboard = focused,
            // The keyboard stays up and moves to the password.
            Message::NetworkSubmitted => return operation::focus(PASSWORD),
            Message::NetworkSelected(network) => {
                self.network = String::from(network);
                self.connecting = None;
                self.connected = None;
            }
            Message::Connect => {
                self.keyboard = false;

                if !self.network.is_empty() {
                    let network = self.network.clone();

                    self.connecting = Some(network.clone());
                    self.connected = None;

                    // A stand-in for a real connection: done after a while.
                    return Task::perform(
                        time::sleep(CONNECTION_TIME),
                        move |_| Message::Connected(network),
                    );
                }
            }
            Message::Connected(network) => {
                // Ignore a late answer for a network no longer selected.
                if self.connecting.as_ref() == Some(&network) {
                    self.connecting = None;
                    self.connected = Some(network);
                }
            }
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let network = text_input("Network", &self.network)
            .id(NETWORK)
            .on_input(Message::NetworkChanged)
            .on_submit(Message::NetworkSubmitted)
            .width(150);
        let password = text_input("Password", &self.password)
            .id(PASSWORD)
            .secure(true)
            .on_input(Message::PasswordChanged)
            .on_submit(Message::Connect)
            .width(150);

        let status = match (&self.connecting, &self.connected) {
            (Some(network), _) => format!("Connecting to {network}…"),
            (None, Some(network)) => format!("Connected to {network}"),
            (None, None) => String::from("Tap a field to type"),
        };

        let nearby = column(NEARBY.iter().map(|&name| {
            button(text(name).size(14))
                .width(150)
                .style(button::secondary)
                .on_press(Message::NetworkSelected(name))
                .into()
        }))
        .spacing(4);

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
            text("Nearby networks").size(12),
            nearby,
        ]
        .spacing(if self.keyboard { 4 } else { 6 })
        // Room at the ends, where the circle is narrow, so the first and
        // last items can be scrolled to its middle.
        .padding(
            Padding {
                bottom: 80.0,
                ..Padding::ZERO
            }
            .top(if self.keyboard { 8.0 } else { 24.0 }),
        )
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Center);

        // Taller than the screen: drag it to scroll (with the keyboard up,
        // without unfocusing the input). The scrollbar would be outside
        // the circle.
        let content = scrollable(form)
            .direction(Direction::Vertical(Scrollbar::hidden()))
            .width(Length::Fill)
            .height(Length::Fill);

        keyboard(content)
            .shape(Shape::Round)
            // The list is made of buttons, which would stop a drag that
            // starts on them from scrolling.
            .drag_to_scroll(true)
            .visible(self.keyboard)
            .on_focus_change(Message::Focus)
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}
