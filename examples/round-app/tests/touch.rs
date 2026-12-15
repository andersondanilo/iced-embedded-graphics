//! Drives the thermostat with touch events through `Instance`, presents it
//! with damage tracking, and writes the frames to `target/round-app/`.
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use iced_embedded_graphics::TouchTracker;
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::{Point as IPoint, Size as ISize, clipboard};
use iced_embedded_graphics::runtime::Instance;
use round_app::{R, SIZE, Thermostat, gauge_fraction};

use std::f32::consts::PI;
use std::path::PathBuf;

struct Harness {
    instance: Instance<Thermostat>,
    renderer: R,
    display: SimulatorDisplay<Rgb565>,
    buffer: Vec<Rgb565>,
    tracker: TouchTracker,
}

impl Harness {
    fn new() -> Self {
        Self {
            instance: Instance::new(
                Thermostat::default(),
                ISize::new(SIZE as f32, SIZE as f32),
            ),
            renderer: R::new(),
            display: SimulatorDisplay::new(Size::new(SIZE, SIZE)),
            buffer: vec![Rgb565::BLACK; SIZE as usize * 16],
            tracker: TouchTracker::new(),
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

        if !self.instance.is_redraw_needed(Instant::ZERO) {
            return 0;
        }

        self.instance.redraw(
            Instant::ZERO,
            &mut self.renderer,
            &mut clipboard::Null,
        );
        self.renderer
            .present_damaged(
                &mut self.display,
                &mut self.buffer,
                self.instance.background_color(),
            )
            .unwrap()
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

#[test]
fn gauge_angles() {
    assert_eq!(gauge_fraction(0.75 * PI), 0.0);
    assert!((gauge_fraction(0.25 * PI) - 1.0).abs() < 1e-5);
    assert!((gauge_fraction(-0.5 * PI) - 0.5).abs() < 1e-5);
    // The gap at the bottom snaps to the closest end.
    assert_eq!(gauge_fraction(0.6 * PI), 0.0);
    assert_eq!(gauge_fraction(0.4 * PI), 1.0);
}

#[test]
fn drag_the_gauge_and_tap_buttons() {
    let mut h = Harness::new();

    assert_eq!(h.frame(), 15, "the first frame sends every strip");
    h.save("initial");
    assert_eq!(h.frame(), 0, "nothing changed");

    // Drag along the rim to the end of the gauge (bottom right).
    let center = SIZE as f32 / 2.0;
    let at = |angle: f32| {
        Some((center + 108.0 * angle.cos(), center + 108.0 * angle.sin()))
    };

    h.touch(at(-0.5 * PI));
    let _ = h.frame();
    assert_eq!(h.instance.program().target, 20.0);

    // A small drag only resends the strips around the end of the arc, the
    // knob and the value in the centre.
    h.touch(at(-0.45 * PI));
    let sent = h.frame();
    println!("small drag: {sent}/15 strips");
    assert!(sent <= 7, "a small drag sent {sent}/15 strips");

    h.touch(at(0.25 * PI));
    let _ = h.frame();
    h.touch(None);
    let _ = h.frame();
    assert_eq!(h.instance.program().target, 30.0);
    h.save("dragged");

    // Tap `−` twice.
    for _ in 0..2 {
        h.touch(Some(MINUS));
        let _ = h.frame();
        h.touch(None);
        let _ = h.frame();
    }
    assert_eq!(h.instance.program().target, 29.0);
    h.save("tapped");
}

/// The center of the `−` button.
const MINUS: (f32, f32) = (90.0, 140.0);
