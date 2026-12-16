//! A thermostat: a gauge along the rim shows the target temperature; drag
//! it with a finger to change the value. The centre shows the value in Fira
//! Sans 32 px, `−`/`+` buttons and a heating toggler, all inside the circle.
use alloc::vec;
use alloc::vec::Vec;
use core::f32::consts::PI;

use iced_embedded_graphics::core::text::Alignment;
use iced_embedded_graphics::core::time::{Duration, Instant};
use iced_embedded_graphics::core::{
    Background, Color, Degrees, Element, Event, Gradient, Length, Point,
    Rectangle, alignment, gradient, mouse, touch,
};
use iced_embedded_graphics::runtime::futures::{Subscription, time};
use iced_embedded_graphics::runtime::{Program, Task};
use iced_embedded_graphics::widget::canvas::{
    self, Action, Cache, Frame, Geometry, Path, Stroke,
};
use iced_embedded_graphics::widget::{
    Theme, button, center, column, container, row, stack, text, toggler,
};

use crate::R;

/// The lowest target temperature.
pub const MIN: f32 = 10.0;
/// The highest target temperature.
pub const MAX: f32 = 30.0;
/// The gauge starts at the bottom left...
const START: f32 = 0.75 * PI;
/// ...and sweeps three quarters of a turn, clockwise.
const SWEEP: f32 = 1.5 * PI;

/// The thermostat.
pub struct Thermostat {
    /// The target temperature, in °C.
    pub target: f32,
    /// Whether heating is on.
    pub heating: bool,
    /// The (simulated) room temperature, in °C.
    pub room: f32,
    gauge: Cache<R>,
}

impl Default for Thermostat {
    fn default() -> Self {
        Self {
            target: 21.0,
            heating: true,
            room: 18.0,
            gauge: Cache::new(),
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
        let target = libm::roundf(target.clamp(MIN, MAX) * 2.0) / 2.0;

        if target != self.target {
            self.target = target;
            self.gauge.clear();
        }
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
            Message::HeatingToggled(heating) => {
                self.heating = heating;
                self.gauge.clear();
            }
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

        let controls = column![
            text!("{:.1}°", self.target).size(32),
            text!(
                "Room {:.1}° · {}",
                self.room,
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

        container(stack![
            canvas::Canvas::new(self)
                .width(Length::Fill)
                .height(Length::Fill),
            center(controls),
        ])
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

/// Whether the gauge is being dragged.
#[derive(Debug, Default)]
pub struct Drag(bool);

impl canvas::Program<Message, Theme, R> for Thermostat {
    type State = Drag;

    fn update(
        &self,
        drag: &mut Drag,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let pressed = matches!(
            event,
            Event::Touch(touch::Event::FingerPressed { .. })
                | Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left
                ))
        );
        let moved = matches!(
            event,
            Event::Touch(touch::Event::FingerMoved { .. })
                | Event::Mouse(mouse::Event::CursorMoved { .. })
        );
        let released = matches!(
            event,
            Event::Touch(
                touch::Event::FingerLifted { .. }
                    | touch::Event::FingerLost { .. }
            ) | Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
        );

        if released {
            let was_dragging = drag.0;
            drag.0 = false;
            return was_dragging.then(Action::capture);
        }

        let position = cursor.position_in(bounds)?;
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let (dx, dy) = (position.x - center.x, position.y - center.y);
        let distance = libm::sqrtf(dx * dx + dy * dy);
        let radius = bounds.width.min(bounds.height) / 2.0;

        if pressed && distance > radius - 36.0 {
            drag.0 = true;
        } else if !(moved && drag.0) {
            return None;
        }

        let fraction = gauge_fraction(libm::atan2f(dy, dx));
        let target = MIN + fraction * (MAX - MIN);

        Some(Action::publish(Message::TargetChanged(target)).and_capture())
    }

    fn draw(
        &self,
        _drag: &Drag,
        renderer: &R,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<R>> {
        let palette = theme.extended_palette();
        let fraction = (self.target - MIN) / (MAX - MIN);
        let accent = if self.heating {
            Color::from_rgb8(0xff, 0x8a, 0x3d)
        } else {
            palette.primary.base.color
        };

        let gauge =
            self.gauge
                .draw(renderer, bounds.size(), |frame: &mut Frame<R>| {
                    let center = frame.center();
                    let radius = frame.width().min(frame.height()) / 2.0 - 12.0;
                    let arc = |to: f32| arc(center, radius, to);

                    frame.stroke(
                        &arc(1.0),
                        Stroke::default()
                            .with_color(palette.background.strong.color)
                            .with_width(10.0)
                            .with_line_cap(canvas::LineCap::Round),
                    );
                    frame.stroke(
                        &arc(fraction),
                        Stroke::default()
                            .with_color(accent)
                            .with_width(10.0)
                            .with_line_cap(canvas::LineCap::Round),
                    );

                    let angle = START + SWEEP * fraction;
                    let knob = Point::new(
                        center.x + radius * libm::cosf(angle),
                        center.y + radius * libm::sinf(angle),
                    );
                    frame.fill(&Path::circle(knob, 9.0), Color::WHITE);

                    for value in [MIN, MAX] {
                        let angle = START + SWEEP * (value - MIN) / (MAX - MIN);
                        let label = Point::new(
                            center.x + (radius - 22.0) * libm::cosf(angle),
                            center.y + (radius - 22.0) * libm::sinf(angle),
                        );

                        frame.fill_text(canvas::Text {
                            content: alloc::format!("{value:.0}"),
                            position: label,
                            color: palette.background.strong.text,
                            size: 12.0.into(),
                            align_x: Alignment::Center,
                            align_y: alignment::Vertical::Center,
                            ..canvas::Text::default()
                        });
                    }
                });

        vec![gauge]
    }
}

/// Builds the gauge arc from its start to the fraction `to` of the sweep.
///
/// The vertices sit at fixed angles (every [`ARC_STEP`]) plus the exact end,
/// so when the value changes only the end of the arc moves. An arc built
/// with `Path::arc` is split into equal parts, which moves every vertex and
/// makes damage tracking resend every strip the arc crosses.
fn arc(center: Point, radius: f32, to: f32) -> Path {
    let end = START + SWEEP * to.clamp(0.0, 1.0);
    let at = |angle: f32| {
        Point::new(
            center.x + radius * libm::cosf(angle),
            center.y + radius * libm::sinf(angle),
        )
    };

    Path::new(|p| {
        p.move_to(at(START));

        let mut angle = START + ARC_STEP;

        while angle < end {
            p.line_to(at(angle));
            angle += ARC_STEP;
        }

        p.line_to(at(end));
    })
}

/// The angle between the vertices of the gauge arc (6°): at a 108 px radius
/// the chords stay within 0.15 px of the circle.
const ARC_STEP: f32 = PI / 30.0;

/// Maps an angle (radians, `atan2` convention with y down) to the position
/// along the gauge, from 0 to 1. Angles in the gap at the bottom snap to the
/// closest end.
pub fn gauge_fraction(angle: f32) -> f32 {
    let mut offset = angle - START;

    while offset < 0.0 {
        offset += 2.0 * PI;
    }
    while offset >= 2.0 * PI {
        offset -= 2.0 * PI;
    }

    if offset <= SWEEP {
        offset / SWEEP
    } else if offset < SWEEP + (2.0 * PI - SWEEP) / 2.0 {
        1.0
    } else {
        0.0
    }
}
