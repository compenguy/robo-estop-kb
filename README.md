# Robo E-Stop Keyboard

Arduino project for **Adafruit QT Py RP2040** with the **Stemma QT LED Arcade Button 1x4** I2C board. The device presents as a **USB HID Keyboard**; each of the four arcade buttons sends a hardcoded key sequence, and each button’s LED can be turned on or off via an **LED usage page**–style interface (HID keyboard LED report + Serial commands).

This firmware uses the **Adafruit TinyUSB** library for USB (HID Keyboard + CDC Serial).

## Hardware

- **MCU:** [Adafruit QT Py RP2040](https://www.adafruit.com/product/4900)
- **I2C board:** [Adafruit LED Arcade Button 1x4 – STEMMA QT](https://www.adafruit.com/product/5296) (four LED-lit arcade buttons, I2C via seesaw)

## Suggested parts for completing the project

To build the full setup with the Arcade Button 1x4 board, you will need the following (available from [Adafruit](https://www.adafruit.com) and other suppliers):

**Arcade buttons (to plug into the 1x4 board):**

- Arcade Button with LED – 30mm Translucent Green  
- Arcade Button with LED – 30mm Translucent Blue  
- Large Arcade Button with LED – 60mm Red  
- Large Arcade Button with LED – 60mm Yellow  

**Wiring:**

- **0.11"** arcade button quick-connect wire pairs – for **30mm** buttons (both switch and LED terminals).  
- **0.25"** arcade button and switch quick-connect wires – for **60mm** button **LED** terminals.  
- **0.187"** arcade button and switch quick-connect wires – for **60mm** button **switch** terminals (different size than the LED terminals).  
- STEMMA QT / Qwiic JST SH 4-pin cable, 50mm long – to connect the 1x4 board to the QT Py.

**Compatibility note:** The 1x4 board has four JST XH 2-pin sockets (four for switches, four for LEDs). All listed buttons are compatible. 30mm buttons use 0.11" quick-connects for both switch and LED. 60mm buttons use 0.25" for the LED and **0.187"** for the switch—so you need both the 0.25" and 0.187" wire packs if you use 60mm buttons. The STEMMA QT cable must be JST SH 4-pin (not JST XH); the 1x4 board’s I2C port is STEMMA QT (JST SH).

## Wiring

Connect the Arcade Button 1x4 board to the QT Py using the **STEMMA QT** connector:

| Arcade board | QT Py RP2040 |
|--------------|--------------|
| SDA (blue)   | SDA (GPIO 4) |
| SCL (yellow) | SCL (GPIO 5) |
| GND (black)  | GND          |
| VIN (red)    | 3V           |

No soldering needed if using the STEMMA QT cable.

## USB interfaces

The firmware exposes:

1. **HID Keyboard** – button presses send key sequences to the host.
2. **CDC Serial** – for LED control and optional debug (115200 8N1).

## Button key sequences (hardcoded)

Edit `src/main.cpp` to change what each button sends:

| Button | Name     | Key sent   | Function in code              |
|--------|----------|------------|--------------------------------|
| 1      | E-Stop   | Spacebar   | `send_estop_sequence()`      |
| 2      | Disable  | Enter      | `send_disable_sequence()`    |
| 3      | A-Stop   | Backspace  | `send_astop_sequence()`      |
| 4      | Enable   | Backslash  | `send_enable_sequence()`     |

To change key mappings, edit the `send_key()` calls in these functions or add new `HID_KEY_*` codes and use `send_key()` in `src/main.cpp`.

## LED control (HID indicator output report)

Each button has an LED. LED state is updated only via the HID **set_report** callback. The device uses **general device indicators** from the HID LED usage page (0x08) instead of keyboard LEDs:

| Bit | HID LED usage | Button LED |
|-----|----------------|------------|
| 0   | **Busy** (0x2C)  | LED 1 (E-Stop)   |
| 1   | **Ready** (0x2D)  | LED 2 (Disable)  |
| 2   | **Remote** (0x30) | LED 3 (A-Stop)   |
| 3   | **Error** (0x39)   | LED 4 (Enable)   |

The callback checks `report_id` (0) and reads the 1-byte report data; the lower 4 bits drive the four LEDs. The host sends an output report with report ID 0; set bits turn the corresponding indicator LED on.

## Build and upload

### PlatformIO (recommended)

```bash
cd /path/to/robo-estop-kb
pio run
pio run -t upload
```

If your platform uses a different board id (e.g. `pico`), set it in `platformio.ini`:

```ini
board = pico
```

Then in the IDE or CLI, choose the **Adafruit QT Py RP2040** board if your platform supports it.

### First-time upload (RP2040 bootloader)

1. Hold **BOOT** on the QT Py.
2. Plug in USB (or press Reset while holding BOOT).
3. Release BOOT when the **RPI-RP2** drive appears.
4. Copy the built `.uf2` from `.pio/build/<env>/firmware.uf2` onto RPI-RP2.
5. The board resets and runs the firmware; later uploads can use normal `pio run -t upload`.

## Dependencies

- **Adafruit Seesaw** – for the Arcade Button 1x4 I2C board  
- **Adafruit TinyUSB** – USB stack (HID Keyboard + CDC Serial)  

Both are listed in `platformio.ini` `lib_deps` and are installed automatically.

## USB vendor ID, product ID, and strings

On **Earle Philhower RP2040**, `TinyUSB_Device_Init()` runs **before** `setup()` and calls `TinyUSBDevice.begin()`, so the first enumeration may briefly use the board default (e.g. `239a:80f7` for QT Py RP2040). This firmware registers HID in `setup()`, then calls `setManufacturerDescriptor`, `setProductDescriptor`, `setID`, and **`detach()` / `attach()`** so the host re-enumerates with the composite keyboard + serial device and your chosen IDs.

Edit **`USB_CUSTOM_VID`** and **`USB_CUSTOM_PID`** (and the string literals) in **`src/main.cpp`** if you want different values. Compile-time `USB_VID` in `platformio.ini` often does **not** affect the framework’s pre-`setup()` `begin()`, so runtime `setID` + re-enumeration is the reliable approach here.

## Adafruit TinyUSB and uploads

This project uses the **Adafruit TinyUSB** stack (build flag `USE_TINYUSB`). You must call `Serial.begin(115200)` in `setup()` so the USB CDC port is available for automatic upload from the IDE/PlatformIO. If the board does not enter upload mode, hold **BOOT** and press **Reset**, then upload (or copy the `.uf2` to the RPI-RP2 drive).

## License

Use and modify as you like; no warranty.
