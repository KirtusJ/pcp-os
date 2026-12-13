//! Lean, contemporary lower-corner driving HUD for Sol Averno.
//!
//! Designed for logical `960x540` composition with proportional mixed-case Segoe UI
//! (`crate::art::text` / `crate::art::width`, upscaled cleanly to 1080p at presentation).
//! Keeps the entire upper ~74% and horizontal center sightline completely unobstructed.
//! Zero fixed SCORE display, zero rectangular panels, zero fake telemetry, zero floats.

use crate::art;

use super::quests::{
    contact_prompt, QUEST_AUDIT, QUEST_DRIFT, QUEST_ESPRESSO, QUEST_NONE, QUEST_STUNT, QUEST_SWAP,
};
use super::world::{
    ramp_at_slot, road_curve, World, RAMP_SPACING, ROAD_HALF_W, SEG_LEN, VEH_ENFORCER,
};

const W: i32 = 960;
const H: i32 = 540;
const RIGHT_MARGIN: i32 = W - 36;
const LEFT_MARGIN: i32 = 36;

// Route ribbon geometry (bottom-left peripheral anchor; stays strictly below y = 406 and >= x = 36).
const RIBBON_CX: i32 = LEFT_MARGIN + 34; // 70
const RIBBON_Y_BOT: i32 = 506;
const RIBBON_STEPS: i32 = 46; // 46 * 2px = 92px tall (y = 414..506)
const RIBBON_STEP_S: i64 = 400; // 4 m per step -> 184 m live forward lookahead
const RIBBON_RANGE_S: i64 = (RIBBON_STEPS as i64) * RIBBON_STEP_S;
const RIBBON_HALF_W: i32 = 9;
const RIBBON_MAX_SWAY: i32 = 24;

// Boost ignition threshold matching physics (`220 / 1000`).
const BOOST_READY_THRESHOLD: i32 = 220;

/// Renders the restrained peripheral driving interface after 3D scene & post-processing.
pub fn draw_hud(w: &World, p: &mut [u32]) {
    if p.len() < (W * H) as usize {
        return;
    }

    if w.contract == super::city::CITY {
        city_hud(w, p);
    } else if !w.street.mob.foot || w.spec().gates > 0 || w.quests.active_quest != QUEST_NONE {
        draw_nav_corner(w, p);
    }
    let m = &w.street.mob;
    let c_prompt = contact_prompt(w);
    if m.foot {
        let msg = m.prompt(w);
        if !msg.is_empty() && c_prompt.is_some() {
            let (act, name) = c_prompt.unwrap();
            let mut buf = FmtBuf::new();
            buf.push_str(act);
            buf.push_str(" - ");
            buf.push_str(name);
            soft_scrim_ellipse(p, 835, 470, 165, 58, 170);
            draw_text_right(p, 924, 454, 15, 0xffde99, msg);
            draw_text_right(p, 924, 478, 14, 0x9ceee6, buf.as_str());
        } else if !msg.is_empty() {
            soft_scrim_ellipse(p, 835, 473, 160, 54, 170);
            draw_text_right(p, 924, 465, 15, 0xffde99, msg);
        } else if let Some((act, name)) = c_prompt {
            let mut buf = FmtBuf::new();
            buf.push_str(act);
            buf.push_str(" - ");
            buf.push_str(name);
            soft_scrim_ellipse(p, 835, 473, 165, 54, 165);
            draw_text_right(p, 924, 465, 15, 0xffe092, buf.as_str());
        }
    } else {
        draw_speed_corner(w, p);
        // Slow curbside pull-up prompt for an adjacent named contact (never prompts exiting car)
        if let Some((act, name)) = c_prompt {
            let mut buf = FmtBuf::new();
            buf.push_str(act);
            buf.push_str(" - ");
            buf.push_str(name);
            soft_scrim_ellipse(p, 845, 419, 130, 22, 120);
            draw_text_right(p, RIGHT_MARGIN, 412, 13, 0xffe092, buf.as_str());
        }
        // Exiting is a learned control. Only nearby vehicles prompt on foot.
    }

    // Restrained single-line lower dialogue caption when a contact speaks (sits below all meters)
    if w.quests.speaker_timer > 0 && !w.quests.speaker_line.is_empty() {
        let line = w.quests.speaker_line;
        let tw = art::width(line, 12);
        let scrim_rx = (tw / 2 + 44).clamp(140, 440);
        soft_scrim_ellipse(p, W / 2, 523, scrim_rx, 18, 132);
        let col = if w.quests.outcome_positive {
            0xf6efe2
        } else {
            0xffa288
        };
        draw_text_clean(p, W / 2 - tw / 2, 517, 12, col, line);
    }
}

// ============================================================================
// BOTTOM-LEFT: LIVE SPATIAL ROUTE RIBBON & MISSION NAVIGATION
// ============================================================================

fn draw_nav_corner(w: &World, p: &mut [u32]) {
    // Soft feathered contrast backing (invisible seam, enforces XAG 102 legibility over wet glare)
    soft_scrim_ellipse(p, 128, 468, 152, 66, 86);

    // 1. Precompute real upcoming curve centerline from `super::world::road_curve`
    let mut cx_at = [RIBBON_CX; (RIBBON_STEPS + 1) as usize];
    // One common scale for the entire path preserves the sign of each successive turn.
    let mut rate = 0i64;
    let mut acc = 0i64;
    let mut peak = 4608;
    let mut offsets = [0i64; 47];
    for i in 1..=RIBBON_STEPS as usize {
        let seg = (w.player.s + i as i64 * RIBBON_STEP_S - RIBBON_STEP_S / 2) / SEG_LEN;
        rate += road_curve(w.contract, seg) as i64;
        acc += rate;
        offsets[i] = acc;
        peak = peak.max(acc.abs());
    }
    for i in 1..cx_at.len() {
        cx_at[i] += (offsets[i] * RIBBON_MAX_SWAY as i64 / peak) as i32;
    }
    // 2. Render slim translucent asphalt ribbon + warm-silver shoulders (fades gently at far tip)
    for i in 0..RIBBON_STEPS {
        let y_bot = RIBBON_Y_BOT - i * 2;
        let cx = cx_at[i as usize];
        // Fade smoothly over top 12 steps so the ribbon dissolves organically into the scene
        let fade = if i > RIBBON_STEPS - 12 {
            ((RIBBON_STEPS - i) * 256) / 12
        } else {
            256
        };
        let fill_alpha = (118 * fade) >> 8;
        let edge_alpha = (188 * fade) >> 8;

        for dy in 0..2 {
            let y = y_bot - dy;
            if y < 0 || y >= H {
                continue;
            }
            let x_l = cx - RIBBON_HALF_W;
            let x_r = cx + RIBBON_HALF_W;
            for x in (x_l + 1)..x_r {
                blend_px(p, x, y, 0x101118, fill_alpha);
            }
            // Crisp 1px road edges
            blend_px(p, x_l, y, 0xd8d2e2, edge_alpha);
            blend_px(p, x_r, y, 0xd8d2e2, edge_alpha);
            // Quiet dashed center hairline
            if ((w.player.s / RIBBON_STEP_S + i as i64) & 3) == 0 {
                blend_px(p, cx, y, 0x9c96aa, edge_alpha >> 1);
            }
        }
    }

    // 3. Upcoming Stunt Ramp marker on the ribbon (real `ramp_at_slot` lookahead)
    let base_slot = (w.player.s / RAMP_SPACING).max(0);
    for slot in base_slot..=(base_slot + 1) {
        if let Some((rs, rx)) = ramp_at_slot(w.contract, slot) {
            let rel_s = rs - w.player.s;
            if rel_s >= 0 && rel_s < RIBBON_RANGE_S {
                let idx = (rel_s / RIBBON_STEP_S) as usize;
                let ry = RIBBON_Y_BOT - (idx as i32) * 2;
                let lane_off = clamp_i32((rx * (RIBBON_HALF_W - 2)) / ROAD_HALF_W, -7, 7);
                let px = cx_at[idx] + lane_off;
                put_rect(p, px - 2, ry - 1, 5, 2, 0xf2a040);
            }
        }
    }

    // 4. Next Checkpoint Gate crossbar on the ribbon (exact live `w.next_gate_s`)
    let gate_rel = w.next_gate_s - w.player.s;
    if w.spec().gates > 0 && gate_rel >= 0 && gate_rel < RIBBON_RANGE_S {
        let idx = (gate_rel / RIBBON_STEP_S) as usize;
        let gy = RIBBON_Y_BOT - (idx as i32) * 2;
        let gx = cx_at[idx];
        put_rect(
            p,
            gx - RIBBON_HALF_W - 2,
            gy - 1,
            (RIBBON_HALF_W + 2) * 2 + 1,
            2,
            0xf4cf7a,
        );
    }

    // 4b. Named Riviera contacts & active Valet Dock drop-off zone on the route ribbon
    let flash = ((w.tick >> 2) & 1) == 0;
    for (ci, c) in w.quests.contacts.iter().enumerate() {
        if c.cooldown > 0 {
            continue;
        }
        let rel_s = c.s - w.player.s;
        if rel_s < 0 || rel_s >= RIBBON_RANGE_S {
            continue;
        }
        let idx = (rel_s / RIBBON_STEP_S) as usize;
        let cy = RIBBON_Y_BOT - (idx as i32) * 2;
        let side = if c.x >= 0 {
            RIBBON_HALF_W + 2
        } else {
            -(RIBBON_HALF_W + 2)
        };
        let cx = cx_at[idx] + side;
        let is_act = w.quests.active_quest != QUEST_NONE && w.quests.active_contact == ci;
        let col = if is_act { 0x76ece4 } else { 0xffe084 };
        put_px(p, cx, cy - 1, col);
        put_rect(p, cx - 1, cy, 3, 1, col);
        put_px(p, cx, cy + 1, col);
    }
    if w.quests.has_drop_zone() {
        let rel_s = w.quests.drop_s - w.player.s;
        if rel_s >= 0 && rel_s < RIBBON_RANGE_S {
            let idx = (rel_s / RIBBON_STEP_S) as usize;
            let dy = RIBBON_Y_BOT - (idx as i32) * 2;
            let dx = cx_at[idx] + RIBBON_HALF_W;
            let col = if flash { 0xfff0a8 } else { 0xf4c258 };
            put_rect(p, dx - 2, dy - 1, 5, 3, col);
        }
    }

    // 5. Real nearby Traffic & HOA Enforcers plotted on the ribbon + proximity pursuit check
    let mut enforcer_near = false;
    for t in &w.traffic {
        if !t.active {
            continue;
        }
        let rel_s = t.s - w.player.s;
        if t.kind == VEH_ENFORCER && rel_s.abs() < 9_500 {
            enforcer_near = true;
        }
        if rel_s < -1_600 || rel_s >= RIBBON_RANGE_S {
            continue;
        }
        let idx = clamp_i32((rel_s / RIBBON_STEP_S) as i32, 0, RIBBON_STEPS) as usize;
        let ty = if rel_s < 0 {
            RIBBON_Y_BOT + 4 + (-rel_s / 200) as i32
        } else {
            RIBBON_Y_BOT - (idx as i32) * 2
        };
        let lane_off = clamp_i32((t.x * (RIBBON_HALF_W - 2)) / ROAD_HALF_W, -7, 7);
        let tx = cx_at[idx] + lane_off;
        if t.kind == VEH_ENFORCER {
            let c = if flash { 0x529eff } else { 0xff4248 };
            put_rect(p, tx - 1, ty - 2, 3, 4, c);
        } else {
            put_rect(p, tx - 1, ty - 1, 2, 3, 0xc2c4d0);
        }
    }

    // 6. Player chevron at base of ribbon (exact lateral lane position `w.player.x`)
    let p_lane = clamp_i32((w.player.x * RIBBON_HALF_W) / ROAD_HALF_W, -11, 11);
    let pcx = cx_at[0] + p_lane;
    let pcy = RIBBON_Y_BOT - 2;
    put_px(p, pcx, pcy - 2, 0xffffff);
    put_rect(p, pcx - 1, pcy - 1, 3, 1, 0xffffff);
    put_rect(p, pcx - 2, pcy, 5, 1, 0xf4cf7a);

    // 7. Spare mixed-case navigation telemetry aligned on a clean left spine
    let text_x = RIBBON_CX + RIBBON_MAX_SWAY + 16; // 104
    let spec = w.spec();

    // Free Roam with an active street favor focuses the left spine on the live quest objective
    if spec.gates == 0 {
        if let Some(meta) = w.quests.active_meta() {
            let mut obj_buf = FmtBuf::new();
            let hint = match w.quests.active_quest {
                QUEST_ESPRESSO => {
                    let rem_m = (((w.quests.drop_s - w.player.s).max(0) + 99) / 100) as i32;
                    obj_buf.push_i32(rem_m);
                    obj_buf.push_str(" m");
                    "Valet Dock - no hits"
                }
                QUEST_STUNT => {
                    obj_buf.push_i32(w.quests.progress);
                    obj_buf.push_str(" / ");
                    obj_buf.push_i32(w.quests.goal);
                    "Jump or near misses"
                }
                QUEST_AUDIT => {
                    obj_buf.push_i32(w.quests.progress);
                    obj_buf.push_str(" / ");
                    obj_buf.push_i32(w.quests.goal);
                    "Foil two predictions"
                }
                QUEST_SWAP => {
                    if !w.quests.swapped {
                        obj_buf.push_str("Swap ride");
                        "Borrow another car"
                    } else {
                        let rem_m = (w.quests.goal - w.quests.progress).max(0);
                        obj_buf.push_i32(rem_m);
                        obj_buf.push_str(" m");
                        "Keep it clean"
                    }
                }
                QUEST_DRIFT => {
                    let tenths_now = (w.quests.progress * 10) / 30;
                    obj_buf.push_tenths(tenths_now);
                    obj_buf.push_str(" / 1.5 s");
                    "Hold clean drift"
                }
                _ => "",
            };
            draw_text_clean(p, text_x, 420, 22, 0xfae4a6, obj_buf.as_str());
            draw_text_clean(p, text_x, 448, 13, 0xe8e2ec, meta.quest_title);

            let q_tenths = (w.quests.timer * 10 + 15) / 30;
            let mut qt_buf = FmtBuf::new();
            qt_buf.push_tenths(q_tenths);
            qt_buf.push_str(" s");
            let qt_col = if q_tenths < 80 {
                if flash {
                    0xff5248
                } else {
                    0xffb478
                }
            } else {
                0xf0ece6
            };
            draw_text_clean(p, text_x, 467, 18, qt_col, qt_buf.as_str());

            if enforcer_near || w.street.alert > 0 {
                let dot_c = if flash { 0x529eff } else { 0xff4248 };
                put_rect(p, text_x, 496, 6, 6, dot_c);
                draw_text_clean(p, text_x + 12, 493, 12, 0xe8e4ee, "Chaos Demon");
            } else {
                draw_text_clean(p, text_x, 493, 12, 0xc2becb, hint);
            }
            return;
        }
    }

    // Primary nav line: real distance to next gate (or next Riviera contact in Free Roam)
    let mut dist_buf = FmtBuf::new();
    let mut next_contact_name: Option<&'static str> = None;
    if spec.gates == 0 {
        let mut best_ahead: Option<(i64, usize)> = None;
        for (ci, c) in w.quests.contacts.iter().enumerate() {
            if c.cooldown > 0 {
                continue;
            }
            let d = c.s - w.player.s;
            if d >= -300 && best_ahead.map_or(true, |(bd, _)| d < bd) {
                best_ahead = Some((d, ci));
            }
        }
        if let Some((d, ci)) = best_ahead {
            let dm = ((d.max(0) + 99) / 100) as i32;
            dist_buf.push_i32(dm);
            dist_buf.push_str(" m");
            next_contact_name = Some(super::quests::CONTACTS[ci].name);
        } else {
            dist_buf.push_str("Riviera");
        }
    } else {
        let dist_m = ((gate_rel.max(0) + 99) / 100) as i32;
        if dist_m >= 1000 {
            dist_buf.push_tenths(dist_m / 100);
            dist_buf.push_str(" km");
        } else {
            dist_buf.push_i32(dist_m);
            dist_buf.push_str(" m");
        }
    }
    draw_text_clean(p, text_x, 420, 22, 0xf8f5f0, dist_buf.as_str());

    // Gate progress line (or next contact whisper in Free Roam)
    let mut gate_buf = FmtBuf::new();
    if spec.gates == 0 {
        if let Some(cname) = next_contact_name {
            gate_buf.push_str(cname);
            gate_buf.push_str(" ahead");
        } else {
            gate_buf.push_str("Riviera strip");
        }
    } else {
        gate_buf.push_str("Gate ");
        gate_buf.push_i32(w.gates_cleared);
        gate_buf.push_str(" of ");
        gate_buf.push_i32(spec.gates);
    }
    draw_text_clean(p, text_x, 448, 13, 0xc2becb, gate_buf.as_str());

    // Real countdown clock (calm white normally, urgent coral-amber below 8.0 s)
    let tenths = (w.time_left * 10 + 15) / 30;
    let mut time_buf = FmtBuf::new();
    time_buf.push_tenths(tenths);
    time_buf.push_str(" s");
    let time_col = if tenths < 80 {
        if flash {
            0xff5248
        } else {
            0xffb478
        }
    } else {
        0xf0ece6
    };
    draw_text_clean(
        p,
        text_x,
        467,
        18,
        time_col,
        if spec.gates == 0 {
            "Free roam"
        } else {
            time_buf.as_str()
        },
    );

    // Contextual status line (silent when cruising cleanly with intact hull)
    if enforcer_near || w.street.alert > 0 {
        let dot_c = if flash { 0x529eff } else { 0xff4248 };
        put_rect(p, text_x, 496, 6, 6, dot_c);
        draw_text_clean(p, text_x + 12, 493, 12, 0xe8e4ee, "Chaos Demon");
    } else if w.player.hull < 850 {
        let pct = clamp_i32(w.player.hull / 10, 0, 100);
        let h_col = if pct <= 35 {
            0xff5248
        } else if pct <= 60 {
            0xf0a848
        } else {
            0xd8c89e
        };
        let bar_w = 56;
        let fill = (pct * bar_w) / 100;
        for x in text_x..(text_x + bar_w) {
            for y in 498..501 {
                blend_px(p, x, y, 0x0c0b12, 130);
            }
        }
        put_rect(p, text_x, 498, fill, 3, h_col);
        let mut h_buf = FmtBuf::new();
        h_buf.push_str("Hull ");
        h_buf.push_i32(pct);
        h_buf.push_str("%");
        draw_text_clean(p, text_x + bar_w + 8, 493, 12, h_col, h_buf.as_str());
    } else if let Some(meta) = w.quests.active_meta() {
        let mut q_buf = FmtBuf::new();
        q_buf.push_str(meta.quest_title);
        if w.quests.active_quest == QUEST_ESPRESSO {
            let rem_m = (((w.quests.drop_s - w.player.s).max(0) + 99) / 100) as i32;
            q_buf.push_str(" - ");
            q_buf.push_i32(rem_m);
            q_buf.push_str(" m");
        } else if w.quests.active_quest == QUEST_STUNT || w.quests.active_quest == QUEST_AUDIT {
            q_buf.push_str(" ");
            q_buf.push_i32(w.quests.progress);
            q_buf.push_str("/");
            q_buf.push_i32(w.quests.goal);
        }
        draw_text_clean(p, text_x, 493, 12, 0xf2cf82, q_buf.as_str());
    }
}

// ============================================================================
// Instrument cluster reads the transmission and ground speed.
fn gear_name(gear: usize) -> &'static str {
    ["R", "1", "2", "3", "4", "5", "6"][gear.min(6)]
}
fn draw_speed_corner(w: &World, p: &mut [u32]) {
    soft_scrim_ellipse(p, 845, 466, 130, 57, 108);
    let c = &w.city.car;
    let mut speed = FmtBuf::new();
    speed.push_i32((c.body.speed() * 36 + 5000) / 10000);
    draw_text_right(p, RIGHT_MARGIN - 53, 431, 46, 0xfaf7f2, speed.as_str());
    draw_text_right(p, RIGHT_MARGIN, 437, 18, 0xedcda3, gear_name(c.gear));
    draw_text_right(p, RIGHT_MARGIN, 462, 13, 0xcbd4da, "km/h");
    let mut rev = FmtBuf::new();
    rev.push_i32(c.rpm / 50 * 50);
    rev.push_str(" rpm");
    draw_text_right(
        p,
        RIGHT_MARGIN,
        490,
        12,
        if c.rpm > 6650 { 0xff865a } else { 0xcbd4da },
        rev.as_str(),
    );
    if c.lock {
        draw_text_right(p, RIGHT_MARGIN - 105, 490, 12, 0xffae6b, "Brake");
    } else if c.esc_lamp > 0 {
        draw_text_right(p, RIGHT_MARGIN - 105, 490, 12, 0xffae6b, "ESC");
    }
}

// HEADLESS DETERMINISTIC SELF-TEST
// ============================================================================

/// Deterministic check of formatting, gear mapping, and sightline bounds (returns `0` on pass).
pub fn selftest() -> i32 {
    let mut b = FmtBuf::new();
    b.push_i32(248);
    if b.as_str() != "248" {
        return 1;
    }
    let mut t = FmtBuf::new();
    t.push_tenths(246);
    t.push_str(" s");
    if t.as_str() != "24.6 s" {
        return 2;
    }
    if gear_name(1) != "1" || gear_name(6) != "6" || gear_name(0) != "R" {
        return 3;
    }
    // Verify route ribbon bounds never intrude above y = 406 or into center corridor
    let ribbon_top = RIBBON_Y_BOT - RIBBON_STEPS * 2;
    let ribbon_max_x = RIBBON_CX + RIBBON_MAX_SWAY + RIBBON_HALF_W + 2;
    if ribbon_top < 406 || ribbon_max_x >= 120 {
        return 4;
    }
    0
}

// ============================================================================
// LOW-LEVEL GRAPHICS & NO_STD FORMATTING HELPERS
// ============================================================================

fn draw_text_clean(p: &mut [u32], x: i32, y: i32, height: i32, color: u32, s: &str) {
    let off = if height >= 32 { 2 } else { 1 };
    art::text(p, x + off, y + off, height, 0x08070d, s);
    art::text(p, x, y, height, color, s);
}

fn draw_text_right(p: &mut [u32], right_x: i32, y: i32, height: i32, color: u32, s: &str) {
    let tw = art::width(s, height);
    draw_text_clean(p, right_x - tw, y, height, color, s);
}

/// Feathered elliptical darkening — boosts HUD legibility without any hard box silhouette.
fn soft_scrim_ellipse(p: &mut [u32], cx: i32, cy: i32, rx: i32, ry: i32, max_dark256: i32) {
    let x0 = (cx - rx).max(0);
    let x1 = (cx + rx).min(W - 1);
    let y0 = (cy - ry).max(0);
    let y1 = (cy + ry).min(H - 1);
    let rx2 = (rx * rx).max(1);
    let ry2 = (ry * ry).max(1);

    for y in y0..=y1 {
        let dy = y - cy;
        let dy_term = (dy * dy * 256) / ry2;
        if dy_term >= 256 {
            continue;
        }
        let row = (y * W) as usize;
        for x in x0..=x1 {
            let dx = x - cx;
            let dist = (dx * dx * 256) / rx2 + dy_term;
            if dist >= 256 {
                continue;
            }
            // Smooth quadratic falloff (`(1 - r^2)^2`) leaves zero visible edge
            let t = 256 - dist;
            let falloff = (t * t) >> 8;
            let keep = (256 - ((falloff * max_dark256) >> 8)) as u32;
            let k = row + x as usize;
            let c = p[k];
            let r = (((c >> 16) & 255) * keep) >> 8;
            let g = (((c >> 8) & 255) * keep) >> 8;
            let b = ((c & 255) * keep) >> 8;
            p[k] = (r << 16) | (g << 8) | b;
        }
    }
}

#[inline]
fn put_px(p: &mut [u32], x: i32, y: i32, color: u32) {
    if x >= 0 && x < W && y >= 0 && y < H {
        p[(y * W + x) as usize] = color;
    }
}

fn put_rect(p: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(W);
    let y1 = (y + h).min(H);
    for yy in y0..y1 {
        let row = (yy * W) as usize;
        for xx in x0..x1 {
            p[row + xx as usize] = color;
        }
    }
}

#[inline]
fn blend_px(p: &mut [u32], x: i32, y: i32, color: u32, alpha256: i32) {
    if x < 0 || x >= W || y < 0 || y >= H || alpha256 <= 0 {
        return;
    }
    let a = clamp_i32(alpha256, 0, 256) as u32;
    let inv = 256 - a;
    let k = (y * W + x) as usize;
    let dst = p[k];
    let r = (((dst >> 16) & 255) * inv + ((color >> 16) & 255) * a) >> 8;
    let g = (((dst >> 8) & 255) * inv + ((color >> 8) & 255) * a) >> 8;
    let b = ((dst & 255) * inv + (color & 255) * a) >> 8;
    p[k] = (r << 16) | (g << 8) | b;
}

#[inline]
fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

struct FmtBuf {
    buf: [u8; 48],
    len: usize,
}

impl FmtBuf {
    const fn new() -> Self {
        Self {
            buf: [0; 48],
            len: 0,
        }
    }

    fn push_str(&mut self, s: &str) {
        for &b in s.as_bytes() {
            if self.len < self.buf.len() {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
    }

    fn push_u32(&mut self, mut n: u32) {
        let mut tmp = [0u8; 10];
        let mut i = 10;
        loop {
            i -= 1;
            tmp[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        for &b in &tmp[i..] {
            if self.len < self.buf.len() {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
    }

    fn push_i32(&mut self, n: i32) {
        if n < 0 {
            self.push_str("-");
            self.push_u32(n.unsigned_abs());
        } else {
            self.push_u32(n as u32);
        }
    }

    fn push_tenths(&mut self, tenths: i32) {
        let v = tenths.max(0) as u32;
        self.push_u32(v / 10);
        self.push_str(".");
        self.push_u32(v % 10);
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

include!("sol_map.rs");
