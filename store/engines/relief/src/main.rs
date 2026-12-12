#![no_std]
#![no_main]
use pcp_game_guest::{entry, exit, ink::Frame, log, sleep_us, Display};
use relief::{illuminate, oscillator::*, paint, Point, Viewport, AREA};
entry!(relief_lab);
const W: usize = 1920;
const H: usize = 1080;
const CYAN: u32 = 0x51e5e0;
const TEXT: u32 = 0xf6faff;
const MUTE: u32 = 0x9cb6ca;
const LINE: u32 = 0x294657;

static mut MID: [Complex; SCRATCH] = [Complex::ZERO; SCRATCH];
static mut WAVE: [Complex; AREA] = [Complex::ZERO; AREA];
static mut MESH: [Point; AREA] = [Point::ZERO; AREA];
static mut TILE: [u32; W * H] = [0; W * H];

fn digits(buf: &mut [u8], mut n: usize) -> &str {
    for b in buf.iter_mut().rev() {
        *b = b'0' + (n % 10) as u8;
        n /= 10;
    }
    core::str::from_utf8(buf).unwrap()
}
fn number(value: i64) {
    if value < 0 {
        log(b"-")
    }
    let mut n = value.unsigned_abs();
    let mut tmp = [0u8; 20];
    let mut i = 20;
    loop {
        i -= 1;
        tmp[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    log(&tmp[i..]);
}
fn legend(f: &mut Frame, n: usize, run: bool) {
    f.rect(0, 0, 1920, 106, 0x080f1b);
    f.rect(0, 931, 1920, 149, 0x080f1b);
    f.rect(70, 20, 5, 62, CYAN);
    f.text(97, 20, "RELIEF   /   PCP OS", 2, CYAN);
    f.text(96, 54, "SPIN AND MOTION", 4, TEXT);
    f.text(570, 26, "TWO-MODE OSCILLATOR", 2, TEXT);
    f.text(570, 61, "HEIGHT   SQUARE ROOT OF POSITION DENSITY", 2, MUTE);
    f.text(1370, 20, "STATE", 2, MUTE);
    f.text(1370, 54, digits(&mut [0; 3], n), 4, TEXT);
    f.text(1455, 63, "/ 192", 2, MUTE);
    f.text(1640, 20, "MODEL TIME", 2, MUTE);
    let t = (202 * n * 1000 + 6144) / 12288;
    f.text(1640, 54, digits(&mut [0; 1], t / 1000), 4, TEXT);
    f.text(1664, 54, ".", 4, TEXT);
    f.text(1688, 54, digits(&mut [0; 3], t % 1000), 4, TEXT);
    f.rect(70, 105, 1780, 1, LINE);
    f.rect(70, 930, 1780, 3, LINE);
    f.rect(70, 930, 1780 * n as i32 / 192, 3, CYAN);
    f.text(
        70,
        958,
        "X   LEFT TO RIGHT     /     Y   FRONT TO BACK",
        2,
        MUTE,
    );
    f.text(1020, 958, "LOCAL Z SPIN", 2, TEXT);
    for (x, c, label) in [
        (1240, 0xff7542, "NEGATIVE"),
        (1470, 0xe7ebd8, "BALANCED"),
        (1700, 0x25e1de, "POSITIVE"),
    ] {
        f.rect(x, 956, 18, 18, c);
        f.text(x + 32, 958, label, 2, MUTE);
    }
    f.text(
        70,
        1018,
        "LEFT RIGHT   STEP     A D   JUMP 12     SPACE   KEY STATE     1-4   4K TILES     0   FIT",
        2,
        TEXT,
    );
    f.text(
        1330,
        1018,
        if run { "P   PAUSE" } else { "P   PLAY" },
        2,
        CYAN,
    );
    f.text(1690, 1018, "ESC   EXIT", 2, TEXT);
}
fn mean(p: [u32; 4]) -> u32 {
    let ch = |s: u32| ((p.iter().map(|v| (v >> s) & 255).sum::<u32>() + 2) / 4) << s;
    ch(16) | ch(8) | ch(0)
}
fn fit(mesh: &[Point], tile: &mut [u32], f: &mut Frame) {
    for part in 0..4 {
        paint(mesh, tile, Viewport::quadrant(part).unwrap()).unwrap();
        for j in 0..H / 2 {
            let row = (part / 2 * (H / 2) + j) * f.pitch + part % 2 * (W / 2);
            for i in 0..W / 2 {
                let a = 2 * (j * W + i);
                f.px[row + i] = mean([tile[a], tile[a + 1], tile[a + W], tile[a + W + 1]]);
            }
        }
    }
}
#[no_mangle]
pub extern "C" fn relief_lab() -> ! {
    // Single entry and no worker threads. Only these borrows touch the four
    // independent static buffers. Large work arrays never occupy the stack.
    let (mid, wave, mesh, tile) = unsafe {
        (
            &mut *core::ptr::addr_of_mut!(MID),
            &mut *core::ptr::addr_of_mut!(WAVE),
            &mut *core::ptr::addr_of_mut!(MESH),
            &mut *core::ptr::addr_of_mut!(TILE),
        )
    };
    let mut display = Display::new(W, H);
    let (mut index, mut view, mut run) = (101usize, 0usize, false);
    let mut cached = None;
    log(b"RELIEF 0.1.0 READY\n");
    loop {
        if cached != Some(index) {
            synthesize(DEMO, index, mid, wave).unwrap();
            let sums = surface(wave, mesh).unwrap();
            illuminate(mesh).unwrap();
            log(b"FIELD ");
            number(index as i64);
            for n in [sums.mass, sums.spin_z, sums.stripe] {
                log(b" ");
                number(n)
            }
            log(b"\n");
            cached = Some(index);
        }
        display.draw(|screen, _, _, stride| {
            if view == 0 {
                let mut f = Frame {
                    px: screen,
                    pitch: stride,
                };
                fit(mesh, tile, &mut f);
                legend(&mut f, index, run);
            } else {
                let mut area = Viewport::quadrant(view - 1).unwrap();
                area.stride = stride;
                paint(mesh, screen, area).unwrap();
            }
        });
        log(b"VIEW ");
        number(index as i64);
        log(b" ");
        number(view as i64);
        log(b"\n");
        loop {
            match display.next_press() {
                Some(1) => {
                    log(b"RELIEF EXIT\n");
                    exit(0)
                }
                Some(25) => {
                    run = !run;
                    break;
                }
                Some(k @ 2..=5) => view = k - 1,
                Some(11) => view = 0,
                Some(75) => index = index.saturating_sub(1),
                Some(77) => index = (index + 1).min(192),
                Some(30) => index = index.saturating_sub(12),
                Some(32) => index = (index + 12).min(192),
                Some(57) => {
                    index = [0, 10, 48, 96, 101, 144, 192]
                        .into_iter()
                        .find(|v| *v > index)
                        .unwrap_or(0)
                }
                None if run => {
                    index = (index + 1) % 193;
                    break;
                }
                None => {
                    sleep_us(8000);
                    continue;
                }
                _ => continue,
            }
            run = false;
            break;
        }
    }
}
