/**
 * Robo E-Stop Keyboard
 *
 * Adafruit QT Py RP2040 + Stemma QT LED Arcade Button 1x4 (I2C).
 * Uses Adafruit TinyUSB stack. Presents as USB HID Keyboard; each of the
 * four buttons sends a hardcoded key. LED state is driven only by the HID
 * set_report callback (report_id check, then LED bits from report data).
 *
 * Wiring: Connect the Arcade Button 1x4 board to the QT Py via the
 * STEMMA QT connector (I2C: SDA, SCL, GND, VIN).
 */

#include <Arduino.h>
#include <Wire.h>
#include "Adafruit_seesaw.h"
#include "Adafruit_TinyUSB.h"

// ---------------------------------------------------------------------------
// Seesaw / Arcade Button 1x4 (PID 5296, default I2C 0x3A)
// ---------------------------------------------------------------------------

#define SEESAW_I2C_ADDR  0x3A
#define NUM_BUTTONS      4

// Seesaw pin numbers: switches (digital) and PWM (LEDs)
#define SW1  18
#define SW2  19
#define SW3  20
#define SW4  2
#define PWM1  12
#define PWM2  13
#define PWM3  0
#define PWM4  1

#define LED_ON   200
#define LED_OFF  0

#define USB_VID  0x2E8A  // Raspberry Pi VID
#define USB_PID  0x40B0  // Custom PID - (R)OBO

// HID key usage codes (USB HID Usage Table 0x07)
#define HID_KEY_SPACE     0x2C
#define HID_KEY_ENTER     0x28
#define HID_KEY_BACKSPACE 0x2A
#define HID_KEY_BACKSLASH 0x31

// HID LED usage page (0x08) - general device indicators (USB HID Usage Tables)
#define HID_LED_BUSY   0x2C
#define HID_LED_READY  0x2D
#define HID_LED_REMOTE 0x30
#define HID_LED_ERROR  0x39

static Adafruit_seesaw seesaw;
static bool seesaw_ok = false;

static uint8_t led_state = 0x00;
static uint8_t last_buttons = 0xFF;

// ---------------------------------------------------------------------------
// HID report descriptor: Boot Keyboard (input) + LED indicators (output)
// Output uses LED page usages Busy, Ready, Remote, Error (1 byte, bits 0-3).
// ---------------------------------------------------------------------------
static uint8_t const hid_keyboard_report_desc[] = {
  0x05, 0x01,       // Usage Page (Generic Desktop)
  0x09, 0x06,       // Usage (Keyboard)
  0xA1, 0x01,       // Collection (Application)
  0x05, 0x07,       //   Usage Page (Key codes)
  0x19, 0xE0,       //   Usage Minimum (224)
  0x29, 0xE7,       //   Usage Maximum (231)
  0x15, 0x00,       //   Logical Minimum (0)
  0x25, 0x01,       //   Logical Maximum (1)
  0x75, 0x01,       //   Report Size (1)
  0x95, 0x08,       //   Report Count (8)
  0x81, 0x02,       //   Input (Data, Variable, Absolute)  modifier
  0x95, 0x01,       //   Report Count (1)
  0x75, 0x08,       //   Report Size (8)
  0x81, 0x01,       //   Input (Constant)  reserved
  0x95, 0x06,       //   Report Count (6)
  0x75, 0x08,       //   Report Size (8)
  0x15, 0x00,       //   Logical Minimum (0)
  0x25, 0x65,       //   Logical Maximum (101)
  0x19, 0x00,       //   Usage Minimum (0)
  0x29, 0x65,       //   Usage Maximum (101)
  0x81, 0x00,       //   Input (Data, Array)  6 keys
  0x05, 0x08,       //   Usage Page (LED)
  0x09, HID_LED_BUSY,   //   Usage (Busy)
  0x09, HID_LED_READY,  //   Usage (Ready)
  0x09, HID_LED_REMOTE, //   Usage (Remote)
  0x09, HID_LED_ERROR,  //   Usage (Error)
  0x15, 0x00,       //   Logical Minimum (0)
  0x25, 0x01,       //   Logical Maximum (1)
  0x75, 0x01,       //   Report Size (1)
  0x95, 0x04,       //   Report Count (4)
  0x91, 0x02,       //   Output (Data, Variable, Absolute)
  0x95, 0x01,       //   Report Count (1)
  0x75, 0x04,       //   Report Size (4)  padding to 1 byte
  0x91, 0x01,       //   Output (Constant)
  0xC0              // End Collection
};

// HID report: 8 bytes = [modifier, reserved, key0, key1, key2, key3, key4, key5]
static uint8_t key_report[8] = { 0 };

Adafruit_USBD_HID usb_hid;

// ---------------------------------------------------------------------------
// Button key sequences: E-Stop=Space, Disable=Enter, A-Stop=Backspace, Enable=Backslash
// ---------------------------------------------------------------------------
static void send_key(uint8_t usage) {
  key_report[0] = key_report[1] = 0;
  key_report[2] = usage;
  for (int i = 3; i < 8; i++) key_report[i] = 0;

  if (usb_hid.ready()) usb_hid.sendReport(0, key_report, sizeof(key_report));
  delay(20);

  key_report[2] = 0;  // release key
  if (usb_hid.ready()) usb_hid.sendReport(0, key_report, sizeof(key_report));
}

static void send_estop_sequence()   { send_key(HID_KEY_SPACE); }
static void send_disable_sequence() { send_key(HID_KEY_ENTER); }
static void send_astop_sequence()  { send_key(HID_KEY_BACKSPACE); }
static void send_enable_sequence() { send_key(HID_KEY_BACKSLASH); }

typedef void (*key_seq_fn)(void);
static const key_seq_fn key_fns[] = {
  send_estop_sequence,
  send_disable_sequence,
  send_astop_sequence,
  send_enable_sequence,
};

static const uint8_t sw_pins[]  = { SW1, SW2, SW3, SW4 };
static const uint8_t pwm_pins[] = { PWM1, PWM2, PWM3, PWM4 };

// ---------------------------------------------------------------------------
// Read button state (bits 0-3 = buttons 1-4, active low)
// ---------------------------------------------------------------------------
static uint8_t read_buttons() {
  uint8_t b = 0;
  for (uint8_t i = 0; i < NUM_BUTTONS; i++) {
    if (!seesaw.digitalRead(sw_pins[i])) b |= (1u << i);
  }
  return b;
}

// ---------------------------------------------------------------------------
// Apply LED state to hardware
// ---------------------------------------------------------------------------
static void apply_leds() {
  if (!seesaw_ok) return;
  for (uint8_t i = 0; i < NUM_BUTTONS; i++) {
    uint8_t v = (led_state & (1u << i)) ? LED_ON : LED_OFF;
    seesaw.analogWrite(pwm_pins[i], v);
  }
}

// Report ID for the indicator output report (single report = 0 in this descriptor)
#define HID_REPORT_ID_INDICATOR  0

// ---------------------------------------------------------------------------
// HID set_report callback (registered via setReportCallback).
// Handles the indicator output report: check report_id, then read LED state
// from the set bits. Bit 0 = Busy, 1 = Ready, 2 = Remote, 3 = Error (LED 1-4).
// ---------------------------------------------------------------------------
static void set_report_callback(uint8_t report_id, hid_report_type_t report_type, uint8_t const* buffer, uint16_t bufsize) {
  (void)report_type;
  if (report_id != HID_REPORT_ID_INDICATOR) return;
  if (bufsize < 1) return;
  led_state = buffer[0] & 0x0F;
  apply_leds();
}

// Required by Adafruit_USBD_HID; we only consume output reports, never provide input.
static uint16_t get_report_callback(uint8_t report_id, hid_report_type_t report_type, uint8_t* buffer, uint16_t reqlen) {
  (void)report_id;
  (void)report_type;
  (void)buffer;
  (void)reqlen;
  return 0;
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------
void setup() {
  TinyUSBDevice.setManufacturerDescriptor("Robo");
  TinyUSBDevice.setProductDescriptor("E-Stop Keyboard");
  TinyUSBDevice.setID(USB_VID, USB_PID);

  usb_hid.setReportDescriptor(hid_keyboard_report_desc, sizeof(hid_keyboard_report_desc));
  usb_hid.setReportCallback(get_report_callback, set_report_callback);
  usb_hid.begin();

  TinyUSBDevice.begin();

  Serial.begin(115200);

  Wire.setSDA(4);
  Wire.setSCL(5);
  Wire.begin();

  if (!seesaw.begin(SEESAW_I2C_ADDR)) {
    seesaw_ok = false;
    return;
  }

  uint16_t pid;
  uint8_t year, mon, day;
  seesaw.getProdDatecode(&pid, &year, &mon, &day);
  if (pid != 5296) {
    seesaw_ok = false;
    return;
  }

  seesaw_ok = true;
  for (uint8_t i = 0; i < NUM_BUTTONS; i++) {
    seesaw.pinMode(sw_pins[i], INPUT_PULLUP);
    seesaw.analogWrite(pwm_pins[i], LED_OFF);
  }
  last_buttons = read_buttons();
}

// ---------------------------------------------------------------------------
// Loop
// ---------------------------------------------------------------------------
void loop() {
  if (!seesaw_ok) {
    delay(500);
    return;
  }

  uint8_t b = read_buttons();
  uint8_t pressed = b & ~last_buttons;
  last_buttons = b;

  for (uint8_t i = 0; i < NUM_BUTTONS; i++) {
    if (pressed & (1u << i)) key_fns[i]();
  }

  delay(10);
}
