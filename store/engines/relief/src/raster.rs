use crate::{color, Error, Point, AREA, GRID, SKY};
pub const WIDTH: usize = 3840;
pub const HEIGHT: usize = 2160;
/// Coordinates are in the complete scene. The destination stride is in pixels.
#[derive(Clone, Copy)]
pub struct Viewport {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}
impl Viewport {
    pub const FULL: Self = Self {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
        stride: WIDTH,
    };
    pub fn quadrant(i: usize) -> Result<Self, Error> {
        if i >= 4 {
            return Err(Error::Range);
        }
        Ok(Self {
            x: i % 2 * 1920,
            y: i / 2 * 1080,
            width: 1920,
            height: 1080,
            stride: 1920,
        })
    }
}
#[inline]
fn mix(a: u32, b: u32, t: i32) -> u32 {
    let t = t as u32;
    let u = 256 - t;
    let lanes = |mask: u32| (((a & mask) * u + (b & mask) * t) >> 8) & mask;
    lanes(0xff00ff) | lanes(0xff00)
}
#[inline]
fn sky(y: i32) -> u32 {
    color(SKY + 4 * y.clamp(0, 2159) as usize)
}

/// Rasterize only the requested region. Clipping never alters the start
/// of a span or its interpolation denominator, including across tile seams.
pub fn paint(mesh: &[Point], out: &mut [u32], v: Viewport) -> Result<(), Error> {
    if mesh.len() != AREA
        || v.width == 0
        || v.height == 0
        || v.stride < v.width
        || v.x >= WIDTH
        || v.y >= HEIGHT
        || v.width > WIDTH - v.x
        || v.height > HEIGHT - v.y
        || v.stride > out.len() / v.height
    {
        return Err(Error::Layout);
    }
    for y in 0..v.height {
        out[y * v.stride..y * v.stride + v.width].fill(sky((v.y + y) as i32));
    }
    for x in 0..v.width {
        let sx = (x + v.x) as i32;
        let p = sx - 132;
        if !(0..7 * (GRID as i32 - 1)).contains(&p) {
            continue;
        }
        let i = (p / 7) as usize;
        let t = ((p % 7) * 256 + 3) / 7;
        let vx = sx - 1920;
        let offset = 635 + vx / 30;
        let gx = vx.abs() % 320;
        let band = if !(2..319).contains(&gx) {
            126
        } else if gx % 80 == 0 {
            44
        } else {
            0
        };
        let (mut prior, mut last) = (0, 0);
        for j in 0..GRID {
            let k = j * GRID + i;
            let (a, b) = (mesh[k], mesh[k + 1]);
            let h = (a.elevation * (256 - t) + b.elevation * t + 128) >> 8;
            let base = offset + (j as i32 * 5) / 2;
            let y = base - h - v.y as i32;
            let depth = (2 * j as i32 - 511).abs();
            let gy = (7 * depth) % 640;
            let line = if !(7..633).contains(&gy) {
                124
            } else if gy % 160 < 7 {
                47
            } else {
                0
            };
            let fade = (256 - depth / 2) * (1792 - vx.abs()) / 1792;
            let strength = band.max(line) * fade / 256;
            let floor = mix(sky(base), 0x41667e, (strength + fade / 4).clamp(0, 256));
            let c = if h == 0 {
                floor
            } else {
                let body = mix(mix(a.rgb, b.rgb, t), 0xf1fafc, strength / 3);
                mix(floor, body, (h * 3).min(256))
            };
            if j > 0 && last <= y && y >= 0 && last < v.height as i32 {
                let len = y - last;
                if len == 0 {
                    out[y as usize * v.stride + x] = c
                } else {
                    for row in last.max(0)..=y.min(v.height as i32 - 1) {
                        out[row as usize * v.stride + x] =
                            mix(prior, c, ((row - last) * 256) / len);
                    }
                }
            }
            prior = c;
            last = y;
        }
    }
    Ok(())
}
