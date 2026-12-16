# iced_embedded_graphics

An [`embedded-graphics`](https://docs.rs/embedded-graphics) renderer for
[iced-nostd](https://crates.io/crates/iced_nostd_core), the `no_std` fork of
[iced](https://iced.rs) 0.14 for microcontrollers. The main target is the
**ESP32-C2** (`riscv32imc`, no FPU, no atomic CAS, ~272 KB SRAM), but it works
with any `embedded-graphics` `DrawTarget`.

| Widgets (`Theme::Dark`) | Canvas |
|---|---|
| ![widgets](tests/snapshots/widgets_dark.png) | ![canvas](tests/snapshots/canvas_gauge.png) |

## Features

- **Display list + strips**: widgets record primitives; `present` replays
  them into horizontal strips of a buffer *you* provide and streams each strip
  with `fill_contiguous`. A 320×16 RGB565 strip is 10 KB; no framebuffer
  needed.
- **Damage tracking**: `present_damaged` fingerprints the primitives of each
  strip and only rasterizes and sends the strips that changed since the last
  frame, which matters a lot on SPI displays.
- **Touch input**: `TouchTracker` turns polled touch controller samples
  (CST816, FT6236, XPT2046...) into iced touch events.
- **On-screen keyboard**: `keyboard(content)` types into `text_input` by
  touch, on rectangular and round screens, with symbols and accented letters.
- **Extra widgets** inspired by [LVGL](https://lvgl.io/docs/open/widgets):
  `arc`, `gauge`, `led`, `spinner`, `roller` and `chart`, without the
  `canvas` feature.
- **Any pixel format**: `Renderer<C>` for any color that converts to/from
  `Rgb888` (`Rgb565`, `Rgb888`, `Gray8`, `BinaryColor`...), with alpha
  blending in the strip buffer.
- **Integer raster**: geometry is rounded once when recorded; raster loops
  never touch floats.
- **Anti-aliasing** (on by default): rounded corners, canvas paths and icons
  get smooth edges with integer-only coverage math. Turn it off with
  `Renderer::with_antialiasing(false)`, e.g. for monochrome displays.
- **Quads**: rounded corners, borders and linear gradient backgrounds
  (`Background::Gradient`), drawn with integer math and dithered so they do
  not band on RGB565.
- **Text**: anti-aliased, proportional **Fira Sans** by default (4-bit
  glyphs pre-rendered by `tools/fontgen`, read from flash), monospaced
  `MonoFont`s for `Font::MONOSPACE`, chosen through a type-level
  `FontProvider`; word/glyph wrapping, alignment, hit testing (`text_input`
  works), rich text spans.
- **Icons**: checkbox, pick list and scrollbar icons drawn as vector shapes.
- **`canvas`** feature: fills, strokes, dashes, transforms and text, with
  cached geometry (`Rc`).
- **`image`** feature: raw pixels (`Rgb565`, `Rgb888`, `Gray8`, 1-bit...),
  RGBA, BMP and QOI, sampled from flash while drawing (no decoded copies).

Not supported yet: shadows, canvas gradients (averaged), kerning, rotated
images/text and `text_editor`. See
[ADR 0011](docs/adr/0011-unsupported-features-shadows-gradients-rotation.md).

## Usage

```toml
[dependencies]
iced_embedded_graphics = { version = "0.1", features = ["canvas"] }
```

```rust,ignore
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use iced_embedded_graphics::{Renderer, TouchTracker};
use iced_embedded_graphics::core::{Element, Point, Size, clipboard, time};
use iced_embedded_graphics::runtime::{Instance, Program, Task};
use iced_embedded_graphics::widget::{Theme, button, column, text};

type R = Renderer<Rgb565>;

struct Counter(u32);

#[derive(Debug, Clone)]
struct Increment;

impl Program for Counter {
    type Message = Increment;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, _: Increment) -> Task<Increment> {
        self.0 += 1;
        Task::none()
    }

    fn view(&self) -> Element<'_, Increment, Theme, R> {
        column![text!("Count: {}", self.0), button("+1").on_press(Increment)].into()
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}

let mut renderer = R::new();
let mut instance = Instance::new(Counter(0), Size::new(320.0, 240.0));
let mut strip = [Rgb565::BLACK; 320 * 16]; // 10 KB
let mut tracker = TouchTracker::new();

loop {
    let now = /* your clock */;
    time::set_now(now);

    // A polled touch controller, e.g. a CST816 returning Option<(x, y)>
    let sample = touch.read().map(|(x, y)| Point::new(x as f32, y as f32));
    if let Some(event) = tracker.update(sample) {
        instance.queue_event(event);
    }

    // Events, messages, tasks and subscriptions
    instance.update(&mut renderer, &mut clipboard::Null);

    if instance.is_redraw_needed(now) {
        instance.redraw(now, &mut renderer, &mut clipboard::Null);
        // Only the strips that changed are drawn and sent
        renderer.present_damaged(&mut display, &mut strip, instance.background_color())?;
    }
}
```

### Tasks and subscriptions

`Program::update` returns a `Task` and `Program::subscription` describes
streams to keep running, like upstream iced (iced_nostd 0.2). There is no
executor to set up: `instance.update` polls them, and timers run on the
frame clock you feed with `time::set_now`:

```rust,ignore
use iced_embedded_graphics::core::time::Duration;
use iced_embedded_graphics::runtime::futures::{Subscription, time};
use iced_embedded_graphics::runtime::widget::operation;

fn update(&mut self, message: Message) -> Task<Message> {
    match message {
        // Focus another input from `update`
        Message::NameSubmitted => operation::focus("password"),
        // Async work: anything that implements `Future`
        Message::Connect => Task::perform(connect(self.network.clone()), Message::Connected),
        Message::Tick(_now) => { self.seconds += 1; Task::none() }
        // ...
    }
}

fn subscription(&self) -> Subscription<Message> {
    time::every(Duration::from_secs(1)).map(Message::Tick)
}
```

`instance.next_wakeup()` tells a power-saving loop when the next redraw or
timer is due; async loops (e.g. Embassy) can also wait on
`instance.poll(cx)`.

### On-screen keyboard

Wrap the whole screen with `keyboard` and show it while a text input is
focused. Taps on its keys reach the focused `text_input` as keyboard events,
so typing, backspace, Enter (`on_submit`) and the cursor work as usual:

```rust,ignore
use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};

fn update(&mut self, message: Message) {
    match message {
        Message::Keyboard(focused) => self.keyboard = focused,
        Message::NameChanged(name) => self.name = name,
    }
}

fn view(&self) -> Element<'_, Message, Theme, R> {
    let form = column![text_input("Name", &self.name).on_input(Message::NameChanged)];

    keyboard(form)
        .shape(Shape::Round) // or Shape::Rectangle (the default)
        .visible(self.keyboard)
        .on_focus_change(Message::Keyboard)
        .into()
}
```

When visible, the content is laid out above the keyboard. On a round screen
each row fits the circle. The pages are letters (tap shift once for a
capital, twice for caps lock), digits and symbols, and accented letters; the
hide key unfocuses the input. Put content that may not fit above the
keyboard in a `scrollable`: dragging it scrolls without unfocusing the
input. `drag_to_scroll(true)` does the same with the keyboard hidden, so a
list of buttons scrolls from anywhere. See ADRs 0018 to 0020.

### Extra widgets

`extra_widgets` adds LVGL-style widgets that iced lacks. They draw their
arcs and circles as filled paths with vertices on a fixed angle grid, so
damage tracking only resends the strips around the parts that changed (ADR
0024).

```rust,ignore
use iced_embedded_graphics::extra_widgets::{arc, chart, gauge, led, roller, spinner};

column![
    // A value along a circular track, dragged with a finger.
    arc(0.0..=100.0, self.level).on_change(Message::Level).step(1.0).size(160),
    // A round scale with ticks, labels, a red zone and a needle.
    gauge(0.0..=120.0, self.speed).section(90.0..=120.0, RED).size(120),
    // A light that glows, dims or goes dark.
    row![led().on(self.online), led().color(RED).brightness(0.5)],
    // A turning arc, animated from redraw requests.
    spinner().size(32),
    // A scroll wheel picker: drag, tap or use the mouse wheel.
    roller(&MODES, Some(&self.mode), Message::Mode).visible_rows(3),
    // Lines or bars over a grid.
    chart().series(&self.history, ORANGE).range(0.0..=100.0).height(80),
]
```

Custom widgets can draw the same shapes with `extra_widgets::Path` and the
`extra_widgets::Renderer` trait.

### Custom fonts

Pick other bundled sizes, or your own EGF fonts generated with
`tools/fontgen`, with a `FontProvider`:

```rust,ignore
use iced_embedded_graphics::fonts::fira_sans;
use iced_embedded_graphics::{Face, FontProvider, GrayFont, Renderer, closest};
use iced_embedded_graphics::core::{Font, Pixels};

static MY_ICONS: GrayFont = GrayFont::new(include_bytes!("my-icons-24.egf"));

struct MyFonts;

impl FontProvider for MyFonts {
    fn resolve(font: Font, size: Pixels) -> Face {
        if font == Font::with_name("icons") {
            return Face::Gray(&MY_ICONS);
        }

        // Only these sizes are linked into the binary.
        Face::Gray(closest(&[&fira_sans::REGULAR_16, &fira_sans::REGULAR_32], size))
    }
}

type R = Renderer<embedded_graphics::pixelcolor::Rgb565, MyFonts>;
```

`embedded-graphics` `MonoFont`s work too: `Face::Mono(&FONT_6X10)`.

## Examples

```sh
cargo run -p simulator              # 320×240 SDL desktop demo (needs SDL2)
cargo run -p simulator --bin round  # round 240×240 thermostat (room temperature ticks every second)
cargo run -p simulator --bin round -- --app wifi  # round on-screen keyboard, focus and connection tasks
cargo run -p simulator --bin round -- --app extra-widgets  # arc, gauge, LEDs, roller, spinner and chart
cargo build -p riscv-smoke --release --target riscv32imc-unknown-none-elf
```

- [`examples/esp32-2424s012`](examples/esp32-2424s012): firmware for the
  **ESP32-2424S012** (ESP32-C3, 1.28" round 240×240 GC9A01 over SPI,
  CST816D touch over I2C) running the round thermostat of
  [`examples/round-app`](examples/round-app) with damage tracking. It's a
  standalone crate: `cd examples/esp32-2424s012 && cargo run --release`
  (needs `espflash`).

| Round thermostat (`examples/round-app`) | Round keyboard (`--app wifi`) |
|---|---|
| ![round thermostat](examples/round-app/screenshot.png) | ![round keyboard](examples/round-app/keyboard.png) |

![extra widgets tour (`--app extra-widgets`)](examples/round-app/extra-widgets.png)

The bare-metal smoke binary links a full demo (text, icons, canvas, image) at
about **122 KB `.text` + 174 KB `.rodata`** in release (≈120 KB of that is
the default anti-aliased fonts).

## Development

See [AGENTS.md](AGENTS.md) for commands and conventions, and
[`docs/adr`](docs/adr/) for the architecture decisions.

## License

[MIT](LICENSE), like iced. The bundled Fira Sans fonts are under the SIL Open Font
License 1.1 (`src/text/fonts/OFL.txt`).
