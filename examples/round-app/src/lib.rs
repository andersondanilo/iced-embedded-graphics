//! A thermostat for 240×240 round displays (e.g. the GC9A01 of the
//! ESP32-2424S012), shared by the desktop simulator (`cargo run -p simulator
//! --bin round`) and the firmware in `examples/esp32-2424s012`.
//!
//! - A gauge along the rim shows the target temperature; drag it with a
//!   finger to change the value.
//! - The centre shows the value in Fira Sans 32 px, `−`/`+` buttons and a
//!   heating toggler, all inside the circle.
#![no_std]

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;
use core::f32::consts::PI;

use embedded_graphics::pixelcolor::Rgb565;
use iced_embedded_graphics::core::text::Alignment;
use iced_embedded_graphics::core::{
    Color, Element, Event, Font, Length, Pixels, Point, Rectangle, alignment,
    mouse, touch,
};
use iced_embedded_graphics::fonts::fira_sans;
use iced_embedded_graphics::runtime::Program;
use iced_embedded_graphics::widget::canvas::{
    self, Action, Cache, Frame, Geometry, Path, Stroke,
};
use iced_embedded_graphics::widget::{
    Theme, button, center, column, row, stack, text, toggler,
};
use iced_embedded_graphics::{DefaultFonts, Face, FontProvider, Renderer};

/// The width and height of the display, in pixels.
pub const SIZE: u32 = 240;

/// The renderer: RGB565 with [`RoundFonts`].
pub type R = Renderer<Rgb565, RoundFonts>;

/// The default fonts, plus Fira Sans 32 px for text of 28 px or more.
///
/// Only the sizes referenced here are linked into the firmware.
#[derive(Debug, Clone, Copy, Default)]
pub struct RoundFonts;

impl FontProvider for RoundFonts {
    fn resolve(font: Font, size: Pixels) -> Face {
        if size.0 >= 28.0 && font.family != Font::MONOSPACE.family {
            Face::Gray(&fira_sans::REGULAR_32)
        } else {
            DefaultFonts::resolve(font, size)
        }
    }
}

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
    gauge: Cache<R>,
}

impl Default for Thermostat {
    fn default() -> Self {
        Self {
            target: 21.0,
            heating: true,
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
}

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

    fn update(&mut self, message: Message) {
        match message {
            Message::TargetChanged(target) => self.set_target(target),
            Message::Decrease => self.set_target(self.target - 0.5),
            Message::Increase => self.set_target(self.target + 0.5),
            Message::HeatingToggled(heating) => {
                self.heating = heating;
                self.gauge.clear();
            }
        }
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let step = |label| {
            button(text(label).size(20).center().width(Length::Fill)).width(48)
        };

        let controls = column![
            text!("{:.1}°", self.target).size(32),
            text(if self.heating { "Heating" } else { "Off" }).size(14),
            row![
                step("−").on_press(Message::Decrease),
                step("+").on_press(Message::Increase),
            ]
            .spacing(12),
            toggler(self.heating).on_toggle(Message::HeatingToggled),
        ]
        .spacing(8)
        .align_x(alignment::Horizontal::Center);

        stack![
            canvas::Canvas::new(self)
                .width(Length::Fill)
                .height(Length::Fill),
            center(controls),
        ]
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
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
