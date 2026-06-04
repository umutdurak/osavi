#!/usr/bin/env python3
"""Continuously logs UART output from OSAVI to screen and file."""

import serial
import sys
import datetime

PORT = "/dev/tty.usbmodem5A470072891"
BAUD = 115200
LOGFILE = "osavi_uart.log"

print(f"Listening on {PORT} at {BAUD} baud...")
print(f"Logging to {LOGFILE}")
print(f"Power cycle the Pi now. Press Ctrl+C to stop.\n")

with serial.Serial(PORT, BAUD, timeout=1) as ser, open(LOGFILE, "a") as log:
    while True:
        try:
            line = ser.readline()
            if line:
                text = line.decode("utf-8", errors="replace")
                timestamp = datetime.datetime.now().strftime("%H:%M:%S.%f")[:-3]
                output = f"[{timestamp}] {text}"
                sys.stdout.write(output)
                sys.stdout.flush()
                log.write(output)
                log.flush()
        except KeyboardInterrupt:
            print("\nStopped.")
            break
