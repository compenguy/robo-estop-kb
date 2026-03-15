# Delegate to PlatformIO. Default env: adafruit_qtpy_rp2040
PIO_ENV ?= adafruit_qtpy_rp2040

.PHONY: all build flash monitor clean

all: build flash monitor

build:
	pio run -e $(PIO_ENV)

flash: | build
	pio run -e $(PIO_ENV) -t upload

monitor: | flash
	pio run -e $(PIO_ENV) -t monitor

clean:
	pio run -e $(PIO_ENV) -t clean
