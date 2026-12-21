pub struct Debouncer {
    stable: bool,
    candidate: bool,
    count: u8,
}

impl Debouncer {
    const THRESHOLD: u8 = 4;

    pub fn new(initial: bool) -> Self {
        Debouncer {
            stable: initial,
            candidate: initial,
            count: Self::THRESHOLD,
        }
    }

    pub fn sample(&mut self, raw: bool) -> Option<bool> {
        if raw == self.candidate {
            if self.count < Self::THRESHOLD {
                self.count += 1;
            }
        } else {
            self.candidate = raw;
            self.count = 0;
        }

        if self.count >= Self::THRESHOLD && self.stable != self.candidate {
            self.stable = self.candidate;
            Some(self.stable)
        } else {
            None
        }
    }
}

/// UV-25: holds back a PTT press until the line has stayed low long enough to be a
/// finger on the button. Plugging in a headset drags its contacts across the PTT line
/// (PA10, on the same jack), and the ~10 ms debounce above was short enough to key the
/// transmitter on that. Releases always pass straight through.
///
/// Times are in 100 us ticks (`hal::uptime`).
#[cfg(feature = "uv25")]
pub struct PressFilter {
    low_since: Option<u32>,
    pressed: bool,
    /// When the line last let go too early to count as a press.
    bounced_at: Option<u32>,
}

#[cfg(feature = "uv25")]
impl PressFilter {
    /// A press has to last this long to key up: 80 ms.
    const HOLD: u32 = 800;
    /// For 1 s after a too-short press a plug is probably still moving, so the next
    /// press has to last 500 ms.
    const UNSETTLED: u32 = 10_000;
    const HOLD_UNSETTLED: u32 = 5_000;

    pub const fn new() -> Self {
        PressFilter { low_since: None, pressed: false, bounced_at: None }
    }

    /// `edge` is the debounced change, if any: `Some(true)` = the line went low.
    /// Call it every pass, with or without an edge.
    pub fn step(&mut self, edge: Option<bool>, now: u32) -> Option<bool> {
        match edge {
            Some(true) => self.low_since = Some(now),
            Some(false) => {
                if self.low_since.take().is_some() {
                    self.bounced_at = Some(now);
                }
                if self.pressed {
                    self.pressed = false;
                    return Some(false);
                }
            }
            None => {}
        }
        let since = self.low_since?;
        let hold = match self.bounced_at {
            Some(b) if since.wrapping_sub(b) < Self::UNSETTLED => Self::HOLD_UNSETTLED,
            _ => Self::HOLD,
        };
        if now.wrapping_sub(since) < hold {
            return None;
        }
        self.low_since = None;
        self.bounced_at = None;
        self.pressed = true;
        Some(true)
    }
}
