// Same 48 kHz stereo synthesizer as the PCP-OS build. The device owns
// submitted blocks until WHDR_DONE. Poll a four-block ring on the game thread.
#[repr(C)]
#[derive(Copy, Clone)]
struct Header {
    addr: usize,
    bytes: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: usize,
    reserved: usize,
}
const EMPTY: Header = Header {
    addr: 0,
    bytes: 0,
    recorded: 0,
    user: 0,
    flags: 0,
    loops: 0,
    next: 0,
    reserved: 0,
};
const HS: u32 = core::mem::size_of::<Header>() as u32;
static mut WAVE: usize = 0;
static mut HEADS: [Header; 4] = [EMPTY; 4];
static mut SAMPLES: [[i16; 2000]; 4] = [[0; 2000]; 4];
static mut CURRENT: usize = 0;
static mut PREPARED: usize = 0;
static mut SUBMITTED: u64 = 0;
static mut BUSY: [bool; 4] = [false; 4];
#[link(name = "winmm", kind = "raw-dylib")]
extern "system" {
    fn waveOutOpen(
        h: *mut usize,
        id: u32,
        fmt: *const u32,
        cb: usize,
        inst: usize,
        flags: u32,
    ) -> u32;
    fn waveOutClose(h: usize) -> u32;
    fn waveOutReset(h: usize) -> u32;
    fn waveOutPrepareHeader(h: usize, buf: *mut Header, n: u32) -> u32;
    fn waveOutUnprepareHeader(h: usize, buf: *mut Header, n: u32) -> u32;
    fn waveOutWrite(h: usize, buf: *mut Header, n: u32) -> u32;
    fn waveOutPause(h: usize) -> u32;
    fn waveOutRestart(h: usize) -> u32;
    fn timeBeginPeriod(ms: u32) -> u32;
    fn timeEndPeriod(ms: u32) -> u32;
}
unsafe fn close_wave() {
    if WAVE != 0 {
        waveOutReset(WAVE);
        for i in 0..PREPARED {
            waveOutUnprepareHeader(WAVE, &raw mut HEADS[i], HS);
        }
        waveOutClose(WAVE);
        WAVE = 0;
        PREPARED = 0;
    }
}
fn open(_name: &[u8], _mode: usize) -> isize {
    unsafe {
        let fmt = [0x20001u32, 48000, 192000, 0x00100004, 0];
        if waveOutOpen(&raw mut WAVE, u32::MAX, fmt.as_ptr(), 0, 0, 0) != 0 {
            WAVE = 0;
            return -1;
        }
        for i in 0..4 {
            HEADS[i].addr = (&raw mut SAMPLES[i]) as usize;
            HEADS[i].bytes = 4000;
            if waveOutPrepareHeader(WAVE, &raw mut HEADS[i], HS) != 0 {
                close_wave();
                return -1;
            }
            PREPARED += 1;
        }
        1
    }
}
unsafe fn can_write() -> bool {
    WAVE != 0
        && (!BUSY[CURRENT] || core::ptr::read_volatile(&raw const HEADS[CURRENT].flags) & 1 != 0)
}
fn ioctl(_fd: isize, _op: usize, addr: usize) -> isize {
    unsafe {
        if WAVE == 0 {
            return -1;
        }
        *(addr as *mut [u32; 5]) = [48000, 2, 16, if can_write() { 4000 } else { 0 }, 0];
        0
    }
}
fn call(_op: usize, _fd: usize, ptr: usize, n: usize, _: usize, _: usize, _: usize) -> isize {
    unsafe {
        if n != 4000 || !can_write() {
            return -1;
        }
        core::ptr::copy_nonoverlapping(
            ptr as *const u8,
            (&raw mut SAMPLES[CURRENT]).cast::<u8>(),
            n,
        );
        if waveOutWrite(WAVE, &raw mut HEADS[CURRENT], HS) != 0 {
            close_wave();
            return -1;
        }
        BUSY[CURRENT] = true;
        CURRENT = (CURRENT + 1) % 4;
        SUBMITTED += 1;
        n as isize
    }
}
