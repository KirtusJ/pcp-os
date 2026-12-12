//! Example field adapter. Even joint spin/parity sector of two modes.
//! Binary layouts and physical assumptions are in the engine guide.
use crate::{short, Error, Point, AREA, GRID};
pub const NX: usize = 68;
pub const NY: usize = 48;
pub const FRAME_BYTES: usize = NX * NY * 8;
pub const SCRATCH: usize = NX * GRID;
pub static DEMO: &[u8; 193 * FRAME_BYTES] = include_bytes!("../assets/states.bin");
const BASIS: &[u8; GRID * NX * 4] = include_bytes!("../assets/basis.bin");
#[derive(Clone, Copy, Default)]
pub struct Complex {
    re: i32,
    im: i32,
}
impl Complex {
    pub const ZERO: Self = Self { re: 0, im: 0 };
    fn norm(self) -> i64 {
        square(self.re) + square(self.im)
    }
}
fn square(x: i32) -> i64 {
    x as i64 * x as i64
}
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub struct Totals {
    pub mass: i64,
    pub spin_z: i64,
    pub stripe: i64,
}

#[inline]
fn word(data: &[u8], i: usize) -> i32 {
    i32::from_le_bytes(data[i..i + 4].try_into().unwrap())
}
fn project(count: usize, x: usize, f: impl Fn(usize) -> Complex) -> Result<Complex, Error> {
    let (mut r, mut im) = (0i64, 0i64);
    for j in 0..count {
        let b = word(BASIS, (x * NX + j) * 4) as i64;
        let v = f(j);
        r += b * v.re as i64;
        im += b * v.im as i64;
    }
    let round = |v: i64| i32::try_from((v + 131072) >> 18).map_err(|_| Error::Overflow);
    Ok(Complex {
        re: round(r)?,
        im: round(im)?,
    })
}

/// Convert one Q23 coefficient frame into a Q23 row-major complex field.
/// The inner y transform is rounded before the x transform, as in the guest.
pub fn synthesize(
    data: &[u8],
    frame: usize,
    mid: &mut [Complex],
    wave: &mut [Complex],
) -> Result<(), Error> {
    if mid.len() != SCRATCH || wave.len() != AREA || !data.len().is_multiple_of(FRAME_BYTES) {
        return Err(Error::Layout);
    }
    if frame >= data.len() / FRAME_BYTES {
        return Err(Error::Frame);
    }
    let c = &data[frame * FRAME_BYTES..(frame + 1) * FRAME_BYTES];
    let mut norm = 0i64;
    for offset in (0..c.len()).step_by(4) {
        let a = word(c, offset);
        if a.unsigned_abs() > 1 << 23 {
            return Err(Error::Range);
        }
        norm += square(a);
    }
    // Includes the rounding envelope for 6528 components and the packer tolerance.
    if (norm - (1i64 << 46)).abs() > 1 << 30 {
        return Err(Error::Range);
    }
    for i in 0..NX {
        for k in 0..GRID {
            mid[i * GRID + k] = project(NY, k, |j| {
                let p = 8 * (i * NY + j);
                Complex {
                    re: word(c, p),
                    im: word(c, p + 4),
                }
            })?;
        }
    }
    for k in 0..GRID {
        for x in 0..GRID {
            let a = project(NX, x, |i| mid[i * GRID + k])?;
            if a.re.unsigned_abs() > 1 << 26 || a.im.unsigned_abs() > 1 << 26 {
                return Err(Error::Range);
            }
            wave[(GRID - 1 - k) * GRID + x] = a;
        }
    }
    Ok(())
}

/// Recover density and signed Z spin from a field and its central reflection.
/// Only values constructed by synthesize or ZERO can enter this routine.
pub fn surface(wave: &[Complex], mesh: &mut [Point]) -> Result<Totals, Error> {
    if mesh.len() != AREA || wave.len() != AREA {
        return Err(Error::Layout);
    }
    let mut sums = Totals::default();
    for (k, point) in mesh.iter_mut().enumerate() {
        let (a, b) = (wave[k], wave[AREA - 1 - k]);
        let s = a.norm() + b.norm();
        let z = 2 * (a.re as i64 * b.re as i64 + a.im as i64 * b.im as i64);
        sums.mass = sums.mass.checked_add(s).ok_or(Error::Overflow)?;
        sums.spin_z = sums.spin_z.checked_add(z).ok_or(Error::Overflow)?;
        if (3 * GRID / 8..5 * GRID / 8).contains(&(k % GRID)) {
            sums.stripe = sums.stripe.checked_add(s).ok_or(Error::Overflow)?;
        }
        let sample = ((s + (1 << 28)) >> 29).min(100000) as usize;
        let balance = if s == 0 { 0 } else { 128 * z / s };
        *point = Point::new(short(sample * 2) as u16, balance as i16)?;
    }
    Ok(sums)
}
