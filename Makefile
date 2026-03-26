# Arduino CLI (standard Arduino project layout: robo-estop-kb.ino in this folder).
# First time: make prep && make libs   (then make build)
FQBN ?= rp2040:rp2040:adafruit_qtpy:usbstack=tinyusb
UPLOAD_PORT ?= /dev/ttyACM0
MONITOR_PORT ?= /dev/ttyACM0

.PHONY: all build upload monitor clean prep libs

all: build upload monitor

build:
	@echo "Building for ${FQBN}..."
	@arduino-cli compile --fqbn ${FQBN} .

upload: | build
	@echo "Uploading to ${FQBN} on serial port ${UPLOAD_PORT}..."
	@arduino-cli upload -p ${UPLOAD_PORT} --fqbn ${FQBN} .

monitor: | upload
	sleep 3
	@echo "Monitoring ${FQBN} on serial port ${MONITOR_PORT}..."
	@arduino-cli monitor -p ${MONITOR_PORT} -c baudrate=115200

prep:
	@echo "Installing Earle Philhower's rp2040 support..."
	@arduino-cli core update-index \
  --additional-urls https://github.com/earlephilhower/arduino-pico/releases/download/global/package_rp2040_index.json
	@arduino-cli core install rp2040:rp2040 \
  --additional-urls https://github.com/earlephilhower/arduino-pico/releases/download/global/package_rp2040_index.json

libs:
	@echo "Installing Adafruit Seesaw and TinyUSB libraries..."
	@arduino-cli lib install "Adafruit Seesaw Library" "Adafruit TinyUSB Library"

clean:
	@echo "Cleaning build directory..."
	@rm -rf build
