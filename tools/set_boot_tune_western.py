"""Replace the start-up tune in the radio's settings, leaving every other setting untouched.

  set_boot_tune.py COM3 BACKUP.bin
Backs up the 168-byte settings record first, then reads it back and confirms only the tune changed.
"""
import os, sys

here = os.path.dirname(os.path.abspath(__file__))
source = open(os.path.join(here, "cps_tool.py"), encoding="utf-8").read()
exec(source[:source.index("def do_logo")])

SETTINGS_ADDR, SETTINGS_BYTES, TUNE_OFFSET, TUNE_PAIRS = 0x9000, 168, 72, 48
READ, WRITE = 0x52, 0x57

# Indexes into the firmware's note table, one step per semitone: 8 E3, 20 E4, 32 E5; 0 = rest.
# UV-25: the classic spaghetti-western whistle motif, an octave up for a whistle feel.
D5, F5, G5, A5, D6 = 30, 33, 35, 37, 42
tune = [
    (A5, 12), (0, 1),                                             # dooooo
    (D6, 3), (0, 1), (A5, 3), (0, 1), (D6, 3), (0, 1), (A5, 13),   # di do di dooo
    (0, 8),                                                       # pause
    (F5, 7), (0, 1), (G5, 7), (0, 1), (D5, 28),                    # wah wah wahhhhhh
]
assert len(tune) <= TUNE_PAIRS and all(0 <= n <= 45 and d > 0 for n, d in tune)
tune_bytes = bytes(b for pair in tune for b in pair).ljust(TUNE_PAIRS * 2, b"\0")
millis = sum(d for _, d in tune) * 30
print(f"tune: {len(tune)} steps, {millis / 1000:.2f} seconds")

port, backup = sys.argv[1:3]
cps = Cps(port)
before = cps.send(READ, SETTINGS_ADDR)[2]
assert len(before) == SETTINGS_BYTES, len(before)
open(backup, "wb").write(before)
print(f"settings backed up to {os.path.basename(backup)}")
print("boot sound on:", before[31] != 0)

after = before[:TUNE_OFFSET] + tune_bytes + before[TUNE_OFFSET + len(tune_bytes):]
assert len(after) == SETTINGS_BYTES
cps.send(WRITE, SETTINGS_ADDR, after)

check = cps.send(READ, SETTINGS_ADDR)[2]
if check != after:
    print("READ-BACK DIFFERS; restoring the backup")
    cps.send(WRITE, SETTINGS_ADDR, before)
    cps.end()
    raise SystemExit(1)
same = check[:TUNE_OFFSET] == before[:TUNE_OFFSET] and check[TUNE_OFFSET + len(tune_bytes):] == before[TUNE_OFFSET + len(tune_bytes):]
print("tune written and verified" if same else "UNEXPECTED: other settings changed")
print("other settings unchanged" if same else "")
cps.end()
print("done; radio restarting")
