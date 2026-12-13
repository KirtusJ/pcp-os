// Player surfaces in quarter-centimetre units. Each cross-section is a
// height, half width, half depth and fore/aft centre in centimetres.
fn section_form<const N: usize>(b: &mut Builder, x: i32, profile: &[(i32, i32, i32, i32)]) {
    let mut rings = [[[0; 3]; N]; 16];
    for (k, &(y, w, d, z)) in profile.iter().enumerate() {
        for j in 0..N {
            let a = j as i32 * 1024 / N as i32;
            let vertex = &mut rings[k][j];
            *vertex = [
                x * 4 + ((sin14(a) * w + 2048) >> 12),
                y * 4,
                z * 4 - ((cos14(a) * d + 2048) >> 12),
            ];
        }
    }
    b.add_loft(&rings[..profile.len()], true, true);
}
// Angled bracing, recessed channels and straps with rounded cross sections.
fn seam(b: &mut Builder, a: [i32; 3], z: [i32; 3], r: i32) {
    let v = [z[0] - a[0], z[1] - a[1], z[2] - a[2]];
    let axis = if v[1].abs() > v[2].abs() {
        [0, 0, 1]
    } else {
        [0, 1, 0]
    };
    let unit = |w: [i64; 3]| normalize_i8(w[0] * 1024, w[1] * 1024, w[2] * 1024).map(|x| x as i32);
    let u = unit(cross_i64(v, axis));
    let n = unit(cross_i64(u, v));
    let mut rings = [[[0; 3]; 8]; 2];
    for (j, p) in [a, z].into_iter().enumerate() {
        for i in 0..8 {
            let t = i as i32 * 128;
            for k in 0..3 {
                rings[j][i][k] = p[k] * 4 + ((u[k] * cos14(t) + n[k] * sin14(t)) * r >> 21);
            }
        }
    }
    b.add_loft(&rings, true, true);
}
fn sculpt(meshes: &mut [MeshSpan; MESH_COUNT]) {
    // Back, clavicles, two raised pectoral shells, a tapered collar.
    let mut b = Builder::begin();
    section_form::<24>(
        &mut b,
        0,
        &[
            (19, 14, 10, -1),
            (20, 16, 11, -1),
            (23, 16, 12, -1),
            (28, 18, 12, 0),
            (33, 20, 13, 0),
            (39, 23, 14, 0),
            (45, 24, 14, 0),
            (49, 24, 13, 0),
            (53, 20, 12, 0),
            (55, 15, 10, 0),
            (58, 10, 8, 0),
        ],
    );
    for d in [-1, 1] {
        section_form::<16>(
            &mut b,
            d * 10,
            &[
                (29, 4, 2, 11),
                (31, 9, 4, 11),
                (35, 11, 5, 11),
                (41, 11, 6, 11),
                (46, 10, 5, 10),
                (51, 6, 3, 9),
            ],
        );
        section_form::<14>(
            &mut b,
            d * 10,
            &[
                (30, 3, 2, -10),
                (34, 6, 4, -11),
                (42, 9, 5, -10),
                (47, 10, 5, -9),
                (51, 8, 4, -8),
                (54, 4, 3, -7),
            ],
        );
    }
    meshes[33] = b.finish(true);
    // Trouser legs around independent hips. The centre of the knee sits 42 cm below each hip.
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-46, 5, 5, 0),
            (-43, 7, 8, 0),
            (-38, 8, 8, 0),
            (-35, 8, 9, -1),
            (-32, 9, 10, 0),
            (-27, 9, 10, 1),
            (-19, 10, 11, 1),
            (-12, 11, 12, 0),
            (-6, 11, 12, -1),
            (0, 10, 11, -2),
            (6, 8, 9, -2),
            (9, 6, 7, -1),
        ],
    );
    section_form::<16>(
        &mut b,
        0,
        &[
            (-43, 4, 3, 6),
            (-41, 7, 4, 6),
            (-36, 7, 4, 6),
            (-33, 5, 3, 6),
        ],
    );
    meshes[34] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-41, 5, 5, 0),
            (-37, 6, 6, 0),
            (-31, 5, 6, 0),
            (-28, 6, 6, 0),
            (-22, 7, 7, -1),
            (-16, 8, 9, -1),
            (-11, 8, 9, -1),
            (-8, 7, 8, 0),
            (-7, 8, 9, 0),
            (-4, 8, 8, 0),
            (-1, 7, 7, 0),
            (4, 6, 6, 0),
        ],
    );
    meshes[35] = b.finish(true);
    // Upper arm, triceps and elbow. The wrist narrows below the forearm belly.
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-33, 3, 4, -2),
            (-30, 5, 6, -2),
            (-26, 6, 6, -1),
            (-22, 7, 7, 0),
            (-18, 8, 9, 1),
            (-14, 9, 10, 1),
            (-9, 9, 10, 0),
            (-5, 9, 9, 0),
            (1, 8, 8, 0),
            (5, 5, 5, 0),
        ],
    );
    section_form::<14>(
        &mut b,
        0,
        &[
            (-27, 2, 2, -4),
            (-23, 4, 4, -5),
            (-16, 6, 5, -5),
            (-11, 6, 4, -5),
            (-7, 4, 3, -5),
        ],
    );
    meshes[36] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-31, 4, 4, 0),
            (-24, 5, 5, 0),
            (-21, 6, 6, 0),
            (-16, 7, 7, 0),
            (-11, 8, 8, 1),
            (-7, 8, 8, 1),
            (-3, 7, 7, 0),
            (0, 6, 6, -1),
            (3, 4, 5, -1),
        ],
    );
    meshes[37] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<24>(
        &mut b,
        0,
        &[
            (-1, 6, 7, 0),
            (1, 9, 10, 0),
            (5, 11, 12, 0),
            (9, 12, 14, 0),
            (14, 13, 15, 0),
            (19, 13, 14, -1),
            (22, 12, 13, -1),
            (25, 10, 11, -1),
            (27, 7, 9, 0),
            (28, 3, 6, 0),
        ],
    );
    meshes[38] = b.finish(true);
    // Front-only face shield. The helmet back stays opaque.
    let mut b = Builder::begin();
    section_form::<24>(
        &mut b,
        0,
        &[
            (8, 7, 3, 10),
            (11, 11, 6, 9),
            (15, 12, 7, 9),
            (19, 11, 6, 9),
            (20, 10, 5, 9),
        ],
    );
    meshes[39] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-6, 6, 14, 0),
            (-5, 7, 15, 0),
            (-3, 7, 15, 0),
            (0, 7, 14, 0),
            (2, 7, 12, -1),
            (4, 6, 9, -3),
            (7, 6, 7, -5),
            (11, 6, 7, -5),
        ],
    );
    meshes[40] = b.finish(true);
    // Belt, soft webbing and neck gasket.
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-6, 17, 13, 0),
            (0, 19, 14, 0),
            (4, 19, 14, 0),
            (6, 18, 13, 0),
        ],
    );
    section_form::<20>(
        &mut b,
        0,
        &[
            (52, 11, 10, 0),
            (55, 13, 11, 0),
            (57, 12, 11, 0),
            (60, 10, 9, 0),
        ],
    );
    for d in [-1, 1] {
        section_form::<12>(
            &mut b,
            d * 13,
            &[
                (-6, 4, 3, -10),
                (-4, 6, 5, -10),
                (4, 6, 5, -10),
                (6, 5, 4, -10),
            ],
        );
        seam(&mut b, [d * 17, 50, -11], [d * 9, 26, -13], 7);
    }
    meshes[43] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<24>(
        &mut b,
        0,
        &[
            (-11, 10, 11, 0),
            (-10, 11, 12, 0),
            (-8, 12, 13, 0),
            (-5, 12, 13, 0),
            (1, 12, 13, 0),
            (5, 11, 12, 0),
            (8, 9, 10, 0),
            (10, 6, 7, 0),
            (11, 3, 3, 0),
        ],
    );
    meshes[44] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<16>(
        &mut b,
        0,
        &[
            (-30, 6, 5, 0),
            (-28, 7, 6, 0),
            (-21, 7, 7, 0),
            (-18, 8, 8, 0),
            (-16, 7, 7, 0),
        ],
    );
    for y in [-26, -20] {
        section_form::<16>(
            &mut b,
            0,
            &[(y - 1, 7, 7, 0), (y, 8, 8, 0), (y + 1, 7, 7, 0)],
        );
    }
    meshes[45] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (2, 14, 10, 0),
            (8, 15, 11, 1),
            (13, 15, 11, 1),
            (18, 16, 11, 1),
            (26, 16, 10, 0),
        ],
    );
    for d in [-1, 1] {
        for y in [10, 16, 22] {
            section_form::<12>(
                &mut b,
                d * 5,
                &[(y - 3, 4, 2, 10), (y, 6, 4, 10), (y + 3, 4, 2, 10)],
            );
        }
    }
    meshes[46] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-11, 11, 10, 0),
            (-8, 16, 12, 0),
            (-4, 18, 13, 0),
            (5, 18, 13, 0),
            (9, 16, 10, -2),
            (15, 16, 10, -2),
            (22, 17, 11, -2),
            (27, 18, 12, 0),
        ],
    );
    // Central dorsal panel with side braces following the ribcage.
    section_form::<16>(
        &mut b,
        0,
        &[
            (23, 4, 2, -11),
            (27, 6, 3, -12),
            (43, 7, 4, -14),
            (49, 6, 3, -13),
            (51, 4, 2, -12),
        ],
    );
    for d in [-1, 1] {
        seam(&mut b, [d * 16, 7, -4], [d * 14, 27, -8], 9);
        seam(&mut b, [d * 17, 49, -10], [d * 5, 43, -16], 6);
    }
    meshes[47] = b.finish(true);
    let mut b = Builder::begin();
    for d in [-1, 1] {
        section_form::<14>(
            &mut b,
            d * 11,
            &[
                (4, 2, 5, 0),
                (7, 4, 7, -1),
                (16, 4, 8, -1),
                (21, 3, 7, -1),
                (23, 1, 4, -1),
            ],
        );
        seam(&mut b, [d * 11, 13, 6], [d * 7, 4, 14], 9);
    }
    section_form::<16>(
        &mut b,
        0,
        &[(0, 5, 4, 11), (3, 8, 6, 12), (9, 7, 6, 13), (12, 5, 4, 13)],
    );
    section_form::<16>(
        &mut b,
        0,
        &[(18, 10, 4, 10), (20, 12, 4, 10), (22, 10, 3, 10)],
    );
    meshes[48] = b.finish(true);
    let mut b = Builder::begin();
    for y in [3, 6, 9] {
        seam(&mut b, [-5, y, 18], [5, y, 18], 4);
    }
    for d in [-1, 1] {
        seam(&mut b, [d * 11, 5, -7], [d * 8, 11, -13], 6);
        seam(&mut b, [d * 8, 11, -13], [d * 8, 21, -12], 5);
        seam(&mut b, [d * 8, 21, -12], [d * 6, 26, -6], 4);
    }
    for y in [6, 9] {
        seam(&mut b, [-8, y, -13], [8, y, -13], 4);
    }
    meshes[49] = b.finish(true);
    // Gloves, folded knuckles, boot tread, knee straps, shoulder hem and spine.
    let mut b = Builder::begin();
    section_form::<16>(
        &mut b,
        0,
        &[
            (-12, 3, 4, 1),
            (-10, 5, 6, 1),
            (-6, 5, 7, 1),
            (-2, 5, 6, 0),
            (2, 5, 5, 0),
            (4, 4, 4, 0),
        ],
    );
    for z in [-4, -1, 2, 5] {
        section_form::<10>(
            &mut b,
            0,
            &[(-12, 2, 1, z), (-10, 5, 2, z), (-7, 5, 2, z), (-5, 4, 1, z)],
        );
    }
    meshes[50] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<16>(
        &mut b,
        0,
        &[(-8, 7, 9, 0), (-7, 9, 10, 0), (-5, 9, 10, 0), (-4, 8, 9, 0)],
    );
    section_form::<16>(
        &mut b,
        0,
        &[
            (-31, 6, 6, 0),
            (-29, 7, 7, 0),
            (-27, 7, 7, 0),
            (-26, 6, 7, 0),
        ],
    );
    section_form::<16>(
        &mut b,
        0,
        &[(-9, 5, 3, 6), (-4, 7, 4, 7), (2, 7, 4, 7), (6, 4, 3, 7)],
    );
    meshes[51] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-12, 10, 11, 0),
            (-11, 12, 13, 0),
            (-9, 12, 13, 0),
            (-8, 11, 12, 0),
        ],
    );
    section_form::<20>(
        &mut b,
        0,
        &[(-5, 12, 13, 0), (-4, 13, 14, 0), (-3, 12, 13, 0)],
    );
    meshes[52] = b.finish(true);
    let mut b = Builder::begin();
    for y in [27, 32, 37, 42, 47] {
        let z = if y < 32 {
            -15
        } else if y == 32 {
            -17
        } else {
            -18
        };
        seam(&mut b, [-4, y, z], [4, y, z], 5);
    }
    for d in [-1, 1] {
        seam(&mut b, [d * 6, 40, -17], [d * 13, 49, -14], 5);
        seam(&mut b, [d * 6, 37, -16], [d * 13, 45, -15], 4);
        seam(&mut b, [d * 10, 4, -15], [d * 16, 4, -15], 4);
    }
    meshes[53] = b.finish(true);
    let mut b = Builder::begin();
    for d in [-1, 1] {
        seam(&mut b, [d * 3, 43, -18], [d * 4, 46, -18], 4);
        seam(&mut b, [d * 3, 12, -15], [d * 6, 12, -15], 3);
    }
    meshes[54] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-6, 7, 15, 0),
            (-5, 8, 16, 0),
            (-4, 8, 16, 0),
            (-3, 7, 15, 0),
        ],
    );
    meshes[55] = b.finish(true);
}
