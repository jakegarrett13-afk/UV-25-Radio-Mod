//! UV-25 probe: identifies the processor, RF chip and storage memory, then streams a full
//! backup of the 2 MB storage memory over the programming cable. READ-ONLY: it sends the RF
//! chip one register read (REG 0x00, chip ID) and the storage memory only read commands
//! (0xAB release, 0x9F JEDEC ID, 0x03 read). It never writes either chip, never touches the
//! transmitter, speaker, display or the processor's own flash.
//!
//! Built for thumbv6m (Cortex-M0 instructions) so it runs whichever core the UV-25 has:
//! - Cortex-M4 (AT32F421, expected: UV-5RM family board): full probe on the 5RM pins.
//! - Cortex-M0: reports CPUID only, touches no other pin.
//!
//! Serial: USART1 TX PA9 / RX PA10, 230400 8N1. Text lines first; the PC sends 'G' to start a
//! dump: "NORDUMP BEGIN\r\n", 512 x ['B', addr[3] BE, data[4096], crc16-xmodem[2] BE],
//! "NORDUMP END\r\n". The PC may send 'G' again for a second copy. Backlight (PA4) steady
//! on. V2: talks before touching anything else, and treats only a *change* of PB0 from its
//! start-up level as "knob off" (v1 assumed the 5RM's PB0-high = off and went dark at once).
#![no_std]
#![no_main]

use core::ptr::{read_volatile, write_volatile};

const CRM: u32 = 0x4002_1000;
const CRM_CTRL: u32 = CRM;
const CRM_CFG: u32 = CRM + 0x04;
const CRM_AHBEN: u32 = CRM + 0x14;
const CRM_APB2EN: u32 = CRM + 0x18;
const FLASH_PSR: u32 = 0x4002_2000;
const WDT_CMD: u32 = 0x4000_3000;
const USART1: u32 = 0x4001_3800;
const CPUID: u32 = 0xE000_ED00;

const GPIOA: u32 = 0x4800_0000;
const GPIOB: u32 = 0x4800_0400;
const GPIOC: u32 = 0x4800_0800;
const GPIOF: u32 = 0x4800_1400;
const CFGR: u32 = 0x00;
const PULL: u32 = 0x0C;
const IDT: u32 = 0x10;
const SCR: u32 = 0x18;
const MUXH: u32 = 0x24;

// 5RM board pins (Radio Program firmware, board/*.rs)
const RF_SCK: u32 = 1 << 2; // PA2
const RF_SDA: u32 = 1 << 3; // PA3
const RF_SCN: u32 = 1 << 13; // PC13
const BACKLIGHT: u32 = 1 << 4; // PA4
const NOR_SCK: u32 = 1 << 5; // PA5
const NOR_MISO: u32 = 1 << 6; // PA6
const NOR_MOSI: u32 = 1 << 7; // PA7
const NOR_CS: u32 = 1 << 8; // PA8
const POWER_KEY: u32 = 1 << 0; // PB0, high = knob off
const LATCH: u32 = 1 << 6; // PF6, high keeps power on

#[inline(always)]
fn rd(a: u32) -> u32 {
    unsafe { read_volatile(a as *const u32) }
}
#[inline(always)]
fn wr(a: u32, v: u32) {
    unsafe { write_volatile(a as *mut u32, v) }
}
fn set_bits(a: u32, shift: u32, width: u32, v: u32) {
    let m = ((1u32 << width) - 1) << shift;
    wr(a, (rd(a) & !m) | ((v << shift) & m));
}
fn mode(port: u32, pin: u32, m: u32) {
    set_bits(port + CFGR, pin * 2, 2, m);
}
fn pull(port: u32, pin: u32, p: u32) {
    set_bits(port + PULL, pin * 2, 2, p);
}
#[inline(always)]
fn hi(port: u32, mask: u32) {
    wr(port + SCR, mask);
}
#[inline(always)]
fn lo(port: u32, mask: u32) {
    wr(port + SCR, mask << 16);
}
fn feed() {
    wr(WDT_CMD, 0xAAAA);
}
fn spin(n: u32) {
    let mut i = 0;
    while i < n {
        unsafe { core::arch::asm!("nop") };
        i += 1;
    }
}

/// Which USART register layout is in use (AT32F421 vs STM32F0-style).
#[derive(Clone, Copy, PartialEq)]
enum Core {
    M4At32,
    M0,
}

struct Uart {
    core: Core,
}

impl Uart {
    fn putc(&self, c: u8) {
        let (sts, data) = match self.core {
            Core::M4At32 => (USART1, USART1 + 0x04),
            Core::M0 => (USART1 + 0x1C, USART1 + 0x28),
        };
        let mut g = 0u32;
        while rd(sts) & (1 << 7) == 0 && g < 200_000 {
            g += 1;
        }
        wr(data, c as u32);
    }
    fn getc(&self) -> Option<u8> {
        let (sts, data) = match self.core {
            Core::M4At32 => (USART1, USART1 + 0x04),
            Core::M0 => (USART1 + 0x1C, USART1 + 0x24),
        };
        if rd(sts) & (1 << 5) != 0 {
            Some(rd(data) as u8)
        } else {
            None
        }
    }
    fn puts(&self, s: &[u8]) {
        for &c in s {
            self.putc(c);
        }
    }
    fn hex(&self, v: u32, digits: u32) {
        let mut i = digits;
        while i > 0 {
            i -= 1;
            let n = (v >> (i * 4)) & 0xF;
            self.putc(if n < 10 { b'0' + n as u8 } else { b'A' + (n - 10) as u8 });
        }
    }
    fn kv(&self, key: &[u8], v: u32, digits: u32) {
        self.puts(key);
        self.putc(b' ');
        self.hex(v, digits);
        self.puts(b"\r\n");
    }
}

/// V2: the UV-25's PB0 level is unknown (v1 trusted the 5RM's "high = off" and switched
/// itself off at once). Only a *change* from PB0's level at start-up, held ~0.3 s, counts
/// as the knob being turned off.
fn knob(boot_level: u32) {
    if rd(GPIOB + IDT) & POWER_KEY != boot_level {
        spin(3_000_000);
        if rd(GPIOB + IDT) & POWER_KEY != boot_level {
            lo(GPIOA, BACKLIGHT);
            lo(GPIOF, LATCH);
            loop {
                feed();
            }
        }
    }
}

// ---------- RF chip: one read of REG 0x00 (slow bit-bang, ~5 us half-bits) ----------
const RF_HALF: u32 = 300;

fn rf_read(reg: u32) -> u32 {
    lo(GPIOC, RF_SCN);
    spin(RF_HALF);
    let addr = (reg | 0x80) & 0xFF; // bit 7 set = read
    let mut mask = 0x80;
    while mask != 0 {
        lo(GPIOA, RF_SCK);
        if addr & mask != 0 {
            hi(GPIOA, RF_SDA);
        } else {
            lo(GPIOA, RF_SDA);
        }
        spin(RF_HALF);
        hi(GPIOA, RF_SCK);
        spin(RF_HALF);
        mask >>= 1;
    }
    lo(GPIOA, RF_SCK);
    spin(RF_HALF);
    mode(GPIOA, 3, 0b00); // SDA input, pull-up
    pull(GPIOA, 3, 0b01);
    spin(RF_HALF);
    let mut v = 0u32;
    let mut i = 0;
    while i < 16 {
        v <<= 1;
        hi(GPIOA, RF_SCK);
        if rd(GPIOA + IDT) & RF_SDA != 0 {
            v |= 1;
        }
        spin(RF_HALF);
        lo(GPIOA, RF_SCK);
        spin(RF_HALF);
        i += 1;
    }
    pull(GPIOA, 3, 0b00);
    lo(GPIOA, RF_SDA);
    mode(GPIOA, 3, 0b01);
    hi(GPIOC, RF_SCN);
    spin(RF_HALF);
    v
}

// ---------- storage memory (bit-banged SPI mode 0, read commands only) ----------
fn nor_xfer(out: u32) -> u32 {
    let mut v = 0u32;
    let mut mask = 0x80;
    while mask != 0 {
        if out & mask != 0 {
            hi(GPIOA, NOR_MOSI);
        } else {
            lo(GPIOA, NOR_MOSI);
        }
        hi(GPIOA, NOR_SCK);
        if rd(GPIOA + IDT) & NOR_MISO != 0 {
            v |= mask;
        }
        lo(GPIOA, NOR_SCK);
        mask >>= 1;
    }
    v
}

fn crc16(crc: u16, b: u8) -> u16 {
    let mut c = crc ^ ((b as u16) << 8);
    let mut i = 0;
    while i < 8 {
        c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
        i += 1;
    }
    c
}

fn nor_dump(u: &Uart, boot_level: u32) {
    hi(GPIOA, BACKLIGHT);
    u.puts(b"NORDUMP BEGIN\r\n");
    let mut blk: u32 = 0;
    while blk < 512 {
        feed();
        let _ = boot_level;
        let addr = blk * 4096;
        u.putc(b'B');
        u.putc((addr >> 16) as u8);
        u.putc((addr >> 8) as u8);
        u.putc(addr as u8);
        lo(GPIOA, NOR_CS);
        nor_xfer(0x03);
        nor_xfer(addr >> 16);
        nor_xfer((addr >> 8) & 0xFF);
        nor_xfer(addr & 0xFF);
        let mut crc: u16 = 0;
        let mut i = 0;
        while i < 4096 {
            let b = nor_xfer(0) as u8;
            crc = crc16(crc, b);
            u.putc(b);
            i += 1;
        }
        hi(GPIOA, NOR_CS);
        u.putc((crc >> 8) as u8);
        u.putc(crc as u8);
        blk += 1;
    }
    u.puts(b"NORDUMP END\r\n");
}

/// Same clock as the AR-5RM NRF build (stock 5RH NRF setup): HICK/2 = 4 MHz x 27 = 108 MHz,
/// no external crystal. APB2 undivided, so USART1 runs at 108 MHz.
fn at32_clock_108mhz() {
    if (rd(CRM_CFG) >> 2) & 3 != 0 {
        set_bits(CRM_CFG, 0, 2, 0);
        let mut g = 0;
        while (rd(CRM_CFG) >> 2) & 3 != 0 && g < 1_000_000 {
            g += 1;
        }
    }
    if rd(CRM_CTRL) & (1 << 24) != 0 {
        wr(CRM_CTRL, rd(CRM_CTRL) & !(1 << 24));
        let mut g = 0;
        while rd(CRM_CTRL) & (1 << 25) != 0 && g < 1_000_000 {
            g += 1;
        }
    }
    wr(CRM_CTRL, rd(CRM_CTRL) | 1);
    let mut g = 0;
    while rd(CRM_CTRL) & 2 == 0 && g < 1_000_000 {
        g += 1;
    }
    wr(FLASH_PSR, 0x153);
    set_bits(CRM_CFG, 4, 4, 0); // AHB /1
    set_bits(CRM_CFG, 8, 3, 0); // APB1 /1
    set_bits(CRM_CFG, 11, 3, 0); // APB2 /1
    set_bits(CRM_CFG, 16, 1, 0); // PLL source HICK/2
    set_bits(CRM_CFG, 18, 4, 0b1010);
    set_bits(CRM_CFG, 29, 2, 0b01); // PLLMULT = 27
    wr(CRM_CTRL, rd(CRM_CTRL) | (1 << 24));
    g = 0;
    while rd(CRM_CTRL) & (1 << 25) == 0 && g < 1_000_000 {
        g += 1;
    }
    set_bits(CRM_CFG, 0, 2, 0b10);
    g = 0;
    while (rd(CRM_CFG) >> 2) & 3 != 0b10 && g < 1_000_000 {
        g += 1;
    }
}

fn uart_pins() {
    set_bits(GPIOA + MUXH, 4, 4, 1); // PA9 AF1
    set_bits(GPIOA + MUXH, 8, 4, 1); // PA10 AF1
    pull(GPIOA, 10, 0b01);
    mode(GPIOA, 9, 0b10);
    mode(GPIOA, 10, 0b10);
}

fn m0_report(cpuid: u32) -> ! {
    // STM32F0-style: HSI 8 MHz, USART1 BRR 8e6/230400 = 35.
    wr(CRM_CTRL, rd(CRM_CTRL) | 1);
    spin(10_000);
    set_bits(CRM_CFG, 0, 2, 0);
    set_bits(CRM_CFG, 4, 4, 0);
    set_bits(CRM_CFG, 8, 3, 0);
    wr(CRM_AHBEN, rd(CRM_AHBEN) | (1 << 17));
    wr(CRM_APB2EN, rd(CRM_APB2EN) | (1 << 14));
    uart_pins();
    wr(USART1, 0);
    wr(USART1 + 0x0C, 35);
    wr(USART1, (1 << 0) | (1 << 2) | (1 << 3));
    let u = Uart { core: Core::M0 };
    loop {
        feed();
        u.puts(b"UV25 PROBE V1 CORE M0 (not AT32F421) - no other pins touched\r\n");
        u.kv(b"CPUID", cpuid, 8);
        u.kv(b"DBGID", rd(0x4001_5800), 8);
        let mut i = 0;
        while i < 40 {
            feed();
            spin(100_000);
            i += 1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn reset() -> ! {
    core::arch::asm!("cpsid i");
    feed();
    let cpuid = rd(CPUID);
    if (cpuid >> 4) & 0xFFF != 0xC24 {
        m0_report(cpuid);
    }

    // Snapshot what the bootloader left, before touching anything.
    wr(CRM_AHBEN, rd(CRM_AHBEN) | (1 << 17) | (1 << 18) | (1 << 19) | (1 << 22));
    let snap = [
        rd(GPIOA + CFGR), rd(GPIOA + IDT), rd(GPIOB + CFGR), rd(GPIOB + IDT),
        rd(GPIOC + CFGR), rd(GPIOC + IDT), rd(GPIOF + CFGR), rd(GPIOF + IDT),
    ];
    let clk_before = rd(CRM_CFG);

    // V3: hold PF6 high like the 5RM firmware (v2 showed it keeps the UV-25 on with the
    // knob off), and drop it 2 s after any input pin changes for 0.5 s (see the loop).
    hi(GPIOF, LATCH);
    mode(GPIOF, 6, 0b01);
    let pb0_pull_before = (rd(GPIOB + PULL) & 3) | ((rd(GPIOB + CFGR) & 3) << 4);
    at32_clock_108mhz();
    wr(CRM_APB2EN, rd(CRM_APB2EN) | (1 << 14));
    uart_pins();
    wr(USART1 + 0x0C, 0);
    wr(USART1 + 0x08, 469); // 108 MHz / 230400 = 468.75
    wr(USART1 + 0x0C, (1 << 13) | (1 << 3) | (1 << 2));
    let u = Uart { core: Core::M4At32 };
    u.puts(b"\r\nUV25 PROBE V4 START\r\n");
    u.kv(b"CPUID", cpuid, 8);

    // Backlight steady on as the sign of life.
    hi(GPIOA, BACKLIGHT);
    mode(GPIOA, 4, 0b01);

    // PB0: record its level as the bootloader left it, then as an input with pull-up.
    let pb0_raw = rd(GPIOB + IDT) & POWER_KEY;
    mode(GPIOB, 0, 0b00);
    pull(GPIOB, 0, 0b01);
    spin(50_000);
    let pb0_boot = rd(GPIOB + IDT) & POWER_KEY;
    u.kv(b"PB0_AT_ENTRY", pb0_raw, 1);
    u.kv(b"PB0_PULLUP", pb0_boot, 1);
    u.kv(b"PB0_CFG_PULL_BEFORE", pb0_pull_before, 2);

    // RF bus idle: SCN high, SCK/SDA low outputs.
    hi(GPIOC, RF_SCN);
    mode(GPIOC, 13, 0b01);
    lo(GPIOA, RF_SCK | RF_SDA);
    mode(GPIOA, 2, 0b01);
    mode(GPIOA, 3, 0b01);
    spin(100_000);
    let rf = [rf_read(0x00), rf_read(0x00), rf_read(0x00)];

    // Storage memory: CS high, SCK/MOSI low, MISO input.
    hi(GPIOA, NOR_CS);
    mode(GPIOA, 8, 0b01);
    lo(GPIOA, NOR_SCK | NOR_MOSI);
    mode(GPIOA, 5, 0b01);
    mode(GPIOA, 7, 0b01);
    mode(GPIOA, 6, 0b00);
    pull(GPIOA, 6, 0b01);
    lo(GPIOA, NOR_CS);
    nor_xfer(0xAB);
    hi(GPIOA, NOR_CS);
    spin(2_000);
    lo(GPIOA, NOR_CS);
    nor_xfer(0x9F);
    let jedec = (nor_xfer(0) << 16) | (nor_xfer(0) << 8) | nor_xfer(0);
    hi(GPIOA, NOR_CS);

    // V3 pin watch: inputs only, so the bus/serial pins we drive ourselves are masked out
    // (PA2/3 RF, PA4 backlight, PA5-8 storage, PA9/10 serial, PC13 RF select).
    // V4 key finder: the 5RM matrix. PB8-11 outputs (idle high), PB3-6 inputs with pull-up.
    hi(GPIOB, 0x0F00);
    let mut q = 8;
    while q < 12 {
        mode(GPIOB, q, 0b01);
        q += 1;
    }
    let mut q = 3;
    while q < 7 {
        mode(GPIOB, q, 0b00);
        pull(GPIOB, q, 0b01);
        q += 1;
    }
    // Returns phase*16 + column (phase 0 = no column driven, 1-4 = PB8-11 low;
    // column = PB3-6 index), or 0xFF for no key.
    let scan = || -> u32 {
        let mut phase = 0;
        while phase < 5 {
            hi(GPIOB, 0x0F00);
            if phase > 0 {
                lo(GPIOB, 1 << (7 + phase));
            }
            spin(300);
            let rows = !rd(GPIOB + IDT) & 0x0078;
            if rows != 0 {
                hi(GPIOB, 0x0F00);
                return phase * 16 + (rows >> 3).trailing_zeros();
            }
            phase += 1;
        }
        hi(GPIOB, 0x0F00);
        0xFF
    };
    let mut last_key = 0xFFu32;
    let mut knob_off_ms: u32 = 0;

    // Direct pins: matrix (PB3-6, PB8-11) and LCD (PB12-15) masked out of B as well.
    let watch = |p: &mut [u32; 4]| {
        p[0] = rd(GPIOA + IDT) & !0x07FC;
        p[1] = rd(GPIOB + IDT) & !0xFF78;
        p[2] = rd(GPIOC + IDT) & !RF_SCN;
        p[3] = rd(GPIOF + IDT);
    };
    let mut last = [0u32; 4];
    watch(&mut last);
    let mut ms: u32 = 0;
    let report_pins = |u: &Uart, tag: &[u8], p: &[u32; 4], ms: u32| {
        u.puts(tag);
        u.puts(b" T=");
        u.hex(ms, 8);
        u.puts(b" A=");
        u.hex(p[0], 4);
        u.puts(b" B=");
        u.hex(p[1], 4);
        u.puts(b" C=");
        u.hex(p[2], 4);
        u.puts(b" F=");
        u.hex(p[3], 4);
        u.puts(b"\r\n");
    };
    report_pins(&u, b"PINS", &last, 0);
    let _ = last;



    let mut tick: u32 = 0;
    loop {
        feed();
        if tick % 8 == 0 {
            u.puts(b"UV25 PROBE V4 CORE M4\r\n");
            report_pins(&u, b"PINS", &last, ms);
            u.kv(b"CPUID", cpuid, 8);
            u.kv(b"IDCODE", rd(0xE004_2000), 8);
            u.kv(b"FLASHKB", rd(0x1FFF_F7E0) & 0xFFFF, 4);
            u.kv(b"CLKCFG_AT_ENTRY", clk_before, 8);
            u.puts(b"GPIO_AT_ENTRY");
            for v in snap.iter() {
                u.putc(b' ');
                u.hex(*v, 8);
            }
            u.puts(b"\r\n");
            u.puts(b"RFID");
            for v in rf.iter() {
                u.putc(b' ');
                u.hex(*v, 4);
            }
            u.puts(b"\r\n");
            u.kv(b"NORID", jedec, 6);
            u.puts(b"READY send G\r\n");
        }
        // ~0.5 s per tick; pins polled about every millisecond, any change logged at once.
        let mut w = 0;
        while w < 500 {
            feed();
            spin(3_300);
            ms = ms.wrapping_add(1);
            let mut now = [0u32; 4];
            watch(&mut now);
            if now != last {
                report_pins(&u, b"CHG", &now, ms);
                last = now;
            }
            let key = scan();
            if key != last_key {
                if key == 0xFF {
                    u.puts(b"KEY UP\r\n");
                } else {
                    u.puts(b"KEY P=");
                    u.hex(key >> 4, 1);
                    u.puts(b" C=");
                    u.hex(key & 0xF, 1);
                    u.puts(b"\r\n");
                }
                last_key = key;
            }
            // Knob off (PA15 high, found by v3) for 0.3 s: release the PF6 latch.
            if rd(GPIOA + IDT) & (1 << 15) != 0 {
                knob_off_ms += 1;
                if knob_off_ms == 300 {
                    u.puts(b"KNOB OFF\r\n");
                    lo(GPIOF, LATCH);
                }
            } else {
                knob_off_ms = 0;
            }
            if let Some(c) = u.getc() {
                if c == b'G' {
                    nor_dump(&u, pb0_boot);
                }
            }
            w += 1;
        }
        tick = tick.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn fault() -> ! {
    // Fast backlight flicker = fault. PF6 released at once: with the knob on the radio stays
    // powered (the bootloader runs with PF6 low), with the knob off it switches off.
    wr(GPIOF + SCR, LATCH << 16);
    loop {
        feed();
        wr(GPIOA + SCR, BACKLIGHT);
        spin(200_000);
        wr(GPIOA + SCR, BACKLIGHT << 16);
        spin(200_000);
    }
}

#[repr(C)]
pub struct VectorTable {
    initial_sp: u32,
    reset: unsafe extern "C" fn() -> !,
    others: [unsafe extern "C" fn() -> !; 46],
}

#[link_section = ".vector_table"]
#[no_mangle]
#[used]
pub static VECTORS: VectorTable = VectorTable {
    initial_sp: 0x2000_2000,
    reset,
    others: [fault; 46],
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { fault() }
}
