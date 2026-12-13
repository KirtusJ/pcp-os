//! Modern 960x540 software renderer for Sol Averno.
//! Combines host sky panorama, depth-writing rain-slicked coastal highway with eclipse specular
//! reflections, Heliograph 3D vehicles & baroque landmarks, particles, Title showcase, and HUD.

use crate::art;
use crate::raster::{Cached, Counts, Instance, Target, NEAR};

use super::math::{
    add_color, clamp_i32, cos14, lerp_color, lerp_i32, mat3_camera, mat3_mul, mat3_object,
    mat3_pitch, mat3_vec, mat3_yaw, rgb, scale_color, sin14, Mat3, StrBuf,
};
use super::meshes::{
    ensure_cooked, get_mesh, mat_obsidian_gold, mat_palm, mat_plasma, MESH_ARCH_BODY,
    MESH_ARCH_GLOW, MESH_ARCH_GOLD, MESH_COP_BAR_L, MESH_COP_BAR_R, MESH_COP_BODY, MESH_COP_TRIM,
    MESH_COUPE_BODY, MESH_COUPE_GLASS, MESH_COUPE_LIGHTS_F, MESH_COUPE_LIGHTS_R,
    MESH_EXHAUST_PLUME, MESH_GATE_BODY, MESH_GATE_GLOW, MESH_HERO_BODY, MESH_HERO_EXHAUST,
    MESH_HERO_GLASS, MESH_HERO_HEADLIGHTS, MESH_HERO_TAILLIGHTS, MESH_HERO_TRIM, MESH_HERO_WING,
    MESH_PALM_FRONDS, MESH_PALM_TRUNK, MESH_PYLON_BODY, MESH_PYLON_GLOW, MESH_RAMP_BODY,
    MESH_RAMP_GLOW, MESH_SUV_BODY, MESH_SUV_GLASS, MESH_SUV_LIGHTS_F, MESH_SUV_LIGHTS_R,
    MESH_WHEEL_RIM, MESH_WHEEL_TIRE,
};
use super::world::{
    ramp_at_slot, road_curve, road_height, World, CONTRACTS, CURB_W, LIVERIES, MODE_DRIVING,
    MODE_FAIL, MODE_PAUSED, MODE_TITLE, MODE_WIN, RAMP_SPACING, ROAD_HALF_W, SEG_LEN, VEH_ENFORCER,
    VEH_SUV,
};

pub const W: i32 = 960;
pub const H: i32 = 540;
const CAM_BACK: i32 = 785;
const CAM_HEIGHT: i32 = 228;
const NUM_SLICES: usize = 108;

static mut CACHE: [Cached; super::meshes::MAX_MESH_VERTS] = [Cached::ZERO; super::meshes::MAX_MESH_VERTS];

#[derive(Clone, Copy)]
struct RoadSlice {
    s: i64,
    dz: i32,
    world_cx: i32, // road centerline X in world space relative to straight-ahead at camera
    world_cy: i32, // road elevation Y in world space
    yaw_tan: i32,  // road heading angle relative to camera forward
    sx: i32,       // projected screen X of road centerline
    sy: i32,       // projected screen Y of road surface
    half_w: i32,   // projected screen half-width of road in pixels
    depth: i32,    // reciprocal depth `(1 << 26) / cz`
    cz: i32,       // camera-space Z
}

impl RoadSlice {
    const ZERO: Self = Self {
        s: 0,
        dz: 0,
        world_cx: 0,
        world_cy: 0,
        yaw_tan: 0,
        sx: W / 2,
        sy: H,
        half_w: 1,
        depth: 0,
        cz: NEAR,
    };
}

static mut SLICES: [RoadSlice; NUM_SLICES] = [RoadSlice::ZERO; NUM_SLICES];

pub fn render_frame(w: &World, p: &mut [u32], depth: &mut [i32], sound: &mut super::motor::Motor) {
    if p.len() < (W * H) as usize || depth.len() < (W * H) as usize {
        return;
    }
    if w.settings {
        p.fill(0x10151c);
        for (j, line) in p.chunks_mut(960).enumerate() {
            line.fill(lerp_color(0x19222e, 0x090c12, j as i32 * 256 / 540));
        }
        draw_text_shadow(p, 52, 35, 12, 0xffbe86, "SETTINGS     /     SOL AVERNO");
        draw_text_shadow(p, 52, 67, 30, 0xfaf5ee, "Controls");
        let (kb, pad) = if w.pad {
            (0xb9c4ce, 0xffcb98)
        } else {
            (0xffcb98, 0xb9c4ce)
        };
        draw_text_shadow(p, 397, 87, 12, kb, "Keyboard");
        draw_text_shadow(p, 675, 87, 12, pad, "Controller");
        for (i, (act, key, button)) in [
            ("Mode / change paint", "A or D  /  E", "Left stick  /  B"),
            ("Start / confirm", "Enter", "A"),
            ("Steer / walk", "W A S D  or  arrows", "Left stick"),
            ("Drive / brake, press again for R", "W  /  S", "RT  /  LT"),
            ("Rear handbrake", "Space", "LB"),
            ("Run on foot", "Shift", "RB"),
            ("Exit at low speed / enter", "G", "Y"),
            ("Punch / cast Hellfire", "F", "X"),
            ("Equip / holster on foot", "Q", "D-pad up"),
            ("Talk to contacts / horn / showroom", "E", "B"),
            ("City map", "M", "Right stick click"),
            ("Chase height", "C", "Left stick click"),
            ("Pause / resume", "P", "Menu"),
            ("Restart", "R", "D-pad down"),
            #[cfg(windows)]
            ("Fullscreen", "F11", "Keyboard only"),
            (
                if cfg!(windows) {
                    "Quit to desktop"
                } else {
                    "Exit to PCP-OS"
                },
                "Esc",
                "Keyboard only",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 130 + i as i32 * if cfg!(windows) { 22 } else { 23 };
            fill_rect(p, 52, y - 7, 856, 1, 0x2a323c);
            for (x, label, col) in [(52, act, 0xf1f2f4), (397, key, kb), (675, button, pad)] {
                draw_text_shadow(p, x, y, 12, col, label);
            }
        }
        draw_text_shadow(
            p,
            52,
            498,
            13,
            0xffcf9e,
            if w.pad { "View     Back" } else { "H     Back" },
        );
        return;
    }
    if w.mode == MODE_DRIVING && w.contract == super::city::CITY && w.city.map {
        super::hud::atlas(w, p);
        return;
    }
    ensure_cooked();
    art::illuminate(LIVERIES[w.livery].body_mat, w.sky_shift, w.player.s);
    depth[..(W * H) as usize].fill(0);

    if w.mode == MODE_TITLE {
        render_title(w, p, depth, sound);
        return;
    }

    if w.contract == super::city::CITY {
        city_scene(w, p, depth, sound);
    } else {
        render_driving_scene(w, p, depth, sound);
    }

    match w.mode {
        MODE_DRIVING => super::hud::draw_hud(w, p),
        MODE_PAUSED => {
            draw_pause_overlay(w, p);
        }
        MODE_WIN | MODE_FAIL => {
            draw_finish_overlay(w, p);
        }
        _ => {}
    }
}

/// Computes the exact horizon pixel row matching `mat3_camera(cam_pitch, 0)` and `focal`.
#[inline]
fn compute_horizon(focal: i32, cam_pitch: i32) -> i32 {
    let sp = sin14(cam_pitch);
    let cp = cos14(cam_pitch).max(1);
    let y = H / 2 - (i64::from(focal) * i64::from(sp) / i64::from(cp)) as i32;
    clamp_i32(y, 150, 268)
}

#[inline]
fn eclipse_screen_x(sky_shift: i32) -> i32 {
    // Contract: shift 0 has burning eclipse at x = 635, wrapping every 1920 px.
    let raw = (635 - sky_shift).rem_euclid(1920);
    if raw > 1440 {
        raw - 1920
    } else {
        raw
    }
}

// ============================================================================
// TITLE SHOWCASE (LIVE 3D HERO CAR ON WET COASTAL OVERLOOK)
// ============================================================================

fn render_title(w: &World, p: &mut [u32], depth: &mut [i32], sound: &mut super::motor::Motor) {
    let horizon = 226;
    art::sky(p, w.sky_shift, horizon);

    let livery = &LIVERIES[w.livery % LIVERIES.len()];
    let ex = eclipse_screen_x(w.sky_shift);

    // Rain-slicked dark basalt coastal terrace overlooking the skyline
    for y in horizon..H {
        let dy = y - horizon;
        let t_far = clamp_i32((256 * 26) / (dy + 26), 0, 256);
        let row = (y * W) as usize;
        // Architectural terrace perspective pattern (depth stays 0 so hero car self-occludes cleanly above terrace)

        let base_r = lerp_i32(18, 46, t_far);
        let base_g = lerp_i32(17, 24, t_far);
        let base_b = lerp_i32(24, 38, t_far);
        let seam = 0;

        for x in 0..W {
            // Wet eclipse reflection column shimmering across the terrace
            let dx_e = (x - ex).abs();
            let refl = clamp_i32(190 - (dx_e * 210) / (dy + 85), 0, 190);
            let shimmer = (art::wet(x, y) - 125) / 6;
            let wet = (refl * (180 + shimmer * 4)) >> 10;

            let r = base_r + seam + ((wet * 135) >> 7);
            let g = base_g + seam + ((wet * 58) >> 7);
            let b = base_b + seam + ((wet * 32) >> 7);

            let shine = (art::wet(x, y) - 120) / 9;
            let fade = (210 - x / 3).clamp(0, 158);
            let col = rgb(r + shine, g + shine, b + shine);
            let refy = (horizon - 1 - dy * 2 / 3 + shine * 2).clamp(0, horizon - 1);
            let mut refcol = p[(refy * W + x) as usize];
            if dy > 10 {
                refcol = scale_color(refcol, (170 - dy / 2).max(40));
            }
            p[row + x as usize] = lerp_color(
                lerp_color(col, refcol, (95 + shine * 2 - dy / 4).max(3)),
                0x080b14,
                fade,
            );
        }
    }

    // Soft grounding contact shadow + vibrant livery underglow aligned to car ground plane (sx=621, sy=365)
    let car_sx = 666;
    let car_sy = 383;
    draw_ground_shadow_and_glow(p, car_sx, car_sy, 220, 42, livery.underglow, 38);

    // Showcase car rendered with actual Heliograph Target::draw (heroic 3/4 view!)
    let cache = unsafe { &mut *(&raw mut CACHE) };
    let mut counts = Counts::default();
    let mut target = crate::raster::geometry(620);

    let car_pos = [272, -147, 898];
    let yaw = 374 + (sin14((w.tick as i32) / 2) >> 9);
    let tilt = -22; // slight downward hero angle
    let scale = 1170;
    let inst = Instance {
        pos: car_pos,
        yaw,
        tilt,
        scale,
    };

    let body_mat = art::coat(false);
    let accent_mat = art::material(livery.accent_mat);
    let glass_mat = art::coat(true);
    let carbon_mat = art::material(0);
    let head_mat = art::material(6);
    let tail_mat = art::material(5);
    let exh_mat = art::material(0);
    let tire_mat = art::material(4);

    target.draw(
        &get_mesh(MESH_HERO_BODY),
        inst,
        &body_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_GLASS),
        inst,
        &glass_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_TRIM),
        inst,
        &carbon_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_WING),
        inst,
        &carbon_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_HEADLIGHTS),
        inst,
        &head_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_TAILLIGHTS),
        inst,
        &tail_mat,
        cache,
        &mut counts,
    );
    target.draw(
        &get_mesh(MESH_HERO_EXHAUST),
        inst,
        &exh_mat,
        cache,
        &mut counts,
    );

    // 4 Sculpted Wheels transformed cleanly into the showcase car's local frame
    let showcase_basis = mat3_mul(mat3_pitch(tilt), mat3_yaw(yaw));
    let wheel_spin = 0;
    let wheel_offsets = [
        ([-94, 36, 134], 24),
        ([94, 36, 134], 24),
        ([-96, 37, -132], 0),
        ([96, 37, -132], 0),
    ];
    for &(off, steer_y) in &wheel_offsets {
        let w_off = mat3_vec(showcase_basis, off);
        let wp = [
            car_pos[0] + ((i64::from(w_off[0]) * i64::from(scale)) >> 10) as i32,
            car_pos[1] + ((i64::from(w_off[1]) * i64::from(scale)) >> 10) as i32,
            car_pos[2] + ((i64::from(w_off[2]) * i64::from(scale)) >> 10) as i32,
        ];
        let w_basis = mat3_mul(
            showcase_basis,
            mat3_mul(mat3_yaw(steer_y), mat3_pitch(wheel_spin)),
        );
        target.draw_posed(
            &get_mesh(MESH_WHEEL_TIRE),
            wp,
            w_basis,
            scale,
            &tire_mat,
            0,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_WHEEL_RIM),
            wp,
            w_basis,
            scale,
            &accent_mat,
            0,
            0,
            cache,
            &mut counts,
        );
    }

    draw_ground_shadow_and_glow(p, 422, 403, 42, 10, 0x321710, 12);
    pilot(
        &mut target,
        cache,
        &mut counts,
        &super::street::Mobility::new(),
        [-57, -132, 615],
        mat3_yaw(460),
        super::math::mat3_identity(),
        0,
    );
    crate::raster::resolve(target, p, depth);
    sound.pump();
    for &(off, _) in &wheel_offsets {
        let r = mat3_vec(showcase_basis, [off[0], 0, off[2]]);
        let z = car_pos[2] + (r[2] * scale >> 10);
        let cx = 480 + (car_pos[0] + (r[0] * scale >> 10)) * 620 / z;
        let cy = 270 - (car_pos[1] + (r[1] * scale >> 10)) * 620 / z;
        for y in cy - 8..=cy + 8 {
            for x in cx - 42..=cx + 42 {
                if !(0..960).contains(&x) || !(0..540).contains(&y) {
                    continue;
                }
                let k = (y * 960 + x) as usize;
                let weight = ((x - cx) * (x - cx) / 10 + (y - cy) * (y - cy) * 3).min(185);
                if depth[k] == 0 {
                    p[k] = scale_color(p[k], 71 + weight);
                }
            }
        }
    }
    // Reflect the visible car below its projected ground plane, with a roughness mask.
    for x in 385..958i32 {
        let mut y = 485;
        while y > 270 && depth[(y * W + x) as usize] == 0 {
            y -= 1;
        }
        if y <= 270 {
            continue;
        }
        let ground = y.max(350);
        for dy in 1..(H - ground).min(138) {
            let k = ((ground + dy) * W + x) as usize;
            let jitter = (art::wet(x, dy) - 125) / 21;
            let src = ((ground - dy + jitter) * W + x) as usize;
            if depth[src] != 0 && depth[k] == 0 {
                p[k] = lerp_color(p[k], p[src], (76 + jitter * 3 - dy / 2).max(0));
            }
        }
    }
    let mut cfg = super::cinema::CinemaConfig::showroom(ex, horizon, 0);
    cfg.grade_strength = 125;
    super::cinema::finish_scene(p, depth, &cfg);
    for y in 0..226 {
        for x in 0..520 {
            let i = (y * 960 + x) as usize;
            p[i] = lerp_color(p[i], 0x080c14, ((520 - x) * 220 / 420).min(220));
        }
    }
    // Editorial Contemporary Typography (clean margins, zero busy rectangular boxes!)
    let left_x = 42;
    draw_text_shadow(p, left_x, 36, 40, 0xf8f1e8, "Sol Averno");
    fill_rect(p, left_x, 90, 246, 1, 0xe83828);
    fill_rect(p, left_x + 246, 90, 45, 1, 0xe6be72);
    draw_text_shadow(
        p,
        left_x,
        105,
        12,
        0xe8c47a,
        "INFERNO V12-X    /    COASTAL DIVISION",
    );

    // Selected Contract Block (clean left-aligned editorial typography)
    let spec = &CONTRACTS[w.contract % CONTRACTS.len()];
    let mut num = StrBuf::new();
    if w.contract == super::city::CITY {
        num.push_str("FREE ROAM  /  ");
    } else if w.contract == 3 {
        num.push_str("COAST  /  ");
    } else {
        num.push_str("TIME TRIAL  ");
        num.push_u32((w.contract + 1) as u32);
        num.push_str(" OF 3  /  ");
    }
    num.push_str(spec.district);
    draw_text_shadow(p, left_x, 260, 10, 0xd8a868, num.as_str());
    draw_text_shadow(p, left_x, 286, 21, 0xffffff, spec.title);
    let cut = spec.tagline[..35].rfind(' ').unwrap_or(34);
    draw_text_shadow(p, left_x, 322, 11, 0xc8c0ce, &spec.tagline[..cut]);
    draw_text_shadow(p, left_x, 340, 11, 0xc8c0ce, &spec.tagline[cut + 1..]);

    if w.best_scores[w.contract] > 0 {
        let mut best = StrBuf::new();
        best.push_str("BEST  ");
        best.push_i32(w.best_scores[w.contract] / 30);
        best.push_str(" s");
        draw_text_shadow(p, left_x, 363, 13, 0xf0c878, best.as_str());
    }

    // Livery selector line
    let mut liv = StrBuf::new();
    liv.push_str("LIVERY  ");
    liv.push_str(livery.name);
    draw_text_shadow(p, left_x, 388, 11, 0xded6e4, liv.as_str());
    fill_rect(p, left_x, 412, 56, 2, livery.underglow);

    // Primary Call to Action (pulsing warm gold)
    let pulse = 205 + ((sin14((w.tick as i32) * 18) * 50) >> 14);
    let cta_col = scale_color(0xffe098, pulse);
    draw_text_shadow(
        p,
        left_x,
        442,
        16,
        cta_col,
        if w.pad {
            "A     Start drive"
        } else {
            "Enter     Start drive"
        },
    );

    // Clean bottom control strip
    draw_text_shadow(
        p,
        left_x,
        496,
        10,
        0xb4acc0,
        if w.pad {
            "Left stick    Mode        B    Paint        View    Settings"
        } else {
            "A / D    Mode        E    Paint        H    Settings"
        },
    );
}

// ============================================================================
// MAIN 3D DRIVING SCENE
// ============================================================================

fn render_driving_scene(
    w: &World,
    p: &mut [u32],
    depth: &mut [i32],
    sound: &mut super::motor::Motor,
) {
    let spec = w.spec();
    let livery = &LIVERIES[w.livery % LIVERIES.len()];

    // Subtle impact screen shake offset
    let (shake_x, shake_y) = if w.shake_ticks > 0 {
        let mag = w.shake_ticks.min(10);
        let sx = if (w.tick & 1) == 0 { mag } else { -mag };
        let sy = if (w.tick & 2) == 0 {
            mag / 2
        } else {
            -(mag / 2)
        };
        (sx, sy)
    } else {
        (0, 0)
    };

    let focal = w.cam_focal;
    let cam_pitch = if w.high_chase {
        w.cam_pitch + 21
    } else {
        w.cam_pitch
    };
    let cam_roll = w.cam_roll;
    let horizon = clamp_i32(compute_horizon(focal, cam_pitch) + shake_y, 140, 268);

    // 1. Host modern dusk coastal skyline panorama
    art::sky(p, (w.sky_shift + shake_x).rem_euclid(1920), horizon);

    // 2. Build curved & elevated road slice table from camera forward
    let cam_back = CAM_BACK;
    let cam_s = w.player.s - i64::from(cam_back);
    let cam_x = w.cam_x + shake_x * 6;
    let base_road_y = road_height(w.contract, w.player.s);
    let cam_y = base_road_y
        + if w.high_chase {
            CAM_HEIGHT + w.cam_y_extra + 105
        } else {
            CAM_HEIGHT + w.cam_y_extra
        }
        + shake_y * 2;
    let cam_mat = mat3_camera(cam_pitch, cam_roll);

    let slices = unsafe { &mut *(&raw mut SLICES) };
    let mut world_cx = 0i64;
    let mut dx_rate = 0i64;
    let mut prev_dz = 0i32;

    for i in 0..NUM_SLICES {
        // Progressive spacing: fine near car (90 units), extending out to ~18,200 units
        let dz = 196 + (i as i32) * 86 + ((i as i32) * (i as i32) * 4) / 5;
        let step_dz = (dz - prev_dz).max(1);
        prev_dz = dz;

        let s = cam_s + i64::from(dz);
        let seg = s / SEG_LEN;
        let curve = road_curve(w.contract, seg);
        dx_rate += i64::from(curve) * i64::from(step_dz);
        world_cx += (dx_rate * i64::from(step_dz)) >> 19;

        let rcx = world_cx as i32;
        let rcy = road_height(w.contract, s);
        let rel = [rcx - cam_x, rcy - cam_y, dz];
        let cv = mat3_vec(cam_mat, rel);
        let cz = cv[2].max(NEAR);
        let sx = W / 2 + ((i64::from(cv[0]) * i64::from(focal)) / i64::from(cz)) as i32;
        let sy = H / 2 - ((i64::from(cv[1]) * i64::from(focal)) / i64::from(cz)) as i32;
        let half_w = ((i64::from(ROAD_HALF_W) * i64::from(focal)) / i64::from(cz)) as i32;

        // Tangent heading angle of road at this slice
        let yaw_tan = clamp_i32((dx_rate >> 12) as i32, -180, 180);

        slices[i] = RoadSlice {
            s,
            dz,
            world_cx: rcx,
            world_cy: rcy,
            yaw_tan,
            sx,
            sy,
            half_w: half_w.max(2),
            depth: (1 << 26) / cz,
            cz,
        };
    }

    // 3. Render Rain-Slicked Wet Coastal Highway, Ocean Bay, Promenade & Depth Buffer
    crate::mark(1);
    render_wet_highway(w, p, depth, slices, horizon);

    // Parcels persist as camera passes them. Keep coastal viewpoints open between blocks.
    let first = cam_s.div_euclid(2850);
    for j in 0..=6i64 {
        let block = first + j;
        for side in [-1i32, 1] {
            let id = (block + (w.contract as i64) * 93) * 2 + side as i64;
            let r = super::math::hash32(id as u32) & 65535;
            let coast = side < 0;
            let far = if coast {
                block.rem_euclid(6) < 4
            } else {
                block.rem_euclid(8) == 4
            };
            let pos = block * 2850 + if coast { 715 } else { 0 };
            let dz = (pos - cam_s) as i32;
            let length = 1750 + (r % 740) as i32;
            let end = dz + length;
            if end < 350 || dz > 16600 {
                continue;
            }
            let z0 = dz.max(175);
            let z1 = end;
            let Some((cx0, cy, _, _, _)) = sample_road_at_dz(slices, z0) else {
                continue;
            };
            let Some((cx1, _, _, _, _)) = sample_road_at_dz(slices, z1) else {
                continue;
            };
            let offset = if far {
                5900 + (r % 3100) as i32
            } else {
                1260 + (r % 840) as i32
            };
            let x0 = cx0 - cam_x + side * offset;
            let x1 = cx1 - cam_x + side * offset;
            let height = if far {
                2400 + (r % 6400) as i32
            } else {
                1100 + (r % 3850) as i32
            };
            let style = (r >> 7) as usize;
            let base = (cam_y - cy).max(160) + if far { 125 } else { 100 };
            let outer = x0 + side * (1540 + (r % 1140) as i32);
            if dz >= 175 {
                art::facade(
                    p, depth, focal, horizon, x0, z0, outer, z0, base, height, style, 0,
                );
            }
            art::facade(
                p,
                depth,
                focal,
                horizon,
                x0,
                z0,
                x1,
                z1,
                base,
                height,
                style + 3,
                ((z0 - dz) * 256 / length).min(255),
            );
            if dz >= 175 && height > 2900 {
                art::facade(
                    p,
                    depth,
                    focal,
                    horizon,
                    x0 + side * 145,
                    z0 + 145,
                    outer - side * 145,
                    z0 + 145,
                    base - height,
                    height / 4,
                    style + 1,
                    0,
                );
                art::facade(
                    p,
                    depth,
                    focal,
                    horizon,
                    x0 + side * 145,
                    z0 + 145,
                    x1 + side * 145,
                    z1 - 145,
                    base - height,
                    height / 4,
                    style + 4,
                    0,
                );
            }
        }
    }
    let mut refcfg = super::cinema::WetReflectConfig::default_for(horizon, i32::MAX, 0);
    refcfg.strength = 60;
    super::cinema::wet_road_reflections(p, depth, &refcfg);
    let m = &w.street.mob;
    let mut parked = m.cars;
    if !m.foot && m.slot != 0 {
        let c = &mut parked[m.slot];
        c.active = true;
        c.x = w.player.x;
        c.s = w.player.s;
        c.yaw_vis = w.player.drift_angle;
    }
    // 4. Grounding Contact Shadows & Underglow directly onto the wet highway
    if m.cars[0].active && (320..12000).contains(&(m.cars[0].s - cam_s)) {
        let dz = (m.cars[0].s - cam_s) as i32;
        if let Some((rx, ry, _, _, _)) = sample_road_at_dz(slices, dz) {
            let v = mat3_vec(cam_mat, [rx + m.cars[0].x - cam_x, ry - cam_y, dz]);
            let z = v[2].max(220);
            draw_ground_shadow_and_glow(
                p,
                480 + v[0] * focal / z,
                270 - v[1] * focal / z,
                137 * focal / z,
                43 * focal / z,
                0x180a0a,
                20,
            );
        }
    }
    // Hero car contact shadow (stays on road below even during stunt airtime!)
    if !w.street.mob.foot {
        if let Some((hc_x, hc_y, _yaw, _slope, h_cz)) = sample_road_at_dz(slices, CAM_BACK) {
            let rel_g = [hc_x + w.player.x - cam_x, hc_y - cam_y, CAM_BACK];
            let cv_g = mat3_vec(cam_mat, rel_g);
            if cv_g[2] >= NEAR {
                let gsx =
                    W / 2 + ((i64::from(cv_g[0]) * i64::from(focal)) / i64::from(cv_g[2])) as i32;
                let gsy =
                    H / 2 - ((i64::from(cv_g[1]) * i64::from(focal)) / i64::from(cv_g[2])) as i32;
                let air_shrink = clamp_i32(256 - w.player.y / 2, 110, 256);
                let rx = ((138 * focal / h_cz.max(NEAR)) * air_shrink) >> 8;
                let ry = ((78 * focal / h_cz.max(NEAR)) * air_shrink) >> 8;
                let glow_col = if w.player.boosting {
                    0xffb830
                } else if w.player.drifting {
                    0xff4818
                } else {
                    livery.underglow
                };
                let glow_str = if w.player.boosting {
                    235
                } else if w.player.drifting {
                    200
                } else {
                    145
                };
                draw_ground_shadow_and_glow(
                    p,
                    gsx,
                    gsy + 26,
                    rx.max(24),
                    ry.max(8),
                    glow_col,
                    glow_str,
                );
            }
        }
    }
    // Traffic contact shadows
    for t in w.traffic.iter().chain(parked.iter().skip(1)) {
        if t.s < w.player.s - 190 && (t.x - w.player.x).abs() < 180 {
            continue;
        }
        // Cutaway shot only. Omit obstructions and their reflections together.
        if w.mode == MODE_FAIL
            && !core::ptr::eq(t, &parked[m.slot])
            && w.player.hull == 0
            && t.s < w.player.s + 170
            && (t.x - w.player.x).abs() < 285
        {
            continue;
        }
        if !t.active {
            continue;
        }
        let dz = (t.s - cam_s) as i32;
        if dz < 260 || dz > 9_500 {
            continue;
        }
        if let Some((rcx, rcy, _yt, _sl, _cz)) = sample_road_at_dz(slices, dz) {
            let cv = mat3_vec(cam_mat, [rcx + t.x - cam_x, rcy - cam_y, dz]);
            if cv[2] >= NEAR {
                let gsx = W / 2 + ((i64::from(cv[0]) * i64::from(focal)) / i64::from(cv[2])) as i32;
                let gsy = H / 2 - ((i64::from(cv[1]) * i64::from(focal)) / i64::from(cv[2])) as i32;
                let rx = (128 * focal / cv[2]).clamp(6, 150);
                let ry = (24 * focal / cv[2]).clamp(2, 34);
                let uglow = if t.kind == VEH_ENFORCER {
                    if ((w.tick >> 2) & 1) == 0 {
                        0x2868ff
                    } else {
                        0xff2424
                    }
                } else {
                    0x201014
                };
                draw_ground_shadow_and_glow(
                    p,
                    gsx,
                    gsy,
                    rx,
                    ry,
                    uglow,
                    if t.kind == VEH_ENFORCER { 165 } else { 40 },
                );
            }
        }
    }

    sound.pump();
    crate::mark(2);
    inhabitants(w, p, depth, slices, cam_s, cam_x, cam_y, cam_mat, focal);
    // 5. Heliograph 3D World Pass (Landmarks, Gates, Ramps, Traffic, Hero Car + Wheels)
    let cache = unsafe { &mut *(&raw mut CACHE) };
    let mut counts = Counts::default();
    let mut target = crate::raster::geometry(focal);

    let fog_col = spec.fog_color;
    let mat_obsg = mat_obsidian_gold();
    let mat_palm_f = mat_palm();
    let mat_plsm = mat_plasma();
    let mat_dark = art::material(0);
    let mat_glass = art::material(2);
    let mat_titan = art::material(3);
    let mat_rubber = art::material(4);
    let mat_crimson = art::material(5);
    let mat_white = art::material(6);
    let mat_molten = art::material(7);
    let mat_gold = art::material(9);
    let mat_blue = art::material(10);

    // 5a. Roadside Architecture: Baroque Highway Arches, Neo-Palms & Lamp Pylons
    let start_seg = (cam_s / SEG_LEN).max(0) + 1;
    let end_seg = start_seg + 46; // ~147 m ahead
    for seg in start_seg..=end_seg {
        let s_seg = seg * SEG_LEN;
        let dz = (s_seg - cam_s) as i32;
        if dz < 260 || dz > 15_200 {
            continue;
        }
        let Some((rcx, rcy, road_yaw, _slope, _)) = sample_road_at_dz(slices, dz) else {
            continue;
        };
        let fog_mix = fog_for_dz(dz);
        let prop_basis = mat3_mul(cam_mat, mat3_yaw(road_yaw));

        // Monumental Baroque Highway Arch every 32 segments
        if seg > 6 && (seg % 96) == 0 {
            let pos = mat3_vec(cam_mat, [rcx - cam_x, rcy - cam_y, dz]);
            target.draw_posed(
                &get_mesh(MESH_ARCH_BODY),
                pos,
                prop_basis,
                1024,
                &mat_obsg,
                fog_col,
                fog_mix,
                cache,
                &mut counts,
            );
            target.draw_posed(
                &get_mesh(MESH_ARCH_GOLD),
                pos,
                prop_basis,
                1024,
                &mat_gold,
                fog_col,
                fog_mix / 2,
                cache,
                &mut counts,
            );
            target.draw_posed(
                &get_mesh(MESH_ARCH_GLOW),
                pos,
                prop_basis,
                1024,
                &mat_crimson,
                fog_col,
                fog_mix / 4,
                cache,
                &mut counts,
            );
        }

        // Coastal Neo-Palms every 5 segments (keep near/mid to protect tri budget!)
        if (seg % 5) == 0 && dz < 11_800 && (seg / 5) % 3 != 0 {
            let on_right = ((seg / 5) & 1) == 0;
            let side = if on_right { 1 } else { -1 };
            let px = side * (ROAD_HALF_W + 255);
            let pos = mat3_vec(cam_mat, [rcx + px - cam_x, rcy - cam_y, dz]);
            let palm_yaw =
                road_yaw + if on_right { 512 } else { 0 } + ((seg as i32 * 37) & 63) - 32;
            let palm_basis = mat3_mul(cam_mat, mat3_yaw(palm_yaw));
            target.draw_posed(
                &get_mesh(MESH_PALM_TRUNK),
                pos,
                palm_basis,
                1024,
                &mat_dark,
                fog_col,
                fog_mix,
                cache,
                &mut counts,
            );
            target.draw_posed(
                &get_mesh(MESH_PALM_FRONDS),
                pos,
                palm_basis,
                1024,
                &mat_palm_f,
                fog_col,
                fog_mix,
                cache,
                &mut counts,
            );
        }

        // Obsidian Coastal Lamp Pylons every 8 segments (both sides!)
        if (seg % 8) == 2 && dz < 12_800 {
            for sign in [-1i32, 1i32] {
                let px = sign * (ROAD_HALF_W + 135);
                let pos = mat3_vec(cam_mat, [rcx + px - cam_x, rcy - cam_y, dz]);
                let pyaw = road_yaw + if sign > 0 { 0 } else { 512 };
                let p_basis = mat3_mul(cam_mat, mat3_yaw(pyaw));
                target.draw_posed(
                    &get_mesh(MESH_PYLON_BODY),
                    pos,
                    p_basis,
                    1024,
                    &mat_dark,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                let lamp_mat = if ((seg >> 3) & 3) != 0 {
                    &mat_white
                } else {
                    &mat_molten
                };
                target.draw_posed(
                    &get_mesh(MESH_PYLON_GLOW),
                    pos,
                    p_basis,
                    1024,
                    lamp_mat,
                    fog_col,
                    fog_mix / 4,
                    cache,
                    &mut counts,
                );
            }
        }
    }

    // 5b. Next Checkpoint Gate Portal
    {
        let dz_gate = (w.next_gate_s - cam_s) as i32;
        if dz_gate >= 240 && dz_gate <= 16_500 {
            if let Some((rcx, rcy, road_yaw, _, _)) = sample_road_at_dz(slices, dz_gate) {
                let fog_mix = fog_for_dz(dz_gate);
                let pos = mat3_vec(cam_mat, [rcx - cam_x, rcy - cam_y, dz_gate]);
                let g_basis = mat3_mul(cam_mat, mat3_yaw(road_yaw));
                target.draw_posed(
                    &get_mesh(MESH_GATE_BODY),
                    pos,
                    g_basis,
                    1024,
                    &mat_obsg,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_GATE_GLOW),
                    pos,
                    g_basis,
                    1024,
                    &mat_plsm,
                    fog_col,
                    fog_mix / 4,
                    cache,
                    &mut counts,
                );
            }
        }
    }

    // 5c. Stunt Launch Ramps
    {
        let base_slot = (cam_s / RAMP_SPACING).max(0);
        for slot in base_slot..=(base_slot + 2) {
            if let Some((rs, rx)) = ramp_at_slot(w.contract, slot) {
                let dz = (rs - cam_s) as i32;
                if dz >= 240 && dz <= 14_000 {
                    if let Some((rcx, rcy, road_yaw, _, _)) = sample_road_at_dz(slices, dz) {
                        let fog_mix = fog_for_dz(dz);
                        let pos = mat3_vec(cam_mat, [rcx + rx - cam_x, rcy - cam_y, dz]);
                        let r_basis = mat3_mul(cam_mat, mat3_yaw(road_yaw));
                        target.draw_posed(
                            &get_mesh(MESH_RAMP_BODY),
                            pos,
                            r_basis,
                            1024,
                            &mat_titan,
                            fog_col,
                            fog_mix,
                            cache,
                            &mut counts,
                        );
                        target.draw_posed(
                            &get_mesh(MESH_RAMP_GLOW),
                            pos,
                            r_basis,
                            1024,
                            &mat_plsm,
                            fog_col,
                            fog_mix / 4,
                            cache,
                            &mut counts,
                        );
                    }
                }
            }
        }
    }

    crate::mark(3); // 5d. Sculpted Traffic & HOA Enforcer Interceptors
    for t in w.traffic.iter().chain(parked.iter().skip(1)) {
        if t.s < w.player.s - 190 && (t.x - w.player.x).abs() < 180 {
            continue;
        }
        // Cutaway shot only. Omit obstructions and their reflections together.
        if w.mode == MODE_FAIL
            && !core::ptr::eq(t, &parked[m.slot])
            && w.player.hull == 0
            && t.s < w.player.s + 170
            && (t.x - w.player.x).abs() < 285
        {
            continue;
        }
        if !t.active {
            continue;
        }
        let dz = (t.s - cam_s) as i32;
        if dz < 240 || dz > 14_800 {
            continue;
        }
        let Some((rcx, rcy, road_yaw, slope_q10, _)) = sample_road_at_dz(slices, dz) else {
            continue;
        };
        let fog_mix = fog_for_dz(dz);
        let pos = mat3_vec(cam_mat, [rcx + t.x - cam_x, rcy - cam_y, dz]);
        let nose = clamp_i32(slope_q10 / 12, -32, 32);
        let basis = mat3_mul(cam_mat, mat3_object(road_yaw + t.yaw_vis, nose, 0));

        let controlled = !m.foot && core::ptr::eq(t, &parked[m.slot]);
        let mut pos = pos;
        if controlled {
            pos[1] += w.player.y;
        }
        if dz < 4900 {
            let spin = if controlled {
                w.player.wheel_spin
            } else {
                super::motion::phase(t.s)
            };
            for dx in [-1, 1] {
                for dz0 in [-1, 1] {
                    let off = mat3_vec(
                        basis,
                        [dx * if t.kind == VEH_SUV { 106 } else { 96 }, 37, dz0 * 136],
                    );
                    let wp = [pos[0] + off[0], pos[1] + off[1], pos[2] + off[2]];
                    let wb = mat3_mul(basis, mat3_pitch(spin));
                    target.draw_posed(
                        &get_mesh(MESH_WHEEL_TIRE),
                        wp,
                        wb,
                        1024,
                        &mat_rubber,
                        fog_col,
                        fog_mix,
                        cache,
                        &mut counts,
                    );
                    if dz < 2600 {
                        target.draw_posed(
                            &get_mesh(MESH_WHEEL_RIM),
                            wp,
                            wb,
                            1024,
                            &mat_titan,
                            fog_col,
                            fog_mix,
                            cache,
                            &mut counts,
                        );
                    }
                }
            }
            if t.kind == VEH_SUV {
                target.draw_posed(
                    &get_mesh(41),
                    pos,
                    basis,
                    1024,
                    &mat_dark,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(42),
                    pos,
                    basis,
                    1024,
                    &mat_titan,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
            }
        }
        match t.kind {
            VEH_SUV => {
                let bmat = art::material(t.mat_id as usize);
                target.draw_posed(
                    &get_mesh(MESH_SUV_BODY),
                    pos,
                    basis,
                    1024,
                    &bmat,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_SUV_GLASS),
                    pos,
                    basis,
                    1024,
                    &art::coat(true),
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_SUV_LIGHTS_R),
                    pos,
                    basis,
                    1024,
                    &mat_crimson,
                    fog_col,
                    fog_mix / 4,
                    cache,
                    &mut counts,
                );
                if dz < 5_000 {
                    target.draw_posed(
                        &get_mesh(MESH_SUV_LIGHTS_F),
                        pos,
                        basis,
                        1024,
                        &mat_white,
                        fog_col,
                        fog_mix / 3,
                        cache,
                        &mut counts,
                    );
                }
            }
            VEH_ENFORCER => {
                let flash = ((w.tick >> 2) & 1) == 0;
                let left_bar_mat = if flash { &mat_blue } else { &mat_crimson };
                let right_bar_mat = if flash { &mat_crimson } else { &mat_blue };
                target.draw_posed(
                    &get_mesh(MESH_COP_BODY),
                    pos,
                    basis,
                    1024,
                    &mat_dark,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COP_TRIM),
                    pos,
                    basis,
                    1024,
                    &mat_titan,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COUPE_GLASS),
                    pos,
                    basis,
                    1024,
                    &mat_glass,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COUPE_LIGHTS_R),
                    pos,
                    basis,
                    1024,
                    &mat_crimson,
                    fog_col,
                    fog_mix / 4,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COP_BAR_L),
                    pos,
                    basis,
                    1024,
                    left_bar_mat,
                    fog_col,
                    fog_mix / 5,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COP_BAR_R),
                    pos,
                    basis,
                    1024,
                    right_bar_mat,
                    fog_col,
                    fog_mix / 5,
                    cache,
                    &mut counts,
                );
            }
            _ => {
                let bmat = art::material(t.mat_id as usize);
                target.draw_posed(
                    &get_mesh(MESH_COUPE_BODY),
                    pos,
                    basis,
                    1024,
                    &bmat,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COUPE_GLASS),
                    pos,
                    basis,
                    1024,
                    &mat_glass,
                    fog_col,
                    fog_mix,
                    cache,
                    &mut counts,
                );
                target.draw_posed(
                    &get_mesh(MESH_COUPE_LIGHTS_R),
                    pos,
                    basis,
                    1024,
                    &mat_crimson,
                    fog_col,
                    fog_mix / 4,
                    cache,
                    &mut counts,
                );
                if dz < 5_000 {
                    target.draw_posed(
                        &get_mesh(MESH_COUPE_LIGHTS_F),
                        pos,
                        basis,
                        1024,
                        &mat_white,
                        fog_col,
                        fog_mix / 3,
                        cache,
                        &mut counts,
                    );
                }
            }
        }
    }

    if m.foot {
        let (rx, ry, _, _, _) = sample_road_at_dz(slices, CAM_BACK).unwrap();
        let origin = [rx + w.player.x - cam_x, ry - cam_y, CAM_BACK];
        let heading = mat3_yaw(m.dir * 128);
        pilot(
            &mut target,
            cache,
            &mut counts,
            m,
            origin,
            heading,
            cam_mat,
            fog_col,
        );
    }
    // Original coupe retains its mesh at its parking position.
    let driving = !m.foot && m.slot == 0;
    let hz = if driving {
        CAM_BACK
    } else {
        (m.cars[0].s - cam_s) as i32
    };
    let hx = if driving { w.player.x } else { m.cars[0].x };
    if driving
        || (m.cars[0].active
            && (340..13000).contains(&hz)
            && !(hz < CAM_BACK - 190 && (hx - w.player.x).abs() < 180))
    {
        let (rcx, rcy, road_yaw, slope_q10, _) =
            sample_road_at_dz(slices, hz).unwrap_or((0, base_road_y, 0, 0, CAM_BACK));
        let vib_y = w.player.ride.vertical;
        let hero_world = [
            rcx + hx - cam_x,
            rcy + if driving { w.player.y + vib_y } else { 0 } - cam_y,
            hz,
        ];
        let hero_pos = mat3_vec(cam_mat, hero_world);

        let hero_yaw = road_yaw
            + if driving {
                w.player.drift_angle + (w.player.steer >> 4)
            } else {
                0
            };
        let road_pitch = (slope_q10 * 163 / 1024).clamp(-24, 24);
        let hero_pitch = if driving {
            (road_pitch + w.player.nose_pitch).clamp(-40, 74)
        } else {
            road_pitch
        };
        let hero_roll = if driving { w.player.body_roll } else { 0 };
        let obj_basis = mat3_object(hero_yaw, hero_pitch, hero_roll);
        let cam_obj_basis = mat3_mul(cam_mat, obj_basis);

        let body_mat = art::coat(false);
        let accent_mat = art::material(livery.accent_mat);
        let head_mat = if driving && (w.player.horn_flash > 0 || w.player.boosting) {
            &mat_blue
        } else {
            &mat_white
        };
        let tail_mat = if driving && (w.player.braking || w.player.drifting) {
            &mat_plsm
        } else {
            &mat_crimson
        };

        target.draw_posed(
            &get_mesh(MESH_HERO_BODY),
            hero_pos,
            cam_obj_basis,
            1024,
            &body_mat,
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_GLASS),
            hero_pos,
            cam_obj_basis,
            1024,
            &art::coat(true),
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_TRIM),
            hero_pos,
            cam_obj_basis,
            1024,
            &mat_dark,
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_WING),
            hero_pos,
            cam_obj_basis,
            1024,
            &mat_dark,
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_HEADLIGHTS),
            hero_pos,
            cam_obj_basis,
            1024,
            head_mat,
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_TAILLIGHTS),
            hero_pos,
            cam_obj_basis,
            1024,
            tail_mat,
            fog_col,
            0,
            cache,
            &mut counts,
        );
        target.draw_posed(
            &get_mesh(MESH_HERO_EXHAUST),
            hero_pos,
            cam_obj_basis,
            1024,
            if driving && w.player.boosting {
                &mat_plsm
            } else {
                &mat_molten
            },
            fog_col,
            0,
            cache,
            &mut counts,
        );

        // Twin blazing Hellfire Overdrive exhaust plumes
        if driving && w.player.boosting {
            let flicker_scale = 920 + (((w.tick as i32) * 97) & 255);
            target.draw_posed(
                &get_mesh(MESH_EXHAUST_PLUME),
                hero_pos,
                cam_obj_basis,
                flicker_scale,
                &mat_plsm,
                fog_col,
                0,
                cache,
                &mut counts,
            );
        }

        // 4 Independent Sculpted Wheels (front countersteer/steer + speed spin!)
        let front_steer = if driving {
            clamp_i32((w.player.steer >> 2) - w.player.drift_angle / 2, -85, 85)
        } else {
            0
        };
        let axles = [
            ([-94, 37, 134], front_steer),
            ([94, 37, 134], front_steer),
            ([-96, 37, -132], 0),
            ([96, 37, -132], 0),
        ];
        let airborne = driving && w.player.y > 0;
        let wheel_basis = if airborne {
            cam_obj_basis
        } else {
            mat3_mul(cam_mat, mat3_object(hero_yaw, road_pitch, 0))
        };
        for &(off, wyaw) in &axles {
            let wp = if airborne {
                let v = mat3_vec(cam_obj_basis, off);
                [hero_pos[0] + v[0], hero_pos[1] + v[1], hero_pos[2] + v[2]]
            } else {
                let v = mat3_vec(mat3_yaw(hero_yaw), off);
                let h = sample_road_at_dz(slices, hz + v[2])
                    .map(|a| a.1)
                    .unwrap_or(rcy);
                mat3_vec(cam_mat, [hero_world[0] + v[0], h + 37 - cam_y, hz + v[2]])
            };
            let w_basis = mat3_mul(
                wheel_basis,
                mat3_mul(
                    mat3_yaw(wyaw),
                    mat3_pitch(if driving { w.player.wheel_spin } else { 0 }),
                ),
            );
            target.draw_posed(
                &get_mesh(MESH_WHEEL_TIRE),
                wp,
                w_basis,
                1024,
                &mat_rubber,
                fog_col,
                0,
                cache,
                &mut counts,
            );
            target.draw_posed(
                &get_mesh(MESH_WHEEL_RIM),
                wp,
                w_basis,
                1024,
                &accent_mat,
                fog_col,
                0,
                cache,
                &mut counts,
            );
        }
    }

    crate::mark(4);
    crate::raster::resolve(target, p, depth);
    sound.pump();
    crate::mark(5);
    // Screen-space reflections at the wheels. Reject foreground geometry.
    for t in w.traffic.iter().chain(parked.iter().skip(1)) {
        if t.s < w.player.s - 190 && (t.x - w.player.x).abs() < 180 {
            continue;
        }
        // Cutaway shot only. Omit obstructions and their reflections together.
        if w.mode == MODE_FAIL
            && !core::ptr::eq(t, &parked[m.slot])
            && w.player.hull == 0
            && t.s < w.player.s + 170
            && (t.x - w.player.x).abs() < 285
        {
            continue;
        }
        if !t.active {
            continue;
        }
        let dz = (t.s - cam_s) as i32;
        if !(620..9200).contains(&dz) {
            continue;
        }
        if let Some((rx, ry, _, _, _)) = sample_road_at_dz(slices, dz) {
            let cv = mat3_vec(cam_mat, [rx + t.x - cam_x, ry - cam_y, dz]);
            reflected(
                p,
                depth,
                cv,
                focal,
                w.tick,
                if t.kind == VEH_ENFORCER { 125 } else { 94 },
            );
        }
    }
    if !m.foot && m.slot == 0 && w.player.y == 0 {
        if let Some((rx, ry, _, _, _)) = sample_road_at_dz(slices, CAM_BACK - 207) {
            let cv = mat3_vec(
                cam_mat,
                [rx + w.player.x - cam_x, ry - cam_y, CAM_BACK - 207],
            );
            reflected(p, depth, cv, focal, w.tick, 90);
        }
    }
    // 6. Depth-Tested 3D Sparks, Embers & Drift Smoke
    render_particles(w, p, depth, slices, cam_s, cam_x, cam_y, cam_mat, focal);

    let mut cfg =
        super::cinema::CinemaConfig::sol_averno_dusk(eclipse_screen_x(w.sky_shift), horizon, 0);
    cfg.grade_strength = 125;
    super::cinema::finish_scene(p, depth, &cfg);
    for y in 0..65 {
        for x in 0..960 {
            let k = (y * 960 + x) as usize;
            p[k] = lerp_color(p[k], 0x0c1019, (65 - y) * 6 / 5);
        }
    }
}

#[inline]
fn fog_for_dz(dz: i32) -> u32 {
    if dz <= 3_400 {
        0
    } else {
        clamp_i32(((dz - 3_400) * 215) / 12_200, 0, 215) as u32
    }
}

/// Samples exact integrated road centerline `(world_cx, world_cy, yaw_tan, slope_q10, cz)` at `dz`.
fn sample_road_at_dz(
    slices: &[RoadSlice; NUM_SLICES],
    dz: i32,
) -> Option<(i32, i32, i32, i32, i32)> {
    if dz < slices[0].dz {
        let s0 = slices[0];
        return Some((s0.world_cx, s0.world_cy, s0.yaw_tan, 0, s0.cz));
    }
    for i in 1..NUM_SLICES {
        if dz <= slices[i].dz {
            let a = slices[i - 1];
            let b = slices[i];
            let span = (b.dz - a.dz).max(1);
            let t = ((dz - a.dz) * 256) / span;
            let cx = lerp_i32(a.world_cx, b.world_cx, t);
            let cy = lerp_i32(a.world_cy, b.world_cy, t);
            let yt = lerp_i32(a.yaw_tan, b.yaw_tan, t);
            let slope = ((b.world_cy - a.world_cy) * 1024) / span;
            let cz = lerp_i32(a.cz, b.cz, t);
            return Some((cx, cy, yt, slope, cz));
        }
    }
    None
}

fn render_wet_highway(
    w: &World,
    p: &mut [u32],
    depth: &mut [i32],
    slices: &[RoadSlice; NUM_SLICES],
    horizon: i32,
) {
    let spec = w.spec();
    let fog_col = spec.fog_color;
    let water_base = spec.water_tint;
    let ex = eclipse_screen_x(w.sky_shift);
    let head_boost = if w.player.horn_flash > 0 { 115 } else { 62 };
    let brake_glow = if w.player.braking || w.player.drifting {
        115
    } else {
        52
    };

    // Painter-clip from bottom of screen upward so crests cleanly hide valleys behind them!
    let mut clip_y = H;

    // Extend closest slice downward to bottom of screen (`y = H - 1`)
    let mut prev = slices[0];
    if prev.sy < H - 1 {
        let mut virtual_near = prev;
        virtual_near.sy = H;
        virtual_near.half_w = (prev.half_w * 155) / 100;
        virtual_near.depth = (1 << 26) / NEAR;
        raster_road_band(
            w,
            p,
            depth,
            virtual_near,
            prev,
            &mut clip_y,
            horizon,
            fog_col,
            water_base,
            ex,
            head_boost,
            brake_glow,
        );
    }

    for i in 1..NUM_SLICES {
        let cur = slices[i];
        if cur.sy < clip_y {
            raster_road_band(
                w,
                p,
                depth,
                prev,
                cur,
                &mut clip_y,
                horizon,
                fog_col,
                water_base,
                ex,
                head_boost,
                brake_glow,
            );
        }
        prev = cur;
        if clip_y <= 0 {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn raster_road_band(
    w: &World,
    p: &mut [u32],
    depth: &mut [i32],
    near: RoadSlice,
    far: RoadSlice,
    clip_y: &mut i32,
    _horizon: i32,
    fog_col: u32,
    water_base: u32,
    eclipse_x: i32,
    head_boost: i32,
    brake_glow: i32,
) {
    let y_bot = near.sy.min(*clip_y - 1).min(H - 1);
    let y_top = far.sy.max(0);
    if y_bot < y_top {
        return;
    }
    let span_y = (near.sy - far.sy).max(1);

    for y in (y_top..=y_bot).rev() {
        let t256 = clamp_i32(((near.sy - y) * 256) / span_y, 0, 256);
        let cx = lerp_i32(near.sx, far.sx, t256);
        let hw = lerp_i32(near.half_w, far.half_w, t256).max(2);
        let d_val = lerp_i32(near.depth, far.depth, t256);
        let dz = lerp_i32(near.dz, far.dz, t256);
        let s_pos = near.s + (((far.s - near.s) * i64::from(t256)) >> 8);

        let fog = fog_for_dz(dz) as i32;
        let seg_phase = (s_pos / 240) as i32;
        let dash_on = ((s_pos / 380) & 1) == 0;
        let curb_alt = (seg_phase & 1) == 0;

        // Pre-blended per-scanline palette (rain-slicked dark basalt + dusk reflections!)
        let asphalt_raw = 0x1b1c22;
        let asphalt = lerp_color(asphalt_raw, fog_col, fog);
        let curb_col = lerp_color(if curb_alt { 0x52424a } else { 0x22232d }, fog_col, fog);
        let seawall_col = lerp_color(0x3a3742, fog_col, fog);
        let prom_col = lerp_color(0x2b272e, fog_col, fog);
        let water_col = lerp_color(water_base, fog_col, fog);
        let surf_col = lerp_color(0x46748a, fog_col, fog);
        let gold_line = lerp_color(0x948365, fog_col, fog / 2);
        let white_line = lerp_color(0xb0afb6, fog_col, fog / 2);
        let edge_line = lerp_color(0xab8470, fog_col, fog / 2);

        // Wet road headlight beam pool ahead of hero car & crimson taillight pool behind
        let head_zone = dz > 760 && dz < 3_400;
        let head_fade = if head_zone {
            ((3_400 - dz) * head_boost) / 2_640 * (dz - 760).min(480) / 480
        } else {
            0
        };
        let tail_zone = !w.street.mob.foot && dz >= 240 && dz < 690;
        let tail_fade = if tail_zone {
            ((dz - 220) * brake_glow) / 470 * (690 - dz).min(190) / 190
        } else {
            0
        };

        // Road coordinate step per pixel (`u` in world units: `?ROAD_HALF_W` = road edge)
        let u_step_q8 = ((ROAD_HALF_W as i64) << 8) / i64::from(hw);
        let light_dx = ((s_pos - 640 + 1280).rem_euclid(2560) as i32 - 1280).abs();
        let light = (650 - light_dx).max(0);
        let mut u_q8 = -i64::from(cx) * u_step_q8;

        // Compute hero car road-space X for wet-asphalt headlight/taillight pool alignment
        let px_road = w.player.x;
        let wave_shift = ((w.tick as i32) * 3 + seg_phase * 17) & 63;

        let row = (y * W) as usize;
        for x in 0..W {
            let u = (u_q8 >> 8) as i32;
            let au = u.abs();
            let mut col = if au <= ROAD_HALF_W {
                // Inside 4-lane rain-slicked highway
                // Filter road grain with distance and darken worn wheel tracks.
                let grain = art::wet(u / 2, (s_pos >> 1) as i32) - 128;
                let grit = 128 + (grain * (3500 - dz).clamp(0, 2800) >> 12);
                let track = (47 - ((au % 340 - 170).abs() - 85).abs()).max(0);
                let sheen0 = art::wet(u / 16, (s_pos >> 6) as i32);
                let noise = (grit - 128) / 9 + (sheen0 - 128) / 15 - track / 8;
                let mut c = scale_color(asphalt, 256 + noise * 6);
                // Double-gold center median
                if (au >= 12 && au <= 24) || (au >= 646 && au <= 662) {
                    c = if au < 40 { gold_line } else { edge_line };
                } else if dash_on && ((au - 332).abs() <= 10) {
                    c = white_line;
                } else {
                    // Wet asphalt specular reflection of the burning eclipse!
                    let dx_e = (x - eclipse_x).abs();
                    if dx_e < 185 {
                        let sheen = ((185 - dx_e) * (grit * (sheen0 + track) / 620)) >> 8;
                        c = add_color(c, rgb(sheen * 3, sheen, sheen >> 1));
                    }
                }
                let pool = light * (360 - (au - 615).abs()).max(0) * (grit + 12) >> 20;
                if pool > 0 {
                    c = add_color(c, rgb(pool * 2, pool + pool / 2, pool));
                }
                // Hero car wet-asphalt headlight reflection ahead
                if head_fade > 0 {
                    let dx_car = (u - px_road).abs();
                    if dx_car < 260 {
                        let falloff = ((260 - dx_car) * head_fade) / 260;
                        c = add_color(c, rgb(falloff, (falloff * 9) / 10, (falloff * 7) / 10));
                    }
                }
                // Hero car wet-asphalt crimson taillight reflection behind
                if tail_fade > 0 {
                    let dx_car = (u - px_road).abs();
                    if dx_car < 210 {
                        let falloff = ((210 - dx_car) * tail_fade) / 210;
                        c = add_color(c, rgb(falloff * 2, falloff / 4, falloff / 5));
                    }
                }
                c
            } else if au <= ROAD_HALF_W + CURB_W {
                curb_col
            } else if au <= ROAD_HALF_W + CURB_W + 64 {
                seawall_col
            } else if u < 0 && au > 2400 {
                // Left side: Stormy Coastal Ocean Bay with surf foam & eclipse shimmer
                if au < ROAD_HALF_W + CURB_W + 110 + (wave_shift >> 1) {
                    surf_col
                } else {
                    let dx_e = (x - eclipse_x).abs();
                    let refl = clamp_i32(150 - dx_e, 0, 150);
                    if refl > 0 && art::wet(x >> 2, y + wave_shift) > 155 {
                        add_color(water_col, rgb(refl, refl / 3, refl / 5))
                    } else {
                        water_col
                    }
                }
            } else {
                // Right side: Dark wet architectural coastal promenade
                if au < 850 || (au - 820) % 165 < 5 || s_pos.rem_euclid(165) < 6 {
                    0x1d1d24
                } else if au > 1450 {
                    0x191923
                } else {
                    prom_col
                }
            };

            // Subtle checkpoint gate strip painted across wet asphalt at `w.next_gate_s`
            if au <= ROAD_HALF_W && (s_pos - w.next_gate_s).abs() < 120 {
                col = lerp_color(col, 0xffe070, 165);
            }

            let zebra = (s_pos - 3400).rem_euclid(7200);
            if (zebra < 225 || zebra > 6975) && au < 654 && (u + 680).rem_euclid(100) < 48 {
                col = lerp_color(col, 0xc8beb5, 105);
            }
            let k = row + x as usize;
            p[k] = col;
            // Small ~1.5% ground depth bias eliminates tire contact z-fighting while preserving hill occlusion
            depth[k] = d_val - (d_val >> 6);
            u_q8 += u_step_q8;
        }
    }

    if y_top < *clip_y {
        *clip_y = y_top;
    }
}

fn render_particles(
    w: &World,
    p: &mut [u32],
    depth: &[i32],
    slices: &[RoadSlice; NUM_SLICES],
    cam_s: i64,
    cam_x: i32,
    cam_y: i32,
    cam_mat: Mat3,
    focal: i32,
) {
    for pt in &w.particles {
        if !pt.active {
            continue;
        }
        let dz = (pt.s - cam_s) as i32;
        if dz < NEAR + 10 || dz > 9_000 {
            continue;
        }
        let Some((rcx, rcy, _, _, _)) = sample_road_at_dz(slices, dz) else {
            continue;
        };
        let cv = mat3_vec(cam_mat, [rcx + pt.x - cam_x, rcy + pt.y - cam_y, dz]);
        if cv[2] < NEAR {
            continue;
        }
        let sx = W / 2 + ((i64::from(cv[0]) * i64::from(focal)) / i64::from(cv[2])) as i32;
        let sy = H / 2 - ((i64::from(cv[1]) * i64::from(focal)) / i64::from(cv[2])) as i32;
        let d = (1 << 26) / cv[2];
        let rad = if pt.kind == 2 {
            (2800 / cv[2]).clamp(2, 9)
        } else {
            (1800 / cv[2]).clamp(1, 5)
        };
        let alpha = (pt.life * 255) / pt.max_life.max(1);
        let col = scale_color(pt.color, alpha);

        for dy in -rad..=rad {
            let yy = sy + dy;
            if yy < 0 || yy >= H {
                continue;
            }
            for dx in -rad..=rad {
                let xx = sx + dx;
                if xx < 0 || xx >= W || dx * dx + dy * dy > rad * rad {
                    continue;
                }
                let k = (yy * W + xx) as usize;
                if d + 800 >= depth[k] {
                    if pt.kind == 2 {
                        p[k] = lerp_color(p[k], col, alpha / 3);
                    } else {
                        p[k] = add_color(p[k], col);
                    }
                }
            }
        }
    }
}

/// Soft elliptical contact shadow + vibrant wet-road underglow halo.
fn draw_ground_shadow_and_glow(
    p: &mut [u32],
    cx: i32,
    cy: i32,
    rx: i32,
    ry: i32,
    glow_color: u32,
    glow_strength: i32,
) {
    let rx_g = (rx * 138) / 100;
    let ry_g = (ry * 155) / 100;
    let y0 = (cy - ry_g).max(0);
    let y1 = (cy + ry_g).min(H - 1);
    let x0 = (cx - rx_g).max(0);
    let x1 = (cx + rx_g).min(W - 1);
    let rx2 = (rx * rx).max(1);
    let ry2 = (ry * ry).max(1);
    let rxg2 = (rx_g * rx_g).max(1);
    let ryg2 = (ry_g * ry_g).max(1);

    for y in y0..=y1 {
        let dy = y - cy;
        let dy2 = dy * dy;
        let row = (y * W) as usize;
        for x in x0..=x1 {
            let dx = x - cx;
            let dx2 = dx * dx;
            let d_glow = (dx2 * 256) / rxg2 + (dy2 * 256) / ryg2;
            if d_glow >= 256 {
                continue;
            }
            let k = row + x as usize;
            let d_sh = (dx2 * 256) / rx2 + (dy2 * 256) / ry2;
            if d_sh < 256 {
                // Dark grounded shadow core
                let dark = 256 - ((256 - d_sh) * 185 >> 8);
                let mut c = scale_color(p[k], dark);
                // Subtle inner edge underglow bleed
                let edge_g = ((d_sh * glow_strength) >> 10).min(120);
                c = add_color(c, scale_color(glow_color, edge_g));
                p[k] = c;
            } else {
                // Outer underglow reflection on wet asphalt
                let falloff = ((256 - d_glow) * glow_strength) >> 9;
                p[k] = add_color(p[k], scale_color(glow_color, falloff));
            }
        }
    }
}

// ============================================================================
// MINIMALIST CONTEMPORARY HUD & OVERLAYS (NO BUSY BOXES, CLEAN MARGINS)
// ============================================================================

fn draw_pause_overlay(w: &World, p: &mut [u32]) {
    darken_canvas(p, 115);
    draw_text_centered(p, W / 2, 185, 42, 0xfaf4ec, "PAUSED");
    draw_text_centered(p, W / 2, 240, 16, 0xe8c47a, CONTRACTS[w.city.tour].title);
    draw_text_centered(
        p,
        W / 2,
        296,
        15,
        0xd8d0e0,
        if w.pad {
            "Menu    Resume       B    Showroom       View    Settings"
        } else {
            "P    Resume       E    Showroom       H    Settings"
        },
    );
    if let Some(meta) = w.quests.active_meta() {
        let mut qbuf = StrBuf::new();
        qbuf.push_str("Active favor: ");
        qbuf.push_str(meta.quest_title);
        draw_text_centered(p, 480, 322, 12, 0xf2cf82, qbuf.as_str());
        let mut rbuf = StrBuf::new();
        rbuf.push_str(meta.name);
        rbuf.push_str(" - ");
        rbuf.push_str(meta.role);
        draw_text_centered(p, 480, 338, 11, 0xc8c0d4, rbuf.as_str());
    } else if w.quests.completed > 0 {
        let mut qbuf = StrBuf::new();
        qbuf.push_str("Riviera favors completed: ");
        qbuf.push_i32(w.quests.completed as i32);
        draw_text_centered(p, 480, 328, 12, 0xd8c89e, qbuf.as_str());
    }
    let msg = match w.street.notice {
        1 => "Pedestrian service interrupted. The HOA has billed you for the downtime.",
        2 => "Ash removal is a premium service. See your next HOA statement.",
        4 => "Unauthorized vehicle transfer. Title dispute pending.",
        5 => "Unlicensed boxing. Your hearing is scheduled for eternity.",
        3 => "Your victims have accepted cookies. And liability.",
        _ => "",
    };
    draw_text_centered(p, 480, 356, 11, 0xf0d1a1, msg);
    let mut n = 0;
    for (id, t) in w.traffic.iter().enumerate() {
        if t.active && t.kind == VEH_ENFORCER {
            if n == 0 {
                draw_text_centered(
                    p,
                    480,
                    399,
                    10,
                    0xf0a266,
                    "CHAOS DEMONS    /    ACR    /    LIVE DISPOSITIONS",
                );
            }
            draw_text_centered(p, 480, 427 + n * 24, 12, 0xf1f3fc, w.reviews[id].line(id));
            n += 1;
        }
    }
}

fn draw_finish_overlay(w: &World, p: &mut [u32]) {
    if w.mode == MODE_FAIL && w.player.hull == 0 {
        let t = w.tick.min(100) as i32;
        let f = (t * 21).min(256);
        for (i, c) in p.iter_mut().enumerate() {
            let x = i as i32 % 960 - 480;
            let y = i as i32 / 960 - 270;
            let l =
                (((*c >> 16) & 255) * 54 + ((*c >> 8) & 255) * 183 + (*c & 255) * 19) as i32 >> 8;
            let v = (256 - x * x / 1450 - y * y / 840 - (100 - (y + 65).abs()).max(0) * 2).max(28);
            let a = ((l * 5 / 4 - 12).clamp(0, 255) * v) >> 8;
            let hit = (9 - t).max(0);
            if f == 256 {
                *c = rgb(a + 9, a + 5, a + 6);
                continue;
            }
            *c = lerp_color(*c, rgb(a + 9, a + 5, a + 6), f);
            *c = add_color(*c, rgb(hit * 11, hit * 4, hit * 3));
        }
        if t >= 10 {
            draw_text_centered(
                p,
                480,
                161 + (18 - t).max(0),
                68,
                lerp_color(0xffd2aa, 0xff3438, ((t - 10) * 15).min(256)),
                "DAMNED",
            );
        }
        if t >= 31 {
            draw_text_centered(
                p,
                480,
                250,
                12,
                0xf9ebdf,
                "YOUR SOUL WAS COVERED. THE CAR WASN'T.",
            );
        }
        if t >= 51 {
            draw_text_centered(
                p,
                480,
                491,
                12,
                0xeeeeee,
                if w.pad {
                    "A   Retry                 B   Showroom"
                } else {
                    "R   Retry                 E   Showroom"
                },
            );
        }
        return;
    }
    darken_canvas(p, 108);
    let won = w.mode == MODE_WIN;
    let mode = w.city.tour;
    draw_text_centered(p, 480, 130, 34, 0xffecdb, CONTRACTS[mode].title);
    draw_text_centered(
        p,
        480,
        183,
        14,
        0xfac37c,
        if won {
            "TIME TRIAL COMPLETE"
        } else {
            w.fail_reason
        },
    );
    let mut stat = StrBuf::new();
    stat.push_str("Time    ");
    stat.push_i32(w.time_left / 30);
    stat.push_str(" s        Personal best    ");
    stat.push_i32(w.best_scores[mode] / 30);
    stat.push_str(" s");
    draw_text_centered(p, 480, 251, 21, 0xf5ede0, stat.as_str());
    if w.quests.completed > 0 {
        let mut fv = StrBuf::new();
        fv.push_str("RIVIERA FAVORS  ");
        fv.push_i32(w.quests.completed as i32);
        draw_text_centered(p, W / 2, 329, 12, 0xf2cf82, fv.as_str());
    }

    if w.street.notice > 0 {
        let msg = match w.street.notice {
            1 => "Pedestrian service interrupted. Your HOA has billed you for the downtime.",
            2 => "Ash removal is a premium service. See your next HOA statement.",
            _ => "Your victims have accepted cookies. And liability.",
        };
        draw_text_centered(p, 480, 348, 11, 0xe8bb87, msg);
    }
    let prompt = if won {
        if w.pad {
            "A   Next drive       B   Showroom"
        } else {
            "Enter   Next drive       E   Showroom"
        }
    } else {
        if w.pad {
            "A   Retry       B   Showroom"
        } else {
            "Enter   Retry       E   Showroom"
        }
    };
    draw_text_centered(p, W / 2, 384, 16, 0xffe090, prompt);
}

// ============================================================================
// DRAWING PRIMITIVES
// ============================================================================

fn draw_text_shadow(p: &mut [u32], x: i32, y: i32, height: i32, color: u32, s: &str) {
    let off = 1;
    art::text(p, x, y + off, height, 0x09060c, s);
    art::text(p, x, y, height, color, s);
}

fn draw_text_centered(p: &mut [u32], cx: i32, y: i32, height: i32, color: u32, s: &str) {
    let tw = art::width(s, height);
    draw_text_shadow(p, cx - tw / 2, y, height, color, s);
}

fn draw_text_right(p: &mut [u32], right_x: i32, y: i32, height: i32, color: u32, s: &str) {
    let tw = art::width(s, height);
    draw_text_shadow(p, right_x - tw, y, height, color, s);
}

fn fill_rect(p: &mut [u32], x: i32, y: i32, w: i32, h: i32, color: u32) {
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

fn draw_glow_dot(p: &mut [u32], cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r..=r {
        let y = cy + dy;
        if y < 0 || y >= H {
            continue;
        }
        for dx in -r..=r {
            let x = cx + dx;
            if x < 0 || x >= W || dx * dx + dy * dy > r * r + 1 {
                continue;
            }
            let k = (y * W + x) as usize;
            p[k] = add_color(p[k], color);
        }
    }
}

fn darken_canvas(p: &mut [u32], factor256: i32) {
    for px in p[..(W * H) as usize].iter_mut() {
        *px = scale_color(*px, factor256);
    }
}
// Characters are projected from joint positions in the street frame, before the car pass.
// Capsule silhouettes use a center-depth approximation across each limb.
fn inhabitants(
    w: &World,
    p: &mut [u32],
    depth: &mut [i32],
    slices: &[RoadSlice; NUM_SLICES],
    cs: i64,
    cx: i32,
    cy: i32,
    m: Mat3,
    f: i32,
) {
    let screen = |s: i64, x: i32, y: i32| -> Option<(i32, i32, i32, i32)> {
        let dz = (s - cs) as i32;
        if dz < 145 || dz > 11100 {
            return None;
        }
        let (rx, ry, _, _, _) = sample_road_at_dz(slices, dz)?;
        let v = mat3_vec(m, [rx + x - cx, ry + y - cy, dz]);
        if v[2] < 90 {
            return None;
        }
        let u = 480 + v[0] * f / v[2];
        let j = 270 - v[1] * f / v[2];
        if !(-430..1390).contains(&u) {
            return None;
        }
        Some((u, j, (1 << 26) / v[2], v[2]))
    };
    let m = &w.street.mob;
    let actor = super::street::Walker {
        s: w.player.s,
        x: w.player.x,
        phase: m.stride,
        dir: m.dir,
        look: 0,
        pace: 0,
        down: 0,
        panic: m.running as i32,
    };
    for (i, a) in w
        .street
        .crowd
        .iter()
        .chain(core::iter::once(&actor).filter(|_| m.foot))
        .enumerate()
    {
        let hero = i == 24;
        if a.down > 32 {
            continue;
        }
        let Some((u, v, inv, d)) = screen(a.s, a.x, 0) else {
            continue;
        };
        let dist = (a.s - cs) as i32;
        let rw = (43 * f / d).clamp(1, 82);
        for yy in (v - rw / 6).max(0)..=(v + rw / 6).min(539) {
            for xx in (u - rw).max(0)..=(u + rw).min(959) {
                let k = (yy * 960 + xx) as usize;
                let weight = (xx - u).abs() * 135 / rw + (yy - v).abs() * 620 / rw;
                if weight < 148 && depth[k] < inv + 500 {
                    p[k] = scale_color(p[k], 108 + weight);
                }
            }
        }
        if hero {
            continue;
        }
        let body = [0x8e3926, 0x739bad, 0xd7aa71, 0x42293f, 0xd4c7b0, 0x26726d][a.look];
        let skin = [0xb57455, 0x80482d, 0xbf8163, 0x6e402f, 0xd89f78, 0x9c674e][a.look];
        let dark = 0x151723;
        let denim = [0x1c2131, 0x303442, 0x312225, 0x514444, 0x3d3732, 0x1a1e28][a.look];
        let pos = a.phase;
        let stride = sin14(pos) * (if a.panic > 0 { 44 } else { 30 }) >> 14;
        let rise = (sin14(pos * 2).abs() * 6) >> 14;
        let along = if i % 8 < 3 { a.dir } else { 0 };
        let fall = if hero { 0 } else { w.street.falls[i] };
        let tumble = (a.down * (if fall == 0 { 16 } else { 9 + fall })).min(240) * a.dir;
        let (ct, st) = (cos14(tumble), sin14(tumble));
        let bounce = if a.down == 0 {
            0
        } else {
            (a.down * (21 - a.down)).max(0) * (if fall == 0 { 4 } else { fall }) / 8
        };
        let proj = |x: i32, y: i32| -> (i32, i32) {
            let x2 = (x * ct + y * st) >> 14;
            let y2 = ((y * ct - x * st) >> 14) + bounce;
            (u + x2 * f / d, v - y2 * f / d)
        };
        let mut limb = |x: i32, y: i32, xx: i32, yy: i32, r: i32, c: u32| {
            let (sx, sy) = proj(x, y);
            let (ex, ey) = proj(xx, yy);
            let rad = ((r * f + d / 2) / d).max(1);
            let steps = (ex - sx).abs().max((ey - sy).abs()) / rad.max(2) * 2 + 1;
            let base = lerp_color(c, 0xa17261, (dist / 70).clamp(0, 145));
            let sun = if u < eclipse_screen_x(w.sky_shift) {
                1
            } else {
                -1
            };
            let lit = add_color(base, 0x402113);
            for j in 0..=steps {
                let tx = sx + (ex - sx) * j / steps;
                let ty = sy + (ey - sy) * j / steps;
                for py in (ty - rad).max(0)..=(ty + rad).min(539) {
                    let width = (rad * rad - (py - ty) * (py - ty)).isqrt();
                    for px in (tx - width).max(0)..=(tx + width).min(959) {
                        let k = (py * 960 + px) as usize;
                        if depth[k] <= inv + 35 {
                            let n = (px - tx) * sun * 128 / rad;
                            let g = 224 + (n * 3 >> 3) - (n * n >> 8);
                            p[k] = if n > 91 && rad > 1 {
                                lit
                            } else {
                                scale_color(base, g)
                            };
                            depth[k] = inv;
                        }
                    }
                }
            }
        };
        let y = rise / 2;
        for side in [-1, 1] {
            let hip = side * (10 - along.abs() * 6);
            let foot = along * side * stride + hip + if along == 0 { side * stride / 8 } else { 0 };
            let knee = hip + along * (side * stride / 2 + 7);
            let heel = 7 + if side * cos14(pos) > 0 { rise * 2 } else { 0 };
            limb(hip, 87 + y, knee, 48, 9, denim);
            limb(knee, 48, foot, heel, 6, denim);
            limb(foot, heel, foot + along * 11, heel - 1, 5, dark);
        }
        let lean = if a.panic > 0 { along * 13 } else { 0 };
        let jacket = if a.look % 3 == 1 { dark } else { body };
        limb(0, 91 + y, lean / 2, 118 + y, 14, jacket);
        limb(lean / 2, 119 + y, lean, 135 + y, 17, jacket);
        if along == 0 {
            limb(
                lean,
                103 + y,
                lean,
                136 + y,
                if a.look % 3 == 1 { 7 } else { 2 },
                scale_color(body, 175),
            );
            limb(lean - 12, 138 + y, lean + 11, 138 + y, 4, jacket);
        }
        if a.look == 3 || a.look == 5 {
            limb(
                lean - along * 17,
                102 + y,
                lean - along * 16,
                128 + y,
                10,
                denim,
            );
        }
        limb(lean, 147 + y, lean, 157 + y, 8, skin);
        limb(lean, 160 + y, lean, 166 + y, 11, skin);
        limb(
            lean - along * 4,
            170 + y,
            lean - along * 4,
            173 + y,
            11,
            dark,
        );
        if a.look % 2 == 0 {
            limb(
                lean - along * 10,
                167 + y,
                lean - along * 13,
                146 + y,
                7,
                dark,
            );
        }
        for side in [-1, 1] {
            let shoulder = lean + side * (20 - 12 * along.abs());
            let elbow = shoulder - along * side * stride * 2 / 3;
            limb(shoulder, 137 + y, elbow, 110 + y, 7, jacket);
            let hand = elbow
                + along * (8 - side * stride / 3)
                + if along == 0 { side * stride / 7 } else { 0 };
            limb(
                elbow,
                110 + y,
                hand,
                90 + y
                    + if a.panic > 0 {
                        30
                    } else if along == 0 {
                        side * stride / 4
                    } else {
                        0
                    },
                5,
                skin,
            );
        }
    }
    // Named Sol Averno street contacts standing along the promenade with diegetic curbside rings
    for (ci, c) in w.quests.contacts.iter().enumerate() {
        let Some((u, v, inv, d)) = screen(c.s, c.x, 0) else {
            continue;
        };
        let meta = &super::quests::CONTACTS[ci];
        let dist = (c.s - cs) as i32;
        let is_active =
            w.quests.active_quest != super::quests::QUEST_NONE && w.quests.active_contact == ci;
        let available = c.cooldown == 0;
        let near = (c.s - w.player.s).abs() < 4_200;
        let pulse = 180 + (sin14((w.tick as i32) * 16 + (ci as i32) * 180) * 68 >> 14);

        // Ground contact shadow + subtle diegetic curbside ring on the wet pavement
        let rw = (46 * f / d).clamp(2, 88);
        let ring_rx = (92 * f / d).clamp(4, 152);
        let ring_ry = (ring_rx / 4).max(2);
        let ring_col = if is_active { 0x6ce8e0 } else { 0xf4cc74 };
        for yy in (v - ring_ry).max(0)..=(v + ring_ry).min(539) {
            let dy = yy - v;
            let dy_n = (dy * dy * 256) / (ring_ry * ring_ry);
            for xx in (u - ring_rx).max(0)..=(u + ring_rx).min(959) {
                let k = (yy * 960 + xx) as usize;
                if depth[k] >= inv + 520 {
                    continue;
                }
                let dx = xx - u;
                let sh_w = dx.abs() * 135 / rw + dy.abs() * 620 / rw;
                if sh_w < 148 {
                    p[k] = scale_color(p[k], 106 + sh_w);
                } else if available {
                    let rn = (dx * dx * 256) / (ring_rx * ring_rx) + dy_n;
                    if rn > 168 && rn < 252 {
                        let rim = 256 - ((rn - 210).abs() * 5).min(256);
                        let glow = (rim * pulse) >> 10;
                        p[k] = add_color(p[k], scale_color(ring_col, glow));
                    }
                }
            }
        }

        // Character silhouette facing the boulevard with wardrobe, horns (Vex-Null), and held prop
        let face = if c.x > 0 { -1 } else { 1 };
        let breath = (sin14((w.tick as i32) * 11 + (ci as i32) * 137) * 3) >> 14;
        let wave = if near && available {
            (sin14((w.tick as i32) * 26) * 14) >> 14
        } else {
            0
        };
        let dark = 0x161720;
        let coat = meta.coat_rgb;
        let accent = meta.accent_rgb;
        let skin = meta.skin_rgb;
        let sun = if u < eclipse_screen_x(w.sky_shift) {
            1
        } else {
            -1
        };

        let mut seg = |x0: i32, y0: i32, x1: i32, y1: i32, r: i32, col: u32| {
            let sx = u + x0 * f / d;
            let sy = v - y0 * f / d;
            let ex = u + x1 * f / d;
            let ey = v - y1 * f / d;
            let rad = ((r * f + d / 2) / d).max(1);
            let steps = (ex - sx).abs().max((ey - sy).abs()) / rad.max(2) * 2 + 1;
            let base = lerp_color(col, 0xa17261, (dist / 75).clamp(0, 140));
            let lit = add_color(base, 0x3e2214);
            for j in 0..=steps {
                let tx = sx + (ex - sx) * j / steps;
                let ty = sy + (ey - sy) * j / steps;
                for py in (ty - rad).max(0)..=(ty + rad).min(539) {
                    let width = (rad * rad - (py - ty) * (py - ty)).isqrt();
                    for px in (tx - width).max(0)..=(tx + width).min(959) {
                        let k = (py * 960 + px) as usize;
                        if depth[k] <= inv + 40 {
                            let n = (px - tx) * sun * 128 / rad;
                            let g = 224 + (n * 3 >> 3) - (n * n >> 8);
                            p[k] = if n > 91 && rad > 1 {
                                lit
                            } else {
                                scale_color(base, g)
                            };
                            depth[k] = inv;
                        }
                    }
                }
            }
        };

        // Grounded legs & tailored coat torso
        seg(-9, 86, -10, 44, 8, dark);
        seg(-10, 44, -11, 6, 6, dark);
        seg(9, 86, 10, 44, 8, dark);
        seg(10, 44, 11, 6, 6, dark);
        seg(0, 88 + breath, 0, 120 + breath, 15, coat);
        seg(0, 118 + breath, 0, 138 + breath, 18, coat);
        // Lapel / sash accent
        seg(face * 4, 102 + breath, face * 4, 138 + breath, 5, accent);
        seg(-14, 139 + breath, 14, 139 + breath, 4, accent);
        // Neck, head & hair
        seg(0, 147 + breath, 0, 157 + breath, 8, skin);
        seg(0, 160 + breath, 0, 167 + breath, 11, skin);
        seg(-face * 3, 171 + breath, -face * 3, 175 + breath, 11, dark);
        // Off-duty Chaos Demon curved horns for Vex-Null
        if meta.has_horns {
            seg(-9, 173 + breath, -19, 192 + breath, 3, 0x26141a);
            seg(-19, 192 + breath, -14, 200 + breath, 2, 0xc83830);
            seg(9, 173 + breath, 19, 192 + breath, 3, 0x26141a);
            seg(19, 192 + breath, 14, 200 + breath, 2, 0xc83830);
        }
        // Back arm relaxed, curb-facing arm waves calmly when player nears or holds signature prop
        let back_s = -face * 20;
        seg(
            back_s,
            136 + breath,
            back_s - face * 3,
            108 + breath,
            7,
            coat,
        );
        seg(
            back_s - face * 3,
            108 + breath,
            back_s - face * 2,
            88 + breath,
            5,
            skin,
        );

        let front_s = face * 20;
        let hand_x = front_s + face * (if near && available { 16 } else { 8 });
        let hand_y = if near && available {
            150 + breath + wave
        } else {
            116 + breath
        };
        seg(
            front_s,
            136 + breath,
            front_s + face * 10,
            118 + breath,
            7,
            coat,
        );
        seg(front_s + face * 10, 118 + breath, hand_x, hand_y, 5, skin);

        // Signature handheld prop
        match meta.prop_kind {
            0 => {
                // Vespera's steaming gold-rimmed espresso cup
                seg(hand_x, hand_y + 6, hand_x, hand_y + 16, 6, 0xf2ca7a);
                seg(hand_x, hand_y + 18, hand_x, hand_y + 20, 4, 0x3b2218);
            }
            1 => {
                // Barnaby's brass notary ledger
                seg(
                    hand_x,
                    hand_y - 4,
                    hand_x + face * 6,
                    hand_y + 14,
                    7,
                    0xd8a84e,
                );
            }
            2 => {
                // Vex-Null's crimson-edged ACR audit slate
                seg(
                    hand_x,
                    hand_y - 2,
                    hand_x + face * 7,
                    hand_y + 15,
                    7,
                    0x201c28,
                );
                seg(
                    hand_x + face * 3,
                    hand_y + 6,
                    hand_x + face * 4,
                    hand_y + 11,
                    3,
                    0xe84238,
                );
            }
            3 => {
                // Rocco's golden key fob
                seg(
                    hand_x + face * 2,
                    hand_y - 10,
                    hand_x + face * 2,
                    hand_y - 2,
                    4,
                    0xf6d87a,
                );
            }
            _ => {
                // Sable's rangefinder camera & bright glass lens
                seg(
                    hand_x,
                    hand_y + 4,
                    hand_x + face * 8,
                    hand_y + 4,
                    6,
                    0x22242e,
                );
                seg(
                    hand_x + face * 11,
                    hand_y + 4,
                    hand_x + face * 12,
                    hand_y + 4,
                    3,
                    0xdce8f4,
                );
            }
        }

        // Restrained diegetic diamond glint above available contacts at mid-distance (22..70 m)
        if available && d > 1_600 && d < 7_200 {
            let bob = (sin14((w.tick as i32) * 18 + (ci as i32) * 140) * 6) >> 14;
            let by = v - (212 + bob) * f / d;
            let br = (28 * f / d).clamp(2, 5);
            let bcol = if is_active { 0x7ef2ea } else { 0xffe08a };
            for dy in -br..=br {
                let yy = by + dy;
                if !(0..540).contains(&yy) {
                    continue;
                }
                let span = br - dy.abs();
                for dx in -span..=span {
                    let xx = u + dx;
                    if !(0..960).contains(&xx) {
                        continue;
                    }
                    let k = (yy * 960 + xx) as usize;
                    if depth[k] <= inv + 60 {
                        p[k] = lerp_color(p[k], bcol, 200);
                    }
                }
            }
        }
    }

    // Diegetic Valet Dock drop-off zone for Vespera's "Scalding Pour" delivery
    if w.quests.has_drop_zone() {
        if let Some((u, v, inv, d)) = screen(w.quests.drop_s, w.quests.drop_x, 0) {
            let rx = (155 * f / d).clamp(6, 230);
            let ry = (rx / 4).max(2);
            let pulse = 185 + (sin14((w.tick as i32) * 24) * 65 >> 14);
            // Grounded golden pullover ring + wet-asphalt glow
            for yy in (v - ry).max(0)..=(v + ry).min(539) {
                let dy = yy - v;
                let dy_n = (dy * dy * 256) / (ry * ry);
                for xx in (u - rx).max(0)..=(u + rx).min(959) {
                    let k = (yy * 960 + xx) as usize;
                    if depth[k] >= inv + 600 {
                        continue;
                    }
                    let dx = xx - u;
                    let rn = (dx * dx * 256) / (rx * rx) + dy_n;
                    if rn < 256 {
                        let rim = if rn > 165 {
                            256 - ((rn - 212).abs() * 5).min(256)
                        } else {
                            64
                        };
                        let glow = (rim * pulse) >> 9;
                        p[k] = add_color(p[k], scale_color(0xffd46e, glow));
                    }
                }
            }
            // Soft translucent rising light shimmer fading cleanly into the dusk air
            let veil_h = (250 * f / d).clamp(8, 165);
            let veil_w = (rx * 2 / 3).max(2);
            for dy in 1..=veil_h {
                let yy = v - dy;
                if !(0..540).contains(&yy) {
                    continue;
                }
                let fade = ((veil_h - dy) * 70) / veil_h;
                let half = (veil_w * (veil_h - dy / 3)) / veil_h.max(1);
                for xx in (u - half).max(0)..=(u + half).min(959) {
                    let k = (yy * 960 + xx) as usize;
                    if depth[k] > inv + 60 {
                        continue;
                    }
                    let edge = 256 - ((xx - u).abs() * 256) / half.max(1);
                    let g = (fade * edge) >> 8;
                    if g > 4 {
                        p[k] = add_color(p[k], scale_color(0xffd27a, g));
                    }
                }
            }
        }
    }

    for a in &w.street.fire {
        if a.life == 0 {
            continue;
        }
        for n in (0..12).rev() {
            let Some((u, v, inv, d)) = screen(a.s - n * 34, a.x, a.y) else {
                continue;
            };
            let radius = ((36 - n as i32 * 2) * f / d).clamp(2, 65);
            for j in (v - radius).max(0)..=(v + radius).min(539) {
                for x in (u - radius).max(0)..=(u + radius).min(959) {
                    let k = (j * 960 + x) as usize;
                    if inv < depth[k] {
                        continue;
                    }
                    let r2 = ((x - u) * (x - u) + (j - v) * (j - v)) * 256 / (radius * radius);
                    if r2 < 256 {
                        let energy = ((256 - r2) * (256 - r2) >> 8) * (13 - n as i32) / 13;
                        p[k] = add_color(
                            p[k],
                            rgb(energy * 2, energy * energy / 180, energy * energy / 350),
                        );
                    }
                }
            }
        }
    }
}

fn reflected(p: &mut [u32], z: &[i32], pos: [i32; 3], f: i32, tick: u32, strength: i32) {
    let d = pos[2];
    if d < 300 {
        return;
    }
    let x0 = 480 + pos[0] * f / d;
    let y0 = 270 - pos[1] * f / d;
    let w = 112 * f / d;
    let h = (145 * f / d).max(1);
    let inv = (1 << 26) / d;
    for dy in 1..h {
        let y = y0 + dy;
        if !(0..540).contains(&y) {
            continue;
        }
        for x in (x0 - w).max(0)..(x0 + w).min(960) {
            let k = (y * 960 + x) as usize;
            let rough = art::wet(x, y + (tick >> 2) as i32) - 128;
            let src_y = y0 - dy + rough / 12;
            if !(0..540).contains(&src_y) {
                continue;
            }
            let src = (src_y * 960 + (x + rough / 22).clamp(0, 959)) as usize;
            if (z[src] - inv).abs() > inv / 3 || z[k] < inv * 9 / 10 {
                continue;
            }
            let weight = (strength + rough / 3) * (h - dy) / h;
            p[k] = lerp_color(p[k], p[src], weight);
        }
    }
}

fn pilot(
    target: &mut Target<'_>,
    cache: &mut [Cached],
    counts: &mut Counts,
    m: &super::street::Mobility,
    origin: [i32; 3],
    heading: Mat3,
    cam_mat: Mat3,
    fog_col: u32,
) {
    use super::math::mat3_roll;
    let wave = if m.moving { cos14(m.stride) } else { 0 };
    let twist = if m.moving { wave * 19 / 16384 } else { 24 };
    let frame = mat3_mul(cam_mat, heading);
    let mut piece = |id: usize, local: [i32; 3], basis: Mat3, mat: usize| {
        let v = mat3_vec(heading, local);
        let at = mat3_vec(
            cam_mat,
            [origin[0] + v[0], origin[1] + v[1], origin[2] + v[2]],
        );
        target.draw_posed(
            &get_mesh(id),
            at,
            mat3_mul(frame, basis),
            256,
            &art::material(mat),
            fog_col,
            0,
            cache,
            counts,
        );
    };
    let h = super::motion::hip(m.stride, m.running, m.moving);
    let lean = if m.running { 31 } else { 8 };
    let bank = if m.moving {
        sin14(m.stride) * 6 / 16384
    } else {
        -6
    };
    let torso = mat3_mul(mat3_roll(bank), mat3_mul(mat3_yaw(twist), mat3_pitch(lean)));
    let root = [0, h, 0];
    for (id, mat) in [(33, 12), (46, 13), (47, 16), (43, 15), (53, 14)] {
        piece(id, root, torso, mat);
    }
    let plus = |a: [i32; 3], b: [i32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
    let neck = plus(root, mat3_vec(torso, [0, 56, 1]));
    for (id, mat) in [(38, 14), (48, 14), (49, 4), (39, 2)] {
        piece(id, neck, mat3_pitch(6), mat);
    }
    // Separate material for small running lights on the spine.
    piece(54, root, torso, 7);
    for d in [-1, 1] {
        let leg = super::motion::gait(m.stride, m.running, m.moving, d, h);
        let hip = [d * 10, h, 0];
        // The resting stance supports the upper body over separated feet.
        let spread = if m.moving {
            0
        } else {
            if d == 1 {
                10
            } else {
                6
            }
        };
        let mut knee = plus(hip, leg.knee);
        knee[0] += d * (spread / 2);
        let foot = [d * (10 + spread), leg.y, leg.reach + 5];
        let toe = mat3_yaw(d * if m.moving { 6 } else { 28 });
        piece(
            34,
            hip,
            mat3_mul(mat3_roll(-d * spread * 2), mat3_pitch(leg.a)),
            15,
        );
        piece(
            35,
            knee,
            mat3_mul(mat3_roll(-d * spread * 2), mat3_pitch(leg.b)),
            16,
        );
        piece(51, knee, mat3_pitch(leg.b), 14);
        piece(40, foot, toe, 16);
        piece(55, foot, toe, 4);
        let forward = d == 1 && (m.armed || m.swing > 5);
        let swing = wave * d * if m.running { 88 } else { 54 } / 16384;
        let upper = if forward {
            -206
        } else if m.moving {
            32 - swing
        } else {
            30 + d * 22
        };
        let lower = if forward {
            -259
        } else {
            upper - if m.running { 176 } else { 93 + d * 6 }
        };
        let shoulder = plus(root, mat3_vec(torso, [d * 24, 46, 0]));
        let humerus = mat3_mul(
            mat3_roll(if forward { 0 } else { -d * 39 }),
            mat3_pitch(upper),
        );
        let radius = mat3_mul(
            mat3_roll(d * if forward { 0 } else { 23 }),
            mat3_pitch(lower),
        );
        let elbow = plus(shoulder, mat3_vec(humerus, [0, -29, 0]));
        let wrist = plus(elbow, mat3_vec(radius, [0, -29, 0]));
        piece(36, shoulder, humerus, 13);
        piece(44, shoulder, humerus, 12);
        piece(52, shoulder, humerus, 16);
        piece(45, elbow, radius, 14);
        piece(37, elbow, radius, 13);
        piece(50, wrist, radius, if m.armed && d == 1 { 7 } else { 4 });
    }
}

include!("sol_avenues.rs");

include!("sol_reception.rs");
