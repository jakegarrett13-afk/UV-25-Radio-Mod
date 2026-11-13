use at32f421_pac as pac;

const POWER_LATCH_BIT: u32 = 1 << 6; // PF6

pub fn init_power_latch_pin(gpiof: &pac::Gpiof) {
    gpiof.cfgr().modify(|_, w| unsafe { w.iomc6().bits(0b01) });
}

pub fn set_power_latch(gpiof: &pac::Gpiof, on: bool) {
    if on {
        gpiof.scr().write(|w| unsafe { w.bits(POWER_LATCH_BIT) });
    } else {
        gpiof.clr().write(|w| unsafe { w.bits(POWER_LATCH_BIT) });
    }
}

const POWER_KEY_BIT: u32 = 1 << 0; // PB0

#[cfg(not(feature = "uv25"))]
pub fn init_power_key_pin(gpiob: &pac::Gpiob) {
    gpiob.cfgr().modify(|_, w| unsafe { w.iomc0().bits(0b00) });
    gpiob.pull().modify(|_, w| unsafe { w.pull0().bits(0b01) });
}

#[cfg(not(feature = "uv25"))]
pub fn read_power_key(gpiob: &pac::Gpiob) -> bool {
    gpiob.idt().read().bits() & POWER_KEY_BIT != 0
}

/// UV-25 knob sense: PA15, high = knob off (found by probe v3: A 1002 -> 9002, then
/// releasing PF6 switched the radio off). PB0 reads 1 the whole time on this board, so the
/// 5RM's PB0 test would shut the radio down at boot. PA15 stays an input with the
/// bootloader's pull, exactly as it was when the probe read it.
#[cfg(feature = "uv25")]
const KNOB_OFF_PA15: u32 = 1 << 15;

#[cfg(feature = "uv25")]
pub fn init_power_key_pin(_gpiob: &pac::Gpiob) {
    let _ = POWER_KEY_BIT;
    let gpioa = unsafe { &*pac::Gpioa::ptr() };
    gpioa.cfgr().modify(|_, w| unsafe { w.iomc15().bits(0b00) });
}

#[cfg(feature = "uv25")]
pub fn read_power_key(_gpiob: &pac::Gpiob) -> bool {
    let gpioa = unsafe { &*pac::Gpioa::ptr() };
    gpioa.idt().read().bits() & KNOB_OFF_PA15 != 0
}
