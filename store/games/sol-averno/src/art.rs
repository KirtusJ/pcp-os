use crate::raster::Material;
include!("../data/glyph.rs");
const MASK: &[u8] = include_bytes!("../data/font.bin");
fn font(h: i32) -> usize {
    let high = HEIGHTS.partition_point(|&k| k <= h);
    high.saturating_sub(1) * 95
}
pub fn width(s: &str, h: i32) -> i32 {
    let f = font(h);
    (1 + s
        .bytes()
        .map(|c| GLYPHS[f + c.clamp(32, 126) as usize - 32][5])
        .sum::<i32>())
        / 2
}
#[inline(always)]
fn blend(a: u32, b: u32, v: u32) -> u32 {
    let j = 256 - v;
    (((a & 0xff00ff) * j + (b & 0xff00ff) * v) >> 8 & 0xff00ff)
        | (((a & 0xff00) * j + (b & 0xff00) * v) >> 8 & 0xff00)
}
// Queue captions only. Draw with native display glyphs after the 3D upscale.
#[derive(Clone, Copy)]
struct Label {
    x: i32,
    y: i32,
    h: i32,
    c: u32,
    n: usize,
    buf: [u8; 256],
}
static mut LABELS: [Label; 256] = [Label {
    x: 0,
    y: 0,
    h: 0,
    c: 0,
    n: 0,
    buf: [0; 256],
}; 256];
static mut N: usize = 0;
pub fn text(_p: &mut [u32], x: i32, y: i32, h: i32, c: u32, s: &str) {
    unsafe {
        if N >= 256 {
            return;
        }
        let l = &mut LABELS[N];
        N += 1;
        l.x = x * 2;
        l.y = y * 2;
        l.h = h;
        l.c = c;
        l.n = s.len().min(256);
        l.buf[..l.n].copy_from_slice(&s.as_bytes()[..l.n]);
    }
}
pub fn flush(p: &mut [u32]) {
    unsafe {
        for i in 0..N {
            let l = &LABELS[i];
            paint(p, l.x, l.y, l.h, l.c, &l.buf[..l.n]);
        }
        N = 0;
    }
}
fn paint(p: &mut [u32], mut x: i32, y: i32, h: i32, c: u32, s: &[u8]) {
    let f = font(h);
    for &b in s {
        let [off, w, n, dx, dy, step] = GLYPHS[f + b.clamp(32, 126) as usize - 32];
        let left = x + dx;
        let top = y + dy;
        for r in 0.max(-top)..n.min(1080 - top) {
            for j in 0.max(-left)..w.min(1920 - left) {
                let a = MASK[(off + r * w + j) as usize] as u32;
                if a > 0 {
                    let k = ((r + top) * 1920 + j + left) as usize;
                    p[k] = if a == 255 { c } else { blend(p[k], c, a) };
                }
            }
        }
        x += step;
    }
}
// These tables are built at boot by Rust code inside PCP-OS, never loaded from an image.
const W: usize = 1920;
const H: usize = 268;
static mut SKY: [u32; W * H] = [0; W * H];
static mut MAT: [u8; 17 * 65536] = [0; 17 * 65536];
pub fn bytes() -> &'static [u8] {
    unsafe { &*(&raw const MAT) }
}
pub fn material(id: usize) -> Material<'static> {
    let i = id.min(16) * 65536;
    Material::new(bytes()[i..i + 65536].try_into().unwrap())
}
fn rgb(r: i32, g: i32, b: i32) -> u32 {
    ((r.clamp(0, 255) as u32) << 16) | ((g.clamp(0, 255) as u32) << 8) | b.clamp(0, 255) as u32
}
fn add(c: u32, r: i32, g: i32, b: i32) -> u32 {
    rgb(
        (c >> 16) as i32 + r,
        ((c >> 8) & 255) as i32 + g,
        (c & 255) as i32 + b,
    )
}
fn tint(c: u32, t: i32) -> u32 {
    rgb(
        (c >> 16) as i32 * t / 256,
        ((c >> 8) & 255) as i32 * t / 256,
        (c & 255) as i32 * t / 256,
    )
}
fn cap(table: &mut [u8]) {
    let colors = [
        0x252836, 0x990c03, 0x091621, 0x9c8877, 0x121219, 0xff2110, 0xffedc9, 0xff5207, 0x411e4e,
        0xd39849, 0x38d9ff, 0x585157, 0x60814c, 0xcb7550, 0x353e4b, 0x485135, 0x273028,
    ];
    for j in 0..128i32 {
        for i in 0..128i32 {
            let x = i * 4 - 254;
            let y = j * 4 - 254;
            let z = (65536 - x * x - y * y).max(0).isqrt();
            let (u, v) = (2 * x * z / 256, 2 * y * z / 256);
            let rim = (256 - z) * (256 - z) / 256 * (256 - z) / 256;
            let peak = |x: i32, w: i32| (256 - (x.abs() * 256 / w)).max(0);
            let strip = |x: i32, w: i32| (256 - (x.abs() - w) * 40).clamp(0, 256);
            let d = 29 + (-x * 6 + y * 8 + z * 4).max(0) / 12 + (x * 9 + z * 4).max(0) / 70;
            let orange = peak(v - 24, 45) * (95 + u / 4) / 256 + peak(v - 10, 5) + rim * 2 / 3;
            let blue = v.max(0) * v.max(0) / 550 + strip(u + 207 + v / 8, 10) * strip(v, 154) / 212;
            let roof = strip(v - 160 + u / 4, 9) * strip(u + 42, 142) / 240
                + strip(u - 180 + v / 10, 7) * strip(v - 28, 130) / 185
                + peak(v - 56 + u / 4, 20) * strip(u + 58, 90) / 530
                + peak(v - 84 + u / 4, 5) * strip(u + 68, 77) / 360
                + peak(v + 132, 26) / 5;
            for k in 0..17 {
                let spec = [
                    75, 149, 145, 208, 12, 0, 0, 0, 173, 202, 0, 30, 41, 14, 83, 18, 29,
                ][k];
                let c = if spec == 0 {
                    let e = peak(v - 32, 110);
                    add(tint(colors[k], 226 + z / 5), e / 3, e / 3, e / 2)
                } else {
                    let r = (orange * 265 + blue * 144 + roof * 239) * spec / 65536;
                    let g = (orange * 95 + blue * 183 + roof * 222) * spec / 65536;
                    let b = (orange * 39 + blue * 251 + roof * 196) * spec / 65536;
                    {
                        let m = if k == 1 {
                            d * (232 + (90 - y).abs() / 4) / 256
                        } else {
                            d
                        };
                        let m = if k >= 12 {
                            (m * 9 / 10 + 54 + hash(i, j) % 14).min(340)
                        } else {
                            m
                        };
                        let shade = if k == 1 {
                            ((v + 315) * 256 / 300).clamp(140, 256)
                        } else {
                            256
                        };
                        let a = tint(add(tint(colors[k], m), r, g, b), shade);
                        if k == 2 {
                            tint(a, if v < 20 { 98 } else { 168 })
                        } else {
                            a
                        }
                    }
                };
                let at = k * 65536 + ((j * 128 + i) * 4) as usize;
                table[at..at + 4].copy_from_slice(&c.to_le_bytes());
            }
        }
    }
}
fn hash(x: i32, y: i32) -> i32 {
    let mut a = (x as u32).wrapping_mul(0x85ebca6b) ^ (y as u32).wrapping_mul(0xc2b2ae35);
    a = (a ^ (a >> 16)).wrapping_mul(0x7feb352d);
    a = (a ^ (a >> 15)).wrapping_mul(0x846ca68b);
    (a >> 24) as i32
}
fn noise(x: i32, y: i32, shift: u32) -> i32 {
    let (a, b) = (x >> shift, y >> shift);
    let curve = |t: i32| {
        let n = (t & ((1 << shift) - 1)) * 256 >> shift;
        n * n * (768 - 2 * n) >> 16
    };
    let (u, v) = (curve(x), curve(y));
    let mix = |p: i32, q: i32, f: i32| p + ((q - p) * f >> 8);
    mix(
        mix(hash(a, b), hash(a + 1, b), u),
        mix(hash(a, b + 1), hash(a + 1, b + 1), u),
        v,
    )
}
fn clouds(px: i32, y: i32) -> u32 {
    let x = px - 960;
    let dy = y - 96;
    let d8 = ((x * x + dy * dy) * 64).isqrt();
    let d = d8 / 8;
    let edge = d8 - 309;
    // Ridged smoke, warm backscatter, pale corona over a cooler storm front.
    let a = px + noise(px, y * 2, 7) / 6;
    let b = 2 * y + noise(px + 132, y * 3, 6) / 4;
    let n = (noise(a, b, 7) * 9
        + noise(a, b, 6) * 6
        + noise(a, b, 5) * 4
        + noise(a, b, 4) * 3
        + noise(a, b, 3) * 2
        + noise(a, b, 2)
        + hash(px, y) / 5)
        / 25;
    let oc = (n - 97).clamp(0, 110);
    let t = (y * 150 / 268 + 7800 / (d + 48) - oc / 2).clamp(0, 250);
    let l = (28000 / (edge.abs() + 100) - 8).max(0);
    let scatter = ((t + 55) * (155 - oc) / 265).max(0);
    let base = rgb(
        8 + t * t / 115 + scatter / 3,
        15 + t * t / 295 + scatter / 4,
        29 + t / 5 + scatter / 4,
    );
    let mut c = add(base, l * 3 / 2, l * 2 / 3, l / 3);
    if edge < 0 {
        let haze = 1700 / (10 - edge);
        c = rgb(
            24 + haze + n / 9,
            15 + haze / 2 + n / 14,
            23 + haze / 3 + n / 12,
        );
    }
    let k = (250 - edge.abs() * 18).max(0);
    c = add(c, k * 2, k * 2, k * 3 / 2);
    if edge > 0 && edge < 76 {
        c = add(c, (76 - edge) * 3, (76 - edge) * 2, 76 - edge);
    }
    c
}
fn put(p: &mut [u32], x: i32, y: i32, c: u32) {
    if (y as usize) < H {
        p[y as usize * W + x.rem_euclid(1920) as usize] = c;
    }
}
fn city(p: &mut [u32]) {
    for y in 0..H {
        for x in 0..W {
            p[y * W + x] = clouds(x as i32, y as i32);
        }
    }
    // Multiple depth planes with individually stepped setbacks, mullions, aerials, and recessed windows.
    for layer in 0..4 {
        let mut x = -40;
        let mut i = 0;
        while x < 1920 {
            let r = hash(i, 741 + layer);
            let q = hash(i, 234 + layer);
            let dist = (x - 960i32).abs();
            let w = 4 + layer * 3 + q * (layer + 1) / 40;
            let ht = 8 + (r * (15 + layer * 6) / 55) * (120 + dist.min(220)) / 325 + layer * 5;
            let h = if dist < 55 { ht / 3 } else { ht };
            let top = 268 - h * 2 / 5;
            let base = [0xb34f37, 0x682b2d, 0x321e2c, 0x131526][layer as usize];
            let base = add(base, r / 16, r / 42, r / 35);
            let side = w * (q % 5 + 3) / 10;
            for j in 0..w {
                let y0 = top
                    + if j < w / 5 || j >= w * 4 / 5 {
                        q % 9
                    } else {
                        0
                    };
                for y in y0..268 {
                    let mut c = tint(base, if j > side { 172 } else { 254 });
                    let lamp = hash((x + j) / 2, y / 3);
                    if (y - y0) % (layer + 2) == 1
                        && j > 0
                        && j < w - 1
                        && j % 4 != 0
                        && lamp > 153 - layer * 9
                    {
                        c = blend(
                            c,
                            if q % 6 == 0 { 0x70ccec } else { 0xffb265 },
                            (lamp - 90) as u32,
                        );
                    }
                    if j == side || y == y0 || j == 0 {
                        c = add(c, 43, 19, 8);
                    }
                    if y == y0 + 2 && r % 4 == 0 {
                        c = 0xff8243;
                    }
                    put(p, x + j, y, c);
                }
            }
            if q % 3 == 0 {
                for y in top - 8..top + 2 {
                    put(p, x + w / 2, y, base);
                }
                put(p, x + w / 2, top - 9, 0xc46b57);
            }
            x += w + q % 5;
            i += 1;
        }
    }
    // Spires break the skyline into clusters, leaving an open sightline below the eclipse.
    for (x, h, w) in [
        (722, 133, 13),
        (749, 186, 21),
        (777, 118, 9),
        (1098, 112, 11),
        (1125, 168, 16),
        (1149, 135, 10),
        (465, 191, 25),
        (1452, 181, 18),
        (264, 149, 16),
        (1731, 130, 15),
    ] {
        for j in -w..=w {
            let a: i32 = j;
            let t = a.abs() * 100 / w;
            let top = 268 - h * 2 / 5
                + if t < 24 {
                    t * 2
                } else if t < 64 {
                    46 + t / 3
                } else {
                    45 + (t - 77).abs() * 2
                };
            for y in top..268 {
                let mut c = if j < 0 { 0x140f1b } else { 0x271220 };
                if t == 0 || t > 88 || t % 17 < 6 {
                    c = 0x361725;
                }
                if (t < 8 || t > 60 && t < 71) && y > top + 27 && hash(x + j, y / 14) > 34 {
                    c = 0xb36b41;
                }
                if j.signum() == (960 - x).signum() && t >= 93 {
                    c = 0xd58855
                }
                put(p, x + j, y, c);
            }
        }
    }
    for i in 0..1900 {
        let x = hash(i, 116) * 7 + hash(i, 114) / 2;
        let y = hash(i, 70) + 8;
        if hash(i, 4) > 190 {
            put(p, x, y, if i % 4 == 0 { 0xffb347 } else { 0xda5032 });
        }
    }
}
static mut WET: [u8; 256 * 256] = [0; 65536];
#[inline(always)]
pub fn wet(u: i32, v: i32) -> i32 {
    unsafe { WET[((u & 255) | ((v & 255) << 8)) as usize] as i32 }
}
fn glaze() {
    for y in 0..256 {
        for x in 0..256 {
            let n = hash(x, y);
            let t = noise(x, 3 * y, 4) + noise(x * 3, y * 8, 4) + noise(x, y, 5) + n * 2;
            unsafe {
                WET[(y * 256 + x) as usize] = (t / 5) as u8;
            }
        }
    }
    let sky = unsafe { &mut *(&raw mut SKY) };
    for y in 0..268i32 {
        for x in 0..1920i32 {
            let i = (y * 1920 + x) as usize;
            let h = (y - 96).max(0);
            let dx = x - 960;
            let scatter = 31000 / (dx * dx / 24 + 650);
            let v = h * (50 + scatter) / 164;
            sky[i] = add(
                blend(sky[i], 0x886353, (h * h / 280) as u32),
                v,
                v / 2,
                v / 4,
            );
        }
    }
}
pub fn boot() {
    unsafe {
        cap(&mut *(&raw mut MAT));
        city(&mut *(&raw mut SKY));
    }
    matte_caps();
    prepare_sky();
    crate::game::island::cook();
    glaze();
    build_district();
    crate::log(b"SOL NATIVE SKY AND 17 MATCAPS READY\n");
}
pub fn sky(p: &mut [u32], shift: i32, horizon: i32) {
    let h = horizon.clamp(1, 540) as usize;
    let sky = unsafe { &*(&raw const SKY) };
    let dx = (325 + shift).rem_euclid(1920) as usize;
    for y in 0..h {
        let ty = if y < 140 {
            y
        } else {
            140 + (y - 140) * 128 / (h - 140)
        };
        let start = ty * W + dx;
        let n = 960.min(W - dx);
        let row = &mut p[y * 960..y * 960 + 960];
        row[..n].copy_from_slice(&sky[start..start + n]);
        if n < 960 {
            row[n..].copy_from_slice(&sky[ty * W..ty * W + 960 - n]);
        }
    }
    p[h * 960..].fill(0x17151d);
}
// Districts are indexed by world chainage. Two fa?ades share each front corner.
// Camera space uses centimetres as in the vehicle model. Clip to the road depth.
static mut WALLS: [[u32; 256 * 256]; 6] = [[0; 65536]; 6];
// Dedicated 4x-vertical-resolution street-level podium/storefront banks (256x128, sv=0 ground -> sv=127 cornice).
static mut STOREFRONTS: [[u32; 256 * 128]; 6] = [[0; 32768]; 6];

#[inline(always)]
fn sample_sky_refl(u: i32, v_sky: i32) -> u32 {
    let sky = unsafe { &*(&raw const SKY) };
    let sx = (720 + u * 3).rem_euclid(1920) as usize;
    let sy = v_sky.clamp(0, 267) as usize;
    sky[sy * W + sx]
}

#[inline(always)]
fn shade_mul(c: u32, mul: i32) -> u32 {
    let m = mul.clamp(0, 384);
    let r = (((c >> 16) & 255) as i32 * m) >> 8;
    let g = (((c >> 8) & 255) as i32 * m) >> 8;
    let b = ((c & 255) as i32 * m) >> 8;
    rgb(r, g, b)
}

/// Interior-mapped contemporary room/suite window color with dusk sky reflection,
/// recessed ceiling lighting, drapes/columns, and warm-cool architectural variety.
fn glass_bay(
    arch: usize,
    u: i32,
    y: i32,
    fx: i32,
    fy: i32,
    bay: i32,
    win_top: i32,
    win_bot: i32,
    base_glass: u32,
    refl_strength: u32,
) -> u32 {
    let room_x = u / bay + (arch as i32) * 97;
    let room_y = (y >> 4) + (arch as i32) * 31;
    let h0 = hash(room_x, room_y);
    let h1 = hash(room_x + 19, room_y * 3 + 7);
    let win_h = (win_bot - win_top).max(1);
    let wy = ((fy - win_top) * 256) / win_h; // 0 = window top, 255 = window sill
    let wx = (fx * 256) / bay.max(1);

    // 1. Exterior dusk sky & burning-eclipse reflection swept across curved/faceted glass
    let sky_v = (48 + ((y * 5 + u * 2) & 127) + (wy >> 2)).clamp(24, 245);
    let sky_c = sample_sky_refl(u + (arch as i32) * 83, sky_v);
    let fresnel = (refl_strength as i32 + ((256 - wy) >> 3)).clamp(48, 220) as u32;
    let mut c = blend(base_glass, sky_c, fresnel);

    // Subtle interior depth darkening on unlit rooms (ceiling soffit + dark rear wall)
    let room_dark = if wy < 42 { 195 } else { 235 - (wy >> 3) };
    c = shade_mul(c, room_dark);

    // 2. Multi-layered lit interiors (ceilings, pendant lamps, curtains/blinds, structural piers)
    let lit_thresh = match arch {
        0 => 152, // Luxury hotel suites: warmly populated at dusk
        1 => 160, // Glass curtain-wall offices & lofts
        2 => 162, // Coastal terrace apartments
        3 => 168, // Dark baroque residences
        4 => 148, // Bright boutique hotel & mezzanine lounges
        _ => 172, // Monolithic slate lofts
    };
    if h0 > lit_thresh {
        let warm_palette = [0xffcf92, 0xf6b372, 0xffdfb0, 0x9fd8e6, 0xffe4bc];
        let tint_col = if arch == 1 && h1 % 5 == 0 {
            0x9ed9e8 // Crisp modern architectural office daylight
        } else if arch == 3 && h1 % 4 == 0 {
            0xf09260 // Warm amber lounge glow
        } else {
            warm_palette[(h1 as usize) % warm_palette.len()]
        };

        // Depth perspective inside room: brightest near ceiling light strip, soft gradient down to floor
        let ceiling_glow = if wy < 68 {
            245 - wy
        } else if wy < 195 {
            195 - ((wy - 68) >> 1)
        } else {
            115 // Floor / furniture silhouette band at bottom of room
        };
        let strength = (((h0 - lit_thresh) * 2 + 85).min(235) * ceiling_glow) >> 8;
        let mut interior = shade_mul(tint_col, strength + 40);

        // Curtains / vertical blinds on window sides & occasional interior divider column
        if (h1 & 3) == 0 && (wx < 56 || wx > 200) {
            interior = shade_mul(interior, 118); // Soft sheer drape framing window edges
        } else if (h1 & 7) == 1 && (wy & 15) < 4 {
            interior = shade_mul(interior, 155); // Modern horizontal blinds
        }
        // Subtle furniture / desk / planter silhouette at bottom third of room
        if wy > 175 && hash(room_x * 7 + (wx >> 5), room_y) > 138 {
            interior = shade_mul(interior, 92);
        }
        // Bright interior ceiling cove / chandelier highlight dot
        if wy > 18 && wy < 50 && (wx - 128).abs() < 46 && h1 > 110 {
            interior = add(interior, 42, 34, 22);
        }

        // Composite interior behind glass reflection (glass reflection remains visible!)
        let glass_mix = ((256 - fresnel as i32) * 215 >> 8).clamp(80, 225) as u32;
        c = blend(c, interior, glass_mix);
    }

    // Crisp recessed frame shadow along top lintel and left jamb
    if fy == win_top {
        c = shade_mul(c, 110);
    } else if fx == 1 {
        c = shade_mul(c, 145);
    }
    c
}

/// Builds 6 cohesive, layered contemporary high-rise textures (`WALLS`) and 6 matching
/// high-resolution street-level hotel/boutique/gallery podium textures (`STOREFRONTS`).
pub fn build_district() {
    let walls = unsafe { &mut *(&raw mut WALLS) };
    let stores = unsafe { &mut *(&raw mut STOREFRONTS) };

    // -------------------------------------------------------------------------
    // PART 1: UPPER TOWER FACADES (6 distinct architectural archetypes, 256x256)
    // -------------------------------------------------------------------------
    for arch in 0..6usize {
        let a = &mut walls[arch];
        for u in 0..256i32 {
            for y in 0..256i32 {
                let grain = noise(u * 2 + (arch as i32) * 41, y * 2, 4);
                let macro_n = noise(u + (arch as i32) * 73, y, 6);
                let stone_var = ((grain - 128) >> 3) + ((macro_n - 128) >> 4);
                let c = match arch {
                    // 0: PALAZZO AVERNO ? Honed warm travertine piers, bronze mullions & recessed hotel loggias
                    0 => {
                        let bay = 32;
                        let floor_h = 16;
                        let fx = u & 31;
                        let fy = y & 15;
                        let pier = fx < 6 || fx >= bay - 3;
                        let spandrel = fy < 3 || fy >= floor_h - 2;
                        if pier || spandrel {
                            // Honed Italian travertine with ashlar coursing & bevel highlight
                            let course = if (y & 7) == 0 || (u & 15) == 0 {
                                -14
                            } else {
                                0
                            };
                            let mut st = add(
                                0x9a8474,
                                stone_var + course,
                                stone_var + course,
                                (stone_var >> 1) + course,
                            );
                            // Deep shadow soffit right under slab lip; warm dusk light on top edge
                            if fy == 0 {
                                st = shade_mul(st, 128);
                            } else if fy == floor_h - 2 {
                                st = add(st, 28, 22, 16);
                            } else if fx == 6 || fx == bay - 4 {
                                st = 0x3b2c26; // Anodized bronze reveal
                            }
                            st
                        } else if fy == 11 || fy == 12 {
                            // Recessed glass balcony top rail catching sunset chrome glint
                            if fy == 11 {
                                0xc9b098
                            } else {
                                0x3f4e5e
                            }
                        } else {
                            let mut g =
                                glass_bay(0, u, y, fx - 6, fy, bay - 9, 3, 14, 0x1a202c, 118);
                            if fy > 12 {
                                // Frosted tinted balcony balustrade glass over lower window
                                g = blend(g, 0x2a3644, 112);
                            }
                            g
                        }
                    }

                    // 1: OBSIDIAN SPIRE ? Floor-to-ceiling low-E curtain glass & slender bronze solar fins
                    1 => {
                        let bay = 16;
                        let fx = u & 15;
                        let fy = y & 15;
                        // Double-height illuminated mechanical/sky-terrace band every 8 floors
                        let mech_band = (y & 127) >= 116;
                        if fx == 0 {
                            // Vertical bronze solar fin: lit edge + dark mullion groove
                            0x6d5646
                        } else if fx == 1 {
                            0x141720
                        } else if mech_band {
                            // Horizontal brushed-bronze acoustic louvers + subtle architectural cove glow
                            if fy == 1 || fy == 2 {
                                0xdca56c
                            } else if (y & 1) == 0 {
                                0x262833
                            } else {
                                0x13151d
                            }
                        } else if fy == 0 {
                            0x141822
                        } else if fy == 1 || fy == 2 {
                            // Glass spandrel strip reflecting the dusk horizon
                            blend(0x1f2b3a, sample_sky_refl(u + 90, 96 + (y & 63)), 140)
                        } else {
                            glass_bay(1, u, y, fx - 2, fy, bay - 2, 3, 15, 0x152232, 148)
                        }
                    }

                    // 2: RIVIERA TERRACES ? Sculpted coastal white-sand concrete slabs & deep shaded balconies
                    2 => {
                        let bay = 32;
                        let fx = u & 31;
                        let fy = y & 15;
                        // Sweeping continuous horizontal architectural slab ribbons (Miami/Monaco look)
                        if fy < 4 {
                            let mut slab = add(0xb29e90, stone_var, stone_var, stone_var);
                            if fy == 0 {
                                slab = add(slab, 24, 18, 12); // Sunlit top parapet lip
                            } else if fy == 3 {
                                slab = shade_mul(slab, 118); // Deep cast overhang shadow
                            }
                            slab
                        } else if fy == 4 {
                            // Deep recessed balcony shadow soffit + warm recessed downlight dots
                            if fx == 10 || fx == 22 {
                                0xf4be7c
                            } else {
                                0x1c1922
                            }
                        } else if fx < 3 {
                            // Recessed structural terrace divider wall
                            add(0x6e605c, stone_var >> 1, stone_var >> 1, stone_var >> 1)
                        } else if fy >= 12 {
                            // Translucent coastal glass balcony rail + bright anodized top bar
                            if fy == 12 {
                                0xd8c6b6
                            } else {
                                let refl = sample_sky_refl(u + 40, 110 + (y & 47));
                                blend(0x283646, refl, 125)
                            }
                        } else {
                            glass_bay(2, u, y, fx - 3, fy, bay - 3, 5, 12, 0x1d2430, 108)
                        }
                    }

                    // 3: BRIMSTONE GALERIA ? Dark baroque fluted basalt pilasters & double-height bronze bays
                    3 => {
                        let fx = u & 31;
                        let fy = y & 31;
                        if fx < 6 || fx >= 30 {
                            // Fluted obsidian-basalt pilaster with warm dusk edge graze
                            let flute = match fx {
                                0 | 5 | 30 | 31 => -22,
                                2 | 4 => 14,
                                3 => -10,
                                _ => 6,
                            };
                            let mut st = add(
                                0x312a34,
                                stone_var + flute,
                                stone_var + flute,
                                stone_var + flute,
                            );
                            // Warm architectural uplight grazing up pilasters every 64 texels
                            let up = y & 63;
                            if up > 48 {
                                let glow = (up - 48) * 4;
                                st = add(st, glow, glow >> 1, glow >> 2);
                            }
                            st
                        } else if fx == 17 || fx == 18 {
                            // Slender center bronze mullion dividing twin tall palazzo windows
                            if fx == 17 {
                                0x7b5842
                            } else {
                                0x261d22
                            }
                        } else if fy < 5 || fy == 17 || fy == 18 {
                            // Recessed antique-bronze spandrel relief panel & mid-transom
                            let rib = if (fx & 3) == 0 { 18 } else { -8 };
                            let mut br = add(
                                0x684b3c,
                                rib + (stone_var >> 1),
                                (rib >> 1) + (stone_var >> 1),
                                stone_var >> 2,
                            );
                            if fy == 0 || fy == 17 {
                                br = 0x16121a;
                            } else if fy == 4 || fy == 18 {
                                br = add(br, 26, 18, 10);
                            }
                            br
                        } else {
                            let sub_fx = if fx < 17 { fx - 6 } else { fx - 19 };
                            let sub_fy = if fy < 17 { fy } else { fy - 14 };
                            glass_bay(3, u, y, sub_fx, sub_fy, 11, 5, 17, 0x161824, 112)
                        }
                    }

                    // 4: SOLARIS PLAZA ? Warm amber solar-glass tower with champagne titanium sun-louvers
                    4 => {
                        let bay = 16;
                        let fx = u & 15;
                        let fy = y & 15;
                        if fx < 2 {
                            // Brushed champagne-titanium vertical column
                            if fx == 0 {
                                0x9b8778
                            } else {
                                0x3b3230
                            }
                        } else if fy < 3 {
                            // Horizontal champagne sun-shade fin + cast shadow
                            if fy == 0 {
                                0xb49c88
                            } else if fy == 1 {
                                0x56463e
                            } else {
                                0x1f191d
                            }
                        } else {
                            // Amber-bronze reflective solar glazing
                            let mut g =
                                glass_bay(4, u, y, fx - 2, fy, bay - 2, 3, 15, 0x2e2124, 156);
                            if fy == 4 {
                                g = blend(g, 0xe8a872, 48); // Warm sky-glint catch along upper pane
                            }
                            g
                        }
                    }

                    // 5: MARINA MONOLITH ? Architectural slate concrete panels, copper window reveals & sky-gardens
                    _ => {
                        let bay = 32;
                        let fx = u & 31;
                        let fy = y & 15;
                        let major_pier = fx < 8 || fx >= bay - 2;
                        let slab = fy < 3;
                        if major_pier || slab {
                            let seam = if fy == 0 || fx == 0 || ((y & 7) == 0 && fx < 8) {
                                -16
                            } else {
                                0
                            };
                            let mut sl = add(
                                0x464854,
                                stone_var + seam,
                                stone_var + seam,
                                stone_var + seam,
                            );
                            if fx == 7 || fx == bay - 2 {
                                sl = 0x8e5c44; // Brushed copper window reveal edge
                            } else if fy == 2 {
                                sl = shade_mul(sl, 130);
                            }
                            sl
                        } else {
                            // Occasional recessed dark-emerald sky-planter niche
                            let niche = hash((u >> 5) + 17, (y >> 4) + 53) > 218;
                            if niche && fy >= 11 {
                                let leaf = noise(u * 4, y * 4, 3);
                                rgb(18 + (leaf >> 4), 46 + (leaf >> 2), 34 + (leaf >> 3))
                            } else {
                                glass_bay(5, u, y, fx - 8, fy, bay - 10, 3, 15, 0x1a222e, 132)
                            }
                        }
                    }
                };

                // Clean sky-band accent cornice at texture top (seam-free horizontal tiling)
                let final_c = if y < 2 {
                    match arch {
                        0 | 2 => 0xd9bfa4,
                        1 | 4 => 0xdea66c,
                        3 => 0xc47e54,
                        _ => 0x8e8896,
                    }
                } else {
                    c
                };
                a[(u * 256 + y) as usize] = final_c;
            }
        }
    }

    // -------------------------------------------------------------------------
    // PART 2: STREET-LEVEL LUXURY PODIUMS, HOTELS & STOREFRONTS (256x128)
    // `sv = 0` is sidewalk ground contact (0 cm); `sv = 127` is podium cornice (640 cm).
    // -------------------------------------------------------------------------
    for arch in 0..6usize {
        let s = &mut stores[arch];
        for u in 0..256i32 {
            for sv in 0..128i32 {
                let grain = noise(u * 2 + (arch as i32) * 29, sv * 2, 3);
                let stone_n = (grain - 128) >> 3;

                // Ground-floor architectural bay layout (all exact power-of-2 divisors of 256 -> zero wrap seams!)
                let bay = match arch {
                    0 | 1 | 4 | 5 => 64, // Grand hotel lobbies, flagship showrooms & galleries
                    _ => 32,             // Intimate coastal boutiques, espresso lounges & clubs
                };
                let fx = u % bay;
                let bay_id = u / bay + (arch as i32) * 19;
                let bh = hash(bay_id, 511);

                // Podium stone/metal material palette matched to its tower archetype
                let (pier_col, canopy_col, led_col, accent_col) = match arch {
                    0 => (0x927d6e, 0x2b2220, 0xffd18c, 0xc8a472), // Honed travertine + bronze canopy + warm gold LED
                    1 => (0x242834, 0x161822, 0xb8e2f0, 0x7a6250), // Dark anodized steel + crisp gallery white-cyan LED
                    2 => (0xa89588, 0x2d2424, 0xffc680, 0x8a4838), // Coastal limestone + bistro awning + amber LED
                    3 => (0x2d2630, 0x1c141c, 0xf27848, 0xb87648), // Fluted basalt + dark velvet canopy + ember LED
                    4 => (0x76645a, 0x262022, 0xffdf9e, 0xb69a82), // Champagne stone + titanium fascia + warm ivory LED
                    _ => (0x3f414c, 0x1d1e26, 0xe8a86a, 0x946248), // Architectural slate + copper trim + soft amber LED
                };

                let pier_w = match arch {
                    0 | 5 => 10,
                    1 | 4 => 6,
                    _ => 7,
                };
                let in_pier = fx < pier_w || fx >= bay - 2;

                let c = if sv < 8 {
                    // 0..40 cm: Grounded dark basalt plinth + sidewalk contact ambient occlusion!
                    let ao = 100 + sv * 18;
                    shade_mul(add(0x28242c, stone_n, stone_n, stone_n), ao)
                } else if sv < 14 {
                    // 40..70 cm: Beveled stone plinth cap & recessed metal kickplate
                    if sv == 13 {
                        add(pier_col, 24, 18, 12)
                    } else {
                        shade_mul(add(pier_col, stone_n, stone_n, stone_n), 185)
                    }
                } else if sv >= 118 {
                    // 590..640 cm: Top podium cornice molding transitioning cleanly into tower
                    if sv == 127 || sv == 126 {
                        add(pier_col, 28, 22, 16)
                    } else if sv == 118 {
                        shade_mul(pier_col, 115)
                    } else {
                        add(pier_col, stone_n, stone_n, stone_n)
                    }
                } else if sv >= 96 {
                    // 480..590 cm: Cantilevered canopy soffit, integrated linear cove light & fascia sign band
                    if sv < 100 {
                        // Deep dark shadow underside of cantilevered canopy
                        shade_mul(canopy_col, 115)
                    } else if sv < 103 {
                        // Crisp thin integrated architectural LED cove strip (subtle per-bay breaks!)
                        if !in_pier {
                            led_col
                        } else {
                            shade_mul(canopy_col, 150)
                        }
                    } else if sv < 110 {
                        // Sleek dark anodized canopy fascia with minimalist illuminated boutique sign motif
                        let mut f = add(canopy_col, stone_n >> 1, stone_n >> 1, stone_n >> 1);
                        let mid = bay / 2;
                        let dx_mid = (fx - mid).abs();
                        if sv >= 105
                            && sv <= 107
                            && dx_mid < bay / 4
                            && ((fx + bay_id) % 3 != 0)
                            && bh > 70
                        {
                            // Subtle abstract illuminated brand lettering bar (modern minimalist luxury)
                            f = blend(f, led_col, 175);
                        }
                        f
                    } else {
                        // Upper mezzanine transom band / architectural louver frieze
                        if in_pier {
                            add(pier_col, stone_n, stone_n, stone_n)
                        } else if (sv & 1) == 0 {
                            blend(0x1e202c, sample_sky_refl(u + 40, 140), 90)
                        } else {
                            shade_mul(accent_col, 140)
                        }
                    }
                } else if in_pier {
                    // Structural stone/bronze columns between storefronts with architectural sconce uplighting!
                    let col_cx = pier_w / 2;
                    let col_dx = (fx - col_cx).abs();
                    let fluting = if col_dx == 0 {
                        12
                    } else if col_dx == 2 {
                        -10
                    } else {
                        0
                    };
                    let mut st = add(
                        pier_col,
                        stone_n + fluting,
                        stone_n + fluting,
                        stone_n + fluting,
                    );

                    // Warm architectural wall-washer sconce mounted at sv = 52 casting soft V-cones up & down!
                    let dy_s = (sv - 52).abs();
                    if dy_s < 28 && col_dx <= 3 {
                        let cone = ((28 - dy_s) * (4 - col_dx)) * 3 / 4;
                        st = add(st, cone, (cone * 2) / 3, cone / 3);
                    }
                    if dy_s <= 2 && col_dx <= 1 {
                        st = led_col; // Crisp sconce luminaire jewel
                    }
                    // Cast shadow right below canopy
                    if sv > 88 {
                        st = shade_mul(st, 165);
                    }
                    st
                } else {
                    // 70..480 cm: LAYERED LUXURY STOREFRONT / HOTEL LOBBY / GALLERY INTERIOR + GLASS REFLECTION!
                    let in_w = (bay - pier_w - 2).max(1);
                    let lx = fx - pier_w;
                    let wx = (lx * 256) / in_w;
                    let wy = ((sv - 14) * 256) / 82; // 0 = bottom of window, 255 = top under canopy

                    // Shop-interior lighting temperature varies organically per storefront bay
                    let shop_col = match (arch + (bh as usize % 3)) % 5 {
                        0 => 0xffcf92, // Warm luxury hotel lobby marble & gold
                        1 => 0xf2f0eb, // Bright modern gallery / flagship boutique white
                        2 => 0xf6a964, // Cozy coastal espresso & bistro amber
                        3 => 0xc4e2ec, // Sleek contemporary tech / watch showroom cool-white
                        _ => 0xf28d62, // Moody dark-baroque lounge ember-gold
                    };

                    // Build layered interior scene behind the shop glass:
                    // - Ceiling recessed downlights at wy > 215
                    // - Lit back display wall with vertical spotlight cones
                    // - Darker display pedestals / lounge tables / interior plants near bottom (wy < 95)
                    let mut interior = shade_mul(shop_col, 130 + (wy >> 2));
                    let spot_dx = ((wx & 63) - 32).abs();
                    let spot_cone = (40 - spot_dx).max(0) * (120 + (wy >> 1)) >> 8;
                    interior = add(
                        interior,
                        spot_cone,
                        (spot_cone * 4) / 5,
                        (spot_cone * 2) / 3,
                    );

                    // Illuminated recessed ceiling fixtures
                    if wy > 224 {
                        interior = if spot_dx < 10 {
                            add(shop_col, 55, 50, 40)
                        } else {
                            shade_mul(interior, 115) // Shadowed ceiling soffit
                        };
                    }

                    // Interior architectural details by bay: display vitrines, framed art, or lobby desk
                    if wy < 78 {
                        if (wx > 32 && wx < 92) || (wx > 164 && wx < 224) {
                            // Sculpted boutique pedestal / cafe counter / seating silhouette
                            interior = shade_mul(interior, 95);
                            if wy > 68 {
                                interior = add(interior, 36, 28, 18); // Lit tabletop / pedestal top catchlight
                            }
                        } else if (wx - 128).abs() < 26 && wy < 140 {
                            // Double glass lobby doorway frame
                            interior = shade_mul(interior, 135);
                        }
                    } else if wy > 115 && wy < 185 && (wx > 42 && wx < 98 || wx > 158 && wx < 214) {
                        // Illuminated gallery art frame or backlit boutique shelving niche
                        interior = add(interior, 28, 22, 16);
                    }

                    // Subtle dark shadow from overhead awning / canopy cast onto top of window
                    if wy > 236 {
                        interior = shade_mul(interior, 110);
                    }

                    // Exterior reflection of Sol Averno dusk sky & street horizon across the storefront glass!
                    let refl_sky = sample_sky_refl(u * 2 + (arch as i32) * 111, 210 - (wy >> 1));
                    // Diagonal specular reflection glint across large glass pane
                    let diag = ((lx * 3 + sv * 2) & 63) - 32;
                    let diag_glint = (18 - diag.abs()).max(0) * 3;
                    let refl_c = add(refl_sky, diag_glint, (diag_glint * 3) / 4, diag_glint / 2);

                    // Physically grounded glass mix: slightly more reflective at top, clearer into warm shop at eye level
                    let refl_amt = (78 + (wy >> 2)).clamp(70, 155) as u32;
                    let mut glass = blend(interior, refl_c, refl_amt);

                    // Slender anodized bronze/black mullion & door stiles
                    if lx == 0 || lx == in_w - 1 || lx == in_w / 2 {
                        glass = 0x16141c;
                    } else if sv == 14 || sv == 15 {
                        glass = accent_col; // Crisp brushed window sill
                    } else if arch == 2 && sv >= 82 {
                        // Coastal striped boutique fabric awning tucked below cornice
                        let stripe = if ((fx >> 2) & 1) == 0 {
                            0x6b282b
                        } else {
                            0x251d24
                        };
                        glass = shade_mul(stripe, 155 + (sv - 82) * 7);
                    }
                    glass
                };

                s[(u * 128 + sv) as usize] = c;
            }
        }
    }
}

// Vertical scan conversion with perspective-correct horizontal texture sampling,
// cohesive multi-face building identity, directional 3D lighting, crown setbacks,
// and high-resolution street-level hotel/storefront podiums.
pub fn facade(
    p: &mut [u32],
    z: &mut [i32],
    f: i32,
    h: i32,
    x0: i32,
    d0: i32,
    x1: i32,
    d1: i32,
    base: i32,
    height: i32,
    style: usize,
    trim: i32,
) {
    if d0 < 160 || d1 < 160 {
        return;
    }
    let left = 480 + x0 * f / d0;
    let right = 480 + x1 * f / d1;
    if left == right {
        return;
    }
    let lo = left.min(right).max(0);
    let hi = left.max(right).min(960);
    if lo >= hi {
        return;
    }

    // Recover canonical building ID across front/side/rooftop-crown walls of the same parcel.
    let is_side = d0 != d1;
    let is_crown = base <= 0;
    let building_id = match (is_crown, is_side) {
        (false, false) => style,
        (false, true) => style.wrapping_sub(3),
        (true, false) => style.wrapping_sub(1),
        (true, true) => style.wrapping_sub(4),
    };
    let arch = building_id % 6;
    let variant = (building_id / 6) & 3;
    // Bay-aligned horizontal phase shift (multiple of 64) + exposure nuance eliminates clones with zero seams
    let u_phase = (((building_id / 6) & 3) * 64) as i32;
    let var_shade = [248, 256, 266, 240][variant];

    let img = unsafe { &(&*(&raw const WALLS))[arch] };
    let store = unsafe { &(&*(&raw const STOREFRONTS))[arch] };
    let crown_accent = [0xf2c27e, 0x9cd8e8, 0xf2d6b0, 0xf08a58, 0xffd28c, 0xd4a47c][arch];

    let r0 = (1 << 26) / d0;
    let r1 = (1 << 26) / d1;

    for x in lo..hi {
        let a = (x - left) * 4096 / (right - left);
        let inv = r0 + (((r1 - r0) as i64 * a as i64) >> 12) as i32;
        let inv_safe = inv.max(1);
        let d = (1 << 26) / inv_safe;
        let full = ((a as i64 * r1 as i64) / (16 * inv_safe as i64)).clamp(0, 255) as i32;
        let u_raw = (trim + ((256 - trim) * full >> 8)).clamp(0, 255);
        let u = ((u_raw + u_phase) & 255) as usize;
        let u_store = u;

        let bottom = h + base * f / d;
        let roof = bottom - height * f / d;
        let start = roof.max(0);
        let end = bottom.min(540);
        if start >= end {
            continue;
        }

        // Smooth directional 3D face shading:
        // Front faces receive dusk key light; boulevard sides sit in deeper architectural shadow
        // with warm eclipse grazing glow toward the far horizon and a crisp corner arris bevel.
        let mut col_shade = if is_side {
            212 + (full >> 3)
        } else {
            258 - ((x - 480).abs() >> 4)
        };
        if u_raw < 3 || u_raw > 252 {
            col_shade += 24; // Crisp lit architectural corner bevel
        }
        col_shade = (col_shade * var_shade) >> 8;

        // Smooth aerial-perspective dusk haze (warm golden-rose near eclipse axis, cool twilight at edges)
        let fog = (d / 88 - 14).clamp(0, 224) as u32;
        let eclipse_prox = (256 - ((x - 500).abs() * 256 / 480)).clamp(0, 256) as u32;
        let haze = blend(0x52394a, 0xa86b52, eclipse_prox);

        // Split column into upper tower/crown (Loop A) and 4x-res street-level storefront podium (Loop B)
        let podium_h_px = (640 * f / d).max(1);
        let podium_start = if is_crown {
            end
        } else {
            (bottom - podium_h_px).clamp(start, end)
        };

        let step = (d * 4096) / (f * 21).max(1);
        let mut v = (start - roof) * step;
        let mut k = (start * 960 + x) as usize;

        // Loop A: Upper architectural tower floors & illuminated rooftop crown setbacks
        let crown_band_end = (roof + (95 * f / d).clamp(2, 16)).min(podium_start);
        for y in start..podium_start {
            if inv > z[k] {
                let mut c = img[(u << 8) + ((v >> 12) & 255) as usize];
                c = shade_mul(c, col_shade);
                // Illuminated contemporary roofline & penthouse crown accent
                if y < crown_band_end {
                    let dy_r = y - roof;
                    if dy_r <= 1 {
                        c = blend(c, crown_accent, if is_crown { 205 } else { 155 });
                    } else if is_crown && dy_r < 6 {
                        c = blend(c, crown_accent, 75);
                    }
                }
                p[k] = blend(c, haze, fog);
                z[k] = inv;
            }
            k += 960;
            v += step;
        }

        // Loop B: High-resolution street-level hotel lobbies, boutiques, canopies & grounded plinth
        if podium_start < end {
            let sv_step = (128 * 4096) / podium_h_px;
            let mut sv = (bottom - 1 - podium_start).max(0) * sv_step;
            // Subtle warm boulevard streetlight/headlight bounce on close ground floors
            let street_shade = (col_shade + if d < 3600 { 16 } else { 0 }).min(290);
            for _ in podium_start..end {
                if inv > z[k] {
                    let raw = store[(u_store << 7) + ((sv >> 12).clamp(0, 127) as usize)];
                    let c = shade_mul(raw, street_shade);
                    p[k] = blend(c, haze, fog);
                    z[k] = inv;
                }
                k += 960;
                sv -= sv_step;
            }
        }
    }
}
// Single vehicle environment probe. Update before borrowing any car materials.
// Reflected panoramic lighting plus a local strip light indexed by boulevard position.
static mut COAT: [[u8; 65536]; 2] = [[0; 65536]; 2];
pub fn coat(glass: bool) -> Material<'static> {
    unsafe { Material::new(&(&*(&raw const COAT))[glass as usize]) }
}
pub fn illuminate(id: usize, shift: i32, station: i64) {
    let env = unsafe { &*(&raw const SKY) };
    let tables = unsafe { &mut *(&raw mut COAT) };
    let lamp = (station - 640 + 1280).rem_euclid(2560) as i32 - 1280;
    for j in 0..128i32 {
        for i in 0..128i32 {
            let x = i * 4 - 254;
            let y = j * 4 - 254;
            let nz = (65536 - x * x - y * y).max(0).isqrt();
            let rx = x * nz / 128;
            let ry = y * nz / 128;
            let u = (805 + shift + rx * 2).rem_euclid(1920) as usize;
            let row = (219 - ry * 4 / 5).clamp(0, 267) as usize;
            let sky = env[row * 1920 + u];
            let key = (256 - ((ry - 138 + rx / 4 + lamp / 7).abs() * 9)).max(0)
                * (1280 - lamp.abs())
                / 1280;
            let edge = (256 - nz) * (256 - nz) >> 8;
            let at = ((j * 128 + i) * 4) as usize;
            for (k, mat) in [id, 2].into_iter().enumerate() {
                let offset = mat * 65536 + at;
                let src = u32::from_le_bytes(bytes()[offset..offset + 4].try_into().unwrap());
                let weight = if k == 1 {
                    (42 + edge / 3 + ry.max(0) / 7).min(135)
                } else {
                    (11 + edge / 5 + ry.max(0) / 10).min(78)
                };
                let color = blend(src, sky, weight as u32);
                let light = if k == 1 { key / 5 } else { key / 4 };
                let out = add(color, light, light * 9 / 10, light * 4 / 5);
                tables[k][at..at + 4].copy_from_slice(&out.to_le_bytes());
            }
        }
    }
}

#[cfg(windows)]
pub fn queued(needle: &[u8]) -> bool {
    unsafe {
        LABELS[..N]
            .iter()
            .any(|l| l.buf[..l.n].windows(needle.len()).any(|s| s == needle))
    }
}

include!("sol_blocks.rs");
include!("sol_horizon.rs");

// Rough landscape materials. Avoid the studio clear-coat strip on foliage and basalt.
static mut LAND_CAP: [[u8; 65536]; 2] = [[0; 65536]; 2];
fn matte_caps() {
    let table = unsafe { &mut *(&raw mut LAND_CAP) };
    for y in 0..128i32 {
        for x in 0..128i32 {
            let a = x - 64;
            let b = y - 64;
            let height = (4096 - a * a - b * b).max(0).isqrt();
            let key = (b * 2 - a - height / 2).max(0);
            let rim = (38 - height).max(0);
            let grit = hash(x, y) / 9;
            for j in 0..2 {
                let col = if j == 0 {
                    rgb(
                        30 + grit + key * 3 / 5 + rim / 2,
                        26 + grit + key * 2 / 5,
                        35 + grit + key / 3 + rim / 4,
                    )
                } else {
                    rgb(
                        14 + grit / 3 + key / 4 + rim / 3,
                        29 + grit + key / 4 + rim / 4,
                        31 + grit / 2 + key / 7,
                    )
                };
                let i = ((y * 128 + x) * 4) as usize;
                table[j][i..i + 4].copy_from_slice(&col.to_le_bytes());
            }
        }
    }
}
pub fn stone(plant: bool) -> Material<'static> {
    unsafe { Material::new(&(&*(&raw const LAND_CAP))[plant as usize]) }
}
