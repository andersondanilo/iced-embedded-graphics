# ESP32-2424S012 example

The round thermostat of [`examples/round-app`](../round-app) running on the
**ESP32-2424S012** board:

- ESP32-C3 (`riscv32imc`, 160 MHz, 400 KB SRAM, 4 MB flash)
- 1.28" round IPS display, 240×240, 65K colors, **GC9A01** driver (SPI)
- **CST816D** capacitive touch controller (I2C)

Rendering uses `iced_embedded_graphics` with 16-row strips (7.5 KB) and
damage tracking: only the strips that changed are sent to the display.

## Pinout

| Function | GPIO |
|---|---|
| LCD SCLK | 6 |
| LCD MOSI | 7 |
| LCD CS | 10 |
| LCD DC | 2 |
| LCD backlight | 3 (high = on) |
| Touch SDA | 4 |
| Touch SCL | 5 |
| Touch INT | 0 (unused, the controller is polled) |
| Touch RST | 1 |

## Flash and run

```sh
cargo install espflash          # once
cd examples/esp32-2424s012
cargo run --release             # builds, flashes and opens the serial monitor
```

The monitor prints one line per frame that changed something: time spent
in the UI (layout + drawing commands), time spent presenting, strips sent
and primitives recorded.

This crate is not part of the repository's workspace: it has its own target
(`.cargo/config.toml`) and `Cargo.lock` (ADR 0016).

## If something looks wrong

The constants at the top of [`src/main.rs`](src/main.rs) cover the usual
differences between panel revisions:

| Symptom | Change |
|---|---|
| Colors are negative (black looks white) | `COLOR_INVERSION` |
| Red and blue are swapped | `COLOR_ORDER` |
| Image upside down | `ROTATION` |
| Touch lands on the opposite side | `ROTATE_TOUCH` |
| Garbled image | lower `SPI_MHZ` (try 20) |
| Slow full redraws | raise `SPI_MHZ` (the GC9A01 usually handles 80) |

The UI can be tried without the board:
`cargo run -p simulator --bin round` from the repository root.
