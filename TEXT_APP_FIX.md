# TEXT keying up on its own: workaround note

**Status:** cause found, and fixed in v0.14 (December 20, 2026). The notes below the next section are the
original investigation, kept for the record. Their "cause unknown" conclusions are out of date.

## The cause

The app loader clears an app's memory by zeroing `bss_len` bytes straight after the app's image. The
packer set `bss_len` to the size of that memory, but the linker can start it up to 3 bytes after the
image, to align it. The last few bytes were then never cleared, and kept whatever the previous app or
session left there.

TEXT's last two variables are flags: `pending` (a message is waiting to be sent) and `reply_due`. When
they weren't cleared, TEXT could reopen believing it had something to send, and transmitted.

The saved builds match this exactly:

| Build | Bytes missed | What was in them | Self-keyed? |
|---|---|---|---|
| normal, fix1, fix2, fix3 | 2 | `pending` and `reply_due` | **yes** |
| diagnostic, fix4 | 1 or 2 | unused padding, left by the extra sampling variables | no |
| fix4 plus Device ID, packed the old way | 3 | `pending`, `reply_due` and padding | not tried |
| v0.14 `TEXT` | 0 | nothing | not yet tested on a radio |

So `fix4` only worked by luck, and adding Device ID would have brought the problem back.

**The fix, in two places:**

- `tools/pack_apps.py` and `firmware-uv25/tools/mkapp.py` now count up to the real end of the memory.
- The firmware's loader (`load_segment` in `overlay.rs`) clears everything after the image, so older
  app files are safe too.

`fix4`'s extra sampling has been removed from the app, and the keypad legend it replaced is back.

## The problem

- **Symptom:** opening `TEXT` could make the radio transmit by itself. The red light came on,
  and another radio heard a carrier until **Exit** was pressed. The app stayed open after Exit.
- **When:** most reliably on the first open after switching the radio off and on.
- **Where:** it happened whether TEXT was opened from the side button or from the menu, and on
  the UV-5RM as well as the UV-25. So it's in the TEXT app or the firmware, not in the UV-25 port.
  No other app did it.
- **Not a message:** no message was logged. Every message TEXT sends is logged with `>` the
  moment it starts, so this wasn't TEXT's own sending.

## What was ruled out

| Idea | Result |
|---|---|
| The key beep keying the chip | Still happened with `BEEP` off |
| A message left waiting from an earlier session | The loader clears the app's memory on every launch |
| TEXT's normal send, retry or ping | Nothing logged, and the code doesn't send on opening |
| The button used to open it | Happened from the menu too |
| VOX or the TX TONE key | VOX only works on the main screen; TX TONE wasn't assigned |

Reading the code, nothing TEXT does when it opens should transmit. It only writes the RF chip's
receive-side modem registers (0x58–0x5E, 0x70, 0x72, 0x3F), and the only route to the
transmitter is the firmware's `set_ptt`.

## How it was narrowed down

A diagnostic build of TEXT showed the RF chip's state on screen four times a second. It never
reproduced the problem; the screen showed the chip in plain receive (`BFF1 P007F G8020 T0 X0`).
Pieces of it were then added to the normal TEXT one at a time, testing each one after a power
off and on:

| Build | Changes from normal TEXT | Self-keyed? |
|---|---|---|
| normal | none | **yes** |
| diagnostic | everything below, plus the readout on the bottom line | no |
| fix1 | reads RF registers 0x30, 0x36 and 0x33 four times a second | **yes** |
| fix2 | fix1, plus redraws the bottom line four times a second | **yes** |
| fix3 | fix2, without the keypad legend | **yes** |
| **fix4** | the diagnostic's full sampling (registers, the firmware's `tx_state`, a counter of how often the chip's TX bit is on), with the normal bottom line | **no** |

`fix4` is what's installed. Compared with `fix3`, it adds a call to the firmware's `tx_state`
four times a second, stores the readings, and drops the quick-list hint. `tx_state` only reads
two flags. So the most likely explanation is a timing or memory-layout effect in TEXT or the
firmware, not anything that call does.

## Cost

The keypad letter legend at the top of TEXT is hidden, so the app still fits in its 8 KB.
Apps up to 12 KB are allowed in principle, but the loader refused the larger diagnostic build:
it checks there's enough stack room, and there wasn't.

## Where it lives

- **Source:** `firmware-uv25/apps/textapp/src/logic.rs`. Look for `diag` and `DIAG`.
- **Built app:** `apps/text.app`. The test builds are in `builds/apps/text_fix1.app` to
  `text_fix4.app`, plus `text_diag.app`.
- **UV-5RM:** the same `text.app` should fix it there too, since it's the same app interface:
  `py tools\replace_app.py COM3 skull_logo.rgb565 64 TEXT apps\text.app`

## If it comes back

Install `builds/apps/text_diag.app`, then read the bottom line while the carrier is on:

| Field | Shows |
|---|---|
| First 4 hex digits | Register 0x30, the RF state (`BFF1` = receive) |
| `P` | Register 0x36, the power amp (`007F` = off) |
| `G` | Register 0x33, the band switches |
| `T` | The firmware's transmitting flag |
| `X` | How many samples had the chip's transmit bit on |

If `X` climbs while `T` stays 0, something outside TEXT's normal send path is keying the chip.
