//! Golden image tests: render widget scenes and compare them with the PNG
//! snapshots in `tests/snapshots`.
//!
//! Run with `BLESS=1` to (re)generate the snapshots; look at them before
//! committing. On a mismatch, the actual image is written to
//! `target/golden/<name>.png`.
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::renderer::Style;
use iced_embedded_graphics::core::text::Alignment;
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::touch::{self, Finger};
use iced_embedded_graphics::core::widget::operation::focusable;
use iced_embedded_graphics::core::{
    Background, Border, Color, Degrees, Element, Event, Font, Gradient, Length,
    Point as IPoint, Radians, Rectangle, Size as ISize, alignment, clipboard,
    font, gradient, mouse, window,
};
use iced_embedded_graphics::extra_widgets::arc::{Mode, arc};
use iced_embedded_graphics::extra_widgets::chart::Kind;
use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};
use iced_embedded_graphics::extra_widgets::{
    chart, gauge, led, roller, spinner,
};
use iced_embedded_graphics::runtime::user_interface::Cache;
use iced_embedded_graphics::runtime::{Instance, Program, Task, UserInterface};
use iced_embedded_graphics::widget::canvas::{
    self, Frame, Geometry, LineDash, Path, Stroke, path::Arc,
};
use iced_embedded_graphics::widget::{
    Theme, button, center, checkbox, column, container, pick_list,
    progress_bar, radio, rich_text, row, scrollable, slider, span, stack, text,
    text_input, toggler,
};

use std::path::PathBuf;

type R = Renderer<Rgb888>;

#[derive(Debug, Clone)]
enum Message {
    Nop,
}

/// Lays out, updates (with a redraw request, so widgets compute their
/// status) and draws a view, then presents it in strips.
fn render(
    view: Element<'_, Message, Theme, R>,
    theme: &Theme,
    width: u32,
    height: u32,
) -> SimulatorDisplay<Rgb888> {
    render_at(view, theme, width, height, &[Instant::ZERO])
}

/// Like [`render`], with a redraw request at each of `frames` (for
/// animations).
fn render_at(
    view: Element<'_, Message, Theme, R>,
    theme: &Theme,
    width: u32,
    height: u32,
    frames: &[Instant],
) -> SimulatorDisplay<Rgb888> {
    let mut renderer = R::new();
    let mut interface = UserInterface::build(
        view,
        ISize::new(width as f32, height as f32),
        Cache::default(),
        &mut renderer,
    );

    let mut messages = Vec::new();
    let events: Vec<Event> = frames
        .iter()
        .map(|&now| Event::Window(window::Event::RedrawRequested(now)))
        .collect();
    let _ = interface.update(
        &events,
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );

    let palette = theme.palette();
    interface.draw(
        &mut renderer,
        theme,
        &Style {
            text_color: palette.text,
        },
        mouse::Cursor::Unavailable,
    );

    let mut display = SimulatorDisplay::new(Size::new(width, height));
    // 16 rows per strip, like a small embedded strip buffer.
    let mut buffer = vec![Rgb888::BLACK; width as usize * 16];
    renderer
        .present(&mut display, &mut buffer, palette.background)
        .unwrap();

    display
}

fn assert_snapshot(name: &str, display: &SimulatorDisplay<Rgb888>) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let expected = root.join("tests/snapshots").join(format!("{name}.png"));
    let settings = OutputSettingsBuilder::new().build();

    if std::env::var_os("BLESS").is_some() || !expected.exists() {
        std::fs::create_dir_all(expected.parent().unwrap()).unwrap();
        display
            .to_rgb_output_image(&settings)
            .save_png(&expected)
            .unwrap();
        return;
    }

    let reference = SimulatorDisplay::<Rgb888>::load_png(&expected).unwrap();

    if reference.diff(display).is_some() {
        let actual = root.join("target/golden").join(format!("{name}.png"));
        std::fs::create_dir_all(actual.parent().unwrap()).unwrap();
        display
            .to_rgb_output_image(&settings)
            .save_png(&actual)
            .unwrap();

        panic!(
            "{name} differs from {}; actual image written to {}",
            expected.display(),
            actual.display()
        );
    }
}

fn widgets<'a>() -> Element<'a, Message, Theme, R> {
    column![
        text("Widgets").size(20),
        row![
            button("OK").on_press(Message::Nop),
            button("Off"),
            checkbox(true).label("On").on_toggle(|_| Message::Nop),
            checkbox(false).label("Off").on_toggle(|_| Message::Nop),
        ]
        .spacing(6)
        .align_y(alignment::Vertical::Center),
        row![
            radio("A", 1, Some(1), |_| Message::Nop),
            radio("B", 2, Some(1), |_| Message::Nop),
            toggler(true).on_toggle(|_| Message::Nop),
            toggler(false).on_toggle(|_| Message::Nop),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
        slider(0.0..=100.0, 30.0, |_| Message::Nop),
        progress_bar(0.0..=100.0, 70.0),
        text_input("Placeholder", "").on_input(|_| Message::Nop),
        text_input("", "Hello").on_input(|_| Message::Nop),
        pick_list(["One", "Two"], Some("One"), |_| Message::Nop),
    ]
    .spacing(6)
    .padding(6)
    .into()
}

#[test]
fn widgets_dark() {
    assert_snapshot("widgets_dark", &render(widgets(), &Theme::Dark, 240, 260));
}

#[test]
fn widgets_light() {
    assert_snapshot(
        "widgets_light",
        &render(widgets(), &Theme::Light, 240, 260),
    );
}

#[test]
fn text_layout() {
    let view = column![
        text("Word wrapping keeps words together on small screens.").size(13),
        text("Centered\ntext").size(16).width(Length::Fill).center(),
        text("Right").width(Length::Fill).align_x(Alignment::Right),
        text("Bold heading").size(16).font(Font {
            weight: font::Weight::Bold,
            ..Font::DEFAULT
        }),
        rich_text([
            span::<(), Font>("rich "),
            span("red").color(Color::from_rgb8(255, 80, 80)),
            span(" and "),
            span("underlined").underline(true),
            span(" text, °C ñ é"),
        ])
        .size(13),
        text("tiny 12 px text").size(10),
        text("monospace 7x13").font(Font::MONOSPACE).size(13),
        text("big 24 px").size(24),
    ]
    .spacing(4)
    .padding(4);

    assert_snapshot(
        "text_layout",
        &render(view.into(), &Theme::Dark, 200, 250),
    );
}

#[test]
fn scrollable_clips_and_translates() {
    let content = column((0..12).map(|i| {
        container(text(format!("Row {i}")))
            .padding(2)
            .width(Length::Fill)
            .into()
    }));

    let view = container(scrollable(content).height(80))
        .padding(10)
        .style(container::bordered_box);

    assert_snapshot(
        "scrollable",
        &render(view.into(), &Theme::Light, 140, 100),
    );
}

struct Gauge {
    value: f32,
}

impl canvas::Program<Message, Theme, R> for Gauge {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &R,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<R>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = frame.center();
        let radius = frame.height().min(frame.width()) / 2.0 - 6.0;
        let pi = std::f32::consts::PI;

        frame.fill(
            &Path::circle(center, radius - 10.0),
            Color::from_rgb8(30, 60, 120),
        );

        frame.stroke(
            &Path::new(|p| {
                p.arc(Arc {
                    center,
                    radius,
                    start_angle: Radians(pi * 0.75),
                    end_angle: Radians(pi * 2.25),
                });
            }),
            Stroke::default()
                .with_color(Color::from_rgb8(90, 90, 90))
                .with_width(6.0),
        );

        frame.stroke(
            &Path::new(|p| {
                p.arc(Arc {
                    center,
                    radius,
                    start_angle: Radians(pi * 0.75),
                    end_angle: Radians(pi * (0.75 + 1.5 * self.value)),
                });
            }),
            Stroke::default()
                .with_color(Color::from_rgb8(255, 160, 0))
                .with_width(6.0)
                .with_line_cap(canvas::LineCap::Round),
        );

        frame.with_save(|frame| {
            frame.translate(center - IPoint::ORIGIN);
            frame.rotate(Radians(pi * (0.75 + 1.5 * self.value)));
            frame.fill(
                &Path::new(|p| {
                    p.move_to(IPoint::new(0.0, -3.0));
                    p.line_to(IPoint::new(radius - 14.0, 0.0));
                    p.line_to(IPoint::new(0.0, 3.0));
                    p.close();
                }),
                Color::WHITE,
            );
        });

        frame.stroke(
            &Path::line(
                IPoint::new(4.0, frame.height() - 4.0),
                IPoint::new(frame.width() - 4.0, frame.height() - 4.0),
            ),
            Stroke {
                line_dash: LineDash {
                    segments: &[6.0, 4.0],
                    offset: 0,
                },
                ..Stroke::default().with_color(Color::WHITE).with_width(2.0)
            },
        );

        frame.fill_rectangle(
            IPoint::new(4.0, 4.0),
            ISize::new(30.0, 20.0),
            Color::from_rgba(1.0, 0.0, 0.0, 0.5),
        );

        frame.fill_text(canvas::Text {
            content: format!("{:.0}%", self.value * 100.0),
            position: center,
            color: Color::WHITE,
            size: 16.0.into(),
            align_x: Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..canvas::Text::default()
        });

        vec![frame.into_geometry()]
    }
}

#[test]
fn canvas_gauge() {
    let view = canvas::Canvas::new(Gauge { value: 0.6 })
        .width(Length::Fill)
        .height(Length::Fill);

    assert_snapshot(
        "canvas_gauge",
        &render(view.into(), &Theme::Dark, 160, 140),
    );
}

/// A text input over an on-screen keyboard.
struct KeyboardScene {
    shape: Shape,
    theme: Theme,
}

impl Program for KeyboardScene {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, _message: Message) -> Task<Message> {
        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        keyboard(center(
            text_input("Name", "Café")
                .id("name")
                .width(160)
                .on_input(|_| Message::Nop),
        ))
        .shape(self.shape)
        .visible(true)
        .into()
    }

    fn theme(&self) -> Theme {
        self.theme.clone()
    }
}

/// Focuses the input, taps the given points, then presents a frame.
fn render_keyboard(
    shape: Shape,
    theme: Theme,
    width: u32,
    height: u32,
    taps: &[(f32, f32)],
) -> SimulatorDisplay<Rgb888> {
    let mut renderer = R::new();
    let mut instance = Instance::new(
        KeyboardScene { shape, theme },
        ISize::new(width as f32, height as f32),
    );

    instance.operate(&mut renderer, &mut focusable::focus("name".into()));

    for &(x, y) in taps {
        let (id, position) = (Finger(0), IPoint::new(x, y));

        instance.queue_event(Event::Touch(touch::Event::FingerPressed {
            id,
            position,
        }));
        instance.queue_event(Event::Touch(touch::Event::FingerLifted {
            id,
            position,
        }));
        let _ = instance.update(&mut renderer, &mut clipboard::Null);
    }

    instance.redraw(Instant::ZERO, &mut renderer, &mut clipboard::Null);

    let mut display = SimulatorDisplay::new(Size::new(width, height));
    let mut buffer = vec![Rgb888::BLACK; width as usize * 16];
    renderer
        .present(&mut display, &mut buffer, instance.background_color())
        .unwrap();

    display
}

// Key centres, from the layout rules in `src/extra_widgets/keyboard/layout.rs`.
/// 320×240 rectangle: the first key of the bottom row (`123` on letters).
const RECT_FIRST_BOTTOM: (f32, f32) = (41.0, 223.0);
/// 240 round: the second key of the bottom row (`áç` on letters).
const ROUND_SECOND_BOTTOM: (f32, f32) = (78.0, 192.0);
/// 240 round: shift.
const ROUND_SHIFT: (f32, f32) = (34.0, 168.0);

#[test]
fn keyboard_rectangle_letters() {
    assert_snapshot(
        "keyboard_rectangle_letters",
        &render_keyboard(Shape::Rectangle, Theme::Dark, 320, 240, &[]),
    );
}

#[test]
fn keyboard_rectangle_symbols_light() {
    assert_snapshot(
        "keyboard_rectangle_symbols_light",
        &render_keyboard(
            Shape::Rectangle,
            Theme::Light,
            320,
            240,
            &[RECT_FIRST_BOTTOM],
        ),
    );
}

#[test]
fn keyboard_round_letters() {
    assert_snapshot(
        "keyboard_round_letters",
        &render_keyboard(Shape::Round, Theme::Dark, 240, 240, &[]),
    );
}

#[test]
fn keyboard_round_accents_shifted() {
    assert_snapshot(
        "keyboard_round_accents_shifted",
        &render_keyboard(
            Shape::Round,
            Theme::Dark,
            240,
            240,
            &[ROUND_SECOND_BOTTOM, ROUND_SHIFT],
        ),
    );
}

#[test]
fn gradient_backgrounds() {
    let sunset = |angle: f32| {
        Gradient::Linear(
            gradient::Linear::new(Degrees(angle))
                .add_stop(0.0, Color::from_rgb8(0x1d, 0x2b, 0x64))
                .add_stop(0.5, Color::from_rgb8(0xc0, 0x39, 0x2b))
                .add_stop(1.0, Color::from_rgb8(0xf8, 0xcd, 0xda)),
        )
    };
    let tile = |angle: f32, radius: f32, border: f32| {
        container(text(format!("{angle}°")).size(12))
            .padding(4)
            .width(66)
            .height(50)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(sunset(angle))),
                border: Border {
                    radius: radius.into(),
                    width: border,
                    color: Color::WHITE,
                },
                text_color: Some(Color::WHITE),
                ..container::Style::default()
            })
    };
    // Fades out over a solid stripe: stops with alpha blend.
    let fade = container(text("fade").size(12))
        .padding(4)
        .width(Length::Fill)
        .height(30)
        .style(|_| container::Style {
            background: Some(Background::Gradient(Gradient::Linear(
                gradient::Linear::new(Degrees(90.0))
                    .add_stop(0.0, Color::from_rgba8(0, 0xa0, 0x60, 1.0))
                    .add_stop(1.0, Color::from_rgba8(0, 0xa0, 0x60, 0.0)),
            ))),
            ..container::Style::default()
        });

    let view = column![
        row![
            tile(0.0, 0.0, 0.0),
            tile(90.0, 8.0, 0.0),
            tile(135.0, 12.0, 2.0)
        ]
        .spacing(6),
        row![
            tile(180.0, 25.0, 0.0),
            tile(45.0, 4.0, 1.0),
            tile(270.0, 0.0, 0.0)
        ]
        .spacing(6),
        container(fade).style(|_| container::Style {
            background: Some(Color::from_rgb8(0x40, 0x40, 0x40).into()),
            ..container::Style::default()
        }),
    ]
    .spacing(6)
    .padding(6);

    assert_snapshot(
        "gradient_backgrounds",
        &render(view.into(), &Theme::Dark, 222, 156),
    );
}

#[test]
fn extra_arc() {
    let view = row![
        stack![
            arc(0.0..=100.0, 65.0).on_change(|_| Message::Nop).size(100),
            center(text("65").size(24)),
        ],
        column![
            arc(-50.0..=50.0, 20.0)
                .on_change(|_| Message::Nop)
                .mode(Mode::Symmetrical)
                .thickness(6)
                .size(60),
            arc(0.0..=1.0, 0.3).mode(Mode::Reverse).knob(false).size(60),
        ]
        .spacing(4),
        column![
            arc(0.0..=1.0, 0.75)
                .angles(Degrees(270.0), Degrees(360.0))
                .thickness(14)
                .knob(false)
                .size(70),
            // A knob without `on_change`: disabled.
            arc(0_u8..=10, 6).thickness(6).size(60),
        ]
        .spacing(4)
        .align_x(alignment::Horizontal::Center),
    ]
    .spacing(4)
    .padding(4)
    .align_y(alignment::Vertical::Center);

    assert_snapshot("extra_arc", &render(view.into(), &Theme::Dark, 250, 140));
}

#[test]
fn extra_gauge() {
    let view = row![
        gauge(0.0..=120.0, 75.0)
            .section(0.0..=30.0, Color::from_rgb8(0x40, 0x90, 0xe0))
            .section(90.0..=120.0, Color::from_rgb8(0xe0, 0x40, 0x40))
            .ticks(6, 3)
            .size(130),
        column![
            gauge(-1.0..=1.0, -0.4)
                .angles(Degrees(180.0), Degrees(180.0))
                .ticks(4, 1)
                .style(|theme: &Theme| gauge::Style {
                    face: Some(theme.extended_palette().background.weak.color),
                    ..gauge::default(theme)
                })
                .size(100),
            gauge(0.0..=60.0, 15.0)
                .angles(Degrees(270.0), Degrees(360.0))
                .ticks(12, 4)
                .labels(false)
                .size(80),
        ]
        .spacing(4),
    ]
    .spacing(4)
    .padding(4)
    .align_y(alignment::Vertical::Center);

    assert_snapshot(
        "extra_gauge",
        &render(view.into(), &Theme::Dark, 250, 200),
    );
}

fn leds<'a>() -> Element<'a, Message, Theme, R> {
    let red = Color::from_rgb8(0xff, 0x40, 0x40);

    row![
        led(),
        led().size(24),
        led().size(32).color(red),
        led().size(32).color(red).brightness(0.5),
        led().size(32).color(red).on(false),
    ]
    .spacing(6)
    .padding(4)
    .align_y(alignment::Vertical::Center)
    .into()
}

#[test]
fn extra_led() {
    assert_snapshot("extra_led_dark", &render(leds(), &Theme::Dark, 160, 40));
    assert_snapshot("extra_led_light", &render(leds(), &Theme::Light, 160, 40));
}

#[test]
fn extra_spinner() {
    let spinners = || {
        row![
            spinner(),
            spinner().size(48).thickness(6),
            spinner().size(48).arc_length(Degrees(200.0)).style(
                |theme: &Theme| spinner::Style {
                    track: None,
                    ..spinner::default(theme)
                }
            ),
        ]
        .spacing(6)
        .padding(4)
        .align_y(alignment::Vertical::Center)
        .into()
    };

    assert_snapshot(
        "extra_spinner_start",
        &render(spinners(), &Theme::Dark, 160, 56),
    );
    // A quarter of a turn later.
    assert_snapshot(
        "extra_spinner_quarter",
        &render_at(
            spinners(),
            &Theme::Dark,
            160,
            56,
            &[Instant::ZERO, Instant::from_millis(250)],
        ),
    );
}

#[test]
fn extra_roller() {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const HOURS: [u8; 24] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
        20, 21, 22, 23,
    ];

    let view = row![
        roller(MONTHS, Some("May"), |_| Message::Nop).visible_rows(5),
        // After 23 comes 0 again.
        roller(HOURS, Some(0), |_| Message::Nop)
            .infinite(true)
            .text_size(20),
        roller(MONTHS, None::<&str>, |_| Message::Nop).width(Length::Fill),
    ]
    .spacing(6)
    .padding(4)
    .align_y(alignment::Vertical::Center);

    assert_snapshot(
        "extra_roller",
        &render(view.into(), &Theme::Dark, 260, 150),
    );
}

#[test]
fn extra_chart() {
    let orange = Color::from_rgb8(0xff, 0x8a, 0x3d);
    let blue = Color::from_rgb8(0x40, 0x90, 0xe0);
    let temperatures = [18.0, 18.5, 19.4, 21.0, 22.3, 21.8, 20.6, 19.9, 21.2];
    let humidity = [62.0, 60.0, f32::NAN, 55.0, 51.0, 49.0, 52.0, 58.0, 61.0];
    let bars = [3.0, -2.0, 5.0, 4.0, -1.0, 2.5];
    let other = [1.0, 2.0, 4.0, 3.5, 2.0, 0.5];

    let view = column![
        chart()
            .series(&temperatures, orange)
            .range(15.0..=25.0)
            .labels(true)
            .height(70),
        row![
            chart()
                .series(&humidity, blue)
                .line_width(1)
                .points(2)
                .divisions(2, 0),
            chart()
                .kind(Kind::Bar)
                .series(&bars, orange)
                .series(&other, blue)
                .divisions(1, 0),
        ]
        .spacing(4),
    ]
    .spacing(4)
    .padding(4);

    assert_snapshot(
        "extra_chart",
        &render(view.into(), &Theme::Dark, 240, 190),
    );
}
