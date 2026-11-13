"""Receive-only: listen on a port at several baud rates and show what arrives. Sends nothing."""
import sys
import time

import serial

PORT = sys.argv[1]
SECONDS = float(sys.argv[2]) if len(sys.argv) > 2 else 3
for baud in (230400, 115200, 57600, 38400, 19200, 9600, 460800):
    s = serial.Serial(PORT, baud, timeout=0.1)
    s.reset_input_buffer()
    buf = bytearray()
    end = time.monotonic() + SECONDS
    while time.monotonic() < end:
        buf += s.read(512)
    s.close()
    text = "".join(chr(c) if 32 <= c < 127 or c in (10, 13) else "." for c in buf[:300])
    print(f"--- {baud}: {len(buf)} bytes")
    if buf:
        print(text)
