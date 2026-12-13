// Quarter-centimetre local coordinates. Both species share only the plinth.
fn sentinels(m: &mut [MeshSpan; MESH_COUNT]) {
    fn loft(b: &mut Builder, side: i32, path: &[(i32, i32, i32, i32, i32)]) {
        let mut rings = [[[0; 3]; 12]; 10];
        for (j, &(x, y, z, w, d)) in path.iter().enumerate() {
            for k in 0..12 {
                let a = k as i32 * 1024 / 12;
                rings[j][k] = [
                    side * x * 4 + (sin14(a) * w >> 12),
                    4 * y,
                    4 * z - (cos14(a) * d >> 12),
                ];
            }
        }
        b.add_loft(&rings[..path.len()], true, true);
    }
    let mut b = Builder::begin();
    for &(y, w, r) in &[
        (0, 82, 8),
        (12, 76, 5),
        (44, 64, 28),
        (74, 71, 4),
        (82, 79, 6),
    ] {
        b.add_box(0, y, 0, w, r, w);
    }
    m[85] = b.finish(true);
    let mut b = Builder::begin();
    b.add_box(0, 71, 0, 72, 2, 72);
    for i in -2..=2 {
        b.add_box(i * 16, 44, 66, 2, 24, 2);
    }
    m[86] = b.finish(true);
    // Crouched, broad-chested sentinel. Weight bears on four splayed talons.
    let mut b = Builder::begin();
    loft(
        &mut b,
        1,
        &[
            (0, 26, -20, 19, 23),
            (0, 42, -25, 39, 35),
            (0, 74, -16, 32, 34),
            (0, 105, 2, 45, 32),
            (0, 131, 19, 59, 39),
            (0, 152, 22, 44, 34),
            (0, 166, 27, 21, 20),
        ],
    );
    for s in [-1, 1] {
        loft(
            &mut b,
            s,
            &[
                (41, 0, 2, 18, 29),
                (42, 10, 5, 19, 28),
                (48, 19, -15, 12, 15),
                (59, 37, -5, 16, 21),
                (56, 61, 7, 20, 31),
                (44, 83, 8, 24, 26),
                (38, 99, 1, 13, 19),
            ],
        );
        loft(
            &mut b,
            s,
            &[
                (31, 0, 54, 14, 19),
                (31, 12, 52, 17, 22),
                (34, 26, 49, 11, 13),
                (46, 63, 41, 17, 20),
                (56, 79, 32, 11, 15),
                (53, 99, 33, 15, 20),
                (51, 130, 28, 23, 26),
                (44, 149, 23, 18, 20),
                (43, 155, 20, 9, 12),
            ],
        );
        for f in -1..=1 {
            seam(
                &mut b,
                [31 * s + f * 8, 13, 60],
                [32 * s + f * 10, 1, 81 - f.abs() * 5],
                4,
            );
        }
    }
    m[87] = b.finish(true);
    let mut b = Builder::begin();
    loft(
        &mut b,
        1,
        &[
            (0, 128, 69, 12, 10),
            (0, 136, 58, 19, 25),
            (0, 149, 57, 25, 28),
            (0, 154, 48, 29, 24),
            (0, 172, 45, 28, 25),
            (0, 186, 38, 24, 20),
            (0, 195, 35, 14, 12),
        ],
    );
    for s in [-1, 1] {
        loft(
            &mut b,
            s,
            &[
                (20, 169, 35, 9, 11),
                (30, 182, 30, 10, 13),
                (40, 197, 19, 9, 10),
                (43, 211, 15, 7, 7),
                (41, 228, 19, 5, 5),
                (33, 244, 29, 1, 1),
            ],
        );
        loft(
            &mut b,
            s,
            &[
                (14, 139, 77, 2, 4),
                (15, 151, 75, 6, 6),
                (14, 164, 69, 4, 4),
            ],
        );
        seam(&mut b, [s * 5, 174, 71], [s * 28, 182, 58], 5);
        seam(&mut b, [s * 13, 125, 55], [s * 40, 143, 56], 5);
    }
    m[88] = b.finish(true);
    // One deeply pleated membrane per side, reinforced with tapering fingers.
    let mut ribs = Builder::begin();
    for side in [-1, 1] {
        let bend = [side * 110, 218, -27];
        seam(&mut ribs, [side * 34, 127, -9], [side * 76, 163, -41], 10);
        seam(&mut ribs, [side * 76, 163, -41], bend, 8);
        for (x, y, z) in [
            (52, 100, -35),
            (87, 69, -34),
            (130, 83, -11),
            (171, 123, 17),
            (143, 260, 4),
        ] {
            seam(&mut ribs, bend, [x * side, y, z], 4);
        }
        loft(
            &mut ribs,
            side,
            &[
                (101, 204, -32, 9, 11),
                (109, 221, -27, 9, 10),
                (128, 247, -5, 6, 6),
                (145, 267, 8, 1, 1),
            ],
        );
    }
    m[89] = ribs.finish(true);
    let mut b = Builder::begin();
    for side in [-1, 1] {
        let mut prev = [side * 36, 129, -12];
        for (x, y, z) in [
            (52, 100, -35),
            (66, 110, -54),
            (87, 69, -34),
            (102, 101, -46),
            (130, 83, -11),
            (145, 138, -17),
            (171, 123, 17),
            (150, 178, 1),
            (143, 260, 4),
        ] {
            let tip = [side * x, y, z];
            let a = [side * 110, 218, -27].map(|v| v * 4);
            let c = tip.map(|v| v * 4);
            let d = prev.map(|v| v * 4);
            b.add_flat_tri(a, c, d);
            b.add_flat_tri(a, d, c);
            prev = tip;
        }
    }
    m[90] = b.finish(false);
    let mut b = Builder::begin();
    for s in [-1, 1] {
        seam(&mut b, [s * 6, 162, 71], [s * 21, 168, 65], 3);
        seam(&mut b, [s * 7, 113, 57], [s * 32, 129, 55], 3);
    }
    m[91] = b.finish(true);
    // Local imps have pointed ears, split hooves, long elbows and a barbed tail.
    let mut b = Builder::begin();
    loft(
        &mut b,
        1,
        &[
            (0, 36, -4, 9, 10),
            (0, 42, -6, 15, 13),
            (0, 56, 1, 15, 14),
            (0, 68, 4, 11, 11),
            (0, 76, 3, 19, 13),
            (0, 84, 4, 14, 9),
            (0, 87, 4, 8, 7),
        ],
    );
    for s in [-1, 1] {
        loft(
            &mut b,
            s,
            &[
                (13, 0, 5, 8, 11),
                (14, 9, 1, 7, 8),
                (14, 15, -6, 4, 5),
                (12, 27, 5, 7, 8),
                (9, 43, -4, 8, 10),
                (9, 49, -5, 5, 8),
            ],
        );
        loft(
            &mut b,
            s,
            &[
                (29, 27, 11, 4, 5),
                (28, 39, 11, 6, 7),
                (26, 46, 8, 4, 4),
                (28, 58, -2, 5, 6),
                (26, 64, -6, 5, 6),
                (17, 80, 4, 8, 9),
                (16, 83, 4, 5, 6),
            ],
        );
    }
    for (a, c) in [
        ([0, 45, -12], [22, 29, -32]),
        ([22, 29, -32], [41, 45, -28]),
        ([41, 45, -28], [46, 65, -18]),
    ] {
        seam(&mut b, a, c, 3);
    }
    loft(
        &mut b,
        1,
        &[
            (46, 60, -18, 1, 2),
            (47, 66, -17, 9, 4),
            (43, 80, -16, 1, 1),
        ],
    );
    m[92] = b.finish(true);
    let mut b = Builder::begin();
    loft(
        &mut b,
        1,
        &[
            (0, 79, 16, 5, 6),
            (0, 85, 13, 12, 14),
            (0, 94, 8, 18, 20),
            (0, 106, 6, 19, 16),
            (0, 114, 4, 15, 12),
            (0, 118, 3, 8, 7),
        ],
    );
    for s in [-1, 1] {
        loft(
            &mut b,
            s,
            &[
                (14, 90, 4, 3, 4),
                (21, 99, 3, 8, 6),
                (34, 108, 0, 5, 4),
                (43, 116, -5, 1, 1),
            ],
        );
        loft(
            &mut b,
            s,
            &[
                (11, 109, 1, 5, 6),
                (13, 118, 0, 6, 6),
                (14, 128, -5, 3, 4),
                (11, 138, -9, 1, 1),
            ],
        );
        seam(&mut b, [s * 2, 104, 24], [s * 17, 111, 18], 3);
        seam(&mut b, [s * 5, 85, 24], [s * 8, 95, 27], 2);
    }
    m[93] = b.finish(true);
    let mut b = Builder::begin();
    for s in [-1, 1] {
        seam(&mut b, [s * 4, 97, 27], [s * 13, 103, 23], 3);
    }
    m[94] = b.finish(true);
}
