//! Fixed-point integer math, 3x3 Q14 basis rotations, RGB helpers, and no_std formatting.
//! Zero floating-point operations.

use crate::assets::sin;

pub const ONE14: i32 = 16_384;
pub const ONE10: i32 = 1_024;
pub type Mat3 = [[i32; 3]; 3];

#[inline]
pub fn sin14(angle: i32) -> i32 {
    sin(angle)
}

#[inline]
pub fn cos14(angle: i32) -> i32 {
    sin(angle + 256)
}

#[inline]
pub fn clamp_i32(v: i32, lo: i32, hi: i32) -> i32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn lerp_i32(a: i32, b: i32, t256: i32) -> i32 {
    a + (((b - a) as i64 * t256 as i64) >> 8) as i32
}

#[inline]
pub fn approach(cur: i32, target: i32, max_delta: i32) -> i32 {
    if cur < target {
        (cur + max_delta).min(target)
    } else {
        (cur - max_delta).max(target)
    }
}

/// Exact integer floor square root for non-negative `i64`.
pub fn isqrt64(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = n as u64;
    let mut res = 0u64;
    let mut bit = 1u64 << 62;
    while bit > x {
        bit >>= 2;
    }
    while bit != 0 {
        if x >= res + bit {
            x -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res as i64
}

#[inline]
pub fn isqrt32(n: i32) -> i32 {
    isqrt64(i64::from(n)) as i32
}

/// Normalizes a 3D integer vector into `i8` components of length ~127.
pub fn normalize_i8(x: i64, y: i64, z: i64) -> [i8; 3] {
    let len2 = x * x + y * y + z * z;
    if len2 <= 0 {
        return [0, 127, 0];
    }
    let len = isqrt64(len2).max(1);
    let nx = ((x * 127) / len).clamp(-127, 127) as i8;
    let ny = ((y * 127) / len).clamp(-127, 127) as i8;
    let nz = ((z * 127) / len).clamp(-127, 127) as i8;
    [nx, ny, nz]
}

#[inline]
pub fn cross_i64(a: [i32; 3], b: [i32; 3]) -> [i64; 3] {
    let (ax, ay, az) = (i64::from(a[0]), i64::from(a[1]), i64::from(a[2]));
    let (bx, by, bz) = (i64::from(b[0]), i64::from(b[1]), i64::from(b[2]));
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

#[inline]
pub const fn mat3_identity() -> Mat3 {
    [[ONE14, 0, 0], [0, ONE14, 0], [0, 0, ONE14]]
}

/// Rotation around +Y matching `raster.rs` yaw: `+Z` rotates toward `+X` (turn right).
#[inline]
pub fn mat3_yaw(yaw: i32) -> Mat3 {
    let s = sin14(yaw);
    let c = cos14(yaw);
    [[c, 0, s], [0, ONE14, 0], [-s, 0, c]]
}

/// Rotation around +X matching `raster.rs` tilt: `+Y` moves toward `+Z` (wheel rolls forward).
#[inline]
pub fn mat3_pitch(tilt: i32) -> Mat3 {
    let s = sin14(tilt);
    let c = cos14(tilt);
    [[ONE14, 0, 0], [0, c, -s], [0, s, c]]
}

/// Positive `nose_up` pitches the front of a vehicle (`+Z`) upward toward `+Y`.
#[inline]
pub fn mat3_nose_up(nose_up: i32) -> Mat3 {
    mat3_pitch(-nose_up)
}

/// Positive `roll` banks the top (`+Y`) rightward toward `+X`.
#[inline]
pub fn mat3_roll(roll: i32) -> Mat3 {
    let s = sin14(roll);
    let c = cos14(roll);
    [[c, s, 0], [-s, c, 0], [0, 0, ONE14]]
}

pub fn mat3_mul(a: Mat3, b: Mat3) -> Mat3 {
    let mut out = [[0i32; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            let sum = i64::from(a[r][0]) * i64::from(b[0][c])
                + i64::from(a[r][1]) * i64::from(b[1][c])
                + i64::from(a[r][2]) * i64::from(b[2][c]);
            out[r][c] = (sum >> 14) as i32;
        }
    }
    out
}

#[inline]
pub fn mat3_vec(m: Mat3, v: [i32; 3]) -> [i32; 3] {
    let (x, y, z) = (i64::from(v[0]), i64::from(v[1]), i64::from(v[2]));
    [
        ((i64::from(m[0][0]) * x + i64::from(m[0][1]) * y + i64::from(m[0][2]) * z) >> 14) as i32,
        ((i64::from(m[1][0]) * x + i64::from(m[1][1]) * y + i64::from(m[1][2]) * z) >> 14) as i32,
        ((i64::from(m[2][0]) * x + i64::from(m[2][1]) * y + i64::from(m[2][2]) * z) >> 14) as i32,
    ]
}

/// Camera view matrix for a camera pitched downward by `pitch_down` and banked by `cam_roll`.
#[inline]
pub fn mat3_camera(pitch_down: i32, cam_roll: i32) -> Mat3 {
    mat3_mul(mat3_roll(-cam_roll), mat3_pitch(-pitch_down))
}

/// Object orientation in world space: local roll -> local nose_up -> world yaw.
#[inline]
pub fn mat3_object(yaw: i32, nose_up: i32, roll: i32) -> Mat3 {
    mat3_mul(
        mat3_yaw(yaw),
        mat3_mul(mat3_nose_up(nose_up), mat3_roll(roll)),
    )
}

#[inline]
pub fn rgb(r: i32, g: i32, b: i32) -> u32 {
    let rr = clamp_i32(r, 0, 255) as u32;
    let gg = clamp_i32(g, 0, 255) as u32;
    let bb = clamp_i32(b, 0, 255) as u32;
    (rr << 16) | (gg << 8) | bb
}

#[inline]
pub fn lerp_color(c0: u32, c1: u32, t256: i32) -> u32 {
    let t = clamp_i32(t256, 0, 256) as u32;
    let inv = 256 - t;
    let r = ((((c0 >> 16) & 255) * inv + ((c1 >> 16) & 255) * t) >> 8).min(255);
    let g = ((((c0 >> 8) & 255) * inv + ((c1 >> 8) & 255) * t) >> 8).min(255);
    let b = (((c0 & 255) * inv + (c1 & 255) * t) >> 8).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
pub fn add_color(base: u32, glow: u32) -> u32 {
    let r = (((base >> 16) & 255) + ((glow >> 16) & 255)).min(255);
    let g = (((base >> 8) & 255) + ((glow >> 8) & 255)).min(255);
    let b = ((base & 255) + (glow & 255)).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
pub fn scale_color(c: u32, factor256: i32) -> u32 {
    let f = clamp_i32(factor256, 0, 512) as u32;
    let r = ((((c >> 16) & 255) * f) >> 8).min(255);
    let g = ((((c >> 8) & 255) * f) >> 8).min(255);
    let b = (((c & 255) * f) >> 8).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
pub fn hash32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[derive(Clone, Copy)]
pub struct Rng {
    state: u32,
}

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x9e37_79b9 } else { seed },
        }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = if x == 0 { 0x6d2b_79f5 } else { x };
        self.state
    }

    pub fn range(&mut self, lo: i32, hi_inclusive: i32) -> i32 {
        if hi_inclusive <= lo {
            return lo;
        }
        let span = (hi_inclusive - lo + 1) as u32;
        lo + (self.next_u32() % span) as i32
    }
}

/// Stack-allocated ASCII text builder for HUD labels without heap allocation.
pub struct StrBuf {
    buf: [u8; 48],
    len: usize,
}

impl StrBuf {
    pub const fn new() -> Self {
        Self {
            buf: [0; 48],
            len: 0,
        }
    }

    pub fn push_str(&mut self, s: &str) {
        for &b in s.as_bytes() {
            if self.len < self.buf.len() {
                self.buf[self.len] = b;
                self.len += 1;
            }
        }
    }

    pub fn push_u32(&mut self, mut n: u32) {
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

    pub fn push_i32(&mut self, n: i32) {
        if n < 0 {
            self.push_str("-");
            self.push_u32(n.unsigned_abs());
        } else {
            self.push_u32(n as u32);
        }
    }

    /// Formats `tenths` (e.g., `428` -> `"42.8"`).
    pub fn push_tenths(&mut self, tenths: i32) {
        let v = tenths.max(0) as u32;
        self.push_u32(v / 10);
        self.push_str(".");
        self.push_u32(v % 10);
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}
