// Translate Windows controls once, on transition. Keep aliases independent
// so releasing Left while holding A still steers. Never emit host input.
#[link(name = "xinput1_4", kind = "raw-dylib")]
extern "system" {
    fn XInputGetState(slot: u32, state: *mut [u32; 4]) -> u32;
}
static mut KEYS: [bool; 256] = [false; 256];
static mut HELD: u32 = 0;
static mut KEY_EDGES: u32 = 0;
static mut TAPS: u32 = 0;
static mut PAD: u32 = 0;
static mut AXES: [i32; 3] = [0; 3];
static mut DIGITAL: u32 = 0;
static mut USING_PAD: bool = false;
static mut SLOT: u32 = 4;
static mut NEXT_SCAN: u64 = 0;
static mut WAIT_NEUTRAL: bool = false;
fn key(v: usize) -> u32 {
    match v {
        37 | 65 => 1,
        39 | 68 => 2,
        38 | 87 => 4,
        40 | 83 => 8,
        32 => 16,
        13 => 32,
        82 => 64,
        80 => 128,
        16 => 256,
        69 => 512,
        67 => 1024,
        70 => 2048,
        71 => 4096,
        81 => 8192,
        72 => 16384,
        77 => 131072,
        _ => 0,
    }
}
unsafe fn keyboard(v: usize, down: bool) {
    if v >= 256 || KEYS[v] == down {
        return;
    }
    KEYS[v] = down;
    if down {
        if v == 27 {
            QUIT = true;
        }
        if v == 122 {
            TOGGLE = true;
        }
        if key(v) != 0 {
            TAPS |= key(v);
            KEY_EDGES |= key(v);
            USING_PAD = false;
        }
    }
    HELD = 0;
    for i in 0..256 {
        if KEYS[i] {
            HELD |= key(i);
        }
    }
}
unsafe fn release_controls() {
    KEYS = [false; 256];
    HELD = 0;
    TAPS = 0;
    KEY_EDGES = 0;
    PAD = 0;
    AXES = [0; 3];
    DIGITAL = 0;
    WAIT_NEUTRAL = true;
}
fn pad_bits(p: [u32; 4], old: u32) -> u32 {
    let mut m = 0;
    for (mask, bit) in [
        (1, 8192),
        (2, 64),
        (4, 1),
        (8, 2),
        (16, 128),
        (32, 16384),
        (64, 1024),
        (128, 131072),
        (256, 16),
        (512, 256),
        (4096, 32),
        (8192, 512),
        (16384, 2048),
        (32768, 4096),
    ] {
        if p[1] & mask != 0 {
            m |= bit;
        }
    }
    let x = p[2] as i16 as i32;
    let y = (p[2] >> 16) as i16 as i32;
    for (bit, z) in [(1, -x), (2, x), (32768, y), (65536, -y)] {
        if z > if old & bit != 0 { 8200 } else { 11400 } {
            m |= bit;
        }
    }
    for (bit, z) in [(4, p[1] >> 24), (8, (p[1] >> 16) & 255)] {
        if z > if old & bit != 0 { 28 } else { 44 } {
            m |= bit;
        }
    }
    m
}
unsafe fn accept_pad(p: [u32; 4]) {
    let m = pad_bits(p, PAD);
    if WAIT_NEUTRAL {
        if m == 0
            && (p[2] as i16 as i32).abs() <= 8200
            && (p[1] >> 24) <= 28
            && ((p[1] >> 16) & 255) <= 28
        {
            WAIT_NEUTRAL = false;
        }
        return;
    }
    if m & !PAD != 0 {
        USING_PAD = true;
        TAPS |= m & !PAD;
    }
    let x = p[2] as i16 as i32;
    let sq = (x.abs() - 8200).clamp(0, 24567) * 1000 / 24567;
    let pedal = |v: u32| (v as i32 - 28).max(0) * 1000 / 227;
    AXES = [
        x.signum() * sq * (400 + sq * 6 / 10) / 1000,
        pedal(p[1] >> 24),
        pedal((p[1] >> 16) & 255),
    ];
    DIGITAL = pad_bits([0, p[1] & 0xffff, 0, 0], 0);
    if AXES != [0; 3] {
        USING_PAD = true;
    }
    PAD = m;
}
unsafe fn poll_pad() {
    let mut raw = [0; 4];
    if SLOT < 4 {
        if XInputGetState(SLOT, &mut raw) == 0 {
            accept_pad(raw);
            return;
        }
        SLOT = 4;
        PAD = 0;
        AXES = [0; 3];
        DIGITAL = 0;
        USING_PAD = false;
    }
    let now = GetTickCount64();
    if now < NEXT_SCAN {
        return;
    }
    NEXT_SCAN = now + 1000;
    for i in 0..4 {
        if XInputGetState(i, &mut raw) == 0 {
            SLOT = i;
            USING_PAD = true;
            accept_pad(raw);
            break;
        }
    }
}
unsafe fn tick() {
    game::device(USING_PAD);
    let analog_drive = game::accepts_axes();
    if analog_drive {
        game::analog(AXES[0], AXES[1], AXES[2]);
        game::step(HELD | DIGITAL | KEY_EDGES | ((PAD | TAPS) & !15), TAPS);
    } else {
        game::analog(0, 0, 0);
        game::step(HELD | PAD | TAPS, TAPS);
    }
    TAPS = 0;
    KEY_EDGES = 0;
}
