//! Rendering and snapshot helpers shared by the golden and gallery tests.
//!
//! Run the tests with `BLESS=1` to (re)generate the snapshots; look at them
//! before committing. On a mismatch, the actual image is written to
//! `target/golden/<name>.png`.
#![allow(dead_code)]

use embedded_graphics::pixelcolor::{BinaryColor, Rgb888};
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use iced_embedded_graphics::DisplayColor;
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::renderer::Style;
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::{
    Element, Event, Size as ISize, clipboard, mouse, touch, window,
};
use iced_embedded_graphics::runtime::UserInterface;
use iced_embedded_graphics::runtime::user_interface::Cache;
use iced_embedded_graphics::widget::Theme;

use std::path::PathBuf;

/// The renderer of the tests.
pub type R = Renderer<Rgb888>;

/// Lays out, updates (with a redraw request, so widgets compute their
/// status) and draws a view, then presents it in strips.
pub fn render<Message>(
    view: Element<'_, Message, Theme, R>,
    theme: &Theme,
    width: u32,
    height: u32,
) -> SimulatorDisplay<Rgb888> {
    render_at(view, theme, width, height, &[Instant::ZERO])
}

/// Like [`render`], with a redraw request at each of `frames` (for
/// animations).
pub fn render_at<Message>(
    view: Element<'_, Message, Theme, R>,
    theme: &Theme,
    width: u32,
    height: u32,
    frames: &[Instant],
) -> SimulatorDisplay<Rgb888> {
    let events: Vec<Event> = frames
        .iter()
        .map(|&now| Event::Window(window::Event::RedrawRequested(now)))
        .collect();

    render_after(view, theme, width, height, &events)
}

/// Like [`render`], after sending `events` (touches, redraw requests...).
/// The cursor follows the last finger.
pub fn render_after<Message>(
    view: Element<'_, Message, Theme, R>,
    theme: &Theme,
    width: u32,
    height: u32,
    events: &[Event],
) -> SimulatorDisplay<Rgb888> {
    render_in(view, theme, width, height, true, events)
}

/// Like [`render_after`], in any pixel color, with or without
/// anti-aliasing.
pub fn render_in<C: DisplayColor + From<BinaryColor>, Message>(
    view: Element<'_, Message, Theme, Renderer<C>>,
    theme: &Theme,
    width: u32,
    height: u32,
    antialiasing: bool,
    events: &[Event],
) -> SimulatorDisplay<C> {
    let mut renderer = Renderer::<C>::new().with_antialiasing(antialiasing);
    let mut interface = UserInterface::build(
        view,
        ISize::new(width as f32, height as f32),
        Cache::default(),
        &mut renderer,
    );

    let mut messages = Vec::new();
    let cursor = events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::Touch(
                touch::Event::FingerPressed { position, .. }
                | touch::Event::FingerMoved { position, .. },
            ) => Some(mouse::Cursor::Available(*position)),
            _ => None,
        })
        .unwrap_or(mouse::Cursor::Unavailable);
    let _ = interface.update(
        events,
        cursor,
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

    present(&renderer, width, height, palette.background)
}

/// Presents what `renderer` recorded in 16-row strips, like a small
/// embedded strip buffer.
pub fn present<C: DisplayColor + From<BinaryColor>>(
    renderer: &Renderer<C>,
    width: u32,
    height: u32,
    background: iced_embedded_graphics::core::Color,
) -> SimulatorDisplay<C> {
    let mut display = SimulatorDisplay::new(Size::new(width, height));
    let mut buffer = vec![C::from(Rgb888::BLACK); width as usize * 16];
    renderer
        .present(&mut display, &mut buffer, background)
        .unwrap();

    display
}

/// Compares `display` with `tests/snapshots/<name>.png`.
pub fn assert_snapshot<C>(name: &str, display: &SimulatorDisplay<C>)
where
    C: PixelColor + From<Rgb888> + Into<Rgb888>,
{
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

    let reference = SimulatorDisplay::<C>::load_png(&expected).unwrap();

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
