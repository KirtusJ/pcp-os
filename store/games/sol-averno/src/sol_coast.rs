// Reusable irregular basalt and wind-sculpted cypress. Centimetre meshes.
fn coast_models(meshes: &mut [MeshSpan; MESH_COUNT]) {
    use super::math::hash32;
    let mut b = Builder::begin();
    for seed in 0..3i32 {
        let mut rings = [[[0; 3]; 10]; 6];
        for (k, (y, r)) in [
            (-54, 174),
            (28, 170),
            (91, 140),
            (140, 119),
            (152, 94),
            (159, 44),
        ]
        .into_iter()
        .enumerate()
        {
            for j in 0..10 {
                let a = j as i32 * 1024 / 10;
                let h = hash32((seed * 31 + j as i32) as u32);
                let rad = r * (84 + (h % 41) as i32) / 100;
                rings[k][j] = [
                    (sin14(a) * rad >> 14) + y / 4 + [0, -133, 120][seed as usize],
                    y * [100, 65, 38][seed as usize] / 100 + ((h >> 9) % 22) as i32,
                    -(cos14(a) * rad >> 14) * 3 / 5 + seed * 36,
                ];
            }
        }
        b.add_loft(&rings, true, true);
    }
    meshes[68] = b.finish(true);
    let mut b = Builder::begin();
    let mut rings = [[[0; 3]; 12]; 13];
    for (k, (y, r)) in [
        (62, 21),
        (108, 58),
        (157, 76),
        (190, 68),
        (198, 81),
        (287, 75),
        (329, 61),
        (337, 67),
        (397, 60),
        (470, 43),
        (545, 21),
        (581, 12),
        (607, 2),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..12 {
            let a = j as i32 * 1024 / 12;
            let h = hash32((k * 12 + j) as u32);
            let rad = r * (76 + (h % 43) as i32) / 100;
            rings[k][j] = [
                (sin14(a) * rad >> 14) + y * y / 11200,
                y + (h % 11) as i32,
                -(cos14(a) * rad >> 14),
            ];
        }
    }
    b.add_loft(&rings, true, true);
    b.add_box(0, 44, 0, 10, 51, 10);
    meshes[69] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<20>(
        &mut b,
        0,
        &[
            (-6, 90, 90, 0),
            (6, 90, 90, 0),
            (9, 76, 76, 0),
            (24, 74, 74, 0),
            (38, 59, 59, 0),
            (267, 32, 32, 0),
            (275, 52, 52, 0),
            (280, 53, 53, 0),
            (285, 29, 29, 0),
            (321, 29, 29, 0),
            (326, 42, 42, 0),
            (341, 22, 22, 0),
            (353, 2, 2, 0),
        ],
    );
    meshes[70] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<16>(&mut b, 0, &[(181, 45, 45, 0), (207, 42, 42, 0)]);
    section_form::<16>(&mut b, 0, &[(308, 32, 32, 0), (319, 32, 32, 0)]);
    meshes[71] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<16>(&mut b, 0, &[(287, 30, 30, 0), (307, 31, 31, 0)]);
    meshes[72] = b.finish(true);
    let mut b = Builder::begin();
    b.add_box(0, 30, 0, 9, 34, 9);
    b.add_box(0, 60, 0, 10, 3, 10);
    meshes[73] = b.finish(true);
    let mut b = Builder::begin();
    b.add_box(0, 54, 0, 10, 3, 10);
    meshes[74] = b.finish(true);
}
