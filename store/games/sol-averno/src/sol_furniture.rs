// Local origin in the middle of the reception floor. World X runs through the door.
fn interior_models(meshes: &mut [MeshSpan; MESH_COUNT]) {
    for id in 75..=79 {
        let mut b = Builder::begin();
        match id {
            75 => {
                b.add_box(225, 48, 0, 90, 48, 385);
                b.add_box(258, 132, 55, 6, 25, 42);
                b.add_box(258, 132, -151, 6, 25, 42);
                for k in [-1, 1] {
                    b.add_box(-464, 220, k * 545, 34, 223, 34);
                    b.add_box(-120, 14, k * 733, 218, 14, 63);
                }
            }
            76 => {
                b.add_box(225, 101, 0, 98, 6, 399);
                b.add_box(225, 9, 0, 95, 9, 385);
                for k in [-1, 1] {
                    b.add_box(-464, 24, k * 545, 39, 24, 39);
                    b.add_box(-464, 415, k * 545, 39, 30, 39);
                }
                for i in -11i32..=11 {
                    b.add_box(135, 53, i * 33, 3, 42, 4);
                }
            }
            77 => {
                b.add_box(134, 92, 0, 4, 2, 385);
                for k in [-1, 1] {
                    b.add_box(-499, 230, k * 545, 3, 130, 4);
                    b.add_box(-464, 48, k * 545, 38, 2, 38);
                }
            }
            78 => {
                for k in [-1, 1] {
                    b.add_box(-120, 68, k * 795, 222, 48, 17);
                    for i in -2..=2 {
                        b.add_box(-120 + i * 86, 42, k * 723, 42, 17, 55);
                        b.add_box(-120 + i * 86, 84, k * 770, 42, 28, 12);
                    }
                }
            }
            _ => {
                for k in [-1, 1] {
                    for side in [-1, 1] {
                        b.add_box(-120 + side * 216, 52, k * 728, 12, 30, 62);
                    }
                }
            }
        }
        meshes[id] = b.finish(true);
    }
}

// The service's insignia, tripartite portico, and horned ceremonial masks.
fn magistracy(m: &mut [MeshSpan; MESH_COUNT]) {
    let mut b = Builder::begin();
    for k in [-1, 1] {
        let mut sections = [[[0; 3]; 10]; 6];
        for (j, (x, y, z, r)) in [
            (8, 22, -1, 5),
            (14, 24, 0, 6),
            (19, 30, -1, 5),
            (20, 37, -4, 3),
            (18, 43, -7, 2),
            (14, 49, -9, 1),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..10 {
                let a = i as i32 * 1024 / 10;
                sections[j][i] = [
                    (x * k + (sin14(a) * r >> 14)) * 4,
                    y * 4,
                    (z - (cos14(a) * r >> 14)) * 4,
                ];
            }
        }
        b.add_loft(&sections, true, true);
        b.add_box(k * 72, 196, 0, 28, 16, 44);
    }
    section_form::<12>(
        &mut b,
        0,
        &[
            (8, 8, 8, 1),
            (14, 11, 12, 2),
            (24, 11, 12, 2),
            (31, 9, 9, 0),
            (34, 4, 5, 0),
        ],
    );
    m[80] = b.finish(true);
    let mut b = Builder::begin();
    for k in [-1, 1] {
        seam(&mut b, [k * 2, 20, 14], [k * 8, 23, 12], 1);
        b.add_box(k * 28, 172, 48, 12, 16, 4);
        b.add_box(k * 68, 200, 36, 24, 4, 8);
    }
    m[81] = b.finish(true);
    let mut b = Builder::begin();
    b.add_box(0, 253, 620, 483, 255, 24);
    b.add_box(0, 450, 526, 502, 23, 120);
    b.add_box(0, 364, 590, 352, 61, 38);
    for s in [-1, 1] {
        for j in 0..3 {
            b.add_box(s * (334 + j * 66), 240, 540, 18, 241, 64);
        }
        b.add_box(s * 221, 141, 590, 86, 140, 8);
    }
    m[82] = b.finish(true);
    let mut b = Builder::begin();
    for s in [-1, 1] {
        for j in 0..3 {
            b.add_box(s * (334 + j * 66), 238, 473, 4, 214, 4);
        }
        for j in 0..9 {
            b.add_box(s * (38 + 29 * j), 153, 570, 2, 142, 6);
        }
        b.add_box(s * 235, 357, 548, 87, 3, 6);
        b.add_box(s * 82, 365, 534, 6, 29, 5);
    }
    b.add_box(0, 446, 405, 492, 3, 4);
    b.add_box(0, 364, 534, 6, 44, 4);
    m[83] = b.finish(true);
    let mut b = Builder::begin();
    for i in 0..48 {
        let a = i * 1024 / 48;
        let c = (i + 1) * 1024 / 48;
        let pt = |v, r| [(sin14(v) * r) >> 14, 367 + (cos14(v) * r >> 14), 538];
        b.add_flat_quad(pt(a, 55), pt(c, 55), pt(c, 49), pt(a, 49));
        b.add_flat_quad(pt(a, 49), pt(c, 49), pt(c, 55), pt(a, 55));
    }
    m[84] = b.finish(false);
}
