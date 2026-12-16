//! A thermostat UI running on the `embedded-graphics` SDL simulator, as it
//! would on a 320×240 RGB565 display.
//!
//! ```sh
//! cargo run -p simulator
//! ```
//!
//! Click and drag with the mouse; click the room name to type it with the
//! on-screen keyboard. Close the window or press Escape to quit.
//! The display is presented in 16-row strips with damage tracking, like on
//! a microcontroller.
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::sdl2::{Keycode, MouseButton};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::{
    Element, Event, Length, Point as IPoint, Radians, Rectangle, Size as ISize,
    alignment, clipboard, mouse, text,
};
use iced_embedded_graphics::extra_widgets::keyboard::keyboard;
use iced_embedded_graphics::runtime::{Instance, Program, Task};
use iced_embedded_graphics::widget::canvas::{
    self, Cache, Frame, Path, Stroke,
};
use iced_embedded_graphics::widget::{
    Theme, button, checkbox, column, container, progress_bar, row, slider,
    text_input, toggler,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const STRIP_ROWS: usize = 16;

type R = Renderer<Rgb565>;

struct Thermostat {
    room: String,
    keyboard: bool,
    target: f32,
    heating: bool,
    eco: bool,
    gauge: Cache<R>,
}

#[derive(Debug, Clone)]
enum Message {
    RoomChanged(String),
    Keyboard(bool),
    TargetChanged(f32),
    HeatingToggled(bool),
    EcoToggled(bool),
    Reset,
}

impl Program for Thermostat {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RoomChanged(room) => self.room = room,
            Message::Keyboard(visible) => self.keyboard = visible,
            Message::TargetChanged(target) => {
                self.target = target;
                self.gauge.clear();
            }
            Message::HeatingToggled(heating) => self.heating = heating,
            Message::EcoToggled(eco) => self.eco = eco,
            Message::Reset => {
                self.target = 21.0;
                self.gauge.clear();
            }
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let controls = column![
            text_input("Room name", &self.room)
                .on_input(Message::RoomChanged)
                .on_submit(Message::Keyboard(false)),
            iced_embedded_graphics::widget::text!(
                "Target {:.1}°C",
                self.target
            )
            .size(16),
            slider(10.0..=30.0, self.target, Message::TargetChanged)
                .step(0.5_f32),
            progress_bar(10.0..=30.0, self.target).girth(8),
            toggler(self.heating)
                .label("Heating")
                .on_toggle(Message::HeatingToggled),
            checkbox(self.eco)
                .label("Eco mode")
                .on_toggle(Message::EcoToggled),
            button("Reset").on_press(Message::Reset),
        ]
        .spacing(10)
        .width(Length::Fill);

        let screen = container(
            row![
                controls,
                canvas::Canvas::new(self)
                    .width(Length::Fixed(130.0))
                    .height(Length::Fill),
            ]
            .spacing(10),
        )
        .padding(10);

        // Shown while the room name is focused; Enter or the hide key
        // closes it.
        keyboard(screen)
            .visible(self.keyboard)
            .on_focus_change(Message::Keyboard)
            .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

impl canvas::Program<Message, Theme, R> for Thermostat {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &R,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<R>> {
        let palette = theme.extended_palette();

        let gauge =
            self.gauge
                .draw(renderer, bounds.size(), |frame: &mut Frame<R>| {
                    let center = frame.center();
                    let radius = frame.width().min(frame.height()) / 2.0 - 6.0;
                    let pi = std::f32::consts::PI;
                    let value = (self.target - 10.0) / 20.0;
                    let arc = |end: f32| {
                        Path::new(|p| {
                            p.arc(canvas::path::Arc {
                                center,
                                radius,
                                start_angle: Radians(pi * 0.75),
                                end_angle: Radians(pi * (0.75 + 1.5 * end)),
                            });
                        })
                    };

                    frame.stroke(
                        &arc(1.0),
                        Stroke::default()
                            .with_color(palette.background.strong.color)
                            .with_width(8.0),
                    );
                    frame.stroke(
                        &arc(value),
                        Stroke::default()
                            .with_color(palette.primary.base.color)
                            .with_width(8.0)
                            .with_line_cap(canvas::LineCap::Round),
                    );
                    frame.fill_text(canvas::Text {
                        content: format!("{:.1}", self.target),
                        position: center,
                        color: palette.background.base.text,
                        size: 20.0.into(),
                        align_x: text::Alignment::Center,
                        align_y: alignment::Vertical::Center,
                        ..canvas::Text::default()
                    });
                });

        vec![gauge]
    }
}

fn main() {
    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(WIDTH, HEIGHT));
    let mut window = Window::new(
        "iced-embedded-graphics",
        &OutputSettingsBuilder::new().scale(2).build(),
    );

    let mut renderer = R::new();
    let mut instance = Instance::new(
        Thermostat {
            room: String::from("Living room"),
            keyboard: false,
            target: 21.0,
            heating: true,
            eco: false,
            gauge: Cache::new(),
        },
        ISize::new(WIDTH as f32, HEIGHT as f32),
    );
    let mut buffer = vec![Rgb565::BLACK; WIDTH as usize * STRIP_ROWS];

    loop {
        window.update(&display);

        for event in window.events() {
            let event = match event {
                SimulatorEvent::Quit
                | SimulatorEvent::KeyDown {
                    keycode: Keycode::Escape,
                    ..
                } => return,
                SimulatorEvent::MouseMove { point } => {
                    mouse::Event::CursorMoved {
                        position: IPoint::new(point.x as f32, point.y as f32),
                    }
                }
                SimulatorEvent::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    ..
                } => mouse::Event::ButtonPressed(mouse::Button::Left),
                SimulatorEvent::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => mouse::Event::ButtonReleased(mouse::Button::Left),
                _ => continue,
            };

            instance.queue_event(Event::Mouse(event));
        }

        let _ = instance.update(&mut renderer, &mut clipboard::Null);

        let now = Instant::now();

        if instance.is_redraw_needed(now) {
            instance.redraw(now, &mut renderer, &mut clipboard::Null);

            let _ = renderer
                .present_damaged(
                    &mut display,
                    &mut buffer,
                    instance.background_color(),
                )
                .expect("the simulator display cannot fail");
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}
