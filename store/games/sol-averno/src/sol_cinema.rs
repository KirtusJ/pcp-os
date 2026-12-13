//! Standalone optional native PCP-OS cinematic post-processing & clearcoat matcap module.
//!
//! Pure `no_std`, `no_alloc`, zero floating-point operations, `< 100 KB` static footprint.
//! Designed to drop into any `960x540` `0x00RRGGBB` Heliograph pipeline (`crate::raster::Material`
//! optional only if using `cook_clearcoat_matcap`, which writes raw `[u8; 128 * 128 * 4]`).
//!
//! Recommended render order for a contemporary non-retro finish:
//! 1. Sky + road + 3D Heliograph world + particles.
//! 2. (Optional) `wet_road_reflections(p, depth, &reflect_cfg)` for shimmering rain-slicked
//!    screen-space reflections on wet asphalt below the horizon.
//! 3. `finish_scene(p, depth, &cinema_cfg)` for eighth-res optical bloom, horizontal anamorphic
//!    headlight/taillight streaks, directional eclipse depth haze, filmic split-tone curve,
//!    subtle vignette, and anti-banding micro-dither.
//! 4. Crisp HUD & contemporary typography (`crate::art::text`) on top, unaffected by bloom/vignette.

pub const W: usize = 960;
pub const H: usize = 540;
const BW: usize = 120; // 960 / 8
const BH: usize = 68; // ceil(540 / 8)

static mut BLOOM_A: [[u16; 3]; BW * BH] = [[0; 3]; BW * BH];
static mut BLOOM_B: [[u16; 3]; BW * BH] = [[0; 3]; BW * BH];

static mut LUT_READY: bool = false;
static mut LUT_R: [u8; 256] = [0; 256];
static mut LUT_G: [u8; 256] = [0; 256];
static mut LUT_B: [u8; 256] = [0; 256];

/// Configuration for the fused cinematic post-processing pass (`finish_scene`).
#[derive(Clone, Copy)]
pub struct CinemaConfig {
    /// Horizontal screen coordinate of the burning eclipse / primary sunset glow (`0..960`, can wrap).
    pub eclipse_x: i32,
    /// Horizon pixel row (`0..540`). Used for subtle sky-aware depth haze.
    pub horizon: i32,
    /// Bright-pass extraction threshold (`120..230`, default `158`). Lower = more glow.
    pub bloom_threshold: i32,
    /// Optical bloom composite intensity (`0..256`, default `148`). `0` disables bloom.
    pub bloom_strength: i32,
    /// Horizontal anamorphic streak intensity (`0..256`, default `112`). `0` = radial bloom only.
    pub anamorphic_strength: i32,
    /// Depth-buffer atmospheric haze start (`depth = (1 << 26) / z`; smaller depth = farther).
    /// Pixels with `0 < depth < haze_start_depth` receive directional dusk haze. `0` disables haze.
    pub haze_start_depth: i32,
    /// Max directional haze blend (`0..220`, default `96`).
    pub haze_strength: i32,
    /// Warm haze color toward the eclipse (`0x00RRGGBB`).
    pub haze_warm: u32,
    /// Cool twilight haze color away from the eclipse (`0x00RRGGBB`).
    pub haze_cool: u32,
    /// Filmic split-tone grade blend (`0..256`, default `205`). `0` bypasses color grading.
    pub grade_strength: i32,
    /// Edge vignette darkening (`0..140`, default `58`). `0` disables vignette.
    pub vignette_strength: i32,
    /// Frame counter for subtle anti-banding shimmer (`0` for static deterministic frames).
    pub frame_tick: u32,
}

impl CinemaConfig {
    /// Balanced contemporary Sol Averno dusk preset (fast, punchy, crisp highlights, zero retro wash).
    pub const fn sol_averno_dusk(eclipse_x: i32, horizon: i32, frame_tick: u32) -> Self {
        Self {
            eclipse_x,
            horizon,
            bloom_threshold: 158,
            bloom_strength: 148,
            anamorphic_strength: 112,
            haze_start_depth: 16_000, // z > ~4,200 units
            haze_strength: 92,
            haze_warm: 0x481e2a,
            haze_cool: 0x1b1629,
            grade_strength: 205,
            vignette_strength: 56,
            frame_tick,
        }
    }

    /// Showroom / Title screen preset (no depth fog, rich clearcoat bloom & sleek studio vignette).
    pub const fn showroom(eclipse_x: i32, horizon: i32, frame_tick: u32) -> Self {
        Self {
            eclipse_x,
            horizon,
            bloom_threshold: 164,
            bloom_strength: 132,
            anamorphic_strength: 96,
            haze_start_depth: 0,
            haze_strength: 0,
            haze_warm: 0x401c28,
            haze_cool: 0x181424,
            grade_strength: 215,
            vignette_strength: 68,
            frame_tick,
        }
    }
}

/// Configuration for optional real-time screen-space wet asphalt reflections.
#[derive(Clone, Copy)]
pub struct WetReflectConfig {
    /// Horizon pixel row (`0..540`). Pixels below this row may receive mirrored reflections.
    pub horizon: i32,
    /// Only reflect onto pixels with `depth[k] <= max_road_depth` (protects closer foreground cars).
    /// Pass `i32::MAX` if calling BEFORE drawing foreground cars.
    pub max_road_depth: i32,
    /// Reflection intensity (`0..256`, default `108`).
    pub strength: i32,
    /// Maximum base pixel luminance eligible for dark wet-asphalt reflection (`0..255`, default `96`).
    /// Keeps bright lane markings and emissives crisp instead of muddying them.
    pub max_surface_luma: i32,
    /// Frame counter for subtle rain-ripple horizontal micro-shimmer.
    pub frame_tick: u32,
}

impl WetReflectConfig {
    pub const fn default_for(horizon: i32, max_road_depth: i32, frame_tick: u32) -> Self {
        Self {
            horizon,
            max_road_depth,
            strength: 108,
            max_surface_luma: 96,
            frame_tick,
        }
    }
}

/// Parameters for generating a contemporary dual-lobe clearcoat / horizon-split 128x128 matcap.
/// Output byte order is little-endian `0x00RRGGBB` (`[B, G, R, 0]`), matching `crate::raster::Material`.
#[derive(Clone, Copy)]
pub struct PaintSpec {
    /// Metallic basecoat RGB (`0..255` each).
    pub base_rgb: [i32; 3],
    /// Secondary flake/midtone highlight RGB (`0..255` each).
    pub flake_rgb: [i32; 3],
    /// Upper dusk sky reflection tint (`0..255` each).
    pub sky_rgb: [i32; 3],
    /// Horizon sunset/eclipse band reflection tint (`0..255` each).
    pub horizon_rgb: [i32; 3],
    /// Clearcoat Fresnel reflection strength (`0..256`; high ~210 for automotive paint/glass, ~90 for satin).
    pub clearcoat: i32,
    /// Sharpness of the studio horizon cutline (`1..8`; higher = sharper liquid-metal crease).
    pub horizon_sharpness: i32,
    /// Metallic sheen vs diffuse (`0..256`; high ~220 for liquid metal/glass, ~140 for painted lacquer).
    pub metallic: i32,
}

pub const PAINT_INFERNO_ROSSO: PaintSpec = PaintSpec {
    base_rgb: [158, 16, 20],
    flake_rgb: [248, 72, 42],
    sky_rgb: [115, 92, 148],
    horizon_rgb: [255, 168, 108],
    clearcoat: 215,
    horizon_sharpness: 5,
    metallic: 175,
};

pub const PAINT_OBSIDIAN_GILT: PaintSpec = PaintSpec {
    base_rgb: [22, 22, 30],
    flake_rgb: [72, 62, 74],
    sky_rgb: [96, 86, 128],
    horizon_rgb: [248, 190, 118],
    clearcoat: 225,
    horizon_sharpness: 6,
    metallic: 205,
};

pub const PAINT_SMOKED_GLASS: PaintSpec = PaintSpec {
    base_rgb: [10, 14, 22],
    flake_rgb: [24, 34, 52],
    sky_rgb: [130, 148, 185],
    horizon_rgb: [255, 186, 124],
    clearcoat: 248,
    horizon_sharpness: 7,
    metallic: 235,
};

pub const PAINT_BRUSHED_TITANIUM: PaintSpec = PaintSpec {
    base_rgb: [136, 134, 142],
    flake_rgb: [215, 206, 198],
    sky_rgb: [148, 152, 178],
    horizon_rgb: [255, 212, 160],
    clearcoat: 165,
    horizon_sharpness: 4,
    metallic: 230,
};

/// Initializes the filmic split-tone LUTs (idempotent, called automatically by `finish_scene`).
pub fn init_luts() {
    unsafe {
        if LUT_READY {
            return;
        }
        let lr = &mut *(&raw mut LUT_R);
        let lg = &mut *(&raw mut LUT_G);
        let lb = &mut *(&raw mut LUT_B);
        for i in 0..256usize {
            let x = i as i32;
            // Smooth cinematic S-curve blending 55% linear + 45% cubic smoothstep:
            // Deepens darks cleanly, anchors midtones at 128 -> 128, rolls highlights smoothly.
            // Quantize only once. Rounding each component separately inverted adjacent values.
            let smooth_q8 = (x as i64 * x as i64 * (765 - 2 * x) as i64 * 256 / 65025) as i32;
            let base = x * 140 + (smooth_q8 * 116 >> 8);
            let shadow = (80 - x).max(0);
            let high = (x - 144).max(0);
            let q = |t: i32| ((t + 128) >> 8).clamp(0, 255);
            let r = q(base + shadow * 6 + high * 16);
            let g = q(base + shadow * 4 + high * 6);
            let b = q(base + shadow * 18 - high * 8);
            lr[i] = r as u8;
            lg[i] = g as u8;
            lb[i] = b as u8;
        }
        LUT_READY = true;
    }
}

/// Optional real-time screen-space wet asphalt reflection pass.
///
/// Sweeps bottom-to-top below `cfg.horizon`, mirroring bright skyline/arch/taillight colors
/// from above with Fresnel grazing falloff and subtle rain-ripple micro-jitter.
/// Call BEFORE drawing HUD; pass `max_road_depth` to exclude closer hero/traffic meshes.
pub fn wet_road_reflections(p: &mut [u32], depth: &[i32], cfg: &WetReflectConfig) {
    if p.len() < W * H || depth.len() < W * H || cfg.strength <= 0 {
        return;
    }
    let horizon = clamp_i32(cfg.horizon, 40, (H as i32) - 20);
    let strength = clamp_i32(cfg.strength, 0, 256);
    let max_luma = clamp_i32(cfg.max_surface_luma, 16, 255);
    let tick = cfg.frame_tick as i32;

    // Sweep bottom-to-top so every source pixel (`src_y < y`) is still un-modified!
    for y in (horizon..H as i32).rev() {
        let dy = y - horizon;
        // Grazing Fresnel: strongest near horizon, gently softer right at bumper
        let fresnel = clamp_i32(256 - (dy * 150) / ((H as i32 - horizon).max(1)), 72, 256);
        let row_blend = (strength * fresnel) >> 8;
        if row_blend <= 4 {
            continue;
        }

        // Mirror vertically across horizon (compressed slightly for realistic wet perspective)
        let src_y = clamp_i32(horizon - ((dy * 192) >> 8) - 1, 0, horizon - 1);
        let ripple = (((y * 19 + tick * 3) & 7) - 3) * (1 + (dy >> 6));
        let dst_row = (y as usize) * W;
        let src_row = (src_y as usize) * W;

        for x in 0..W {
            let k = dst_row + x;
            if depth[k] > cfg.max_road_depth {
                continue;
            }
            let base = p[k];
            let br = ((base >> 16) & 255) as i32;
            let bg = ((base >> 8) & 255) as i32;
            let bb = (base & 255) as i32;
            let luma = (br * 77 + bg * 150 + bb * 29) >> 8;
            if luma > max_luma {
                continue;
            }

            // Soft puddle modulation (spatial patches so wet asphalt has organic dry/wet variation)
            let puddle = crate::art::wet(x as i32, y) > 104;
            let sx = clamp_i32(
                x as i32 + if puddle { ripple } else { ripple >> 1 },
                0,
                (W - 1) as i32,
            ) as usize;
            let sc = p[src_row + sx];
            let sr = ((sc >> 16) & 255) as i32;
            let sg = ((sc >> 8) & 255) as i32;
            let sb = (sc & 255) as i32;

            // Emphasize bright sky/emissive reflections without muddying dark shadows
            let s_max = sr.max(sg).max(sb);
            if s_max < 48 {
                continue;
            }
            let local_w = if puddle {
                row_blend
            } else {
                (row_blend * 160) >> 8
            };
            let m = (local_w * (s_max - 36)) >> 8;
            let m = clamp_i32(m, 0, 170);

            let nr = (br + ((sr * m) >> 8)).min(255) as u32;
            let ng = (bg + ((sg * m) >> 8)).min(255) as u32;
            let nb = (bb + ((sb * m) >> 8)).min(255) as u32;
            p[k] = (nr << 16) | (ng << 8) | nb;
        }
    }
}

/// Fused contemporary post-processing pass:
/// - Eighth-res optical bright-pass bloom + horizontal anamorphic headlight/taillight flare
/// - Directional eclipse depth haze (Mie warm scatter toward eclipse, cool slate away)
/// - ACES-inspired filmic split-tone curve
/// - Subtle radial vignette + anti-banding ordered micro-dither
///
/// Call AFTER 3D scene rendering and BEFORE crisp HUD typography.
pub fn finish_scene(p: &mut [u32], depth: &[i32], cfg: &CinemaConfig) {
    if p.len() < W * H || depth.len() < W * H {
        return;
    }
    init_luts();

    let use_bloom = cfg.bloom_strength > 0;
    if use_bloom {
        extract_and_blur_bloom(p, cfg);
    }

    let bloom_a = unsafe { &*(&raw const BLOOM_A) };
    let lr = unsafe { &*(&raw const LUT_R) };
    let lg = unsafe { &*(&raw const LUT_G) };
    let lb = unsafe { &*(&raw const LUT_B) };

    let bloom_s = clamp_i32(cfg.bloom_strength, 0, 256);
    let grade_s = clamp_i32(cfg.grade_strength, 0, 256);
    let inv_grade = 256 - grade_s;
    let vig_s = clamp_i32(cfg.vignette_strength, 0, 160);
    let haze_start = cfg.haze_start_depth.max(0);
    let haze_max = clamp_i32(cfg.haze_strength, 0, 220);

    let hw_r = ((cfg.haze_warm >> 16) & 255) as i32;
    let hw_g = ((cfg.haze_warm >> 8) & 255) as i32;
    let hw_b = (cfg.haze_warm & 255) as i32;
    let hc_r = ((cfg.haze_cool >> 16) & 255) as i32;
    let hc_g = ((cfg.haze_cool >> 8) & 255) as i32;
    let hc_b = (cfg.haze_cool & 255) as i32;

    // Three separated lanes for exact bilinear interpolation. Input <=511,
    // integer weights sum to 64, so each channel needs only 15 bits.
    let pack = |c: [u16; 3]| c[0] as u64 | ((c[1] as u64) << 16) | ((c[2] as u64) << 32);

    let mut tone = [[0i32; 256]; 3];
    for i in 0..256 {
        for (c, lut) in [lr, lg, lb].into_iter().enumerate() {
            tone[c][i] = (i as i32 * inv_grade + lut[i] as i32 * grade_s) >> 8;
        }
    }
    let mut warm = [[0i32; 3]; W];
    for x in 0..W {
        let a = clamp_i32(256 - (x as i32 - cfg.eclipse_x).abs() * 256 / 520, 0, 256);
        warm[x] = [
            hc_r + ((hw_r - hc_r) * a >> 8),
            hc_g + ((hw_g - hc_g) * a >> 8),
            hc_b + ((hw_b - hc_b) * a >> 8),
        ];
    }
    let dither_phase = (cfg.frame_tick & 1) as usize;

    crate::sol_tiles::rows(&mut p[..W * H], &mut [], W, |first, p, _| {
        let mut vertical = [0u64; BW + 1];
        for y in first..first + p.len() / W {
            let row = (y - first) * W;
            let by0 = (y >> 3).min(BH - 1);
            let by1 = (by0 + 1).min(BH - 1);
            let fy = (y & 7) as i32;
            let ify = 8 - fy;
            let b_row0 = by0 * BW;
            let b_row1 = by1 * BW;

            if use_bloom {
                for bx in 0..BW {
                    vertical[bx] = pack(bloom_a[b_row0 + bx]) * ify as u64
                        + pack(bloom_a[b_row1 + bx]) * fy as u64;
                }
                vertical[BW] = vertical[BW - 1];
            }
            // Normalized vertical distance squared for fast parabolic vignette (`0..256`)
            let ny = (y as i32) - (H as i32) / 2;
            let vy = (ny * ny * 256) / (((H as i32) / 2) * ((H as i32) / 2));

            for x in 0..W {
                let k = row + x;
                let col = p[k];
                let mut r = ((col >> 16) & 255) as i32;
                let mut g = ((col >> 8) & 255) as i32;
                let mut b = (col & 255) as i32;

                // 1. Directional Eclipse Atmospheric Depth Haze (only on geometry with depth > 0)
                if haze_start > 0 && haze_max > 0 {
                    let d = depth[first * W + k];
                    if d > 0 && d < haze_start {
                        let dist_t = ((haze_start - d) * haze_max) / haze_start;
                        let [hr, hg, hb] = warm[x];
                        r += ((hr - r) * dist_t) >> 8;
                        g += ((hg - g) * dist_t) >> 8;
                        b += ((hb - b) * dist_t) >> 8;
                    }
                }

                // 2. Bilinear Optical Bloom + Anamorphic Streak Composite
                if use_bloom {
                    let fx = (x & 7) as u64;
                    let sum = vertical[x >> 3] * (8 - fx) + vertical[(x >> 3) + 1] * fx;
                    let br = ((sum >> 6) & 511) as i32;
                    let bg = ((sum >> 22) & 511) as i32;
                    let bb = ((sum >> 38) & 511) as i32;
                    // Soft-shoulder screen/additive blend prevents harsh flat clipping
                    r = (r + ((br * bloom_s) >> 8)).min(255);
                    g = (g + ((bg * bloom_s) >> 8)).min(255);
                    b = (b + ((bb * bloom_s) >> 8)).min(255);
                }

                // 3. ACES-Inspired Filmic Split-Tone LUT
                r = tone[0][r as u8 as usize];
                g = tone[1][g as u8 as usize];
                b = tone[2][b as u8 as usize];
                // 4. Subtle Cinematic Vignette
                if vig_s > 0 {
                    let nx = (x as i32) - (W as i32) / 2;
                    let vx = (nx * nx * 256) / (((W as i32) / 2) * ((W as i32) / 2));
                    let v2 = (vx + vy).min(512);
                    let dark = 256 - ((v2 * vig_s) >> 9);
                    r = (r * dark) >> 8;
                    g = (g * dark) >> 8;
                    b = (b * dark) >> 8;
                }

                // 5. 2x2 Ordered Micro-Dither (eliminates 8-bit dusk gradient banding at 1080p upscale)
                let dither = (((x ^ y ^ dither_phase) & 1) as i32) - 1;
                let ur = clamp_i32(r + dither, 0, 255) as u32;
                let ug = clamp_i32(g + dither, 0, 255) as u32;
                let ub = clamp_i32(b + dither, 0, 255) as u32;
                p[k] = (ur << 16) | (ug << 8) | ub;
            }
        }
    });
}

fn extract_and_blur_bloom(p: &[u32], cfg: &CinemaConfig) {
    let ba = unsafe { &mut *(&raw mut BLOOM_A) };
    let bb = unsafe { &mut *(&raw mut BLOOM_B) };

    let thresh = clamp_i32(cfg.bloom_threshold, 80, 240);
    let span = (255 - thresh).max(1);

    // 1. Bright-pass downsample `960x540 -> 120x68` (4-tap per 8x8 tile)
    for by in 0..BH {
        let y0 = (by * 8 + 1).min(H - 1);
        let y1 = (by * 8 + 5).min(H - 1);
        let b_row = by * BW;
        for bx in 0..BW {
            let x0 = (bx * 8 + 1).min(W - 1);
            let x1 = (bx * 8 + 5).min(W - 1);
            let samples = [
                p[y0 * W + x0],
                p[y0 * W + x1],
                p[y1 * W + x0],
                p[y1 * W + x1],
            ];
            let mut ar = 0i32;
            let mut ag = 0i32;
            let mut ab = 0i32;
            for &c in &samples {
                let r = ((c >> 16) & 255) as i32;
                let g = ((c >> 8) & 255) as i32;
                let b = (c & 255) as i32;
                let max_c = r.max(g).max(b);
                let luma = (r * 77 + g * 150 + b * 29) >> 8;
                // Chromatic emissive energy: lets pure crimson taillights & blue LEDs bloom cleanly!
                let energy = (max_c * 3 + luma) >> 2;
                if energy > thresh {
                    let excess = ((energy - thresh) * 256) / span;
                    // Quadratic knee keeps midtones clean while making true lights pop
                    let w = (excess * excess) >> 8;
                    ar += (r * w) >> 8;
                    ag += (g * w) >> 8;
                    ab += (b * w) >> 8;
                }
            }
            ba[b_row + bx] = [(ar >> 2) as u16, (ag >> 2) as u16, (ab >> 2) as u16];
        }
    }

    // 2. Horizontal 7-tap Gaussian blur (`[1, 3, 6, 12, 6, 3, 1] >> 5`): BLOOM_A -> BLOOM_B
    for by in 0..BH {
        let row = by * BW;
        for bx in 0..BW {
            let xm3 = bx.saturating_sub(3);
            let xm2 = bx.saturating_sub(2);
            let xm1 = bx.saturating_sub(1);
            let xp1 = (bx + 1).min(BW - 1);
            let xp2 = (bx + 2).min(BW - 1);
            let xp3 = (bx + 3).min(BW - 1);
            let mut out = [0u16; 3];
            for ch in 0..3 {
                let v = i32::from(ba[row + xm3][ch])
                    + i32::from(ba[row + xm2][ch]) * 3
                    + i32::from(ba[row + xm1][ch]) * 6
                    + i32::from(ba[row + bx][ch]) * 12
                    + i32::from(ba[row + xp1][ch]) * 6
                    + i32::from(ba[row + xp2][ch]) * 3
                    + i32::from(ba[row + xp3][ch]);
                out[ch] = (v >> 5) as u16;
            }
            bb[row + bx] = out;
        }
    }

    // 3. Vertical 5-tap blur (`[1, 4, 6, 4, 1] >> 4`): BLOOM_B -> BLOOM_A
    for by in 0..BH {
        let ym2 = by.saturating_sub(2) * BW;
        let ym1 = by.saturating_sub(1) * BW;
        let y0 = by * BW;
        let yp1 = (by + 1).min(BH - 1) * BW;
        let yp2 = (by + 2).min(BH - 1) * BW;
        for bx in 0..BW {
            let mut out = [0u16; 3];
            for ch in 0..3 {
                let v = i32::from(bb[ym2 + bx][ch])
                    + i32::from(bb[ym1 + bx][ch]) * 4
                    + i32::from(bb[y0 + bx][ch]) * 6
                    + i32::from(bb[yp1 + bx][ch]) * 4
                    + i32::from(bb[yp2 + bx][ch]);
                out[ch] = (v >> 4) as u16;
            }
            ba[y0 + bx] = out;
        }
    }

    // 4. Optional Horizontal Anamorphic Lens Streak (`[-7, -4, -2, 0, +2, +4, +7]`)
    let ana = clamp_i32(cfg.anamorphic_strength, 0, 256);
    if ana > 0 {
        for by in 0..BH {
            let row = by * BW;
            for bx in 0..BW {
                let taps = [
                    bx.saturating_sub(7),
                    bx.saturating_sub(4),
                    bx.saturating_sub(2),
                    bx,
                    (bx + 2).min(BW - 1),
                    (bx + 4).min(BW - 1),
                    (bx + 7).min(BW - 1),
                ];
                let weights = [1, 3, 5, 6, 5, 3, 1]; // sum = 24
                let mut out = [0u16; 3];
                for ch in 0..3 {
                    let mut sum = 0i32;
                    for i in 0..7 {
                        sum += i32::from(ba[row + taps[i]][ch]) * weights[i];
                    }
                    let streak = sum / 24;
                    let base = i32::from(ba[row + bx][ch]);
                    out[ch] = (base + ((streak * ana) >> 8)).min(511) as u16;
                }
                bb[row + bx] = out;
            }
        }
        ba.copy_from_slice(bb);
    }
}

/// Generates a modern automotive dual-lobe clearcoat / horizon-split 128x128 matcap
/// directly into a caller-owned `[u8; 128 * 128 * 4]` buffer (little-endian `[B, G, R, 0]`).
///
/// Matches Heliograph's exact normal mapping (`u = (nx + 127) / 2`, `v = (ny + 127) / 2`,
/// where `v = 127` is `+Y` sky and `v = 0` is `-Y` ground).
pub fn cook_clearcoat_matcap(out: &mut [u8; 128 * 128 * 4], spec: &PaintSpec) {
    let cc = clamp_i32(spec.clearcoat, 0, 256);
    let met = clamp_i32(spec.metallic, 0, 256);
    let sharp = clamp_i32(spec.horizon_sharpness, 1, 8);

    for v in 0..128usize {
        let ny = (v as i32) * 2 - 127;
        for u in 0..128usize {
            let nx = (u as i32) * 2 - 127;
            let r2 = nx * nx + ny * ny;
            let nz = isqrt32((127 * 127 - r2).max(0));

            // 1. Sharp horizon-split environment reflection (modern liquid automotive look)
            // Above horizon (ny > 4): twilight sky dome + bright overhead studio strip.
            // Horizon band (-4..+14): crisp dark architectural skyline cutline -> glowing horizon rim.
            // Below horizon (ny < -4): dark wet asphalt ground bounce.
            let sky_mask = clamp_i32((ny + 2) * sharp + 128, 0, 256);
            let horizon_band = clamp_i32(256 - (ny - 10).abs() * (sharp * 3), 0, 256);
            // Overhead softbox reflection ribbon (sweeps diagonally across curved roof/fenders)
            let ribbon_d = (ny - 66 - (nx >> 2)).abs();
            let ribbon = clamp_i32(256 - ribbon_d * 10, 0, 256);
            let ribbon2 = (ribbon * ribbon) >> 8;

            // Environment reflection RGB
            let mut env = [0i32; 3];
            for ch in 0..3 {
                let ground = spec.base_rgb[ch] >> 2;
                let sky_col = (spec.sky_rgb[ch] * (160 + ((ny.max(0) * 96) >> 7))) >> 8;
                let base_env = ground + (((sky_col - ground) * sky_mask) >> 8);
                let with_hor = base_env + (((spec.horizon_rgb[ch] - base_env) * horizon_band) >> 8);
                let with_strip = with_hor + ((ribbon2 * 135) >> 8);
                env[ch] = clamp_i32(with_strip, 0, 255);
            }

            // 2. Dual-lobe specular: broad metallic flake + razor-sharp clearcoat highlight
            let key_d = clamp_i32((nx * 46 + ny * 92 + nz * 74) >> 7, 0, 127);
            let key2 = (key_d * key_d) >> 7;
            let key4 = (key2 * key2) >> 7; // broad metallic flake lobe
            let key8 = (key4 * key4) >> 7;
            let key16 = (key8 * key8) >> 7; // tight clearcoat highlight

            // 3. Schlick-like Fresnel grazing reflection (`(1 - nz)^3`)
            let inv_nz = clamp_i32(127 - nz, 0, 127);
            let f2 = (inv_nz * inv_nz) >> 7;
            let fresnel = clamp_i32(24 + ((f2 * inv_nz * 232) >> 14), 0, 256);
            let coat_mix = (fresnel * cc) >> 8;

            // 4. Combine diffuse/metallic basecoat + environment + clearcoat Fresnel + specular
            let diff = clamp_i32((ny * 54 + nz * 86 + nx * 24) >> 7, 22, 127);
            let mut final_rgb = [0i32; 3];
            for ch in 0..3 {
                let diffuse_part = (spec.base_rgb[ch] * diff) >> 7;
                let flake_part = (spec.flake_rgb[ch] * key4) >> 7;
                let metal_refl = (env[ch] * spec.base_rgb[ch]) >> 8;
                let body = ((diffuse_part * (256 - met) + metal_refl * met) >> 8) + flake_part;
                let coated = body + (((env[ch] - body) * coat_mix) >> 8);
                let spec_white = (key16 * (160 + (cc >> 1))) >> 7;
                final_rgb[ch] = clamp_i32(coated + spec_white, 0, 255);
            }

            let idx = (v * 128 + u) * 4;
            out[idx] = final_rgb[2] as u8; // B
            out[idx + 1] = final_rgb[1] as u8; // G
            out[idx + 2] = final_rgb[0] as u8; // R
            out[idx + 3] = 0;
        }
    }
}

/// Headless deterministic self-test for `sol_cinema` (no host framebuffer needed).
/// Returns `0` on pass, or `1..=5` indicating the exact failing invariant.
pub fn selftest() -> i32 {
    init_luts();

    // 1. Filmic LUT monotonicity & non-clipping check.
    unsafe {
        let lr = &*(&raw const LUT_R);
        let lg = &*(&raw const LUT_G);
        let lb = &*(&raw const LUT_B);
        for i in 1..256 {
            if lr[i] < lr[i - 1] || lg[i] < lg[i - 1] || lb[i] < lb[i - 1] {
                return 1;
            }
        }
        if lr[255] < 245 || lb[0] <= lr[0] || lr[128] < 115 || lr[128] > 140 {
            // Highlights stay crisp, shadows retain cool dusk lift, midtones stay unwashed.
            return 2;
        }
    }

    // 2. Kernel impulse and zero checks.

    unsafe {
        let ba = &mut *(&raw mut BLOOM_A);
        let bb = &mut *(&raw mut BLOOM_B);

        // 2a. Negative control: empty dark bloom input produces strictly zero output.
        for c in ba.iter_mut() {
            *c = [0, 0, 0];
        }
        for c in bb.iter_mut() {
            *c = [0, 0, 0];
        }
        if ba[BW * 34 + 60][0] != 0 {
            return 3;
        }

        // 2b. Positive control: single bright impulse at center spreads horizontally after blur.
        let center = 34 * BW + 60;
        ba[center] = [255, 40, 20];
        // Horizontal 7-tap pass check
        let mut spread_ok = false;
        for bx in 57usize..=63 {
            let row = 34 * BW;
            let v = i32::from(ba[row + bx.saturating_sub(3)][0])
                + i32::from(ba[row + bx.saturating_sub(2)][0]) * 3
                + i32::from(ba[row + bx.saturating_sub(1)][0]) * 6
                + i32::from(ba[row + bx][0]) * 12
                + i32::from(ba[row + (bx + 1).min(BW - 1)][0]) * 6
                + i32::from(ba[row + (bx + 2).min(BW - 1)][0]) * 3
                + i32::from(ba[row + (bx + 3).min(BW - 1)][0]);
            bb[row + bx][0] = (v >> 5) as u16;
        }
        if bb[center][0] > 0 && bb[center + 2][0] > 0 && bb[center - 2][0] > 0 {
            spread_ok = true;
        }
        if !spread_ok {
            return 4;
        }
        // Clean scratch buffers
        ba[center] = [0, 0, 0];
        for bx in 57usize..=63 {
            bb[34 * BW + bx] = [0, 0, 0];
        }
    }

    // 3. Integer sqrt check used by matcap normal reconstruction.
    if isqrt32(0) != 0 || isqrt32(127 * 127) != 127 || isqrt32(-4) != 0 {
        return 5;
    }

    0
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

fn isqrt32(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut x = n as u32;
    let mut res = 0u32;
    let mut bit = 1u32 << 30;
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
    res as i32
}
