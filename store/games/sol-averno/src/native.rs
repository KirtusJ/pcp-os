#![no_std]
#![no_main]
#![allow(dead_code, static_mut_refs, unused_imports)]
mod assets {
    pub static SINE: [i32; 1024] = include!("../data/wave.rs");
    #[inline]
    pub fn sin(n: i32) -> i32 {
        SINE[(n & 1023) as usize]
    }
}
mod art;
mod sol_tiles;
mod game;
mod raster;

include!("abi.inc.rs");
static mut COLOR: [u32; 960 * 540] = [0; 960 * 540];
static mut DEPTH: [i32; 960 * 540] = [0; 960 * 540];
// N from the showroom runs a fixed 180-frame guest QA tape, ending paused.
// Time each stage using the guest clock. Throughput is measured on the host.
static mut COST: [i64; 9] = [0; 9];
static mut MARK: i64 = 0;
static mut TEST: bool = false;
fn mark(i: usize) {
    unsafe {
        if TEST {
            let t = us();
            if i > 0 {
                COST[i - 1] += t - MARK;
            }
            MARK = t;
        }
    }
}
fn us() -> i64 {
    let mut t = [0i64; 2];
    call(228, 1, t.as_mut_ptr() as usize, 0, 0, 0, 0);
    t[0] * 1000000 + t[1] / 1000
}
fn metric(tag: &[u8], v: i64) {
    let mut b = [0u8; 22];
    let mut n = v.unsigned_abs();
    let mut i = b.len();
    loop {
        i -= 1;
        b[i] = 48 + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0 {
        i -= 1;
        b[i] = 45;
    }
    log(tag);
    log(&b[i..])
}
fn key(k: usize) -> u32 {
    match k {
        75 | 30 => 1,
        77 | 32 => 2,
        72 | 17 => 4,
        80 | 31 => 8,
        57 => 16,
        28 => 32,
        19 => 64,
        25 => 128,
        42 | 54 => 256,
        18 => 512,
        46 => 1024,
        33 => 2048,
        34 => 4096,
        16 => 8192,
        50 | 24 => 131072,
        35 => 16384, // H
        // Dedicated pad transport codes, independent of the keyboard controls.
        59..=68 => 1 << (k - 59),
        87 => 1024,
        88 => 2048,
        36 => 4096,
        37 => 8192,
        38 => 16384,
        22 => 32768,
        23 => 65536,
        _ => 0,
    }
}
include!("frame.inc.rs");
#[no_mangle]
pub extern "C" fn lab_entry() -> ! {
    art::boot();
    let test = game::selftest();
    if test != 0 {
        metric(b"SOL TEST FAIL ", test as i64);
        log(b"\n");
        exit(8)
    }
    log(b"SOL SELFTEST PASS\n");
    game::init();
    let fd = open(b"/dev/fb0\0", 2);
    let kb = open(b"/dev/kbd\0", 0x800);
    let mut d = [1920u32, 1080, 0, 0, 0, 0];
    if fd < 0
        || kb < 0
        || ioctl(fd, 0x5002, d.as_mut_ptr() as usize) != 0
        || d[..4] != [1920, 1080, 7680, 2]
    {
        log(b"SOL SCREEN FAIL\n");
        exit(2)
    }
    let n = 1920 * 1080;
    let m = call(9, 0, n * 8, 3, 1, fd as usize, 0);
    if m < 0 {
        exit(3)
    }
    let mut back = 1 - d[4] as usize;
    let (pixels, z) = unsafe { (&mut *(&raw mut COLOR), &mut *(&raw mut DEPTH)) };
    let mut sound = game::motor::Motor::start();
    let mut physical = [false; 128];
    let mut held = 0u32;
    let mut taps = 0u32;
    let mut frames = 0i64;
    let mut ticks = 0i64;
    let mut last = us();
    let mut accum = 0i64;
    let mut plate = 0usize;
    let mut tape = 0i32;
    let mut prev_mode = -99;
    let mut last_contact = 0;
    let mut event = [0; 4];
    let mut start = last;
    let mut batch = 0;
    loop {
        sound.pump();
        let mut changed = false;
        loop {
            let mut e = [0u8; 2];
            if call(0, kb as usize, e.as_mut_ptr() as usize, 2, 0, 0, 0) != 2 {
                break;
            }
            let k = (e[0] & 127) as usize;
            let down = e[1] & 1 == 0;
            if down == physical[k] {
                continue;
            }
            physical[k] = down;
            if k == 1 && down {
                log(b"SOL ESC\n");
                exit(0)
            }
            if down {
                if k == 20
                    && tape == 0
                    && (plate > 0 || (game::telemetry()[0] == 0 && !game::panel()))
                {
                    plate = (plate + 1) % 20;
                    game::plate(plate);
                    metric(b"SOL PLATE ", plate as i64);
                    log(b"\n");
                }
                if k == 49 && tape == 0 && game::telemetry()[0] == 0 && !game::panel() {
                    game::init();
                    game::step(0, 2);
                    game::step(0, 2);
                    game::step(0, 2);
                    game::step(0, 32);
                    tape = 1;
                    unsafe {
                        TEST = true;
                        COST = [0; 9];
                    }
                    log(b"SOL TAPE BEGIN\n");
                }
                if k == 47 {
                    game::device(true);
                } else if k == 48 {
                    game::device(false);
                } else if key(k) != 0 {
                    game::device(matches!(k, 59..=68 | 87 | 88 | 36 | 37 | 38 | 22 | 23 | 24));
                }
                taps |= key(k);
            }
            changed = true;
        }
        if changed {
            held = 0;
            for (i, &v) in physical.iter().enumerate() {
                if v {
                    held |= key(i)
                }
            }
        }
        let now = us();
        accum += (now - last).clamp(0, 200000) * 30;
        last = now;
        if tape == 0 && frames > 0 && accum < 1000000 {
            let wait = [0i64, 1500000];
            call(35, wait.as_ptr() as usize, 0, 0, 0, 0, 0);
            continue;
        }
        let press = taps;
        if tape > 0 {
            route_step(tape);
            ticks += 1;
            accum = 0;
            taps = 0;
        }
        while accum >= 1000000 {
            if plate == 0 {
                game::step(held | taps, taps);
            }
            taps = 0;
            accum -= 1000000;
            ticks += 1;
        }
        mark(0);
        game::render(pixels, z, &mut sound);
        mark(6);
        let page = unsafe { slice::from_raw_parts_mut((m as *mut u32).add(back * n), n) };
        present(pixels, page);
        mark(7);
        if !game::panel() {
            raster::detail(pixels, page);
        }
        art::flush(page);
        mark(8);
        if ioctl(fd, 0x5003, back) != 0 {
            exit(4)
        }
        mark(9);
        if tape > 0 {
            if tape % 30 == 0 {
                metric(b"SOL COST ", tape as i64);
                unsafe {
                    for t in COST {
                        metric(b" ", t / 30);
                    }
                    COST = [0; 9];
                }
                log(b"\n");
            }
            if tape == 180 {
                unsafe {
                    TEST = false;
                }
                log(b"SOL TAPE DONE\n");
                tape = 0;
                game::step(0, 128);
                last = us();
                accum = 0;
            } else {
                tape += 1;
            }
        }
        back = 1 - back;
        frames += 1;
        batch += 1;
        let state = game::telemetry();
        let contact = game::contact_state();
        if last_contact != contact {
            last_contact = contact;
            if contact == 1 {
                log(b"SOL CONTACT READY\n");
            }
            if contact == 2 {
                log(b"SOL JOB ACTIVE\n");
            }
        }
        let news = game::street_status();
        if news != event {
            event = news;
            log(b"SOL fired shot_hits runovers vehicle_hits");
            for v in event {
                metric(b" ", v as i64);
            }
            log(b"\n");
        }
        if frames == 1 {
            log(b"SOL READY 1920x1080\n");
            start = us();
            last = start;
            batch = 0;
        }
        if press != 0 || prev_mode != state[0] || batch >= 20 {
            metric(b"SOL frame ", frames);
            metric(b" tick ", ticks);
            metric(b" keys ", press as i64);
            for t in state {
                metric(b" ", t as i64)
            }
            if batch >= 20 {
                let time = us();
                metric(b" avg_us ", (time - start) / batch);
                batch = 0;
                start = time;
            }
            log(b"\n");
            prev_mode = state[0];
        }
    }
}
