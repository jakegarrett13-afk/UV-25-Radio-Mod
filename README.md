# UV-25 Radio Mod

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
| **TEXT** | Short messages between two radios, with delivery confirmation |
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

- A Windows PC with [Python](https://www.python.org/downloads/) and `py -m pip install pyserial`
- A Baofeng programming cable. The commands below use `COM3`, so change it to match your port.

Run everything from this folder.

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
py tools\flash_bf.py builds\UV-25_firmware_v0.13.BF COM3 80cf3b3fd6511931
```

**5. Install the logo and apps.** Wait for the main screen, then:

```
py tools\setup_radio.py COM3 amber_skull_logo.rgb565 64 apps
```

**6. Set the boot tune (optional):**

```
py tools\set_boot_tune_western.py COM3 backup\settings_before_tune.bin
```

**7. Turn on transmit.** Transmit starts switched off. Go to `SETTINGS` and set `TXINH` to off.

Channels and bands are programmed with the UV-5RM mod's channel page; CHIRP no longer works.

## Transmit limits

- **Bands:** 136–174, 220–260 and 400–520 MHz, the ranges the UV-25's transmitter covers in
  Baofeng's stock firmware. On top of that, `SETTINGS` → `SYSTEM` → `FLOCK` sets which of these
  you can use. It starts at `FCC HAM`, and `UNLOCK` allows all three ranges.
- **Power:** Low, Mid and High use the radio's own factory calibration. Power output hasn't
  been measured.
- **Time:** your `TOT` setting limits how long each transmission lasts.

You're responsible for what you transmit. Ham bands need a licence and your callsign. GMRS
needs a GMRS licence. This radio isn't type-accepted for FRS, GMRS or MURS, so outside a real
emergency treat those as receive only.

## Known issues

- **TEXT can key up on its own when opened.** A workaround is in place and the cause is
  unknown. See [TEXT_APP_FIX.md](TEXT_APP_FIX.md).
- **Keypad legend:** the letter legend at the top of TEXT is hidden, to make room for that
  workaround.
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

## Building from source

`firmware-uv25` is the UV-5RM V2.0 source with a `uv25` Cargo feature. The default build still
reproduces the UV-5RM V2.0 firmware byte for byte. It needs [Rust](https://rustup.rs) with the
`thumbv7em-none-eabi` target, and a short `--target-dir`, because long paths break linking on
Windows:

```
set RUSTFLAGS=-C link-arg=-Tlink.x -C link-arg=--icf=all -C llvm-args=-enable-machine-outliner=always
cargo build --release --features uv25 --manifest-path firmware-uv25/Cargo.toml --config firmware-uv25/.cargo/config.toml --target-dir C:/t/fw
py tools\elf2bin.py C:/t/fw/thumbv7em-none-eabi/release/bf5rh-fw fw.bin
py tools\wrap_bf.py fw.bin fw.BF PATH_TO_FACTORY_IMAGES
```

The size flags are required: without them the build doesn't fit. `wrap_bf.py` checks its encoder
against at least five Baofeng factory `.BF` files, such as the ones in
[Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/tree/main/factory_firmware).

Apps are built from `firmware-uv25/apps/<name>` with
`RUSTFLAGS=-C link-arg=-Tapp.x -C link-arg=--nmagic`, then packed with
`py tools\pack_apps.py firmware-uv25 ELF_DIR OUT_DIR "TEXT"`.

## Credits and license

- **Firmware base:** [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open)
- **NRF (FD6818) register values:** cross-checked with the
  [AR-5RM Radio Mod](https://github.com/Pyrodrifter/AR-5RM-Radio-Mod) and Baofeng's stock 5RH NRF
  firmware
- **License:** GPL-3.0, the same as the firmware it's built on

Provided as is, with no warranty.
