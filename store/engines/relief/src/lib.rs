//! Relief 0.1.0. Fixed-point, allocation-free rendering for PCP OS.
//! The solver supplies amplitudes. The renderer never advances the model.
#![no_std]
#![forbid(unsafe_code)]
pub mod oscillator;
mod raster;
pub use raster::{paint, Viewport, HEIGHT, WIDTH};

pub const GRID: usize = 512;
pub const AREA: usize = GRID * GRID;
const TABLES: &[u8; 284168] = include_bytes!("../assets/tables.bin");
const LIGHT: usize = 100001 * 2;
const PALETTE: usize = LIGHT + 193 * 193 * 2;
const SKY: usize = PALETTE + 257 * 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Layout,
    Range,
    Frame,
    Overflow,
}

#[inline]
fn short(i: usize) -> i32 {
    u16::from_le_bytes([TABLES[i], TABLES[i + 1]]) as i32
}
#[inline]
fn color(i: usize) -> u32 {
    u32::from_le_bytes(TABLES[i..i + 4].try_into().unwrap())
}

/// Height in pixels and a diverging palette coordinate. Zero balance is neutral.
#[derive(Clone, Copy, Default)]
pub struct Point {
    elevation: i32,
    rgb: u32,
}
impl Point {
    pub const ZERO: Self = Self {
        elevation: 0,
        rgb: 0,
    };
    pub fn new(height: u16, balance: i16) -> Result<Self, Error> {
        if height > 2160 || !(-128..=128).contains(&balance) {
            return Err(Error::Range);
        }
        Ok(Self {
            elevation: height.into(),
            rgb: color(PALETTE + 4 * (128 + balance) as usize),
        })
    }
    pub fn height(self) -> i32 {
        self.elevation
    }
    pub fn rgb(self) -> u32 {
        self.rgb
    }
}

/// Fill a complete row-major grid, including the boundaries, before shading.
/// Both axes are clamped independently. Only colors change, so there is no
/// order dependence. Rebuild the unlit grid before changing the lighting.
pub fn illuminate(mesh: &mut [Point]) -> Result<(), Error> {
    if mesh.len() != AREA {
        return Err(Error::Layout);
    }
    for k in 0..AREA {
        if mesh[k].elevation == 0 {
            continue;
        }
        let x = k % GRID;
        let y = k / GRID;
        let (l, r) = (x.saturating_sub(2), (x + 2).min(GRID - 1));
        let (u, d) = (y.saturating_sub(2), (y + 2).min(GRID - 1));
        let slope = |i: usize, j: usize, span: usize| {
            let grad = 2 * (mesh[j].elevation - mesh[i].elevation) / span as i32;
            (96 + grad.clamp(-96, 96)) as usize
        };
        let dx = slope(y * GRID + l, y * GRID + r, r - l);
        let dy = slope(u * GRID + x, d * GRID + x, d - u);
        let light = short(LIGHT + 2 * (dy * 193 + dx)) as u32;
        let p = mesh[k].rgb;
        let channel = |s: u32| ((((p >> s) & 255) * light) >> 8).min(255) << s;
        mesh[k].rgb = channel(16) | channel(8) | channel(0);
    }
    Ok(())
}
