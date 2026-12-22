# Findings from the UV-21R that may help the UV-25

Written December 22, 2026, from the port of this firmware family to the Baofeng UV-21R (NRF board).
That radio has the UV-25's RF chip, the FD6818 (`0x4819`), and uses much of the same driver.

**Nothing here has been tested on a UV-25.** The measurements are from one UV-21R. No UV-25 code is
changed by this file.

## What went wrong on the UV-21R

It received, but VHF was weak and airband AM was very faint. The RF chip was set up correctly. The
antenna switch between the receiver's VHF and UHF halves was not: it hangs on two processor pins that the
firmware left at their power-on state, so the VHF path was never on.

Signal level read back from the chip (REG `0x67`, averaged, antenna on, no particular signal), in dB:

| Frequency | Both switches off | UHF path on | VHF path on | Gain from the right path |
|---|---|---|---|---|
| 88.0 MHz | 19.1 | 20.7 | 37.1 | **18.0** |
| 118.0 MHz | 18.7 | 21.3 | 39.4 | **20.7** |
| 156.0 MHz | 18.1 | 20.4 | 38.2 | **20.1** |
| 430.0 MHz | 21.0 | 26.9 | 25.7 | **5.9** |
| 446.0 MHz | 21.2 | 26.2 | 24.7 | **5.0** |

With the path fixed, FM broadcast, VHF and UHF receive all work. Transmit sounds clean on VHF and UHF; its power hasn't been measured.

The symptom is easy to miss: strong stations still come through, so the radio seems to work.

## The UV-25 is wired differently

| | UV-25 (this repo) | UV-21R |
|---|---|---|
| Receive switch, below / above 300 MHz | RF chip GPIO5 / GPIO6 | **processor PA14 / PA13** |
| Transmit switch, below / above 300 MHz | RF chip GPIO3 / GPIO4 | RF chip GPIO3 / **GPIO2** |
| PA13 / PA14 | transmit / receive LED | receive switches |
| LEDs | PA13 / PA14 | RF chip GPIO5 / GPIO4 |

**So don't copy the UV-21R pins.** On a UV-25, PA13 and PA14 are the LEDs. `select_band`, `set_tx_band` and
`set_tx_band_off` here already follow Baofeng's stock 5RH NRF routine, and `enter_tx` already turns the
receive switches off before it transmits, which is what protects the receiver.

The UV-21R's wiring matches the Baofeng UV-K6. A public copy of
[the UV-K6 vendor source](https://github.com/cnt7/BAOFENG-UV-K6-Firmware) has it in `RF_PowerSet`
(`BSP/BoardFun.c`).

## How to check a UV-25

The README says the switching was checked against stock firmware. That shows the code is right for the
boards that firmware was written for. A measurement would show it is right for this one.

In a receive-only test build, tune to a quiet frequency, wait about 50 ms, and average `get_rssi` over a few
hundred readings with the two receive switches set four ways:

1. GPIO5 and GPIO6 both off
2. GPIO5 on (VHF)
3. GPIO6 on (UHF)
4. as `select_band` leaves them

Repeat at about 88, 118, 156, 430 and 446 MHz.

- **The right switch adds several dB and the wrong one doesn't:** the wiring is confirmed, and weak VHF or
  airband has another cause.
- **Nothing changes in any combination:** the switch is somewhere else, as it was on the UV-21R. Look for it on
  processor pins the firmware doesn't use yet.

Two things that caught us out:

- Wake the receiver first. In power save the chip answers `0` to every reading.
- Drive each switch both ways. A pin left as an input can float to either side.

## One shared code problem

`rtone_on` in `firmware-uv25/src/device/radio.rs` puts the RF chip in its transmit state (`STATE_TX_TONE`). It
is safe for the 1750 Hz tone, because `enter_tx` has already run. But apps also reach it, through
`api.tone_on`, and nothing then stops them calling it while receiving. The chip would start transmitting with
the receive switch still on and without the `TXINH` and `FLOCK` checks.

No bundled app does this, and `foxhunt` already warns about it in a comment. On the UV-21R we closed it
with a check at the top of the function:

```rust
pub fn rtone_on(&mut self, syst: &mut SYST, hz_div_10: u16) {
    if !self.tx_state {
        return;
    }
    self.fd6818.tx_single_tone_on(syst, hz_div_10, true);
}
```

## What the UV-21R took from here

The FD6818's narrow filter (`0x4048`), the AM filter and gain steps, and holding PTT briefly before
transmitting all came from this repo. Thank you.
