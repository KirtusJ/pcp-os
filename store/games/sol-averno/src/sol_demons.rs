// A fictional miniature review. One sampled movement history per patrol.
// A fresh sample can refute the trend. Radio echoes confer no votes.
#[derive(Copy, Clone)]
pub struct Review {
    pub seen: u32,
    pub last: i32,
    pub trend: i32,
    pub repeats: u8,
    pub disposition: u8,
    pub target: i32,
    pub reversals: u32,
}
impl Review {
    pub const EMPTY: Self = Self {
        seen: 0,
        last: 0,
        trend: 0,
        repeats: 0,
        disposition: 0,
        target: 0,
        reversals: 0,
    };
    pub fn observe(&mut self, id: usize, tick: u32, x: i32, car: i32) -> i32 {
        let interval = [5, 7, 6][id % 3];
        if self.seen == 0 {
            self.seen = tick.max(1);
            self.last = x;
            self.target = car;
            return car;
        }
        if tick.wrapping_sub(self.seen) < interval || tick == 0 {
            return self.target;
        }
        let delta = x - self.last;
        let claim = if delta.abs() < 28 { 0 } else { delta.signum() };
        let previous = self.trend;
        self.last = x;
        self.seen = tick;
        self.repeats = if previous == claim {
            self.repeats.saturating_add(1)
        } else {
            1
        };
        self.trend = claim;
        // A reversal costs a decision interval. Hold the patrol's own line.
        if previous != 0 && claim != previous {
            self.disposition = 3;
            self.reversals += 1;
            self.target = car;
        } else if self.repeats < [2, 3, 2][id % 3] {
            self.disposition = 1;
            self.target = car;
        } else {
            self.disposition = 2;
            self.target = (x + if claim == 0 {
                0
            } else {
                delta * [1, 1, 2][id % 3]
            })
            .clamp(-540, 540);
        }
        self.target
    }
    pub fn line(&self, id: usize) -> &'static str {
        match (id % 3, self.disposition, self.trend) {
            (0, 3, _) => "Malakor    I withdraw the prediction. The fine stands.",
            (1, 3, _) => "Vesper    They reversed course. Strike my testimony.",
            (2, 3, _) => "Tithe    A counterexample. Bill it to the driver.",
            (0, 2, 0) => "Malakor    Holding course. File the intercept.",
            (1, 2, 0) => "Vesper    Three quiet samples. Take their lane.",
            (2, 2, 0) => "Tithe    Steady course. Collect the toll.",
            (0, 2, -1) => "Malakor    Leftward trend sustained. Cut left.",
            (1, 2, -1) => "Vesper    Left again. Objection overruled.",
            (2, 2, -1) => "Tithe    Still moving left. Collect in advance.",
            (0, 2, _) => "Malakor    Rightward trend sustained. Cut right.",
            (1, 2, _) => "Vesper    Right again. Objection overruled.",
            (2, 2, _) => "Tithe    Still moving right. Collect in advance.",
            (0, _, _) => "Malakor    One sighting. Hold formation.",
            (1, _, _) => "Vesper    An echo is not a second witness.",
            _ => "Tithe    Insufficient evidence. Keep the meter running.",
        }
    }
}
pub fn test() -> bool {
    let mut a = Review::EMPTY;
    a.observe(0, 1, 0, 8);
    a.observe(0, 6, 50, 8);
    for _ in 0..12 {
        a.observe(0, 6, 500, 8);
    }
    if a.repeats != 1 || a.disposition != 1 {
        return false;
    }
    if a.observe(0, 11, 100, 8) != 150 {
        return false;
    }
    if a.observe(0, 16, 0, 34) != 34 || a.reversals != 1 || a.disposition != 3 {
        return false;
    }
    let mut b = Review::EMPTY;
    for k in 0..3 {
        b.observe(1, 1 + k * 7, -50 * k as i32, 0);
    }
    b.disposition == 1 && b.observe(1, 22, -150, 0) == -200
}
