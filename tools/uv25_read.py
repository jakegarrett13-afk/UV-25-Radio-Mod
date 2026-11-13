"""Read-only backup of a stock Baofeng UV-25 over the CHIRP 5RM/UV-25 programming protocol.

Usage:
  py uv25_read.py COM3 calibration OUT.bin   # F000-F0FF, F100-F13F, F200-F27F (raw)
  py uv25_read.py COM3 scan OUT.bin          # every 64-byte block 0x0000-0xFFFF (raw)

Only the handshake frames and 4-byte 'R' read frames can leave this script: send()
refuses anything else, so there is no path that writes to the radio. Blocks are saved
exactly as received (no decryption); a .log next to OUT lists which blocks answered.
"""
import struct
import sys
import time

import serial

PORT, MODE, OUT = sys.argv[1:4]
IDENT = b"PROGRAMBFNORMALU"
MAGICS = [(b"\x46", 16), (b"\x4d", 15),
          (b"\x53\x45\x4E\x44\x21\x05\x0D\x01\x01\x01\x04\x11\x08\x05"
           b"\x0D\x0D\x01\x11\x0F\x09\x12\x09\x10\x04\x00", 1)]
HANDSHAKE = {IDENT} | {m for m, _ in MAGICS}
BLOCK = 0x40

if MODE == "calibration":
    ADDRS = [a for start, size in ((0xF000, 0x100), (0xF100, 0x40), (0xF200, 0x80))
             for a in range(start, start + size, BLOCK)]
elif MODE == "scan":
    ADDRS = list(range(0x0000, 0x10000, BLOCK))
else:
    raise SystemExit("mode must be 'calibration' or 'scan'")

s = serial.Serial(PORT, 115200, timeout=0.25, rtscts=False, xonxoff=False)


def send(frame):
    is_read = len(frame) == 4 and frame[0] == 0x52
    if frame not in HANDSHAKE and not is_read:
        raise SystemExit(f"REFUSED to send {frame[:8].hex()}")
    s.write(frame)


log = []
try:
    s.reset_input_buffer()
    time.sleep(0.01)
    send(IDENT)
    ack = s.read(1)
    if ack != b"\x06":
        raise SystemExit(f"Radio did not acknowledge (got {ack.hex() or 'nothing'}). Turn it on normally.")
    for magic, n in MAGICS:
        send(magic)
        r = s.read(n)
        if magic == b"\x4d" and not r.startswith(b"UV25"):
            raise SystemExit(f"Not a UV-25: model reply {r!r}")
    data = bytearray()
    for addr in ADDRS:
        frame = struct.pack(">BHB", 0x52, addr, BLOCK)
        send(frame)
        d = s.read(BLOCK + 4)
        if len(d) != BLOCK + 4 or d[:4] != frame:
            log.append(f"{addr:#06x} STOP: got {len(d)} bytes, header {d[:4].hex()}")
            print(log[-1])
            break
        data += d[4:]
        blank = all(b == 0xFF for b in d[4:])
        log.append(f"{addr:#06x} ok{' blank' if blank else ''}")
    with open(OUT, "wb") as f:
        f.write(data)
    with open(OUT + ".log", "w") as f:
        f.write("\n".join(log) + "\n")
    ok = sum(1 for line in log if " ok" in line)
    print(f"read {ok}/{len(ADDRS)} blocks, {len(data)} bytes -> {OUT}")
finally:
    s.close()
