use relief::{illuminate, oscillator::*, paint, Error, Point, Viewport, AREA, GRID, HEIGHT, WIDTH};

#[test]
fn fit_all_archived_fields() {
    let mut mid = vec![Complex::ZERO; SCRATCH];
    let mut wave = vec![Complex::ZERO; AREA];
    let mut mesh = vec![Point::ZERO; AREA];
    let mut count = 0;
    for (i, row) in include_str!("../evidence/expected.csv")
        .lines()
        .skip(1)
        .enumerate()
    {
        let nums: Vec<i64> = row.split(',').map(|v| v.parse().unwrap()).collect();
        assert_eq!(nums[0], i as i64);
        synthesize(DEMO, i, &mut mid, &mut wave).unwrap();
        let t = surface(&wave, &mut mesh).unwrap();
        assert_eq!(&nums[1..], &[t.mass, t.spin_z, t.stripe], "state {i}");
        count += 1;
    }
    assert_eq!(count, 193);
}

#[test]
fn no_scanline_wrap() {
    let mut mesh = vec![Point::new(10, 0).unwrap(); AREA];
    // A flat row should stay flat under wildly different heights on the
    // opposite horizontal boundary. Repeat at both ends and both axes.
    for row in mesh.chunks_exact_mut(GRID) {
        row[0] = Point::new(200, 0).unwrap();
        row[GRID - 1] = Point::new(900, 0).unwrap();
    }
    illuminate(&mut mesh).unwrap();
    for x in [0, 1, 2, GRID - 3, GRID - 2, GRID - 1] {
        for y in [1, 2, GRID / 2, GRID - 1] {
            assert_eq!(mesh[x].rgb(), mesh[y * GRID + x].rgb());
        }
    }
    let mut second = vec![Point::new(10, 0).unwrap(); AREA];
    second[GRID - 1] = Point::new(600, 0).unwrap();
    illuminate(&mut second).unwrap();
    assert_eq!(second[GRID].rgb(), second[GRID + 10].rgb());
}

#[test]
fn viewport_matches_full_spans_with_padding() {
    let mesh: Vec<_> = (0..AREA)
        .map(|i| Point::new(((i * 137 + i / GRID) % 901) as u16, (i % 257) as i16 - 128).unwrap())
        .collect();
    let mut full = vec![0; WIDTH * HEIGHT];
    paint(&mesh, &mut full, Viewport::FULL).unwrap();
    for part in 0..4 {
        let mut v = Viewport::quadrant(part).unwrap();
        v.stride += 7;
        let mut dest = vec![u32::MAX; v.stride * v.height];
        paint(&mesh, &mut dest, v).unwrap();
        for (k, row) in dest.chunks_exact(v.stride).enumerate() {
            let x = (v.y + k) * WIDTH + v.x;
            assert_eq!(&row[..v.width], &full[x..x + v.width]);
            assert!(row[v.width..].iter().all(|&p| p == u32::MAX));
        }
    }
}

#[test]
fn invalid_input_stops_before_paint() {
    let mut mid = vec![Complex::ZERO; SCRATCH];
    let mut wave = vec![Complex::ZERO; AREA];
    assert_eq!(
        synthesize(DEMO, 193, &mut mid, &mut wave),
        Err(Error::Frame)
    );
    assert_eq!(
        synthesize(&DEMO[..FRAME_BYTES - 1], 0, &mut mid, &mut wave),
        Err(Error::Layout)
    );
    for n in [0i32, i32::MIN, 1 << 24] {
        let mut bad = vec![0; FRAME_BYTES];
        bad[..4].copy_from_slice(&n.to_le_bytes());
        assert_eq!(synthesize(&bad, 0, &mut mid, &mut wave), Err(Error::Range));
    }
    assert!(Point::new(0, -129).is_err() && Point::new(2161, 0).is_err());
    assert!(Viewport::quadrant(4).is_err());
    let mesh = vec![Point::ZERO; AREA];
    for v in [
        Viewport::FULL,
        Viewport {
            x: usize::MAX,
            ..Viewport::FULL
        },
        Viewport {
            stride: usize::MAX,
            ..Viewport::FULL
        },
        Viewport {
            width: 0,
            ..Viewport::FULL
        },
    ] {
        let mut p = [123; 10];
        assert_eq!(paint(&mesh, &mut p, v), Err(Error::Layout));
        assert_eq!(p, [123; 10]);
    }
}
