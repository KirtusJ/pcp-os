// Sol Averno 360-degree navigable 6x6 procedural cityscape renderer.
// Included into `art.rs` via `include!("sol_blocks.rs");`.
// Pure integer `#![no_std]`, zero allocation, zero floats, zero mutable globals.

/// Renders the finite 6x6 Sol Averno city blocks with depth over pre-rendered sky and street.
///
/// Integration contract:
/// - Intersections at multiples of 8000 cm on X and Z from -24000..=+24000.
/// - Solid building plots at `[8000*i + 1200 .. 8000*(i+1) - 1200]` for `i, j in -3..=2`.
/// - Camera right = `(cos*dx - sin*dz) >> 14`, depth `d = (sin*dx + cos*dz) >> 14`.
/// - Projection: `x = 480 + right*f/d`, `y = h + (cy - world_y)*f/d`, `z[k] = (1 << 26)/d`.
pub fn blocks(p: &mut [u32], z: &mut [i32], cx: i32, cz: i32, cy: i32, yaw: i32, f: i32, h: i32) {
    sol_blocks_impl::render_blocks(p, z, cx, cz, cy, yaw, f, h);
}

mod sol_blocks_impl {
    use super::{add, blend, hash, shade_mul, STOREFRONTS, WALLS};

    const FB_W: i32 = 960;
    const FB_H: i32 = 540;
    const HALF_W: i32 = 480;
    const NEAR_D: i64 = 64;
    const MAX_DIST_STD: i64 = 30_000; // 300 m standard city draw horizon
    const MAX_DIST_LANDMARK: i64 = 56_000; // 560 m archipelago skyline & strait landmark anchor
    const BLOCK_PITCH: i32 = 8_000;
    const PLOT_MARGIN: i32 = 1_200;
    const PLOT_SPAN: i32 = 5_600; // Exact 8 x 700 cm architectural bay grid
    const STORE_H: i32 = 640; // Fixed human-scale luxury storefront/canopy height (6.4 m)

    // World-space burning dusk eclipse direction (NNE, Q14 unit vector matching sky shift 0).
    const ECLIPSE_WX: i64 = 7_723;
    const ECLIPSE_WZ: i64 = 14_450;

    // Cardinal outward face identifiers for 360-degree directional lighting.
    const FACE_SOUTH: u8 = 0; // -Z outward normal
    const FACE_NORTH: u8 = 1; // +Z outward normal
    const FACE_WEST: u8 = 2; // -X outward normal
    const FACE_EAST: u8 = 3; // +X outward normal

    // District identities across the 6x6 Sol Averno grid.
    const DIST_CORE: u8 = 0; // Eclipse Financial Core (center 2x2)
    const DIST_PALAZZO: u8 = 1; // Brimstone Palazzo & Grand Hotel Strip (north)
    const DIST_RIVIERA: u8 = 2; // Riviera Terraces & Waterfront (west)
    const DIST_GALERIA: u8 = 3; // Galeria Arts & Nightlife Boulevard (east)
    const DIST_MONOLITH: u8 = 4; // Marina Monolith & Design Quarter (south)

    struct View {
        cx: i32,
        cz: i32,
        cy: i32,
        sin_y: i64,
        cos_y: i64,
        f: i64,
        h: i64,
        ec_r: i64,
        ec_d: i64,
        walls: &'static [[u32; 256 * 256]; 6],
        stores: &'static [[u32; 256 * 128]; 6],
    }

    #[derive(Clone, Copy)]
    struct BoxStyle {
        arch: usize,
        store_arch: usize,
        u_phase: i32,
        var_shade: i32,
        crown_col: u32,
        roof_col: u32,
        has_podium: bool,
        crown_band_cm: i32,
        crown_bright: bool,
        lit_parapet: bool,
    }

    #[derive(Clone, Copy)]
    struct BlockPlan {
        i: i32,
        j: i32,
        dist2: i64,
        landmark: bool,
    }

    #[inline(always)]
    fn is_landmark_block(i: i32, j: i32) -> bool {
        (i == 0 && j == 0)
            || (i == -1 && j == 0)
            || (i == 0 && j == -1)
            || (i == -1 && j == -1)
            || (i == 0 && j == 2)
    }

    #[inline(always)]
    fn to_cam(v: &View, wx: i32, wz: i32) -> (i64, i64) {
        let dx = i64::from(wx) - i64::from(v.cx);
        let dz = i64::from(wz) - i64::from(v.cz);
        let right = (v.cos_y * dx - v.sin_y * dz) >> 14;
        let depth = (v.sin_y * dx + v.cos_y * dz) >> 14;
        (right, depth)
    }

    #[inline(always)]
    fn column_haze(v: &View, x: i32, d: i64) -> (u32, u32) {
        // Aerial perspective begins gently past 55 m so foreground stays razor crisp.
        let fog = ((d - 5_500) / 115).clamp(0, 212) as u32;
        if fog == 0 {
            return (0x543a4c, 0);
        }
        let dx_ray = i64::from(x - HALF_W);
        let dot = (dx_ray * v.ec_r + v.f * v.ec_d) >> 14;
        let ec_w = ((dot + 460) * 256 / 1_120).clamp(0, 256) as u32;
        let haze = blend(0x463348, 0xa4664f, ec_w);
        (haze, fog)
    }

    #[inline(always)]
    fn face_lighting(face: u8) -> (i32, i32, i32, i32) {
        // World-space directional dusk key (NNE eclipse) + cool coastal twilight fill.
        // Returns (mul256, tint_r, tint_g, tint_b).
        match face {
            FACE_NORTH => (272, 14, 6, 0), // Warm eclipse key light
            FACE_EAST => (258, 11, 5, 1),  // Golden raking sunlight
            FACE_SOUTH => (212, 0, 1, 7),  // Calm dusk fill
            _ => (184, -3, 0, 11),         // Deep cool architectural shadow
        }
    }

    #[inline(always)]
    fn apply_face_tint(c: u32, mul: i32, tr: i32, tg: i32, tb: i32) -> u32 {
        let s = shade_mul(c, mul);
        if tr == 0 && tg == 0 && tb == 0 {
            s
        } else {
            add(s, tr, tg, tb)
        }
    }

    pub fn render_blocks(
        p: &mut [u32],
        z: &mut [i32],
        cx: i32,
        cz: i32,
        cy: i32,
        yaw: i32,
        f: i32,
        h: i32,
    ) {
        if p.len() < (FB_W * FB_H) as usize || z.len() < (FB_W * FB_H) as usize || f <= 0 {
            return;
        }
        let sin_y = i64::from(crate::assets::sin(yaw));
        let cos_y = i64::from(crate::assets::sin(yaw.wrapping_add(256)));
        let ec_r = (cos_y * ECLIPSE_WX - sin_y * ECLIPSE_WZ) >> 14;
        let ec_d = (sin_y * ECLIPSE_WX + cos_y * ECLIPSE_WZ) >> 14;

        // Read-only views into pre-built procedural architectural textures in `art.rs`.
        let walls = unsafe { &*(&raw const WALLS) };
        let stores = unsafe { &*(&raw const STOREFRONTS) };

        let view = View {
            cx,
            cz,
            cy,
            sin_y,
            cos_y,
            f: i64::from(f),
            h: i64::from(h),
            ec_r,
            ec_d,
            walls,
            stores,
        };

        // 1. Collect frustum-visible blocks from the finite 6x6 city (`i, j in -3..=2`).
        let mut list = [BlockPlan {
            i: 0,
            j: 0,
            dist2: 0,
            landmark: false,
        }; 36];
        let mut count = 0usize;

        let f_guard = view.f.max(1);
        for i in -3..=2i32 {
            let bcx = i * BLOCK_PITCH + BLOCK_PITCH / 2;
            for j in -3..=2i32 {
                if crate::game::buildings::lot(i, j).is_none() {
                    continue;
                }
                let bcz = j * BLOCK_PITCH + BLOCK_PITCH / 2;
                let (br, bd) = to_cam(&view, bcx, bcz);
                let landmark = is_landmark_block(i, j);
                let max_d = if landmark {
                    MAX_DIST_LANDMARK
                } else {
                    MAX_DIST_STD
                };
                // Bounding radius of a 5600x5600 plot is ~3960 cm (use 4100 cm safety margin).
                if bd + 4_100 < NEAR_D || bd - 4_100 > max_d {
                    continue;
                }
                let max_r = ((bd.max(0) + 4_100) * 510) / f_guard + 4_200;
                if br.abs() > max_r {
                    continue;
                }
                let dx = i64::from(bcx) - i64::from(cx);
                let dz = i64::from(bcz) - i64::from(cz);
                list[count] = BlockPlan {
                    i,
                    j,
                    dist2: dx * dx + dz * dz,
                    landmark,
                };
                count += 1;
            }
        }

        // 2. Insertion-sort front-to-back so near blocks populate `z[]` first (maximum early-Z reject!).
        for a in 1..count {
            let cur = list[a];
            let mut b = a;
            while b > 0 && list[b - 1].dist2 > cur.dist2 {
                list[b] = list[b - 1];
                b -= 1;
            }
            list[b] = cur;
        }

        // 3. Draw each surviving block with district-authentic multi-tier 3D massing.
        for idx in 0..count {
            let blk = list[idx];
            draw_city_block(&view, p, z, blk.i, blk.j, blk.dist2, blk.landmark);
        }

        // 4. Draw outer-island archipelago landmarks (`OUTPOSTS`), sorted front-to-back.
        let outposts = &crate::game::island::OUTPOSTS;
        let mut olist = [(0usize, 0i64); crate::game::island::OUTPOSTS.len()];
        let mut ocount = 0usize;
        for (oi, o) in outposts.iter().enumerate() {
            let [ox0, ox1, oz0, oz1] = o.footprint;
            if oi >= 18 && (ox0 - cx).abs().max((oz0 - cz).abs()) > 20100 {
                continue;
            }
            let ocx = (ox0 + ox1) / 2;
            let ocz = (oz0 + oz1) / 2;
            let (br, bd) = to_cam(&view, ocx, ocz);
            if bd + 3_200 < NEAR_D || bd - 3_200 > MAX_DIST_LANDMARK {
                continue;
            }
            let max_r = ((bd.max(0) + 3_200) * 510) / f_guard + 3_400;
            if br.abs() > max_r {
                continue;
            }
            let dx = i64::from(ocx) - i64::from(cx);
            let dz = i64::from(ocz) - i64::from(cz);
            olist[ocount] = (oi, dx * dx + dz * dz);
            ocount += 1;
        }
        for a in 1..ocount {
            let cur = olist[a];
            let mut b = a;
            while b > 0 && olist[b - 1].1 > cur.1 {
                olist[b] = olist[b - 1];
                b -= 1;
            }
            olist[b] = cur;
        }
        for k in 0..ocount {
            let o = &outposts[olist[k].0];
            draw_outpost(&view, p, z, o);
        }
    }

    fn draw_outpost(v: &View, p: &mut [u32], z: &mut [i32], o: &crate::game::island::Outpost) {
        let [x0, x1, z0, z1] = o.footprint;
        let pod_h = if o.island == crate::game::island::ISLAND_CINDER {
            760
        } else {
            640
        };
        let roof_col = match o.arch {
            0 | 2 => 0x4b4448,
            3 => 0x261f29,
            _ => 0x2a2d38,
        };
        let base_style = BoxStyle {
            arch: o.arch,
            store_arch: o.store_arch,
            u_phase: (o.island as i32) * 64,
            var_shade: 258,
            crown_col: o.crown_col,
            roof_col,
            has_podium: true,
            crown_band_cm: 95,
            crown_bright: !o.has_tower,
            lit_parapet: true,
        };
        draw_box(v, p, z, x0, x1, 0, pod_h, z0, z1, &base_style);

        let upper_h = (pod_h + (o.floors - 1).max(1) * 360).max(pod_h + 720);
        let upper_style = BoxStyle {
            has_podium: false,
            crown_band_cm: 120,
            crown_bright: true,
            ..base_style
        };
        // Inset 350 cm so every outer-island pavilion reads with crisp coastal terrace setbacks
        let inset = 350;
        if x1 - x0 > inset * 2 + 700 && z1 - z0 > inset * 2 + 700 {
            draw_box(
                v,
                p,
                z,
                x0 + inset,
                x1 - inset,
                pod_h,
                upper_h,
                z0 + inset,
                z1 - inset,
                &upper_style,
            );
            if o.has_tower {
                let t_in = inset + 700;
                if x1 - x0 > t_in * 2 + 600 && z1 - z0 > t_in * 2 + 600 {
                    let crown_h = if o.island == crate::game::island::ISLAND_CINDER {
                        1_080
                    } else {
                        540
                    };
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + t_in,
                        x1 - t_in,
                        upper_h,
                        upper_h + crown_h,
                        z0 + t_in,
                        z1 - t_in,
                        &upper_style,
                    );
                }
            }
        }
    }

    fn draw_city_block(
        v: &View,
        p: &mut [u32],
        z: &mut [i32],
        i: i32,
        j: i32,
        dist2: i64,
        landmark: bool,
    ) {
        let Some(model) = crate::game::buildings::lot(i, j) else {
            return;
        };
        let [x0, x1, z0, z1] = model.footprint;
        let dist = model.zone;
        let h0 = hash(i * 17 + 53, j * 29 + 91);
        let h1 = hash(i * 41 - 19, j * 13 + 7);
        let h2 = hash(i * 7 + j * 31, i * 11 - j * 23);

        // Select facade & street-podium architectural styles tailored to each district.
        let (_, store_arch, alt_arch) = match dist {
            DIST_CORE => {
                if model.mass == 4 {
                    (1usize, 1usize, 4usize) // Iconic Eclipse Spire: obsidian low-E glass + gold crown
                } else if (i + j) & 1 == 0 {
                    (1, 1, 5) // Obsidian corporate glass + steel gallery podium
                } else {
                    (4, 4, 1) // Solaris Plaza warm amber-gold glazing
                }
            }
            DIST_PALAZZO => {
                if h0 % 3 == 0 {
                    (3, 3, 0) // Brimstone Galeria dark baroque basalt
                } else {
                    (0, 0, 4) // Palazzo Averno warm honed travertine & hotel loggias
                }
            }
            DIST_RIVIERA => {
                if h0 % 3 == 0 {
                    (0, 2, 2) // Travertine tower over striped coastal boutique podium
                } else {
                    (2, 2, 0) // Sculpted white-sand Riviera Terraces
                }
            }
            DIST_GALERIA => match h0 % 3 {
                0 => (3, 3, 4), // Dark fluted basalt & warm ember galleries
                1 => (4, 3, 1), // Amber solar glass over dark velvet gallery podium
                _ => (5, 0, 3), // Copper-trimmed slate & travertine showroom
            },
            _ => {
                // DIST_MONOLITH (South Design Quarter)
                if h0 % 3 == 0 {
                    (1, 5, 5) // Dark glass loft over architectural slate showroom
                } else {
                    (5, 5, 1) // Marina Monolith slate concrete & copper reveals
                }
            }
        };

        let arch = model.cladding;
        let u_phase = ((h1 & 3) * 64) as i32; // Exact 64-texel bay phase -> zero corner seams
        let var_shade = [244, 252, 260, 268][(h2 & 3) as usize];
        let crown_col = match dist {
            DIST_CORE => {
                if arch == 1 {
                    0xb2e4f4 // Crisp financial-core cool white-cyan halo
                } else {
                    0xffd688 // Solaris warm champagne-gold crown
                }
            }
            DIST_PALAZZO => 0xf4cc82, // Warm luxury hotel gold
            DIST_RIVIERA => 0xffe4bc, // Sunlit coastal ivory
            DIST_GALERIA => 0xf4925c, // Subtle baroque ember-copper
            _ => 0xdca87c,            // Brushed copper-titanium
        };
        let roof_col = match arch {
            0 | 2 => 0x4b4448, // Warm coastal gravel membrane
            1 | 5 => 0x262934, // Dark architectural slate roof
            3 => 0x2a222b,     // Obsidian basalt roof
            _ => 0x3b3236,     // Bronze-tinted composite deck
        };

        // Vary outer street-wall podium height (1, 2, or 3 stories) while keeping storefronts at
        // true 6.4 m human scale (`STORE_H`) so avenues have dramatic stepped urban rhythm!
        let pod_h = match dist {
            DIST_CORE => {
                if model.mass == 4 {
                    1_360 // Monumental 3-story plaza podium for the Eclipse Spire
                } else if ((i + j) & 1) == 0 {
                    1_000
                } else {
                    1_360
                }
            }
            DIST_PALAZZO => [640, 1_000, 1_360][(h2 as usize) % 3],
            DIST_RIVIERA => [640, 640, 1_000][(h2 as usize) % 3],
            DIST_GALERIA => [1_000, 640, 1_360][(h2 as usize) % 3],
            _ => [640, 1_000, 1_000][(h2 as usize) % 3],
        };

        let far_lod = dist2 > 26_000i64 * 26_000i64;
        let base_style = BoxStyle {
            arch,
            store_arch,
            u_phase,
            var_shade,
            crown_col,
            roof_col,
            has_podium: true,
            crown_band_cm: 95,
            crown_bright: false,
            lit_parapet: true,
        };

        // ---------------------------------------------------------------------
        // ICONIC LANDMARK (0, 0): THE ECLIPSE SPIRE (148 m downtown compass)
        // ---------------------------------------------------------------------
        if model.mass == 4 {
            // Solid 56x56 m grand plaza podium (footprint matches solid plot exactly).
            draw_box(v, p, z, x0, x1, 0, pod_h, z0, z1, &base_style);

            // Tier 1: Sculpted 42x42 m obsidian shaft (7 bay margin = 700 cm inset).
            let t1_style = BoxStyle {
                has_podium: false,
                crown_band_cm: 120,
                crown_bright: true,
                ..base_style
            };
            draw_box(
                v,
                p,
                z,
                x0 + 700,
                x1 - 700,
                pod_h,
                6_200,
                z0 + 700,
                z1 - 700,
                &t1_style,
            );

            // Tier 2: Dramatic 28x28 m setback mid-tower with warm sky-deck belt.
            let t2_style = BoxStyle {
                arch: 1,
                crown_col: 0xffd886,
                crown_band_cm: 150,
                crown_bright: true,
                has_podium: false,
                ..base_style
            };
            draw_box(
                v,
                p,
                z,
                x0 + 1_400,
                x1 - 1_400,
                6_200,
                10_400,
                z0 + 1_400,
                z1 - 1_400,
                &t2_style,
            );

            // Tier 3: Illuminated Solaris-gold penthouse lantern (14x14 m).
            let t3_style = BoxStyle {
                arch: alt_arch,
                crown_col: 0xffe296,
                crown_band_cm: 180,
                crown_bright: true,
                has_podium: false,
                ..base_style
            };
            draw_box(
                v,
                p,
                z,
                x0 + 2_100,
                x1 - 2_100,
                10_400,
                12_600,
                z0 + 2_100,
                z1 - 2_100,
                &t3_style,
            );

            // Tier 4: Slender obsidian-and-gold architectural crown spire (4x4 m -> 148 m).
            let spire_style = BoxStyle {
                arch: 3,
                crown_col: 0xffe8a0,
                crown_band_cm: 360,
                crown_bright: true,
                has_podium: false,
                var_shade: 268,
                ..base_style
            };
            draw_box(
                v,
                p,
                z,
                x0 + 2_600,
                x1 - 2_600,
                12_600,
                14_800,
                z0 + 2_600,
                z1 - 2_600,
                &spire_style,
            );
            return;
        }

        // Solid 56x56 m ground podium on EVERY block (keeps solid collision footprint exact).
        draw_box(v, p, z, x0, x1, 0, pod_h, z0, z1, &base_style);

        // Choose one of 5 distinct upper architectural morphologies by district + block hash.
        let morph = model.mass;
        let tower_h = (model.floors * 360).max(pod_h + 1440);
        let upper_style = BoxStyle {
            has_podium: false,
            lit_parapet: true,
            ..base_style
        };
        let crown_style = BoxStyle {
            arch: alt_arch,
            has_podium: false,
            crown_band_cm: 120,
            crown_bright: true,
            var_shade: (var_shade + 8).min(276),
            ..base_style
        };

        match morph {
            // 0: STEPPED CORPORATE ZIGGURAT (podium + 42x42 shaft + 28x28 setback + penthouse)
            0 => {
                let h1_top =
                    (pod_h + ((tower_h - pod_h) * 58 / 100 / 360) * 360).max(pod_h + 1_080);
                draw_box(
                    v,
                    p,
                    z,
                    x0 + 700,
                    x1 - 700,
                    pod_h,
                    h1_top,
                    z0 + 700,
                    z1 - 700,
                    &upper_style,
                );
                draw_box(
                    v,
                    p,
                    z,
                    x0 + 1_400,
                    x1 - 1_400,
                    h1_top,
                    tower_h,
                    z0 + 1_400,
                    z1 - 1_400,
                    &crown_style,
                );
                if !far_lod || landmark {
                    let pent_h = if landmark { 1_080 } else { 640 };
                    let mech_style = BoxStyle {
                        arch: 3,
                        crown_band_cm: 140,
                        crown_bright: landmark,
                        ..crown_style
                    };
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 2_100,
                        x1 - 2_100,
                        tower_h,
                        tower_h + pent_h,
                        z0 + 2_100,
                        z1 - 2_100,
                        &mech_style,
                    );
                }
            }

            // 1: TWIN COASTAL RESORT TOWERS (sky canyon cleanly visible between opposite wings!)
            1 => {
                let h_a = tower_h;
                let h_b = (tower_h - 1_080).max(pod_h + 1_800);
                let flip_axis = ((i + j) & 1) == 0;
                if flip_axis {
                    // Twin towers separated along X (21x42 m each, 7 m open sky gap between them)
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 350,
                        x0 + 2_450,
                        pod_h,
                        h_a,
                        z0 + 700,
                        z1 - 700,
                        &upper_style,
                    );
                    draw_box(
                        v,
                        p,
                        z,
                        x1 - 2_450,
                        x1 - 350,
                        pod_h,
                        h_b,
                        z0 + 700,
                        z1 - 700,
                        &crown_style,
                    );
                    if !far_lod {
                        draw_box(
                            v,
                            p,
                            z,
                            x0 + 700,
                            x0 + 2_100,
                            h_a,
                            h_a + 520,
                            z0 + 1_400,
                            z1 - 1_400,
                            &crown_style,
                        );
                    }
                } else {
                    // Twin towers separated along Z (42x21 m each, 7 m open sky gap)
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 700,
                        x1 - 700,
                        pod_h,
                        h_a,
                        z0 + 350,
                        z0 + 2_450,
                        &upper_style,
                    );
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 700,
                        x1 - 700,
                        pod_h,
                        h_b,
                        z1 - 2_450,
                        z1 - 350,
                        &crown_style,
                    );
                    if !far_lod {
                        draw_box(
                            v,
                            p,
                            z,
                            x0 + 1_400,
                            x1 - 1_400,
                            h_a,
                            h_a + 520,
                            z0 + 700,
                            z0 + 2_100,
                            &crown_style,
                        );
                    }
                }
            }

            // 2: ASYMMETRIC L-COURT PALAZZO (tall corner tower + non-overlapping perpendicular wing)
            2 => {
                let wing_h =
                    (pod_h + ((tower_h - pod_h) * 48 / 100 / 360) * 360).max(pod_h + 1_080);
                let corner = (h2 & 3) as i32;
                let (tx0, tx1, wx0, wx1) = if (corner & 1) == 0 {
                    // Tower on west half [350..3150], wing seamlessly abuts east side [3150..5250] (zero overlap!)
                    (x0 + 350, x0 + 3_150, x0 + 3_150, x1 - 350)
                } else {
                    // Tower on east half [2450..5250], wing seamlessly abuts west side [350..2450]
                    (x1 - 3_150, x1 - 350, x0 + 350, x1 - 3_150)
                };
                let (tz0, tz1, wz0, wz1) = if (corner & 2) == 0 {
                    (z0 + 350, z0 + 3_150, z0 + 350, z0 + 2_450)
                } else {
                    (z1 - 3_150, z1 - 350, z1 - 2_450, z1 - 350)
                };
                // Primary 28x28 m corner tower
                draw_box(v, p, z, tx0, tx1, pod_h, tower_h, tz0, tz1, &upper_style);
                // Perpendicular 21x21 m terrace wing along the adjacent boulevard (zero coplanar z-fight)
                draw_box(v, p, z, wx0, wx1, pod_h, wing_h, wz0, wz1, &crown_style);
                // Recessed penthouse pavilion crowning the main corner tower
                if !far_lod {
                    draw_box(
                        v,
                        p,
                        z,
                        tx0 + 700,
                        tx1 - 700,
                        tower_h,
                        tower_h + 560,
                        tz0 + 700,
                        tz1 - 700,
                        &crown_style,
                    );
                }
            }

            // 3: SCULPTED RIVIERA TERRACES (cascading coastal setbacks + sunlit penthouse cabana)
            3 => {
                let h1_top =
                    (pod_h + ((tower_h - pod_h) * 45 / 100 / 360) * 360).max(pod_h + 1_080);
                let h2_top = tower_h;
                // Broad 49x49 m first terrace deck
                draw_box(
                    v,
                    p,
                    z,
                    x0 + 350,
                    x1 - 350,
                    pod_h,
                    h1_top,
                    z0 + 350,
                    z1 - 350,
                    &upper_style,
                );
                // Inland-shifted 35x42 m second terrace (opens a wide western sunset deck!)
                let shift_x = if i < 0 { 700 } else { 0 };
                draw_box(
                    v,
                    p,
                    z,
                    x0 + 700 + shift_x,
                    x0 + 4_200 + shift_x,
                    h1_top,
                    h2_top,
                    z0 + 700,
                    z1 - 700,
                    &upper_style,
                );
                // Panoramic glowing rooftop penthouse suite (21x28 m)
                if !far_lod {
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 1_400 + shift_x / 2,
                        x0 + 3_500 + shift_x / 2,
                        h2_top,
                        h2_top + 600,
                        z0 + 1_400,
                        z1 - 1_400,
                        &crown_style,
                    );
                }
            }

            // 4: OFFSET ARCHITECTURAL SLAB & STEPPED ANNEX (dramatic modern skyline profile)
            _ => {
                let annex_h =
                    (pod_h + ((tower_h - pod_h) * 56 / 100 / 360) * 360).max(pod_h + 1_440);
                let along_z = ((i + j + h2) & 1) == 0;
                if along_z {
                    // Tall 28x49 m primary slab + contrasting 21x28 m side annex
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 350,
                        x0 + 3_150,
                        pod_h,
                        tower_h,
                        z0 + 350,
                        z1 - 350,
                        &upper_style,
                    );
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 3_150,
                        x1 - 350,
                        pod_h,
                        annex_h,
                        z0 + 1_400,
                        z1 - 1_400,
                        &crown_style,
                    );
                    if !far_lod || landmark {
                        draw_box(
                            v,
                            p,
                            z,
                            x0 + 1_050,
                            x0 + 2_450,
                            tower_h,
                            tower_h + 640,
                            z0 + 1_400,
                            z1 - 1_400,
                            &crown_style,
                        );
                    }
                } else {
                    // Tall 49x28 m primary slab + contrasting 28x21 m side annex
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 350,
                        x1 - 350,
                        pod_h,
                        tower_h,
                        z0 + 350,
                        z0 + 3_150,
                        &upper_style,
                    );
                    draw_box(
                        v,
                        p,
                        z,
                        x0 + 1_400,
                        x1 - 1_400,
                        pod_h,
                        annex_h,
                        z0 + 3_150,
                        z1 - 350,
                        &crown_style,
                    );
                    if !far_lod || landmark {
                        draw_box(
                            v,
                            p,
                            z,
                            x0 + 1_400,
                            x1 - 1_400,
                            tower_h,
                            tower_h + 640,
                            z0 + 1_050,
                            z0 + 2_450,
                            &crown_style,
                        );
                    }
                }
            }
        }
    }

    /// Draws an axis-aligned 3D architectural volume with exact backface culling, near-plane
    /// clipping, perspective-correct vertical walls, and horizontal rooftop cap when `cy > y_hi`.
    fn draw_box(
        v: &View,
        p: &mut [u32],
        z: &mut [i32],
        bx0: i32,
        bx1: i32,
        y_lo: i32,
        y_hi: i32,
        bz0: i32,
        bz1: i32,
        style: &BoxStyle,
    ) {
        if bx1 <= bx0 || bz1 <= bz0 || y_hi <= y_lo {
            return;
        }
        // Only the <= 2 exterior vertical faces oriented toward the camera are ever drawn.
        // Oriented strictly left-to-right from outside so `cross = r1*d0 - r0*d1 > 0`.
        if v.cz < bz0 {
            draw_wall(
                v,
                p,
                z,
                bx0,
                bz0,
                bx1,
                bz0,
                y_lo,
                y_hi,
                bx1 - bx0,
                FACE_SOUTH,
                style,
            );
        } else if v.cz > bz1 {
            draw_wall(
                v,
                p,
                z,
                bx1,
                bz1,
                bx0,
                bz1,
                y_lo,
                y_hi,
                bx1 - bx0,
                FACE_NORTH,
                style,
            );
        }

        if v.cx < bx0 {
            draw_wall(
                v,
                p,
                z,
                bx0,
                bz1,
                bx0,
                bz0,
                y_lo,
                y_hi,
                bz1 - bz0,
                FACE_WEST,
                style,
            );
        } else if v.cx > bx1 {
            draw_wall(
                v,
                p,
                z,
                bx1,
                bz0,
                bx1,
                bz1,
                y_lo,
                y_hi,
                bz1 - bz0,
                FACE_EAST,
                style,
            );
        }

        // Watertight horizontal roof / setback terrace cap whenever camera is above `y_hi`.
        if v.cy > y_hi {
            draw_roof_cap(v, p, z, bx0, bx1, bz0, bz1, y_hi, style);
        }
    }

    /// Exact perspective-correct vertical wall rasterizer using 2D ray-segment intersection.
    /// Zero affine stretch at any oblique angle, zero near-plane popping, debug-overflow safe.
    #[allow(clippy::too_many_arguments)]
    fn draw_wall(
        v: &View,
        p: &mut [u32],
        z: &mut [i32],
        wx0: i32,
        wz0: i32,
        wx1: i32,
        wz1: i32,
        y_lo: i32,
        y_hi: i32,
        wall_len: i32,
        face: u8,
        style: &BoxStyle,
    ) {
        if wall_len <= 0 {
            return;
        }
        let (r0, d0) = to_cam(v, wx0, wz0);
        let (r1, d1) = to_cam(v, wx1, wz1);

        // Reject behind-camera walls immediately.
        if d0 < NEAR_D && d1 < NEAR_D {
            return;
        }

        // Exact front-facing winding check in camera (right, depth) plane.
        let cross = r1 * d0 - r0 * d1;
        if cross <= 0 {
            return;
        }

        // Clip segment endpoints to `d >= NEAR_D` purely to find the exact screen X interval.
        let (mut cr0, mut cd0) = (r0, d0);
        let (mut cr1, mut cd1) = (r1, d1);
        if cd0 < NEAR_D {
            let den = cd1 - cd0;
            if den <= 0 {
                return;
            }
            let num = NEAR_D - cd0;
            cr0 = cr0 + ((cr1 - cr0) * num) / den;
            cd0 = NEAR_D;
        } else if cd1 < NEAR_D {
            let den = cd0 - cd1;
            if den <= 0 {
                return;
            }
            let num = NEAR_D - cd1;
            cr1 = cr1 + ((cr0 - cr1) * num) / den;
            cd1 = NEAR_D;
        }

        let sx0 = i64::from(HALF_W) + (cr0 * v.f) / cd0;
        let sx1 = i64::from(HALF_W) + (cr1 * v.f) / cd1;
        if sx1 <= sx0 {
            return;
        }

        let x_lo = sx0.max(0).min(i64::from(FB_W)) as i32;
        let x_hi = (sx1 + 1).max(0).min(i64::from(FB_W)) as i32;
        if x_lo >= x_hi {
            return;
        }

        let dr = r1 - r0;
        let dd = d1 - d0;
        let f_cross = v.f * cross;
        let f_r0 = v.f * r0;
        let len64 = i64::from(wall_len);
        let cy64 = i64::from(v.cy);
        let y_hi64 = i64::from(y_hi);
        let y_lo64 = i64::from(y_lo);
        let store_h64 = i64::from(STORE_H);

        let img = &v.walls[style.arch % 6];
        let store = &v.stores[style.store_arch % 6];
        let (face_mul, tr, tg, tb) = face_lighting(face);
        let base_mul = (face_mul * style.var_shade) >> 8;
        let wall_phase = style.u_phase + (i32::from(face) * 64);

        for x in x_lo..x_hi {
            let dx_ray = i64::from(x - HALF_W);
            let den = v.f * dr - dx_ray * dd;
            if den <= 0 {
                continue;
            }
            let d_col = f_cross / den;
            if d_col < NEAR_D || d_col > MAX_DIST_LANDMARK + 4_500 {
                continue;
            }

            let inv_i64 = (1i64 << 26) / d_col;
            if inv_i64 <= 0 {
                continue;
            }
            let inv = inv_i64.min(i64::from(i32::MAX)) as i32;

            // Project vertical wall span for this exact column depth `d_col`.
            let y_top_i64 = v.h + ((cy64 - y_hi64) * v.f) / d_col;
            let y_bot_i64 = v.h + ((cy64 - y_lo64) * v.f) / d_col;
            let y_start = y_top_i64.max(0).min(i64::from(FB_H)) as i32;
            let y_end = (y_bot_i64 + 1).max(0).min(i64::from(FB_H)) as i32;
            if y_start >= y_end {
                continue;
            }

            // Exact perspective-correct horizontal wall coordinate in cm (`0..=wall_len`).
            let num = dx_ray * d0 - f_r0;
            let u_cm = ((len64 * num) / den).clamp(0, len64) as i32;

            // World-scale architectural bay mapping: 700 cm = exact 64 texels (10.94 cm/texel).
            // All setback widths are multiples of 700 cm so corners ALWAYS land cleanly on piers!
            let u_tex = (((u_cm * 64) / 700 + wall_phase) & 255) as usize;

            // Crisp architectural corner arris bevel & subtle distance-safe street bounce.
            let mut col_mul = base_mul;
            let near_edge = u_cm < 46 || u_cm > wall_len - 46;
            if near_edge {
                col_mul += if face == FACE_NORTH || face == FACE_EAST {
                    24
                } else {
                    14
                };
            }
            // Subtle architectural facade modulation so long 56 m walls feel subtly varied across bays
            let bay_mod = if ((u_cm / 700) & 1) == 0 { 0 } else { -5 };
            col_mul += bay_mod;

            let (haze, fog) = column_haze(v, x, d_col);

            // Split column cleanly at fixed human-scale storefront canopy height (`STORE_H = 640 cm`).
            let pod_start = if style.has_podium && y_lo < STORE_H {
                let y_pod_i64 = v.h + ((cy64 - store_h64) * v.f) / d_col;
                y_pod_i64.max(i64::from(y_start)).min(i64::from(y_end)) as i32
            } else {
                y_end
            };

            let mut k = (y_start * FB_W + x) as usize;

            // -----------------------------------------------------------------
            // LOOP A: UPPER ARCHITECTURAL TOWER FLOORS & CROWN PARAPET
            // -----------------------------------------------------------------
            if y_start < pod_start {
                // World elevation in Q12 at `y_start`, stepping downward by `d_col / f` per row.
                let wy_start_q12 =
                    (cy64 << 12) - ((i64::from(y_start) - v.h) * (d_col << 12)) / v.f;
                let dy_top_q12 = ((y_hi64 << 12) - wy_start_q12).max(0);

                // Floor scale: 16 texels = 360 cm (exact 3.6 m contemporary luxury floor height).
                let mut v_q12 = (dy_top_q12 * 2) / 45;
                let v_step_q12 = ((d_col << 13) / (v.f * 45)).max(1);

                // Crisp crown cornice band & base contact ambient occlusion band (i64-safe before clamp).
                let crown_px = ((i64::from(style.crown_band_cm) * v.f) / d_col).clamp(1, 22);
                let crown_end = (y_top_i64 + crown_px).max(0).min(i64::from(pod_start)) as i32;
                let ao_px = ((105i64 * v.f) / d_col).clamp(0, 14);
                let ao_start = (y_bot_i64 - ao_px)
                    .max(i64::from(y_start))
                    .min(i64::from(pod_start)) as i32;
                let ao_step_q8 = (76 << 8) / (ao_px.max(1) as i32);
                let col_off = u_tex << 8;

                // Smooth canyon-to-sky sunset luminance gradient across tall facades (zero inner-loop div).
                let span_rows = (pod_start - y_start).max(1);
                let sky_step_q8 = (16 << 8) / span_rows;
                let mut sky_q8 = 10 << 8; // +10 near roof -> -6 near podium base

                for y in y_start..pod_start {
                    if inv > z[k] {
                        let vy = ((v_q12 >> 12) & 255) as usize;
                        let raw = img[col_off + vy];
                        let mut m = col_mul + (sky_q8 >> 8);
                        if y >= ao_start && !style.has_podium {
                            // Setback terrace contact shadow where upper tower meets podium roof
                            let frac = ((y - ao_start) * ao_step_q8) >> 8;
                            m = (m - frac).max(95);
                        }
                        let mut c = apply_face_tint(raw, m, tr, tg, tb);
                        if y < crown_end {
                            let dy_c = (i64::from(y) - y_top_i64).max(0);
                            if dy_c <= 1 {
                                c = blend(
                                    c,
                                    style.crown_col,
                                    if style.crown_bright { 215 } else { 150 },
                                );
                            } else if style.crown_bright && dy_c < 5 {
                                c = blend(c, style.crown_col, 88);
                            } else if style.lit_parapet && dy_c == 2 {
                                c = shade_mul(c, 165); // Crisp parapet drip shadow
                            }
                        }
                        p[k] = if fog == 0 { c } else { blend(c, haze, fog) };
                        z[k] = inv;
                    }
                    k += FB_W as usize;
                    v_q12 += v_step_q12;
                    sky_q8 -= sky_step_q8;
                }
            }

            // -----------------------------------------------------------------
            // LOOP B: HIGH-RES STREET-LEVEL LUXURY PODIUM & STOREFRONTS
            // -----------------------------------------------------------------
            if pod_start < y_end {
                let wy_pod_q12 =
                    (cy64 << 12) - ((i64::from(pod_start) - v.h) * (d_col << 12)) / v.f;
                let mut sv_q12 = (wy_pod_q12 * 128) / store_h64;
                let sv_step_q12 = ((d_col << 19) / (v.f * store_h64)).max(1);

                // Warm streetlamp & headlight bounce on close ground-floor facades.
                let bounce = if d_col < 5_000 {
                    16
                } else if d_col < 9_000 {
                    8
                } else {
                    0
                };
                let st_mul = (col_mul + bounce).min(296);
                let st_off = u_tex << 7;

                for _ in pod_start..y_end {
                    if inv > z[k] {
                        let sv = (sv_q12 >> 12).clamp(0, 127) as usize;
                        let raw = store[st_off + sv];
                        let c = apply_face_tint(
                            raw,
                            st_mul,
                            tr + (bounce >> 2),
                            tg + (bounce >> 3),
                            tb,
                        );
                        p[k] = if fog == 0 { c } else { blend(c, haze, fog) };
                        z[k] = inv;
                    }
                    k += FB_W as usize;
                    sv_q12 -= sv_step_q12;
                }
            }
        }
    }

    /// Watertight perspective-exact horizontal roof / terrace rasterizer (`world_y = wy`, `cy > wy`).
    /// Along each scanline `y`, camera depth `d` is strictly constant -> fast & zero affine warp!
    #[allow(clippy::too_many_arguments)]
    fn draw_roof_cap(
        v: &View,
        p: &mut [u32],
        z: &mut [i32],
        bx0: i32,
        bx1: i32,
        bz0: i32,
        bz1: i32,
        wy: i32,
        style: &BoxStyle,
    ) {
        let dy_cam = i64::from(v.cy) - i64::from(wy);
        if dy_cam <= 0 {
            return;
        }

        // Transform 4 roof corners into camera `(right, depth)` space.
        let corners = [
            to_cam(v, bx0, bz0),
            to_cam(v, bx1, bz0),
            to_cam(v, bx1, bz1),
            to_cam(v, bx0, bz1),
        ];

        // Sutherland-Hodgman clip against `d >= NEAR_D` (stack-only, max 5 verts).
        let mut poly = [(0i64, 0i64); 6];
        let mut n = 0usize;
        for idx in 0..4 {
            let (ra, da) = corners[idx];
            let (rb, db) = corners[(idx + 1) & 3];
            let in_a = da >= NEAR_D;
            let in_b = db >= NEAR_D;
            if in_a {
                poly[n] = (ra, da);
                n += 1;
            }
            if in_a != in_b {
                let den = db - da;
                if den != 0 {
                    let t_num = NEAR_D - da;
                    let rc = ra + ((rb - ra) * t_num) / den;
                    poly[n] = (rc, NEAR_D);
                    n += 1;
                }
            }
        }
        if n < 3 {
            return;
        }

        // Project clipped polygon to screen space.
        let mut sx = [0i64; 6];
        let mut sy = [0i64; 6];
        let mut y_min = i64::from(FB_H);
        let mut y_max = 0i64;
        for k in 0..n {
            let (r, d) = poly[k];
            sx[k] = i64::from(HALF_W) + (r * v.f) / d;
            sy[k] = v.h + (dy_cam * v.f) / d;
            if sy[k] < y_min {
                y_min = sy[k];
            }
            if sy[k] > y_max {
                y_max = sy[k];
            }
        }

        let row_lo = y_min.max(v.h + 1).max(0).min(i64::from(FB_H)) as i32;
        let row_hi = (y_max + 1).max(0).min(i64::from(FB_H)) as i32;
        if row_lo >= row_hi {
            return;
        }

        let dy_f = dy_cam * v.f;
        let roof_base = style.roof_col;
        let parapet_col = blend(add(roof_base, 46, 38, 32), style.crown_col, 96);
        let skylight_col = blend(0x1f2b3a, style.crown_col, 64);

        for y in row_lo..row_hi {
            let dy_scr = i64::from(y) - v.h;
            if dy_scr <= 0 {
                continue;
            }
            let d_row = dy_f / dy_scr;
            if d_row < NEAR_D || d_row > MAX_DIST_LANDMARK + 4_500 {
                continue;
            }
            let inv_i64 = (1i64 << 26) / d_row;
            if inv_i64 <= 0 {
                continue;
            }
            let inv = inv_i64.min(i64::from(i32::MAX)) as i32;

            // Find horizontal span `[xl..xr]` across polygon edges for scanline `y`.
            let y64 = i64::from(y);
            let mut xl = i64::from(FB_W);
            let mut xr = -1i64;
            for e in 0..n {
                let ne = if e + 1 == n { 0 } else { e + 1 };
                let (ya, yb) = (sy[e], sy[ne]);
                if (ya <= y64 && yb > y64) || (yb <= y64 && ya > y64) {
                    let xh = sx[e] + ((sx[ne] - sx[e]) * (y64 - ya)) / (yb - ya);
                    if xh < xl {
                        xl = xh;
                    }
                    if xh > xr {
                        xr = xh;
                    }
                }
            }
            let x_start = xl.max(0).min(i64::from(FB_W)) as i32;
            let x_end = (xr + 1).max(0).min(i64::from(FB_W)) as i32;
            if x_start >= x_end {
                continue;
            }

            // Reconstruct exact world `(wx, wz)` along scanline `y` (linear in `x`!).
            let r_start = (i64::from(x_start - HALF_W) * d_row) / v.f;
            let dx_start = (v.cos_y * r_start + v.sin_y * d_row) >> 14;
            let dz_start = (-v.sin_y * r_start + v.cos_y * d_row) >> 14;
            let mut wx_q8 = (i64::from(v.cx) + dx_start) << 8;
            let mut wz_q8 = (i64::from(v.cz) + dz_start) << 8;
            let dwx_q8 = (v.cos_y * d_row) / (v.f << 6);
            let dwz_q8 = (-v.sin_y * d_row) / (v.f << 6);

            let (haze, fog) = column_haze(v, (x_start + x_end) >> 1, d_row);
            let mut k = (y * FB_W + x_start) as usize;

            for _ in x_start..x_end {
                if inv > z[k] {
                    let wx = (wx_q8 >> 8) as i32;
                    let wz = (wz_q8 >> 8) as i32;
                    let edge_x = (wx - bx0).min(bx1 - wx);
                    let edge_z = (wz - bz0).min(bz1 - wz);
                    let edge = edge_x.min(edge_z);

                    let c = if edge < 110 {
                        parapet_col
                    } else if edge < 165 {
                        shade_mul(roof_base, 155) // Inner parapet cast shadow
                    } else {
                        // Subtle architectural roof panel seams + recessed dusk skylight bays
                        let rx = (wx - bx0).max(0);
                        let rz = (wz - bz0).max(0);
                        let gx = rx / 350;
                        let gz = rz / 350;
                        let fx = rx.rem_euclid(350);
                        let fz = rz.rem_euclid(350);
                        if fx < 18 || fz < 18 {
                            shade_mul(roof_base, 212)
                        } else if ((gx + gz) & 3) == 1 && fx > 70 && fx < 280 && fz > 70 && fz < 280
                        {
                            skylight_col
                        } else {
                            let tone = 240 + ((hash(gx, gz) & 31) - 16);
                            shade_mul(roof_base, tone)
                        }
                    };
                    p[k] = if fog == 0 { c } else { blend(c, haze, fog) };
                    z[k] = inv;
                }
                k += 1;
                wx_q8 += dwx_q8;
                wz_q8 += dwz_q8;
            }
        }
    }
}
