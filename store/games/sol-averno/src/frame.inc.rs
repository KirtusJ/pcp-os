#[inline(always)]
fn mid(a: u32, b: u32) -> u32 {
    (a & b) + (((a ^ b) & 0xfefefe) >> 1)
}
fn present(buf: &[u32], out: &mut [u32]) {
    for y in 0..540 {
        let a = &buf[y * 960..y * 960 + 960];
        let b = &buf[y.min(538) * 960 + 960..y.min(538) * 960 + 1920];
        let out = &mut out[y * 3840..y * 3840 + 3840];
        let mut a0 = a[0];
        let mut b0 = mid(a0, b[0]);
        for x in 0..960 {
            let ix = (x + 1).min(959);
            let a1 = a[ix];
            let b1 = mid(a1, b[ix]);
            out[2 * x] = a0;
            out[2 * x + 1] = mid(a0, a1);
            out[1920 + 2 * x] = b0;
            out[1920 + 2 * x + 1] = mid(b0, b1);
            a0 = a1;
            b0 = b1;
        }
    }
}
fn route_step(tape: i32) {
    let k = match tape {
        1..=65 => 4,
        66..=108 => 8,
        109..=146 => 4,
        _ => 8,
    };
    game::step(k, if tape == 122 || tape == 151 { 1024 } else { 0 });
}
