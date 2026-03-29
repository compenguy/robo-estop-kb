use std::env;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::process;

const DEFAULT_VID: u16 = 0x2E8A;
const DEFAULT_PID: u16 = 0x40B0;

const BIT_LED_ERROR: u8 = 0b0001; // e-stop
const BIT_LED_REMOTE: u8 = 0b0010; // a-stop
const BIT_LED_BUSY: u8 = 0b0100; // disable
const BIT_LED_READY: u8 = 0b1000; // enable

#[derive(Default)]
struct LedArgs {
    e_stop: Option<bool>,
    a_stop: Option<bool>,
    disable: Option<bool>,
    enable: Option<bool>,
}

fn usage() -> &'static str {
    "Usage:
  usb-ledctl [--vid <hex|dec>] [--pid <hex|dec>] [--e-stop <on|off>] [--a-stop <on|off>] [--disable <on|off>] [--enable <on|off>]

Examples:
  usb-ledctl --e-stop on
  usb-ledctl --a-stop on --disable on
  usb-ledctl --e-stop off --a-stop off --disable off --enable off
  usb-ledctl --vid 0x2e8a --pid 0x40b0 --enable on

Notes:
  - Unspecified LEDs default to off for each request.
  - This sends one HID output report where bits map as:
      bit0=Error(e-stop), bit1=Remote(a-stop), bit2=Busy(disable), bit3=Ready(enable)"
}

fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "on" | "true" => Ok(true),
        "0" | "off" | "false" => Ok(false),
        _ => Err(format!("invalid state '{value}', expected on/off")),
    }
}

fn parse_u16(value: &str) -> Result<u16, String> {
    if let Some(rest) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u16::from_str_radix(rest, 16).map_err(|e| format!("invalid hex number '{value}': {e}"))
    } else {
        value
            .parse::<u16>()
            .map_err(|e| format!("invalid decimal number '{value}': {e}"))
    }
}

fn parse_hid_id(id: &str) -> Option<(u16, u16)> {
    let mut parts = id.split(':');
    let _bus = parts.next()?;
    let vid = parts.next()?;
    let pid = parts.next()?;
    let vid = u16::from_str_radix(vid, 16).ok()?;
    let pid = u16::from_str_radix(pid, 16).ok()?;
    Some((vid, pid))
}

fn hidraw_path_for_vid_pid(vid: u16, pid: u16) -> Result<String, String> {
    let hidraw_root = Path::new("/sys/class/hidraw");
    let entries = fs::read_dir(hidraw_root)
        .map_err(|e| format!("failed to read {}: {e}", hidraw_root.display()))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("failed to enumerate hidraw entries: {e}"))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("hidraw") {
            continue;
        }

        let uevent_path = entry.path().join("device/uevent");
        let Ok(uevent) = fs::read_to_string(&uevent_path) else {
            continue;
        };

        let mut found_match = false;
        for line in uevent.lines() {
            if let Some(hid_id) = line.strip_prefix("HID_ID=") {
                if let Some((entry_vid, entry_pid)) = parse_hid_id(hid_id) {
                    if entry_vid == vid && entry_pid == pid {
                        found_match = true;
                        break;
                    }
                }
            }
        }

        if found_match {
            return Ok(format!("/dev/{name}"));
        }
    }

    Err(format!(
        "no matching hidraw device for {:04x}:{:04x}",
        vid, pid
    ))
}

fn next_value<I>(args: &mut I, flag: &str) -> Result<String, String>
where
    I: Iterator<Item = String>,
{
    args.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn compute_led_bits(args: &LedArgs) -> u8 {
    let mut bits = 0u8;

    if args.e_stop.unwrap_or(false) {
        bits |= BIT_LED_ERROR;
    }
    if args.a_stop.unwrap_or(false) {
        bits |= BIT_LED_REMOTE;
    }
    if args.disable.unwrap_or(false) {
        bits |= BIT_LED_BUSY;
    }
    if args.enable.unwrap_or(false) {
        bits |= BIT_LED_READY;
    }

    bits
}

fn main() {
    let mut args = env::args().skip(1);
    let mut vid = DEFAULT_VID;
    let mut pid = DEFAULT_PID;
    let mut leds = LedArgs::default();

    while let Some(arg) = args.next() {
        let parse_result: Result<(), String> = match arg.as_str() {
            "-h" | "--help" => {
                println!("{}", usage());
                return;
            }
            "--vid" => {
                match next_value(&mut args, "--vid").and_then(|v| parse_u16(&v)) {
                    Ok(v) => {
                        vid = v;
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "--pid" => {
                match next_value(&mut args, "--pid").and_then(|v| parse_u16(&v)) {
                    Ok(v) => {
                        pid = v;
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "--e-stop" => {
                match next_value(&mut args, "--e-stop").and_then(|v| parse_bool(&v)) {
                    Ok(v) => {
                        leds.e_stop = Some(v);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "--a-stop" => {
                match next_value(&mut args, "--a-stop").and_then(|v| parse_bool(&v)) {
                    Ok(v) => {
                        leds.a_stop = Some(v);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "--disable" => {
                match next_value(&mut args, "--disable").and_then(|v| parse_bool(&v)) {
                    Ok(v) => {
                        leds.disable = Some(v);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            "--enable" => {
                match next_value(&mut args, "--enable").and_then(|v| parse_bool(&v)) {
                    Ok(v) => {
                        leds.enable = Some(v);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            _ => Err(format!("unknown argument '{arg}'")),
        };

        if let Err(err) = parse_result {
            eprintln!("{err}\n\n{}", usage());
            process::exit(2);
        }
    }

    if leds.e_stop.is_none()
        && leds.a_stop.is_none()
        && leds.disable.is_none()
        && leds.enable.is_none()
    {
        eprintln!("no LED states provided\n\n{}", usage());
        process::exit(2);
    }

    let led_bits = compute_led_bits(&leds);
    let report = [0x00, led_bits];
    let hidraw_path = match hidraw_path_for_vid_pid(vid, pid) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("{err}");
            process::exit(1);
        }
    };

    let mut device = match OpenOptions::new().write(true).open(&hidraw_path) {
        Ok(device) => device,
        Err(err) => {
            eprintln!("failed to open {hidraw_path}: {err}");
            process::exit(1);
        }
    };

    if let Err(err) = device.write_all(&report) {
        eprintln!("failed to write HID LED report to {hidraw_path}: {err}");
        process::exit(1);
    }

    println!(
        "sent HID LED report to {:04x}:{:04x} via {}: bits=0x{:02x}",
        vid, pid, hidraw_path, led_bits
    );
}
