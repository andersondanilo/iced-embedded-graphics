//! A bare-metal smoke test for `iced_embedded_graphics`.
//!
//! It links a small application with the renderer (text, quads, icons,
//! canvas and images) for `riscv32imc-unknown-none-elf`, the target of the
//! ESP32-C2, and presents it in 16-row RGB565 strips to a display that
//! discards the pixels. It does not depend on any HAL, so it does not run on
//! a device; it proves that the stack links without `std`, atomics
//! compare-and-swap or an FPU, and shows how much flash it takes.
//!
//! ```sh
//! cargo build -p riscv-smoke --release --target riscv32imc-unknown-none-elf
//! ```
#![no_std]
#![no_main]

extern crate alloc;

use core::convert::Infallible;
use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::primitives::Rectangle;
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::time::{self, Instant};
use iced_embedded_graphics::core::{
    Bytes, Color, Element, Event, Length, Point, Size as ISize, clipboard,
    image, mouse, touch,
};
use iced_embedded_graphics::runtime::{Instance, Program, Task};
use iced_embedded_graphics::widget::canvas::{
    self, Frame, Geometry, Path, Stroke,
};
use iced_embedded_graphics::widget::{
    Theme, button, center, checkbox, column, progress_bar, row, slider, text,
    toggler,
};

use alloc::vec;
use alloc::vec::Vec;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;

type R = Renderer<Rgb565>;

/// A 2×2 RGB565 icon stored in flash.
static ICON: [u8; 8] = [0x00, 0xf8, 0xe0, 0x07, 0x1f, 0x00, 0xff, 0xff];

struct Thermostat {
    target: f32,
    heating: bool,
    eco: bool,
}

#[derive(Debug, Clone)]
enum Message {
    TargetChanged(f32),
    HeatingToggled(bool),
    EcoToggled(bool),
    Reset,
}

impl Program for Thermostat {
    type Message = Message;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TargetChanged(target) => self.target = target,
            Message::HeatingToggled(heating) => self.heating = heating,
            Message::EcoToggled(eco) => self.eco = eco,
            Message::Reset => self.target = 21.0,
        }

        Task::none()
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let icon = image::Handle::from_raw(
            2,
            2,
            image::Format::Rgb565Le,
            Bytes::from_static(&ICON),
        );

        center(
            column![
                row![
                    iced_embedded_graphics::widget::image(icon)
                        .width(16)
                        .height(16),
                    text!("Target: {:.1} °C", self.target).size(20),
                ]
                .spacing(8),
                slider(10.0..=30.0, self.target, Message::TargetChanged)
                    .step(0.5_f32),
                progress_bar(10.0..=30.0, self.target),
                canvas::Canvas::new(Gauge { value: self.target })
                    .width(Length::Fill)
                    .height(60),
                row![
                    toggler(self.heating)
                        .label("Heating")
                        .on_toggle(Message::HeatingToggled),
                    checkbox(self.eco)
                        .label("Eco")
                        .on_toggle(Message::EcoToggled),
                ]
                .spacing(10),
                button("Reset").on_press(Message::Reset),
            ]
            .spacing(8),
        )
        .into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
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
        bounds: iced_embedded_graphics::core::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<R>> {
        let mut frame = Frame::new(renderer, bounds.size());
        let fraction = (self.value - 10.0) / 20.0;

        frame.fill_rectangle(
            Point::ORIGIN,
            ISize::new(frame.width() * fraction, frame.height()),
            Color::from_rgb(1.0, 0.5, 0.0),
        );
        frame.stroke(
            &Path::circle(frame.center(), 20.0),
            Stroke::default().with_width(3.0).with_color(Color::WHITE),
        );

        vec![frame.into_geometry()]
    }
}

/// A display that discards every pixel.
struct NullDisplay;

impl OriginDimensions for NullDisplay {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for NullDisplay {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for pixel in pixels {
            let _ = core::hint::black_box(pixel);
        }
        Ok(())
    }

    fn fill_contiguous<I>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let _ = core::hint::black_box(area);
        for color in colors {
            let _ = core::hint::black_box(color);
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let mut renderer = R::new();
    let mut display = NullDisplay;
    // 320 × 16 RGB565 = 10 KB strip buffer.
    let mut strip = vec![Rgb565::BLACK; (WIDTH * 16) as usize];
    let mut instance = Instance::new(
        Thermostat {
            target: 21.0,
            heating: false,
            eco: true,
        },
        ISize::new(WIDTH as f32, HEIGHT as f32),
    );

    let mut micros = 0;

    loop {
        micros += 16_667;
        let now = Instant::from_micros(micros);
        time::set_now(now);

        instance.queue_event(Event::Touch(touch::Event::FingerPressed {
            id: touch::Finger(0),
            position: Point::new(160.0, 120.0),
        }));

        let _ = instance.update(&mut renderer, &mut clipboard::Null);

        if instance.is_redraw_needed(now) {
            instance.redraw(now, &mut renderer, &mut clipboard::Null);

            let _ = renderer.present(
                &mut display,
                &mut strip,
                instance.background_color(),
            );
        }
    }
}

mod allocator {
    //! A minimal bump allocator, good enough for a link test.
    //!
    //! Use `esp-alloc` (or `embedded-alloc`) in a real application.

    use core::alloc::{GlobalAlloc, Layout};
    use core::cell::UnsafeCell;

    const HEAP_SIZE: usize = 96 * 1024;

    struct Bump {
        heap: UnsafeCell<[u8; HEAP_SIZE]>,
        next: UnsafeCell<usize>,
    }

    // SAFETY: the smoke test is single-threaded and has no interrupts.
    unsafe impl Sync for Bump {}

    unsafe impl GlobalAlloc for Bump {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: single-threaded, see above.
            let next = unsafe { &mut *self.next.get() };
            let start = next.next_multiple_of(layout.align());
            let end = start + layout.size();

            if end > HEAP_SIZE {
                return core::ptr::null_mut();
            }

            *next = end;

            // SAFETY: `start..end` is within the heap.
            unsafe { self.heap.get().cast::<u8>().add(start) }
        }

        unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
    }

    #[global_allocator]
    static ALLOCATOR: Bump = Bump {
        heap: UnsafeCell::new([0; HEAP_SIZE]),
        next: UnsafeCell::new(0),
    };
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
