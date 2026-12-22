# UV-25 Radio Mod

**Last updated: December 20, 2026**

## What's new

**December 20, 2026** (firmware v0.14)

- **Plugging in a headset no longer keys the transmitter.** The headset jack shares the PTT line, and
  the plug sliding in was read as a press. PTT now has to be held for about 0.1 s before the radio
  transmits, or 0.5 s just after a plug has moved.
- **TEXT Device ID:** set a name under `SETTINGS` → `SYSTEM` → `DEVICE ID`, and every message you send
  ends with it, like `ON MY WAY -KYLE`. See [Device ID](#device-id).
- **TEXT keypad letters are back:** the top of the screen shows which letters are on each number key,
  as on the UV-5RM, since the UV-25's keys don't have letters printed on them.
- **TEXT no longer transmits when you open it.** The app loader could leave the last bytes of TEXT's
  memory uncleared, so it reopened thinking a message was still waiting to be sent. This replaces the
  earlier workaround. See [TEXT_APP_FIX.md](TEXT_APP_FIX.md).
- **AM airband:** AM now plays at the same calibrated volume as FM, with a tighter filter and gain
  control that reacts sooner to strong signals. Not yet compared on the air.
- **No drilling sound in an earpiece** while receiving.
- **The radio receives as soon as it's switched on.** Before, it heard nothing until you changed channel.
- **`KEYS` shows `NONE` once** instead of twice.
- **Leaving `SPECTRUM` or `BAND SWEEP` resets the receiver's gain.** Pressing Exit used to leave it
  fixed until a restart.
- **New installs start with `TXINH` off and `FLOCK` on `UNLOCK`.** A radio that's already flashed keeps
  its own settings.
- **About 1 KB of firmware space freed**, for future changes.
- **Docs:** Linux and macOS steps, the channel CSV format, and the cause of the TEXT problem.

These come from the UV-5RM's December 20 update, apart from the headset fix. The UV-5RM's fix for
hearing signals 12.5 kHz away isn't included, because the UV-25 doesn't have that problem.

**Updating a radio that already has this firmware:** do steps 4 and 5 of [Install](#install). Step 5
only rewrites the apps that changed (`SETTINGS` and `TEXT`), and your channels and settings stay.

Custom firmware for the **Baofeng UV-25**, ported from the
[UV-5RM Radio Mod](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod), which is built on
[bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open). It brings over the
5RM mod's apps, including radio-to-radio `TEXT` messages, with an amber skull theme and a
Western boot tune.

> **Flashing can't be undone.** No stock UV-25 firmware has been published, so once you flash
> there is no way back to factory. This has been tested on one radio, so use it at your own risk.

## Check your radio first

The UV-25 is sold with different internal hardware, and this firmware only fits one version.

1. Turn the radio off, then hold **8** while turning it on.
2. Read the screen, then turn the radio off without pressing anything else.

| Screen says | What to do |
|---|---|
| `UV25NRF` (tested on `VER: V0.08`) | This is the right hardware. Carry on |
| Anything else | **Don't flash it** |

The firmware also checks for itself: if the RF chip doesn't identify as the FD6818
(`0x4819`), it shows `RF CHIP ID WRONG` and never starts the RF chip.

## What it does

| Feature | What it does |
|---|---|
| **TEXT** | Messages up to 50 characters between two radios, with delivery confirmation, ten quick messages and an optional [Device ID](#device-id) on the end |
| **Bands** | Pick a set of channels to use and scan |
| **BAND SWEEP, SEARCH/QT SCAN, SPECTRUM, FOX HUNT, RPT FINDER, FM** | The same apps as the UV-5RM mod |
| **Amber theme** | Amber menus and app colours, an amber skull boot logo revealed by a scan line, and a whistle boot tune |
| **RF chip watchdog** | While transmitting, checks the RF chip every 0.5 s. If it stops answering, the radio unkeys at once and shows `RF CHIP FAULT` until restarted |

## Buttons

The UV-25 has no A/B, V/M or Band keys, so the side buttons take those jobs.

| Button | Main screen | Inside apps |
|---|---|---|
| **Top side** | Your SETTINGS → KEYS choice (S1), for example POWER or TEXT | Works as A/B: power in TEXT, band in SEARCH and BAND SWEEP |
| **Middle side** | V/M (channel or frequency mode) | V/M (quick messages in TEXT) |
| **Bottom side** | Opens the mode menu. **Hold** for the flashlight | Band |
| **Exit** | Switches A/B when nothing is typed | Exit |

## What you need

- A Windows, Linux or macOS computer with [Python](https://www.python.org/downloads/) and pyserial:
  `py -m pip install pyserial` on Windows. For the others, see [Linux and macOS](#linux-and-macos).
- A Baofeng programming cable. The commands below use `COM3`, so change it to match your port.

Run everything from this folder.

### Linux and macOS

These haven't been tried with a UV-25, but the same tools work there for the UV-5RM, with three changes:

- **Python:** type `python3` instead of `py`. Install the serial library with
  `sudo apt install python3-serial` on Ubuntu or Debian, or `python3 -m pip install pyserial` elsewhere.
- **Port:** use the cable's device instead of `COM3`: usually `/dev/ttyUSB0` on Linux, or
  `/dev/cu.usbserial-…` on macOS. `python3 -m serial.tools.list_ports` lists them. On Linux, if you get
  "permission denied", add yourself to the `dialout` group (`sudo usermod -aG dialout $USER`), then log
  out and back in.
- **Paths:** use `/` instead of `\`, for example `tools/flash_bf.py`.

## Install

**1. Back up the radio while it still runs stock firmware.** Turn it on normally. These only read:

```
mkdir backup
py tools\radio_read.py COM3 backup\factory_memory.img
py tools\uv25_read.py COM3 calibration backup\calibration.bin
py tools\uv25_read.py COM3 scan backup\stock_0000-FFFF.bin
```

**2. Enter flash mode.** Turn the radio off, hold **both side buttons below PTT**, and turn it on.
The screen stays dark. Check that it answers (this writes nothing):

```
py tools\bootloader_probe.py COM3
```

**3. Back up the whole storage chip (recommended).** This is the point of no return, because
it replaces the stock firmware. The probe only reads, and it copies all 2 MB to the PC twice:

```
py tools\flash_bf.py builds\UV-25_probe_v4_keys.BF COM3 3016271bc02168e3
py tools\uv25_probe_capture.py COM3 backup\NOR_full.bin backup\stock_0000-FFFF.bin
```

It should report `CORE M4`, `RFID 4819 4819 4819` and `NORID C46015`. Turn the knob off to
power it down.

**4. Flash the firmware.** Enter flash mode again, then:

```
py tools\flash_bf.py builds\UV-25_firmware_v0.14.BF COM3 f79b8b11313eaf45
```

**5. Install the logo and apps.** Wait for the main screen, then:

```
py tools\setup_radio.py COM3 amber_skull_logo.rgb565 64 apps
```

**6. Set the boot tune (optional):**

```
py tools\set_boot_tune_western.py COM3 backup\settings_before_tune.bin
```

**7. Check transmit.** A freshly flashed radio starts with `TXINH` off and `FLOCK` set to `UNLOCK`, so
it can transmit anywhere in the ranges below. Transmit only where you're licensed or allowed to. To
limit it, go to `SETTINGS` → `SYSTEM` → `FLOCK` and pick a band plan, such as `FCC HAM`. A radio that
already had this firmware keeps its own settings.

Channels and bands are programmed with `UV_Channels.html`, in Chrome or Edge. CHIRP no longer works.

## Channel list (.csv) format

In `UV_Channels.html`, **Save to file** writes a `.csv` that **Open a file** reads back. It uses CHIRP's
column layout, one row per channel with a header row first. These columns must be there, even if empty:

| Column | What goes in it |
|---|---|
| `Location` | Channel number, 1 to 1000. Each number once |
| `Name` | Up to 12 plain characters |
| `Frequency` | Receive frequency in MHz, such as `462.562500` |
| `Duplex` | Empty for simplex, `+` or `-` for a repeater, or `off` for receive only |
| `Offset` | Repeater offset in MHz, such as `0.600000`. Only used with `+` or `-` |
| `Tone` | Empty for none, `Tone` (transmit tone only), `TSQL` (same tone both ways), `DTCS`, or `Cross` |
| `rToneFreq`, `cToneFreq` | Tones in Hz, such as `100.0`: `rToneFreq` for `Tone`, `cToneFreq` for `TSQL` |
| `DtcsCode`, `RxDtcsCode`, `DtcsPolarity` | DCS codes, such as `023`, and polarity such as `NN` (transmit then receive) |
| `Mode` | `FM` for wide, `NFM` for narrow. Airband (108–136 MHz) is always AM |
| `Skip` | Empty to include the channel in scans, `S` to skip it |
| `Power` | Transmit power in watts, such as `5.0W`. Over 6 W is high, over 2 W is mid, otherwise low |
| `Comment` | Anything; it isn't sent to the radio |

`CrossMode` (such as `Tone->DTCS`) is read when `Tone` is `Cross`. Two extra columns, which CHIRP
doesn't have, set the bands:

| Column | What goes in it |
|---|---|
| `Bands` | The bands this channel is in, separated by `\|`, such as `GMRS\|Family` |
| `BandList` | On the first channel row only: every band in menu order as `NAME=SHORT`, separated by `\|`. Optional |

A file without a `Bands` column, such as a plain CHIRP export, gets the Clark County bands **by channel
number**, so your channels land in bands that don't match them. Add a `Bands` column first, or set the
bands on the page after loading.

## Device ID

Set a name under `SETTINGS` → `SYSTEM` → `DEVICE ID` and every `TEXT` message this radio sends ends with
a space, a dash and the name: `ON MY WAY -KYLE`. That includes quick messages and pings.

- **Setting it:** press **Menu**, then type with the number keys as in `TEXT`. A box shows the letter
  you're on. **Exit** deletes a letter, and **Menu** saves. Saving it empty turns it off (`OFF`).
  **Exit** with nothing typed leaves without changing it.
- **Limits:** up to 10 capitals, digits, spaces or `-`. Messages are still 50 characters in all, so
  with `KYLE` you can type 44. A long quick message is shortened to fit.
- **Where it's kept:** in the radio's app storage, so a factory reset doesn't clear it.

## Transmit limits

- **Bands:** 136–174, 220–260 and 400–520 MHz, the ranges the UV-25's transmitter covers in
  Baofeng's stock firmware. On top of that, `SETTINGS` → `SYSTEM` → `FLOCK` sets which of these
  you can use. It starts at `UNLOCK`, which allows all three ranges. `FCC HAM` and the other band
  plans limit it.
- **Power:** Low, Mid and High use the radio's own factory calibration. Power output hasn't
  been measured.
- **Time:** your `TOT` setting limits how long each transmission lasts.

You're responsible for what you transmit. Ham bands need a licence and your callsign. GMRS
needs a GMRS licence. This radio isn't type-accepted for FRS, GMRS or MURS, so outside a real
emergency treat those as receive only.

## Known issues

- **A headset that holds the PTT line low the whole time it's plugged in** still keys the radio,
  because that looks exactly like holding PTT. With `VOX` on, headset sound can key it too.
- **Flashlight:** it uses the same pin as the UV-5RM, but hasn't been confirmed on a UV-25.

## How the UV-25 differs from the UV-5RM

These were found with the probe images in `probe-uv25`, which only read the hardware.

| | UV-5RM (`5RHNRFB-YP07`) | UV-25 (`UV25NRF`) |
|---|---|---|
| Processor | AT32F421, 120 MHz from a crystal | AT32F421, 108 MHz from the internal oscillator |
| RF chip | FD6818B (`0x4829`) | FD6818 (`0x4819`), with different register settings |
| Power knob sense | PB0 | PA15 (PB0 is the top side button) |
| Screen | | Mounted upside down |
| Keypad | | Same matrix pins, keys in different places |

The RF chip settings and the transmit band switching were checked against Baofeng's stock
5RH NRF firmware and the UV-25 Plus firmware. Both agree, and match this build.

If VHF or airband receive seems weak, [UV-21R_FINDINGS.md](UV-21R_FINDINGS.md) describes a receive path that
was off on a related radio, and how to check for it on this one.

## Building from source

`firmware-uv25` is the UV-5RM source (December 20, 2026) with a `uv25` Cargo feature. The default build
still reproduces that UV-5RM firmware byte for byte. It needs [Rust](https://rustup.rs) with the
`thumbv7em-none-eabi` target, and a short `--target-dir`, because long paths break linking on
Windows:

```
set RUSTFLAGS=-C link-arg=-Tlink.x -C link-arg=--icf=all -C llvm-args=-enable-machine-outliner=always
cargo build --release --features uv25 --manifest-path firmware-uv25/Cargo.toml --config firmware-uv25/.cargo/config.toml --target-dir C:/t/fw
py tools\elf2bin.py C:/t/fw/thumbv7em-none-eabi/release/bf5rh-fw fw.bin
py tools\wrap_bf.py fw.bin fw.BF PATH_TO_FACTORY_IMAGES
```

The size flags are the ones the released `.BF` was built with, and save a little space. `wrap_bf.py` checks its encoder
against at least five Baofeng factory `.BF` files, such as the ones in
[Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/tree/main/factory_firmware).

Apps are built from `firmware-uv25/apps/<name>` with
`RUSTFLAGS=-C link-arg=-Tapp.x -C link-arg=--nmagic`, then packed with
`py tools\pack_apps.py firmware-uv25 ELF_DIR OUT_DIR "TEXT"`.

## Credits and license

- **Earpiece and KEYS menu fixes:** edward-b-1. **AM settings and flash savings:** based on
  [UV-5RM-Kestrel](https://github.com/polystirenman/UV-5RM-Kestrel) by polystirenman
- **Firmware base:** [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open)
- **NRF (FD6818) register values:** cross-checked with the
  [AR-5RM Radio Mod](https://github.com/Pyrodrifter/AR-5RM-Radio-Mod) and Baofeng's stock 5RH NRF
  firmware
- **License:** GPL-3.0, the same as the firmware it's built on

Provided as is, with no warranty.
