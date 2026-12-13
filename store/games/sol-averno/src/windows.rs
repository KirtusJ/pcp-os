#![no_std]
#![no_main]
#![allow(dead_code, static_mut_refs, unused_imports, non_snake_case)]
// Windows x64 host. All world simulation, geometry, synthesis and rendering
// are the same modules used by the UEFI/PCP-OS executable.
mod assets {
    pub static SINE: [i32; 1024] = include!("../data/wave.rs");
    #[inline]
    pub fn sin(n: i32) -> i32 {
        SINE[(n & 1023) as usize]
    }
}
mod art;
mod game;
mod raster;
mod sol_tiles;
include!("frame.inc.rs");
include!("win_input.inc.rs");
include!("win_sound.inc.rs");
fn log(_: &[u8]) {}
fn mark(_: usize) {}
fn metric(_: &[u8], _: i64) {}
#[repr(C)]
struct Class {
    style: u32,
    handler: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    cls: i32,
    extra: i32,
    instance: isize,
    icon: isize,
    cursor: isize,
    background: isize,
    menu: *const u8,
    name: *const u8,
}
#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleA(s: *const u8) -> isize;
    fn ExitProcess(n: u32) -> !;
    fn GetCommandLineW() -> *const u16;
    fn GetTickCount64() -> u64;
    fn QueryPerformanceCounter(t: *mut i64) -> i32;
    fn QueryPerformanceFrequency(t: *mut i64) -> i32;
    fn Sleep(ms: u32);
    fn CreateFileA(
        name: *const u8,
        access: u32,
        share: u32,
        sec: usize,
        disp: u32,
        attr: u32,
        tmpl: isize,
    ) -> isize;
    fn WriteFile(h: isize, p: *const u8, len: u32, out: *mut u32, ov: usize) -> i32;
    fn CloseHandle(h: isize) -> i32;
}
#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn SetProcessDPIAware() -> i32;
    fn RegisterClassA(w: *const Class) -> u16;
    fn DefWindowProcA(h: isize, msg: u32, w: usize, l: isize) -> isize;
    fn CreateWindowExA(
        ex: u32,
        c: *const u8,
        title: *const u8,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: isize,
        menu: isize,
        inst: isize,
        param: usize,
    ) -> isize;
    fn DestroyWindow(h: isize) -> i32;
    fn GetSystemMetrics(n: i32) -> i32;
    fn GetClientRect(h: isize, r: *mut [i32; 4]) -> i32;
    fn GetWindowRect(h: isize, r: *mut [i32; 4]) -> i32;
    fn AdjustWindowRect(r: *mut [i32; 4], style: u32, menu: i32) -> i32;
    fn SetWindowLongA(h: isize, index: i32, v: i32) -> i32;
    fn SetWindowPos(
        h: isize,
        insert: isize,
        x: i32,
        y: i32,
        w: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn MonitorFromWindow(h: isize, flags: u32) -> isize;
    fn GetMonitorInfoA(monitor: isize, info: *mut [i32; 10]) -> i32;
    fn GetDC(h: isize) -> isize;
    fn ReleaseDC(h: isize, d: isize) -> i32;
    fn LoadCursorA(inst: isize, name: *const u8) -> isize;
    fn LoadIconA(inst: isize, name: *const u8) -> isize;
    fn PeekMessageA(msg: *mut [usize; 8], hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageA(msg: *const [usize; 8]) -> isize;
    fn SendMessageA(h: isize, msg: u32, w: usize, l: isize) -> isize;
    fn ShowWindow(h: isize, how: i32) -> i32;
    fn GetForegroundWindow() -> isize;
    fn IsIconic(h: isize) -> i32;
    fn SetCursor(cur: isize) -> isize;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn StretchDIBits(
        dc: isize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        p: *const u32,
        info: *const u32,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn PatBlt(dc: isize, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
    fn SetStretchBltMode(dc: isize, mode: i32) -> i32;
    fn SetBrushOrgEx(dc: isize, x: i32, y: i32, old: usize) -> i32;
}
#[link(name = "msvcrt", kind = "raw-dylib")]
extern "C" {
    fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
    fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8;
    fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
    fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
}
static mut QUIT: bool = false;
static mut TOGGLE: bool = false;
static mut RESTORE: [i32; 4] = [0; 4];
static mut FULL: bool = false;
static mut READY: bool = false;
static mut COLOR: [u32; 960 * 540] = [0; 960 * 540];
static mut DEPTH: [i32; 960 * 540] = [0; 960 * 540];
static mut SCREEN: [u32; 1920 * 1080] = [0; 1920 * 1080];
const STYLE: u32 = 0x00cf0000;
unsafe fn flip(h: isize) {
    let mut info = [0; 10];
    info[0] = 40;
    if GetMonitorInfoA(MonitorFromWindow(h, 2), &mut info) == 0 {
        return;
    }
    if !FULL && GetWindowRect(h, &raw mut RESTORE) == 0 {
        return;
    }
    FULL = !FULL;
    let [x, y, r, b] = if FULL {
        [info[1], info[2], info[3], info[4]]
    } else {
        RESTORE
    };
    SetWindowLongA(
        h,
        -16,
        (0x10000000u32 | if FULL { 0x80000000 } else { STYLE }) as i32,
    );
    SetWindowPos(h, 0, x, y, r - x, b - y, 0x24);
}
unsafe extern "system" fn proc(h: isize, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        16 | 2 => {
            QUIT = true;
            0
        }
        8 => {
            release_controls();
            0
        }
        0x100 | 0x101 => {
            keyboard(w, msg == 0x100);
            0
        }
        0x20 if (l & 65535) == 1 => {
            SetCursor(0);
            1
        }
        20 => 1,
        _ => DefWindowProcA(h, msg, w, l),
    }
}
unsafe fn window() -> isize {
    SetProcessDPIAware();
    let module = GetModuleHandleA(core::ptr::null());
    let class = Class {
        style: 3,
        handler: proc,
        cls: 0,
        extra: 0,
        instance: module,
        icon: LoadIconA(module, 1 as *const u8),
        cursor: LoadCursorA(0, 32512 as *const u8),
        background: 0,
        menu: core::ptr::null(),
        name: b"SolAvernoHost\0".as_ptr(),
    };
    if RegisterClassA(&class) == 0 {
        return 0;
    }
    let (x, y) = (GetSystemMetrics(0), GetSystemMetrics(1));
    let unit = ((x - 72) / 16).min((y - 136) / 9).clamp(24, 120);
    let mut rect = [0, 0, unit * 16, unit * 9];
    AdjustWindowRect(&mut rect, STYLE, 0);
    let (w, t) = (rect[2] - rect[0], rect[3] - rect[1]);
    CreateWindowExA(
        0,
        class.name,
        b"Sol Averno\0".as_ptr(),
        STYLE,
        (x - w) / 2,
        (y - t) / 2,
        w,
        t,
        0,
        0,
        module,
        0,
    )
}
unsafe fn messages() {
    let mut msg = [0; 8];
    while PeekMessageA(&mut msg, 0, 0, 0, 1) != 0 {
        DispatchMessageA(&msg);
    }
}
fn bounds(w: i32, h: i32) -> [i32; 4] {
    let rw = w.min(h * 16 / 9);
    let rh = h.min(w * 9 / 16);
    [(w - rw) / 2, (h - rh) / 2, rw, rh]
}
unsafe fn blit(h: isize) -> bool {
    let mut r = [0; 4];
    if GetClientRect(h, &mut r) == 0 {
        return false;
    }
    let (w, t) = (r[2], r[3]);
    let [x, y, rw, rh] = bounds(w, t);
    if rw < 1 || rh < 1 {
        return false;
    }
    let dc = GetDC(h);
    if dc == 0 {
        return false;
    }
    if w > rw {
        PatBlt(dc, 0, 0, x, t, 0x42);
        PatBlt(dc, x + rw, 0, w - x - rw, t, 0x42);
    }
    if t > rh {
        PatBlt(dc, 0, 0, w, y, 0x42);
        PatBlt(dc, 0, y + rh, w, t - y - rh, 0x42);
    }
    let mut bi = [0u32; 11];
    bi[0] = 40;
    bi[1] = 1920;
    bi[2] = (-1080i32) as u32;
    bi[3] = 1 | (32 << 16);
    if rw != 1920 || rh != 1080 {
        SetStretchBltMode(dc, 4);
        SetBrushOrgEx(dc, 0, 0, 0);
    }
    let rows = StretchDIBits(
        dc,
        x,
        y,
        rw,
        rh,
        0,
        0,
        1920,
        1080,
        SCREEN.as_ptr(),
        bi.as_ptr(),
        0,
        0xcc0020,
    );
    ReleaseDC(h, dc);
    rows != 0 && rows != -1
}
unsafe fn compose(m: &mut game::motor::Motor) {
    game::render(&mut COLOR, &mut DEPTH, m);
    present(&COLOR, &mut SCREEN);
    if !game::panel() {
        raster::detail(&COLOR, &mut SCREEN);
    }
    if TESTING {
        CAP_EXIT = art::queued(b"Get out");
        CAP_ENTRY = art::queued(b"Get in");
        CAP_PAD = art::queued(b"Y   Get in");
        CAP_SETTINGS = art::queued(b"Exit at low speed / enter");
    }
    art::flush(&mut SCREEN);
    READY = true;
}

unsafe fn clock() -> i64 {
    let mut n = 0;
    QueryPerformanceCounter(&mut n);
    n
}
unsafe fn interactive(h: isize, m: &mut game::motor::Motor) -> u32 {
    let mut freq = 0;
    if QueryPerformanceFrequency(&mut freq) == 0 {
        return 15;
    }
    compose(m);
    if !TESTING {
        ShowWindow(h, 5);
    }
    let mut test_tick = 0;
    if TESTING {
        SendMessageA(h, 0x100, 13, 0);
        SendMessageA(h, 0x101, 13, 0);
    }
    blit(h);
    let mut last = clock();
    let mut accum = 0i64;
    let mut suspended = false;
    while !QUIT {
        messages();
        if QUIT {
            break;
        }
        if TOGGLE {
            TOGGLE = false;
            flip(h);
        }
        if !TESTING && (GetForegroundWindow() != h || IsIconic(h) != 0) {
            if !suspended {
                release_controls();
                if WAVE != 0 {
                    waveOutPause(WAVE);
                }
                suspended = true;
            }
            Sleep(25);
            last = clock();
            accum = 0;
            continue;
        }
        if suspended {
            if WAVE != 0 {
                waveOutRestart(WAVE);
            }
            suspended = false;
            last = clock();
        }
        if !TESTING {
            poll_pad();
        }
        m.pump();
        let now = clock();
        accum += (now - last).clamp(0, freq / 5) * 30;
        last = now;
        if accum < freq {
            Sleep(1);
            continue;
        }
        while accum >= freq {
            tick();
            if TESTING {
                test_tick += 1;
                match test_tick {
                    1 => {
                        if game::telemetry()[0] != 1 {
                            return 42;
                        }
                        SendMessageA(h, 0x100, 87, 0);
                    }
                    55 => {
                        if !(30..=36).contains(&game::telemetry()[1]) {
                            return 43;
                        }
                        SendMessageA(h, 0x101, 87, 0);
                        SendMessageA(h, 0x100, 80, 0);
                    }
                    58 => {
                        if game::telemetry()[0] != 2 {
                            return 44;
                        }
                        SendMessageA(h, 0x101, 80, 0);
                    }
                    65 => {
                        SendMessageA(h, 0x100, 27, 0);
                        break;
                    }
                    _ => {}
                }
            }
            accum -= freq;
        }
        compose(m);
        if !blit(h) && TESTING {
            return 45;
        }
    }
    if TESTING && test_tick != 65 {
        return 46;
    }
    0
}
unsafe fn option(t: &[u8]) -> bool {
    let mut p = GetCommandLineW();
    let mut len = 0;
    while *p.add(len) != 0 {
        len += 1;
    }
    if len <= t.len() {
        return false;
    }
    p = p.add(len - t.len());
    *p.sub(1) == 32 && t.iter().enumerate().all(|(i, c)| *p.add(i) == *c as u16)
}
unsafe fn capture(name: &[u8]) -> bool {
    let f = CreateFileA(name.as_ptr(), 0x40000000, 0, 0, 1, 0x80, 0);
    if f == -1 {
        return false;
    }
    let mut written = 0;
    let bytes = (SCREEN.len() * 4) as u32;
    let ok = WriteFile(f, SCREEN.as_ptr().cast(), bytes, &mut written, 0) != 0 && written == bytes;
    CloseHandle(f);
    ok
}
unsafe fn tap(h: isize, key: usize) {
    SendMessageA(h, 0x100, key, 0);
    SendMessageA(h, 0x101, key, 0);
    tick();
}
unsafe fn test_pad(buttons: u32) {
    accept_pad([1, buttons, 0, 0]);
    accept_pad([2, 0, 0, 0]);
    tick();
}
unsafe fn check(h: isize, m: &mut game::motor::Motor, save: bool, need_audio: bool) -> u32 {
    if bounds(1600, 1200) != [0, 150, 1600, 900] || bounds(2560, 1080) != [320, 0, 1920, 1080] {
        return 21;
    }
    compose(m);
    if !blit(h) {
        return 22;
    }
    if need_audio && (WAVE == 0 || SUBMITTED == 0) {
        return 23;
    }
    if pad_bits([0, 0xff000010, 0x60008000, 0], 0) != 128 + 1 + 4 + 32768 {
        return 24;
    }
    if pad_bits([0, 0x00210000, 9000, 0], 2 | 8) != 2 | 8
        || pad_bits([0, 0x00210000, 9000, 0], 0) != 0
    {
        return 25;
    }
    SendMessageA(h, 0x100, 65, 0);
    SendMessageA(h, 0x100, 37, 0);
    SendMessageA(h, 0x101, 37, 0);
    if HELD != 1 {
        return 26;
    }
    SendMessageA(h, 8, 0, 0);
    if HELD | TAPS | PAD != 0 {
        return 27;
    }
    accept_pad([0, 32u32 << 24, 0, 0]);
    if !WAIT_NEUTRAL {
        return 52;
    }
    accept_pad([0; 4]);
    accept_pad([0, 128u32 << 24, 16384, 0]);
    if !(AXES[0] > 0 && AXES[0] < 1000 && AXES[1] > 0 && AXES[1] < 1000) {
        return 53;
    }
    accept_pad([0, 255u32 << 24, 32767, 0]);
    if AXES != [1000, 1000, 0] {
        return 54;
    }
    accept_pad([0; 4]);
    USING_PAD = false;
    TAPS = 0;
    tap(h, 72);
    compose(m);
    if !game::panel() || !CAP_SETTINGS {
        return 28;
    }
    tap(h, 72);
    tap(h, 13);
    compose(m);
    if game::telemetry()[0] != 1 || CAP_EXIT || CAP_ENTRY {
        return 29;
    }
    if save && !capture(b"Stopped.bgra\0") {
        return 30;
    }
    tap(h, 77);
    if !game::panel() {
        return 45;
    }
    tap(h, 69);
    compose(m);
    if save && !capture(b"Map.bgra\0") {
        return 46;
    }
    tap(h, 13);
    if game::panel() {
        return 47;
    }
    tap(h, 71);
    compose(m);
    if save && !capture(b"Foot.bgra\0") {
        return 48;
    }
    if !CAP_ENTRY || USING_PAD {
        return 31;
    }
    test_pad(32768);
    compose(m);
    if CAP_ENTRY || CAP_EXIT || !USING_PAD {
        return 32;
    }
    test_pad(32768);
    compose(m);
    if !CAP_ENTRY || !CAP_PAD {
        return 33;
    }
    test_pad(32768);
    compose(m);
    if CAP_ENTRY || CAP_EXIT {
        return 34;
    }
    test_pad(128);
    if !game::panel() {
        return 51;
    }
    test_pad(256);
    test_pad(4096);
    if game::panel() {
        return 52;
    }
    test_pad(32);
    compose(m);
    if !CAP_SETTINGS || !game::panel() {
        return 35;
    }
    test_pad(32);
    if save {
        for i in 1..=19 {
            game::plate(i);
            compose(m);
            let mut file = *b"World1.bgra\0";
            file[5] = b"0123456789ABCDEFGHIJ"[i];
            if !capture(&file) {
                return 49;
            }
        }
    }
    game::init();
    game::step(0, 2);
    game::step(0, 2);
    game::step(0, 2);
    game::step(0, 32);
    for n in 1..=180 {
        messages();
        if QUIT {
            return 36;
        }
        route_step(n);
        compose(m);
        if n % 30 == 0 && !blit(h) {
            return 37;
        }
        if CAP_EXIT {
            return 38;
        }
    }
    game::step(0, 128);
    compose(m);
    if game::telemetry()[0] != 2 || game::telemetry()[2] != 0 || game::telemetry()[3] != 0 {
        return 39;
    }
    if save && !capture(b"Tape.bgra\0") {
        return 40;
    }
    SendMessageA(h, 16, 0, 0);
    if !QUIT {
        return 41;
    }
    0
}
static mut CAP_EXIT: bool = false;
static mut CAP_ENTRY: bool = false;
static mut CAP_PAD: bool = false;
static mut CAP_SETTINGS: bool = false;
static mut TESTING: bool = false;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(9) }
}
#[no_mangle]
pub extern "system" fn sol_main() -> ! {
    unsafe {
        let save = option(b"--capture");
        let audio = option(b"--check-audio");
        let live = option(b"--check-loop");
        TESTING = save || audio || live || option(b"--check");
        let h = window();
        if h == 0 {
            ExitProcess(11);
        }
        art::boot();
        let test = game::selftest();
        if test != 0 {
            ExitProcess(1000 + test as u32);
        }
        game::init();
        let mut m = game::motor::Motor::start();
        if TESTING && WAVE != 0 {
            waveOutPause(WAVE);
        }
        let timed = timeBeginPeriod(1) == 0;
        let rc = if TESTING && !live {
            check(h, &mut m, save, audio)
        } else {
            interactive(h, &mut m)
        };
        close_wave();
        if timed {
            timeEndPeriod(1);
        }
        DestroyWindow(h);
        ExitProcess(rc)
    }
}

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn __chkstk();
}
#[link(name = "msvcrt", kind = "raw-dylib")]
extern "C" {
    fn __CxxFrameHandler3();
}
#[no_mangle]
pub static _fltused: i32 = 0;
