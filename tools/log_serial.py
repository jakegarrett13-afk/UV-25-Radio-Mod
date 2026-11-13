"""Receive-only logger: timestamp every line the probe sends for SECONDS. Sends nothing."""
import sys
import time

import serial

PORT, SECONDS, OUT = sys.argv[1], float(sys.argv[2]), sys.argv[3]
start = time.monotonic()
with open(OUT, "w") as log:
    while time.monotonic() - start < SECONDS:
        try:
            s = serial.Serial(PORT, 230400, timeout=0.2)
        except serial.SerialException as e:  # cable unplugged / port gone
            log.write(f"{time.monotonic() - start:7.2f} PORT ERROR {e}\n")
            log.flush()
            time.sleep(1)
            continue
        buf = b""
        last = time.monotonic()
        try:
            while time.monotonic() - start < SECONDS:
                c = s.read(256)
                now = time.monotonic()
                if not c:
                    if now - last > 2 and buf == b"":
                        log.write(f"{now - start:7.2f} (silent)\n")
                        log.flush()
                        last = now
                    continue
                last = now
                buf += c
                while b"\r\n" in buf:
                    line, buf = buf.split(b"\r\n", 1)
                    log.write(f"{now - start:7.2f} {line.decode(errors='replace')}\n")
                    log.flush()
        except serial.SerialException as e:
            log.write(f"{time.monotonic() - start:7.2f} PORT ERROR {e}\n")
        finally:
            s.close()
