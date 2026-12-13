//! All distances here are mm, time is seconds, velocities mm/s, forces N,
//! yaw in microradians clockwise from north, angular velocity in mrad/s.
//! Four contact patches, flat road. The renderer consumes cm at 30 Hz.
use super::math::sin14;
pub const HZ: i32 = 120;
pub const TAU: i32 = 6283185;
const B: i32 = 2660;
const Q: i32 = 16384;
#[derive(Clone, Copy)]
pub struct Spec {
    pub mass: i32,
    pub inertia: i32,
    pub front: i32,
    pub halftrack: i32,
    pub cg: i32,
    pub torque: i32,
    pub cda: i32,
    pub front_drive: i32,
}
pub const COUPE: Spec = Spec {
    mass: 1510,
    inertia: 2460,
    front: 1370,
    halftrack: 920,
    cg: 485,
    torque: 518,
    cda: 660,
    front_drive: 0,
};
pub const SUV: Spec = Spec {
    mass: 2180,
    inertia: 3950,
    front: 1190,
    halftrack: 880,
    cg: 710,
    torque: 490,
    cda: 1000,
    front_drive: 430,
};
pub fn spec(kind: u8) -> Spec {
    if kind == 1 {
        SUV
    } else {
        COUPE
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub x: i32,
    pub z: i32,
    pub rate: i32,
    pub yaw: i32,
    yaw_rem: i32,
    vel_rem: [i32; 3],
    pos_rem: [i32; 2],
}
pub fn length(x: i32, z: i32) -> i32 {
    ((x as i64 * x as i64 + z as i64 * z as i64) as u64).isqrt() as i32
}
fn sine(t: i32) -> i32 {
    let p = t.rem_euclid(TAU) as i64 * 1024;
    let i = (p / TAU as i64) as i32;
    let frac = (p % TAU as i64) as i32;
    sin14(i) + (sin14(i + 1) - sin14(i)) * frac / TAU
}
pub fn axes(t: i32) -> (i32, i32) {
    (sine(t), sine(t + 1570796))
}
pub fn project(x: i32, z: i32, (s, c): (i32, i32)) -> (i32, i32) {
    (
        ((x as i64 * c as i64 - z as i64 * s as i64) / Q as i64) as i32,
        ((x as i64 * s as i64 + z as i64 * c as i64) / Q as i64) as i32,
    )
}
pub fn rotate(x: i32, z: i32, (s, c): (i32, i32)) -> (i32, i32) {
    project(x, z, (-s, c))
}
fn advance(res: &mut i32, inc: i32, den: i32) -> i32 {
    let a = *res + inc;
    *res = a % den;
    a / den
}
fn ramp(x: i32, y: i32, slew: i32) -> i32 {
    x + (y - x).clamp(-slew, slew)
}
impl Body {
    pub const REST: Self = Self {
        x: 0,
        z: 0,
        rate: 0,
        yaw: 0,
        yaw_rem: 0,
        vel_rem: [0; 3],
        pos_rem: [0; 2],
    };
    pub fn speed(&self) -> i32 {
        length(self.x, self.z)
    }
    pub fn heading(&self) -> i32 {
        ((self.yaw as i64 * 1024 + 3141592) / TAU as i64) as i32 & 1023
    }
    pub fn orient(&mut self, angle: i32) {
        self.yaw = ((angle & 1023) as i64 * TAU as i64 / 1024) as i32;
        self.yaw_rem = 0;
    }
    pub fn velocity(&self) -> (i32, i32) {
        project(self.x, self.z, axes(self.yaw))
    }
    pub fn stationary(&mut self) {
        *self = Self {
            yaw: self.yaw,
            ..Self::REST
        }
    }
    pub fn integrate(&mut self, fx: i32, fz: i32, moment: i32, s: Spec) -> (i32, i32) {
        let (vx, vz, r) = (self.x, self.z, self.rate);
        self.x += advance(&mut self.vel_rem[0], fx * 1000, s.mass * HZ);
        self.z += advance(&mut self.vel_rem[1], fz * 1000, s.mass * HZ);
        self.rate += advance(&mut self.vel_rem[2], moment * 1000, s.inertia * HZ);
        self.yaw =
            (self.yaw + advance(&mut self.yaw_rem, (r + self.rate) * 500, HZ)).rem_euclid(TAU);
        (
            advance(&mut self.pos_rem[0], vx + self.x, 20 * HZ),
            advance(&mut self.pos_rem[1], vz + self.z, 20 * HZ),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub body: Body,
    pub rack: i32,
    pub gear: usize,
    pub rpm: i32,
    pub throttle: i32,
    pub brake: i32,
    pub ax: i32,
    pub ay: i32,
    pub shifting: i32,
    pub reverse: bool,
    pub lock: bool,
    pub esc: i32,
    pub esc_lamp: u8,
    pub wheel: [i32; 4],
    pub steer: [i32; 2],
    pub normal: [i32; 4],
    pub fx: [i32; 4],
    pub fy: [i32; 4],
    pub slip: i32,
    can_reverse: bool,
    wheel_rem: [i32; 4],
}
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub steer: i32,
    pub gas: i32,
    pub brake: i32,
    pub hand: bool,
}
impl Car {
    pub const NEW: Self = Self {
        body: Body::REST,
        rack: 0,
        gear: 1,
        rpm: 850,
        throttle: 0,
        brake: 0,
        ax: 0,
        ay: 0,
        shifting: 0,
        reverse: false,
        lock: false,
        esc: 0,
        esc_lamp: 0,
        can_reverse: true,
        wheel: [0; 4],
        wheel_rem: [0; 4],
        steer: [0; 2],
        normal: [0; 4],
        fx: [0; 4],
        fy: [0; 4],
        slip: 0,
    };
    // Effective overall ratios, including final drive. Index 0 is reverse.
    const RATIO: [i32; 7] = [11600, 13590, 9170, 6680, 5160, 4110, 3330];
    // Simulated yaw stability control. Uses ideal state and road information.
    // The only outputs are a front brake request and an engine torque reduction.
    // Positive clockwise yaw is opposed by braking the left wheel (negative x).
    fn stability(&mut self, u: i32, v: i32, mu: [i32; 4], inhibit: bool) {
        if inhibit || u < 7200 || self.reverse {
            self.esc = 0;
            return;
        }
        let r = self.body.rate;
        let sign = r.signum();
        let beta = (-v as i64 * 1000 / u as i64) as i32 * sign;
        // Linear bicycle reference, capped by available lateral acceleration.
        let under = (u as i64 * u as i64 * 3 / (154 * 9810)) as i32;
        let target = (self.rack * u / (B + under) * sign).max(0);
        let limit = (mu.iter().sum::<i32>() * 9810 / 4) / u;
        let over = (r.abs() - target.min(limit) - 15).max(0);
        let demand = if beta > 38 && r.abs() > 55 {
            ((beta - 38) * 7 + over * 3).min(900)
        } else {
            0
        };
        self.esc = ramp(self.esc, demand * sign, 75);
    }
    pub fn drive(&mut self, s: Spec, input: Input, mu: [i32; 4]) -> (i32, i32) {
        let dir = axes(self.body.yaw);
        let (v, u) = project(self.body.x, self.body.z, dir);
        self.stability(u, v, mu, input.hand);
        self.esc_lamp = if self.esc != 0 {
            54
        } else {
            self.esc_lamp.saturating_sub(1)
        };
        let b = &mut self.body;
        let speed = b.speed();
        let still = speed < 60 && b.rate.abs() < 40;
        if input.brake == 0 {
            self.can_reverse = true;
        }
        if input.gas > 0 {
            self.can_reverse = false;
            if still {
                self.reverse = false;
            }
        }
        if !self.reverse && input.brake > 0 && self.can_reverse && input.gas == 0 && still {
            self.reverse = true;
        }
        if !still && !self.reverse && input.brake > 0 {
            self.can_reverse = false;
        }
        let (gas, brake) = if self.reverse {
            (input.brake * 55 / 100, input.gas)
        } else {
            (input.gas, input.brake)
        };
        let powered = brake == 0 && !input.hand;
        self.throttle = ramp(
            self.throttle,
            if powered && self.esc == 0 { gas } else { 0 },
            if powered { 65 } else { 250 },
        );
        self.brake = ramp(self.brake, brake, 125);
        self.lock = input.hand;
        // A rack takes about 0.31 s from centered to full input. The angle
        // at each front tire follows the inner/outer Ackermann construction.
        self.rack = ramp(
            self.rack,
            input.steer.clamp(-1000, 1000) * 540 / 1000,
            if input.steer == 0 { 19 } else { 15 },
        );
        let (st, ct) = axes(self.rack * 1000);
        let mut front_axes = [(0, Q); 2];
        for i in 0..2 {
            let side = (2 * i as i32 - 1) * s.halftrack;
            let a = ct - st * side / B;
            let scale = length(st, a).max(1);
            let w = (st * Q / scale, a * Q / scale);
            front_axes[i] = w;
            // Inverse CORDIC is unnecessary here. Bisection supplies the
            // display angle in the same 1024 units as the mesh.
            let mut lo = 0;
            let mut hi = 145;
            while lo < hi {
                let mid = (lo + hi) / 2;
                if sin14(mid) * w.1 < sin14(mid + 256) * w.0.abs() {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            self.steer[i] = lo * w.0.signum();
        }
        let wheel_rpm = (u.abs() * 955 / 37000).min(5000);
        let mut gear = if self.reverse { 0 } else { self.gear.max(1) };
        let raw = wheel_rpm * Self::RATIO[gear] / 1000;
        if self.shifting > 0 {
            self.shifting -= 1;
        }
        if self.shifting == 0 && !self.reverse {
            if raw > 4200 + self.throttle * 27 / 10 && gear < 6 {
                gear += 1;
            } else if gear > 1 && raw < 1500 + self.throttle * 13 / 10 {
                gear -= 1;
            }
        }
        if gear != self.gear {
            self.shifting = 14;
            self.gear = gear;
        }
        let ratio = Self::RATIO[gear];
        self.rpm = (wheel_rpm * ratio / 1000).max(850 + self.throttle * 9 / 10);
        let tq = s.torque * (1000 - (self.rpm - 4350).abs().min(4500) * 80 / 1000) / 1000;
        let drive = if self.rpm >= 7450 || !powered {
            0
        } else {
            tq * ratio / 370 * self.throttle / 1000 * (if self.shifting > 0 { 24 } else { 91 })
                / 100
                * if self.reverse { -1 } else { 1 }
        };
        let weight = s.mass * 981 / 100;
        let front =
            ((weight * (B - s.front) - s.mass * self.ax / 1000 * s.cg) / B).clamp(0, weight);
        // Slip demands share a single combined force limit per contact.
        // The regularizing speed limits stiffness near a stop. A locked rear
        // patch opposes its complete contact velocity, independent of steering.
        let mut fx = 0;
        let mut fz = 0;
        let mut yaw = 0i64;
        for i in 0..4 {
            let left = i % 2 == 0;
            let steer = if i < 2 { front_axes[i] } else { (0, Q) };
            let side = if left { -s.halftrack } else { s.halftrack };
            let arm = if i < 2 { s.front } else { s.front - B };
            let load = if i < 2 { front } else { weight - front };
            let tilt = ((load as i64 * self.ay as i64 * s.cg as i64
                / (9810 * 2 * s.halftrack as i64)) as i32)
                .clamp(-load / 2, load / 2);
            let normal = load / 2 + if left { tilt } else { -tilt };
            self.normal[i] = normal;
            let cap = normal * mu[i] / 1000;
            let (lat, long) = project(v + b.rate * arm / 1000, u - b.rate * side / 1000, steer);
            let locked = input.hand && i >= 2;
            let c = if i < 2 { 11 } else { 14 };
            let (mut fa, mut fl) = if locked {
                let d = length(lat, long).max(300);
                (-lat * cap / d, -long * cap / d)
            } else {
                let side_force = (-(normal as i64) * c * lat as i64 / long.abs().max(1900) as i64)
                    .clamp(-1000000, 1000000) as i32;
                let split = if i < 2 {
                    s.front_drive
                } else {
                    1000 - s.front_drive
                };
                let motor = drive * split / 2000;
                let roll = normal * (if mu[i] < 600 { 55 } else { 14 }) / 1000;
                let extra = if (i == 0 && self.esc > 0) || (i == 1 && self.esc < 0) {
                    self.esc.abs()
                } else {
                    0
                };
                let service = self.brake.max(extra) * normal / 1000;
                let resisting = (service + roll).min(long.abs() * s.mass / 52);
                (side_force, motor - resisting * long.signum())
            };
            let demand = length(fa, fl);
            if demand > cap {
                fa = (fa as i64 * cap as i64 / demand as i64) as i32;
                fl = (fl as i64 * cap as i64 / demand as i64) as i32;
            }
            self.fx[i] = fl;
            self.fy[i] = fa;
            let (right, forward) = rotate(fa, fl, steer);
            fx += right;
            fz += forward;
            yaw += arm as i64 * right as i64 - side as i64 * forward as i64;
            if !locked {
                let turn = advance(&mut self.wheel_rem[i], long * 1024, 2325 * HZ);
                self.wheel[i] = (self.wheel[i] + turn) & 1023;
            }
        }
        // F_drag = 0.5 * 1.225 * CdA * speed^2. CdA in thousandths of m^2.
        let drag = |v: i32| (v as i64 * speed as i64 * 6125 * s.cda as i64 / 10000000000000) as i32;
        fx -= drag(v);
        fz -= drag(u);
        self.ax += (fz * 1000 / s.mass - self.ax) / 6;
        self.ay += (fx * 1000 / s.mass - self.ay) / 6;
        self.slip = (v as i64 * 1000 / u.abs().max(1500) as i64).clamp(-5000, 5000) as i32;
        if speed < 35 && b.rate.abs() < 32 && drive == 0 {
            b.stationary();
            return (0, 0);
        }
        let (fx, fz) = rotate(fx, fz, dir);
        b.integrate(fx, fz, (yaw / 1000) as i32, s)
    }
}

// Impulse at a shared world-space contact. Normal points from B to A.
// Lever arms are mm relative to each COM. Include each body's yaw inertia
// in both effective masses. Solve tangential friction after restitution.
type Pair = (i32, i32);
fn dot(a: Pair, b: Pair) -> i32 {
    ((a.0 as i64 * b.0 as i64 + a.1 as i64 * b.1 as i64) / Q as i64) as i32
}
fn arm(r: Pair, axis: Pair) -> i32 {
    dot((r.1, -r.0), axis)
}
fn effective(s: Spec, r: i32) -> i64 {
    1_000_000_000 / s.mass as i64 + r as i64 * r as i64 * 1000 / s.inertia as i64
}
fn closing(b: &Body, r: i32, n: Pair) -> i32 {
    dot((b.x, b.z), n) + b.rate * r / 1000
}
fn apply(b: &mut Body, s: Spec, r: i32, n: Pair, j: i32) {
    let dv = j * 1000 / s.mass;
    b.x += (dv as i64 * n.0 as i64 / Q as i64) as i32;
    b.z += (dv as i64 * n.1 as i64 / Q as i64) as i32;
    b.rate += j * r / s.inertia;
}
pub fn collision(
    a: &mut Body,
    sa: Spec,
    ra: Pair,
    b: &mut Body,
    sb: Spec,
    rb: Pair,
    normal: Pair,
    fixed: bool,
) -> i32 {
    let mut jn = 0;
    for i in 0..2 {
        let n = if i == 0 {
            normal
        } else {
            (normal.1, -normal.0)
        };
        let (ra, rb) = (arm(ra, n), arm(rb, n));
        let speed = closing(a, ra, n) - if fixed { 0 } else { closing(b, rb, n) };
        if i == 0 && speed >= 0 {
            return 0;
        }
        let inv = effective(sa, ra) + if fixed { 0 } else { effective(sb, rb) };
        let j = if i == 0 {
            let k = if speed < -1500 { 1100 } else { 1000 };
            jn = (-speed as i64 * k * 1000 / inv) as i32;
            jn
        } else {
            let limit = jn * 33 / 100;
            ((-speed as i64 * 1_000_000 / inv) as i32).clamp(-limit, limit)
        };
        apply(a, sa, ra, n, j);
        if !fixed {
            apply(b, sb, rb, n, -j);
        }
    }
    jn
}
// Oriented rectangle overlap. Use the smallest separating displacement,
// then the midpoint of the overlapping interval on its tangent.
pub fn manifold(a: i32, b: i32, delta_cm: Pair) -> Option<(Pair, Pair, Pair)> {
    if delta_cm.0.abs().max(delta_cm.1.abs()) > 490 {
        return None;
    }
    let (s, c) = axes(a);
    let (t, d) = axes(b);
    let (ax, az, bx, bz) = ((c, -s), (s, c), (d, -t), (t, d));
    let span = |u: Pair, v: Pair, n: Pair| (dot(u, n).abs() * 950 + dot(v, n).abs() * 2130) / Q;
    let delta = (delta_cm.0 * 10, delta_cm.1 * 10);
    let mut normal = (0, 0);
    let mut best = i32::MAX;
    for n in [az, ax, bz, bx] {
        let dist = dot(delta, n);
        let skin = span(ax, az, n) + span(bx, bz, n) - dist.abs();
        if skin <= 0 {
            return None;
        }
        if skin < best {
            best = skin;
            normal = if dist >= 0 { n } else { (-n.0, -n.1) };
        }
    }
    let n = normal;
    let t = (n.1, -n.0);
    let (wa, wb) = (span(ax, az, t), span(bx, bz, t));
    let u = -dot(delta, t);
    let side = ((u - wb).max(-wa) + (u + wb).min(wa)) / 2;
    let depth = span(ax, az, n) - best / 2;
    let ra = (
        (t.0 * side - n.0 * depth) / Q,
        (t.1 * side - n.1 * depth) / Q,
    );
    Some((n, ra, (ra.0 + delta.0, ra.1 + delta.1)))
}
