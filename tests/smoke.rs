//! Drives a small application through `iced_runtime::Instance` and checks
//! that it draws something.
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::SimulatorDisplay;
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::{Element, Size, clipboard};
use iced_embedded_graphics::runtime::{Instance, Program, Task};
use iced_embedded_graphics::widget::{Theme, button, checkbox, column, text};

struct App {
    checked: bool,
}

#[derive(Debug, Clone)]
enum Message {
    Toggled(bool),
    Pressed,
}

impl Program for App {
    type Message = Message;
    type Theme = Theme;
    type Renderer = Renderer<Rgb888>;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Toggled(checked) => self.checked = checked,
            Message::Pressed => {}
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, Renderer<Rgb888>> {
        column![
            text("Hello, iced!"),
            checkbox(self.checked)
                .label("Check")
                .on_toggle(Message::Toggled),
            button("Press").on_press(Message::Pressed),
        ]
        .spacing(8)
        .padding(8)
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

#[test]
fn draws_an_application() {
    let mut renderer = Renderer::<Rgb888>::new();
    let mut instance =
        Instance::new(App { checked: true }, Size::new(160.0, 120.0));

    instance.redraw(
        iced_embedded_graphics::core::time::Instant::ZERO,
        &mut renderer,
        &mut clipboard::Null,
    );

    assert!(renderer.primitive_count() > 3, "{renderer:?}");

    let mut display = SimulatorDisplay::<Rgb888>::new(
        embedded_graphics::geometry::Size::new(160, 120),
    );
    let mut buffer = vec![Rgb888::BLACK; 160 * 10];
    renderer
        .present(&mut display, &mut buffer, instance.background_color())
        .unwrap();

    let background: Rgb888 = display.get_pixel(Point::new(159, 119));
    let painted = display
        .bounding_box()
        .points()
        .filter(|p| display.get_pixel(*p) != background)
        .count();

    assert!(painted > 200, "only {painted} pixels painted");
}
