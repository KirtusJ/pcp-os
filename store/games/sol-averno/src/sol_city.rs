//! Port Averno. Units are centimetres, 30 Hz and 1024 angular steps per turn.
//! A fixed, two-dimensional street graph. No chainage, recycling or automatic lane selection.
use super::math::{approach, cos14, sin14};
use super::world::{Player, TrafficCar, World, MODE_DRIVING, MODE_FAIL, VEH_ENFORCER, VEH_SUV};
use super::{impact, motion, physics::*, quests, street};
pub const CITY: usize = 4;
pub const EDGE: i32 = 25000;
pub const BLOCK: i32 = 8000;
pub fn offset(v: i32) -> i32 {
    (v + 4000).rem_euclid(BLOCK) - 4000
}
pub fn clear(x: i32, z: i32, r: i32) -> bool {
    for &(cx, cz) in &super::island::COURTS {
        let lx = (x - cx).abs();
        let lz = z - cz;
        if ((lx - 410).abs() < 91 + r && (lz - 255).abs() < 91 + r)
            || (lx < 484 + r && lz > 450 - r && lz < 660 + r)
        {
            return false;
        }
    }
    if x.abs().max(z.abs()) >= 24900 {
        return super::island::unoccupied(x, z, r)
            && [(r, 0), (-r, 0), (0, r), (0, -r)]
                .iter()
                .all(|(a, b)| super::island::traversable(x + a, z + b));
    }
    if super::island::park(x.div_euclid(BLOCK), z.div_euclid(BLOCK)) {
        return super::island::unoccupied(x, z, r);
    }
    if x.abs() >= 24000 || z.abs() >= 24000 {
        return true;
    }
    let Some(site) = super::buildings::lot(x.div_euclid(BLOCK), z.div_euclid(BLOCK)) else {
        return true;
    };
    let [x0, x1, z0, z1] = site.footprint;
    let dx = i64::from((x - x.clamp(x0, x1)).abs());
    let dz = i64::from((z - z.clamp(z0, z1)).abs());
    let r64 = i64::from(r);
    dx * dx + dz * dz >= r64 * r64
}
pub struct City {
    pub docket: super::inferno::Docket,
    pub door: i32,
    pub map: bool,
    pub detail: bool,
    pub pin: Option<Point>,
    pub cursor: Point,
    pub focus: usize,
    pub yaw: i32,
    pub camera: i32,
    pub travel: i64,
    pub car: Car,
    pub analog: Input,
    pub loose: [Option<Body>; 24],
    pub drivers: [Car; 12],
    pub distance_mm: i64,
    pub tour: usize,
    pub bolts: [i32; 6],
    pub discovered: u8,
    pub banner: &'static str,
    pub banner_timer: i32,
}
impl City {
    pub const NEW: Self = Self {
        docket: super::inferno::Docket::EMPTY,
        door: 0,
        map: false,
        detail: false,
        pin: None,
        cursor: (0, 0),
        focus: 5,
        yaw: 0,
        camera: 0,
        travel: 0,
        car: Car::NEW,
        analog: Input {
            steer: 0,
            gas: 0,
            brake: 0,
            hand: false,
        },
        loose: [None; 24],
        drivers: [Car::NEW; 12],
        distance_mm: 0,
        tour: CITY,
        bolts: [0; 6],
        discovered: 0,
        banner: "",
        banner_timer: 0,
    };
}
pub fn vec(yaw: i32, length: i32) -> (i32, i32) {
    let l = i64::from(length);
    (
        ((i64::from(sin14(yaw)) * l + 8192) >> 14) as i32,
        ((i64::from(cos14(yaw)) * l + 8192) >> 14) as i32,
    )
}
pub fn local(yaw: i32, x: i32, z: i32) -> (i32, i32) {
    let (x64, z64) = (i64::from(x), i64::from(z));
    let (s, c) = (i64::from(sin14(yaw)), i64::from(cos14(yaw)));
    (
        ((c * x64 - s * z64) >> 14) as i32,
        ((s * x64 + c * z64) >> 14) as i32,
    )
}
fn fits(x: i32, z: i32, yaw: i32) -> bool {
    let (dx, dz) = vec(yaw, 123);
    clear(x + dx, z + dz, 113) && clear(x - dx, z - dz, 113) && clear(x, z, 113)
}
pub fn reset(w: &mut World) {
    w.city = City::NEW;
    w.radio_timer = 0;
    w.next_gate_s = 0;
    w.player.x = 236;
    w.player.s = 2850;
    for (c, (x, z)) in w.quests.contacts.iter_mut().zip([
        (935, 5025),      // Vespera: Port Averno (Eclipse Spire Plaza)
        (11100, 8910),    // Barnaby: Port Averno (Via Sol)
        (-76000, 81600),  // Vex-Null: Isla Cinder (Caldera Bastion Plaza)
        (-12400, -56750), // Rocco: Cayo Sur (Playa Sur Swap Quay)
        (108200, 62800),  // Sable: Isla Lucero (Cape Lucero Lighthouse Overlook)
    ]) {
        c.x = x;
        c.s = z;
    }
    let cars = &mut w.street.mob.cars;
    for (i, (x, z, yaw)) in [
        (685, 3620, 0),
        (-696, 5650, 512),
        (10720, 7320, 256),
        (-15800, -56750, 256), // Cayo Sur Swap Quay showcase #1
        (-9200, -56750, 256),  // Cayo Sur Swap Quay showcase #2
        (-5200, -56750, 768),  // Cayo Sur Swap Quay showcase #3
        (56700, 22400, 0),     // Isla Lucero west cove coupe
        (107500, 60800, 0),    // Isla Lucero Cape overlook coupe
    ]
    .into_iter()
    .enumerate()
    {
        cars[i + 1] = TrafficCar {
            active: true,
            kind: if i % 3 == 0 { VEH_SUV } else { 0 },
            mat_id: [9, 3, 8, 1, 0][i % 5],
            x,
            s: z,
            yaw_vis: yaw,
            speed: 0,
            ..TrafficCar::EMPTY
        };
    }
    // Traffic patrols downtown loops (0..4, 9..12) plus outer-island highways & Isla Cinder Demon patrol (4..9).
    for i in 0..12 {
        w.traffic[i] = TrafficCar {
            active: true,
            kind: if i == 11 || i == 8 {
                VEH_ENFORCER
            } else {
                (i % 3 == 2) as u8
            },
            mat_id: [8, 9, 1, 3, 0][i % 5],
            speed: 31 + (i as i32 * 17) % 25,
            lane_timer: [
                10300, 21600, 38200, 51000, 2100, 148000, 39100, 210000, 16700, 43200, 28800, 55800,
            ][i],
            ..TrafficCar::EMPTY
        };
        spawn_traffic(i, &mut w.traffic[i], &mut w.city.drivers[i]);
    }
    for (i, a) in w.street.crowd.iter_mut().enumerate() {
        let (x, z) = home(i);
        a.x = x;
        a.s = z as i64;
    }
}
fn home(i: usize) -> (i32, i32) {
    let (x, z) = [
        (0, 0),
        (8000, 0),
        (-8000, 0),
        (0, -8000),
        (16000, -8000),
        (-8000, 8000),
        (-16000, -8000),
        (8000, 8000),
    ][i / 3];
    match i % 3 {
        0 => (x - 400, z + 6970),
        1 => (x + 985, z + 2380),
        _ => (x - 935, z + 5730),
    }
}
// Layout is fixed only for the reference lines. An AI car spawns once.
// From that point the pilot has access to the same pedals and rack as the player.
include!("sol_lanes.rs");
fn spawn_traffic(i: usize, t: &mut TrafficCar, car: &mut Car) {
    let line = LANE[i];
    let k = ((t.lane_timer / 100) * if i % 2 == 0 { 1 } else { -1 }).rem_euclid(line.len() as i32)
        as usize;
    let (x, z, limit) = line[k];
    let (a, b, _) = line[(k + 1) % line.len()];
    t.lane_timer = k as i32;
    t.x = x;
    t.s = z as i64;
    t.yaw_vis = (0..1024)
        .max_by_key(|h| sin14(*h) * (a - x) + cos14(*h) * (b - z))
        .unwrap_or(0);
    let v = (t.speed * 300).min(limit * 10);
    car.body.orient(t.yaw_vis);
    (car.body.x, car.body.z) = vec(t.yaw_vis, v);
    t.speed = v / 300;
}
// Pure pursuit from the rear axle. The target is a few metres down the lane.
// Speed comes from a backward braking envelope, then closed-loop pedal control.
fn pilot(i: usize, t: &mut TrafficCar, car: &mut Car, clearance: i32) -> i32 {
    let line = LANE[i];
    let n = line.len();
    let spec = chassis::spec(t.kind);
    let mut k = t.lane_timer as usize;
    let speed = car.body.speed();
    let (dx, dz) = vec(t.yaw_vis, (spec.front - 2660) / 10);
    let (rx, rz) = (t.x + dx, t.s as i32 + dz);
    let dist = |j: usize| {
        let (x, z, _) = line[j % n];
        (rx as i64 - x as i64).pow(2) + (rz as i64 - z as i64).pow(2)
    };
    k = (k + n - 2..=k + n + 3)
        .min_by_key(|&j| dist(j))
        .unwrap_or(k)
        % n;
    t.lane_timer = k as i32;
    let (x, z, _) = line[(k + 4 + (speed / 3200) as usize) % n];
    let (sx, sz) = local(t.yaw_vis, x - rx, z - rz);
    let l2 = (sx as i64 * sx as i64 + sz as i64 * sz as i64).max(40000);
    let tan = (532000 * sx as i64 / l2).clamp(-600, 600) as i32;
    let steer = tan * 1000 / (540 + tan * tan / 6000);
    let cruise = 9300 + (i as i32 * 17 % 25) * 300;
    // v^2/(2a) + reaction*v <= gap. a=2.8 m/s^2 and reaction=0.7 s.
    let stopping = if clearance >= 6000 {
        20000
    } else {
        ((56000i64 * clearance.max(0) as i64 + 1960 * 1960) as u64).isqrt() as i32 - 1960
    };
    let target = cruise.min(line[k].2 * 10).min(stopping);
    let accel = ((target - speed) * 2 + if target > 0 { 155 } else { 0 }).clamp(-8000, 2400);
    let mut control = Input {
        steer,
        gas: (accel / 7).max(0),
        brake: (-accel / 9).max(0),
        hand: false,
    };
    if target == 0 && speed < 120 {
        control.brake = 0;
        control.gas = 0;
    }
    let grip = wheel_grip(t.x, t.s as i32, car, t.kind);
    for _ in 0..chassis::HZ / 30 {
        let (dx, dz) = car.drive(spec, control, grip);
        t.x += dx;
        t.s += dz as i64;
    }
    t.speed = (car.body.speed() + 150) / 300;
    t.yaw_vis = car.body.heading();
    (dist(k) as u64).isqrt() as i32
}
fn movement(w: &mut World, held: u32, tap: u32) -> (i32, i32) {
    let d = (held & IN_RIGHT != 0) as i32 - (held & IN_LEFT != 0) as i32;
    let gas = held & IN_ACCEL != 0;
    let brake = held & IN_BRAKE != 0;
    let c = &mut w.city;
    let m = &mut w.street.mob;
    if m.foot {
        c.yaw = (c.yaw + d * 18) & 1023;
        if tap & street::EQUIP != 0 {
            m.armed = !m.armed;
            m.swing = 0;
        }
        m.swing = (m.swing - 1).max(0);
        let a = gas as i32 - brake as i32;
        m.moving = a != 0;
        m.running = m.moving && held & IN_SHIFT != 0;
        let step = a * if m.running { 20 } else { 6 };
        m.stride = (m.stride + step * if m.running { 4 } else { 7 }) & 1023;
        return vec(c.yaw, step);
    }
    drive_car(w, held);
    (0, 0)
}

// Road surface and loading are evaluated independently at all four wheels.
use super::chassis::{self, Body, Car, Input};
fn friction(x: i32, z: i32) -> i32 {
    let tile = super::island::land(x, z);
    if tile >= 8 && super::island::road_dist(tile, (x, z)) <= 670 {
        return 880;
    }
    if x.abs().max(z.abs()) < 24900 {
        if offset(x).abs().min(offset(z).abs()) <= 828 {
            return 880;
        }
        if !super::island::park(x.div_euclid(BLOCK), z.div_euclid(BLOCK)) {
            return 740;
        }
    }
    match tile {
        3 => 395,
        4 => 545,
        _ => 480,
    }
}
fn wheel_grip(x: i32, z: i32, car: &Car, kind: u8) -> [i32; 4] {
    let s = chassis::spec(kind);
    let axes = chassis::axes(car.body.yaw);
    core::array::from_fn(|i| {
        let (dx, dz) = chassis::rotate(
            if i % 2 == 0 {
                -s.halftrack
            } else {
                s.halftrack
            },
            s.front - if i < 2 { 0 } else { 2660 },
            axes,
        );
        friction(x + dx / 10, z + dz / 10)
    })
}
fn impact_loss(w: &mut World, j: i32, mass: i32) {
    // A scalar repair estimate from delta-v. It is not a crash reconstruction.
    let dv = j * 100 / mass;
    if dv > 75 {
        knock(w, (dv * dv / 2350).clamp(1, 1000));
    }
}
fn drive_car(w: &mut World, held: u32) {
    let slot = w.street.mob.slot;
    let kind = w.street.mob.cars[slot].kind;
    let spec = chassis::spec(kind);
    let mut car = w.city.car;
    if car.body.heading() != w.city.yaw {
        car.body.orient(w.city.yaw);
    }
    let mut ctrl = w.city.analog;
    if held & 3 != 0 {
        ctrl.steer = (((held >> 1) & 1) as i32 - (held & 1) as i32) * 1000;
    }
    if held & 4 != 0 {
        ctrl.gas = 1000;
    }
    if held & 8 != 0 {
        ctrl.brake = 1000;
    }
    ctrl.hand = held & IN_SPACE != 0;
    let (mut x, mut z) = (w.player.x, w.player.s as i32);
    for _ in 0..chassis::HZ / 30 {
        let grip = wheel_grip(x, z, &car, kind);
        let yaw0 = car.body.yaw;
        let (dx, dz) = car.drive(spec, ctrl, grip);
        let mut yaw = car.body.heading();
        if !fits(x, z, yaw) {
            car.body.yaw = yaw0;
            car.body.rate = 0;
            yaw = car.body.heading();
        }
        let (x0, z0) = (x, z);
        // Sweep in short increments irrespective of the frame rate.
        let n = 1 + dx.abs().max(dz.abs()) / 12;
        for k in 1..=n {
            let (a, b) = (x0 + dx * k / n, z0 + dz * k / n);
            if !fits(a, b, yaw) {
                let bx = a != x && !fits(a, z, yaw);
                let bz = b != z && !fits(x, b, yaw);
                let norm = if bx || (!bz && dx.abs() > dz.abs()) {
                    (-dx.signum() * 16384, 0)
                } else {
                    (0, -dz.signum() * 16384)
                };
                let (wx, wz) = vec(yaw, 123);
                let lever = if !clear(a + wx, b + wz, 113) {
                    (wx * 10, wz * 10)
                } else if !clear(a - wx, b - wz, 113) {
                    (-wx * 10, -wz * 10)
                } else {
                    (0, 0)
                };
                let mut wall = Body::REST;
                let j = chassis::collision(
                    &mut car.body,
                    spec,
                    lever,
                    &mut wall,
                    spec,
                    (0, 0),
                    norm,
                    true,
                );
                impact_loss(w, j, spec.mass);
                if norm.0 != 0 && fits(x, b, yaw) {
                    z = b;
                } else if norm.1 != 0 && fits(a, z, yaw) {
                    x = a;
                }
                break;
            }
            let mut contact = false;
            for i in 0..24 {
                let t = if i < 12 {
                    w.street.mob.cars[i]
                } else {
                    w.traffic[i - 12]
                };
                if !t.active || (a - t.x).abs().max((b - t.s as i32).abs()) > 490 {
                    continue;
                }
                let mut other = w.city.loose[i].unwrap_or_else(|| {
                    let mut r = Body::REST;
                    r.orient(t.yaw_vis);
                    if i >= 12 {
                        r = w.city.drivers[i - 12].body;
                    }
                    r
                });
                if let Some((normal, ra, rb)) =
                    chassis::manifold(car.body.yaw, other.yaw, (a - t.x, b - t.s as i32))
                {
                    let so = chassis::spec(t.kind);
                    let j = chassis::collision(
                        &mut car.body,
                        spec,
                        ra,
                        &mut other,
                        so,
                        rb,
                        normal,
                        false,
                    );
                    if j > 0 {
                        impact_loss(w, j, spec.mass);
                        w.city.loose[i] = Some(other);
                        if i < 12 {
                            let dv = j * 100 / so.mass;
                            w.street.mob.hull[i] = (w.street.mob.hull[i] - dv * dv / 2350).max(0);
                        }
                        contact = true;
                        break;
                    }
                }
            }
            if contact {
                break;
            }
            x = a;
            z = b;
        }
        w.city.distance_mm += chassis::length(car.body.x, car.body.z) as i64;
    }
    let p = &mut w.player;
    let (side, forward) = car.body.velocity();
    p.speed = ((car.body.speed() + 150) / 300) * if forward < 0 { -1 } else { 1 };
    p.steer = car.rack * 256 / 540;
    p.braking = car.brake > 50 || car.esc.abs() > 50;
    p.boosting = false;
    p.boost = 0;
    p.drifting = forward > 6500
        && side.abs() * 100 > forward * 14
        && car.body.rate.abs() > 225
        && side.signum() != car.body.rate.signum();
    p.drift_angle = (car.slip * 163 / 1000).clamp(-256, 256);
    p.wheel_spin = car.wheel[2];
    (p.nose_pitch, p.body_roll) = p.ride.load(-car.ax / 820, 0, car.ay / 1280, 0);
    p.x = x;
    p.s = z as i64;
    w.city.travel = w.city.distance_mm / (chassis::HZ * 10) as i64;
    w.city.yaw = car.body.heading();
    w.city.car = car;
}
fn displaced(w: &mut World) {
    for i in 0..24 {
        let Some(mut b) = w.city.loose[i] else {
            continue;
        };
        let t = if i < 12 {
            &mut w.street.mob.cars[i]
        } else {
            &mut w.traffic[i - 12]
        };
        if !t.active {
            w.city.loose[i] = None;
            continue;
        }
        let spec = chassis::spec(t.kind);
        for _ in 0..chassis::HZ / 30 {
            let speed = b.speed();
            if speed < 80 && b.rate.abs() < 60 {
                b.stationary();
                break;
            }
            let drag = spec.mass * friction(t.x, t.s as i32) * 8 / 1000;
            let force = |v: i32| -v * drag / speed.max(190);
            let moment = (-b.rate * spec.inertia / 20).clamp(-drag, drag);
            let (x, z) = b.integrate(force(b.x), force(b.z), moment, spec);
            if !fits(t.x + x, t.s as i32 + z, b.heading()) {
                b.stationary();
                break;
            }
            t.x += x;
            t.s += z as i64;
            t.yaw_vis = b.heading();
        }
        t.speed = b.speed() / 300;
        w.city.loose[i] = Some(b);
    }
}

// Once a car leaves its route, subsequent hits on other cars still transfer
// momentum. One pass over unordered pairs, after all vehicles have advanced.
fn secondary_contacts(w: &mut World) {
    let at = |k: usize| {
        if k < 12 {
            w.street.mob.cars[k]
        } else {
            w.traffic[k - 12]
        }
    };
    let initial = |k: usize, yaw: i32| {
        if k >= 12 {
            w.city.drivers[k - 12].body
        } else {
            let mut b = Body::REST;
            b.orient(yaw);
            b
        }
    };
    for i in 0..24 {
        let a = at(i);
        if !a.active {
            continue;
        }
        for j in i + 1..24 {
            let b = at(j);
            if !b.active || (a.x - b.x).abs().max((a.s - b.s).abs() as i32) > 490 {
                continue;
            }
            let mut pa = w.city.loose[i].unwrap_or_else(|| initial(i, a.yaw_vis));
            let mut pb = w.city.loose[j].unwrap_or_else(|| initial(j, b.yaw_vis));
            let Some((normal, ra, rb)) =
                chassis::manifold(pa.yaw, pb.yaw, (a.x - b.x, (a.s - b.s) as i32))
            else {
                continue;
            };
            if chassis::collision(
                &mut pa,
                chassis::spec(a.kind),
                ra,
                &mut pb,
                chassis::spec(b.kind),
                rb,
                normal,
                false,
            ) > 0
            {
                w.city.loose[i] = Some(pa);
                w.city.loose[j] = Some(pb);
            }
        }
    }
}
fn switch(w: &mut World) {
    let (x, z) = (w.player.x, w.player.s as i32);
    if !w.street.mob.foot {
        if w.city.car.body.speed() > 450 {
            return;
        }
        let yaw = w.city.yaw;
        for d in [171, -171, 218, -218] {
            let (dx, dz) = vec(yaw + 256, d);
            if !clear(x + dx, z + dz, 33)
                || w.street
                    .mob
                    .cars
                    .iter()
                    .any(|a| a.active && overlap(a, x + dx, z + dz, 0, true))
            {
                continue;
            }
            let m = &mut w.street.mob;
            let a = &mut m.cars[m.slot];
            a.x = x;
            a.s = z as i64;
            a.active = true;
            a.speed = 0;
            a.yaw_vis = yaw;
            m.hull[m.slot] = w.player.hull;
            m.foot = true;
            m.moving = false;
            m.armed = false;
            m.swing = 0;
            m.stride = 0;
            m.running = false;
            w.player = Player::new();
            w.player.x = x + dx;
            w.player.s = (z + dz) as i64;
            w.city.car = Car::NEW;
            break;
        }
    } else {
        street::change(w);
        if !w.street.mob.foot {
            w.city.yaw = w.street.mob.cars[w.street.mob.slot].yaw_vis;
            w.city.camera = w.city.yaw;
            w.city.car = Car::NEW;
            w.city.car.body.orient(w.city.yaw);
            w.city.loose[w.street.mob.slot] = None;
        }
    }
}
fn overlap(t: &TrafficCar, x: i32, z: i32, yaw: i32, foot: bool) -> bool {
    let (dx, dz) = (x - t.x, z - t.s as i32);
    if dx.abs().max(dz.abs()) > 520 {
        return false;
    }
    let (a, b) = local(t.yaw_vis, dx, dz);
    if foot {
        return a.abs() < 124 && b.abs() < 240;
    }
    let (c, d) = local(yaw, dx, dz);
    let (sn, cs) = vec(yaw - t.yaw_vis, 1024);
    let long = 213 + (cs.abs() * 213 + sn.abs() * 95) / 1024;
    let wide = 95 + (cs.abs() * 95 + sn.abs() * 213) / 1024;
    a.abs() < wide && b.abs() < long && c.abs() < wide && d.abs() < long
}
fn knock(w: &mut World, amount: i32) {
    if w.player.hit_cooldown > 0 || w.street.mob.foot {
        return;
    }
    w.collisions += 1;
    w.player.hull = (w.player.hull - amount).max(0);
    w.player.hit_cooldown = 16;
    w.shake_ticks = (amount / 9).clamp(2, 10);
}
fn move_player(w: &mut World, dx: i32, dz: i32) {
    let (x, z) = (w.player.x, w.player.s as i32);
    let (mut px, mut pz) = (x, z);
    let n = 1 + dx.abs().max(dz.abs()) / 12;
    for i in 1..=n {
        let (a, b) = (x + dx * i / n, z + dz * i / n);
        let valid = |a, b| {
            super::buildings::fit(a, b, w.city.door)
                && !w
                    .street
                    .mob
                    .cars
                    .iter()
                    .chain(w.traffic.iter())
                    .any(|t| t.active && overlap(t, a, b, w.city.yaw, true))
        };
        if valid(a, b) {
            px = a;
            pz = b;
        } else if valid(a, pz) {
            px = a;
        } else if valid(px, b) {
            pz = b;
        } else {
            break;
        }
    }
    w.player.x = px;
    w.player.s = pz as i64;
}
// Reserve the first common patch ahead of two approaching drivers.
// The nearer vehicle clears first. Equal distances use the stable fleet index.
fn yield_gap(i: usize, t: &TrafficCar, j: usize, p: &TrafficCar) -> i32 {
    if i == j || (p.x - t.x).abs().max((p.s - t.s).abs() as i32) > 7800 {
        return 6000;
    }
    let a = LANE[i];
    let b = LANE[j];
    let mut order = (100usize, 100usize);
    let mut wait = 6000;
    for ai in (1..=41).step_by(2) {
        let (x, z, _) = a[(t.lane_timer as usize + ai) % a.len()];
        for bj in (1..=41).step_by(2) {
            let cost = (ai + bj, if i < j { ai } else { bj });
            if cost >= order {
                break;
            }
            let (u, v, _) = b[(p.lane_timer as usize + bj) % b.len()];
            let delta = x.abs_diff(u).max(z.abs_diff(v));
            if delta > 405 || (x - u) * (x - u) + (z - v) * (z - v) > 405 * 405 {
                continue;
            }
            order = cost;
            wait = if (ai, i) > (bj, j) {
                (ai as i32 * 100 - 695).max(0)
            } else {
                6000
            };
        }
    }
    wait
}
fn traffic(w: &mut World) {
    let snapshot = w.traffic;
    let (x, z) = (w.player.x, w.player.s as i32);
    for i in 0..12 {
        let mut t = w.traffic[i];
        if w.city.loose[12 + i].is_some() || !t.active {
            continue;
        }
        let (a, b) = local(t.yaw_vis, x - t.x, z - t.s as i32);
        if t.kind == VEH_ENFORCER {
            let across = if t.yaw_vis % 512 == 0 { x } else { z };
            w.reviews[i].observe(i, w.tick, across, 0);
        }

        // Preview obstacles with a stopping-distance constraint. The lane
        // index is strictly a steering hint. It never sets position or speed.
        let mut clearance = 6000;
        for (j, p) in snapshot.iter().enumerate() {
            if p.active && w.city.loose[j + 12].is_none() {
                clearance = clearance.min(yield_gap(i, &t, j, p));
            }
        }
        let mut ahead = |side: i32, along: i32, space: i32| {
            if side.abs() < 222 && along > 0 && along < 6000 {
                clearance = clearance.min((along - space).max(0));
            }
        };
        ahead(a, b, if w.street.mob.foot { 420 } else { 680 });
        for (j, p) in snapshot.iter().chain(w.street.mob.cars.iter()).enumerate() {
            if !p.active {
                continue;
            }
            let (u, v) = local(t.yaw_vis, p.x - t.x, p.s as i32 - t.s as i32);
            if j < 12
                && w.city.loose[j + 12].is_none()
                && (p.yaw_vis - t.yaw_vis + 82).rem_euclid(1024) > 164
            {
                continue;
            }
            ahead(u, v, 645);
        }
        if !t.near_missed
            && a.abs() > 210
            && a.abs() < 365
            && b.abs() < 195
            && w.player.speed.abs() > 42
        {
            t.near_missed = true;
            w.near_misses += 1;
        } else if b.abs() > 1400 {
            t.near_missed = false;
        }
        if t.startle_timer > 0 {
            t.startle_timer -= 1;
        }

        let before = t;
        let mut driver = w.city.drivers[i];
        pilot(i, &mut t, &mut driver, clearance);
        // If the player cuts in beyond stopping distance, resolve car contact
        // as a two-body collision. Never push the walking player into scenery.
        if overlap(&t, x, z, w.city.yaw, w.street.mob.foot) {
            if w.street.mob.foot {
                t = before;
                driver.body.stationary();
                t.speed = 0;
            } else if let Some((normal, ra, rb)) = chassis::manifold(
                w.city.car.body.yaw,
                driver.body.yaw,
                (x - t.x, z - t.s as i32),
            ) {
                let spec = chassis::spec(w.street.mob.cars[w.street.mob.slot].kind);
                let impulse = chassis::collision(
                    &mut w.city.car.body,
                    spec,
                    ra,
                    &mut driver.body,
                    chassis::spec(t.kind),
                    rb,
                    normal,
                    false,
                );
                if impulse > 0 {
                    impact_loss(w, impulse, spec.mass);
                    w.city.loose[12 + i] = Some(driver.body);
                    t = before;
                    t.speed = driver.body.speed() / 300;
                }
            }
        }
        w.city.drivers[i] = driver;
        w.traffic[i] = t;
    }
}
fn crowd(w: &mut World, held: u32) {
    let (x, z) = (w.player.x, w.player.s as i32);
    let foot = w.street.mob.foot;
    let v = w.player.speed.abs();
    let punch = held & street::FIRE != 0 && foot && !w.street.mob.armed && w.street.mob.swing == 0;
    if punch {
        w.street.mob.swing = 13;
        w.street.mob.strikes += 1;
    }
    for i in 0..24 {
        let a = &mut w.street.crowd[i];
        if a.down > 0 {
            a.down += 1;
            continue;
        }
        let (u, r) = home(i);
        let pace = if a.panic > 0 {
            a.panic -= 1;
            13
        } else {
            a.pace
        };
        a.phase = (a.phase + pace * 7) & 1023;
        if i % 3 == 0 {
            a.x += a.dir * pace;
            if (a.x - u - 400).abs() > 1020 {
                a.dir = -(a.x - u - 400).signum()
            }
        } else {
            a.s += (a.dir * pace) as i64;
            if (a.s - r as i64).abs() > 840 {
                a.dir = -(a.s - r as i64).signum() as i32;
            }
        }
        let (side, forward) = local(w.city.yaw, a.x - x, a.s as i32 - z);
        if punch && side.abs() < 60 && (-25..128).contains(&forward) {
            a.down = 1;
            w.street.falls[i] = 2;
            w.street.notice = 5;
            w.street.alert = 390;
        } else if !foot && v > 4 && side.abs() < 122 && forward.abs() < 226 {
            if v < 25 {
                a.panic = 48;
            } else {
                a.down = 1;
                w.street.struck += 1;
                w.street.falls[i] = (1 + v / 36).min(7);
                w.shake_ticks = w.shake_ticks.max(w.street.falls[i]);
                w.street.notice = 1;
                w.street.alert = 390;
            }
        }
    }
    // Existing fictional Hellfire effect in world space, clipped at the street wall.
    if held & street::FIRE != 0 && (!foot || w.street.mob.armed) && w.street.timer == 0 {
        if let Some(i) = w.street.fire.iter().position(|b| b.life == 0) {
            let (a, b) = vec(w.city.yaw, if foot { 34 } else { 222 });
            w.street.fire[i] = street::Ember {
                x: x + a,
                s: (z + b) as i64,
                y: 92,
                life: 19,
            };
            w.city.bolts[i] = w.city.yaw;
            w.street.timer = 8;
            w.street.sent += 1;
        }
    }
    for (i, b) in w.street.fire.iter_mut().enumerate() {
        if b.life == 0 {
            continue;
        }
        let (dx, dz) = vec(w.city.bolts[i], 74);
        b.life -= 1;
        for _ in 0..8 {
            b.x += dx;
            b.s += dz as i64;
            if !clear(b.x, b.s as i32, 4) {
                b.life = 0;
                break;
            }
            if let Some(k) = w
                .street
                .crowd
                .iter()
                .position(|a| a.down == 0 && (b.x - a.x).abs() < 54 && (b.s - a.s).abs() < 54)
            {
                w.street.crowd[k].down = 1;
                w.street.falls[k] = 3;
                w.street.hit += 1;
                w.street.notice = 2;
                w.street.alert = 390;
                b.life = 0;
                break;
            }
            if let Some(t) = w
                .traffic
                .iter_mut()
                .find(|t| t.active && overlap(t, b.x, b.s as i32, 0, true))
            {
                t.speed = 0;
                w.street.wreck += 1;
                w.street.alert = 390;
                b.life = 0;
                break;
            }
        }
    }
}
pub fn step(w: &mut World, held: u32, tap: u32) {
    for a in [
        &mut w.shake_ticks,
        &mut w.player.hit_cooldown,
        &mut w.player.horn_flash,
        &mut w.street.alert,
        &mut w.street.timer,
        &mut w.city.banner_timer,
    ] {
        *a = (*a - 1).max(0);
    }
    if tap & street::USE != 0 {
        switch(w);
    }
    if tap & IN_E != 0 && !quests::try_interact(w) && !w.street.mob.foot {
        w.player.horn_flash = 15;
    }
    let sensed = w.street.mob.foot && super::buildings::at_door(w.player.x, w.player.s as i32);
    w.city.door = approach(
        w.city.door,
        if sensed {
            super::buildings::LOBBY.half
        } else {
            0
        },
        13,
    );
    let (dx, dz) = movement(w, held, tap);
    if w.street.mob.foot {
        move_player(w, dx, dz);
    }
    displaced(w);
    traffic(w);
    secondary_contacts(w);
    crowd(w, held | tap);
    quests::advance(w);
    super::inferno::advance(w);
    // Archipelago landmark discovery check (8 vistas across all 4 islands)
    let (px_now, pz_now) = (w.player.x, w.player.s as i32);
    for lm in &super::island::LANDMARKS {
        let bit = 1u8 << lm.bit;
        if (w.city.discovered & bit) == 0
            && (px_now - lm.x).abs() <= lm.radius
            && (pz_now - lm.z).abs() <= lm.radius
        {
            w.city.discovered |= bit;
            if lm.bit != 0 {
                w.city.banner = lm.banner;
                w.city.banner_timer = 150;
            }
        }
    }
    checkpoints(w);
    if let Some(goal) = w.city.pin {
        if distance(goal, (w.player.x, w.player.s as i32))
            <= if goal == (1115, 4776) { 260 } else { 550 }
        {
            w.city.pin = None;
        }
    }
    let yaw = w.city.yaw;
    let c = &mut w.city;
    let diff = (yaw - c.camera + 512) & 1023;
    let lag = diff - 512;
    c.camera = (c.camera + if lag.abs() <= 3 { lag } else { lag * 3 / 8 }) & 1023;
    w.sky_shift = (c.camera * 1920 / 1024 - 35).rem_euclid(1920);
    if w.player.hull == 0 {
        w.tick = 0;
        w.mode = MODE_FAIL;
        w.fail_reason = "VEHICLE TOTALLED";
    }
}
fn contact_tests(w: &mut World) -> i32 {
    let mut straight = 0;
    for (i, (dx, kind)) in [(0, 0), (110, 0), (0, VEH_SUV), (265, 0)]
        .into_iter()
        .enumerate()
    {
        w.start_contract(CITY);
        w.street.mob.cars.fill(TrafficCar::EMPTY);
        w.traffic.fill(TrafficCar::EMPTY);
        let z = w.player.s + 460;
        w.street.mob.cars[1] = TrafficCar {
            active: true,
            kind,
            x: w.player.x + dx,
            s: z,
            ..TrafficCar::EMPTY
        };
        w.city.car.body.z = 15000;
        for _ in 0..2 {
            drive_car(w, 0);
            displaced(w);
        }
        let b = w.city.car.body;
        if i == 3 {
            if w.collisions != 0 || w.city.loose[1].is_some() || b.z <= 14500 {
                return 64;
            }
            continue;
        }
        if w.collisions != 1
            || w.street.mob.cars[1].s <= z
            || !w.city.loose[1].is_some_and(|p| p.z > 0)
        {
            return 60 + i as i32;
        }
        match i {
            0 => {
                if b.rate != 0 || b.z <= 0 || b.z > 7700 {
                    return 65;
                }
                straight = b.z;
            }
            1 => {
                if b.rate.abs() < 100 || b.z <= straight {
                    return 66;
                }
            }
            _ => {
                if b.z <= 0 || b.z >= straight {
                    return 67;
                }
            }
        }
    }
    w.start_contract(CITY);
    w.street.mob.cars.fill(TrafficCar::EMPTY);
    w.traffic.fill(TrafficCar::EMPTY);
    for i in 1..=2 {
        w.street.mob.cars[i] = TrafficCar {
            active: true,
            kind: 0,
            x: w.player.x,
            s: w.player.s + 460 * i as i64,
            ..TrafficCar::EMPTY
        };
    }
    let z = w.street.mob.cars[2].s;
    w.city.car.body.z = 15000;
    for _ in 0..6 {
        drive_car(w, 0);
        displaced(w);
        secondary_contacts(w);
    }
    if w.street.mob.cars[2].s <= z || !w.city.loose[2].is_some_and(|car| car.z > 500) {
        return 68;
    }
    crate::log(b"SOL CITY IMPULSES PASS center, offset, heavier target, miss, chain\n");
    0
}
pub fn tests(w: &mut World) -> i32 {
    let result = contact_tests(w);
    if result != 0 {
        return result;
    }
    w.start_contract(CITY);
    let original = w.quests.contacts[0].s;
    for _ in 0..72 {
        super::physics::step_world(w, IN_BRAKE, 0);
    }
    if w.player.s >= 2000 || w.player.speed >= 0 || w.time_left != 0 || w.gates_cleared != 0 {
        return 1;
    }
    for _ in 0..60 {
        super::physics::step_world(w, IN_ACCEL, 0);
    }
    w.start_contract(CITY);
    let y = w.city.yaw;
    super::physics::step_world(w, IN_LEFT, 0);
    if y != w.city.yaw {
        return 2;
    }
    for _ in 0..48 {
        super::physics::step_world(w, IN_ACCEL | IN_RIGHT, 0);
    }
    if w.city.yaw == 0 || w.mode != MODE_DRIVING || w.quests.contacts[0].s != original {
        return 3;
    }
    w.start_contract(CITY);
    w.city.yaw = 256;
    w.player.x = 932;
    w.city.car.body.x = 22000;
    drive_car(w, 0);
    if w.player.x > 966 || w.player.hull >= 1000 || w.collisions != 1 || w.city.car.body.x >= 0 {
        return 4;
    }
    let h = w.player.hull;
    drive_car(w, 0);
    if h != w.player.hull {
        return 5;
    }
    w.start_contract(CITY);
    w.city.yaw = 768;
    w.player.s = 8000;
    switch(w);
    if !w.street.mob.foot || w.player.s != 8171 {
        return 6;
    }
    switch(w);
    if w.city.yaw != 768 || w.street.mob.foot {
        return 7;
    }
    for (speed, falls) in [(12, 0), (29, 1), (125, 4)] {
        w.start_contract(CITY);
        w.city.yaw = 256;
        w.street.crowd[0].x = 390;
        w.street.crowd[0].s = w.player.s;
        w.player.speed = speed;
        crowd(w, 0);
        crowd(w, 0);
        if w.street.falls[0] != falls || w.street.struck != i32::from(falls > 0) {
            return 8;
        }
    }
    w.start_contract(CITY);
    for _ in 0..2400 {
        super::physics::step_world(w, 0, 0);
    }
    if w.quests.contacts[0].s != original
        || w.mode != MODE_DRIVING
        || w.gates_cleared != 0
        || w.player.speed != 0
        || w.player.hull != 1000
    {
        return 9;
    }
    let base = audit(w);
    if base != 0 {
        return base;
    }
    bridge_trials(w)
}
// All public-map coordinates use the same centimetres as the simulation. Route over
// actual links, never a straight guidance line across a block.
pub type Point = (i32, i32);
pub const AXES: [i32; 7] = [-24000, -16000, -8000, 0, 8000, 16000, 24000];
pub fn distance(a: Point, b: Point) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}
pub fn street_name((x, z): Point) -> &'static str {
    for (i, &(px, pz)) in super::island::COURTS.iter().enumerate() {
        if (x - px).abs() < 1900 && (z - pz).abs() < 1600 {
            return super::inferno::CREWS[i];
        }
    }
    let tile = super::island::land(x, z);
    if let Some(bridge) = super::island::bridge_name(tile) {
        return bridge;
    }
    if x.abs().max(z.abs()) > 24800 {
        return match super::island::island_id(x, z) {
            super::island::ISLAND_LUCERO => {
                if z > 42000 {
                    "Cape Lucero"
                } else if z < -20000 {
                    "Sol Reef Point"
                } else if x > 76000 && x < 102000 {
                    "Lucero Ridge"
                } else {
                    "Isla Lucero"
                }
            }
            super::island::ISLAND_SUR => {
                if x < -44000 {
                    "El Faro Dunes"
                } else if x > 44000 {
                    "East Surf Spit"
                } else if z < -96000 {
                    "Playa Sur Beach"
                } else if (z + 84000).abs() < 8000 {
                    "Playa Sur Strip"
                } else {
                    "Cayo Sur Quay"
                }
            }
            super::island::ISLAND_CINDER => {
                if x < -98000 {
                    "Obsidian Crag"
                } else if z > 76000 && x > -92000 {
                    "Caldera Bastion"
                } else {
                    "Isla Cinder"
                }
            }
            _ => {
                if z > 54000 {
                    "Cinder Heights"
                } else if z > 25400 {
                    "North Bay Road"
                } else if x < -24800 {
                    "Marina Bend"
                } else if x > 24800 {
                    "East Quay"
                } else {
                    "South Quay"
                }
            }
        };
    }
    let ix = ((x + 28000) / 8000).clamp(0, 6) as usize;
    let iz = ((z + 28000) / 8000).clamp(0, 6) as usize;
    if offset(x).abs() <= offset(z).abs() {
        [
            "West Quay",
            "Juniper",
            "Marina Drive",
            "Paseo Central",
            "Caldera",
            "Hotel Row",
            "East Quay",
        ][ix]
    } else {
        [
            "South Pier",
            "Mercado",
            "Vela",
            "Civic Way",
            "Via Sol",
            "Palisades",
            "North Pier",
        ][iz]
    }
}
pub fn snap(p: Point) -> Point {
    super::island::nearest(p).1
}
pub fn selection(w: &World) -> Point {
    if w.city.focus >= 7 {
        return super::inferno::SEATS[w.city.focus - 7];
    }
    if w.city.focus == 6 {
        let a = super::buildings::LOBBY;
        (a.x - 85, a.z)
    } else if w.city.focus < 5 {
        let c = w.quests.contacts[w.city.focus];
        (c.x, c.s as i32)
    } else if w.city.pin == Some(w.city.cursor) {
        w.city.cursor
    } else {
        snap(w.city.cursor)
    }
}

// All showroom drives enter this same world. A route only supplies timing
// locations, and never writes the driver's pose, velocity or steering inputs.
pub const ROUTES: [&[Point]; 3] = [
    &[
        (0, 7600),
        (4000, 8000),
        (8000, 8000),
        (8000, 4000),
        (8000, 0),
        (4000, 0),
        (0, 0),
        (0, -8000),
        (0, -16000),
        (0, -24000),
    ],
    &[
        (0, 8000),
        (8000, 8000),
        (16000, 8000),
        (24000, 8000),
        (31000, 14000),
        (31000, 0),
        (39800, 0),
        (54000, 0),
        (56000, 24000),
        (60000, 48000),
        (74000, 74000),
        (96000, 82000),
    ],
    &[
        (0, 8000),
        (8000, 8000),
        (8000, 0),
        (8000, -8000),
        (8000, -16000),
        (0, -16000),
        (0, -24000),
        (0, -31000),
        (0, -44000),
        (0, -56000),
        (34000, -56000),
        (68000, -60000),
        (84000, -76000),
        (88000, -96000),
    ],
];
pub fn begin(w: &mut World, mode: usize) {
    w.start_contract(CITY);
    w.city.tour = mode;
    if mode == 3 {
        w.player.x = -10000;
        w.player.s = -56000;
        w.city.yaw = 768;
        w.city.camera = 768;
        w.city.car.body.orient(768);
        w.sky_shift = 1405;
    } else if mode < 3 {
        w.city.docket.intro = true;
    }
}
pub fn split(w: &World) -> Option<Point> {
    ROUTES
        .get(w.city.tour)?
        .get(w.gates_cleared as usize)
        .copied()
}
fn checkpoints(w: &mut World) {
    let Some(q) = split(w) else { return };
    if !w.street.mob.foot
        && w.player.hull > 0
        && super::island::norm(q, (w.player.x, w.player.s as i32)) < 1100
    {
        w.gates_cleared += 1;
        if split(w).is_none() {
            let best = &mut w.best_scores[w.city.tour];
            let elapsed = w.tick as i32;
            if *best == 0 || elapsed < *best {
                *best = elapsed;
            }
            w.time_left = elapsed;
            w.mode = super::world::MODE_WIN;
        }
    }
}
pub fn goal(w: &World) -> Option<Point> {
    if let Some(q) = w.city.pin {
        Some(q)
    } else if w.quests.has_drop_zone() {
        Some((w.quests.drop_x, w.quests.drop_s as i32))
    } else {
        split(w)
    }
}
pub use super::island::route;
pub fn map_input(w: &mut World, held: u32, pressed: u32) -> bool {
    let c = &mut w.city;
    if pressed & 131072 != 0 {
        c.map = !c.map;
        if c.map {
            c.cursor = c.pin.unwrap_or((w.player.x, w.player.s as i32));
            c.focus = 5;
        }
        return true;
    }
    if !c.map {
        return false;
    }
    if pressed & IN_P != 0 {
        c.map = false;
        return true;
    }
    if pressed & street::USE != 0 {
        c.detail = !c.detail;
    }
    if pressed & IN_R != 0 {
        c.pin = None;
        c.focus = 5;
        c.cursor = (w.player.x, w.player.s as i32);
    }
    if pressed & IN_SHIFT != 0 {
        c.focus = if (7..15).contains(&c.focus) {
            c.focus + 1
        } else {
            7
        };
        c.cursor = super::inferno::SEATS[c.focus - 7];
    }
    if pressed & IN_SPACE != 0 {
        c.focus = 6;
        let a = super::buildings::LOBBY;
        c.cursor = (a.x - 85, a.z);
    }
    if pressed & IN_E != 0 {
        c.focus = if c.focus >= 4 { 0 } else { c.focus + 1 };
        let a = w.quests.contacts[c.focus];
        c.cursor = (a.x, a.s as i32);
    }
    let h = held | pressed;
    let x = (h & 2 != 0) as i32 - (h & 1 != 0) as i32;
    let z = (h & (4 | 32768) != 0) as i32 - (h & (8 | 65536) != 0) as i32;
    let stride = if c.detail { 410 } else { 1570 };
    if x != 0 || z != 0 {
        c.focus = 5;
        c.cursor = (
            (c.cursor.0 + x * stride).clamp(-124000, 124000),
            (c.cursor.1 + z * stride).clamp(-124000, 124000),
        );
    }
    if pressed & IN_ENTER != 0 {
        w.city.pin = Some(selection(w));
        if super::island::island_id(w.player.x, w.player.s as i32) == 0 {
            w.city.docket.lessons |= 2;
        }
        w.city.map = false;
    }
    true
}

include!("sol_recorded.rs");
pub fn witness(w: &mut World, lap: bool, limit: usize) {
    use super::physics::step_world;
    *w = World::new();
    step_world(w, 0, 32);
    let drive = if lap { LAP } else { DROP };
    let mut count = 0;
    for &(k, n) in drive {
        for t in 0..n {
            if count >= limit {
                return;
            }
            step_world(w, k, if t == 0 { k } else { 0 });
            count += 1;
        }
    }
}
fn audit(w: &mut World) -> i32 {
    use super::island::{edges, node, route, N};
    use super::physics::step_world;
    for (a, b) in edges() {
        for k in 0..=60 {
            let x = a.0 + (b.0 - a.0) * k / 60;
            let z = a.1 + (b.1 - a.1) * k / 60;
            if !clear(x, z, 240) {
                return 10;
            }
        }
    }
    for i in 0..N {
        let start = node(i);
        let end = node((i * 19 + 54) % N);
        let r = route(start, end);
        if r[0] != start || r.last() != Some(&end) {
            return 11;
        }
        for pair in r.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a != b && !edges().any(|(u, v)| (u, v) == (a, b) || (v, u) == (a, b)) {
                return 12;
            }
        }
    }
    if clear(44300, 44000, 35) || !clear(39800, 0, 230) || clear(4000, 4000, 30) {
        return 13;
    }
    // Verify wide open sea channels physically separate Port Averno and all three outer islands.
    if super::island::land(42500, 20000) >= 2
        || super::island::land(18000, -43000) >= 2
        || super::island::land(-40000, 58000) >= 2
        || super::island::land(86000, -64000) >= 2
    {
        return 19;
    }
    let time = w.tick;
    step_world(w, 0, 131072);
    step_world(w, 0, 512);
    step_world(w, 0, 32);
    if w.city.map || time != w.tick || w.city.pin != Some((935, 5025)) {
        return 14;
    }
    step_world(w, 0, 131072);
    step_world(w, 0, 64);
    step_world(w, 0, 131072);
    if w.city.pin.is_some() || w.city.map || time != w.tick {
        return 15;
    }
    step_world(w, 0, 131072);
    step_world(w, 0, 16);
    step_world(w, 0, 32);
    if w.city.pin != Some((1115, 4776)) {
        return 18;
    }
    witness(w, true, 1367);
    if w.mode != MODE_DRIVING
        || w.collisions + w.street.struck != 0
        || w.player.speed != 0
        || w.gates_cleared != 0
        || w.tick != 1367
        || w.city.travel != 28039
        || w.player.x != 226
        || w.player.s != 2798
        || super::island::norm((w.player.x, w.player.s as i32), (236, 2850)) > 600
    {
        return 16;
    }
    crate::metric(b"SOL LAP ticks ", w.tick as i64);
    crate::metric(b" travel cm ", w.city.travel);
    crate::metric(b" end x ", w.player.x as i64);
    crate::metric(b" z ", w.player.s);
    crate::log(b"\n");
    witness(w, false, 782);
    if w.mode != MODE_DRIVING
        || w.collisions + w.street.struck != 0
        || w.quests.completed != 1
        || w.player.speed != 0
        || w.quests.active_quest != 0
        || w.tick != 782
        || w.city.travel != 16230
        || w.player.x != 12049
        || w.player.s != 7735
    {
        return 17;
    }
    crate::metric(b"SOL VALET ticks ", w.tick as i64);
    crate::metric(b" end x ", w.player.x as i64);
    crate::metric(b" z ", w.player.s);
    crate::log(b"\n");
    0
}

// Drive the real throttle from both abutments of every bridge. Keep ordinary
// traffic and collisions, record the segment only, no warps during a crossing.
fn bridge_trials(w: &mut World) -> i32 {
    use super::island::{heading_1024, link, node, norm, BRIDGE_E0, E};
    let mut count = 0;
    for i in BRIDGE_E0..E {
        let (u, v) = link(i);
        for (from, to) in [(u, v), (v, u)] {
            let (a, b) = (node(from), node(to));
            w.start_contract(CITY);
            w.player.x = a.0;
            w.player.s = a.1 as i64;
            w.city.yaw = heading_1024(b.0 - a.0, b.1 - a.1);
            w.city.camera = w.city.yaw;
            let mut reached = false;
            for _ in 0..500 {
                super::physics::step_world(w, IN_ACCEL, 0);
                if norm((w.player.x, w.player.s as i32), b) < 460 {
                    reached = true;
                    break;
                }
            }
            if !reached || w.collisions != 0 || w.player.hull != 1000 {
                return 30 + count;
            }
            count += 1;
        }
    }
    crate::metric(b"SOL BRIDGES driven ", count as i64);
    crate::log(b" directional crossings\n");
    0
}
