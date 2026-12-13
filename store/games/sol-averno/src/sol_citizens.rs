// Shared, quarter-centimetre civilian rig. Origin at pelvis, knee, elbow or neck.
// A face, hair and clothing details are separate surfaces for material changes.
fn people(meshes: &mut [MeshSpan; MESH_COUNT]) {
    let mut b = Builder::begin();
    section_form::<16>(
        &mut b,
        0,
        &[
            (-8, 17, 10, -2),
            (-5, 19, 12, -1),
            (1, 18, 12, -1),
            (12, 15, 10, 0),
            (24, 15, 11, 1),
            (34, 18, 12, 2),
            (42, 20, 13, 1),
            (47, 21, 11, 0),
            (51, 18, 10, 0),
            (55, 8, 7, 0),
        ],
    );
    meshes[56] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<12>(
        &mut b,
        0,
        &[
            (-3, 6, 6, 0),
            (8, 6, 7, 0),
            (10, 6, 9, 3),
            (13, 8, 10, 2),
            (20, 9, 11, 1),
            (27, 9, 10, 0),
            (31, 6, 6, 0),
            (32, 3, 3, 0),
        ],
    );
    section_form::<8>(&mut b, 0, &[(15, 2, 2, 11), (17, 2, 2, 12), (21, 1, 1, 11)]);
    meshes[57] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<16>(
        &mut b,
        0,
        &[
            (11, 7, 5, -5),
            (18, 10, 7, -4),
            (23, 10, 11, -1),
            (27, 11, 12, 0),
            (32, 8, 9, -2),
            (34, 4, 6, -2),
        ],
    );
    section_form::<12>(
        &mut b,
        0,
        &[
            (25, 4, 5, -10),
            (29, 6, 6, -10),
            (33, 6, 6, -10),
            (36, 3, 4, -9),
        ],
    );
    meshes[58] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<12>(
        &mut b,
        0,
        &[
            (12, 7, 5, -5),
            (20, 10, 8, -3),
            (24, 10, 12, 0),
            (29, 9, 12, 1),
            (33, 6, 8, 2),
            (34, 2, 5, 2),
        ],
    );
    meshes[59] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<10>(
        &mut b,
        0,
        &[
            (-46, 5, 6, 1),
            (-40, 6, 7, 1),
            (-34, 6, 8, 0),
            (-18, 8, 10, 1),
            (-6, 9, 11, 0),
            (4, 9, 10, 0),
        ],
    );
    meshes[60] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<10>(
        &mut b,
        0,
        &[
            (-41, 5, 5, 0),
            (-37, 6, 6, 0),
            (-33, 5, 5, 0),
            (-16, 6, 8, -2),
            (-11, 6, 8, -1),
            (-4, 6, 7, 0),
            (4, 5, 6, 0),
        ],
    );
    meshes[61] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<10>(
        &mut b,
        0,
        &[
            (-31, 5, 6, 0),
            (-22, 5, 6, -1),
            (-11, 6, 7, 0),
            (-2, 7, 8, 0),
            (3, 7, 7, 0),
            (6, 4, 5, 0),
        ],
    );
    meshes[62] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<10>(
        &mut b,
        0,
        &[
            (-25, 4, 4, 0),
            (-22, 4, 4, 0),
            (-10, 5, 6, 0),
            (-4, 5, 6, 0),
            (4, 4, 5, 0),
        ],
    );
    meshes[63] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<8>(
        &mut b,
        0,
        &[
            (-37, 2, 3, 2),
            (-34, 4, 4, 1),
            (-30, 4, 5, 1),
            (-22, 3, 4, 0),
        ],
    );
    meshes[64] = b.finish(true);
    let mut b = Builder::begin();
    section_form::<12>(
        &mut b,
        0,
        &[
            (-6, 6, 13, 5),
            (-3, 6, 14, 5),
            (2, 6, 12, 4),
            (5, 5, 7, 0),
            (7, 5, 5, 0),
        ],
    );
    meshes[65] = b.finish(true);
    let mut b = Builder::begin();
    for k in [-1, 1] {
        seam(&mut b, [k * 9, 51, 8], [k * 2, 27, 13], 2);
    }
    section_form::<16>(&mut b, 0, &[(2, 19, 13, 0), (6, 18, 13, 0)]);
    meshes[66] = b.finish(true);
    let mut b = Builder::begin();
    for k in [-1, 1] {
        section_form::<8>(
            &mut b,
            k * 5,
            &[
                (18, 3, 2, 10),
                (20, 5, 2, 10),
                (22, 5, 2, 10),
                (23, 4, 2, 10),
            ],
        );
    }
    seam(&mut b, [-7, 21, 11], [7, 21, 11], 1);
    section_form::<8>(&mut b, 0, &[(12, 2, 1, 11), (13, 3, 1, 11)]);
    meshes[67] = b.finish(true);
}
