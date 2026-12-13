//! Session control. Every playable drive uses the city and its four-wheel integrator.

use super::math::{approach, clamp_i32};
use super::world::{
    ramp_at_slot, road_curve, road_slope_q10, World, CONTRACTS, GATE_SPACING, LANE_X, LIVERIES,
    MAX_TRAFFIC, MODE_DRIVING, MODE_FAIL, MODE_PAUSED, MODE_TITLE, MODE_WIN, RADIO_AIRTIME,
    RADIO_GATE, RADIO_HORN, RADIO_NEAR_MISS, RAMP_SPACING, ROAD_HALF_W, SEG_LEN, VEH_ENFORCER,
    VEH_SUV,
};

pub const IN_LEFT: u32 = 1;
pub const IN_RIGHT: u32 = 2;
pub const IN_ACCEL: u32 = 4;
pub const IN_BRAKE: u32 = 8;
pub const IN_SPACE: u32 = 16;
pub const IN_ENTER: u32 = 32;
pub const IN_R: u32 = 64;
pub const IN_P: u32 = 128;
pub const IN_SHIFT: u32 = 256;
pub const IN_E: u32 = 512;

pub fn step_world(w: &mut World, held: u32, pressed: u32) {
    dispatch::<false>(w, held, pressed)
}
// This path exists solely to exercise the original isolated street/quest fixtures.
pub fn regression_step(w: &mut World, held: u32, pressed: u32) {
    dispatch::<true>(w, held, pressed)
}
fn dispatch<const REFERENCE: bool>(w: &mut World, held: u32, pressed: u32) {
    if w.contract == super::city::CITY
        && w.mode == MODE_DRIVING
        && !w.settings
        && super::city::map_input(w, held, pressed)
    {
        return;
    }
    if pressed & 16384 != 0 {
        w.settings = !w.settings;
        return;
    }
    if w.settings {
        if pressed & (IN_E | IN_P | IN_ENTER) != 0 {
            w.settings = false;
        }
        return;
    }
    let held = if w.street.mob.foot {
        held | ((held >> 13) & 12)
    } else {
        held
    };
    if w.mode != MODE_PAUSED {
        w.tick = w.tick.wrapping_add(1);
    }

    if pressed & 1024 != 0 && w.mode != MODE_FAIL {
        w.high_chase = !w.high_chase;
    }
    match w.mode {
        MODE_TITLE => step_title(w, pressed),
        MODE_PAUSED => {
            if (pressed & IN_E) != 0 {
                w.contract = w.city.tour;
                w.mode = MODE_TITLE;
                w.sky_shift = -64;
            } else if (pressed & (IN_P | IN_ENTER)) != 0 {
                w.mode = MODE_DRIVING;
            } else if (pressed & IN_R) != 0 {
                if !REFERENCE || w.contract == super::city::CITY {
                    super::city::begin(w, w.city.tour);
                } else {
                    w.start_contract(w.contract);
                }
            }
        }
        MODE_WIN | MODE_FAIL => step_finished(w, pressed),
        MODE_DRIVING => {
            if (pressed & IN_P) != 0 {
                w.mode = MODE_PAUSED;
                return;
            }
            if (pressed & IN_R) != 0 {
                if !REFERENCE || w.contract == super::city::CITY {
                    super::city::begin(w, w.city.tour);
                } else {
                    w.start_contract(w.contract);
                }
                return;
            }
            if !REFERENCE || w.contract == super::city::CITY {
                super::city::step(w, held, pressed);
            } else {
                legacy_fixture(w, held, pressed);
            }
        }
        _ => {
            w.mode = MODE_TITLE;
        }
    }
}

fn step_title(w: &mut World, pressed: u32) {
    w.title_angle = (w.title_angle + 1) & 1023;
    w.sky_shift = -64 + (crate::assets::sin(w.tick as i32) >> 9);

    if (pressed & IN_LEFT) != 0 {
        w.contract = (w.contract + CONTRACTS.len() - 1) % CONTRACTS.len();
    }
    if (pressed & IN_RIGHT) != 0 {
        w.contract = (w.contract + 1) % CONTRACTS.len();
    }
    if (pressed & IN_E) != 0 {
        w.livery = (w.livery + 1) % LIVERIES.len();
    }
    if (pressed & (IN_ENTER | IN_SPACE)) != 0 {
        super::city::begin(w, w.contract);
    }
}

fn step_finished(w: &mut World, pressed: u32) {
    w.title_angle = (w.title_angle + 2) & 1023;
    if pressed & (IN_ENTER | IN_R | IN_SPACE) != 0 {
        let next = if w.mode == MODE_WIN && pressed & IN_R == 0 {
            (w.city.tour + 1) % CONTRACTS.len()
        } else {
            w.city.tour
        };
        super::city::begin(w, next);
    } else if pressed & IN_E != 0 {
        w.contract = w.city.tour;
        w.mode = MODE_TITLE;
    }
}

fn legacy_fixture(w: &mut World, held: u32, pressed: u32) {
    let spec = *w.spec();

    // Timers
    if w.stunt_timer > 0 {
        w.stunt_timer -= 1;
    }
    if w.radio_timer > 0 {
        w.radio_timer -= 1;
    }
    if w.shake_ticks > 0 {
        w.shake_ticks -= 1;
    }
    if w.combo_timer > 0 {
        w.combo_timer -= 1;
        if w.combo_timer == 0 {
            w.combo = 1;
        }
    }
    if w.player.hit_cooldown > 0 {
        w.player.hit_cooldown -= 1;
    }
    if w.player.horn_cooldown > 0 {
        w.player.horn_cooldown -= 1;
    }
    if w.player.horn_flash > 0 {
        w.player.horn_flash -= 1;
    }

    if pressed & super::street::USE != 0 {
        super::street::change(w);
    }
    if w.street.mob.foot {
        if (pressed & IN_E) != 0 {
            super::quests::try_interact(w);
        }
        super::street::walk(w, held | pressed, pressed);
        step_traffic(w);
        super::quests::advance(w);
        if spec.gates > 0 {
            w.time_left -= 1;
            if w.time_left <= 0 {
                w.mode = MODE_FAIL;
                w.fail_reason = "TIME EXPIRED ON FOOT";
            }
        }
        return;
    }
    // Talk to nearby curbside contact (slow speed) OR Horn & High-beam taunt (E / B)
    if (pressed & IN_E) != 0 {
        if !super::quests::try_interact(w) && w.player.horn_cooldown == 0 {
            w.player.horn_cooldown = 75;
            w.player.horn_flash = 16;
            let idx = (w.rng.next_u32() as usize) % RADIO_HORN.len();
            w.say(RADIO_HORN[idx], 75);
            // Startle nearby civilian traffic ahead to clear a gap
            let ps = w.player.s;
            let px = w.player.x;
            for t in w.traffic.iter_mut() {
                if t.active && t.kind != VEH_ENFORCER && t.s > ps + 300 && t.s < ps + 5800 {
                    if (t.x - px).abs() < 340 {
                        let nudge = if t.x >= px { 260 } else { -260 };
                        t.target_x = clamp_i32(t.x + nudge, -ROAD_HALF_W + 130, ROAD_HALF_W - 130);
                        t.startle_timer = 45;
                    }
                }
            }
        }
    }

    let (speed0, vx0, vy0) = (w.player.speed, w.player.vx, w.player.vy);
    let accel_held = (held & IN_ACCEL) != 0;
    let brake_held = (held & IN_BRAKE) != 0;
    let handbrake = (held & IN_SPACE) != 0;
    let boost_held = (held & IN_SHIFT) != 0;
    let steer_dir = i32::from((held & IN_RIGHT) != 0) - i32::from((held & IN_LEFT) != 0);

    w.player.braking = brake_held;

    // Hellfire Overdrive management
    if boost_held && !brake_held && w.player.speed >= 50 {
        if w.player.boosting {
            if w.player.boost <= 0 {
                w.player.boosting = false;
            }
        } else if w.player.boost >= 220 {
            w.player.boosting = true;
        }
    } else {
        w.player.boosting = false;
    }

    // Longitudinal acceleration & drag
    let offroad = w.player.x.abs() > ROAD_HALF_W + 24;
    let max_spd = if w.player.boosting {
        320
    } else if offroad {
        195
    } else {
        260
    };

    if w.player.boosting {
        w.player.boost = (w.player.boost - 11).max(0);
        w.player.speed = approach(w.player.speed, max_spd, 10);
    } else if accel_held {
        let accel = if w.player.speed < 95 {
            9
        } else if w.player.speed < 175 {
            6
        } else {
            4
        };
        if w.player.speed > max_spd {
            w.player.speed = approach(w.player.speed, max_spd, 4);
        } else {
            w.player.speed = (w.player.speed + accel).min(max_spd);
        }
    } else if brake_held {
        w.player.speed = (w.player.speed - 11).max(0);
    } else {
        let drag = if offroad { 5 } else { 2 };
        w.player.speed = (w.player.speed - drag).max(0);
    }

    // Passive slow boost trickle when driving fast cleanly
    if !w.player.boosting && w.player.speed >= 150 && (w.tick & 3) == 0 {
        w.player.boost = (w.player.boost + 3).min(1000);
    }

    // Smoothed steering input
    let target_steer = steer_dir * 256;
    let steer_rate = if steer_dir == 0 { 42 } else { 34 };
    w.player.steer = approach(w.player.steer, target_steer, steer_rate);

    let seg = w.player.s / SEG_LEN;
    let curve = road_curve(w.contract, seg);

    // Drift state
    let grounded = w.player.y == 0;
    let wants_drift = grounded
        && w.player.speed >= 105
        && ((handbrake && w.player.steer.abs() > 40)
            || (w.player.steer.abs() >= 190 && curve.abs() >= 14 && w.player.speed >= 175));

    if wants_drift {
        w.player.drifting = true;
        w.player.drift_ticks += 1;
        let target_slip = (w.player.steer * 82) >> 8;
        w.player.drift_angle = approach(w.player.drift_angle, target_slip, 9);
        // Drift rewards Hellfire boost and slight cornering speed hold
        if !w.player.boosting {
            w.player.boost = (w.player.boost + 6).min(1000);
        }
        if handbrake && w.player.speed > 130 {
            w.player.speed -= 1;
        }
    } else {
        if w.player.drifting && w.player.drift_ticks >= 18 {
            let pts = (w.player.drift_ticks * 18).min(1600);
            w.push_stunt("APEX DRIFT", pts);
        }
        w.player.drifting = false;
        w.player.drift_ticks = 0;
        w.player.drift_angle = approach(w.player.drift_angle, 0, 10);
    }

    // Lateral velocity: responsive grip + drift carve + centrifugal road curve push
    let speed_factor = clamp_i32(w.player.speed, 0, 220);
    let steer_authority = if w.player.drifting { 46 } else { 38 };
    let desired_vx = ((w.player.steer * steer_authority) >> 8) * speed_factor / 170;
    let centrifugal = if grounded {
        -(curve * w.player.speed) / 290
    } else {
        0
    };
    let lat_accel = if grounded {
        if w.player.drifting {
            6
        } else {
            10
        }
    } else {
        2
    };
    w.player.vx = approach(w.player.vx, desired_vx + centrifugal, lat_accel);

    // Advance position
    if w.contract != super::city::CITY {
        w.player.s += i64::from(w.player.speed);
    }
    w.player.x += w.player.vx;
    w.player.wheel_spin = super::motion::phase(w.player.s - 1200);

    // Distance score drip
    if w.player.speed > 20 {
        w.score = w.score.saturating_add(w.player.speed / 28);
    }

    // Guardrail / Seawall bounce at outer limits
    let wall_limit = ROAD_HALF_W + 125;
    if w.player.x < -wall_limit {
        w.player.x = -wall_limit;
        if w.player.vx < -14 && w.player.hit_cooldown == 0 {
            w.collisions += 1;
            w.player.hit_cooldown = 20;
            w.player.hull = (w.player.hull - 45).max(1);
            w.shake_ticks = 8;
            spawn_sparks(w, w.player.s, w.player.x - 60, w.player.y + 30, 6, 0xffaa30);
        }
        w.player.vx = (w.player.vx.abs() / 2).max(8);
        w.player.speed = (w.player.speed * 92) / 100;
    } else if w.player.x > wall_limit {
        w.player.x = wall_limit;
        if w.player.vx > 14 && w.player.hit_cooldown == 0 {
            w.collisions += 1;
            w.player.hit_cooldown = 20;
            w.player.hull = (w.player.hull - 45).max(1);
            w.shake_ticks = 8;
            spawn_sparks(w, w.player.s, w.player.x + 60, w.player.y + 30, 6, 0xffaa30);
        }
        w.player.vx = -(w.player.vx.abs() / 2).max(8);
        w.player.speed = (w.player.speed * 92) / 100;
    }

    // Stunt Launch Ramps & Vertical Airtime Physics
    let slot = w.player.s / RAMP_SPACING;
    let mut on_ramp = false;
    for check_slot in [slot, slot + 1] {
        if let Some((rs, rx)) = ramp_at_slot(w.contract, check_slot) {
            let ds = w.player.s - rs;
            if ds >= -220 && ds <= 230 && (w.player.x - rx).abs() <= 215 && w.player.y <= 155 {
                let ramp_h = clamp_i32(((ds + 220) * 140 / 440) as i32, 0, 142);
                if w.player.y <= ramp_h + 18 {
                    w.player.y = ramp_h;
                    on_ramp = true;
                    if ds >= 95 && w.player.speed >= 95 && w.player.vy < 18 {
                        w.player.vy = 22 + w.player.speed / 10;
                        w.player.boost = (w.player.boost + 140).min(1000);
                        spawn_sparks(w, w.player.s - 180, w.player.x, w.player.y, 8, 0xff9020);
                    }
                }
            }
        }
    }

    if !on_ramp {
        if w.player.y > 0 || w.player.vy > 0 {
            w.player.y += w.player.vy;
            w.player.vy -= 3; // Crisp arcade gravity
            w.player.air_ticks += 1;
            if w.player.y <= 0 {
                w.player.y = 0;
                w.player.vy = 0;
                if w.player.air_ticks >= 12 {
                    let pts = w.player.air_ticks * 32;
                    w.push_stunt("AIRMAIL", pts);
                    w.shake_ticks = 6;
                    spawn_sparks(w, w.player.s - 140, w.player.x, 12, 8, 0xffcc50);
                    let r_idx = (w.rng.next_u32() as usize) % RADIO_AIRTIME.len();
                    w.say(RADIO_AIRTIME[r_idx], 95);
                }
                w.player.air_ticks = 0;
            }
        } else {
            w.player.air_ticks = 0;
        }
    }

    // Visual load response. Body pitch and bank do not tilt the grounded axles.
    let turn = (w.player.steer * w.player.speed / 15000 + w.player.drift_angle / 23).clamp(-6, 6);
    let (pitch, roll) = w.player.ride.load(
        w.player.speed - speed0,
        w.player.vx - vx0,
        turn,
        if w.player.y == 0 { -vy0 / 2 } else { 0 },
    );
    w.player.body_roll = roll;
    w.player.nose_pitch = if w.player.y > 0 || on_ramp {
        (w.player.vy + 18).clamp(-28, 68)
    } else {
        pitch
    };
    // Emit drift sparks & boost embers
    if w.player.drifting && (w.tick & 1) == 0 {
        let side = if w.player.drift_angle >= 0 { -85 } else { 85 };
        let jx = w.rng.range(-18, 18);
        let sample0 = w.rng.range(-12, 12);
        let sample1 = w.rng.range(6, 18);
        w.spawn_particle(
            0,
            w.player.s - 155,
            w.player.x + side + jx,
            12,
            -w.player.vx / 2 + sample0,
            sample1,
            w.player.speed / 3,
            14,
            0xff9828,
        );
        let sample0 = w.rng.range(-8, 8);
        let sample1 = w.rng.range(3, 8);
        w.spawn_particle(
            2,
            w.player.s - 170,
            w.player.x - side,
            18,
            sample0,
            sample1,
            w.player.speed / 4,
            18,
            0x6a5866,
        );
    }
    if w.player.boosting {
        let jx = w.rng.range(-26, 26);
        let sample0 = w.rng.range(-8, 8);
        let sample1 = w.rng.range(2, 10);
        w.spawn_particle(
            1,
            w.player.s - 255,
            w.player.x + jx,
            32 + w.player.y,
            sample0,
            sample1,
            w.player.speed / 2,
            12,
            0xffd048,
        );
    }

    // Update Traffic, HOA Enforcers, Near-Misses & Collisions
    super::street::advance(w, held | pressed);
    step_traffic(w);
    if w.mode == MODE_FAIL {
        return;
    }
    super::quests::advance(w);

    // Update Particles
    for p in w.particles.iter_mut() {
        if !p.active {
            continue;
        }
        p.s += i64::from(p.vs);
        p.x += p.vx;
        p.y = (p.y + p.vy).max(2);
        if p.kind == 0 {
            p.vy -= 2;
        }
        p.life -= 1;
        if p.life <= 0 {
            p.active = false;
        }
    }

    // Checkpoint Gates & Win Condition
    if w.player.s >= w.next_gate_s {
        w.gates_cleared += 1;
        w.next_gate_s += GATE_SPACING;
        w.score = w.score.saturating_add(1500 + w.combo * 250);
        w.time_left = (w.time_left + spec.gate_bonus).min(1500);
        w.player.boost = (w.player.boost + 260).min(1000);
        w.player.hull = (w.player.hull + 120).min(1000);

        if spec.gates > 0 && w.gates_cleared >= spec.gates {
            let bonus = w.time_left * 12;
            w.score = w.score.saturating_add(bonus);
            if w.score > w.best_scores[w.contract] {
                w.best_scores[w.contract] = w.score;
            }
            w.mode = MODE_WIN;
            w.say(
                "TRIXIE: FLAWLESS ARRIVAL. ESPRESSO STILL SCALDING. WIRE SENT.",
                240,
            );
            return;
        } else {
            w.stunt_label = "GATE CLEARED";
            w.stunt_value = 1500;
            w.stunt_timer = 50;
            let idx = (w.gates_cleared as usize) % RADIO_GATE.len();
            w.say(RADIO_GATE[idx], 85);
        }
    }

    // Countdown timer
    if spec.gates > 0 {
        w.time_left -= 1;
    }
    if w.time_left <= 0 {
        w.time_left = 0;
        if w.score > w.best_scores[w.contract] {
            w.best_scores[w.contract] = w.score;
        }
        w.mode = MODE_FAIL;
        w.fail_reason = match w.contract {
            0 => "THE YACHT SAILED AND THE ESPRESSO WENT COLD",
            1 => "JUDGE MALAKOR IMPOUNDED YOUR REAR SPOILER",
            2 => "MIDNIGHT STRUCK. YOUR 666 APR LEASE DEFAULTED",
            _ => "TIME EXPIRED ON THE BRIMSTONE RIVIERA",
        };
        return;
    }

    // Camera Dynamics & Skyline Parallax
    let target_curve = road_curve(w.contract, w.player.s / SEG_LEN + 8);
    let cam_target_x = if w.high_chase {
        w.player.x
    } else {
        (w.player.x * 91) / 100 - w.player.drift_angle + target_curve * 2
    };
    w.cam_x = if w.high_chase {
        cam_target_x
    } else {
        w.cam_x + ((cam_target_x - w.cam_x) >> 2)
    };
    let target_air_y = w.player.y / 2;
    w.cam_y_extra = w.cam_y_extra + ((target_air_y - w.cam_y_extra) >> 2);

    let slope = road_slope_q10(w.contract, w.player.s);
    let target_cam_pitch = clamp_i32(16 - slope / 22 + w.player.y / 36, 9, 25);
    w.cam_pitch = approach(w.cam_pitch, target_cam_pitch, 1);

    let target_cam_roll = 0; // level horizon across road and architecture
    w.cam_roll = approach(w.cam_roll, target_cam_roll, 2);

    let target_focal = if w.player.boosting {
        552
    } else {
        624 - (w.player.speed / 9)
    };
    w.cam_focal = approach(w.cam_focal, clamp_i32(target_focal, 548, 632), 6);

    // Parallax sky drift driven by road curvature + steering
    let d_sky = curve * w.player.speed / 1540;
    w.sky_shift = (w.sky_shift + d_sky).rem_euclid(1920);
}

fn spawn_sparks(w: &mut World, s: i64, x: i32, y: i32, count: usize, color: u32) {
    for _ in 0..count {
        let vx = w.rng.range(-26, 26);
        let vy = w.rng.range(8, 26);
        let vs = w.player.speed / 2 + w.rng.range(-25, 25);
        let sample0 = w.rng.range(10, 18);
        w.spawn_particle(0, s, x, y, vx, vy, vs, sample0, color);
    }
}

pub(super) fn step_traffic(w: &mut World) {
    let mut hit_event = super::impact::parked(w);
    let ps = w.player.s;
    let px = w.player.x;
    let py = w.player.y;
    let pspd = w.player.speed;

    // Collect snapshots for simple non-overlapping spawn checks
    let mut car_s = [0i64; MAX_TRAFFIC];
    let mut car_x = [0i32; MAX_TRAFFIC];
    for i in 0..MAX_TRAFFIC {
        car_s[i] = w.traffic[i].s;
        car_x[i] = w.traffic[i].x;
    }

    let mut near_miss_events = 0i32;

    for i in 0..MAX_TRAFFIC {
        let mut t = w.traffic[i];
        if !t.active {
            w.reviews[i] = super::demons::Review::EMPTY;
            continue;
        }

        if t.kind == VEH_ENFORCER {
            // HOA Enforcer Pursuit AI: aggressively catches up and attempts to box player in
            let rel_s = t.s - ps;
            if rel_s < -2_400 {
                // Rubber-band back into pursuit behind player
                t.s = ps - 1_750;
                t.x = clamp_i32(px + if (i & 1) == 0 { -280 } else { 280 }, -520, 520);
                t.speed = (pspd + 55).clamp(160, 290);
                t.near_missed = false;
            } else if rel_s > 7_500 {
                t.speed = approach(t.speed, (pspd - 35).max(110), 6);
            } else {
                // Close pursuit: match speed slightly faster (capped at 272 so Overdrive escapes!)
                let chase_spd = if rel_s < 450 {
                    (pspd + 18).clamp(145, 272)
                } else {
                    (pspd + 6).clamp(135, 268)
                };
                t.speed = approach(t.speed, chase_spd, 7);
                // Steer smoothly toward player's lane to block
                let desired_x = w.reviews[i].observe(i, w.tick, px, t.x);
                t.target_x = desired_x;
            }
        } else {
            // Civilian traffic: steady coastal cruise + occasional lane changes
            if t.startle_timer > 0 {
                t.startle_timer -= 1;
            } else {
                t.lane_timer -= 1;
                if t.lane_timer <= 0 {
                    t.lane_timer = 95 + (w.rng.next_u32() as i32 & 127);
                    // Only switch lanes if far enough from player to feel fair
                    if (t.s - ps).abs() > 2_200 {
                        let lane = (w.rng.next_u32() as usize) & 3;
                        t.target_x = LANE_X[lane];
                    }
                }
            }
        }

        // Smooth lateral lane tracking
        let dx_lane = t.target_x - t.x;
        let max_lat = if t.kind == VEH_ENFORCER {
            10
        } else if t.startle_timer > 0 {
            12
        } else {
            6
        };
        let step_x = clamp_i32(dx_lane, -max_lat, max_lat);
        t.x += step_x;
        t.yaw_vis = clamp_i32(step_x * 4, -48, 48);
        t.s += i64::from(t.speed);

        // Recycle civilian traffic cleanly ahead of player
        if t.kind != VEH_ENFORCER && (t.s < ps - 1_900 || t.s > ps + 24_000) {
            let lane = (w.rng.next_u32() as usize) & 3;
            let mut new_s = ps + 12_800 + i64::from(w.rng.range(0, 7_600));
            let new_x = LANE_X[lane];
            // Avoid overlapping another active vehicle
            for j in 0..MAX_TRAFFIC {
                if j != i && (car_s[j] - new_s).abs() < 1_300 && (car_x[j] - new_x).abs() < 240 {
                    new_s += 1_700;
                }
            }
            t.s = new_s;
            t.x = new_x;
            t.target_x = new_x;
            t.near_missed = false;
            t.startle_timer = 0;
            t.speed = if t.kind == VEH_SUV {
                88 + w.rng.range(0, 34)
            } else {
                108 + w.rng.range(0, 44)
            };
        }

        // Interaction with Player (only if player is below jump clearance!)
        let rel_s = t.s - ps;
        let rel_x = px - t.x;
        let hit_w = if t.kind == VEH_SUV { 202 } else { 184 };
        let hit_h = if t.kind == VEH_SUV { 145 } else { 104 };

        if !w.street.mob.foot && py < hit_h && rel_s.abs() < 425 && rel_x.abs() < hit_w {
            if w.player.hit_cooldown == 0 && hit_event.is_none() {
                let contact = super::impact::vehicle(
                    pspd,
                    t.speed,
                    w.player.vx - step_x,
                    rel_x,
                    hit_w,
                    t.kind,
                );
                let push = contact.push;
                hit_event = Some(contact);
                // Nudge traffic car away too so they separate cleanly
                t.x = clamp_i32(t.x - push * 2, -ROAD_HALF_W + 110, ROAD_HALF_W - 110);
                t.target_x = t.x;
                t.near_missed = true;
            }
        } else if !w.street.mob.foot
            && !t.near_missed
            && py < hit_h + 30
            && pspd >= 100
            && rel_s > -340
            && rel_s < 280
            && rel_x.abs() >= hit_w
            && rel_x.abs() < hit_w + 155
        {
            t.near_missed = true;
            near_miss_events += 1;
        }

        w.traffic[i] = t;
        car_s[i] = t.s;
        car_x[i] = t.x;
    }

    if near_miss_events > 0 {
        for _ in 0..near_miss_events {
            w.near_misses += 1;
            w.push_stunt("NEAR MISS", 350);
            w.player.boost = (w.player.boost + 145).min(1000);
            spawn_sparks(w, w.player.s - 80, w.player.x, 40, 5, 0xffe060);
            if w.near_misses % 3 == 1 {
                let idx = (w.near_misses as usize) % RADIO_NEAR_MISS.len();
                w.say(RADIO_NEAR_MISS[idx], 85);
            }
        }
    }

    if let Some(contact) = hit_event {
        let kind = contact.kind;
        w.collisions += 1;
        w.player.hit_cooldown = 24;
        w.combo = 1;
        w.combo_timer = 0;
        w.shake_ticks = w.shake_ticks.max(contact.shake);
        w.player.vx = contact.push;
        w.player.speed = (w.player.speed - contact.slowdown).max(0);
        let dmg = contact.cost;
        w.player.hull = (w.player.hull - dmg).max(0);
        spawn_sparks(
            w,
            w.player.s + 120,
            w.player.x,
            45,
            (contact.shake as usize).min(12),
            0xff5020,
        );
        if kind == VEH_ENFORCER {
            w.say("MALAKOR: THAT WAS A MUNICIPAL PIT MANEUVER. SIGN HERE.", 95);
        }
        if w.player.hull <= 0 {
            if w.score > w.best_scores[w.contract] {
                w.best_scores[w.contract] = w.score;
            }
            w.mode = MODE_FAIL;
            w.tick = 0;
            w.high_chase = false;
            w.cam_x = w.player.x;
            w.shake_ticks = 4;
            w.cam_roll = 0;
            w.cam_pitch = 20;
            w.cam_y_extra = 0;
            w.cam_focal = 660;
            w.fail_reason = "HYPERCAR TOTALED. HOA TOW TRUCK DISPATCHED";
        }
    }
}
