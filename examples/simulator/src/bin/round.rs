//! The round UIs of `examples/round-app` as they run on the
//! ESP32-2424S012 (240×240 GC9A01), in the SDL simulator.
//!
//! ```sh
//! cargo run -p simulator --bin round                # the thermostat
//! cargo run -p simulator --bin round -- --app wifi  # the on-screen keyboard
//! cargo run -p simulator --bin round -- --app extra-widgets  # arc, gauge, clock, list, calendar...
//! cargo run -p simulator --bin round -- --scale 1   # real size
//! ```
//!
//! The mouse acts as a finger (press, drag, release), the screen is
//! presented with damage tracking in 16-row strips, and pixels outside the
//! circle are hidden like on the real panel. The number of strips sent per
//! frame is printed.
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics_simulator::sdl2::{Keycode, MouseButton};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};
use iced_embedded_graphics::TouchTracker;
use iced_embedded_graphics::core::time::Instant;
use iced_embedded_graphics::core::{Point as IPoint, Size as ISize, clipboard};
use iced_embedded_graphics::runtime::{Instance, Program};
use round_app::extra_widgets::ExtraWidgets;
use round_app::wifi::WifiSetup;
use round_app::{R, SIZE, Thermostat};

const STRIP_ROWS: usize = 16;

fn main() {
    match arg("--app").as_deref() {
        None | Some("thermostat") => run(Thermostat::default()),
        Some("wifi") => run(WifiSetup::default()),
        Some("extra-widgets") => run(ExtraWidgets::default()),
        Some(app) => {
            panic!("unknown app {app}: use thermostat, wifi or extra-widgets")
        }
    }
}

fn run<P: Program<Renderer = R>>(program: P) {
    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(SIZE, SIZE));
    let mut window = Window::new(
        "ESP32-2424S012 (GC9A01 240×240)",
        &OutputSettingsBuilder::new().scale(scale()).build(),
    );

    let mut renderer = R::new();
    let mut instance =
        Instance::new(program, ISize::new(SIZE as f32, SIZE as f32));
    let mut strip = vec![Rgb565::BLACK; SIZE as usize * STRIP_ROWS];
    let mut tracker = TouchTracker::new();
    let mut finger: Option<IPoint> = None;

    loop {
        window.update(&display);

        for event in window.events() {
            match event {
                SimulatorEvent::Quit
                | SimulatorEvent::KeyDown {
                    keycode: Keycode::Escape,
                    ..
                } => return,
                SimulatorEvent::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    point,
                } => finger = Some(IPoint::new(point.x as f32, point.y as f32)),
                SimulatorEvent::MouseMove { point } if finger.is_some() => {
                    finger = Some(IPoint::new(point.x as f32, point.y as f32));
                }
                SimulatorEvent::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => finger = None,
                _ => {}
            }
        }

        // A touch controller is polled: one sample per frame.
        if let Some(event) = tracker.update(finger) {
            instance.queue_event(event);
        }

        let _ = instance.update(&mut renderer, &mut clipboard::Null);

        let now = Instant::now();

        if instance.is_redraw_needed(now) {
            instance.redraw(now, &mut renderer, &mut clipboard::Null);

            let sent = renderer
                .present_damaged(
                    &mut display,
                    &mut strip,
                    instance.background_color(),
                )
                .expect("the simulator display cannot fail");

            if sent > 0 {
                println!(
                    "sent {sent}/{} strips",
                    (SIZE as usize).div_ceil(STRIP_ROWS)
                );
            }

            mask_round(&mut display);
        }

        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// The window scale from `--scale N` (2 by default).
fn scale() -> u32 {
    arg("--scale").map_or(2, |value| {
        value
            .parse()
            .ok()
            .filter(|scale| *scale > 0)
            .expect("--scale expects a positive integer")
    })
}

/// The value after a command line option, if given.
fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if arg == name {
            return Some(
                args.next()
                    .unwrap_or_else(|| panic!("{name} expects a value")),
            );
        }
    }

    None
}

/// Hides the pixels outside the circle, which the round panel does not
/// show.
fn mask_round(display: &mut SimulatorDisplay<Rgb565>) {
    let r = SIZE as i32 / 2;
    let outside = display.bounding_box().points().filter(|p| {
        let (dx, dy) = (2 * (p.x - r) + 1, 2 * (p.y - r) + 1);
        dx * dx + dy * dy > 4 * r * r
    });

    let _ = display.draw_iter(outside.map(|p| Pixel(p, Rgb565::BLACK)));
}
