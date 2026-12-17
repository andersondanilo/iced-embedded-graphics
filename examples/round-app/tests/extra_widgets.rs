//! Drives the extra widgets tour with touch events through `Instance`,
//! presents it with damage tracking, and writes the frames to
//! `target/round-app/`.
mod common;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use iced_embedded_graphics::TouchTracker;
use iced_embedded_graphics::core::time::{Duration, Instant};
use iced_embedded_graphics::core::{Point as IPoint, Size as ISize, clipboard};
use iced_embedded_graphics::extra_widgets::calendar::Date;
use iced_embedded_graphics::runtime::{Instance, Program};
use round_app::extra_widgets::{ExtraWidgets, Message, Page};
use round_app::{R, SIZE};

use std::path::PathBuf;

struct Harness {
    instance: Instance<ExtraWidgets>,
    renderer: R,
    display: SimulatorDisplay<Rgb565>,
    buffer: Vec<Rgb565>,
    tracker: TouchTracker,
    /// What the last frame sent.
    sent: common::Sent,
    now: Instant,
}

impl Harness {
    fn new() -> Self {
        Self {
            instance: Instance::new(
                ExtraWidgets::default(),
                ISize::new(SIZE as f32, SIZE as f32),
            ),
            renderer: R::new(),
            display: SimulatorDisplay::new(Size::new(SIZE, SIZE)),
            buffer: vec![Rgb565::BLACK; SIZE as usize * 16],
            tracker: TouchTracker::new(),
            sent: common::Sent::default(),
            now: Instant::ZERO,
        }
    }

    fn touch(&mut self, sample: Option<(f32, f32)>) {
        let sample = sample.map(|(x, y)| IPoint::new(x, y));

        if let Some(event) = self.tracker.update(sample) {
            self.instance.queue_event(event);
        }
    }

    /// Updates and redraws if needed; returns the strips sent.
    fn frame(&mut self) -> usize {
        let _ = self
            .instance
            .update(&mut self.renderer, &mut clipboard::Null);

        if !self.instance.is_redraw_needed(self.now) {
            return 0;
        }

        self.instance.redraw(
            self.now,
            &mut self.renderer,
            &mut clipboard::Null,
        );
        self.sent = common::present(
            &mut self.renderer,
            &mut self.display,
            &mut self.buffer,
            self.instance.background_color(),
        );
        self.sent.strips
    }

    /// Swipes a finger from right to left (`dx < 0`) or left to right
    /// across the middle, one sample per frame, then lets the pages settle.
    fn swipe(&mut self, dx: f32) {
        let (x, y) = if dx < 0.0 {
            (195.0, 120.0)
        } else {
            (45.0, 120.0)
        };

        for i in 0..=4 {
            self.touch(Some((x + dx * i as f32 / 4.0, y)));
            let _ = self.frame();
        }

        self.touch(None);
        let _ = self.frame();

        self.now += Duration::from_millis(300);
        let _ = self.frame();
    }

    /// Touches `at` and lifts the finger.
    fn tap(&mut self, at: (f32, f32)) {
        self.touch(Some(at));
        let _ = self.frame();
        self.touch(None);
        let _ = self.frame();
    }

    fn program(&self) -> &ExtraWidgets {
        self.instance.program()
    }

    fn save(&self, name: &str) {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/round-app");
        std::fs::create_dir_all(&dir).unwrap();
        self.display
            .to_rgb_output_image(&OutputSettingsBuilder::new().build())
            .save_png(dir.join(format!("{name}.png")))
            .unwrap();
    }
}

/// A swipe to the next page, from right to left.
const NEXT: f32 = -130.0;

/// The middle of the arc's track, which has a 102 px radius.
fn on_track(angle: f32) -> Option<(f32, f32)> {
    let center = SIZE as f32 / 2.0;

    Some((center + 102.0 * angle.cos(), center + 102.0 * angle.sin()))
}

#[test]
fn drag_the_arc() {
    use std::f32::consts::PI;

    let mut h = Harness::new();

    assert_eq!(h.frame(), 15, "the first frame sends every strip");
    h.save("extra_dial");

    // The top of the track is the middle of the range.
    h.touch(on_track(-0.5 * PI));
    let _ = h.frame();
    assert_eq!(h.program().level, 50.0);

    // A small drag resends the strips around the end of the arc and the
    // value in the middle, not the whole ring.
    h.touch(on_track(-0.45 * PI));
    let sent = h.frame();
    println!(
        "small drag: {sent}/15 strips, {} of {} pixels",
        h.sent.pixels,
        SIZE * SIZE
    );
    assert!(sent <= 9, "a small drag sent {sent}/15 strips");
    assert!(h.sent.pixels <= 15_000, "a small drag sent {:?}", h.sent);

    // Past the end and into the gap: the level stops at the maximum.
    h.touch(on_track(0.25 * PI));
    let _ = h.frame();
    h.touch(on_track(0.5 * PI));
    let _ = h.frame();
    h.touch(None);
    let _ = h.frame();
    assert_eq!(h.program().level, 100.0);
    h.save("extra_dial_dragged");
}

#[test]
fn turn_the_pages_and_roll_the_roller() {
    let mut h = Harness::new();
    let _ = h.frame();

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Gauge);
    h.save("extra_gauge");

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Mode);
    h.save("extra_mode");

    // Drag the roller up by a row: from Comfort to Boost.
    let middle = (120.0, 112.0);
    h.touch(Some(middle));
    let _ = h.frame();
    h.touch(Some((middle.0, middle.1 - 10.0)));
    let _ = h.frame();
    h.touch(Some((middle.0, middle.1 - 31.0)));
    let _ = h.frame();
    h.touch(None);
    let _ = h.frame();
    assert_eq!(h.program().mode, "Boost");
    assert_eq!(h.program().applying, 2, "the spinner turns");
    h.save("extra_mode_applying");

    // Tap the row above the middle: back to Comfort.
    h.tap((middle.0, middle.1 - 31.0));
    assert_eq!(h.program().mode, "Comfort");

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::History);

    for level in [20.0, 35.0, 30.0, 60.0, 85.0, 70.0] {
        let program = h.instance.program_mut();
        let _ = program.update(Message::LevelChanged(level));
        let _ = program.update(Message::Tick(Instant::ZERO));
    }
    let _ = h.frame();
    assert_eq!(h.program().history.len(), 6);
    h.save("extra_history");

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Clock);

    // The clock follows the ticks, and the icons the level.
    let before = h.program().seconds;
    let _ = h
        .instance
        .program_mut()
        .update(Message::Tick(Instant::ZERO));
    let _ = h.frame();
    assert_eq!(h.program().seconds, before + 1);
    h.save("extra_clock");

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Settings);
    h.save("extra_settings");

    // Tap the Sound row: it switches on and a toast shows.
    h.tap((120.0, 118.0));
    assert!(h.program().sound);
    assert!(h.program().saved);
    h.save("extra_settings_toast");
    assert_eq!(h.program().page, Page::Settings, "a tap does not swipe");

    // The spinbox steps the brightness by 10.
    h.tap((180.0, 177.0));
    assert_eq!(h.program().brightness, 80);
    h.tap((59.0, 177.0));
    h.tap((59.0, 177.0));
    assert_eq!(h.program().brightness, 60);

    // The toast goes away after its 2 seconds.
    h.now += Duration::from_millis(2500);
    let _ = h.frame();
    let _ = h.frame();
    assert!(!h.program().saved);

    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Calendar);
    h.save("extra_calendar");

    // Tap the 17th, then go back a month.
    h.tap((120.0, 130.0));
    assert_eq!(
        h.program().picked,
        Some(Date {
            year: 2026,
            month: 12,
            day: 17
        })
    );
    h.tap((46.0, 47.0));
    assert_eq!((h.program().year, h.program().month), (2026, 11));
    h.save("extra_calendar_november");

    // There is no page after the last one.
    h.swipe(NEXT);
    assert_eq!(h.program().page, Page::Calendar);

    h.swipe(-NEXT);
    assert_eq!(h.program().page, Page::Settings);
}
