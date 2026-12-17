//! Golden image tests of what the gallery does not show: text layout,
//! scrolling, canvas geometry and gradients. See `tests/gallery.rs` for the
//! widgets, and `tests/common` for running and blessing snapshots.
mod common;

use common::{R, assert_snapshot, render, render_in};
use iced_embedded_graphics::core::text::Alignment;
use iced_embedded_graphics::core::{
    Background, Border, Color, Degrees, Element, Font, Gradient, Length,
    Point as IPoint, Radians, Rectangle, Size as ISize, alignment, font,
    gradient, mouse,
};
use iced_embedded_graphics::extra_widgets::{
    arc, bar, battery, clock, gauge, led, scale, signal, wifi,
};
use iced_embedded_graphics::widget::canvas::{
    self, Frame, Geometry, LineDash, Path, Stroke, path::Arc,
};
use iced_embedded_graphics::widget::{
    Theme, checkbox, column, container, progress_bar, rich_text, row,
    scrollable, span, text, toggler,
};
use iced_embedded_graphics::{DisplayColor, Renderer};

/// The scenes publish no messages.
#[derive(Debug, Clone)]
enum Message {}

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
        &render::<Message>(view.into(), &Theme::Dark, 200, 250),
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
        &render::<Message>(view.into(), &Theme::Light, 140, 100),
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
        &render::<Message>(view.into(), &Theme::Dark, 160, 140),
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
        &render::<Message>(view.into(), &Theme::Dark, 222, 156),
    );
}

/// A bit of everything, in any pixel color: gradients (dithered for the
/// color), text, iced widgets and extra widgets.
fn everything<'a, C: DisplayColor + 'a>()
-> Element<'a, Message, Theme, Renderer<C>> {
    let gradient = Gradient::Linear(
        gradient::Linear::new(Degrees(90.0))
            .add_stop(0.0, Color::from_rgb8(0x1d, 0x2b, 0x64))
            .add_stop(1.0, Color::from_rgb8(0xf8, 0xcd, 0xda)),
    );

    column![
        container(text("Gradient").size(12))
            .padding(4)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Gradient(gradient)),
                border: Border {
                    radius: 6.0.into(),
                    ..Border::default()
                },
                text_color: Some(Color::WHITE),
                ..container::Style::default()
            }),
        row![
            checkbox(true).label("On").on_toggle(|_| unreachable!()),
            toggler(true).on_toggle(|_| unreachable!()),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
        progress_bar(0.0..=1.0, 0.6).girth(6),
        row![
            arc(0.0..=1.0, 0.7).thickness(6).knob(false).size(48),
            gauge(0.0..=100.0, 40.0).labels(false).size(48),
            led().size(20),
            bar(0.0..=1.0, 0.8).start(0.3).vertical().length(40),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
        row![
            clock(10, 10).second(30).size(56),
            column![
                row![battery(0.7), wifi(2), signal(3)].spacing(8),
                scale(0.0..=10.0).ticks(2, 4).length(100),
            ]
            .spacing(4),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
    ]
    .spacing(6)
    .padding(6)
    .into()
}

#[test]
fn rgb565() {
    use embedded_graphics::pixelcolor::Rgb565;

    assert_snapshot(
        "rgb565",
        &render_in::<Rgb565, _>(
            everything(),
            &Theme::Dark,
            200,
            220,
            true,
            &redraw(),
        ),
    );
}

#[test]
fn binary_color() {
    use embedded_graphics::pixelcolor::BinaryColor;

    use iced_embedded_graphics::core::theme::Palette;

    // Monochrome displays draw without anti-aliasing, with a black and
    // white theme: lighter shades of it become white, darker ones black.
    let mono = Theme::custom(
        "Mono",
        Palette {
            background: Color::WHITE,
            text: Color::BLACK,
            primary: Color::BLACK,
            success: Color::BLACK,
            warning: Color::BLACK,
            danger: Color::BLACK,
        },
    );

    assert_snapshot(
        "binary_color",
        &render_in::<BinaryColor, _>(
            everything(),
            &mono,
            200,
            220,
            false,
            &redraw(),
        ),
    );
}

/// A redraw request, so that widgets compute their status.
fn redraw() -> [iced_embedded_graphics::core::Event; 1] {
    use iced_embedded_graphics::core::time::Instant;
    use iced_embedded_graphics::core::{Event, window};

    [Event::Window(window::Event::RedrawRequested(Instant::ZERO))]
}
