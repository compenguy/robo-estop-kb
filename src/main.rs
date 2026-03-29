#![no_std]
#![no_main]

use adafruit_seesaw::devices::{ArcadeButton1x4, SeesawDevice, SeesawDeviceInit};
use adafruit_seesaw::SeesawDriver;
use cortex_m_rt::entry;
use fugit::RateExtU32;
use panic_halt as _;
use rp2040_hal as hal;
use rp2040_hal::Clock;
use usb_device::bus::UsbBusAllocator;
use usb_device::device::{StringDescriptors, UsbDeviceBuilder, UsbVidPid};
use usbd_hid::descriptor::generator_prelude::gen_hid_descriptor;
use usbd_hid::descriptor::AsInputReport;
use usbd_hid::descriptor::SerializedDescriptor;
use usbd_hid::hid_class::HIDClass;

#[link_section = ".boot2"]
#[used]
pub static BOOT2: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

const USB_VID: u16 = 0x2E8A;
const USB_PID: u16 = 0x40B0;
const USB_MFG: &str = "robo-estop";
const USB_PROD: &str = "robo-estop-qtpy";
const USB_SN: &str = "ESTOP-9567";

const KEY_ENTER: u8 = 0x28;
const KEY_BACKSPACE: u8 = 0x2A;
const KEY_SPACE: u8 = 0x2C;
const KEY_LEFT_BRACKET: u8 = 0x2F;
const KEY_RIGHT_BRACKET: u8 = 0x30;
const KEY_BACKSLASH: u8 = 0x31;
const LED_PWM_FULL: u8 = 0xFF;
const LED_PWM_OFF: u8 = 0x00;

// Bit order follows descriptor field declaration order:
// ERROR, REMOTE, BUSY, READY
const BIT_LED_ERROR: u8 = 0b0001; // e-stop
const BIT_LED_REMOTE: u8 = 0b0010; // a-stop
const BIT_LED_BUSY: u8 = 0b0100; // disable
const BIT_LED_READY: u8 = 0b1000; // enable

#[gen_hid_descriptor(
    (collection = APPLICATION, usage_page = GENERIC_DESKTOP, usage = KEYBOARD) = {
        (usage_page = KEYBOARD, usage_min = 0xE0, usage_max = 0xE7) = {
            #[packed_bits = 8] #[item_settings(data,variable,absolute)] modifier=input;
        };
        (usage_min = 0x00, usage_max = 0xFF) = {
            #[item_settings(constant,variable,absolute)] reserved=input;
        };
        (usage_page = LEDS,) = {
            (usage = 0x39,) = {
                #[packed_bits = 1] #[item_settings(data,variable,absolute)] led_error=output;
            };
            (usage = 0x30,) = {
                #[packed_bits = 1] #[item_settings(data,variable,absolute)] led_remote=output;
            };
            (usage = 0x2C,) = {
                #[packed_bits = 1] #[item_settings(data,variable,absolute)] led_busy=output;
            };
            (usage = 0x2D,) = {
                #[packed_bits = 1] #[item_settings(data,variable,absolute)] led_ready=output;
            };
        };
        (usage_page = KEYBOARD, usage_min = 0x00, usage_max = 0xDD) = {
            #[item_settings(data,array,absolute)] keycodes=input;
        };
    }
)]
pub struct EstopKeyboardReport {
    pub modifier: u8,
    pub reserved: u8,
    pub led_error: u8,
    pub led_remote: u8,
    pub led_busy: u8,
    pub led_ready: u8,
    pub keycodes: [u8; 6],
}

// https://github.com/wpilibsuite/FirstDriverStation-Public/blob/main/docs/KeyboardShortcuts.md
// `Spacebar`: E-Stop, ignored if robot isn't enabled
// `Backspace`: A-Stop
// `Enter`: Disable/stop match
// `[` + `]` + `\`: Enable the robot/start match
// `Esc` + `I`: when held for 1 second, clear E-stop
fn keyboard_report_for_buttons(button_pressed: [bool; 4]) -> EstopKeyboardReport {
    let mut keycodes = [0_u8; 6];
    let mut next = 0usize;
    let mut push_key = |key: u8| {
        if next < keycodes.len() {
            keycodes[next] = key;
            next += 1;
        }
    };

    if button_pressed[0] {
        // E-stop -> Space
        push_key(KEY_SPACE);
    }
    if button_pressed[1] {
        // A-stop -> Backspace
        push_key(KEY_BACKSPACE);
    }
    if button_pressed[2] {
        // Disable -> Enter
        push_key(KEY_ENTER);
    }
    if button_pressed[3] {
        // Enable -> [ + ] + \ simultaneously
        push_key(KEY_LEFT_BRACKET);
        push_key(KEY_RIGHT_BRACKET);
        push_key(KEY_BACKSLASH);
    }

    EstopKeyboardReport {
        modifier: 0,
        reserved: 0,
        led_error: 0,
        led_remote: 0,
        led_busy: 0,
        led_ready: 0,
        keycodes,
    }
}

#[entry]
fn main() -> ! {
    let mut pac = hal::pac::Peripherals::take().expect("failed to take PAC peripherals");
    let core = hal::pac::CorePeripherals::take().expect("failed to take core peripherals");
    let mut watchdog = hal::Watchdog::new(pac.WATCHDOG);

    let clocks = hal::clocks::init_clocks_and_plls(
        12_000_000,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .expect("clock init failed");

    let sio = hal::Sio::new(pac.SIO);
    let pins = hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    let sda1 = pins
        .gpio22
        .reconfigure::<hal::gpio::FunctionI2c, hal::gpio::PullUp>();
    let scl1 = pins
        .gpio23
        .reconfigure::<hal::gpio::FunctionI2c, hal::gpio::PullUp>();

    let i2c1 = hal::I2C::i2c1(
        pac.I2C1,
        sda1,
        scl1,
        400.kHz(),
        &mut pac.RESETS,
        &clocks.system_clock,
    );
    let seesaw_delay = hal::Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);
    let seesaw = SeesawDriver::new(seesaw_delay, i2c1);
    let mut arcade = ArcadeButton1x4::new_with_default_addr(seesaw).init().ok();

    let usb_bus = UsbBusAllocator::new(hal::usb::UsbBus::new(
        pac.USBCTRL_REGS,
        pac.USBCTRL_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    ));

    let mut keyboard_hid = HIDClass::new(&usb_bus, EstopKeyboardReport::desc(), 10);
    let mut usb_dev = UsbDeviceBuilder::new(&usb_bus, UsbVidPid(USB_VID, USB_PID))
        .strings(&[StringDescriptors::default()
            .manufacturer(USB_MFG)
            .product(USB_PROD)
            .serial_number(USB_SN)])
        .expect("Error constructing USB product strings")
        .build();

    let mut delay = cortex_m::delay::Delay::new(core.SYST, clocks.system_clock.freq().to_Hz());
    let mut last_keys = [0_u8; 6];
    let mut host_led_bits: u8 = 0;
    loop {
        // Read usb interface for reports requesting LED state change
        if usb_dev.poll(&mut [&mut keyboard_hid]) {
            let mut out_report = [0_u8; 8];

            if let Ok(count) = keyboard_hid.pull_raw_output(&mut out_report) {
                if count > 0 {
                    host_led_bits = out_report[0] & 0x0F;
                }
            }

            if let Ok(info) = keyboard_hid.pull_raw_report(&mut out_report) {
                if info.len > 0 {
                    host_led_bits = out_report[0] & 0x0F;
                }
            }
        }

        // Read/write the arcade device state
        if let Some(arcade) = arcade.as_mut() {
            // The Arcade 1x4 LED channel order differs from button label order.
            // Map HID LED functions to channels explicitly:
            //   channel0=e-stop, channel1=disable, channel2=a-stop, channel3=enable.
            let led_pwm = [
                if (host_led_bits & BIT_LED_ERROR) != 0 {
                    LED_PWM_FULL
                } else {
                    LED_PWM_OFF
                },
                if (host_led_bits & BIT_LED_BUSY) != 0 {
                    LED_PWM_FULL
                } else {
                    LED_PWM_OFF
                },
                if (host_led_bits & BIT_LED_REMOTE) != 0 {
                    LED_PWM_FULL
                } else {
                    LED_PWM_OFF
                },
                if (host_led_bits & BIT_LED_READY) != 0 {
                    LED_PWM_FULL
                } else {
                    LED_PWM_OFF
                },
            ];
            let _ = arcade.set_led_duty_cycles(&led_pwm);

            // Read latest arcade button values, and send that out as a keyboard report
            if let Ok(button_pressed) = arcade.button_values() {
                let report = keyboard_report_for_buttons(button_pressed);
                if report.keycodes != last_keys && keyboard_hid.push_input(&report).is_ok() {
                    last_keys = report.keycodes;
                }
            }
        }

        delay.delay_ms(1);
    }
}
