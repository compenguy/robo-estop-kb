# robo-estop-rp2040 (bare-metal Rust)

- **Board:** Adafruit QT Py RP2040 (12 MHz crystal).
- **I2C1 (STEMMA QT):** SDA1 = GPIO22, SCL1 = GPIO23 @ 400 kHz to the Arcade Button 1x4 ([QT Py pinouts](https://learn.adafruit.com/adafruit-qt-py-2040/pinouts)).
- **USB:** CDC/serial telemetry reguarly reporting the state of the LEDs and buttons
- **Seesaw:** [`adafruit-seesaw`](https://crates.io/crates/adafruit-seesaw) with feature `device_arcade_button_1x4` (`ArcadeButton1x4` + `SeesawDriver`).

## Prerequisites

```bash
make prepare
```

That runs:

- `rustup target add thumbv6m-none-eabi`
- `cargo install elf2uf2-rs --locked` — **required** for flashing: `scripts/usb-flash.sh` converts the built ELF to UF2 before calling picotool (picotool loads UF2 in this flow).

You also need **[picotool](https://github.com/raspberrypi/picotool)** on your `PATH`. Download it from https://github.com/raspberrypi/pico-sdk-tools/releases and put it in your PATH.

With the board in **BOOTSEL**, `picotool load` programs the chip over USB.

## Build

```bash
cargo build --release
```

## Flash / `cargo run` (USB, picotool)

Board in **BOOTSEL** (hold **BOOT**, plug USB, or reset into the bootloader), then:

```bash
make flash
```

`cargo run` / `cargo run --release` use the same flow via `.cargo/config.toml` → [`scripts/usb-flash.sh`](scripts/usb-flash.sh) (`elf2uf2-rs` then `picotool load`).

## Linker note

`memory.x` is emitted by `build.rs` into `OUT_DIR`; `link.x` from `cortex-m-rt` includes it. Avoid stacking the same `rustflags` link args from both the repo root and `.cargo/config.toml` (duplicate `-Tlink.x` includes `memory.x` twice and errors on `BOOT2`).
