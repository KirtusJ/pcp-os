// Sol Averno 360-degree maritime volcanic island horizon & burning eclipse sky.
// Included into `art.rs` via `include!("sol_horizon.rs");`.
// Pure integer `#![no_std]`, zero allocation, zero floats, deterministic boot-cooked panorama.
//
// Bearing map (1024-circle yaw, positive turns right):
//   yaw =   0 (North) : Mount Averno caldera & layered volcanic mountain spine
//   yaw =  80 (NNE)   : Original burning dusk eclipse framed above the northeastern headland
//   yaw = 256 (East)  : Genuinely open tranquil ocean horizon & distant misty volcanic islets
//   yaw = 512 (South) : Far southern strait & distant coastal bay city lights
//   yaw = 768 (West)  : Dramatic basalt caldera ridges descending toward the twilight sea

/// Deterministically cooks the 360-degree island horizon panorama into private static storage.
/// Safe to call at boot; `island_sky` also lazily invokes it if called first.
pub fn prepare_sky() {
    sol_horizon_impl::ensure_cooked();
}

/// Fills rows `0..h` ONLY of the 960x540 pixel buffer with exact perspective-projected
/// 360-degree sky, original eclipse (azimuth `yaw ~ 80`), volcanic ridges, open eastern sea,
/// and distant southern city lights.
pub fn island_sky(p: &mut [u32], yaw: i32, f: i32, h: i32) {
    sol_horizon_impl::render_island_sky(p, yaw, f, h);
}

mod sol_horizon_impl {
    use super::{add, blend, hash, rgb, shade_mul};

    const FB_W: usize = 960;
    const FB_H: usize = 540;
    const HALF_W: i32 = 480;

    // 3072 x 240 x 4 bytes = 2,949,120 bytes (2.81 MB, strictly under the 3 MB static budget).
    // 3072 = 3 * 1024 = 3 * 2^10 -> exact 3x multiple of 1024-yaw AND exact integer wrap for all
    // noise octaves from shift = 1..=10 (C1-continuous with zero seam at yaw = 0 / 1024).
    const PAN_W: usize = 3072;
    const PAN_H: usize = 240;
    const PAN_W_I32: i32 = 3072;
    const PAN_H_I32: i32 = 240;

    // Burning eclipse azimuth: yaw = 80 -> u = 80 * 3 = 240; elevation ~11.5 deg (v = 74 above horizon).
    const ECLIPSE_U: i32 = 240;
    const ECLIPSE_EL: i32 = 74;

    static mut SKY_PAN: [u32; PAN_W * PAN_H] = [0; PAN_W * PAN_H];
    static mut SKY_READY: bool = false;

    // Exact Q4 angular lookup: `round((3072 * 16 / (2*pi)) * atan(i / 256.0))` for `i = 0..=256`.
    // Maps tan(angle) in [0.0 .. 1.0] (0..45 deg) to 1/16th panoramic texels (`0 .. 6144`).
    const ATAN_Q4: [u16; 257] = [
        0, 31, 61, 92, 122, 153, 183, 214, 244, 275, 305, 336, 366, 397, 427, 458, 488, 519, 549,
        580, 610, 640, 671, 701, 731, 762, 792, 822, 852, 882, 913, 943, 973, 1003, 1033, 1063,
        1093, 1123, 1153, 1183, 1213, 1242, 1272, 1302, 1332, 1361, 1391, 1420, 1450, 1479, 1509,
        1538, 1568, 1597, 1626, 1656, 1685, 1714, 1743, 1772, 1801, 1830, 1859, 1888, 1916, 1945,
        1974, 2002, 2031, 2060, 2088, 2116, 2145, 2173, 2201, 2229, 2258, 2286, 2314, 2342, 2369,
        2397, 2425, 2453, 2480, 2508, 2535, 2563, 2590, 2617, 2645, 2672, 2699, 2726, 2753, 2780,
        2807, 2833, 2860, 2887, 2913, 2940, 2966, 2992, 3019, 3045, 3071, 3097, 3123, 3149, 3175,
        3201, 3226, 3252, 3277, 3303, 3328, 3354, 3379, 3404, 3429, 3454, 3479, 3504, 3529, 3553,
        3578, 3603, 3627, 3651, 3676, 3700, 3724, 3748, 3772, 3796, 3820, 3844, 3868, 3891, 3915,
        3938, 3962, 3985, 4008, 4031, 4055, 4078, 4101, 4123, 4146, 4169, 4192, 4214, 4237, 4259,
        4281, 4304, 4326, 4348, 4370, 4392, 4414, 4435, 4457, 4479, 4500, 4522, 4543, 4564, 4586,
        4607, 4628, 4649, 4670, 4691, 4712, 4732, 4753, 4773, 4794, 4814, 4835, 4855, 4875, 4895,
        4915, 4935, 4955, 4975, 4995, 5014, 5034, 5053, 5073, 5092, 5112, 5131, 5150, 5169, 5188,
        5207, 5226, 5245, 5263, 5282, 5301, 5319, 5338, 5356, 5374, 5393, 5411, 5429, 5447, 5465,
        5483, 5500, 5518, 5536, 5553, 5571, 5589, 5606, 5623, 5641, 5658, 5675, 5692, 5709, 5726,
        5743, 5760, 5776, 5793, 5810, 5826, 5843, 5859, 5875, 5892, 5908, 5924, 5940, 5956, 5972,
        5988, 6004, 6020, 6036, 6051, 6067, 6082, 6098, 6113, 6129, 6144,
    ];

    #[inline(always)]
    fn atan_unit_q4(t_q16: u32) -> u32 {
        let clamped = t_q16.min(65_535);
        let idx = (clamped >> 8) as usize;
        let frac = clamped & 255;
        let a0 = u32::from(ATAN_Q4[idx]);
        let a1 = u32::from(ATAN_Q4[idx + 1]);
        a0 + (((a1 - a0) * frac) >> 8)
    }

    #[inline(always)]
    fn atan_signed_q4(dx: i32, f: i32) -> i32 {
        let adx = dx.unsigned_abs() as u64;
        let f_u64 = (f.max(1)) as u64;
        let mag = if adx <= f_u64 {
            atan_unit_q4(((adx << 16) / f_u64) as u32)
        } else {
            // 90 deg = 768 texels = 12288 Q4 units
            12_288 - atan_unit_q4(((f_u64 << 16) / adx) as u32)
        } as i32;
        if dx < 0 {
            -mag
        } else {
            mag
        }
    }

    #[inline(always)]
    fn isqrt_u64(n: u64) -> u64 {
        if n == 0 {
            return 0;
        }
        let mut x = n;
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
        res
    }

    /// Shortest signed horizontal angular delta on the 3072-texel circle (`-1536..=+1536`).
    #[inline(always)]
    fn ang_diff(u: i32, center: i32) -> i32 {
        let mut d = (u - center).rem_euclid(PAN_W_I32);
        if d > PAN_W_I32 / 2 {
            d -= PAN_W_I32;
        }
        d
    }

    /// Smooth raised-cosine-like bell in `0..=256`, strictly 0 outside `|u - center| >= radius`.
    #[inline(always)]
    fn smooth_bell(u: i32, center: i32, radius: i32) -> i32 {
        let d = ang_diff(u, center).abs();
        if d >= radius || radius <= 0 {
            return 0;
        }
        let t = 256 - (d * 256) / radius; // 256 at center, 0 at edge
        (t * t * (768 - 2 * t)) >> 16
    }

    /// Strictly periodic 2D smooth value noise modulo `PAN_W = 3072` (zero seam at u = 0 / 3072).
    #[inline(always)]
    fn pnoise(u: i32, v: i32, shift: u32) -> i32 {
        let cells_u = PAN_W_I32 >> shift;
        let mask = (1 << shift) - 1;
        let u_wrap = u.rem_euclid(PAN_W_I32);
        let ax0 = u_wrap >> shift;
        let ax1 = if ax0 + 1 >= cells_u { 0 } else { ax0 + 1 };
        let ay0 = v >> shift;
        let ay1 = ay0 + 1;

        let fx = ((u_wrap & mask) * 256) >> shift;
        let fy = ((v & mask) * 256) >> shift;
        let su = (fx * fx * (768 - 2 * fx)) >> 16;
        let sv = (fy * fy * (768 - 2 * fy)) >> 16;

        let h00 = hash(ax0, ay0);
        let h10 = hash(ax1, ay0);
        let h01 = hash(ax0, ay1);
        let h11 = hash(ax1, ay1);
        let m0 = h00 + (((h10 - h00) * su) >> 8);
        let m1 = h01 + (((h11 - h01) * su) >> 8);
        m0 + (((m1 - m0) * sv) >> 8)
    }

    /// Strictly periodic 1D multi-octave ridged profile (0..=255) for geological volcanic ridges.
    #[inline(always)]
    fn ridge_1d(u: i32, seed: i32) -> i32 {
        let a = (128 - pnoise(u, seed, 7)).abs() * 2;
        let b = (128 - pnoise(u, seed + 37, 6)).abs() * 2;
        let c = (128 - pnoise(u, seed + 79, 5)).abs() * 2;
        let d = (128 - pnoise(u, seed + 131, 4)).abs() * 2;
        // Smooth geological volcanic ridges (broad sweeping flanks, crisp peaks, zero sawtooth fuzz).
        let r0 = 255 - a.min(255);
        let r1 = 255 - b.min(255);
        let r2 = 255 - c.min(255);
        let r3 = 255 - d.min(255);
        (r0 * 12 + r1 * 8 + r2 * 4 + r3 * 2) / 26
    }

    pub fn ensure_cooked() {
        unsafe {
            if !*(&raw const SKY_READY) {
                cook_panorama(&mut *(&raw mut SKY_PAN));
                *(&raw mut SKY_READY) = true;
            }
        }
    }

    fn cook_panorama(pan: &mut [u32; PAN_W * PAN_H]) {
        // ---------------------------------------------------------------------
        // 1. PRECOMPUTE 360-DEGREE ELEVATION PROFILES (12 KB STACK TOTAL)
        // ---------------------------------------------------------------------
        // Elevations in texels above horizon (`0` = horizon, `239` = top zenith).
        let mut far_h = [0u8; PAN_W];
        let mut mid_h = [0u8; PAN_W];
        let mut near_h = [0u8; PAN_W];
        let mut city_h = [0u8; PAN_W];

        for u_idx in 0..PAN_W {
            let u = u_idx as i32;

            // --- A. NORTH & WEST VOLCANIC ISLAND MASSIF (u ~ 1800..3072..440) ---
            // Hero volcano: Mount Averno at NNW (u = 2880, yaw = 960), broad stratovolcano flanks
            // with a breached caldera summit notch + secondary high western volcanic spine.
            let averno_flank = smooth_bell(u, 2880, 390);
            let averno_cone = smooth_bell(u, 2880, 175);
            let averno_caldera = smooth_bell(u, 2888, 36); // Authentic breached crater rim!
            let west_massif = smooth_bell(u, 2320, 440);
            let nw_sierra = smooth_bell(u, 2600, 360);
            let ne_ridge = smooth_bell(u, 110, 290); // Slopes down cleanly toward NNE eclipse saddle
            let sw_cape = smooth_bell(u, 1960, 210);

            let rf = ridge_1d(u, 11);
            let rm = ridge_1d(u + 413, 59);
            let rn = ridge_1d(u + 971, 107);

            // Far highest volcanic ridge layer
            let mut fh = (averno_flank * 52 >> 8) + (averno_cone * 56 >> 8)
                - (averno_caldera * 15 >> 8)
                + (west_massif * 64 >> 8)
                + (nw_sierra * 48 >> 8)
                + (ne_ridge * 46 >> 8)
                + (sw_cape * 32 >> 8);
            if fh > 0 {
                let crag = ((rf - 110) * (fh + 18)) >> 9;
                fh = (fh + crag).clamp(0, 128);
            }
            // Gently carve an open dramatic coastal saddle directly below the NNE eclipse (u = 240)
            let eclipse_saddle = smooth_bell(u, ECLIPSE_U, 115);
            fh = (fh * (256 - (eclipse_saddle * 150 >> 8))) >> 8;

            // Distant eastern volcanic islets across the open ocean (low, sparse, far away!)
            let islet1 = smooth_bell(u, 695, 76); // Twin-hump volcanic islet ENE
            let islet1_b = smooth_bell(u, 738, 42);
            let islet2 = smooth_bell(u, 968, 44); // Lone rugged sea-stack E-ESE
            let islet3 = smooth_bell(u, 1175, 84); // Faint low outer archipelago SE
            let east_islets = ((islet1 * 14 + islet1_b * 10 + islet2 * 9 + islet3 * 11) >> 8)
                + if islet1 + islet2 + islet3 > 40 {
                    (rf - 128) >> 5
                } else {
                    0
                };
            fh = fh.max(east_islets.max(0));

            // Mid basalt volcanic spurs (North & West, dropping into the sea before East & South)
            let mid_env = smooth_bell(u, 2740, 480)
                .max(smooth_bell(u, 2240, 390))
                .max(smooth_bell(u, 70, 290));
            let mut mh = (mid_env * 56) >> 8;
            if mh > 0 {
                let spur = ((rm - 105) * (mh + 20)) >> 9;
                mh = (mh + spur).clamp(0, 88);
                mh = (mh * (256 - (eclipse_saddle * 120 >> 8))) >> 8;
            }

            // Near coastal foothills / dark headlands plunging into the sea at NE & SW capes
            let near_env = smooth_bell(u, 2980, 380)
                .max(smooth_bell(u, 2420, 340))
                .max(smooth_bell(u, 2020, 195))
                .max(smooth_bell(u, 325, 115));
            let mut nh = (near_env * 26) >> 8;
            if nh > 0 {
                let cliff = ((rn - 115) * (nh + 12)) >> 9;
                nh = (nh + cliff).clamp(0, 42);
            }

            // --- B. FAR SOUTHERN BAY SHORELINE & DISTANT CITY CLUSTERS (u ~ 1330..1770) ---
            let south_shore = smooth_bell(u, 1545, 225);
            let mut ch = (south_shore * 8) >> 8;
            if ch > 0 {
                ch += (pnoise(u, 311, 4) - 128) >> 6;
                // Two subtle far-off metropolitan skyline clusters across the southern strait
                let cluster_a = smooth_bell(u, 1492, 68);
                let cluster_b = smooth_bell(u, 1618, 76);
                let c_env = cluster_a.max(cluster_b);
                if c_env > 18 {
                    // Fine 3-texel wide far-away tower silhouettes stepped realistically
                    let bldg_id = u / 4;
                    let bh = hash(bldg_id, 919);
                    let b_top = if bh > 88 {
                        ((bh - 70) * c_env) >> 11
                    } else {
                        0
                    };
                    ch += b_top;
                }
                ch = ch.clamp(0, 30);
            }

            far_h[u_idx] = fh.clamp(0, 230) as u8;
            mid_h[u_idx] = mh.clamp(0, 230) as u8;
            near_h[u_idx] = nh.clamp(0, 230) as u8;
            city_h[u_idx] = ch.clamp(0, 60) as u8;
        }

        // ---------------------------------------------------------------------
        // 2. SYNTHESIZE 360-DEGREE SKY, ORIGINAL ECLIPSE, CLOUDS & DISTANT LAND
        // ---------------------------------------------------------------------
        for u_idx in 0..PAN_W {
            let u = u_idx as i32;
            let u_prev = (u_idx + PAN_W - 2) % PAN_W;
            let u_next = (u_idx + 2) % PAN_W;

            let fh = i32::from(far_h[u_idx]);
            let mh = i32::from(mid_h[u_idx]);
            let nh = i32::from(near_h[u_idx]);
            let ch = i32::from(city_h[u_idx]);

            // Ridge horizontal slopes for realistic NNE eclipse directional lighting
            let slope_f = i32::from(far_h[u_next]) - i32::from(far_h[u_prev]);
            let slope_m = i32::from(mid_h[u_next]) - i32::from(mid_h[u_prev]);
            let slope_n = i32::from(near_h[u_next]) - i32::from(near_h[u_prev]);

            let d_ec_u = ang_diff(u, ECLIPSE_U);
            let abs_ec_u = d_ec_u.abs();
            // Which direction along `u` faces the eclipse (`+1` if eclipse is to the right, `-1` left)
            let ec_side = if d_ec_u < 0 { 1 } else { -1 };

            // Smooth bearing envelopes (`0..=256`):
            // - `ec_az`: warmth near NNE eclipse
            // - `east_open`: tranquil open maritime ocean quadrant (East, u = 768)
            // - `south_city`: far southern urban glow dome (South, u = 1536)
            // - `west_dark`: deep twilight sky over western ridges (West, u = 2304)
            let ec_az = smooth_bell(u, ECLIPSE_U, 960);
            let east_open = smooth_bell(u, 820, 480);
            let south_city = smooth_bell(u, 1550, 240);
            let west_dark = smooth_bell(u, 2240, 620);

            // Subtle sunlit volcanic steam plume drifting eastward from Mount Averno caldera (u=2880 -> 3040)
            let plume_u = ang_diff(u, 2945);
            let has_plume = plume_u > -75 && plume_u < 165;

            for el in 0..PAN_H_I32 {
                let row_idx = ((PAN_H_I32 - 1 - el) as usize) * PAN_W + u_idx;

                // Exact spherical-tangent pixel distance from original burning eclipse center
                let d_el = el - ECLIPSE_EL;
                let ec_dist8 = ((d_ec_u * d_ec_u + d_el * d_el) * 64).isqrt();
                let ec_dist = ec_dist8 >> 3;
                // Moon radius ~26.5 texels (`212 / 8`), matching original Sol Averno eclipse presence!
                let edge = ec_dist8 - 212;

                // ---- LAYER 1: BEARING-SPECIFIC ATMOSPHERIC SKY GRADIENT ----
                // Zenith color: deep volcanic plum near eclipse, tranquil slate-indigo east, deep night west
                let zen_base = blend(0x0b1020, 0x161022, ec_az as u32);
                let zen_col = blend(zen_base, 0x0c172a, (east_open >> 1) as u32);

                // Mid-sky color: warm rose-copper near eclipse, calm dusty mauve-blue over eastern ocean
                let mid_base = blend(0x222038, 0x6c2d34, ec_az as u32);
                let mid_col = blend(mid_base, 0x2f3b52, (east_open * 160 >> 8) as u32);

                // Horizon band color: radiant amber-peach near eclipse, serene pale rose-mist east,
                // cool coastal twilight south/west with soft southern urban dome glow
                let hor_base = blend(0x3a3248, 0xd8764a, ec_az as u32);
                let hor_east = blend(hor_base, 0x866d74, (east_open * 195 >> 8) as u32);
                let hor_col = blend(hor_east, 0x523c4e, (west_dark * 120 >> 8) as u32);

                let mut c = if el < 96 {
                    let t = ((96 - el) * 256 / 96) as u32;
                    blend(mid_col, hor_col, (t * t) >> 8)
                } else {
                    let t = ((el - 96) * 256 / 144).clamp(0, 256) as u32;
                    blend(mid_col, zen_col, t)
                };

                // Distant southern city atmospheric light dome hovering gently over the southern bay
                if south_city > 0 && el < 54 {
                    let dome_v = (54 - el) * (54 - el) / 11;
                    let glow = (south_city * dome_v) >> 10;
                    c = add(c, glow, (glow * 2) / 3, glow / 3);
                }

                // ---- LAYER 2: BEARING-SENSITIVE SCULPTED HORIZONTAL DUSK CLOUDS ----
                // Elongated horizontally (`el * 4` vs `u`) for realistic sweeping maritime cloud decks!
                let warp_u = u + (pnoise(u, el * 3, 7) - 128) / 4;
                let warp_v = el * 4 + (pnoise(u + 211, el * 4, 6) - 128) / 5;
                let cn = (pnoise(warp_u, warp_v, 8) * 10
                    + pnoise(warp_u, warp_v, 7) * 7
                    + pnoise(warp_u, warp_v, 6) * 5
                    + pnoise(warp_u, warp_v, 5) * 3
                    + pnoise(warp_u, warp_v, 4) * 2)
                    / 27;

                // Keep eastern open-ocean sky calmer & more tranquil; richer volcanic storm texture near eclipse
                let cloud_thresh = 114 + ((east_open * 32) >> 8) - ((ec_az * 16) >> 8);
                let cloud_alt_fade = if el < 14 {
                    (el * 256) / 14
                } else if el > 175 {
                    ((240 - el) * 256 / 65).max(0)
                } else {
                    256
                };
                let cloud_amt = (((cn - cloud_thresh).clamp(0, 96) * cloud_alt_fade) >> 8)
                    * (256 - ((east_open * 78) >> 8))
                    >> 8;

                if cloud_amt > 0 {
                    // Sunlit silver/amber lining where cloud density is thin and faces the eclipse
                    let backlit = (190 - (cloud_amt * 2)).clamp(0, 190);
                    let ec_lit = (24_000 / (ec_dist + 88)).clamp(0, 220);
                    let cloud_dark = blend(0x161828, 0x2e1726, ec_az as u32);
                    let cloud_rim = blend(0x7c5a6c, 0xf29656, ((ec_az + ec_lit).min(256)) as u32);
                    let cloud_c = blend(
                        cloud_dark,
                        cloud_rim,
                        ((backlit * (80 + ec_lit)) >> 8).clamp(0, 240) as u32,
                    );
                    c = blend(c, cloud_c, (cloud_amt * 2).min(210) as u32);
                }

                // ---- LAYER 2b: MOUNT AVERNO VOLCANIC STEAM PLUME ----
                if has_plume && el > 82 && el < 168 {
                    let drift = (plume_u + 75).max(0);
                    let plume_center = 104 + (drift * 22) / 160;
                    let plume_half = 10 + drift / 5;
                    let dp = (el - plume_center).abs();
                    if dp < plume_half {
                        let pn = pnoise(u * 2, el * 2, 5);
                        let p_fade =
                            ((plume_half - dp) * 256 / plume_half) * (165 - drift.min(165)) / 165;
                        let steam = ((p_fade * (pn - 75).clamp(0, 150)) >> 9).clamp(0, 115) as u32;
                        if steam > 0 {
                            let steam_col = blend(0x6e5466, 0xd89674, (ec_az * 200 >> 8) as u32);
                            c = blend(c, steam_col, steam);
                        }
                    }
                }

                // ---- LAYER 2c: CRISP TWILIGHT STARS IN DARKER UPPER SKY (WEST / SOUTH / ZENITH) ----
                if el > 52 && abs_ec_u > 280 && cloud_amt < 22 {
                    let star_h = hash(u * 3 + 17, el * 7 + 53);
                    if star_h > 253 {
                        let star_b = ((el - 52) * (256 - ec_az / 2)) >> 8;
                        let s_val = (star_b * (120 + (hash(u, el) & 127))) >> 9;
                        if s_val > 18 {
                            c = add(c, s_val, s_val, (s_val * 5) / 4);
                        }
                    }
                }

                // ---- LAYER 3: ORIGINAL SOL AVERNO BURNING ECLIPSE (yaw = 80, u = 240) ----
                if ec_dist < 420 {
                    // Wide atmospheric scattering bloom around the eclipse
                    let scatter = (17_500 / (ec_dist + 64) - 34).max(0);
                    let corona = (21_000 / (edge.abs() + 92) - 18).max(0);
                    c = add(
                        c,
                        scatter + (corona * 3) / 2,
                        (scatter * 7) / 12 + (corona * 2) / 3,
                        scatter / 4 + corona / 3,
                    );

                    // Dark eclipsed lunar disc with subtle glowing ember rim inside
                    if edge < 0 {
                        let inner_haze = 1_550 / (12 - edge);
                        let disc_n = pnoise(u, el * 2, 4) >> 4;
                        c = rgb(
                            20 + inner_haze + disc_n,
                            13 + inner_haze / 2 + disc_n / 2,
                            22 + inner_haze / 3 + disc_n / 2,
                        );
                    }
                    // Razor-bright diamond corona ring right at the lunar limb
                    let ring = (255 - edge.abs() * 19).max(0);
                    if ring > 0 {
                        c = add(c, ring * 2, (ring * 7) / 4, (ring * 5) / 4);
                    }
                    // Blazing inner solar prominence halo outside the lunar edge
                    if edge > 0 && edge < 72 {
                        let h_gl = 72 - edge;
                        c = add(c, h_gl * 3, (h_gl * 15) / 8, (h_gl * 7) / 8);
                    }
                }

                // ---- LAYER 4: DEPTH-LAYERED DISTANT LANDSCAPE (BACK-TO-FRONT OVER SKY) ----
                // Horizon aerial mist color matches the exact local bearing sky!
                let mist_col = blend(hor_col, 0x8f5b52, (ec_az * 150 >> 8) as u32);

                // 4a. Far volcanic caldera spine & distant eastern islets
                if el < fh {
                    let is_east_islet = u > 520 && u < 1300;
                    let depth_from_crest = fh - el;
                    if is_east_islet {
                        // Far misty maritime islets across the open eastern sea
                        let crag_n = pnoise(u + el, el * 2, 4);
                        let base_is = blend(0x2c3448, mist_col, 155);
                        let fog_v = (depth_from_crest * 45 / fh.max(1)).clamp(0, 65) as u32;
                        let mut ic = shade_mul(base_is, 232 + ((crag_n - 128) >> 3));
                        if depth_from_crest <= 1 && ec_az > 40 {
                            ic = add(ic, 18, 12, 8);
                        }
                        c = blend(ic, mist_col, (95 + fog_v).min(215));
                    } else {
                        // True 2D diagonal volcanic flank & ravine relief (zero vertical striping!)
                        let diag_u = u + el * ec_side;
                        let flank_a = pnoise(diag_u * 2, el * 2, 6);
                        let flank_b = pnoise(diag_u * 2 + 12, el * 2 + 4, 6);
                        let ravine = (flank_a - flank_b) * ec_side;
                        let fine = (pnoise(u * 2 - el, el * 3, 4) - 128) >> 3;
                        // Crest directional slope fades smoothly over top 14 rows only
                        let crest_w = (14 - depth_from_crest).clamp(0, 14);
                        let crest_lit = ((slope_f * ec_side * 8).clamp(-42, 54) * crest_w) / 14;
                        let lit = (ravine + crest_lit + fine).clamp(-56, 68);
                        let rock = blend(0x282034, 0x4b2a34, (ec_az * 190 >> 8) as u32);
                        let mut mc = shade_mul(rock, 214 + lit);
                        // Warm backlit ridge-crest rim catchlight along high volcanic ridges
                        if depth_from_crest <= 3 {
                            let rim = (4 - depth_from_crest) * (13 + (ec_az >> 3));
                            mc = add(mc, rim, (rim * 3) / 5, rim / 3);
                        }
                        // Strong aerial perspective + low valley mist pooling toward horizon
                        let base_mist =
                            (162 - el.min(118) + (depth_from_crest >> 2)).clamp(58, 190) as u32;
                        c = blend(mc, mist_col, base_mist);
                    }
                }

                // 4b. Mid volcanic basalt ridges & ravines (North & West)
                if el < mh {
                    let depth_from_crest = mh - el;
                    let diag_u = u - el * ec_side;
                    let flank_a = pnoise(diag_u * 2 + 77, el * 2, 5);
                    let flank_b = pnoise(diag_u * 2 + 87, el * 2 + 3, 5);
                    let ravine = (flank_a - flank_b) * ec_side;
                    let fine = (pnoise(u * 3 + el, el * 3, 4) - 128) >> 3;
                    let crest_w = (12 - depth_from_crest).clamp(0, 12);
                    let crest_lit = ((slope_m * ec_side * 10).clamp(-48, 60) * crest_w) / 12;
                    let lit = (ravine + crest_lit + fine).clamp(-60, 72);
                    let basalt = blend(0x1b1a28, 0x351e2b, (ec_az * 165 >> 8) as u32);
                    let mut mc = shade_mul(basalt, 204 + lit);
                    if depth_from_crest <= 2 {
                        let rim = (3 - depth_from_crest) * (10 + (ec_az >> 4));
                        mc = add(mc, rim, rim / 2, rim / 4);
                    }
                    let mist_m = (122 - (el * 3) / 2).clamp(32, 138) as u32;
                    c = blend(mc, mist_col, mist_m);
                }

                // 4c. Far southern coastal peninsula & distant twinkling city lights (South)
                if el < ch {
                    let silhouette = blend(0x161826, mist_col, 118);
                    let mut sc = shade_mul(silhouette, 224 + ((hash(u / 3, el / 2) - 128) >> 3));
                    // Waterfront highway/harbor light ribbon hugging the far southern coastline
                    if el <= 2 {
                        let road_h = hash(u, el * 13 + 7);
                        if road_h > 168 {
                            let lamp = if (road_h & 7) == 0 {
                                0xd8ecff // Crisp distant harbor beacon
                            } else {
                                0xffbe72 // Warm sodium coastal boulevard light
                            };
                            sc = blend(sc, lamp, (140 + (road_h - 168)).min(235) as u32);
                        }
                    } else if el < ch - 1 {
                        // Delicate far-off high-rise window clusters across the southern bay
                        let win_h = hash(u, el * 5 + 31);
                        let col_h = hash(u / 2, 409);
                        if col_h > 105 && win_h > 206 && (u & 1) == 0 && (el & 1) == 0 {
                            let w_col = match win_h & 3 {
                                0 => 0xffd088,
                                1 => 0xffb468,
                                2 => 0xf2e4cc,
                                _ => 0x9cd4ee,
                            };
                            let dist_fade = (135 + ((win_h - 206) * 2)).min(220) as u32;
                            sc = blend(sc, w_col, dist_fade);
                        }
                    } else if ch > 14 && (u & 3) == 1 && hash(u / 4, 733) > 215 {
                        // Occasional tiny aviation obstruction red dot atop the tallest distant tower
                        sc = blend(sc, 0xff483c, 185);
                    }
                    c = sc;
                }

                // 4d. Near coastal volcanic foothills & rocky headlands (North & West)
                if el < nh {
                    let depth_from_crest = nh - el;
                    let flank_a = pnoise(u * 3 + el + 193, el * 3, 4);
                    let flank_b = pnoise(u * 3 + el + 199, el * 3 + 2, 4);
                    let ravine = (flank_a - flank_b) * ec_side;
                    let crest_w = (8 - depth_from_crest).clamp(0, 8);
                    let crest_lit = ((slope_n * ec_side * 10).clamp(-40, 50) * crest_w) / 8;
                    let lit = (ravine + crest_lit).clamp(-48, 56);
                    let rock = blend(0x131520, 0x271924, (ec_az * 135 >> 8) as u32);
                    let mut nc = shade_mul(rock, 202 + lit);
                    if depth_from_crest <= 1 {
                        let rim = 8 + (ec_az >> 4);
                        nc = add(nc, rim, rim / 2, rim / 4);
                    }
                    // Ultra-sparse tiny hillside villa lights low on nearest volcanic foothills
                    if el >= 2 && el <= 7 && el < nh - 4 {
                        let vh = hash(u, el * 19 + 101);
                        if vh > 251 {
                            nc = blend(nc, 0xffc478, 165);
                        }
                    }
                    let coastal_mist = (62 - el * 3).clamp(12, 68) as u32;
                    c = blend(nc, mist_col, coastal_mist);
                }

                // ---- LAYER 5: SOFT COASTAL MARINE HAZE BAND AT SEA HORIZON ----
                if el < 7 {
                    let h_veil = (((7 - el) * (7 - el)) * 2).min(96) as u32;
                    let sea_mist = blend(hor_col, 0x625062, (east_open * 110 >> 8) as u32);
                    c = blend(c, sea_mist, h_veil);
                }

                // Subtle fine atmospheric dithering prevents any 8-bit dusk sky banding
                let dith = (hash(u, el) & 3) - 1;
                pan[row_idx] = if dith == 0 {
                    c
                } else {
                    add(c, dith, dith, dith)
                };
            }
        }
    }

    pub fn render_island_sky(p: &mut [u32], yaw: i32, f: i32, h: i32) {
        let rows = h.clamp(0, FB_H as i32) as usize;
        if rows == 0 || f <= 0 {
            return;
        }
        let needed = rows * FB_W;
        if p.len() < needed {
            return;
        }
        ensure_cooked();

        let pan = unsafe { &*(&raw const SKY_PAN) };

        // Precompute exact per-column perspective azimuth (`u_lut`) and vertical ray reciprocal
        // (`inv_rh = (1 << 22) / sqrt(f^2 + dx^2)`) on stack (5.76 KB total, zero heap).
        let mut u_lut = [0u16; FB_W];
        let mut inv_rh = [0u32; FB_W];

        let base_u_q4 = i64::from(yaw.rem_euclid(1024)) * 48; // 3 texels/yaw * 16 Q4 = 48
        let pan_q4 = (PAN_W as i64) * 16;
        let f_i64 = i64::from(f);
        let f2 = (f_i64 * f_i64) as u64;

        for x in 0..FB_W {
            let dx = x as i32 - HALF_W;
            let du_q4 = atan_signed_q4(dx, f);
            let u = ((base_u_q4 + i64::from(du_q4) + 8).rem_euclid(pan_q4) >> 4) as u16;
            u_lut[x] = u;

            let dx64 = i64::from(dx);
            let rh = isqrt_u64(f2 + (dx64 * dx64) as u64).max(1);
            inv_rh[x] = ((1u64 << 22) / rh).min(u64::from(u32::MAX)) as u32;
        }

        // Fast cache-friendly row-major scanout across `0..h` ONLY (zero divisions in inner loop!).
        let max_v = PAN_H - 1;
        for y in 0..rows {
            let dy = (rows - 1 - y) as u64;
            let out = &mut p[y * FB_W..y * FB_W + FB_W];
            for x in 0..FB_W {
                let t_q16 = ((dy * u64::from(inv_rh[x])) >> 6).min(65_535) as u32;
                let el_q4 = atan_unit_q4(t_q16);
                let v = (((el_q4 + 8) >> 4) as usize).min(max_v);
                let row_v = max_v - v;
                out[x] = pan[row_v * PAN_W + usize::from(u_lut[x])];
            }
        }
    }
}
