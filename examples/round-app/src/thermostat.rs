//! A thermostat: a gauge along the rim shows the target temperature; drag
//! it with a finger to change the value. The centre shows the value in Fira
//! Sans 32 px, `−`/`+` buttons and a heating toggler, all inside the circle.
use iced_embedded_graphics::core::time::{Duration, Instant};
use iced_embedded_graphics::core::{
    Background, Color, Degrees, Element, Gradient, Length, Padding, alignment,
    gradient,
};
use iced_embedded_graphics::extra_widgets::arc;
use iced_embedded_graphics::runtime::futures::{Subscription, time};
use iced_embedded_graphics::runtime::{Program, Task};
use iced_embedded_graphics::widget::{
    Theme, button, center, column, container, row, stack, text, toggler,
};

use crate::R;

/// The lowest target temperature.
pub const MIN: f32 = 10.0;
/// The highest target temperature.
pub const MAX: f32 = 30.0;
/// The radius of the middle of the gauge's track.
const RADIUS: f32 = 108.0;
/// The thickness of the track.
const THICKNESS: f32 = 10.0;
/// The labels of the ends of the gauge are this far inside the track.
const LABEL_INSET: f32 = 22.0;

/// The thermostat.
pub struct Thermostat {
    /// The target temperature, in °C.
    pub target: f32,
    /// Whether heating is on.
    pub heating: bool,
    /// The (simulated) room temperature, in °C.
    pub room: f32,
}

impl Default for Thermostat {
    fn default() -> Self {
        Self {
            target: 21.0,
            heating: true,
            room: 18.0,
        }
    }
}

/// The messages of the [`Thermostat`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Message {
    /// The target was set (by dragging the gauge).
    TargetChanged(f32),
    /// The `−` button was pressed.
    Decrease,
    /// The `+` button was pressed.
    Increase,
    /// Heating was toggled.
    HeatingToggled(bool),
    /// A second went by (from the [`time::every`] subscription).
    Tick(Instant),
}

/// The temperature the room cools down to without heating.
const OUTSIDE: f32 = 16.0;

impl Thermostat {
    fn set_target(&mut self, target: f32) {
        self.target = libm::roundf(target.clamp(MIN, MAX) * 2.0) / 2.0;
    }
}

impl Program for Thermostat {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TargetChanged(target) => self.set_target(target),
            Message::Decrease => self.set_target(self.target - 0.5),
            Message::Increase => self.set_target(self.target + 0.5),
            Message::HeatingToggled(heating) => self.heating = heating,
            Message::Tick(_now) => {
                // The room warms up towards the target while heating and
                // cools down otherwise, a tenth of a degree per second.
                let goal = if self.heating { self.target } else { OUTSIDE };
                let step = (goal - self.room).clamp(-0.1, 0.1);

                self.room = libm::roundf((self.room + step) * 10.0) / 10.0;
            }
        }

        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        time::every(Duration::from_secs(1)).map(Message::Tick)
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let step = |label| {
            button(text(label).size(20).center().width(Length::Fill)).width(48)
        };

        // Tenths as integers: formatting floats takes a lot of code, and
        // this runs on every frame.
        let (target, target_tenths) = tenths(self.target);
        let (room, room_tenths) = tenths(self.room);

        let controls = column![
            text!("{target}.{target_tenths}°").size(32),
            text!(
                "Room {room}.{room_tenths}° · {}",
                if self.heating { "Heating" } else { "Off" }
            )
            .size(14),
            row![
                step("−").on_press(Message::Decrease),
                step("+").on_press(Message::Increase),
            ]
            .spacing(12),
            toggler(self.heating).on_toggle(Message::HeatingToggled),
        ]
        .spacing(8)
        .align_x(alignment::Horizontal::Center);

        let heating = self.heating;

        // The track along the rim; its knob is dragged in steps of 0.5°.
        let gauge = arc(MIN..=MAX, self.target)
            .on_change(Message::TargetChanged)
            .step(0.5)
            .thickness(THICKNESS)
            .size(2.0 * RADIUS + THICKNESS + 6.0)
            .style(move |theme: &Theme, _status| {
                let palette = theme.extended_palette();

                arc::Style {
                    track: palette.background.strong.color,
                    indicator: if heating {
                        Color::from_rgb8(0xff, 0x8a, 0x3d)
                    } else {
                        palette.primary.base.color
                    },
                    knob: Color::WHITE,
                }
            });

        container(stack![center(gauge), ends(), center(controls)])
            .style(move |_| container::Style {
                background: Some(background(heating)),
                ..container::Style::default()
            })
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

/// The whole part and the tenths of a (positive) temperature.
fn tenths(value: f32) -> (i32, i32) {
    let tenths = libm::roundf(value * 10.0) as i32;

    (tenths / 10, tenths % 10)
}

/// A vertical gradient behind everything: warm while heating, cool when
/// off. Vertical gradients are drawn a row at a time, so they cost about as
/// much as a solid color.
fn background(heating: bool) -> Background {
    let (top, bottom) = if heating {
        (
            Color::from_rgb8(0x5a, 0x24, 0x10),
            Color::from_rgb8(0x12, 0x0c, 0x10),
        )
    } else {
        (
            Color::from_rgb8(0x14, 0x2a, 0x4a),
            Color::from_rgb8(0x0a, 0x0e, 0x16),
        )
    };

    Background::Gradient(Gradient::Linear(
        gradient::Linear::new(Degrees(180.0))
            .add_stop(0.0, top)
            .add_stop(1.0, bottom),
    ))
}

/// The labels of the ends of the gauge: `MIN` at the bottom left, `MAX` at
/// the bottom right, inside the track.
fn ends<'a>() -> Element<'a, Message, Theme, R> {
    const WIDTH: f32 = 32.0;
    const SIZE: f32 = 12.0;

    // The ends of the track are at ±45° below the horizontal.
    let offset = (RADIUS - LABEL_INSET) * core::f32::consts::FRAC_1_SQRT_2;
    let label = |value: f32| {
        text!("{}", value as i32)
            .size(SIZE)
            .width(WIDTH)
            .center()
            .style(|theme: &Theme| text::Style {
                color: Some(theme.extended_palette().background.strong.text),
            })
    };

    container(row![label(MIN), label(MAX)].spacing(2.0 * offset - WIDTH))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(alignment::Horizontal::Center)
        .padding(
            Padding::ZERO.top(crate::SIZE as f32 / 2.0 + offset - SIZE * 0.65),
        )
        .into()
}
