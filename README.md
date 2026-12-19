# iced_embedded_graphics

An [`embedded-graphics`](https://docs.rs/embedded-graphics) renderer for
[iced-nostd](https://crates.io/crates/iced_nostd_core), the `no_std` fork of
[iced](https://iced.rs) 0.14 for microcontrollers. The main target is the
**ESP32-C2** (`riscv32imc`, no FPU, no atomic CAS, ~272 KB SRAM), but it works
with any `embedded-graphics` `DrawTarget`, and uses the FPU on boards that
have one (ARM64, Cortex-M4F/M7, ESP32-S3...).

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
  frame, and within them only the columns that changed, which matters a lot
  on SPI displays (dragging the round thermostat's gauge sends under a tenth
  of the screen).
- **Touch input**: `TouchTracker` turns polled touch controller samples
  (CST816, FT6236, XPT2046...) into iced touch events.
- **Extra widgets** inspired by [LVGL](https://lvgl.io/docs/open/widgets):
  `arc`, `bar`, `button_matrix`, `calendar`, `gauge`, `scale`, `battery`,
  `wifi`, `signal`, `clock`, `led`, `list`, `message_box`, `toast`,
  `spinbox`, `spinner`, `roller`, `chart`, `tile_view`, `tab_view` and an
  on-screen `keyboard` that types into `text_input` by touch, on rectangular
  and round screens. See the [widget gallery](#widget-gallery).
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
- **`fpu`** feature: float math with FPU instructions, here and in
  iced-nostd, instead of the integer versions made for chips without one.
  aarch64, ARM `eabihf` (Cortex-M4F/M7) and x86 use the FPU without it;
  enable it for RISC-V with the `F` extension, the ESP32/ESP32-S3 or an FPU
  turned on with `-C target-feature`. The results are the same either way
  ([ADR 0034](docs/adr/0034-native-floats-where-there-is-an-fpu.md)).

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

Generate an EGF font from any TTF with only the characters your app
shows: flash holds glyphs, so a subset is much smaller. A 48 px Fira Sans
with the digits of a clock is 4.6 KB; with all of Latin-1, 76 KB.

```sh
cargo run -p fontgen -- --font MyFont.ttf --size 48 \
    --chars "0123456789:.°-" --out clock-48.egf
```

`--charset ascii|latin1|digits` adds a named set. The space and `?` (shown
for missing characters) are always included.

## Widget gallery

Each screenshot is a golden snapshot rendered by
[`tests/gallery.rs`](tests/gallery.rs) from exactly the code next to it
(dark theme unless noted): a test checks that the README shows the code of
the scenes, so both stay up to date (ADR 0028). `Message::*` stand for your
own messages, and `RED`, `MONTHS`, `TEMPERATURES`... for your own
constants.

### iced widgets

Text, buttons, checkboxes, radios, togglers, sliders, progress bars, text
inputs, pick lists, scrollables, containers and the rest of iced-nostd work
as in iced:

```rust,ignore
use iced_embedded_graphics::widget::{
    button, checkbox, column, pick_list, progress_bar, radio, row, slider,
    text, text_input, toggler,
};

column![
    text("Widgets").size(20),
    row![
        button("OK").on_press(Message::Ok),
        button("Off"),
        checkbox(true).label("On").on_toggle(Message::On),
        checkbox(false).label("Off").on_toggle(Message::Off),
    ]
    .spacing(6)
    .align_y(alignment::Vertical::Center),
    row![
        radio("A", 1, Some(1), Message::Choice),
        radio("B", 2, Some(1), Message::Choice),
        toggler(true).on_toggle(Message::Power),
        toggler(false).on_toggle(Message::Light),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center),
    slider(0.0..=100.0, 30.0, Message::Volume),
    progress_bar(0.0..=100.0, 70.0),
    text_input("Placeholder", "").on_input(Message::Search),
    text_input("", "Hello").on_input(Message::Name),
    pick_list(["One", "Two"], Some("One"), Message::Pick),
]
.spacing(6)
.padding(6)
```

| `Theme::Dark` | `Theme::Light` |
|---|---|
| ![iced widgets, dark](tests/snapshots/widgets_dark.png) | ![iced widgets, light](tests/snapshots/widgets_light.png) |

### Extra widgets

[`extra_widgets`](src/extra_widgets/mod.rs) adds widgets that iced lacks,
inspired by [LVGL](https://lvgl.io/docs/open/widgets). They draw arcs and circles as filled paths with vertices on a fixed angle
grid, so damage tracking only resends the strips around what changed, and
they do not need the `canvas` feature (ADR 0024). Custom widgets can draw
the same shapes with `extra_widgets::Path` and the `extra_widgets::Renderer`
trait. Each widget has a `style` method and a `Catalog` like iced widgets.

#### Arc

A value along a circular track, dragged with a finger. The value can be any
number type, like iced's slider. The indicator starts at the minimum
(normal), at the maximum (`Mode::Reverse`) or in the middle
(`Mode::Symmetrical`); the knob is optional, and an arc with a knob but no
`on_change` looks disabled.

```rust,ignore
use iced_embedded_graphics::extra_widgets::arc::{Mode, arc};

row![
    stack![
        arc(0.0..=100.0, 65.0).on_change(Message::Level).size(100),
        center(text("65").size(24)),
    ],
    column![
        arc(-50.0..=50.0, 20.0)
            .on_change(Message::Balance)
            .mode(Mode::Symmetrical)
            .thickness(6)
            .size(60),
        arc(0.0..=1.0, 0.3).mode(Mode::Reverse).knob(false).size(60),
    ]
    .spacing(4),
    column![
        // A full ring starting at the top.
        arc(0.0..=1.0, 0.75)
            .angles(Degrees(270.0), Degrees(360.0))
            .thickness(14)
            .knob(false)
            .size(70),
        // A knob without `on_change`: disabled.
        arc(0_u8..=10, 6).thickness(6).size(60),
    ]
    .spacing(4)
    .align_x(alignment::Horizontal::Center),
]
.spacing(4)
.padding(4)
.align_y(alignment::Vertical::Center)
```

![arc](tests/snapshots/extra_arc.png)

#### Bar

A value, or a range of values, as the filled part of a horizontal or
vertical track. Unlike iced's progress bar, the indicator can start
anywhere: at a second value (`start`, e.g. the low and high of the day) or
at zero, for values around a center.

```rust,ignore
use iced_embedded_graphics::extra_widgets::bar;

row![
    column![
        bar(0.0..=100.0, 70.0),
        // From the low to the high of the day.
        bar(-10.0..=40.0, 24.0).start(12.0),
        // Around zero, left or right.
        bar(-50..=50, -20).start(0),
        bar(-50..=50, 35).start(0).girth(4),
    ]
    .spacing(10)
    .width(Length::Fill),
    bar(0.0..=1.0, 0.6).vertical().length(80),
    bar(0.0..=1.0, 0.4).start(0.8).vertical().length(80),
]
.spacing(12)
.padding(8)
.align_y(alignment::Vertical::Center)
```

![bar](tests/snapshots/extra_bar.png)

#### Button matrix

Rows of labeled buttons in a single widget: cheaper than many separate
buttons, for number pads, segmented controls and toolbars. Buttons are
numbered in reading order; a button can be wider than the others of its
row, disabled, or shown as selected.

```rust,ignore
use iced_embedded_graphics::extra_widgets::button_matrix;

const PAD: &[&[&str]] = &[
    &["1", "2", "3"],
    &["4", "5", "6"],
    &["7", "8", "9"],
    &["C", "0", "OK"],
];
const MODES: &[&[&str]] = &[&["Off", "Eco", "Comfort"]];

column![
    // "C" can't be pressed yet.
    button_matrix(PAD, Message::Key).disabled(9),
    // A segmented control: "Comfort" is twice as wide and selected.
    button_matrix(MODES, Message::Mode)
        .button_width(2, 2)
        .selected(Some(2)),
]
.spacing(10)
.padding(6)
```

![button matrix](tests/snapshots/extra_button_matrix.png)

#### Calendar

A month as a grid of days, with the month and year on top and, when there
is an `on_month_change`, arrows to go to the previous and next months. The
application keeps the month shown and the selected day, and gives the
calendar today's date: it has no clock. Days of the neighbouring months
fill the grid, dimmed, and cannot be selected. Names can be translated and
the weeks can start on any day. Like the list, a day is selected when the
finger lifts close to where it went down, so a calendar on a page of a tile
view can still be swiped.

```rust,ignore
use iced_embedded_graphics::extra_widgets::{calendar, calendar::Date};

column![
    calendar(2026, 12)
        .selected(Some(Date::new(2026, 12, 17)))
        .today(Date::new(2026, 12, 15))
        .on_select(|_date| Message::Ok)
        .on_month_change(|_year, _month| Message::Ok),
]
.padding(4)
```

![calendar](tests/snapshots/extra_calendar.png)

#### Gauge

A round scale with major and minor ticks, labels, colored sections and a
needle.

```rust,ignore
use iced_embedded_graphics::extra_widgets::gauge;

row![
    gauge(0.0..=120.0, 75.0)
        .section(0.0..=30.0, BLUE)
        .section(90.0..=120.0, RED)
        .ticks(6, 3)
        .size(130),
    column![
        // A half circle with a dial face.
        gauge(-1.0..=1.0, -0.4)
            .angles(Degrees(180.0), Degrees(180.0))
            .ticks(4, 1)
            .style(|theme: &Theme| gauge::Style {
                face: Some(theme.extended_palette().background.weak.color),
                ..gauge::default(theme)
            })
            .size(100),
        // A clock-like full turn without labels.
        gauge(0.0..=60.0, 15.0)
            .angles(Degrees(270.0), Degrees(360.0))
            .ticks(12, 4)
            .labels(false)
            .size(80),
    ]
    .spacing(4),
]
.spacing(4)
.padding(4)
.align_y(alignment::Vertical::Center)
```

![gauge](tests/snapshots/extra_gauge.png)

#### Scale

A straight ruler with major and minor ticks, labels and colored sections,
horizontal or vertical: the straight sibling of the gauge, to put next to a
bar or a chart. `mirrored` moves the ticks and labels to the other side of
the line, and `format` writes the labels.

```rust,ignore
use iced_embedded_graphics::extra_widgets::{bar, scale};

row![
    column![
        // Above the line, with labels of its own.
        scale(-20..=40)
            .ticks(3, 4)
            .format(|celsius| format!("{celsius:.0}°"))
            .mirrored(),
        bar(0.0..=100.0, 70.0),
        scale(0.0..=100.0).ticks(5, 1).section(80.0..=100.0, RED),
    ]
    .spacing(4)
    .width(Length::Fill),
    row![
        scale(0.0..=1.0).vertical().length(100).ticks(4, 1),
        bar(0.0..=1.0, 0.6).vertical().length(100),
    ]
    .spacing(4),
]
.spacing(16)
.padding(8)
.align_y(alignment::Vertical::Center)
```

![scale](tests/snapshots/extra_scale.png)

#### Status icons

A `battery`, a `wifi` and a `signal` strength indicator for a status bar,
drawn at any size with filled shapes. The parts that are lit use the color
of the text, the others a dimmer one; a battery that is low turns red, and
a charging one shows a bolt. The pictures show both themes.

```rust,ignore
use iced_embedded_graphics::extra_widgets::{battery, signal, wifi};

column![
    row![
        signal(0),
        signal(2),
        signal(4),
        wifi(0),
        wifi(1),
        wifi(3),
    ]
    .spacing(10),
    row![
        battery(1.0),
        battery(0.6).charging(true),
        battery(0.15),
        battery(0.4).size(36),
        signal(3).bars(5).size(30),
        wifi(2).arcs(4).size(30),
    ]
    .spacing(10)
    .align_y(alignment::Vertical::Center),
]
.spacing(10)
.padding(8)
```

![status icons, dark](tests/snapshots/extra_indicator_dark.png)
![status icons, light](tests/snapshots/extra_indicator_light.png)

#### Clock

An analog clock with ticks, optional numbers, hands for the hours and
minutes and an optional one for the seconds. It shows the time the
application gives it (from a real-time clock, say, updated by a
subscription) and keeps no clock of its own: the hour hand moves with the
minutes and the minute hand with the seconds.

```rust,ignore
use iced_embedded_graphics::extra_widgets::clock;

row![
    clock(10, 8).second(35).numbers(true).size(130),
    clock(3, 30)
        .ticks(false)
        .style(|theme: &Theme| clock::Style {
            face: Some(theme.extended_palette().background.weak.color),
            ..clock::default(theme)
        })
        .size(90),
]
.spacing(8)
.padding(4)
.align_y(alignment::Vertical::Center)
```

![clock](tests/snapshots/extra_clock.png)

#### LED

A round light that glows, dims or goes dark.

```rust,ignore
use iced_embedded_graphics::extra_widgets::led;

row![
    led(),
    led().size(24),
    led().size(32).color(RED),
    led().size(32).color(RED).brightness(0.5),
    led().size(32).color(RED).on(false),
]
.spacing(6)
.padding(4)
.align_y(alignment::Vertical::Center)
```

| `Theme::Dark` | `Theme::Light` |
|---|---|
| ![leds, dark](tests/snapshots/extra_led_dark.png) | ![leds, light](tests/snapshots/extra_led_light.png) |

#### List

Rows of text with an optional icon (any widget) and detail, under section
headers. A row does not take the finger when it goes down: it sends its
message when the finger lifts close to where it went down, so a drag on a
row scrolls the `scrollable` the list is in, or swipes the `tile_view` it is
a page of, which a list of buttons cannot do (ADR 0020). A row without a
message looks disabled.

```rust,ignore
use iced_embedded_graphics::extra_widgets::{led, list, list::item, wifi};
use iced_embedded_graphics::widget::scrollable;

scrollable(
    list()
        .header("Networks")
        .push(
            item("Home")
                .icon(wifi(3))
                .detail("Connected")
                .selected(true)
                .on_press(Message::Pick("Home")),
        )
        .push(
            item("Office")
                .icon(wifi(1))
                .on_press(Message::Pick("Office")),
        )
        // Without a message, a row cannot be tapped.
        .push(item("Guest").icon(wifi(2)))
        .header("Devices")
        .push(
            item("Bluetooth")
                .detail("Off")
                .on_press(Message::Pick("Bluetooth")),
        )
        .push(item("Sensor").icon(led()).on_press(Message::Pick("Sensor"))),
)
```

![list](tests/snapshots/extra_list.png)

#### Message box

A modal dialog with a title, a text and buttons. Put it on top of the
screen in a `stack` while it is open: its backdrop dims the screen and keeps
touches and clicks from reaching what is behind, and tapping it sends
`on_close`.

```rust,ignore
use iced_embedded_graphics::extra_widgets::message_box;
use iced_embedded_graphics::widget::button;

let files = column![
    text("Files").size(20),
    button("report.pdf"),
    button("photo.qoi"),
]
.spacing(8)
.padding(8)
// The stack takes the size of its first layer: the whole screen.
.width(Length::Fill)
.height(Length::Fill);

stack![
    files,
    message_box("Delete?", "photo.qoi will be lost.")
        .button("Cancel", Message::Cancel)
        .button("Delete", Message::Delete)
        .on_close(Message::Cancel),
]
```

![message box](tests/snapshots/extra_message_box.png)

#### Toast

A short notification over the screen that goes away by itself. Put it in a
`stack` on top of the screen while it is shown. Unlike the message box it is
not modal: touches outside the toast reach what is behind it. It counts its
time from the redraw events, sends `on_timeout` when the time is over or
when it is tapped, and the application then drops it from the view. It can
be at the top or the bottom, and showing another text restarts the time.

```rust,ignore
use iced_embedded_graphics::core::time::Duration;
use iced_embedded_graphics::extra_widgets::toast;

stack![
    center(text("Editor")),
    toast("Settings saved")
        .duration(Duration::from_secs(2))
        .on_timeout(Message::Cancel),
]
```

![toast](tests/snapshots/extra_toast.png)

#### Spinbox

A number between a minus and a plus button: tap to step down or up, hold to
repeat (after 400 ms, every 100 ms). The application keeps the value and
gets each new one, clamped to the range or wrapped around it with `wrap`;
a button that cannot go further is disabled. The value is written with the
decimals of the step, or as `format` says.

```rust,ignore
use iced_embedded_graphics::extra_widgets::spinbox;

column![
    spinbox(16.0..=30.0, 21.5, Message::Level).step(0.5),
    // The minutes of a timer go round.
    spinbox(0..=59, 59, Message::Hour).wrap(true).text_size(20),
    // At the end of the range, the plus button is disabled.
    spinbox(0..=12, 12, Message::Hour).width(Length::Fill),
]
.spacing(8)
.padding(8)
```

![spinbox](tests/snapshots/extra_spinbox.png)

#### Spinner

An arc that turns while something is busy. It animates on its own from the
runtime's redraw requests.

```rust,ignore
use iced_embedded_graphics::extra_widgets::spinner;

row![
    spinner(),
    spinner().size(48).thickness(6),
    spinner()
        .size(48)
        .arc_length(Degrees(200.0))
        .style(|theme: &Theme| spinner::Style {
            track: None,
            ..spinner::default(theme)
        }),
]
.spacing(6)
.padding(4)
.align_y(alignment::Vertical::Center)
```

| First frame | 250 ms later |
|---|---|
| ![spinners, first frame](tests/snapshots/extra_spinner_start.png) | ![spinners, a quarter turn later](tests/snapshots/extra_spinner_quarter.png) |

#### Roller

A scroll wheel of options with the selected one in the middle: drag and
lift (the options settle on the closest one), tap an option around the
middle, or use the mouse wheel. Options are anything that borrows as a
slice (an array, a `Vec`...), like iced's pick list; `infinite(true)` wraps
them around.

```rust,ignore
use iced_embedded_graphics::extra_widgets::roller;

row![
    roller(MONTHS, Some("May"), Message::Month).visible_rows(5),
    // After 23 comes 0 again.
    roller(HOURS, Some(0), Message::Hour)
        .infinite(true)
        .text_size(20),
    roller(MONTHS, None::<&str>, Message::Month).width(Length::Fill),
]
.spacing(6)
.padding(4)
.align_y(alignment::Vertical::Center)
```

![roller](tests/snapshots/extra_roller.png)

#### Tile view

Pages side by side, swiped with a finger, with dots for the current page.
The application keeps the current page: swiping past a quarter of the width
sends the next or previous one, and the pages settle into place. A drag
only swipes when the page does not use it (an arc, a roller...), and a
swipe that starts on a button cancels the button. The picture is halfway
through a swipe.

```rust,ignore
use iced_embedded_graphics::extra_widgets::tile_view;

let room = |name, temperature| {
    center(
        column![text(name).size(14), text(temperature).size(32)]
            .align_x(alignment::Horizontal::Center),
    )
};

tile_view(0, Message::Room)
    .push(room("Living room", "21.5°"))
    .push(room("Kitchen", "19.0°"))
    .push(room("Bedroom", "18.5°"))
```

![tile view](tests/snapshots/extra_tile_view.png)

#### Tab view

A bar of tabs with a page under each: tap a tab, or swipe the page, to
change page. The application keeps the current tab and gets the new one.
The pages are those of a tile view, without the dots, so a drag on a page
that uses it (an arc, a roller...) moves that, not the pages. The bar can be
under the pages, and `swipe(false)` changes page with the tabs only.

```rust,ignore
use iced_embedded_graphics::extra_widgets::tab_view;

tab_view(1, Message::Room)
    .push("Home", center(text("Home")))
    .push("Lights", center(text("Lights")))
    .push("Climate", center(text("Climate")))
```

![tab view](tests/snapshots/extra_tab_view.png)

#### Chart

Series of values as lines (with optional dots) or grouped bars over
division lines, with optional value labels on the left. Values that are not
finite leave a gap; the range is fixed or follows the values. A series can
be a slice, an array, a `Vec` or a `VecDeque`, handy for a sliding window of
samples.

```rust,ignore
use iced_embedded_graphics::extra_widgets::chart;
use iced_embedded_graphics::extra_widgets::chart::Kind;

column![
    chart()
        .series(&TEMPERATURES, ORANGE)
        .range(15.0..=25.0)
        .labels(true)
        .height(70),
    row![
        chart()
            .series(&HUMIDITY, BLUE)
            .line_width(1)
            .points(2)
            .divisions(2, 0),
        chart()
            .kind(Kind::Bar)
            .series(&SALES, ORANGE)
            .series(&COSTS, BLUE)
            .divisions(1, 0),
    ]
    .spacing(4),
]
.spacing(4)
.padding(4)
```

![chart](tests/snapshots/extra_chart.png)

#### On-screen keyboard

Wrap the whole screen with `keyboard` and show it while a text input is
focused. Taps on its keys reach the focused `text_input` as keyboard events,
so typing, backspace, Enter (`on_submit`) and the cursor work as usual:

```rust,ignore
use iced_embedded_graphics::extra_widgets::keyboard::{Shape, keyboard};

struct Form {
    name: String,
    keyboard: bool,
    shape: Shape,
}

impl Form {
    fn update(&mut self, message: Message) {
        match message {
            Message::Keyboard(focused) => self.keyboard = focused,
            Message::NameChanged(name) => self.name = name,
        }
    }

    fn view(&self) -> Element<'_, Message, Theme, R> {
        let form = center(
            text_input("Name", &self.name)
                .id("name")
                .width(160)
                .on_input(Message::NameChanged),
        );

        keyboard(form)
            // Shape::Round or Shape::Rectangle (the default)
            .shape(self.shape)
            .visible(self.keyboard)
            .on_focus_change(Message::Keyboard)
            .into()
    }
}
```

When visible, the content is laid out above the keyboard. On a round screen
each row fits the circle. The pages are letters (tap shift once for a
capital, twice for caps lock), digits and symbols, and accented letters; the
hide key unfocuses the input. Put content that may not fit above the
keyboard in a `scrollable`: dragging it scrolls without unfocusing the
input. `drag_to_scroll(true)` does the same with the keyboard hidden, so a
list of buttons scrolls from anywhere. See ADRs 0018 to 0020.

| `Shape::Rectangle` | Symbols, `Theme::Light` |
|---|---|
| ![rectangular keyboard](tests/snapshots/keyboard_rectangle_letters.png) | ![rectangular keyboard, symbols](tests/snapshots/keyboard_rectangle_symbols_light.png) |

| `Shape::Round` | Accented letters, shifted |
|---|---|
| ![round keyboard](tests/snapshots/keyboard_round_letters.png) | ![round keyboard, accents](tests/snapshots/keyboard_round_accents_shifted.png) |

## Examples

```sh
cargo run -p simulator              # 320×240 SDL desktop demo (needs SDL2)
cargo run -p simulator --bin round  # round 240×240 thermostat (room temperature ticks every second)
cargo run -p simulator --bin round -- --app wifi  # round on-screen keyboard, focus and connection tasks
cargo run -p simulator --bin round -- --app extra-widgets  # arc, gauge, roller, chart, clock, list, spinbox, toast, calendar...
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
about **134 KB `.text` + 179 KB `.rodata`** in release (≈120 KB of that is
the default anti-aliased fonts). CI fails when it, or the ESP32-2424S012
firmware, grows past a budget (`tools/size-budget.py`).

## Development

See [AGENTS.md](AGENTS.md) for commands and conventions, and
[`docs/adr`](docs/adr/) for the architecture decisions.

## License

[MIT](LICENSE), like iced. The bundled Fira Sans fonts are under the SIL Open Font
License 1.1 (`src/text/fonts/OFL.txt`).
