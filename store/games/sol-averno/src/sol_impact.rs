// Arcade response in tick units. These curves describe game feel only.
use super::world::{World, ROAD_HALF_W, VEH_ENFORCER, VEH_SUV};
pub struct Contact {
    pub push: i32,
    pub slowdown: i32,
    pub cost: i32,
    pub shake: i32,
    pub kind: u8,
}
pub fn vehicle(speed: i32, other: i32, side_speed: i32, dx: i32, width: i32, kind: u8) -> Contact {
    let side = if dx > 0 || (dx == 0 && side_speed <= 0) {
        1
    } else {
        -1
    };
    let depth = (width - dx.abs()).clamp(0, width);
    let relative = (speed - other).abs();
    let lateral = (-side_speed * side).max(0);
    let severity = (relative * (width + depth) / (2 * width) + lateral * 2).min(190);
    let base = match kind {
        VEH_ENFORCER => 135,
        VEH_SUV => 120,
        _ => 95,
    };
    Contact {
        push: side * (9 + severity / 5).min(39),
        slowdown: (speed - other).max(0) * (12 + severity / 5) / 100,
        cost: (base * (12 + severity) / 155).max(2),
        shake: 2 + severity / 14,
        kind,
    }
}
// Resolve a parked car even while the shared damage cooldown is running.
// Stop at the bumper or slide along its side, leaving steering available at rest.
pub fn parked(w: &mut World) -> Option<Contact> {
    if w.street.mob.foot {
        return None;
    }
    if let Some(i) = w.street.touching {
        let c = w.street.mob.cars[i];
        if !c.active || (c.s - w.player.s).abs() > 445 || (c.x - w.player.x).abs() > 218 {
            w.street.touching = None;
        }
    }
    for i in 0..w.street.mob.cars.len() {
        let c = w.street.mob.cars[i];
        if !c.active || w.player.y >= if c.kind == VEH_SUV { 145 } else { 104 } {
            continue;
        }
        let p = &mut w.player;
        let dz = c.s - p.s;
        let dx = p.x - c.x;
        let width = if c.kind == VEH_SUV { 202 } else { 184 };
        if dz.abs() >= 425 || dx.abs() >= width {
            continue;
        }
        let result = vehicle(p.speed, 0, p.vx, dx, width, c.kind);
        let dir = if dx == 0 {
            if c.x >= 0 {
                -1
            } else {
                1
            }
        } else {
            dx.signum()
        };
        let mut edge = c.x + dir * width;
        if edge.abs() > ROAD_HALF_W + 125 {
            edge = c.x - dir * width;
        }
        let front = dz + p.speed as i64 >= 425;
        if (front && dx.abs() < width * 3 / 4) || dz > 390 {
            p.s = (c.s - 425).max(0);
            p.speed = 0;
            p.x = (p.x + p.steer / 24).clamp(-ROAD_HALF_W - 125, ROAD_HALF_W + 125);
        } else {
            p.x = edge;
            if p.vx * (edge - c.x).signum() < 0 {
                p.vx = 0;
            }
        }
        if p.hit_cooldown == 0 && w.street.touching != Some(i) {
            w.street.touching = Some(i);
            w.street.mob.hull[i] = (w.street.mob.hull[i] - result.cost / 2).max(1);
            return Some(result);
        }
    }
    None
}
// Read the real game states after each fixture, including input latches, damage,
// near misses, impulses, cooldown, failure, and restart. No render-time mocks.
pub fn tests(w: &mut World) -> i32 {
    use super::{
        physics, street,
        world::{TrafficCar, MAX_TRAFFIC, MODE_DRIVING, MODE_FAIL, VEH_COUPE},
    };
    fn fresh(w: &mut World) {
        w.start_contract(0);
        w.traffic.fill(TrafficCar::EMPTY);
        for a in &mut w.street.crowd {
            a.x = 990;
        }
    }
    fn traffic(w: &mut World, speed: i32, dx: i32, y: i32, kind: u8) {
        fresh(w);
        w.player.speed = speed;
        w.player.y = y;
        let x = w.player.x + dx;
        w.traffic[0] = TrafficCar {
            active: true,
            s: w.player.s + 130,
            x,
            target_x: x,
            speed: 90,
            kind,
            lane_timer: 40,
            ..TrafficCar::EMPTY
        };
        physics::step_traffic(w);
    }
    traffic(w, 110, 0, 0, VEH_COUPE);
    let gentle = (1000 - w.player.hull, w.shake_ticks, 110 - w.player.speed);
    if w.collisions != 1 || gentle.0 <= 0 || gentle.2 <= 0 {
        return 1;
    }
    physics::step_traffic(w);
    if w.collisions != 1 || 1000 - w.player.hull != gentle.0 {
        return 2;
    }
    traffic(w, 240, 0, 0, VEH_COUPE);
    let hard = (1000 - w.player.hull, w.shake_ticks, 240 - w.player.speed);
    if hard.0 <= gentle.0 || hard.1 <= gentle.1 || hard.2 <= gentle.2 {
        return 3;
    }
    traffic(w, 240, 172, 0, VEH_COUPE);
    let graze = 1000 - w.player.hull;
    if graze >= hard.0 || w.player.vx >= 0 || w.near_misses != 0 {
        return 4;
    }
    traffic(w, 240, -172, 0, VEH_COUPE);
    if 1000 - w.player.hull != graze || w.player.vx <= 0 {
        return 5;
    }
    traffic(w, 240, 184, 0, VEH_COUPE);
    if w.near_misses != 1 || w.collisions != 0 || w.player.hull != 1000 {
        return 6;
    }
    physics::step_traffic(w);
    if w.near_misses != 1 {
        return 7;
    }
    traffic(w, 240, 0, 104, VEH_COUPE);
    if w.collisions != 0 {
        return 8;
    }
    traffic(w, 240, 0, 104, VEH_SUV);
    let suv = 1000 - w.player.hull;
    if suv <= hard.0 {
        return 9;
    }
    traffic(w, 240, 0, 0, VEH_ENFORCER);
    if 1000 - w.player.hull <= suv {
        return 10;
    }
    fresh(w);
    w.player.speed = 205;
    w.player.hull = 1;
    let pos = w.player.x;
    w.traffic[0] = TrafficCar {
        active: true,
        s: w.player.s,
        x: pos,
        target_x: pos,
        ..TrafficCar::EMPTY
    };
    physics::step_traffic(w);
    if w.mode != MODE_FAIL || w.player.hull != 0 {
        return 11;
    }
    physics::regression_step(w, 0, physics::IN_R);
    if w.mode != MODE_DRIVING || w.player.hull != 1000 || w.collisions != 0 {
        return 12;
    }
    fresh(w);
    w.player.x = w.street.mob.cars[2].x;
    w.player.s = w.street.mob.cars[2].s - 500;
    w.player.speed = 180;
    physics::regression_step(w, 0, 0);
    if w.collisions != 1
        || w.player.speed != 0
        || w.street.mob.hull[2] >= 1000
        || w.street.mob.cars[2].s - w.player.s < 425
    {
        return 13;
    }
    let hp = w.player.hull;
    for _ in 0..32 {
        physics::regression_step(w, 4, 0);
    }
    if w.player.hull != hp || w.collisions != 1 || w.street.mob.cars[2].s - w.player.s < 425 {
        return 14;
    }
    for sign in [-1, 1] {
        fresh(w);
        // Isolate the rail from the parked SUV at spawn.
        w.street.mob.cars.fill(TrafficCar::EMPTY);
        w.player.x = sign * (ROAD_HALF_W + 124);
        w.player.speed = 180;
        w.player.vx = sign * 48;
        physics::regression_step(w, 0, 0);
        if w.collisions != 1 || w.player.vx * sign >= 0 || w.player.hull != 955 {
            return 15;
        }
    }
    // Combined corner case, between the rail and the SUV. Retain inward
    // rebound, separate to the open side and charge only one impact.
    fresh(w);
    w.player.x = ROAD_HALF_W + 124;
    w.player.speed = 180;
    w.player.vx = 48;
    physics::regression_step(w, 0, 0);
    if w.collisions != 1
        || w.player.vx >= 0
        || w.player.hull != 955
        || w.street.mob.cars[1].x - w.player.x < 202
    {
        return 24;
    }
    fn crossing(w: &mut World, v: i32, x: i32, h: i32) {
        fresh(w);
        w.player.speed = v;
        w.player.y = h;
        let a = &mut w.street.crowd[0];
        a.s = w.player.s + 110;
        a.x = w.player.x + x;
        street::advance(w, 0);
    }
    crossing(w, 0, 0, 0);
    if w.street.struck != 0 || w.street.alert != 0 {
        return 16;
    }
    crossing(w, 18, 0, 0);
    if w.street.crowd[0].panic == 0 || w.street.struck != 0 || w.street.crowd[0].down != 0 {
        return 17;
    }
    crossing(w, 215, 150, 0);
    if w.street.struck != 0 || w.street.crowd[0].panic == 0 {
        return 18;
    }
    crossing(w, 215, 0, 170);
    if w.street.struck != 0 {
        return 19;
    }
    crossing(w, 65, 0, 0);
    let mild = w.shake_ticks;
    if w.street.struck != 1 || w.street.crowd[0].down != 1 {
        return 20;
    }
    crossing(w, 215, 0, 0);
    if w.shake_ticks <= mild || w.street.notice != 1 || !w.traffic[MAX_TRAFFIC - 1].active {
        return 21;
    }
    street::advance(w, 0);
    if w.street.struck != 1 || w.street.crowd[0].down != 2 {
        return 22;
    }
    fresh(w);
    if w.street.struck != 0 || w.street.crowd[0].down != 0 || w.street.alert != 0 {
        return 23;
    }
    crate::metric(b"SOL LEGACY FIXTURE PASS gentle ", gentle.0 as i64);
    crate::metric(b" graze ", graze as i64);
    crate::metric(b" square ", hard.0 as i64);
    crate::metric(b" SUV ", suv as i64);
    crate::log(b"\n");
    0
}
