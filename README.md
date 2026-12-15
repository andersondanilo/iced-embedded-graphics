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
- **Any pixel format**: `Renderer<C>` for any color that converts to/from
  `Rgb888` (`Rgb565`, `Rgb888`, `Gray8`, `BinaryColor`...), with alpha
  blending in the strip buffer.
- **Integer raster**: geometry is rounded once when recorded; raster loops
  never touch floats.
- **Anti-aliasing** (on by default): rounded corners, canvas paths and icons
  get smooth edges with integer-only coverage math. Turn it off with
  `Renderer::with_antialiasing(false)`, e.g. for monochrome displays.
- **Quads**: rounded corners and borders.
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

Not supported yet: shadows, real gradients (averaged), kerning, rotated
images/text, `text_editor` and damage tracking. See
[ADR 0011](docs/adr/0011-unsupported-features-shadows-gradients-rotation.md).

## Usage

```toml
[dependencies]
iced_embedded_graphics = { version = "0.1", features = ["canvas"] }
```

```rust,ignore
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use iced_embedded_graphics::Renderer;
use iced_embedded_graphics::core::{Element, Size, clipboard, time};
use iced_embedded_graphics::runtime::{Instance, Program};
use iced_embedded_graphics::widget::{Theme, button, column, text};

type R = Renderer<Rgb565>;

struct Counter(u32);

#[derive(Debug, Clone)]
struct Increment;

impl Program for Counter {
    type Message = Increment;
    type Theme = Theme;
    type Renderer = R;

    fn update(&mut self, _: Increment) {
        self.0 += 1;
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

loop {
    let now = /* your clock */;
    time::set_now(now);
    // touch / buttons -> instance.queue_event(..)
    instance.update(&mut renderer, &mut clipboard::Null);

    if instance.is_redraw_needed(now) {
        instance.redraw(now, &mut renderer, &mut clipboard::Null);
        renderer.present(&mut display, &mut strip, instance.background_color())?;
    }
}
```

> **Note**: in `iced_nostd_runtime` 0.1.0, `Instance::redraw` processes the
> redraw request on one `UserInterface` and draws a freshly built one, so
> widgets lose their status and draw with their *disabled* style. Until that
> is fixed upstream, drive `UserInterface` directly as
> [`examples/simulator`](examples/simulator/src/main.rs) does.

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
cargo run -p simulator   # SDL desktop demo (needs SDL2)
cargo build -p riscv-smoke --release --target riscv32imc-unknown-none-elf
```

The bare-metal smoke binary links a full demo (text, icons, canvas, image) at
about **122 KB `.text` + 174 KB `.rodata`** in release (≈120 KB of that is
the default anti-aliased fonts).

## Development

See [AGENTS.md](AGENTS.md) for commands and conventions, and
[`docs/adr`](docs/adr/) for the architecture decisions.

## License

MIT, like iced. The bundled Fira Sans fonts are under the SIL Open Font
License 1.1 (`src/text/fonts/OFL.txt`).
