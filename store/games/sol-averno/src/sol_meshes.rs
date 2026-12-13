//! Procedural 3D sculpted meshes and custom 128x128 matcaps for Sol Averno.
//! All geometry is authored in pure integer fixed-point math into static buffers (no_std, no alloc).
//! Outward triangle winding follows Heliograph's rule: `(B - A) x (C - A)` points outward.

use super::math::{clamp_i32, cos14, cross_i64, isqrt32, isqrt64, normalize_i8, sin14};
use crate::raster::{Material, Mesh};

pub const MAX_POOL_VERTS: usize = 26_000;
pub const MAX_POOL_TRIS: usize = 31_000;
pub const MAX_MESH_VERTS: usize = 1088;

static mut V_POOL: [u8; MAX_POOL_VERTS * 9] = [0; MAX_POOL_VERTS * 9];
static mut I_POOL: [u8; MAX_POOL_TRIS * 6] = [0; MAX_POOL_TRIS * 6];

// Temporary normal accumulators used strictly during one-time cooking (kept in static to spare stack).
static mut N_ACC_X: [i64; MAX_MESH_VERTS] = [0; MAX_MESH_VERTS];
static mut N_ACC_Y: [i64; MAX_MESH_VERTS] = [0; MAX_MESH_VERTS];
static mut N_ACC_Z: [i64; MAX_MESH_VERTS] = [0; MAX_MESH_VERTS];

// Custom 128x128x4 matcaps (little-endian 0x00RRGGBB -> [B, G, R, 0]).
static mut MATCAP_PALM: [u8; 128 * 128 * 4] = [0; 128 * 128 * 4];
static mut MATCAP_OBSIDIAN_GOLD: [u8; 128 * 128 * 4] = [0; 128 * 128 * 4];
static mut MATCAP_PLASMA: [u8; 128 * 128 * 4] = [0; 128 * 128 * 4];

#[derive(Clone, Copy)]
pub struct MeshSpan {
    pub v_start: usize,
    pub v_count: usize,
    pub i_start: usize,
    pub t_count: usize,
    pub radius: i32,
    pub closed_shell: bool,
}

impl MeshSpan {
    pub const EMPTY: Self = Self {
        v_start: 0,
        v_count: 0,
        i_start: 0,
        t_count: 0,
        radius: 1,
        closed_shell: false,
    };

    pub fn mesh(&self) -> Mesh<'static> {
        unsafe {
            let v_all = &*(&raw const V_POOL);
            let i_all = &*(&raw const I_POOL);
            Mesh {
                vertices: &v_all[self.v_start * 9..(self.v_start + self.v_count) * 9],
                indices: &i_all[self.i_start * 6..(self.i_start + self.t_count) * 6],
                radius: self.radius,
            }
        }
    }
}

pub const MESH_HERO_BODY: usize = 0;
pub const MESH_HERO_GLASS: usize = 1;
pub const MESH_HERO_TRIM: usize = 2;
pub const MESH_HERO_WING: usize = 3;
pub const MESH_HERO_HEADLIGHTS: usize = 4;
pub const MESH_HERO_TAILLIGHTS: usize = 5;
pub const MESH_HERO_EXHAUST: usize = 6;
pub const MESH_EXHAUST_PLUME: usize = 7;
pub const MESH_WHEEL_TIRE: usize = 8;
pub const MESH_WHEEL_RIM: usize = 9;

pub const MESH_COUPE_BODY: usize = 10;
pub const MESH_COUPE_GLASS: usize = 11;
pub const MESH_COUPE_LIGHTS_F: usize = 12;
pub const MESH_COUPE_LIGHTS_R: usize = 13;

pub const MESH_SUV_BODY: usize = 14;
pub const MESH_SUV_GLASS: usize = 15;
pub const MESH_SUV_LIGHTS_F: usize = 16;
pub const MESH_SUV_LIGHTS_R: usize = 17;

pub const MESH_COP_BODY: usize = 18;
pub const MESH_COP_TRIM: usize = 19;
pub const MESH_COP_BAR_L: usize = 20;
pub const MESH_COP_BAR_R: usize = 21;

pub const MESH_ARCH_BODY: usize = 22;
pub const MESH_ARCH_GOLD: usize = 23;
pub const MESH_ARCH_GLOW: usize = 24;

pub const MESH_PALM_TRUNK: usize = 25;
pub const MESH_PALM_FRONDS: usize = 26;

pub const MESH_PYLON_BODY: usize = 27;
pub const MESH_PYLON_GLOW: usize = 28;

pub const MESH_RAMP_BODY: usize = 29;
pub const MESH_RAMP_GLOW: usize = 30;

pub const MESH_GATE_BODY: usize = 31;
pub const MESH_GATE_GLOW: usize = 32;

pub const MESH_COUNT: usize = 95;

static mut MESHES: [MeshSpan; MESH_COUNT] = [MeshSpan::EMPTY; MESH_COUNT];
static mut COOKED: bool = false;
static mut POOL_V_USED: usize = 0;
static mut POOL_T_USED: usize = 0;

pub fn get_mesh(id: usize) -> Mesh<'static> {
    ensure_cooked();
    unsafe { (&*(&raw const MESHES))[id].mesh() }
}

pub fn get_span(id: usize) -> MeshSpan {
    ensure_cooked();
    unsafe { (&*(&raw const MESHES))[id] }
}

pub fn mat_palm() -> Material<'static> {
    ensure_cooked();
    unsafe { Material::new(&*(&raw const MATCAP_PALM)) }
}

pub fn mat_obsidian_gold() -> Material<'static> {
    ensure_cooked();
    unsafe { Material::new(&*(&raw const MATCAP_OBSIDIAN_GOLD)) }
}

pub fn mat_plasma() -> Material<'static> {
    ensure_cooked();
    unsafe { Material::new(&*(&raw const MATCAP_PLASMA)) }
}

pub fn pool_usage() -> (usize, usize) {
    ensure_cooked();
    unsafe { (POOL_V_USED, POOL_T_USED) }
}

/// Computes `6 * signed_volume` of a mesh; strictly positive for outward-wound closed shells.
pub fn signed_volume_6x(mesh: &Mesh) -> i64 {
    let mut sum = 0i64;
    let get_v = |idx: usize| -> [i64; 3] {
        let o = idx * 9;
        [
            i16::from_le_bytes([mesh.vertices[o], mesh.vertices[o + 1]]) as i64,
            i16::from_le_bytes([mesh.vertices[o + 2], mesh.vertices[o + 3]]) as i64,
            i16::from_le_bytes([mesh.vertices[o + 4], mesh.vertices[o + 5]]) as i64,
        ]
    };
    for ix in mesh.indices.chunks_exact(6) {
        let ia = u16::from_le_bytes([ix[0], ix[1]]) as usize;
        let ib = u16::from_le_bytes([ix[2], ix[3]]) as usize;
        let ic = u16::from_le_bytes([ix[4], ix[5]]) as usize;
        let a = get_v(ia);
        let b = get_v(ib);
        let c = get_v(ic);
        let cx = b[1] * c[2] - b[2] * c[1];
        let cy = b[2] * c[0] - b[0] * c[2];
        let cz = b[0] * c[1] - b[1] * c[0];
        sum += a[0] * cx + a[1] * cy + a[2] * cz;
    }
    sum
}

pub fn ensure_cooked() {
    unsafe {
        if COOKED {
            return;
        }
        POOL_V_USED = 0;
        POOL_T_USED = 0;
        cook_matcaps();
        cook_all_meshes();
        COOKED = true;
    }
}

fn write_matcap_px(buf: &mut [u8; 128 * 128 * 4], u: usize, v: usize, r: i32, g: i32, b: i32) {
    let i = (v * 128 + u) * 4;
    buf[i] = clamp_i32(b, 0, 255) as u8;
    buf[i + 1] = clamp_i32(g, 0, 255) as u8;
    buf[i + 2] = clamp_i32(r, 0, 255) as u8;
    buf[i + 3] = 0;
}

fn cook_matcaps() {
    let (palm, obsg, plasma) = unsafe {
        (
            &mut *(&raw mut MATCAP_PALM),
            &mut *(&raw mut MATCAP_OBSIDIAN_GOLD),
            &mut *(&raw mut MATCAP_PLASMA),
        )
    };
    for v in 0..128usize {
        // Rasterizer maps ny = +127 -> v = 127 (up), ny = -127 -> v = 0 (down).
        let ny = (v as i32) * 2 - 127;
        for u in 0..128usize {
            let nx = (u as i32) * 2 - 127;
            let r2 = nx * nx + ny * ny;
            let nz = isqrt32((127 * 127 - r2).max(0));
            // Eclipse key light from upper-right-front, dusk crimson rim from left-horizon.
            let key = clamp_i32((nx * 55 + ny * 96 + nz * 60) >> 7, 0, 127);
            let rim = clamp_i32((127 - nz).max(0), 0, 127);
            let spec_d = clamp_i32((nx * 44 + ny * 102 + nz * 62) >> 7, 0, 127);
            let spec2 = (spec_d * spec_d) >> 7;
            let spec4 = (spec2 * spec2) >> 7;
            let horizon_glow = clamp_i32(127 - (ny - 18).abs() * 2, 0, 127);

            // 1. Stormy dusk coastal emerald palm with warm sunset-crimson rim.
            {
                let pr = 12 + (key * 16 >> 7) + (rim * 68 >> 7) + (horizon_glow * 24 >> 7);
                let pg = 36 + (key * 72 >> 7) + (spec2 * 24 >> 7) + (rim * 18 >> 7);
                let pb = 30 + (key * 44 >> 7) + (rim * 22 >> 7);
                write_matcap_px(palm, u, v, pr, pg, pb);
            }

            // 2. Dark baroque obsidian with brushed champagne-gold specular & crimson bounce.
            {
                let sky_band = clamp_i32((ny + 30) * 2, 0, 127);
                let gr = 18 + (sky_band * 20 >> 7) + (spec4 * 195 >> 7) + (rim * 55 >> 7);
                let gg = 16 + (sky_band * 16 >> 7) + (spec4 * 155 >> 7) + (rim * 16 >> 7);
                let gb = 24 + (sky_band * 24 >> 7) + (spec4 * 85 >> 7) + (rim * 28 >> 7);
                write_matcap_px(obsg, u, v, gr, gg, gb);
            }

            // 3. Incandescent molten plasma (white-gold core to intense orange-crimson edge).
            {
                let core = clamp_i32(nz, 0, 127);
                let mr = 235 + (core * 20 >> 7);
                let mg = 65 + (core * 175 >> 7);
                let mb = 18 + ((core * core) >> 7) * 150 / 127;
                write_matcap_px(plasma, u, v, mr, mg, mb);
            }
        }
    }
}

struct Builder {
    v_start: usize,
    v_count: usize,
    i_start: usize,
    t_count: usize,
    max_r2: i64,
}

impl Builder {
    fn begin() -> Self {
        unsafe {
            let b = Self {
                v_start: POOL_V_USED,
                v_count: 0,
                i_start: POOL_T_USED,
                t_count: 0,
                max_r2: 1,
            };
            let ax = &mut *(&raw mut N_ACC_X);
            let ay = &mut *(&raw mut N_ACC_Y);
            let az = &mut *(&raw mut N_ACC_Z);
            for i in 0..MAX_MESH_VERTS {
                ax[i] = 0;
                ay[i] = 0;
                az[i] = 0;
            }
            b
        }
    }

    fn push_vert(&mut self, p: [i32; 3]) -> u16 {
        let idx = self.v_count;
        if idx >= MAX_MESH_VERTS || self.v_start + idx >= MAX_POOL_VERTS {
            panic!("mesh vertex budget exceeded");
        }
        let x = clamp_i32(p[0], -32000, 32000) as i16;
        let y = clamp_i32(p[1], -32000, 32000) as i16;
        let z = clamp_i32(p[2], -32000, 32000) as i16;
        let r2 =
            i64::from(x) * i64::from(x) + i64::from(y) * i64::from(y) + i64::from(z) * i64::from(z);
        if r2 > self.max_r2 {
            self.max_r2 = r2;
        }
        unsafe {
            let v_all = &mut *(&raw mut V_POOL);
            let o = (self.v_start + idx) * 9;
            v_all[o..o + 2].copy_from_slice(&x.to_le_bytes());
            v_all[o + 2..o + 4].copy_from_slice(&y.to_le_bytes());
            v_all[o + 4..o + 6].copy_from_slice(&z.to_le_bytes());
            v_all[o + 6] = 0;
            v_all[o + 7] = 127;
            v_all[o + 8] = 0;
        }
        self.v_count += 1;
        idx as u16
    }

    fn get_vert(&self, local_idx: u16) -> [i32; 3] {
        unsafe {
            let v_all = &*(&raw const V_POOL);
            let o = (self.v_start + local_idx as usize) * 9;
            [
                i16::from_le_bytes([v_all[o], v_all[o + 1]]) as i32,
                i16::from_le_bytes([v_all[o + 2], v_all[o + 3]]) as i32,
                i16::from_le_bytes([v_all[o + 4], v_all[o + 5]]) as i32,
            ]
        }
    }

    fn push_tri(&mut self, a: u16, b: u16, c: u16) {
        if self.i_start + self.t_count >= MAX_POOL_TRIS {
            panic!("mesh triangle budget exceeded");
        }
        let pa = self.get_vert(a);
        let pb = self.get_vert(b);
        let pc = self.get_vert(c);
        let e1 = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let e2 = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let n = cross_i64(e1, e2);
        if n[0] == 0 && n[1] == 0 && n[2] == 0 {
            return;
        }
        unsafe {
            let i_all = &mut *(&raw mut I_POOL);
            let o = (self.i_start + self.t_count) * 6;
            i_all[o..o + 2].copy_from_slice(&a.to_le_bytes());
            i_all[o + 2..o + 4].copy_from_slice(&b.to_le_bytes());
            i_all[o + 4..o + 6].copy_from_slice(&c.to_le_bytes());

            let ax = &mut *(&raw mut N_ACC_X);
            let ay = &mut *(&raw mut N_ACC_Y);
            let az = &mut *(&raw mut N_ACC_Z);
            for &idx in &[a as usize, b as usize, c as usize] {
                if idx < MAX_MESH_VERTS {
                    ax[idx] += n[0];
                    ay[idx] += n[1];
                    az[idx] += n[2];
                }
            }
        }
        self.t_count += 1;
    }

    /// Adds a flat-shaded quad `(a, b, c, d)` with outward normal `(b-a) x (c-a)`.
    fn add_flat_quad(&mut self, a: [i32; 3], b: [i32; 3], c: [i32; 3], d: [i32; 3]) {
        let va = self.push_vert(a);
        let vb = self.push_vert(b);
        let vc = self.push_vert(c);
        let vd = self.push_vert(d);
        self.push_tri(va, vb, vc);
        self.push_tri(va, vc, vd);
    }

    /// Adds a flat-shaded triangle `(a, b, c)`.
    fn add_flat_tri(&mut self, a: [i32; 3], b: [i32; 3], c: [i32; 3]) {
        let va = self.push_vert(a);
        let vb = self.push_vert(b);
        let vc = self.push_vert(c);
        self.push_tri(va, vb, vc);
    }

    /// Adds a closed axis-aligned beveled/tapered prism defined by bottom and top quads
    /// or full 8 corners (`z0 < z1`). Rings are ordered CW when viewed from `-Z` toward `+Z`:
    /// 0: top-left, 1: top-right, 2: bot-right, 3: bot-left.
    fn add_prism(&mut self, rear: [[i32; 3]; 4], front: [[i32; 3]; 4]) {
        // Side quads
        for i in 0..4 {
            let j = (i + 1) & 3;
            self.add_flat_quad(rear[i], front[i], front[j], rear[j]);
        }
        // Rear cap (outward -Z): (0, 1, 2, 3) -> verify: (-x,+y) -> (+x,+y) -> (+x,-y) -> (b-a)x(c-a) = -Z!
        self.add_flat_quad(rear[0], rear[1], rear[2], rear[3]);
        // Front cap (outward +Z): reverse order (0, 3, 2, 1) -> +Z!
        self.add_flat_quad(front[0], front[3], front[2], front[1]);
    }

    /// Adds a symmetric rectangular box centered at `(cx, cy, cz)` with half-extents `(hx, hy, hz)`.
    fn add_box(&mut self, cx: i32, cy: i32, cz: i32, hx: i32, hy: i32, hz: i32) {
        let r = [
            [cx - hx, cy + hy, cz - hz],
            [cx + hx, cy + hy, cz - hz],
            [cx + hx, cy - hy, cz - hz],
            [cx - hx, cy - hy, cz - hz],
        ];
        let f = [
            [cx - hx, cy + hy, cz + hz],
            [cx + hx, cy + hy, cz + hz],
            [cx + hx, cy - hy, cz + hz],
            [cx - hx, cy - hy, cz + hz],
        ];
        self.add_prism(r, f);
    }

    /// Lofts a sequence of closed rings along `+Z` with smooth normals and flat end caps.
    /// Each ring must be ordered CW when looking from `-Z` toward `+Z` (top-left -> top-right -> bottom-right -> bottom-left).
    fn add_loft<const M: usize>(
        &mut self,
        rings: &[[[i32; 3]; M]],
        cap_rear: bool,
        cap_front: bool,
    ) {
        if rings.len() < 2 {
            return;
        }
        let mut prev = [0u16; M];
        for i in 0..M {
            prev[i] = self.push_vert(rings[0][i]);
        }
        for r in 1..rings.len() {
            let mut cur = [0u16; M];
            for i in 0..M {
                cur[i] = self.push_vert(rings[r][i]);
            }
            for i in 0..M {
                let j = (i + 1) % M;
                self.push_tri(prev[i], cur[i], cur[j]);
                self.push_tri(prev[i], cur[j], prev[j]);
            }
            prev = cur;
        }
        if cap_rear {
            let mut cx = 0i32;
            let mut cy = 0i32;
            let mut cz = 0i32;
            for p in &rings[0] {
                cx += p[0];
                cy += p[1];
                cz += p[2];
            }
            let center = self.push_vert([cx / M as i32, cy / M as i32, cz / M as i32]);
            let mut cap = [0u16; M];
            for i in 0..M {
                cap[i] = self.push_vert(rings[0][i]);
            }
            for i in 0..M {
                let j = (i + 1) % M;
                self.push_tri(center, cap[i], cap[j]);
            }
        }
        if cap_front {
            let last = &rings[rings.len() - 1];
            let mut cx = 0i32;
            let mut cy = 0i32;
            let mut cz = 0i32;
            for p in last {
                cx += p[0];
                cy += p[1];
                cz += p[2];
            }
            let center = self.push_vert([cx / M as i32, cy / M as i32, cz / M as i32]);
            let mut cap = [0u16; M];
            for i in 0..M {
                cap[i] = self.push_vert(last[i]);
            }
            for i in 0..M {
                let j = (i + 1) % M;
                self.push_tri(center, cap[j], cap[i]);
            }
        }
    }

    fn finish(self, closed_shell: bool) -> MeshSpan {
        unsafe {
            let v_all = &mut *(&raw mut V_POOL);
            let ax = &*(&raw const N_ACC_X);
            let ay = &*(&raw const N_ACC_Y);
            let az = &*(&raw const N_ACC_Z);
            for i in 0..self.v_count {
                let n = normalize_i8(ax[i], ay[i], az[i]);
                let o = (self.v_start + i) * 9;
                v_all[o + 6] = n[0] as u8;
                v_all[o + 7] = n[1] as u8;
                v_all[o + 8] = n[2] as u8;
            }
            POOL_V_USED = self.v_start + self.v_count;
            POOL_T_USED = self.i_start + self.t_count;
        }
        let radius = (isqrt64(self.max_r2) as i32 + 2).clamp(1, 32767);
        MeshSpan {
            v_start: self.v_start,
            v_count: self.v_count,
            i_start: self.i_start,
            t_count: self.t_count,
            radius,
            closed_shell,
        }
    }
}

/// Clean 10-point symmetric cross-section ring (CW looking from -Z toward +Z):
/// 0: top-left inner, 1: top-right inner, 2: right fender crest, 3: right outer shoulder,
/// 4: right lower sill, 5: bottom-right floor, 6: bottom-left floor,
/// 7: left lower sill, 8: left outer shoulder, 9: left fender crest.
fn body_ring(
    z: i32,
    x_top: i32,
    y_top: i32,
    x_crest: i32,
    y_crest: i32,
    x_sh: i32,
    y_sh: i32,
    x_sill: i32,
    y_sill: i32,
    x_bot: i32,
    y_bot: i32,
) -> [[i32; 3]; 10] {
    [
        [-x_top, y_top, z],
        [x_top, y_top, z],
        [x_crest, y_crest, z],
        [x_sh, y_sh, z],
        [x_sill, y_sill, z],
        [x_bot, y_bot, z],
        [-x_bot, y_bot, z],
        [-x_sill, y_sill, z],
        [-x_sh, y_sh, z],
        [-x_crest, y_crest, z],
    ]
}

/// Clean 6-point canopy cross-section ring (CW looking from -Z toward +Z):
/// 0: roof-left, 1: roof-right, 2: belt-right, 3: base-right, 4: base-left, 5: belt-left.
fn glass_ring(
    z: i32,
    x_roof: i32,
    y_roof: i32,
    x_belt: i32,
    y_belt: i32,
    y_base: i32,
) -> [[i32; 3]; 6] {
    [
        [-x_roof, y_roof, z],
        [x_roof, y_roof, z],
        [x_belt, y_belt, z],
        [x_belt - 4, y_base, z],
        [-(x_belt - 4), y_base, z],
        [-x_belt, y_belt, z],
    ]
}

// Round each profile with a corner-cut pass and interpolate the axial
// midpoint cubically. Keep the original stations as design controls.
fn skin<const M: usize, const N: usize, const K: usize>(
    src: &[[[i32; 3]; M]],
) -> [[[i32; 3]; N]; K] {
    let mut out = [[[0i32; 3]; N]; K];
    for j in 0..K {
        let k = j / 2;
        for i in 0..N {
            for axis in 0..3 {
                let point = |r: usize| {
                    let a = src[r][i / 2][axis];
                    let b = src[r][(i / 2 + if i % 2 == 0 { M - 1 } else { 1 }) % M][axis];
                    (7 * a + b + 4).div_euclid(8)
                };
                let a = point(k);
                let b = point((k + 1).min(src.len() - 1));
                let c = point(k.saturating_sub(1));
                let d = point((k + 2).min(src.len() - 1));
                out[j][i][axis] = if j % 2 == 0 {
                    a
                } else {
                    (9 * (a + b) - c - d + 8).div_euclid(16)
                };
            }
        }
    }
    out
}
fn tube_ring6(cx: i32, cy: i32, z: i32, rx: i32, ry: i32) -> [[i32; 3]; 6] {
    let hx = (rx * 87) / 100;
    let hy = ry / 2;
    [
        [cx - hx, cy + hy, z],
        [cx, cy + ry, z],
        [cx + hx, cy + hy, z],
        [cx + hx, cy - hy, z],
        [cx, cy - ry, z],
        [cx - hx, cy - hy, z],
    ]
}

include!("sol_coachwork.rs");

fn cook_all_meshes() {
    let meshes = unsafe { &mut *(&raw mut MESHES) };
    cook_hero_coachwork(meshes);
    sculpt(meshes);
    people(meshes);
    coast_models(meshes);
    interior_models(meshes);
    magistracy(meshes);
    sentinels(meshes);
    let mut b = Builder::begin();
    for side in [-1, 1] {
        b.add_box(side * 83, 77, -226, 15, 10, 3);
        b.add_box(side * 72, 32, -228, 17, 6, 6);
        b.add_box(side * 78, 143, -21, 3, 3, 106);
        b.add_box(side * 93, 110, -28, 4, 21, 5);
        b.add_box(side * 97, 111, 62, 13, 5, 7);
    }
    b.add_box(0, 77, -226, 70, 8, 3);
    b.add_box(0, 32, -225, 92, 9, 4);
    b.add_box(0, 57, -225, 27, 8, 2);
    b.add_box(0, 149, -146, 72, 3, 21);
    meshes[41] = b.finish(true);
    let mut b = Builder::begin();
    b.add_box(0, 56, -229, 19, 5, 2);
    b.add_box(0, 90, -225, 6, 3, 2);
    for d in [-1, 1] {
        b.add_box(d * 71, 30, -235, 12, 2, 1);
        b.add_box(d * 69, 153, -31, 2, 3, 98);
    }
    meshes[42] = b.finish(true);

    // 2. TRAFFIC: AVERNO SPORTS COUPE
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        let rings = [
            body_ring(-210, 52, 68, 82, 66, 92, 48, 86, 22, 74, 16),
            body_ring(-145, 58, 74, 92, 72, 100, 52, 96, 20, 82, 15),
            body_ring(10, 56, 72, 88, 70, 96, 50, 94, 20, 82, 15),
            body_ring(125, 48, 62, 84, 64, 96, 46, 92, 20, 80, 15),
            body_ring(208, 36, 36, 66, 36, 80, 26, 76, 18, 66, 16),
        ];
        b.add_loft(&skin::<10, 20, 9>(&rings), true, true);

        meshes[MESH_COUPE_BODY] = b.finish(true);

        let mut g = Builder::begin();
        let gr = [
            glass_ring(-155, 44, 86, 68, 76, 68),
            glass_ring(-60, 54, 122, 76, 88, 70),
            glass_ring(35, 52, 118, 76, 84, 68),
            glass_ring(105, 42, 74, 68, 68, 62),
        ];
        g.add_loft(&skin::<6, 12, 7>(&gr), true, true);
        meshes[MESH_COUPE_GLASS] = g.finish(true);

        let mut lf = Builder::begin();
        lf.add_box(-64, 42, 206, 18, 5, 6);
        lf.add_box(64, 42, 206, 18, 5, 6);
        meshes[MESH_COUPE_LIGHTS_F] = lf.finish(true);

        let mut lr = Builder::begin();
        lr.add_box(0, 56, -212, 82, 2, 5);
        meshes[MESH_COUPE_LIGHTS_R] = lr.finish(true);
    }

    // -------------------------------------------------------------------------
    // 3. TRAFFIC: BRIMSTONE G-WRAITH LUXURY SUV
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        let rings = [
            body_ring(-224, 72, 92, 98, 88, 108, 66, 104, 28, 90, 22),
            body_ring(-120, 76, 96, 102, 92, 112, 68, 108, 26, 94, 22),
            body_ring(88, 74, 94, 100, 90, 110, 66, 106, 26, 94, 22),
            body_ring(188, 66, 84, 94, 82, 104, 58, 100, 26, 88, 22),
            body_ring(224, 56, 70, 84, 68, 94, 46, 90, 26, 78, 22),
        ];
        b.add_loft(&skin::<10, 20, 9>(&rings), true, true);
        meshes[MESH_SUV_BODY] = b.finish(true);

        let mut g = Builder::begin();
        let gr = [
            glass_ring(-210, 70, 124, 87, 110, 90),
            glass_ring(-125, 72, 165, 94, 126, 88),
            glass_ring(58, 68, 161, 93, 130, 88),
            glass_ring(124, 64, 112, 90, 98, 88),
        ];
        g.add_loft(&skin::<6, 12, 7>(&gr), true, true);
        meshes[MESH_SUV_GLASS] = g.finish(true);

        let mut lf = Builder::begin();
        lf.add_box(-74, 64, 226, 16, 10, 6);
        lf.add_box(74, 64, 226, 16, 10, 6);
        meshes[MESH_SUV_LIGHTS_F] = lf.finish(true);

        let mut lr = Builder::begin();
        for d in [-1, 1] {
            for j in 0..5 {
                lr.add_box(d * (64 + j * 7), 76 + j, -231, 2, 7 - j / 2, 2);
            }
        }
        lr.add_box(0, 147, -164, 43, 1, 3);
        lr.add_box(0, 81, -231, 64, 1, 2);
        meshes[MESH_SUV_LIGHTS_R] = lr.finish(true);
    }

    // -------------------------------------------------------------------------
    // 4. PURSUER: HOA ENFORCER INTERCEPTOR (uses Coupe glass/lights + pursuit livery & lightbar)
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        let rings = [
            body_ring(-220, 56, 72, 88, 70, 102, 52, 96, 22, 82, 16),
            body_ring(-140, 60, 76, 96, 75, 108, 54, 102, 20, 88, 15),
            body_ring(16, 58, 73, 92, 72, 102, 52, 98, 20, 86, 15),
            body_ring(134, 50, 64, 88, 66, 104, 48, 98, 20, 84, 15),
            body_ring(222, 38, 36, 68, 36, 86, 26, 80, 18, 70, 16),
        ];
        b.add_loft(&skin::<10, 20, 9>(&rings), true, true);
        meshes[MESH_COP_BODY] = b.finish(true);

        // White/Titanium pursuit roof cap, push-bar bullguard & rear lip spoiler
        let mut t = Builder::begin();
        t.add_box(0, 123, -10, 48, 4, 54);
        t.add_box(0, 38, 228, 56, 14, 8);
        t.add_box(0, 84, -214, 96, 5, 14);
        // Paired swept horns identify all Chaos Demon cruisers.
        for s in [-1, 1] {
            let ring = |x: i32, y: i32, z: i32, r: i32| {
                [
                    [s * x - r, y + r, z],
                    [s * x + r, y + r, z],
                    [s * x + r, y - r, z],
                    [s * x - r, y - r, z],
                ]
            };
            let a = ring(47, 117, -57, 10);
            let b = ring(77, 154, -31, 7);
            let c = ring(72, 195, 5, 1);
            t.add_prism(a, b);
            t.add_prism(b, c);
        }
        meshes[MESH_COP_TRIM] = t.finish(true);

        // Left & Right aerodynamic roof lightbar pods (flashed alternately blue/crimson!)
        let mut bl = Builder::begin();
        bl.add_box(-26, 131, -8, 24, 7, 12);
        meshes[MESH_COP_BAR_L] = bl.finish(true);

        let mut br = Builder::begin();
        br.add_box(26, 131, -8, 24, 7, 12);
        meshes[MESH_COP_BAR_R] = br.finish(true);
    }

    // -------------------------------------------------------------------------
    // 5. ARCHITECTURE: DARK BAROQUE HIGHWAY ARCH (spans road width ~1600 units)
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        // Twin massive battered gothic piers at x = ±860, height = 740
        for sign in [-1, 1] {
            let cx = sign * 860;
            let p_bot = [
                [cx - 90, 0, -110],
                [cx + 90, 0, -110],
                [cx + 76, 740, -82],
                [cx - 76, 740, -82],
            ];
            let _ = p_bot;
            b.add_box(cx, 360, 0, 82, 360, 86);
            // Stepped buttress plinth
            b.add_box(cx, 120, 0, 114, 120, 118);
            // Spire cap atop each pier
            let base = [
                [cx - 72, 720, -72],
                [cx + 72, 720, -72],
                [cx + 72, 720, 72],
                [cx - 72, 720, 72],
            ];
            let tip = [cx, 1020, 0];
            b.add_flat_tri(base[0], tip, base[1]);
            b.add_flat_tri(base[1], tip, base[2]);
            b.add_flat_tri(base[2], tip, base[3]);
            b.add_flat_tri(base[3], tip, base[0]);
        }
        // Pointed gothic overhead bridge span (left & right angled beams meeting at crown y = 860)
        for sign in [-1, 1] {
            let x_out = sign * 840;
            let x_in = 0;
            let (xl, xr) = if sign > 0 {
                (x_in, x_out)
            } else {
                (x_out, x_in)
            };
            let (yl, yr) = if sign > 0 { (840, 680) } else { (680, 840) };
            let rear = [
                [xl, yl + 64, -76],
                [xr, yr + 64, -76],
                [xr, yr - 36, -76],
                [xl, yl - 36, -76],
            ];
            let front = [
                [xl, yl + 64, 76],
                [xr, yr + 64, 76],
                [xr, yr - 36, 76],
                [xl, yl - 36, 76],
            ];
            b.add_prism(rear, front);
        }
        meshes[MESH_ARCH_BODY] = b.finish(false);

        // Gilded baroque crown spire + pier vertical ribs
        let mut g = Builder::begin();
        g.add_box(0, 910, 0, 44, 96, 44);
        for sign in [-1, 1] {
            g.add_box(sign * 772, 380, 0, 14, 340, 92);
        }
        meshes[MESH_ARCH_GOLD] = g.finish(true);

        // Glowing crimson keystone beacon strips facing oncoming player
        let mut gl = Builder::begin();
        gl.add_box(0, 818, -82, 180, 18, 12);
        for sign in [-1, 1] {
            gl.add_box(sign * 768, 420, -90, 14, 240, 12);
        }
        meshes[MESH_ARCH_GLOW] = gl.finish(true);
    }

    // -------------------------------------------------------------------------
    // 6. COASTAL NEO-PALM (Curved tapered trunk + 7 arching beveled fronds)
    // -------------------------------------------------------------------------
    {
        let mut t = Builder::begin();
        // 5-segment gracefully curved trunk rising to y = 780
        let mut tr_rings = [[[0i32; 3]; 6]; 6];
        let segs = [
            (0, 0, 38),
            (28, 155, 32),
            (68, 320, 27),
            (102, 495, 22),
            (116, 650, 18),
            (108, 775, 14),
        ];
        for (ri, &(cx, cy, rad)) in segs.iter().enumerate() {
            for s in 0..6 {
                let a = (s as i32) * 1024 / 6;
                // Ring in XZ plane rising in +Y! Check winding for loft along +Y:
                // Let p0 at y=0, q0 at y=155. Top-front is z=+r, right is x=+r.
                // Want (q0-p0) x (q1-p0) pointing radially outward.
                // q0 - p0 = (0, +155, 0). For outward normal (+1, 0, 0), need q1-p0 along +Z?
                // (0, +1, 0) x (0, 0, +1) = (+1, 0, 0)!
                // Wait: on +X face (x=+r, z=0), increasing index moves toward +Z!
                // Check: x = cos(a)*r, z = sin(a)*r -> at a=0 (x=+r, z=0), increasing a moves toward +Z!
                // Check +Z face (a=256, x=0, z=+r): increasing a moves toward -X.
                // (0, +1, 0) x (-1, 0, 0) = (0, 0, +1) -> +Z OUTWARD!
                // Proven!
                let x = cx + ((cos14(a) * rad) >> 14);
                let z = (sin14(a) * rad) >> 14;
                tr_rings[ri][s] = [x, cy, z];
            }
        }
        t.add_loft(&tr_rings, true, true);
        meshes[MESH_PALM_TRUNK] = t.finish(true);

        // 7 arching double-sided sculpted fronds radiating from crown (108, 775, 0)
        let mut f = Builder::begin();
        let (ox, oy, oz) = (108, 770, 0);
        for k in 0..7 {
            let ang = k * 1024 / 7 + 40;
            let dx = cos14(ang);
            let dz = sin14(ang);
            let px = -dz;
            let pz = dx;
            let pt = |r: i32, h: i32, w: i32| -> [i32; 3] {
                [
                    ox + ((dx * r + px * w) >> 14),
                    oy + h,
                    oz + ((dz * r + pz * w) >> 14),
                ]
            };
            // Each frond is a 3-segment arching diamond canopy (top & underside for clean visibility)
            let p0 = pt(10, 12, 0);
            let p1l = pt(120, 74, -46);
            let p1m = pt(126, 88, 0);
            let p1r = pt(120, 74, 46);
            let p2l = pt(255, 18, -36);
            let p2m = pt(264, 34, 0);
            let p2r = pt(255, 18, 36);
            let tip = pt(356, -82, 0);

            // Upper faces (outward +Y)
            f.add_flat_tri(p0, p1l, p1m);
            f.add_flat_tri(p0, p1m, p1r);
            f.add_flat_quad(p1l, p2l, p2m, p1m);
            f.add_flat_quad(p1m, p2m, p2r, p1r);
            f.add_flat_tri(p2l, tip, p2m);
            f.add_flat_tri(p2m, tip, p2r);
            // Underside faces (visible from low driving camera!)
            f.add_flat_tri(p0, p1m, p1l);
            f.add_flat_tri(p0, p1r, p1m);
            f.add_flat_quad(p1l, p1m, p2m, p2l);
            f.add_flat_quad(p1m, p1r, p2r, p2m);
            f.add_flat_tri(p2l, p2m, tip);
            f.add_flat_tri(p2m, p2r, tip);
        }
        meshes[MESH_PALM_FRONDS] = f.finish(false);
    }

    // -------------------------------------------------------------------------
    // 7. OBSIDIAN COASTAL LAMP PYLON
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        b.add_box(0, 290, 0, 9, 290, 9);
        b.add_box(0, 42, 0, 18, 42, 18);
        // Cantilever arm reaching inward (-X when on right side; mirrored via yaw on left)
        let rear = [
            [-170, 610, -14],
            [18, 578, -16],
            [18, 548, -16],
            [-170, 588, -14],
        ];
        let front = [
            [-170, 610, 14],
            [18, 578, 16],
            [18, 548, 16],
            [-170, 588, 14],
        ];
        b.add_prism(rear, front);
        b.add_box(0, 85, 0, 14, 6, 14);
        b.add_box(0, 545, 0, 14, 8, 14);
        b.add_box(0, 515, 0, 12, 4, 12);
        meshes[MESH_PYLON_BODY] = b.finish(true);

        let mut g = Builder::begin();
        g.add_box(-148, 586, 0, 42, 10, 18);
        g.add_box(0, 126, -10, 3, 48, 2);
        meshes[MESH_PYLON_GLOW] = g.finish(true);
    }

    // -------------------------------------------------------------------------
    // 8. STUNT LAUNCH RAMP (Titanium wedge with luminous molten side rails)
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        // Sloped deck rising from y = 0 at z = -220 to y = 135 at z = +220, width = 340
        let rear = [
            [-170, 8, -220],
            [170, 8, -220],
            [170, 0, -220],
            [-170, 0, -220],
        ];
        let front = [
            [-170, 138, 220],
            [170, 138, 220],
            [170, 0, 220],
            [-170, 0, 220],
        ];
        b.add_prism(rear, front);
        meshes[MESH_RAMP_BODY] = b.finish(true);

        let mut g = Builder::begin();
        for sign in [-1, 1] {
            let x0 = sign * 164;
            let rear = [
                [x0 - 12, 22, -220],
                [x0 + 12, 22, -220],
                [x0 + 12, 8, -220],
                [x0 - 12, 8, -220],
            ];
            let front = [
                [x0 - 12, 156, 220],
                [x0 + 12, 156, 220],
                [x0 + 12, 136, 220],
                [x0 - 12, 136, 220],
            ];
            g.add_prism(rear, front);
        }
        // Luminous lip bar at top edge
        g.add_box(0, 146, 212, 158, 8, 12);
        meshes[MESH_RAMP_GLOW] = g.finish(true);
    }

    // -------------------------------------------------------------------------
    // 9. CHECKPOINT GATE PORTAL (Sleek twin-pillar gilded portal)
    // -------------------------------------------------------------------------
    {
        let mut b = Builder::begin();
        for sign in [-1, 1] {
            b.add_box(sign * 780, 270, 0, 44, 270, 44);
        }
        b.add_box(0, 540, 0, 820, 26, 36);
        meshes[MESH_GATE_BODY] = b.finish(true);

        let mut g = Builder::begin();
        for sign in [-1, 1] {
            g.add_box(sign * 730, 270, -20, 14, 250, 24);
        }
        g.add_box(0, 514, -22, 740, 16, 22);
        meshes[MESH_GATE_GLOW] = g.finish(true);
    }
}

include!("sol_sculpt.rs");
include!("sol_citizens.rs");
include!("sol_coast.rs");
include!("sol_furniture.rs");
include!("sol_sentinels.rs");
