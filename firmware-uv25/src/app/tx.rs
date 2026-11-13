use cortex_m::peripheral::SYST;

use crate::device::radio::Power;

use super::{
    App, Mode, DUAL_STANDBY_HOLD_TICKS, TICKS_PER_SECOND,
    VOX_HOLD_AFTER_PTT_TICKS,
};

fn resolve_ani_target(app: &mut App) -> Option<[u8; 3]> {
    if let Some(id) = app.ani_target_override {
        return Some(id);
    }
    let idx = app.sides[app.master].ani_target?;
    let contact = app.storage.read_contact(idx);
    (!contact.is_empty()).then(|| contact.id())
}

#[cfg(not(feature = "uv25"))]
fn reload_pa_calibration(app: &mut App, tx_freq_hz: u32, power: Power) {
    app.radio
        .apply_pa_calibration(&mut app.storage, tx_freq_hz, power);
}


/// UV-25 RF chip watchdog: the chip stopped answering with its ID while keyed (the UV-32's
/// FD6818B died this way, its registers reading FFFF). Unkey at once and refuse TX until
/// the radio is restarted.
#[cfg(feature = "uv25")]
fn rf_fault(app: &mut App, syst: &mut SYST) {
    app.rf_fault = true;
    app.tx_prohibited = true;
    if app.transmitting {
        app.transmitting = false;
        app.rtone_sounding = false;
    }
    app.radio.abort_tx(syst);
}

pub(super) fn set_ptt(app: &mut App, syst: &mut SYST, pressed: bool) {
    app.note_power_save_activity(syst);
    app.note_backlight_activity();
    if pressed && !app.transmitting {
        // An overlay app owns the radio config while it runs, so reloading
        // the VFO side config here would undo it.
        let external = matches!(app.mode, Mode::External(_));
        if app.mode != Mode::Standby && !external {
            return;
        }
        // An overlay app has to opt in before the PTT key can key the
        // transmitter, and a satellite tracker on an RX-only bird never does.
        if external && !super::overlay::tx_enabled() {
            return;
        }
        if app.settings.tx_forbid
            || (!external && app.sides[app.master].rx_only)
        {
            app.tx_prohibited = true;
            return;
        }
        if app.sides[app.master].busy_lock && app.radio.rssi_open() {
            return;
        }

        let (tx_freq_hz, power) = if external {
            (app.radio.tx_freq_hz(), app.radio.power())
        } else {
            app.watching = app.master;
            let s = &app.sides[app.master];
            let tx_freq_hz = s.cfg.tx_freq_hz;
            let power = s.cfg.power;
            app.radio.set_frequency(s.cfg.freq_hz);
            app.radio.set_tx_frequency(tx_freq_hz);
            app.radio.set_power(power);
            app.radio.set_subaudio_tx(s.cfg.subaudio_tx);
            app.radio.set_subaudio_rx(s.cfg.subaudio_rx);
            app.radio.set_modulation(s.cfg.modulation);
            app.radio.set_scramble_value(s.scramble);
            (tx_freq_hz, power)
        };
        #[cfg(not(feature = "uv25"))]
        reload_pa_calibration(app, tx_freq_hz, power);
        // UV-25 bring-up: Low power only, calibrated, and never after an RF chip fault.
        #[cfg(feature = "uv25")]
        {
            let calibrated = app
                .radio
                .apply_pa_calibration(&mut app.storage, tx_freq_hz, power);
            // Mid/High unlocked at the user's request (2026-11-12), with the stock gain
            // and the UV-25's own calibration; watchdog, 10 s cap and ham bands stay.
            let _ = power;
            if app.rf_fault || !calibrated {
                app.tx_prohibited = true;
                return;
            }
        }
        if app.radio.enter_tx(syst) {
            // Overlay apps (TEXT) block the main loop while they send, so check the chip
            // right after keying as well as every 0.5 s in `poll_tot`.
            #[cfg(feature = "uv25")]
            if !app.radio.fd6818.alive(syst) {
                rf_fault(app, syst);
                return;
            }
            app.transmitting = true;
            app.tot_ticks = 0;
            app.tx_prohibited = false;
            if let Some(dial) = app.dtmf_dial.take() {
                let digits = &dial.digits[..dial.len];
                if dial.len == 3 {
                    let target = [digits[0], digits[1], digits[2]];
                    app.ani_target_override = Some(target);
                    app.radio.send_ani(syst, target);
                } else if dial.len > 0 {
                    app.radio.send_dtmf_digits(syst, digits);
                }
            } else if app.settings.ani_tx && !external {
                if let Some(target) = resolve_ani_target(app) {
                    app.radio.send_ani(syst, target);
                }
            }
        } else {
            app.tx_prohibited = true;
        }
    } else if pressed {
        app.vox_active = false;
        app.vox_work_dly = 0;
    } else {
        // PTT released.
        #[cfg(not(feature = "uv25"))]
        {
            app.tx_prohibited = false;
        }
        #[cfg(feature = "uv25")]
        {
            app.tx_prohibited = app.rf_fault;
        }
        if app.transmitting {
            app.transmitting = false;
            if app.rtone_sounding {
                app.rtone_sounding = false;
            }
            let external = matches!(app.mode, Mode::External(_));
            app.radio.end_tx(syst, !external);
            app.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
            app.vox_det_dly = VOX_HOLD_AFTER_PTT_TICKS;
            app.vox_work_dly = 0;
            app.vox_active = false;
        }
    }
}

pub(super) fn poll_tot(app: &mut App, syst: &mut SYST, ticks: u16) {
    // UV-25: the RF chip watchdog every 0.5 s whatever the TOT setting says. (The 10 s
    // bring-up cap was removed at the user's request after Low/Mid/High tested fine;
    // the TOT setting limits transmissions as on the 5RM.)
    #[cfg(feature = "uv25")]
    if app.is_transmitting() {
        let before = app.tot_ticks;
        let now = before.saturating_add(ticks);
        let half = TICKS_PER_SECOND / 2;
        if now / half != before / half && !app.radio.fd6818.alive(syst) {
            rf_fault(app, syst);
            return;
        }
    }
    if !app.is_transmitting() || app.settings.tot_level == 0 {
        #[cfg(feature = "uv25")]
        if app.is_transmitting() {
            app.tot_ticks = app.tot_ticks.saturating_add(ticks);
        }
        return;
    }
    app.tot_ticks = app.tot_ticks.saturating_add(ticks);
    let limit = app.settings.tot_seconds() * TICKS_PER_SECOND;
    if app.tot_ticks >= limit {
        set_ptt(app, syst, false);
    }
}
