//! The round thermostat of `examples/round-app` on the ESP32-2424S012:
//! ESP32-C3, 1.28" round IPS 240×240 (GC9A01, SPI) and CST816D touch (I2C).
//!
//! ```sh
//! cargo run --release   # needs espflash: cargo install espflash
//! ```
//!
//! If the colors or the orientation look wrong on your board revision,
//! change the constants below.
#![no_std]
#![no_main]

extern crate alloc;

mod cst816d;

use alloc::vec;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::i2c::master::{self as i2c, I2c};
use esp_hal::spi::{self, master::Spi};
use esp_hal::time::{Duration, Instant as HalInstant, Rate};
use esp_println::println;
use iced_embedded_graphics::TouchTracker;
use iced_embedded_graphics::core::time::{self, Instant};
use iced_embedded_graphics::core::{Point, Size, clipboard};
use iced_embedded_graphics::runtime::Instance;
use mipidsi::interface::SpiInterface;
use mipidsi::models::GC9A01;
use mipidsi::options::{ColorInversion, ColorOrder, Orientation, Rotation};
use round_app::{R, SIZE, Thermostat};

use cst816d::Cst816d;

esp_bootloader_esp_idf::esp_app_desc!();

/// SPI clock of the display. The GC9A01 is usually fine up to 80 MHz.
const SPI_MHZ: u32 = 40;
/// IPS GC9A01 panels need inverted colors; flip this if black looks white.
const COLOR_INVERSION: ColorInversion = ColorInversion::Inverted;
/// Flip this if red and blue are swapped.
const COLOR_ORDER: ColorOrder = ColorOrder::Bgr;
/// The panel is mounted upside down on this board.
const ROTATION: Rotation = Rotation::Deg180;
/// Whether touch coordinates must be rotated by 180° like the panel.
const ROTATE_TOUCH: bool = true;
/// Rows per strip: 240 × 16 RGB565 = 7.5 KB of RAM.
const STRIP_ROWS: usize = 16;
/// How often the touch controller is polled.
const TOUCH_INTERVAL: Duration = Duration::from_millis(10);

#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(
        esp_hal::Config::default().with_cpu_clock(CpuClock::max()),
    );
    esp_alloc::heap_allocator!(size: 160 * 1024);

    let mut delay = BusyDelay;

    // Display: SPI2 (SCLK 6, MOSI 7, CS 10), DC 2, backlight 3, no reset.
    let spi = Spi::new(
        peripherals.SPI2,
        spi::master::Config::default()
            .with_frequency(Rate::from_mhz(SPI_MHZ))
            .with_mode(spi::Mode::_0),
    )
    .expect("valid SPI configuration")
    .with_sck(peripherals.GPIO6)
    .with_mosi(peripherals.GPIO7);

    let cs =
        Output::new(peripherals.GPIO10, Level::High, OutputConfig::default());
    let dc =
        Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default());
    let spi =
        ExclusiveDevice::new_no_delay(spi, cs).expect("CS pin is infallible");

    let mut spi_buffer = [0_u8; 1024];
    let mut display = mipidsi::Builder::new(
        GC9A01,
        SpiInterface::new(spi, dc, &mut spi_buffer),
    )
    .display_size(SIZE as u16, SIZE as u16)
    .invert_colors(COLOR_INVERSION)
    .color_order(COLOR_ORDER)
    .orientation(Orientation::default().rotate(ROTATION))
    .init(&mut delay)
    .expect("display initialization");

    let _backlight =
        Output::new(peripherals.GPIO3, Level::High, OutputConfig::default());

    // Touch: I2C0 (SDA 4, SCL 5), reset 1. The interrupt line (GPIO 0) is
    // not needed because the controller is polled.
    let i2c = I2c::new(
        peripherals.I2C0,
        i2c::Config::default().with_frequency(Rate::from_khz(400)),
    )
    .expect("valid I2C configuration")
    .with_sda(peripherals.GPIO4)
    .with_scl(peripherals.GPIO5);

    let mut touch_reset =
        Output::new(peripherals.GPIO1, Level::High, OutputConfig::default());
    let mut touch = Cst816d::new(i2c, &mut touch_reset, &mut delay);

    // The UI.
    let mut renderer = R::new();
    let mut instance = Instance::new(
        Thermostat::default(),
        Size::new(SIZE as f32, SIZE as f32),
    );
    let mut strip = vec![Rgb565::BLACK; SIZE as usize * STRIP_ROWS];
    let mut tracker = TouchTracker::new();
    let mut next_touch = HalInstant::now();

    println!("iced-embedded-graphics on the ESP32-2424S012");

    loop {
        let now = Instant::from_micros(
            HalInstant::now().duration_since_epoch().as_micros(),
        );
        time::set_now(now);

        if HalInstant::now() >= next_touch {
            next_touch = HalInstant::now() + TOUCH_INTERVAL;

            let sample = touch.read().map(|(x, y)| {
                let max = SIZE as u16 - 1;
                let (x, y) = if ROTATE_TOUCH {
                    (max.saturating_sub(x), max.saturating_sub(y))
                } else {
                    (x.min(max), y.min(max))
                };

                Point::new(f32::from(x), f32::from(y))
            });

            if let Some(event) = tracker.update(sample) {
                instance.queue_event(event);
            }
        }

        let _ = instance.update(&mut renderer, &mut clipboard::Null);

        if instance.is_redraw_needed(now) {
            let start = HalInstant::now();
            instance.redraw(now, &mut renderer, &mut clipboard::Null);
            let drawn = HalInstant::now();

            let sent = renderer
                .present_damaged(
                    &mut display,
                    &mut strip,
                    instance.background_color(),
                )
                .unwrap_or_else(|_| {
                    renderer.invalidate();
                    0
                });

            if sent > 0 {
                println!(
                    "frame: ui {} ms, present {} ms, {} strips, {} primitives",
                    (drawn - start).as_millis(),
                    drawn.elapsed().as_millis(),
                    sent,
                    renderer.primitive_count(),
                );
            }
        } else {
            embedded_hal::delay::DelayNs::delay_ms(&mut delay, 2);
        }
    }
}

/// A busy-waiting delay on the system timer (esp-hal's `Delay` is still
/// behind its `unstable` feature).
struct BusyDelay;

impl embedded_hal::delay::DelayNs for BusyDelay {
    fn delay_ns(&mut self, ns: u32) {
        let end = HalInstant::now()
            + Duration::from_micros(u64::from(ns).div_ceil(1000));

        while HalInstant::now() < end {}
    }
}
