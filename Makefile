# Delegate to PlatformIO. Default env: adafruit_qtpy_rp2040
PIO_ENV ?= adafruit_qtpy_rp2040
UPLOAD_PORT ?= /dev/ttyACM0
MONITOR_PORT ?= /dev/ttyACM0

.PHONY: all build flash monitor clean

all: build flash monitor

build:
	pio run -e ${PIO_ENV}

flash: | build
	pio run -e ${PIO_ENV} -t upload --upload-port ${UPLOAD_PORT}

monitor: | flash
	sleep 5
	pio run -e ${PIO_ENV} -t monitor --monitor-port ${MONITOR_PORT}

clean:
	pio run -e ${PIO_ENV} -t clean
