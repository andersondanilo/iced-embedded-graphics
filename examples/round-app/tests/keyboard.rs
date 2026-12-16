//! Fills the Wi-Fi setup with touch events through `Instance` (typing,
//! scrolling, picking a nearby network), presents it with damage tracking,
//! and writes the frames to `target/round-app/`.
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay};
use iced_embedded_graphics::TouchTracker;
use iced_embedded_graphics::core::time::{self, Instant};
use iced_embedded_graphics::core::{Point as IPoint, Size as ISize, clipboard};
use iced_embedded_graphics::runtime::Instance;
use round_app::wifi::{CONNECTION_TIME, WifiSetup};
use round_app::{R, SIZE};

use std::path::PathBuf;

struct Harness {
    instance: Instance<WifiSetup>,
    renderer: R,
    display: SimulatorDisplay<Rgb565>,
    buffer: Vec<Rgb565>,
    tracker: TouchTracker,
}

impl Harness {
    fn new() -> Self {
        Self {
            instance: Instance::new(
                WifiSetup::default(),
                ISize::new(SIZE as f32, SIZE as f32),
            ),
            renderer: R::new(),
            display: SimulatorDisplay::new(Size::new(SIZE, SIZE)),
            buffer: vec![Rgb565::BLACK; SIZE as usize * 16],
            tracker: TouchTracker::new(),
        }
    }

    fn app(&self) -> &WifiSetup {
        self.instance.program()
    }

    /// Updates and redraws if needed, until nothing changes; returns the
    /// strips sent.
    fn frame(&mut self) -> usize {
        let mut sent = 0;

        loop {
            let _ = self
                .instance
                .update(&mut self.renderer, &mut clipboard::Null);

            if !self.instance.is_redraw_needed(Instant::ZERO) {
                return sent;
            }

            self.instance.redraw(
                Instant::ZERO,
                &mut self.renderer,
                &mut clipboard::Null,
            );
            sent += self
                .renderer
                .present_damaged(
                    &mut self.display,
                    &mut self.buffer,
                    self.instance.background_color(),
                )
                .unwrap();
        }
    }

    /// Taps a point; returns the strips sent.
    fn tap(&mut self, (x, y): (f32, f32)) -> usize {
        let mut sent = 0;

        for sample in [Some(IPoint::new(x, y)), None] {
            if let Some(event) = self.tracker.update(sample) {
                self.instance.queue_event(event);
            }

            sent += self.frame();
        }

        sent
    }

    /// Drags a finger in a straight line, one sample per frame.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        for i in 0..=8 {
            let t = i as f32 / 8.0;
            let sample = IPoint::new(
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t,
            );

            if let Some(event) = self.tracker.update(Some(sample)) {
                self.instance.queue_event(event);
            }

            let _ = self.frame();
        }

        if let Some(event) = self.tracker.update(None) {
            self.instance.queue_event(event);
        }

        let _ = self.frame();
    }

    fn type_text(&mut self, keys: &[(f32, f32)]) {
        for &key in keys {
            let sent = self.tap(key);
            println!("key tap: {sent} strips");
            // Two frames (press and release): the key's row and the input.
            assert!(sent <= 10, "a key tap sent {sent} strips in 2 frames");
        }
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

/// The centre of a key of the round 240×240 keyboard: `row` 0 to 3 from
/// the top and `start` and `weight` in units (a letter is 2 units, the row
/// has `units` in all), as laid out by `iced_embedded_graphics::keyboard`.
fn key(row: i32, start: i32, weight: i32, units: i32) -> (f32, f32) {
    let (top, height, radius) = (108, 24, 118);
    let y0 = top + row * height;
    let dy = (y0 - 120).abs().max((y0 + height - 120).abs());
    let half = ((radius * radius - dy * dy) as f32).sqrt() as i32;
    let (left, width) = (120 - half, 2 * half);
    let x0 = left + width * start / units;
    let x1 = left + width * (start + weight) / units;

    ((x0 + x1) as f32 / 2.0, (y0 + height / 2) as f32)
}

/// A letter of the letters page.
fn letter(c: char) -> (f32, f32) {
    let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];

    for (row, letters) in rows.iter().enumerate() {
        if let Some(i) = letters.find(c) {
            let (offset, units) = [(0, 20), (0, 18), (3, 20)][row];
            return key(row as i32, offset + 2 * i as i32, 2, units);
        }
    }

    panic!("no key for {c}");
}

const SHIFT: (f32, f32) = (34.0, 168.0);
/// The first key of the bottom row: `123` on letters, `ABC` on symbols.
const PAGE: (f32, f32) = (51.0, 192.0);

fn enter() -> (f32, f32) {
    key(3, 12, 3, 18)
}

/// The network input, with the keyboard hidden and shown.
const NETWORK: (f32, f32) = (120.0, 71.0);
const NETWORK_ABOVE_KEYBOARD: (f32, f32) = (120.0, 50.0);
/// The Connect button, with the keyboard shown and the form scrolled to
/// the end.
const CONNECT_SCROLLED: (f32, f32) = (120.0, 43.0);

#[test]
fn fill_in_the_form_with_the_keyboard() {
    let mut h = Harness::new();

    assert_eq!(h.frame(), 15, "the first frame sends every strip");
    h.save("wifi_initial");

    // Focusing the network shows the keyboard.
    let _ = h.tap(NETWORK);
    assert!(h.app().keyboard, "the keyboard is shown on focus");
    h.save("wifi_keyboard");

    h.type_text(&[letter('h'), letter('o'), letter('m'), letter('e')]);
    assert_eq!(h.app().network, "home");
    h.save("wifi_typed");

    // Tapping the input again (to move the cursor) keeps the keyboard.
    let _ = h.tap(NETWORK_ABOVE_KEYBOARD);
    assert!(h.app().keyboard);

    // Enter moves the focus to the password (a widget operation task):
    // the keyboard stays up and types there.
    let _ = h.tap(enter());
    assert!(h.app().keyboard, "the keyboard stays up");

    h.type_text(&[SHIFT, letter('s'), letter('e'), letter('c')]);
    h.type_text(&[
        letter('r'),
        letter('e'),
        letter('t'),
        PAGE,
        key(0, 0, 2, 20),
    ]);
    assert_eq!(h.app().password, "Secret1");
    h.save("wifi_password");

    // Connect is below the keyboard's top: drag the form up to reach it.
    // The drag scrolls without unfocusing the password.
    h.drag((120.0, 95.0), (120.0, 15.0));
    assert!(h.app().keyboard, "dragging keeps the input focused");
    h.save("wifi_scrolled");

    // A tap (no movement) on the scrolled content presses Connect.
    let _ = h.tap(CONNECT_SCROLLED);
    assert!(!h.app().keyboard);
    assert_eq!(h.app().connecting.as_deref(), Some("home"));
    h.save("wifi_connecting");

    // The simulated connection is a task that completes after 2 s of the
    // frame clock.
    time::set_now(Instant::from_micros(1_999_999));
    let _ = h.frame();
    assert_eq!(h.app().connected, None);
    time::set_now(Instant::ZERO + CONNECTION_TIME);
    let _ = h.frame();
    assert_eq!(h.app().connecting, None);
    assert_eq!(h.app().connected.as_deref(), Some("home"));
    h.save("wifi_connected");

    // With the keyboard hidden, drag the nearby networks up and pick one.
    // The drag starts on a network button and still scrolls
    // (`drag_to_scroll`).
    h.drag((120.0, 200.0), (120.0, 40.0));
    h.save("wifi_nearby");
    assert_eq!(h.app().network, "home", "a drag is not a tap");

    let _ = h.tap((120.0, 80.0));
    assert_eq!(h.app().network, "Library");
    assert_eq!(h.app().connecting, None);
}
