// Continuous phase from distance. 37 cm radius, one turn = 2*pi*r.
// 355/113 is used for pi. This is a straight-rolling reference, not a slip model.
pub fn phase(cm: i64) -> i32 {
    ((cm.rem_euclid(26270) * 113 * 1024 + 13135) / 26270) as i32 & 1023
}

#[derive(Clone, Copy)]
pub struct Spring {
    q: i32,
    v: i32,
}
impl Spring {
    pub const REST: Self = Self { q: 0, v: 0 };
    // Damped second-order filter at the 30 Hz physics clock. Q8 displacement.
    pub fn step(&mut self, target: i32) -> i32 {
        let err = target * 256 - self.q;
        self.v = (self.v * 6 + err * 2) / 10;
        self.q += self.v;
        if err.abs() < 10 && self.v.abs() < 6 {
            self.q = target * 256;
            self.v = 0;
        }
        (self.q + 128) >> 8
    }
}
#[derive(Clone, Copy)]
pub struct Ride {
    pitch: Spring,
    bank: Spring,
    travel: Spring,
    pub vertical: i32,
}
impl Ride {
    pub const NEW: Self = Self {
        pitch: Spring::REST,
        bank: Spring::REST,
        travel: Spring::REST,
        vertical: 0,
    };
    pub fn load(&mut self, dv: i32, dx: i32, turn: i32, landing: i32) -> (i32, i32) {
        let pitch = self.pitch.step((dv * 2 / 3).clamp(-7, 6));
        let roll = self.bank.step((-dx / 2 - turn).clamp(-8, 8));
        self.vertical = self.travel.step(-landing.clamp(0, 12));
        (pitch, roll)
    }
}
// Two links in sagittal plane, thigh 42 cm, shin 40 cm.
// Footplant follows the ground at travel speed. Swing lifts the sole.
pub struct Leg {
    pub a: i32,
    pub b: i32,
    pub knee: [i32; 3],
    pub reach: i32,
    pub y: i32,
}
fn tilt(down: i32, forward: i32) -> i32 {
    use super::math::{cos14, sin14};
    let (mut lo, mut hi) = (-256, 256);
    while lo < hi {
        let x = (lo + hi) >> 1;
        if sin14(x) * down + cos14(x) * forward < 0 {
            lo = x + 1;
        } else {
            hi = x;
        }
    }
    lo
}
pub fn gait(phase: i32, running: bool, moving: bool, side: i32, h: i32) -> Leg {
    use super::math::{cos14, sin14};
    let angle = (phase + if side > 0 { 512 } else { 0 }) & 1023;
    let (reach, lift) = if !moving {
        (side * 6, 0)
    } else {
        let support = if running { 384 } else { 512 };
        let half = if running { 36 } else { 32 };
        if angle < support {
            (half - angle * 2 * half / support, 0)
        } else {
            let u = (angle - support) * 512 / (1024 - support);
            (
                -half * cos14(u) / 16384,
                (if running { 32 } else { 13 }) * sin14(u) / 16384,
            )
        }
    };
    let down = h - 6 - lift;
    let d2 = down * down + reach * reach;
    let along = (d2 + 164) * 512 / d2;
    let perp = ((42 * 42 * 1048576 / d2 - along * along).max(0)).isqrt();
    let k = (down * along - reach * perp + 512) >> 10;
    let z = (reach * along + down * perp + 512) >> 10;
    Leg {
        a: tilt(k, z),
        b: tilt(down - k, reach - z),
        knee: [0, -k, z],
        reach,
        y: 6 + lift,
    }
}
pub fn hip(phase: i32, running: bool, moving: bool) -> i32 {
    if !moving {
        return 87;
    }
    let a = (phase & 511) - if running { 192 } else { 256 };
    // Limit extension where the feet are farthest apart.
    if running {
        76 + ((super::math::cos14(2 * a) * 2) >> 14)
    } else {
        83 + ((super::math::cos14(2 * a) * 3) >> 14)
    }
}
pub fn check() -> bool {
    if phase(0) != 0 || phase(116) != 511 || phase(232) != 1022 || phase(26270) != 0 {
        return false;
    }
    let mut s = Ride::NEW;
    let mut peak = 0;
    for _ in 0..15 {
        let (p, r) = s.load(9, 6, 2, 0);
        if p < 0 || r > 0 {
            return false;
        }
        peak = peak.max(p);
    }
    if !(6..=8).contains(&peak) {
        return false;
    }
    for _ in 0..40 {
        s.load(0, 0, 0, 0);
    }
    if s.load(0, 0, 0, 0) != (0, 0) {
        return false;
    }
    for running in [false, true] {
        for t in 0..1024 {
            let l = gait(t, running, true, -1, hip(t, running, true));
            let dy = hip(t, running, true) + l.knee[1] - l.y;
            if l.y < 6
                || (l.knee[2] * l.knee[2] + l.knee[1] * l.knee[1] - 1764).abs() > 100
                || ((l.reach - l.knee[2]).pow(2) + dy * dy - 1600).abs() > 100
            {
                return false;
            }
        }
    }
    true
}
