// Sol Averno street play. All coordinates live in the same moving road frame as traffic.
use super::math::hash32;
use super::world::{TrafficCar, World, MAX_TRAFFIC, VEH_ENFORCER};
pub const FIRE: u32 = 2048;
#[derive(Clone, Copy)]
pub struct Walker {
    pub s: i64,
    pub x: i32,
    pub dir: i32,
    pub pace: i32,
    pub panic: i32,
    pub down: i32,
    pub phase: i32,
    pub look: usize,
}
const BLANK: Walker = Walker {
    s: 0,
    x: 0,
    dir: 1,
    pace: 0,
    panic: 0,
    down: 0,
    phase: 0,
    look: 0,
};
#[derive(Clone, Copy)]
pub struct Ember {
    pub s: i64,
    pub x: i32,
    pub y: i32,
    pub life: i32,
}
const COLD: Ember = Ember {
    s: 0,
    x: 0,
    y: 0,
    life: 0,
};
pub struct Street {
    pub mob: Mobility,
    pub crowd: [Walker; 24],
    pub falls: [i32; 24],
    pub touching: Option<usize>,
    pub fire: [Ember; 6],
    pub timer: i32,
    pub alert: i32,
    pub notice: i32,
    pub sent: i32,
    pub hit: i32,
    pub struck: i32,
    pub wreck: i32,
}
impl Street {
    pub const fn new() -> Self {
        Self {
            mob: Mobility::new(),
            crowd: [BLANK; 24],
            falls: [0; 24],
            touching: None,
            fire: [COLD; 6],
            timer: 0,
            alert: 0,
            notice: 0,
            sent: 0,
            hit: 0,
            struck: 0,
            wreck: 0,
        }
    }
    pub fn reset(&mut self) {
        *self = Self::new();
        for i in 0..24 {
            self.crowd[i] = spawn(i, 0);
        }
    }
}
fn spawn(i: usize, cycle: i64) -> Walker {
    let block = i / 8;
    let j = i % 8;
    let id = block as i64 + cycle * 3;
    let r = hash32((id * 11 + j as i64) as u32);
    let x = match j {
        0 => -397,
        1 => 174,
        2 => 544,
        _ => {
            if j % 2 == 0 {
                -1010
            } else {
                1040
            }
        }
    };
    let dir = if j == 1 || j == 2 || j == 5 { -1 } else { 1 };
    let s = id * 7200
        + match j {
            0 => 3240,
            1 => 3530,
            2 => 3430,
            _ => 1460 + (j - 3) as i64 * 1370,
        };
    Walker {
        s,
        x,
        dir,
        pace: (r % 3) as i32 + 4,
        look: (r % 6) as usize,
        phase: (r & 1023) as i32,
        ..BLANK
    }
}
fn infraction(w: &mut World, kind: i32) {
    let a = &mut w.street;
    a.alert = 390;
    a.notice = kind;
    let i = MAX_TRAFFIC - 1;
    if !w.traffic[i].active {
        w.traffic[i] = TrafficCar {
            active: true,
            kind: VEH_ENFORCER,
            s: w.player.s - 1550,
            x: -290,
            target_x: w.player.x,
            speed: 185,
            ..TrafficCar::EMPTY
        };
    }
    w.combo = 1;
    w.combo_timer = 0;
}
fn burst(w: &mut World, x: i32, s: i64) {
    for j in 0..14 {
        let r = hash32(j * 31);
        w.spawn_particle(
            0,
            s,
            x,
            65,
            (r % 31) as i32 - 15,
            ((r >> 8) % 21) as i32 + 4,
            ((r >> 16) % 33) as i32 - 8,
            14 + (j % 8) as i32,
            if j & 1 == 1 { 0xff9740 } else { 0xffdb94 },
        );
    }
}
pub fn advance(w: &mut World, keys: u32) {
    let ps = w.player.s;
    let px = w.player.x;
    let v = w.player.speed;
    w.street.timer = (w.street.timer - 1).max(0);
    w.street.alert = (w.street.alert - 1).max(0);
    if w.street.alert == 0 {
        w.traffic[MAX_TRAFFIC - 1].active = false;
    }
    for i in 0..24 {
        let mut a = w.street.crowd[i];
        if a.s < ps - 2100 {
            let cycle = (ps + 19500 - a.s).div_euclid(21600).max(1);
            w.street.falls[i] = 0;
            a = spawn(i, a.s.div_euclid(21600) + cycle);
        }
        if a.down > 0 {
            a.down = (a.down + 1).min(90);
        } else {
            let delta = a.s - ps;
            let crossing = i % 8 < 3;
            if (delta.abs() < 3400 && (keys & (FIRE | 512) != 0))
                || (v > 75 && delta.abs() < 1350 && (px - a.x).abs() < 430)
            {
                a.panic = 48;
            }
            let speed = if a.panic > 0 {
                a.panic -= 1;
                14
            } else {
                a.pace
            };
            a.phase = (a.phase + speed * 7) & 1023;
            if crossing {
                a.x += a.dir * speed;
                if a.x.abs() > 1040 {
                    a.dir = -a.x.signum();
                    a.x = a.x.clamp(-1040, 1040);
                }
            } else {
                let ds = i as i32 * 280;
                let home = a.s.div_euclid(7200) * 7200 + 1460 + (i % 8 - 3) as i64 * 1370;
                a.s = home + ((super::math::sin14(ds + w.tick as i32 * 3) as i64 * 185) >> 14);
            }
            if !w.street.mob.foot
                && v > 5
                && w.player.y < 126
                && (px - a.x).abs() < 119
                && delta >= -215 - v as i64
                && delta < 225
            {
                // Slow contact prompts an evasive step. Scale stronger reactions
                // in the game's own units. A downed walker cannot trigger twice.
                a.dir = if a.x < px { -1 } else { 1 };
                if v < 25 {
                    a.panic = 48;
                    a.x = (a.x + 12 * a.dir).clamp(-1040, 1040);
                } else {
                    a.down = 1;
                    w.street.struck += 1;
                    let intensity = (v / 36 + 1).clamp(1, 7);
                    w.street.falls[i] = intensity;
                    w.shake_ticks = w.shake_ticks.max(intensity);
                    infraction(w, 1);
                }
            }
        }
        w.street.crowd[i] = a;
    }
    if keys & FIRE != 0 && w.street.timer == 0 {
        if let Some(b) = w.street.fire.iter_mut().find(|b| b.life == 0) {
            *b = Ember {
                s: ps + if w.street.mob.foot { 32 } else { 238 },
                x: px,
                y: 86 + w.player.y,
                life: 26,
            };
            w.street.sent += 1;
            w.street.timer = 8;
        }
    }
    for j in 0..6 {
        let mut b = w.street.fire[j];
        if b.life == 0 {
            continue;
        }
        let s0 = b.s;
        b.s += 655;
        b.life -= 1;
        let mut first = b.s + 1;
        let mut target = None;
        for (i, a) in w.street.crowd.iter().enumerate() {
            if a.down == 0 && b.y < 192 && (a.x - b.x).abs() < 52 && a.s >= s0 - 24 && a.s < first {
                target = Some(i);
                first = a.s;
            }
        }
        for (i, t) in w.traffic.iter().enumerate() {
            if t.active
                && b.y < 149
                && (t.x - b.x).abs() < 115
                && t.s > s0 - 185
                && t.s - 185 < first
            {
                target = Some(24 + i);
                first = t.s - 185;
            }
        }
        if let Some(i) = target {
            b.life = 0;
            if i < 24 {
                w.street.crowd[i].down = 1;
                w.street.hit += 1;
                infraction(w, 2);
            } else {
                let t = &mut w.traffic[i - 24];
                t.speed = 26;
                t.target_x = if t.x >= 0 { 552 } else { -552 };
                t.startle_timer = 46;
                w.street.wreck += 1;
                infraction(w, 3);
            }
            burst(w, b.x, first);
        }
        w.street.fire[j] = b;
    }
}
// Exercise misses, swept collisions, the one-hit latch, reset and the patrol response.
pub fn check(w: &mut World) -> i32 {
    w.start_contract(0);
    for a in &mut w.street.crowd {
        a.x = -900;
    }
    w.street.crowd[1].x = w.player.x;
    w.street.crowd[1].s = 3200;
    advance(w, FIRE);
    if w.street.sent != 1 || w.street.hit != 0 {
        return 1;
    }
    for _ in 0..4 {
        advance(w, 0);
    }
    if w.street.hit != 1 || !w.traffic[MAX_TRAFFIC - 1].active {
        return 2;
    }
    w.start_contract(0);
    if w.street.sent != 0 || w.traffic[MAX_TRAFFIC - 1].active {
        return 3;
    }
    w.player.s = 3525;
    w.player.speed = 275;
    w.player.y = 180;
    advance(w, 0);
    if w.street.struck != 0 {
        return 4;
    }
    w.player.y = 0;
    advance(w, 0);
    advance(w, 0);
    if w.street.struck != 1 || w.street.hit != 0 || w.street.alert <= 0 {
        return 5;
    }
    w.start_contract(0);
    w.traffic[0].s = 1930;
    w.traffic[0].x = w.player.x;
    advance(w, FIRE);
    if w.street.wreck != 1 || w.traffic[0].speed != 26 {
        return 6;
    }
    0
}
// Road-relative walk and persistent vehicle ownership for a single run.
pub const USE: u32 = 4096;
pub const EQUIP: u32 = 8192;
pub struct Mobility {
    pub foot: bool,
    pub armed: bool,
    pub swing: i32,
    pub stride: i32,
    pub moving: bool,
    pub dir: i32,
    pub running: bool,
    pub cars: [TrafficCar; 12],
    pub hull: [i32; 12],
    pub mine: [bool; 12],
    pub slot: usize,
    pub strikes: u32,
}
impl Mobility {
    pub const fn new() -> Self {
        let mut m = Self {
            foot: false,
            armed: false,
            swing: 0,
            stride: 0,
            moving: false,
            dir: 0,
            running: false,
            cars: [TrafficCar::EMPTY; 12],
            hull: [1000; 12],
            mine: [false; 12],
            slot: 0,
            strikes: 0,
        };
        m.mine[0] = true;
        m.cars[1] = TrafficCar {
            active: true,
            kind: super::world::VEH_SUV,
            s: 1200,
            x: 693,
            speed: 0,
            mat_id: 9,
            ..TrafficCar::EMPTY
        };
        m.cars[2] = TrafficCar {
            active: true,
            s: 2460,
            x: -688,
            speed: 0,
            mat_id: 3,
            ..TrafficCar::EMPTY
        };
        m
    }
    pub fn nearby(&self, x: i32, s: i64) -> Option<usize> {
        self.cars
            .iter()
            .enumerate()
            .filter(|(_, c)| c.active && (c.x - x).abs() <= 238 && (c.s - s).abs() <= 211)
            .min_by_key(|(_, c)| (c.x - x).abs() as i64 + (c.s - s).abs())
            .map(|(i, _)| i)
    }
    pub fn prompt(&self, w: &World) -> &'static str {
        if let Some(i) = self.nearby(w.player.x, w.player.s) {
            if self.mine[i] {
                if w.pad {
                    "Y   Get in"
                } else {
                    "G   Get in"
                }
            } else {
                if w.pad {
                    "Y   Steal vehicle"
                } else {
                    "G   Steal vehicle"
                }
            }
        } else if slow(w).is_some() && self.cars[3..].iter().any(|a| !a.active) {
            if w.pad {
                "Y   Steal vehicle"
            } else {
                "G   Steal vehicle"
            }
        } else {
            ""
        }
    }
}
fn slow(w: &World) -> Option<usize> {
    w.traffic.iter().position(|t| {
        t.active
            && t.kind != VEH_ENFORCER
            && t.speed <= 30
            && (t.x - w.player.x).abs() <= 210
            && (t.s - w.player.s).abs() <= 200
    })
}
pub fn exit_x(w: &World) -> Option<i32> {
    let (x, s) = (w.player.x, w.player.s);
    [170, -170, 218, -218]
        .into_iter()
        .map(|d| x + d)
        .find(|&u| {
            u.abs() < 1030
                && !w
                    .street
                    .mob
                    .cars
                    .iter()
                    .any(|a| a.active && (a.x - u).abs() < 131 && (a.s - s).abs() < 237)
        })
}
pub fn change(w: &mut World) {
    w.street.touching = None;
    let (x, s) = (w.player.x, w.player.s);
    let m = &mut w.street.mob;
    if !m.foot {
        if w.player.speed > 12 || w.player.y != 0 {
            return;
        }
        let Some(dest) = exit_x(w) else { return };
        let m = &mut w.street.mob;
        let a = &mut m.cars[m.slot];
        a.s = s;
        a.x = x;
        a.speed = 0;
        a.active = true;
        m.hull[m.slot] = w.player.hull;
        m.foot = true;
        m.armed = false;
        m.swing = 0;
        m.stride = 0;
        m.moving = false;
        m.dir = 0;
        m.running = false;
        w.player = super::world::Player::new();
        w.player.x = dest;
        w.player.s = s;
        w.cam_x = dest;
        w.cam_roll = 0;
        w.shake_ticks = 0;
        return;
    }
    let slot = if let Some(i) = m.nearby(x, s) {
        i
    } else {
        let Some(j) = slow(w) else { return };
        let m = &mut w.street.mob;
        let Some(i) = (3..12).find(|&k| !m.cars[k].active) else {
            return;
        };
        m.cars[i] = w.traffic[j];
        w.traffic[j].active = false;
        i
    };
    let m = &mut w.street.mob;
    let theft = !m.mine[slot];
    m.mine[slot] = true;
    m.slot = slot;
    m.foot = false;
    m.swing = 0;
    let a = &mut m.cars[slot];
    a.active = false;
    w.player = super::world::Player::new();
    w.player.x = a.x;
    w.player.s = a.s;
    w.player.hull = m.hull[slot];
    w.cam_x = a.x;
    w.cam_focal = 620;
    w.cam_pitch = 16;
    if theft {
        infraction(w, 4);
    }
}
pub fn walk(w: &mut World, held: u32, tap: u32) {
    let m = &mut w.street.mob;
    if tap & EQUIP != 0 {
        m.armed = !m.armed;
        m.swing = 0;
    }
    let dx = ((held >> 1) & 1) as i32 - (held & 1) as i32;
    let dz = ((held >> 2) & 1) as i32 - ((held >> 3) & 1) as i32;
    m.running = held & 256 != 0 && (dx | dz) != 0;
    let speed = match (m.running, dx * dz != 0) {
        (true, true) => 14,
        (true, false) => 20,
        (false, true) => 4,
        _ => 6,
    };
    if m.swing < 6 {
        if dx != 0 || dz != 0 {
            m.dir = match (dx, dz) {
                (0, -1) => 4,
                (_, 0) => dx * 2,
                (_, -1) => dx * 3,
                _ => dx,
            };
        }
    }
    let p = &mut w.player;
    let old = (p.x, p.s);
    let clear = |x: i32, s: i64| {
        !m.cars
            .iter()
            .any(|a| a.active && (a.x - x).abs() < 130 && (a.s - s).abs() < 236)
    };
    let x = (p.x + dx * speed).clamp(-1030, 1030);
    let s = (p.s + (dz * speed) as i64).max(0);
    if clear(x, p.s) {
        p.x = x;
    }
    if clear(p.x, s) {
        p.s = s;
    }
    let distance = ((p.x - old.0).pow(2) + ((p.s - old.1) as i32).pow(2)).isqrt();
    m.moving = distance != 0;
    m.running &= m.moving;
    m.stride = if m.moving {
        (m.stride
            + if m.running {
                distance * 16 / 3
            } else {
                distance * 8
            })
            & 1023
    } else {
        0
    };
    w.cam_x = p.x;
    w.cam_focal = 790;
    w.cam_pitch = 20;
    w.cam_y_extra = 0;
    m.swing = (m.swing - 1).max(0);
    let armed = m.armed;
    if !armed && held & FIRE != 0 && m.swing == 0 {
        m.swing = 16;
        if let Some(a) = w
            .street
            .crowd
            .iter_mut()
            .filter(|a| a.down == 0 && (a.x - p.x).abs() < 155 && (a.s - p.s).abs() < 155)
            .min_by_key(|a| (a.x - p.x).pow(2) + (a.s - p.s).pow(2) as i32)
        {
            if (a.x - p.x).pow(2) + (a.s - p.s).pow(2) as i32 <= 155 * 155 {
                m.dir = (a.x - p.x).signum() * 2;
                a.down = 1;
                m.strikes += 1;
                infraction(w, 5);
            }
        }
    }
    advance(w, if armed { held & FIRE } else { 0 });
}
pub fn foot_check(w: &mut World) -> bool {
    w.start_contract(3);
    w.player.speed = 90;
    change(w);
    if w.street.mob.foot {
        return false;
    }
    w.player.speed = 0;
    w.player.hull = 617;
    change(w);
    if !w.street.mob.foot {
        return false;
    }
    let origin = w.player.x;
    change(w);
    if w.street.mob.foot || w.player.hull != 617 || w.player.x != 165 {
        return false;
    }
    change(w);
    walk(w, 2, 0);
    if w.player.x - origin != 6 {
        return false;
    }
    walk(w, 2 | 256, 0);
    if w.player.x - origin != 26 {
        return false;
    }
    w.street.crowd[1].s = w.player.s;
    w.street.crowd[1].x = w.player.x + 80;
    walk(w, FIRE, 0);
    walk(w, FIRE, 0);
    if w.street.mob.strikes != 1 || w.street.sent != 0 || w.street.crowd[1].down == 0 {
        return false;
    }
    walk(w, FIRE, EQUIP);
    if w.street.sent != 1 {
        return false;
    }
    for _ in 0..9 {
        walk(w, 2 | 256, 0);
    }
    change(w);
    if w.street.mob.foot
        || w.street.mob.slot != 1
        || w.street.mob.cars[1].active
        || !w.street.mob.cars[0].active
        || w.street.notice != 4
    {
        return false;
    }
    change(w);
    if !w.street.mob.foot {
        return false;
    }
    w.start_contract(0);
    !w.street.mob.foot && w.street.mob.slot == 0 && !w.street.mob.cars[0].active
}
