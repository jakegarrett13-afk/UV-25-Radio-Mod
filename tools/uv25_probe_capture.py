"""Talk to UV-25_probe_v1.BF: print its report, take two full storage-memory dumps,
check every block's CRC, check both copies match, and save the backup.

Usage: py uv25_probe_capture.py COM3 OUT.bin [CPS_SCAN.bin]

The only byte this script sends is 'G' (start a dump). With CPS_SCAN.bin (the stock-CPS
read of 0x0000-0xFFFF) it also reports how the first 64 KB compares.
"""
import hashlib
import sys
import time

import serial

PORT, OUT = sys.argv[1], sys.argv[2]
SCAN = sys.argv[3] if len(sys.argv) > 3 else None
BLOCKS, BLK = 512, 4096


def crc16(data):
    crc = 0
    for b in data:
        crc ^= b << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) if crc & 0x8000 else crc << 1
        crc &= 0xFFFF
    return crc


s = serial.Serial(PORT, 230400, timeout=0.5)


def read_exact(n, deadline=30.0):
    buf = bytearray()
    end = time.monotonic() + deadline
    while len(buf) < n and time.monotonic() < end:
        buf += s.read(n - len(buf))
    if len(buf) != n:
        raise SystemExit(f"timed out: wanted {n} bytes, got {len(buf)}")
    return bytes(buf)


def wait_line(prefix, deadline=20.0):
    end = time.monotonic() + deadline
    buf = b""
    while time.monotonic() < end:
        c = s.read(1)
        if not c:
            continue
        buf += c
        if buf.endswith(b"\r\n"):
            line = buf[:-2]
            buf = b""
            if line.startswith(prefix):
                return line
    raise SystemExit(f"no '{prefix.decode()}' line from the probe within {deadline:.0f} s")


def dump():
    s.reset_input_buffer()
    s.write(b"G")
    wait_line(b"NORDUMP BEGIN")
    data = bytearray()
    for i in range(BLOCKS):
        hdr = read_exact(4)
        addr = int.from_bytes(hdr[1:4], "big")
        if hdr[0:1] != b"B" or addr != i * BLK:
            raise SystemExit(f"bad block header {hdr.hex()} at block {i}")
        body = read_exact(BLK)
        crc = int.from_bytes(read_exact(2), "big")
        if crc != crc16(body):
            raise SystemExit(f"CRC mismatch in block {i} ({addr:#08x})")
        data += body
        if (i + 1) % 64 == 0:
            print(f"  {i + 1}/{BLOCKS} blocks")
    wait_line(b"NORDUMP END")
    return bytes(data)


try:
    print("waiting for the probe's report...")
    report = []
    first = wait_line(b"UV25 PROBE", deadline=30)
    report.append(first)
    if b"CORE M0" in first:
        for _ in range(2):
            report.append(wait_line(b""))
        print("\n".join(l.decode(errors="replace") for l in report))
        raise SystemExit("Cortex-M0: not the 5RM-family processor. Stop here; no dump taken.")
    while True:
        line = wait_line(b"")
        report.append(line)
        if line.startswith(b"READY"):
            break
    text = "\n".join(l.decode(errors="replace") for l in report)
    print(text)
    open(OUT + ".report.txt", "w").write(text + "\n")

    print("dump 1 of 2...")
    a = dump()
    print("dump 2 of 2...")
    b = dump()
    if a != b:
        diff = sum(1 for x, y in zip(a, b) if x != y)
        raise SystemExit(f"the two dumps differ in {diff} bytes: not saving")
    open(OUT, "wb").write(a)
    used = sum(1 for i in range(BLOCKS) if any(x != 0xFF for x in a[i * BLK:(i + 1) * BLK]))
    print(f"saved {OUT}: 2 MB, both copies identical, sha256 {hashlib.sha256(a).hexdigest()}")
    print(f"{used} of {BLOCKS} 4 KB sectors hold data")
    if SCAN:
        scan = open(SCAN, "rb").read()
        same = [i for i in range(16) if a[i * BLK:(i + 1) * BLK] == scan[i * BLK:(i + 1) * BLK]]
        print(f"first 64 KB vs stock CPS scan: {len(same)}/16 sectors identical "
              f"(CPS encrypts some areas, so a mismatch there is expected): {[hex(i * BLK) for i in same]}")
finally:
    s.close()
