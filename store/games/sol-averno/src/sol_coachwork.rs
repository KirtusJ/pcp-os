// Original coupe panels and wheel assemblies. Lengths in centimetres.

/// Lofts a sequence of closed rings with per-ring-vertex crease control (`crease_mask` bit `i`
/// splits normals across vertex `i` for crisp automotive character lines and panel breaks).
fn add_loft_creased<const M: usize>(
    b: &mut Builder,
    rings: &[[[i32; 3]; M]],
    crease_mask: u32,
    cap_rear: bool,
    cap_front: bool,
) {
    if rings.len() < 2 {
        return;
    }
    if crease_mask == 0 {
        b.add_loft(rings, cap_rear, cap_front);
        return;
    }
    // Split ring into smooth strips bounded by creased vertices (exact shared XYZ, distinct normals).
    // One wrap sample beyond the 32-bit crease mask.
    assert!(M <= 32);
    let mut starts = [0usize; M];
    let mut n_strips = 0usize;
    for i in 0..M {
        if ((crease_mask >> i) & 1) != 0 {
            starts[n_strips] = i;
            n_strips += 1;
        }
    }
    for s in 0..n_strips {
        let a = starts[s];
        let z = starts[(s + 1) % n_strips];
        let len = if z > a { z - a + 1 } else { M - a + z + 1 };
        let mut prev = [0u16; 33];
        for k in 0..len {
            prev[k] = b.push_vert(rings[0][(a + k) % M]);
        }
        for r in 1..rings.len() {
            let mut cur = [0u16; 33];
            for k in 0..len {
                cur[k] = b.push_vert(rings[r][(a + k) % M]);
            }
            for k in 0..len - 1 {
                b.push_tri(prev[k], cur[k], cur[k + 1]);
                b.push_tri(prev[k], cur[k + 1], prev[k + 1]);
            }
            prev = cur;
        }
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
        let center = b.push_vert([cx / M as i32, cy / M as i32, cz / M as i32]);
        let mut cap = [0u16; M];
        for i in 0..M {
            cap[i] = b.push_vert(rings[0][i]);
        }
        for i in 0..M {
            let j = (i + 1) % M;
            b.push_tri(center, cap[i], cap[j]);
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
        let center = b.push_vert([cx / M as i32, cy / M as i32, cz / M as i32]);
        let mut cap = [0u16; M];
        for i in 0..M {
            cap[i] = b.push_vert(last[i]);
        }
        for i in 0..M {
            let j = (i + 1) % M;
            b.push_tri(center, cap[j], cap[i]);
        }
    }
}

/// Lofts a closed periodic torus (last ring connects back to ring 0, zero caps needed).
fn add_torus_loft<const M: usize>(b: &mut Builder, rings: &[[[i32; 3]; M]]) {
    let nr = rings.len();
    if nr < 3 {
        return;
    }
    let mut first = [0u16; M];
    for i in 0..M {
        first[i] = b.push_vert(rings[0][i]);
    }
    let mut prev = first;
    for r in 1..nr {
        let mut cur = [0u16; M];
        for i in 0..M {
            cur[i] = b.push_vert(rings[r][i]);
        }
        for i in 0..M {
            let j = (i + 1) % M;
            b.push_tri(prev[i], cur[i], cur[j]);
            b.push_tri(prev[i], cur[j], prev[j]);
        }
        prev = cur;
    }
    for i in 0..M {
        let j = (i + 1) % M;
        b.push_tri(prev[i], first[i], first[j]);
        b.push_tri(prev[i], first[j], prev[j]);
    }
}

/// 16-point symmetric sculpted GT/supercar cross-section ring (CW viewed from -Z toward +Z):
/// 0: center spine, 1: inner hood/deck, 2: fender crown, 3: outer shoulder crest,
/// 4: upper flank crease, 5: mid-flank barrel, 6: lower flank tuck, 7: rocker/underbody edge,
/// 8: underbody center keel, 9..15: exact left mirror.
#[allow(clippy::too_many_arguments)]
fn gt_ring16(
    z: i32,
    y_ctr: i32,
    x_in: i32,
    y_in: i32,
    x_cr: i32,
    y_cr: i32,
    x_sh: i32,
    y_sh: i32,
    x_up: i32,
    y_up: i32,
    x_mid: i32,
    y_mid: i32,
    x_low: i32,
    y_low: i32,
    x_bot: i32,
    y_bot: i32,
) -> [[i32; 3]; 16] {
    [
        [0, y_ctr, z],
        [x_in, y_in, z],
        [x_cr, y_cr, z],
        [x_sh, y_sh, z],
        [x_up, y_up, z],
        [x_mid, y_mid, z],
        [x_low, y_low, z],
        [x_bot, y_bot, z],
        [0, y_bot, z],
        [-x_bot, y_bot, z],
        [-x_low, y_low, z],
        [-x_mid, y_mid, z],
        [-x_up, y_up, z],
        [-x_sh, y_sh, z],
        [-x_cr, y_cr, z],
        [-x_in, y_in, z],
    ]
}

/// 12-point distinct rounded greenhouse glass ring (zero duplicate vertices, CW from -Z to +Z).
#[allow(clippy::too_many_arguments)]
fn gt_canopy12(
    z: i32,
    y_top: i32,
    x_r1: i32,
    y_r1: i32,
    x_r2: i32,
    y_r2: i32,
    x_sh: i32,
    y_sh: i32,
    x_belt: i32,
    y_belt: i32,
    y_base: i32,
) -> [[i32; 3]; 12] {
    [
        [0, y_top, z],
        [x_r1, y_r1, z],
        [x_r2, y_r2, z],
        [x_sh, y_sh, z],
        [x_belt, y_belt, z],
        [x_belt - 6, y_base, z],
        [0, y_base, z],
        [-(x_belt - 6), y_base, z],
        [-x_belt, y_belt, z],
        [-x_sh, y_sh, z],
        [-x_r2, y_r2, z],
        [-x_r1, y_r1, z],
    ]
}

/// Sculpted 6-point rounded pillar/buttress section centered on the outer shoulder face.
fn pillar_ring6(side: i32, x_in: i32, x_out: i32, y_top: i32, y_bot: i32, z: i32) -> [[i32; 3]; 6] {
    let x_mid = (x_in + x_out) / 2;
    let y_mid = (y_top + y_bot) / 2;
    if side > 0 {
        [
            [x_in, y_top, z],
            [x_mid, y_top + 1, z],
            [x_out, y_mid + 1, z],
            [x_out - 1, y_bot, z],
            [x_mid, y_bot - 1, z],
            [x_in, y_mid, z],
        ]
    } else {
        [
            [-x_out, y_mid + 1, z],
            [-x_mid, y_top + 1, z],
            [-x_in, y_top, z],
            [-x_in, y_mid, z],
            [-x_mid, y_bot - 1, z],
            [-(x_out - 1), y_bot, z],
        ]
    }
}

/// Sculpted true circular painted fender-arch flare seamlessly crowning each wheel opening.
/// Follows a circular arc around `(cy, cz)` from rear-lower (`a_start`) over top to front-lower (`a_end`).
fn add_painted_fender_arch(
    b: &mut Builder,
    side: i32,
    x_in: i32,
    x_lip: i32,
    x_crown: i32,
    cy: i32,
    cz: i32,
    r_in: i32,
    r_out: i32,
    a_start: i32,
    a_end: i32,
) {
    const N: usize = 11;
    let mut rings = [[[0i32; 3]; 6]; N];
    for i in 0..N {
        let a = a_start + (a_end - a_start) * (i as i32) / ((N - 1) as i32);
        let sa = sin14(a);
        let ca = cos14(a);
        let y_i = cy + ((sa * r_in) >> 14);
        let z_i = cz + ((ca * r_in) >> 14);
        let y_m = cy + ((sa * (r_in + 3)) >> 14);
        let z_m = cz + ((ca * (r_in + 3)) >> 14);
        let y_o = cy + ((sa * r_out) >> 14);
        let z_o = cz + ((ca * r_out) >> 14);
        // Slightly fuller width near top of arch, tapering smoothly at lower ends into sill/bumper
        let top_w = (sa.max(0) * 3) >> 14;
        let xl = x_lip + top_w;
        let xc = x_crown + top_w;
        if side > 0 {
            rings[i] = [
                [x_in, y_o, z_o],
                [xc, y_o, z_o],
                [xl, y_m, z_m],
                [xl - 2, y_i, z_i],
                [x_in + 4, y_i, z_i],
                [x_in, y_m, z_m],
            ];
        } else {
            rings[i] = [
                [-xc, y_o, z_o],
                [-x_in, y_o, z_o],
                [-x_in, y_m, z_m],
                [-(x_in + 4), y_i, z_i],
                [-(xl - 2), y_i, z_i],
                [-xl, y_m, z_m],
            ];
        }
    }
    add_loft_creased(b, &rings, (1 << 3) | (1 << 4), true, true);
}

/// Recessed dark carbon inner wheel-arch liner + wheelhouse drum seated inside the painted fender.
fn add_carbon_arch_liner(
    b: &mut Builder,
    side: i32,
    x_in: i32,
    x_out: i32,
    cy: i32,
    cz: i32,
    r_in: i32,
    r_out: i32,
) {
    const N: usize = 10;
    let mut rings = [[[0i32; 3]; 4]; N];
    let (xl, xr) = if side > 0 {
        (x_in, x_out)
    } else {
        (-x_out, -x_in)
    };
    for i in 0..N {
        let a = 504 - (i as i32) * 496 / ((N - 1) as i32);
        let sa = sin14(a);
        let ca = cos14(a);
        let y_o = cy + ((sa * r_out) >> 14);
        let z_o = cz + ((ca * r_out) >> 14);
        let y_i = cy + ((sa * r_in) >> 14);
        let z_i = cz + ((ca * r_in) >> 14);
        rings[i] = [
            [xl, y_o, z_o],
            [xr, y_o, z_o],
            [xr, y_i, z_i],
            [xl, y_i, z_i],
        ];
    }
    b.add_loft(&rings, true, true);
}

/// Smooth 8-point cambered motorsport GT airfoil section at lateral station `x` (lofted along +X).
fn gt_airfoil8(
    x: i32,
    y_mid: i32,
    z_lead: i32,
    z_trail: i32,
    thick: i32,
    camber: i32,
) -> [[i32; 3]; 8] {
    let chord = z_lead - z_trail;
    let z1 = z_lead - chord * 2 / 10;
    let z2 = z_lead - chord * 5 / 10;
    let z3 = z_lead - chord * 8 / 10;
    [
        [x, y_mid, z_lead],
        [x, y_mid + thick + camber / 2, z1],
        [x, y_mid + thick + camber, z2],
        [x, y_mid + thick / 2 + camber / 2, z3],
        [x, y_mid + 1, z_trail],
        [x, y_mid - thick / 3, z3],
        [x, y_mid - thick * 2 / 3, z2],
        [x, y_mid - thick * 2 / 3, z1],
    ]
}

/// Hollow-bore chamfered circular exhaust tip (watertight closed shell along Z, outward-wound).
fn add_exhaust_tip(b: &mut Builder, cx: i32, cy: i32, z_back: i32, z_tip: i32, r_out: i32) {
    const SEG: usize = 10;
    let r_mid = r_out - 1;
    let r_in = (r_out - 2).max(2);
    // Profile advances from deep inner bore -> inner front lip -> chamfered bright rim -> outer barrel
    let prof = [
        (z_back + 4, r_in),
        (z_tip + 1, r_in),
        (z_tip, r_mid),
        (z_tip + 1, r_out),
        (z_back, r_out),
    ];
    let mut rings = [[[0i32; 3]; SEG]; 5];
    for (ri, &(pz, rad)) in prof.iter().enumerate() {
        for s in 0..SEG {
            let a = (s as i32) * 1024 / (SEG as i32);
            let x = cx + ((sin14(a) * rad + 8192) >> 14);
            let y = cy + ((cos14(a) * rad + 8192) >> 14);
            rings[ri][s] = [x, y, pz];
        }
    }
    b.add_loft(&rings, true, true);
}

fn lamp_slice(side: i32, x: i32, y: i32, z: i32, half: i32, depth: i32) -> [[i32; 3]; 4] {
    let c = side * x;
    [
        [c - half, y, z],
        [c + half, y, z],
        [c + half, y - depth, z],
        [c - half, y - depth, z],
    ]
}
fn cook_hero_coachwork(meshes: &mut [MeshSpan; MESH_COUNT]) {
    {
        let mut b = Builder::begin();

        // The central tub narrows behind the arches to clear the wheels.
        let upper_hull = [
            gt_ring16(
                -222, 77, 46, 78, 80, 77, 98, 72, 102, 62, 100, 48, 92, 39, 74, 37,
            ),
            gt_ring16(
                -214, 77, 48, 78, 86, 79, 104, 74, 107, 63, 105, 48, 95, 37, 74, 35,
            ),
            gt_ring16(
                -196, 78, 52, 79, 92, 82, 111, 76, 113, 63, 108, 46, 94, 32, 74, 24,
            ),
            gt_ring16(
                -178, 79, 54, 80, 96, 84, 115, 78, 114, 64, 72, 56, 68, 34, 66, 17,
            ),
            gt_ring16(
                -154, 79, 54, 80, 98, 85, 116, 80, 113, 75, 71, 64, 68, 36, 66, 17,
            ),
            gt_ring16(
                -132, 79, 54, 80, 98, 85, 116, 81, 113, 77, 71, 66, 68, 36, 66, 17,
            ),
            gt_ring16(
                -108, 77, 54, 78, 96, 83, 114, 79, 110, 72, 71, 62, 68, 35, 66, 17,
            ),
            gt_ring16(
                -88, 75, 54, 76, 90, 78, 105, 71, 104, 59, 102, 43, 96, 25, 86, 16,
            ),
            gt_ring16(
                -46, 73, 54, 74, 85, 74, 102, 67, 104, 55, 105, 41, 98, 24, 88, 16,
            ),
            gt_ring16(
                6, 72, 54, 73, 85, 73, 102, 66, 105, 54, 106, 41, 98, 24, 88, 16,
            ),
            gt_ring16(
                54, 71, 52, 72, 86, 73, 103, 66, 106, 54, 106, 41, 98, 24, 88, 16,
            ),
            gt_ring16(
                88, 70, 50, 71, 88, 75, 107, 69, 107, 56, 102, 42, 92, 26, 80, 16,
            ),
            gt_ring16(
                108, 69, 46, 70, 92, 79, 112, 76, 109, 71, 57, 60, 56, 36, 55, 17,
            ),
            gt_ring16(
                134, 67, 44, 69, 94, 80, 113, 77, 110, 73, 57, 63, 56, 36, 55, 17,
            ),
            gt_ring16(
                158, 63, 42, 65, 91, 75, 110, 71, 107, 64, 58, 56, 56, 34, 55, 17,
            ),
            gt_ring16(
                178, 58, 40, 59, 86, 65, 104, 59, 102, 48, 97, 36, 90, 24, 80, 17,
            ),
            gt_ring16(
                198, 50, 36, 51, 76, 54, 94, 49, 94, 40, 91, 30, 84, 21, 74, 17,
            ),
            gt_ring16(
                215, 42, 30, 42, 62, 44, 78, 40, 79, 33, 78, 26, 72, 20, 62, 17,
            ),
            gt_ring16(
                224, 36, 22, 36, 44, 37, 56, 34, 58, 29, 57, 24, 52, 20, 44, 18,
            ),
            gt_ring16(
                228, 32, 14, 32, 28, 32, 36, 30, 38, 27, 37, 23, 33, 20, 28, 18,
            ),
        ];
        add_loft_creased(&mut b, &upper_hull, (1 << 6) | (1 << 10), true, true);

        for side in [-1i32, 1i32] {
            add_painted_fender_arch(&mut b, side, 94, 113, 107, 37, 134, 40, 48, 488, 24);
            add_painted_fender_arch(&mut b, side, 96, 115, 109, 37, -132, 40, 49, 492, 22);
        }

        for side in [-1i32, 1i32] {
            let pillar = [
                pillar_ring6(side, 76, 94, 80, 74, -206),
                pillar_ring6(side, 66, 88, 86, 78, -172),
                pillar_ring6(side, 56, 78, 97, 87, -126),
                pillar_ring6(side, 48, 66, 111, 100, -76),
                pillar_ring6(side, 44, 54, 121, 114, -36),
                pillar_ring6(side, 44, 53, 122, 116, 4),
                pillar_ring6(side, 46, 54, 113, 107, 42),
                pillar_ring6(side, 56, 63, 94, 88, 78),
                pillar_ring6(side, 66, 73, 74, 68, 106),
            ];
            b.add_loft(&pillar, true, true);

            let mirror = [
                tube_ring6(side * 107, 81, 36, 3, 2),
                tube_ring6(side * 106, 82, 44, 6, 3),
                tube_ring6(side * 104, 82, 52, 5, 3),
                tube_ring6(side * 101, 81, 57, 2, 2),
            ];
            b.add_loft(&mirror, true, true);
        }

        let roof = [
            [
                [-47, 117, -64],
                [-20, 120, -64],
                [0, 119, -64],
                [20, 120, -64],
                [47, 117, -64],
                [44, 113, -64],
                [0, 115, -64],
                [-44, 113, -64],
            ],
            [
                [-46, 122, -30],
                [-20, 125, -30],
                [0, 124, -30],
                [20, 125, -30],
                [46, 122, -30],
                [43, 118, -30],
                [0, 119, -30],
                [-43, 118, -30],
            ],
            [
                [-46, 122, 6],
                [-20, 124, 6],
                [0, 123, 6],
                [20, 124, 6],
                [46, 122, 6],
                [43, 118, 6],
                [0, 119, 6],
                [-43, 118, 6],
            ],
            [
                [-46, 114, 40],
                [-18, 116, 40],
                [0, 116, 40],
                [18, 116, 40],
                [46, 114, 40],
                [43, 110, 40],
                [0, 112, 40],
                [-43, 110, 40],
            ],
        ];
        b.add_loft(&roof, true, true);

        meshes[MESH_HERO_BODY] = b.finish(true);
    }

    {
        let mut b = Builder::begin();
        let rings = [
            gt_canopy12(-190, 81, 20, 80, 40, 79, 58, 77, 68, 75, 70),
            gt_canopy12(-162, 87, 23, 86, 43, 85, 60, 82, 71, 78, 71),
            gt_canopy12(-130, 96, 25, 95, 45, 93, 62, 89, 74, 81, 71),
            gt_canopy12(-96, 107, 26, 106, 46, 104, 64, 98, 77, 84, 71),
            gt_canopy12(-64, 117, 26, 116, 45, 114, 64, 105, 79, 86, 70),
            gt_canopy12(-30, 122, 26, 121, 44, 119, 64, 109, 81, 86, 69),
            gt_canopy12(6, 121, 26, 120, 44, 118, 64, 108, 81, 85, 69),
            gt_canopy12(38, 114, 24, 113, 43, 111, 63, 102, 79, 83, 68),
            gt_canopy12(66, 101, 22, 100, 40, 99, 60, 93, 75, 79, 67),
            gt_canopy12(90, 87, 20, 86, 37, 85, 56, 82, 70, 75, 66),
            gt_canopy12(108, 75, 16, 74, 32, 73, 49, 71, 63, 69, 63),
            gt_canopy12(118, 68, 12, 68, 24, 67, 38, 66, 52, 65, 61),
        ];
        b.add_loft(&rings, true, true);
        meshes[MESH_HERO_GLASS] = b.finish(true);
    }

    {
        let mut b = Builder::begin();

        for side in [-1i32, 1i32] {
            add_carbon_arch_liner(&mut b, side, 60, 110, 37, 134, 38, 40);
            add_carbon_arch_liner(&mut b, side, 72, 112, 37, -132, 38, 40);
        }

        let splitter = [
            [[-90, 18, 174], [90, 18, 174], [88, 14, 174], [-88, 14, 174]],
            [[-76, 18, 212], [76, 18, 212], [74, 14, 212], [-74, 14, 212]],
            [[-46, 18, 230], [46, 18, 230], [44, 14, 230], [-44, 14, 230]],
        ];
        b.add_loft(&splitter, true, true);

        b.add_prism(
            [[-58, 30, 210], [58, 30, 210], [54, 19, 210], [-54, 19, 210]],
            [[-36, 26, 229], [36, 26, 229], [34, 19, 229], [-34, 19, 229]],
        );

        for side in [-1i32, 1i32] {
            // Sink the dark housing into the fender along the same stations as the light guide.
            let bezel = [
                lamp_slice(side, 79, 69, 173, 5, 7),
                lamp_slice(side, 73, 63, 188, 9, 9),
                lamp_slice(side, 65, 55, 202, 11, 8),
                lamp_slice(side, 56, 48, 214, 10, 8),
                lamp_slice(side, 51, 44, 219, 7, 6),
            ];
            b.add_loft(&bezel, true, true);

            let (ax0, ax1) = if side > 0 { (58, 84) } else { (-84, -58) };
            b.add_prism(
                [
                    [ax0, 32, 196],
                    [ax1, 32, 192],
                    [ax1, 20, 192],
                    [ax0, 20, 196],
                ],
                [
                    [ax0, 29, 217],
                    [ax1, 28, 210],
                    [ax1, 19, 210],
                    [ax0, 19, 217],
                ],
            );

            b.add_prism(
                [
                    [side * 96 - 5, 18, -88],
                    [side * 96 + 5, 18, -88],
                    [side * 96 + 6, 14, -88],
                    [side * 96 - 5, 14, -88],
                ],
                [
                    [side * 96 - 5, 18, 88],
                    [side * 96 + 5, 18, 88],
                    [side * 96 + 6, 14, 88],
                    [side * 96 - 5, 14, 88],
                ],
            );

            let (sx0, sx1) = if side > 0 { (99, 105) } else { (-105, -99) };
            b.add_prism(
                [
                    [sx0, 62, -90],
                    [sx1, 61, -90],
                    [sx1, 32, -90],
                    [sx0, 32, -90],
                ],
                [
                    [sx0, 58, -72],
                    [sx1, 57, -72],
                    [sx1, 34, -72],
                    [sx0, 34, -72],
                ],
            );

            b.add_box(side * 98, 77, 46, 5, 2, 3);

            b.add_prism(
                [
                    [side * 65 - 1, 108, -42],
                    [side * 65 + 1, 108, -42],
                    [side * 79 + 1, 84, -38],
                    [side * 79 - 1, 84, -38],
                ],
                [
                    [side * 65 - 1, 108, -36],
                    [side * 65 + 1, 108, -36],
                    [side * 79 + 1, 84, -32],
                    [side * 79 - 1, 84, -32],
                ],
            );

            let (cx0, cx1) = if side > 0 { (101, 105) } else { (-105, -101) };
            b.add_prism(
                [
                    [cx0, 50, -121],
                    [cx1, 50, -121],
                    [cx1, 36, -117],
                    [cx0, 36, -117],
                ],
                [
                    [cx0, 50, -115],
                    [cx1, 50, -115],
                    [cx1, 36, -111],
                    [cx0, 36, -111],
                ],
            );
        }

        // Use one shell across the fascia to avoid a doubled center wall.
        let rear = [
            [-94, 69, -223],
            [0, 70, -225],
            [94, 69, -223],
            [92, 48, -223],
            [0, 48, -225],
            [-92, 48, -223],
        ];
        let inset = rear.map(|[x, y, _]| [x, y, -218]);
        add_loft_creased(&mut b, &[rear, inset], 0b101101, true, true);
        b.add_box(0, 44, -224, 24, 5, 2);

        b.add_prism(
            [
                [-76, 39, -225],
                [76, 39, -225],
                [74, 34, -224],
                [-74, 34, -224],
            ],
            [
                [-78, 37, -206],
                [78, 37, -206],
                [76, 33, -206],
                [-76, 33, -206],
            ],
        );
        b.add_prism(
            [
                [-73, 34, -222],
                [73, 34, -222],
                [70, 18, -218],
                [-70, 18, -218],
            ],
            [
                [-74, 30, -190],
                [74, 30, -190],
                [72, 16, -190],
                [-72, 16, -190],
            ],
        );
        for fx in [-72i32, -36, -14, 14, 36, 72] {
            let h_top = if fx.abs() == 72 { 38 } else { 35 };
            let z_rear = if fx.abs() <= 36 { -227 } else { -225 };
            b.add_prism(
                [
                    [fx - 2, h_top, z_rear],
                    [fx + 2, h_top, z_rear],
                    [fx + 2, 17, z_rear + 3],
                    [fx - 2, 17, z_rear + 3],
                ],
                [
                    [fx - 2, 30, -194],
                    [fx + 2, 30, -194],
                    [fx + 2, 16, -194],
                    [fx - 2, 16, -194],
                ],
            );
        }

        for (i, lz) in [-174i32, -154, -134, -114].iter().enumerate() {
            let y_l = [86, 91, 96, 102][i];
            let hw = 30 + (i as i32) * 3;
            b.add_box(0, y_l, *lz, hw, 1, 4);
        }

        meshes[MESH_HERO_TRIM] = b.finish(true);
    }

    {
        let mut b = Builder::begin();

        let wing_sections = [
            gt_airfoil8(-92, 91, -196, -218, 2, 1),
            gt_airfoil8(-68, 94, -194, -220, 2, 2),
            gt_airfoil8(-32, 96, -193, -221, 3, 2),
            gt_airfoil8(0, 97, -192, -222, 3, 2),
            gt_airfoil8(32, 96, -193, -221, 3, 2),
            gt_airfoil8(68, 94, -194, -220, 2, 2),
            gt_airfoil8(92, 91, -196, -218, 2, 1),
        ];
        b.add_loft(&wing_sections, true, true);

        for sign in [-1i32, 1i32] {
            let px = sign * 26;
            b.add_prism(
                [
                    [px - 2, 97, -195],
                    [px + 2, 97, -195],
                    [px + 2, 77, -188],
                    [px - 2, 77, -188],
                ],
                [
                    [px - 2, 97, -187],
                    [px + 2, 97, -187],
                    [px + 2, 77, -176],
                    [px - 2, 77, -176],
                ],
            );
            b.add_prism(
                [
                    [px - 2, 100, -206],
                    [px + 2, 100, -206],
                    [px + 2, 96, -204],
                    [px - 2, 96, -204],
                ],
                [
                    [px - 2, 101, -189],
                    [px + 2, 101, -189],
                    [px + 2, 96, -187],
                    [px - 2, 96, -187],
                ],
            );
            let ex_top = sign * 91;
            let ex_bot = sign * 94;
            b.add_prism(
                [
                    [ex_top - 1, 97, -221],
                    [ex_top + 1, 97, -221],
                    [ex_bot + 1, 87, -219],
                    [ex_bot - 1, 87, -219],
                ],
                [
                    [ex_top - 1, 95, -194],
                    [ex_top + 1, 95, -194],
                    [ex_bot + 1, 89, -196],
                    [ex_bot - 1, 89, -196],
                ],
            );
        }

        meshes[MESH_HERO_WING] = b.finish(true);
    }

    {
        let mut b = Builder::begin();
        for sign in [-1i32, 1i32] {
            // Mirror each light across X while keeping the same winding.
            let blade = [
                lamp_slice(sign, 81, 70, 175, 1, 3),
                lamp_slice(sign, 78, 65, 188, 2, 3),
                lamp_slice(sign, 72, 57, 202, 2, 3),
                lamp_slice(sign, 61, 50, 214, 2, 3),
                lamp_slice(sign, 54, 46, 219, 2, 4),
            ];
            b.add_loft(&blade, true, true);
            let accent = [
                lamp_slice(sign, 59, 54, 207, 2, 4),
                lamp_slice(sign, 52, 50, 214, 3, 4),
                lamp_slice(sign, 48, 45, 219, 2, 4),
            ];
            b.add_loft(&accent, true, true);
        }
        meshes[MESH_HERO_HEADLIGHTS] = b.finish(true);
    }

    {
        let mut b = Builder::begin();

        let mut bridge = [[[0i32; 3]; 4]; 7];
        let pts = [
            (-95, 63, -221),
            (-80, 64, -225),
            (-44, 65, -227),
            (0, 65, -227),
            (44, 65, -227),
            (80, 64, -225),
            (95, 63, -221),
        ];
        for (i, &(x, y, z)) in pts.iter().enumerate() {
            bridge[i] = [
                [x, y + 1, z + 3],
                [x, y + 1, z],
                [x, y - 1, z],
                [x, y - 1, z + 3],
            ];
        }
        b.add_loft(&bridge, true, true);

        for sign in [-1i32, 1i32] {
            let (xl, xr) = if sign > 0 { (54, 92) } else { (-92, -54) };
            let (zl, zr) = if sign > 0 { (-227, -222) } else { (-222, -227) };
            b.add_prism(
                [[xl, 58, zl], [xr, 57, zr], [xr, 54, zr], [xl, 55, zl]],
                [
                    [xl, 58, zl + 3],
                    [xr, 57, zr + 3],
                    [xr, 54, zr + 3],
                    [xl, 55, zl + 3],
                ],
            );
            let (cx0, cx1) = if sign > 0 { (91, 96) } else { (-96, -91) };
            b.add_prism(
                [
                    [cx0, 64, -222],
                    [cx1, 63, -220],
                    [cx1, 54, -220],
                    [cx0, 55, -222],
                ],
                [
                    [cx0, 64, -217],
                    [cx1, 63, -215],
                    [cx1, 54, -215],
                    [cx0, 55, -217],
                ],
            );
        }

        b.add_box(0, 115, -67, 14, 1, 2);

        meshes[MESH_HERO_TAILLIGHTS] = b.finish(true);
    }

    {
        let mut b = Builder::begin();
        for cx in [-61i32, -48, 48, 61] {
            add_exhaust_tip(&mut b, cx, 26, -214, -227, 5);
        }
        meshes[MESH_HERO_EXHAUST] = b.finish(true);
    }

    {
        let mut b = Builder::begin();
        for cx in [-55i32, 55] {
            let rear = [
                [cx - 3, 28, -305],
                [cx + 3, 28, -305],
                [cx + 3, 24, -305],
                [cx - 3, 24, -305],
            ];
            let front = [
                [cx - 10, 31, -227],
                [cx + 10, 31, -227],
                [cx + 10, 21, -227],
                [cx - 10, 21, -227],
            ];
            b.add_prism(rear, front);
        }
        meshes[MESH_EXHAUST_PLUME] = b.finish(true);
    }

    {
        let mut bt = Builder::begin();
        const SEG: usize = 24;
        let profile = [
            (-13, 37),
            (13, 37),
            (16, 35),
            (17, 31),
            (16, 27),
            (12, 25),
            (-12, 25),
            (-16, 27),
            (-17, 31),
            (-16, 35),
        ];
        let mut rings = [[[0i32; 3]; SEG]; 10];
        for (ri, &(px, rad)) in profile.iter().enumerate() {
            for s in 0..SEG {
                let a = (s as i32) * 1024 / (SEG as i32);
                let y = (sin14(a) * rad + 8192) >> 14;
                let z = (cos14(a) * rad + 8192) >> 14;
                rings[ri][s] = [px, y, z];
            }
        }
        add_torus_loft(&mut bt, &rings);

        let mut backing = [[[0i32; 3]; 12]; 2];
        for (ri, &px) in [-5i32, 5].iter().enumerate() {
            for s in 0..12 {
                let a = (s as i32) * 1024 / 12;
                backing[ri][s] = [
                    px,
                    (sin14(a) * 25 + 8192) >> 14,
                    (cos14(a) * 25 + 8192) >> 14,
                ];
            }
        }
        bt.add_loft(&backing, true, true);
        meshes[MESH_WHEEL_TIRE] = bt.finish(true);
    }

    {
        let mut br = Builder::begin();

        const RSEG: usize = 20;
        for sign in [-1i32, 1i32] {
            let x_o = sign * 16;
            let x_m = sign * 15;
            let x_i = sign * 13;
            // Reflect both the position and winding of each lip.
            let mut lip = [[[0i32; 3]; 4]; RSEG + 1];
            for s in 0..=RSEG {
                let a = (s as i32) * 1024 / (RSEG as i32);
                let sa = sin14(a);
                let ca = cos14(a);
                let y_o = (sa * 27 + 8192) >> 14;
                let z_o = (ca * 27 + 8192) >> 14;
                let y_i = (sa * 24 + 8192) >> 14;
                let z_i = (ca * 24 + 8192) >> 14;
                if sign < 0 {
                    lip[s] = [
                        [x_o, y_o, z_o],
                        [x_m, y_i, z_i],
                        [x_i, y_i, z_i],
                        [x_i, y_o, z_o],
                    ];
                } else {
                    lip[s] = [
                        [x_m, y_i, z_i],
                        [x_o, y_o, z_o],
                        [x_i, y_o, z_o],
                        [x_i, y_i, z_i],
                    ];
                }
            }
            br.add_loft(&lip, false, false);
        }

        let mut rotor = [[[0i32; 3]; 16]; 2];
        for (ri, &px) in [-8i32, 8].iter().enumerate() {
            for s in 0..16 {
                let a = (s as i32) * 1024 / 16;
                rotor[ri][s] = [
                    px,
                    (sin14(a) * 21 + 8192) >> 14,
                    (cos14(a) * 21 + 8192) >> 14,
                ];
            }
        }
        br.add_loft(&rotor, true, true);

        let mut hub = [[[0i32; 3]; 10]; 4];
        for (ri, &(px, rad)) in [(-12, 5), (-10, 9), (10, 9), (12, 5)].iter().enumerate() {
            for s in 0..10 {
                let a = (s as i32) * 1024 / 10;
                hub[ri][s] = [
                    px,
                    (sin14(a) * rad + 8192) >> 14,
                    (cos14(a) * rad + 8192) >> 14,
                ];
            }
        }
        br.add_loft(&hub, true, true);

        for k in 0..5 {
            let base_a = k * 1024 / 5;
            for branch in [-1i32, 1i32] {
                // Keep spoke roots separate even after centimetre rounding.
                let a_hub = base_a + branch * 36;
                let a_rim = base_a + branch * 46;
                for sign in [-1i32, 1i32] {
                    let x_h = sign * 11;
                    let x_r = sign * 15;
                    let x_hb = sign * 9;
                    let x_rb = sign * 13;
                    let pt = |ang: i32, r: i32, x: i32| -> [i32; 3] {
                        [
                            x,
                            (sin14(ang) * r + 8192) >> 14,
                            (cos14(ang) * r + 8192) >> 14,
                        ]
                    };
                    let r_hub = [
                        pt(a_hub - 14, 7, x_h),
                        pt(a_hub + 14, 7, x_h),
                        pt(a_hub + 14, 7, x_hb),
                        pt(a_hub - 14, 7, x_hb),
                    ];
                    let r_rim = [
                        pt(a_rim - 10, 25, x_r),
                        pt(a_rim + 10, 25, x_r),
                        pt(a_rim + 9, 25, x_rb),
                        pt(a_rim - 9, 25, x_rb),
                    ];
                    if sign < 0 {
                        br.add_prism(r_hub, r_rim);
                    } else {
                        let r_hub_l = [r_hub[1], r_hub[0], r_hub[3], r_hub[2]];
                        let r_rim_l = [r_rim[1], r_rim[0], r_rim[3], r_rim[2]];
                        br.add_prism(r_hub_l, r_rim_l);
                    }
                }
            }
        }
        meshes[MESH_WHEEL_RIM] = br.finish(true);
    }
}
