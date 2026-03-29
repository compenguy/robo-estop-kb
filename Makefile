# Bare-metal Rust (thumbv6m). Flash/run: picotool over USB only (no SWD, no RPI-RP2 mount/copy).
#
# Pipeline: ELF -> UF2 (elf2uf2-rs) -> picotool load. One-time: make prepare.

TARGET ?= thumbv6m-none-eabi
HOST_TARGET ?= x86_64-unknown-linux-gnu
PROFILE ?= release
ELF := target/$(TARGET)/$(PROFILE)/robo-estop-rp2040
UF2 = $(ELF).uf2

prepare: prepare-rust prepare-elf2uf2 prepare-picotool-help

prepare-rust:
	rustup target add $(TARGET)

prepare-elf2uf2:
	cargo install elf2uf2-rs --locked

prepare-picotool-help:
	@echo "For make flash / cargo run: install picotool on PATH (e.g. download from https://github.com/raspberrypi/pico-sdk-tools/releases and put in ~/.local/bin or similar)"

all: build

build:
	$(info CARGO $(PROFILE))
	@cargo build --$(PROFILE)

uf2: build
	$(info ELF2UF2 $(ELF) $(UF2))
	@elf2uf2-rs "$(ELF)" "$(UF2)"

# Flash via picotool (BOOTSEL / USB bootloader).
flash: uf2
	$(info PICOTOOL $(UF2))
	@picotool load "$(UF2)" -x

clean:
	$(info CLEAN)
	@cargo clean

usb-ledctl:
	cargo build --features host-tools --target $(HOST_TARGET) --bin $@
