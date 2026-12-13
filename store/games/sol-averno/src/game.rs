//! Sol Averno — Native Heliograph 3D driving game for PCP-OS.
//! Integration ABI: `selftest`, `init`, `step`, `render`, `telemetry`.

#[path = "sol_buildings.rs"]
pub(crate) mod buildings;
#[path = "sol_chassis.rs"]
mod chassis;
#[path = "sol_cinema.rs"]
mod cinema;
#[path = "sol_city.rs"]
mod city;
#[path = "sol_demons.rs"]
mod demons;
#[path = "sol_hud.rs"]
mod hud;
#[path = "sol_impact.rs"]
mod impact;
#[path = "sol_inferno.rs"]
mod inferno;
#[path = "sol_island.rs"]
pub(crate) mod island;
#[path = "sol_math.rs"]
mod math;
#[path = "sol_meshes.rs"]
mod meshes;
#[path = "sol_physics.rs"]
mod physics;
#[path = "sol_quests.rs"]
mod quests;
#[path = "sol_render.rs"]
mod render;
#[path = "sol_street.rs"]
mod street;
#[path = "sol_world.rs"]
mod world;

use crate::raster::{Cached, Counts, Instance, Mesh, Target};
use math::{isqrt64, mat3_object, mat3_vec, normalize_i8};
use meshes::{
    ensure_cooked, get_mesh, get_span, mat_obsidian_gold, pool_usage, signed_volume_6x,
    MAX_MESH_VERTS, MAX_POOL_TRIS, MAX_POOL_VERTS, MESH_COUNT, MESH_HERO_BODY,
};
use physics::{
    step_world, IN_ACCEL, IN_BRAKE, IN_E, IN_ENTER, IN_LEFT, IN_P, IN_R, IN_SHIFT, IN_SPACE,
};
use world::{World, MODE_DRIVING, MODE_PAUSED, MODE_TITLE};

static mut WORLD: World = World::new();

// Tiny 64x64 static scratch tile used solely inside `selftest()` (no stack bloat, no host FB).
const TEST_W: i32 = 64;
const TEST_H: i32 = 64;
static mut TEST_COLOR: [u32; (TEST_W * TEST_H) as usize] = [0; (TEST_W * TEST_H) as usize];
static mut TEST_DEPTH: [i32; (TEST_W * TEST_H) as usize] = [0; (TEST_W * TEST_H) as usize];
static mut TEST_CACHE: [Cached; MAX_MESH_VERTS] = [Cached::ZERO; MAX_MESH_VERTS];

/// Full reset into Title Showcase state.
pub fn lap_keys() -> &'static [(u32, usize)] {
    city::LAP
}
pub fn accepts_axes() -> bool {
    let w = unsafe { &*(&raw const WORLD) };
    w.mode == MODE_DRIVING && !w.street.mob.foot && !w.settings && !w.city.map
}
pub fn analog(steer: i32, gas: i32, brake: i32) {
    unsafe {
        (*(&raw mut WORLD)).city.analog = chassis::Input {
            steer,
            gas,
            brake,
            hand: false,
        };
    }
}
pub fn init() {
    ensure_cooked();
    unsafe {
        let w = &mut *(&raw mut WORLD);
        *w = World::new();
    }
}

/// Fixed 30 Hz simulation step.
pub fn step(held: u32, pressed: u32) {
    unsafe {
        let w = &mut *(&raw mut WORLD);
        step_world(w, held, pressed);
    }
}

/// Pure read-only 960x540 frame render (clears depth buffer).
pub fn render(p: &mut [u32], depth: &mut [i32], sound: &mut motor::Motor) {
    unsafe {
        let w = &*(&raw const WORLD);
        render::render_frame(w, p, depth, sound);
    }
}

/// Returns `[mode_enum, speed_kmh, score, collision_count]`.
pub fn telemetry() -> [i32; 4] {
    unsafe {
        let w = &*(&raw const WORLD);
        let speed = if w.mode == MODE_TITLE {
            0
        } else {
            w.player.speed_kmh()
        };
        [w.mode, speed, w.score, w.collisions]
    }
}

/// Deterministic, fault-oriented headless self-test suite.
/// Returns `0` on full pass, or a distinct non-zero failure code (`1..=16`).
pub fn selftest() -> i32 {
    if !demons::test() {
        return 601;
    }
    crate::log(b"SOL DEMON REVIEW PASS\n");
    let hc = hud::selftest();
    if hc != 0 {
        return 300 + hc;
    }
    let c = cinema::selftest();
    if c != 0 {
        return 200 + c;
    }
    ensure_cooked();

    if !mesh_census() {
        return 670;
    }
    // 1. Positive control: every cooked mesh validates, fits cache, and has triangles.
    for id in 0..MESH_COUNT {
        let span = get_span(id);
        let m = get_mesh(id);
        if !m.validate() || m.triangles() == 0 || span.v_count == 0 || span.v_count > MAX_MESH_VERTS
        {
            return 1;
        }
    }

    // 2. Negative control (QA §5.3): validator MUST reject an intentionally corrupt mesh.
    {
        let bad_v: [u8; 9] = [0, 0, 0, 0, 100, 0, 0, 127, 0];
        let bad_i: [u8; 6] = [0, 0, 1, 0, 0, 0]; // index 1 out of bounds for 1 vertex
        let bad_mesh = Mesh {
            vertices: &bad_v,
            indices: &bad_i,
            radius: 200,
        };
        if bad_mesh.validate() {
            return 2;
        }
    }

    // 3. Winding & topology check: every closed lofted/beveled shell has strictly positive volume.
    for id in 0..MESH_COUNT {
        let span = get_span(id);
        if span.closed_shell {
            let m = get_mesh(id);
            if signed_volume_6x(&m) <= 0 {
                return 3;
            }
        }
    }

    // 4. Static pool budget check: no silent vertex or triangle truncation.
    let (v_used, t_used) = pool_usage();
    if v_used == 0 || t_used == 0 || v_used >= MAX_POOL_VERTS || t_used >= MAX_POOL_TRIS {
        return 4;
    }

    // 5. Fixed-point math & 3x3 basis orthogonality check.
    if isqrt64(0) != 0 || isqrt64(144) != 12 || isqrt64(1_000_000) != 1000 || isqrt64(-9) != 0 {
        return 5;
    }
    let n = normalize_i8(300, 400, 0);
    let n2 = i32::from(n[0]) * i32::from(n[0])
        + i32::from(n[1]) * i32::from(n[1])
        + i32::from(n[2]) * i32::from(n[2]);
    if n2 < 15_500 || n2 > 16_400 {
        return 5;
    }
    let basis = mat3_object(137, 29, -19);
    let v_rot = mat3_vec(basis, [1000, 0, 0]);
    let r2 = i64::from(v_rot[0]) * i64::from(v_rot[0])
        + i64::from(v_rot[1]) * i64::from(v_rot[1])
        + i64::from(v_rot[2]) * i64::from(v_rot[2]);
    if r2 < 960_000 || r2 > 1_040_000 {
        return 5;
    }

    // 6. Headless Heliograph rasterizer positive & negative controls on 64x64 scratch tile.
    unsafe {
        let col = &mut *(&raw mut TEST_COLOR);
        let z = &mut *(&raw mut TEST_DEPTH);
        let cache = &mut *(&raw mut TEST_CACHE);
        let hero = get_mesh(MESH_HERO_BODY);
        let mat = mat_obsidian_gold();

        // 6a. Positive control: Target::draw renders hero body with nonzero covered writes.
        col.fill(0);
        z.fill(0);
        let mut c1 = Counts::default();
        Target::new(col, z, TEST_W, TEST_H, 64).draw(
            &hero,
            Instance {
                pos: [0, -35, 720],
                yaw: 380,
                tilt: -30,
                scale: 1024,
            },
            &mat,
            cache,
            &mut c1,
        );
        if c1.writes < 25 || c1.culled != 0 {
            return 6;
        }

        // 6b. Positive control: Target::draw_posed with 3-axis basis + dusk fog.
        col.fill(0);
        z.fill(0);
        let mut c2 = Counts::default();
        Target::new(col, z, TEST_W, TEST_H, 64).draw_posed(
            &hero,
            [0, -35, 720],
            basis,
            1024,
            &mat,
            0x2c1626,
            128,
            cache,
            &mut c2,
        );
        if c2.writes < 25 {
            return 7;
        }

        // 6c. Negative control: far offscreen & behind-camera draws must cull cleanly with 0 writes.
        col.fill(0);
        z.fill(0);
        let mut c3 = Counts::default();
        let mut t = Target::new(col, z, TEST_W, TEST_H, 64);
        t.draw(
            &hero,
            Instance {
                pos: [12_000, 0, 720],
                yaw: 0,
                tilt: 0,
                scale: 1024,
            },
            &mat,
            cache,
            &mut c3,
        );
        t.draw_posed(&hero, [0, 0, -600], basis, 1024, &mat, 0, 0, cache, &mut c3);
        if c3.writes != 0 || c3.culled != (hero.triangles() as u32) * 2 {
            return 8;
        }
    }

    // Launch all five options from the showroom. Each must step the same physical chassis.
    init();
    if telemetry() != [MODE_TITLE, 0, 0, 0] {
        return 9;
    }
    for opt in 0..5 {
        init();
        step(0, IN_E);
        for _ in 0..opt {
            step(0, physics::IN_RIGHT);
        }
        step(0, IN_ENTER);
        for _ in 0..55 {
            step(IN_ACCEL, 0);
        }
        let w = unsafe { &*(&raw const WORLD) };
        if w.contract != city::CITY
            || w.city.tour != (4 + opt) % 5
            || w.mode != MODE_DRIVING
            || !(8500..10000).contains(&w.city.car.body.speed())
            || w.score != 0
            || w.player.boosting
            || w.collisions != 0
        {
            return 10 + opt as i32;
        }
    }
    init();
    step(0, IN_ENTER);
    for _ in 0..65 {
        step(IN_ACCEL, 0);
    }
    for _ in 0..42 {
        step(IN_BRAKE, 0);
    }
    let w = unsafe { &*(&raw const WORLD) };
    if w.city.car.body.speed() != 0 || w.player.s != 4767 || w.city.car.reverse {
        return 18;
    }
    crate::log(b"SOL VEHICLE PASS 120 Hz, five drives, full stop\n");

    // Pause freezes simulation; unpause restores MODE_DRIVING; R cleanly resets
    step(0, IN_P);
    if telemetry()[0] != MODE_PAUSED {
        return 15;
    }
    let s_paused = unsafe { (&*(&raw const WORLD)).player.s };
    for _ in 0..10 {
        step(IN_ACCEL, 0);
    }
    if unsafe { (&*(&raw const WORLD)).player.s } != s_paused {
        return 15;
    }
    step(0, IN_P);
    if telemetry()[0] != MODE_DRIVING {
        return 15;
    }
    step(0, IN_R);
    if telemetry() != [MODE_DRIVING, 0, 0, 0] {
        return 15;
    }

    // 8. Determinism check: identical input sequence from fresh init yields bit-identical state.
    let run_script = || -> ([i32; 4], i64, i32, i32) {
        init();
        step(0, IN_ENTER);
        for t in 0..90 {
            let held = if t < 40 {
                IN_ACCEL
            } else if t < 62 {
                IN_ACCEL | IN_LEFT | IN_SPACE
            } else {
                IN_ACCEL | IN_SHIFT
            };
            step(held, 0);
        }
        unsafe {
            let w = &*(&raw const WORLD);
            (telemetry(), w.player.s, w.player.x, w.player.boost)
        }
    };
    let r1 = run_script();
    let r2 = run_script();
    if r1 != r2 {
        return 16;
    }

    // A held Shift is inert in a vehicle. A handbrake cannot grant speed.
    for mask in [0, IN_SHIFT] {
        init();
        step(0, IN_ENTER);
        for _ in 0..65 {
            step(IN_ACCEL | mask, 0);
        }
        let w = unsafe { &*(&raw const WORLD) };
        if w.player.s != 4029 || w.city.car.body.speed() != 11090 || w.player.boosting {
            return 19;
        }
    }
    if !motion::check() {
        return 571;
    }
    crate::log(b"SOL MOTION PASS\n");
    let street_test = unsafe { street::check(&mut *(&raw mut WORLD)) };
    if street_test != 0 {
        return 500 + street_test;
    }
    if !unsafe { street::foot_check(&mut *(&raw mut WORLD)) } {
        return 550;
    }
    crate::log(b"SOL FOOT PASS\n");
    crate::log(b"SOL STREET PASS\n");
    let impact_test = unsafe { impact::tests(&mut *(&raw mut WORLD)) };
    if impact_test != 0 {
        return 700 + impact_test;
    }
    let quest_test = unsafe { quests::check(&mut *(&raw mut WORLD)) };
    if quest_test != 0 {
        return 620 + quest_test;
    }
    crate::log(b"SOL QUESTS PASS\n");
    let city_test = unsafe { city::tests(&mut *(&raw mut WORLD)) };
    if city_test != 0 {
        return 800 + city_test;
    }
    crate::log(b"SOL CITY PASS\n");
    if !unsafe { buildings::checks(&mut *(&raw mut WORLD)) } {
        return 852;
    }
    crate::log(b"SOL SPIRE PASS 31 buildings 1 lobby\n");
    if !unsafe { inferno::checks(&mut *(&raw mut WORLD)) } {
        return 855;
    }
    crate::log(b"SOL COUNCIL PASS 4 stations 9 circles 1 council\n");
    // Leave game cleanly initialized for host
    init();
    0
}

pub fn panel() -> bool {
    unsafe {
        let w = &*(&raw const WORLD);
        w.settings || (w.contract == city::CITY && w.mode == MODE_DRIVING && w.city.map)
    }
}
pub fn device(pad: bool) {
    unsafe {
        (*(&raw mut WORLD)).pad = pad;
    }
}
pub fn street_status() -> [i32; 4] {
    let a = unsafe { &(&*(&raw const WORLD)).street };
    [a.sent, a.hit, a.struck, a.wreck]
}

#[path = "sol_motion.rs"]
mod motion;
#[path = "sol_motor.rs"]
pub mod motor;

pub fn contact_state() -> i32 {
    let w = unsafe { &*(&raw const WORLD) };
    if w.mode != MODE_DRIVING || w.settings {
        return 0;
    }
    if w.quests.active_quest != 0 {
        return 2;
    }
    if quests::nearby_contact(w).is_some() {
        1
    } else {
        0
    }
}

// Count instances, not just unique assets. Counts precede culling, clipping or rasterization.
fn mesh_census() -> bool {
    fn row(name: &[u8], ids: &[usize]) -> (usize, usize) {
        let (mut v, mut t) = (0, 0);
        for &i in ids {
            let span = get_span(i);
            v += span.v_count;
            t += span.t_count;
        }
        crate::metric(name, v as i64);
        crate::metric(b" triangles ", t as i64);
        crate::log(b"\n");
        (v, t)
    }
    let pilot = row(
        b"SOL PILOT vertices ",
        &[
            33, 46, 47, 43, 53, 38, 48, 49, 39, 54, 34, 35, 51, 40, 55, 36, 44, 52, 45, 37, 50, 34,
            35, 51, 40, 55, 36, 44, 52, 45, 37, 50,
        ],
    );
    let coupe = row(
        b"SOL COUPE vertices ",
        &[0, 1, 2, 3, 4, 5, 6, 8, 9, 8, 9, 8, 9, 8, 9],
    );
    let person = row(
        b"SOL LOCAL vertices ",
        &[
            56, 57, 58, 66, 67, 60, 61, 62, 63, 64, 65, 60, 61, 62, 63, 64, 65,
        ],
    );
    row(b"SOL GARGOYLE vertices ", &[87, 88, 89, 90, 91]);
    row(b"SOL IMP vertices ", &[92, 93, 94]);
    let (v, t) = pool_usage();
    crate::metric(b"SOL POOL vertices ", v as i64);
    crate::metric(b" triangles ", t as i64);
    crate::metric(
        b" max-piece ",
        (0..MESH_COUNT)
            .map(|i| get_span(i).v_count)
            .max()
            .unwrap_or(0) as i64,
    );
    crate::log(b"\n");
    // Deliberate changes should revise these regression references after visual review.
    person == (1792, 2476) && pilot == (10000, 14040) && coupe == (7206, 8348)
}

// Deterministic comparison frames. Both staged views and input-driven replays. See the verification notes.
pub fn plate(i: usize) {
    let w = unsafe { &mut *(&raw mut WORLD) };
    *w = World::new();
    if i == 0 {
        return;
    }
    step_world(w, 0, 32);
    match i {
        1 => {}
        2 => {
            step_world(w, 0, 131072);
            step_world(w, 0, 512);
            step_world(w, 0, 512);
        }
        3 => city::witness(w, true, 229),
        4 => city::witness(w, false, 306),
        5 => city::witness(w, false, 782),
        6 => {
            city::witness(w, false, 108);
            for _ in 0..14 {
                step_world(w, 2, 0);
            }
        }
        10..=12 => {
            city::witness(w, false, 108);
            for _ in 0..14 {
                step_world(w, 2, 0);
            }
            for _ in 0..[24, 66, 80][i - 10] {
                step_world(w, 260, 0);
            }
            if i == 12 {
                for _ in 0..28 {
                    step_world(w, 1, 0);
                }
            }
        }
        19 => {
            step_world(w, 0, 131072);
            step_world(w, 0, 4096);
            step_world(w, 0, 256);
        }
        13 | 14 => {
            step_world(w, 0, 131072);
            if i == 14 {
                for _ in 0..9 {
                    step_world(w, 0, 256);
                }
            }
        }
        15 | 16 | 17 | 18 => {
            let (x, z, yaw) = match i {
                15 => (4100, 9950, 0),
                16 | 17 => (-81800, 79585, 0),
                _ => (-35300, 8800, 0),
            };
            w.player.x = x;
            w.player.s = z;
            w.city.yaw = yaw;
            w.city.camera = yaw;
            w.street.mob.foot = i != 18;
            w.sky_shift = yaw * 1920 / 1024 - 35;
            if i == 17 {
                w.city.docket.seals = 15;
                step_world(w, 0, 512);
                for _ in 0..140 {
                    step_world(w, 0, 0);
                }
            }
        }
        7..=9 => {
            let (x, z, yaw) = [(39800, 0, 256), (-10000, -56000, 768), (-35300, 9100, 995)][i - 7];
            w.player.x = x;
            w.player.s = z;
            w.city.camera = yaw;
            w.city.yaw = yaw;
            w.sky_shift = (yaw * 1920 / 1024 - 35).rem_euclid(1920);
        }
        _ => {}
    }
}
