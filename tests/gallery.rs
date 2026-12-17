//! The README's widget gallery (ADR 0026, ADR 0028): each scene renders
//! a snapshot shown in the README, and the README shows the code of the
//! scene. `readme_shows_the_code_of_the_scenes` checks that every code
//! block of the gallery appears, as is, in this file; the scenes keep the
//! snapshots up to date.
//!
//! The code of a scene starts after a "gallery" marker comment and stops
//! at an "end" marker comment; it is what the README shows: change both
//! together.
mod common;

use common::{R, assert_snapshot, render, render_at};
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::touch::{self, Finger};
use iced_embedded_graphics::core::widget::operation::focusable;
use iced_embedded_graphics::core::{
    Color, Degrees, Element, Event, Length, Point, Size, alignment, clipboard,
};
use iced_embedded_graphics::runtime::{Instance, Program, Task};
use iced_embedded_graphics::widget::{Theme, center, column, row, stack, text};

const RED: Color = Color::from_rgb8(0xff, 0x40, 0x40);
const BLUE: Color = Color::from_rgb8(0x40, 0x90, 0xe0);
const ORANGE: Color = Color::from_rgb8(0xff, 0x8a, 0x3d);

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
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
    21, 22, 23,
];

const TEMPERATURES: [f32; 9] =
    [18.0, 18.5, 19.4, 21.0, 22.3, 21.8, 20.6, 19.9, 21.2];
const HUMIDITY: [f32; 9] =
    [62.0, 60.0, f32::NAN, 55.0, 51.0, 49.0, 52.0, 58.0, 61.0];
const SALES: [f32; 6] = [3.0, -2.0, 5.0, 4.0, -1.0, 2.5];
const COSTS: [f32; 6] = [1.0, 2.0, 4.0, 3.5, 2.0, 0.5];

/// What the widgets of the scenes would tell an application.
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Message {
    Ok,
    On(bool),
    Off(bool),
    Choice(u32),
    Power(bool),
    Light(bool),
    Volume(f32),
    Search(String),
    Name(String),
    Pick(&'static str),
    Level(f32),
    Balance(f32),
    Month(&'static str),
    Hour(u8),
    Key(usize),
    Mode(usize),
    Cancel,
    Delete,
    Room(usize),
}

fn iced_widgets<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: iced widgets
    use iced_embedded_graphics::widget::{
        button, checkbox, column, pick_list, progress_bar, radio, row, slider,
        text, text_input, toggler,
    };

    column![
        text("Widgets").size(20),
        row![
            button("OK").on_press(Message::Ok),
            button("Off"),
            checkbox(true).label("On").on_toggle(Message::On),
            checkbox(false).label("Off").on_toggle(Message::Off),
        ]
        .spacing(6)
        .align_y(alignment::Vertical::Center),
        row![
            radio("A", 1, Some(1), Message::Choice),
            radio("B", 2, Some(1), Message::Choice),
            toggler(true).on_toggle(Message::Power),
            toggler(false).on_toggle(Message::Light),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
        slider(0.0..=100.0, 30.0, Message::Volume),
        progress_bar(0.0..=100.0, 70.0),
        text_input("Placeholder", "").on_input(Message::Search),
        text_input("", "Hello").on_input(Message::Name),
        pick_list(["One", "Two"], Some("One"), Message::Pick),
    ]
    .spacing(6)
    .padding(6)
    // end
    .into()
}

#[test]
fn widgets() {
    assert_snapshot(
        "widgets_dark",
        &render(iced_widgets(), &Theme::Dark, 240, 260),
    );
    assert_snapshot(
        "widgets_light",
        &render(iced_widgets(), &Theme::Light, 240, 260),
    );
}

fn arcs<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: arc
    use iced_embedded_graphics::extra_widgets::arc::{Mode, arc};

    row![
        stack![
            arc(0.0..=100.0, 65.0).on_change(Message::Level).size(100),
            center(text("65").size(24)),
        ],
        column![
            arc(-50.0..=50.0, 20.0)
                .on_change(Message::Balance)
                .mode(Mode::Symmetrical)
                .thickness(6)
                .size(60),
            arc(0.0..=1.0, 0.3).mode(Mode::Reverse).knob(false).size(60),
        ]
        .spacing(4),
        column![
            // A full ring starting at the top.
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
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn arc() {
    assert_snapshot("extra_arc", &render(arcs(), &Theme::Dark, 250, 140));
}

fn bars<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: bar
    use iced_embedded_graphics::extra_widgets::bar;

    row![
        column![
            bar(0.0..=100.0, 70.0),
            // From the low to the high of the day.
            bar(-10.0..=40.0, 24.0).start(12.0),
            // Around zero, left or right.
            bar(-50..=50, -20).start(0),
            bar(-50..=50, 35).start(0).girth(4),
        ]
        .spacing(10)
        .width(Length::Fill),
        bar(0.0..=1.0, 0.6).vertical().length(80),
        bar(0.0..=1.0, 0.4).start(0.8).vertical().length(80),
    ]
    .spacing(12)
    .padding(8)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn bar() {
    assert_snapshot("extra_bar", &render(bars(), &Theme::Dark, 200, 96));
}

fn button_matrices<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: button matrix
    use iced_embedded_graphics::extra_widgets::button_matrix;

    const PAD: &[&[&str]] = &[
        &["1", "2", "3"],
        &["4", "5", "6"],
        &["7", "8", "9"],
        &["C", "0", "OK"],
    ];
    const MODES: &[&[&str]] = &[&["Off", "Eco", "Comfort"]];

    column![
        // "C" can't be pressed yet.
        button_matrix(PAD, Message::Key).disabled(9),
        // A segmented control: "Comfort" is twice as wide and selected.
        button_matrix(MODES, Message::Mode)
            .button_width(2, 2)
            .selected(Some(2)),
    ]
    .spacing(10)
    .padding(6)
    // end
    .into()
}

#[test]
fn button_matrix() {
    assert_snapshot(
        "extra_button_matrix",
        &render(button_matrices(), &Theme::Dark, 200, 210),
    );
}

fn calendars<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: calendar
    use iced_embedded_graphics::extra_widgets::{calendar, calendar::Date};

    column![
        calendar(2026, 12)
            .selected(Some(Date::new(2026, 12, 17)))
            .today(Date::new(2026, 12, 15))
            .on_select(|_date| Message::Ok)
            .on_month_change(|_year, _month| Message::Ok),
    ]
    .padding(4)
    // end
    .into()
}

#[test]
fn calendar() {
    assert_snapshot(
        "extra_calendar",
        &render(calendars(), &Theme::Dark, 204, 200),
    );
}

fn gauges<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: gauge
    use iced_embedded_graphics::extra_widgets::gauge;

    row![
        gauge(0.0..=120.0, 75.0)
            .section(0.0..=30.0, BLUE)
            .section(90.0..=120.0, RED)
            .ticks(6, 3)
            .size(130),
        column![
            // A half circle with a dial face.
            gauge(-1.0..=1.0, -0.4)
                .angles(Degrees(180.0), Degrees(180.0))
                .ticks(4, 1)
                .style(|theme: &Theme| gauge::Style {
                    face: Some(theme.extended_palette().background.weak.color),
                    ..gauge::default(theme)
                })
                .size(100),
            // A clock-like full turn without labels.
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
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn gauge() {
    assert_snapshot("extra_gauge", &render(gauges(), &Theme::Dark, 250, 200));
}

fn scales<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: scale
    use iced_embedded_graphics::extra_widgets::{bar, scale};

    row![
        column![
            // Above the line, with labels of its own.
            scale(-20..=40)
                .ticks(3, 4)
                .format(|celsius| format!("{celsius:.0}°"))
                .mirrored(),
            bar(0.0..=100.0, 70.0),
            scale(0.0..=100.0).ticks(5, 1).section(80.0..=100.0, RED),
        ]
        .spacing(4)
        .width(Length::Fill),
        row![
            scale(0.0..=1.0).vertical().length(100).ticks(4, 1),
            bar(0.0..=1.0, 0.6).vertical().length(100),
        ]
        .spacing(4),
    ]
    .spacing(16)
    .padding(8)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn scale() {
    assert_snapshot("extra_scale", &render(scales(), &Theme::Dark, 250, 130));
}

fn indicators<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: status icons
    use iced_embedded_graphics::extra_widgets::{battery, signal, wifi};

    column![
        row![signal(0), signal(2), signal(4), wifi(0), wifi(1), wifi(3),]
            .spacing(10),
        row![
            battery(1.0),
            battery(0.6).charging(true),
            battery(0.15),
            battery(0.4).size(36),
            signal(3).bars(5).size(30),
            wifi(2).arcs(4).size(30),
        ]
        .spacing(10)
        .align_y(alignment::Vertical::Center),
    ]
    .spacing(10)
    .padding(8)
    // end
    .into()
}

#[test]
fn indicator() {
    assert_snapshot(
        "extra_indicator_dark",
        &render(indicators(), &Theme::Dark, 250, 80),
    );
    assert_snapshot(
        "extra_indicator_light",
        &render(indicators(), &Theme::Light, 250, 80),
    );
}

fn clocks<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: clock
    use iced_embedded_graphics::extra_widgets::clock;

    row![
        clock(10, 8).second(35).numbers(true).size(130),
        clock(3, 30)
            .ticks(false)
            .style(|theme: &Theme| clock::Style {
                face: Some(theme.extended_palette().background.weak.color),
                ..clock::default(theme)
            })
            .size(90),
    ]
    .spacing(8)
    .padding(4)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn clock() {
    assert_snapshot("extra_clock", &render(clocks(), &Theme::Dark, 250, 140));
}

fn leds<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: led
    use iced_embedded_graphics::extra_widgets::led;

    row![
        led(),
        led().size(24),
        led().size(32).color(RED),
        led().size(32).color(RED).brightness(0.5),
        led().size(32).color(RED).on(false),
    ]
    .spacing(6)
    .padding(4)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn led() {
    assert_snapshot("extra_led_dark", &render(leds(), &Theme::Dark, 160, 40));
    assert_snapshot("extra_led_light", &render(leds(), &Theme::Light, 160, 40));
}

fn lists<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: list
    use iced_embedded_graphics::extra_widgets::{led, list, list::item, wifi};
    use iced_embedded_graphics::widget::scrollable;

    scrollable(
        list()
            .header("Networks")
            .push(
                item("Home")
                    .icon(wifi(3))
                    .detail("Connected")
                    .selected(true)
                    .on_press(Message::Pick("Home")),
            )
            .push(
                item("Office")
                    .icon(wifi(1))
                    .on_press(Message::Pick("Office")),
            )
            // Without a message, a row cannot be tapped.
            .push(item("Guest").icon(wifi(2)))
            .header("Devices")
            .push(
                item("Bluetooth")
                    .detail("Off")
                    .on_press(Message::Pick("Bluetooth")),
            )
            .push(item("Sensor").icon(led()).on_press(Message::Pick("Sensor"))),
    )
    // end
    .into()
}

#[test]
fn list() {
    assert_snapshot("extra_list", &render(lists(), &Theme::Dark, 220, 232));
}

fn message_boxes<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: message box
    use iced_embedded_graphics::extra_widgets::message_box;
    use iced_embedded_graphics::widget::button;

    let files = column![
        text("Files").size(20),
        button("report.pdf"),
        button("photo.qoi"),
    ]
    .spacing(8)
    .padding(8)
    // The stack takes the size of its first layer: the whole screen.
    .width(Length::Fill)
    .height(Length::Fill);

    stack![
        files,
        message_box("Delete?", "photo.qoi will be lost.")
            .button("Cancel", Message::Cancel)
            .button("Delete", Message::Delete)
            .on_close(Message::Cancel),
    ]
    // end
    .into()
}

#[test]
fn message_box() {
    assert_snapshot(
        "extra_message_box",
        &render(message_boxes(), &Theme::Dark, 240, 160),
    );
}

fn toasts<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: toast
    use iced_embedded_graphics::core::time::Duration;
    use iced_embedded_graphics::extra_widgets::toast;

    stack![
        center(text("Editor")),
        toast("Settings saved")
            .duration(Duration::from_secs(2))
            .on_timeout(Message::Cancel),
    ]
    // end
    .into()
}

#[test]
fn toast() {
    assert_snapshot("extra_toast", &render(toasts(), &Theme::Dark, 200, 140));
}

fn spinboxes<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: spinbox
    use iced_embedded_graphics::extra_widgets::spinbox;

    column![
        spinbox(16.0..=30.0, 21.5, Message::Level).step(0.5),
        // The minutes of a timer go round.
        spinbox(0..=59, 59, Message::Hour).wrap(true).text_size(20),
        // At the end of the range, the plus button is disabled.
        spinbox(0..=12, 12, Message::Hour).width(Length::Fill),
    ]
    .spacing(8)
    .padding(8)
    // end
    .into()
}

#[test]
fn spinbox() {
    assert_snapshot(
        "extra_spinbox",
        &render(spinboxes(), &Theme::Dark, 180, 140),
    );
}

fn spinners<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: spinner
    use iced_embedded_graphics::extra_widgets::spinner;

    row![
        spinner(),
        spinner().size(48).thickness(6),
        spinner()
            .size(48)
            .arc_length(Degrees(200.0))
            .style(|theme: &Theme| spinner::Style {
                track: None,
                ..spinner::default(theme)
            }),
    ]
    .spacing(6)
    .padding(4)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn spinner() {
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

fn rollers<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: roller
    use iced_embedded_graphics::extra_widgets::roller;

    row![
        roller(MONTHS, Some("May"), Message::Month).visible_rows(5),
        // After 23 comes 0 again.
        roller(HOURS, Some(0), Message::Hour)
            .infinite(true)
            .text_size(20),
        roller(MONTHS, None::<&str>, Message::Month).width(Length::Fill),
    ]
    .spacing(6)
    .padding(4)
    .align_y(alignment::Vertical::Center)
    // end
    .into()
}

#[test]
fn roller() {
    assert_snapshot("extra_roller", &render(rollers(), &Theme::Dark, 260, 150));
}

fn tile_views<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: tile view
    use iced_embedded_graphics::extra_widgets::tile_view;

    let room = |name, temperature| {
        center(
            column![text(name).size(14), text(temperature).size(32)]
                .align_x(alignment::Horizontal::Center),
        )
    };

    tile_view(0, Message::Room)
        .push(room("Living room", "21.5°"))
        .push(room("Kitchen", "19.0°"))
        .push(room("Bedroom", "18.5°"))
        // end
        .into()
}

#[test]
fn tile_view() {
    use iced_embedded_graphics::core::touch;

    // Halfway through a swipe from the first page to the second.
    let id = Finger(0);
    let at = |x| Point::new(x, 50.0);
    let swipe = [
        Event::Touch(touch::Event::FingerPressed {
            id,
            position: at(180.0),
        }),
        Event::Touch(touch::Event::FingerMoved {
            id,
            position: at(130.0),
        }),
        Event::Touch(touch::Event::FingerMoved {
            id,
            position: at(80.0),
        }),
    ];

    assert_snapshot(
        "extra_tile_view",
        &common::render_after(tile_views(), &Theme::Dark, 200, 100, &swipe),
    );
}

fn tab_views<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: tab view
    use iced_embedded_graphics::extra_widgets::tab_view;

    tab_view(1, Message::Room)
        .push("Home", center(text("Home")))
        .push("Lights", center(text("Lights")))
        .push("Climate", center(text("Climate")))
        // end
        .into()
}

#[test]
fn tab_view() {
    assert_snapshot(
        "extra_tab_view",
        &render(tab_views(), &Theme::Dark, 200, 110),
    );
}

fn charts<'a>() -> Element<'a, Message, Theme, R> {
    // gallery: chart
    use iced_embedded_graphics::extra_widgets::chart;
    use iced_embedded_graphics::extra_widgets::chart::Kind;

    column![
        chart()
            .series(&TEMPERATURES, ORANGE)
            .range(15.0..=25.0)
            .labels(true)
            .height(70),
        row![
            chart()
                .series(&HUMIDITY, BLUE)
                .line_width(1)
                .points(2)
                .divisions(2, 0),
            chart()
                .kind(Kind::Bar)
                .series(&SALES, ORANGE)
                .series(&COSTS, BLUE)
                .divisions(1, 0),
        ]
        .spacing(4),
    ]
    .spacing(4)
    .padding(4)
    // end
    .into()
}

#[test]
fn chart() {
    assert_snapshot("extra_chart", &render(charts(), &Theme::Dark, 240, 190));
}

mod form {
    use super::*;
    use iced_embedded_graphics::widget::text_input;

    #[derive(Debug, Clone)]
    enum Message {
        Keyboard(bool),
        NameChanged(String),
    }

    // gallery: keyboard
    use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};

    struct Form {
        name: String,
        keyboard: bool,
        shape: Shape,
    }

    impl Form {
        fn update(&mut self, message: Message) {
            match message {
                Message::Keyboard(focused) => self.keyboard = focused,
                Message::NameChanged(name) => self.name = name,
            }
        }

        fn view(&self) -> Element<'_, Message, Theme, R> {
            let form = center(
                text_input("Name", &self.name)
                    .id("name")
                    .width(160)
                    .on_input(Message::NameChanged),
            );

            keyboard(form)
                // Shape::Round or Shape::Rectangle (the default)
                .shape(self.shape)
                .visible(self.keyboard)
                .on_focus_change(Message::Keyboard)
                .into()
        }
    }
    // end

    /// The form as an application, with a theme.
    struct App {
        form: Form,
        theme: Theme,
    }

    impl Program for App {
        type Message = Message;
        type Theme = Theme;
        type Renderer = R;

        fn update(&mut self, message: Message) -> Task<Message> {
            self.form.update(message);
            Task::none()
        }

        fn view(&self) -> Element<'_, Message, Theme, R> {
            self.form.view()
        }

        fn theme(&self) -> Theme {
            self.theme.clone()
        }
    }

    /// Focuses the input, taps the given points, then presents a frame.
    pub fn render(
        shape: Shape,
        theme: Theme,
        width: u32,
        height: u32,
        taps: &[(f32, f32)],
    ) -> embedded_graphics_simulator::SimulatorDisplay<
        embedded_graphics::pixelcolor::Rgb888,
    > {
        let mut renderer = R::new();
        let form = Form {
            name: "Café".into(),
            keyboard: true,
            shape,
        };
        let mut instance = Instance::new(
            App { form, theme },
            Size::new(width as f32, height as f32),
        );

        instance.operate(&mut renderer, &mut focusable::focus("name".into()));

        for &(x, y) in taps {
            let (id, position) = (Finger(0), Point::new(x, y));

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

        common::present(&renderer, width, height, instance.background_color())
    }
}

// Key centres, from the layout rules in
// `src/extra_widgets/keyboard/layout.rs`.
/// 320×240 rectangle: the first key of the bottom row (`123` on letters).
const RECT_FIRST_BOTTOM: (f32, f32) = (41.0, 223.0);
/// 240 round: the second key of the bottom row (`áç` on letters).
const ROUND_SECOND_BOTTOM: (f32, f32) = (78.0, 192.0);
/// 240 round: shift.
const ROUND_SHIFT: (f32, f32) = (34.0, 168.0);

#[test]
fn keyboard() {
    use form::render as render_keyboard;
    use iced_embedded_graphics::extra_widgets::keyboard::Shape;

    assert_snapshot(
        "keyboard_rectangle_letters",
        &render_keyboard(Shape::Rectangle, Theme::Dark, 320, 240, &[]),
    );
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
    assert_snapshot(
        "keyboard_round_letters",
        &render_keyboard(Shape::Round, Theme::Dark, 240, 240, &[]),
    );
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

/// Removes the whitespace of `code`, so that line breaks and indentation
/// do not matter.
fn compact(code: &str) -> String {
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The heading and the code of each block of the README's widget gallery.
fn readme_gallery_blocks() -> Vec<(String, String)> {
    let readme = include_str!("../README.md");
    let start = readme
        .find("\n## Widget gallery\n")
        .expect("the README has a widget gallery");
    let gallery = &readme[start + 1..];
    let end = gallery[3..].find("\n## ").map_or(gallery.len(), |i| i + 3);
    let gallery = &gallery[..end];

    let mut blocks = Vec::new();
    let mut heading = String::new();
    let mut code: Option<String> = None;

    for line in gallery.lines() {
        if let Some(open) = code.as_mut() {
            if line.starts_with("```") {
                blocks.push((heading.clone(), code.take().unwrap()));
            } else {
                open.push_str(line);
                open.push('\n');
            }
        } else if line.starts_with("```rust,ignore") {
            code = Some(String::new());
        } else if line.starts_with("### ") || line.starts_with("#### ") {
            heading = line.trim_start_matches('#').trim().to_lowercase();
        }
    }

    blocks
}

/// The name and the code of each scene of this file, between its markers.
fn scene_code() -> Vec<(String, String)> {
    let source = include_str!("gallery.rs");
    let marker = concat!("// gallery", ":");

    source
        .split(marker)
        .skip(1)
        .map(|part| {
            let (name, part) = part.split_once('\n').unwrap();
            let code = &part[..part.find(concat!("// ", "end")).unwrap()];
            (name.trim().to_lowercase(), code.to_string())
        })
        .collect()
}

#[test]
fn readme_shows_the_code_of_the_scenes() {
    let blocks = readme_gallery_blocks();
    let scenes = scene_code();

    assert_eq!(
        blocks.len(),
        scenes.len(),
        "every scene has a code block in the README gallery, and only them"
    );

    for ((heading, block), (name, scene)) in blocks.iter().zip(&scenes) {
        assert!(
            heading.contains(name.as_str()),
            "the README shows the code of the scene \"{name}\" under the \
             heading \"{heading}\""
        );
        assert_eq!(
            compact(block),
            compact(scene),
            "the README shows:\n{block}\nbut the scene is:\n{scene}"
        );
    }
}
