// PCP-OS /dev/audio. Small, procedural stereo mix. No external sound assets.
pub struct Motor {
    fd: isize,
    phase: u32,
    sweep: u32,
    rng: u32,
    last: [i32; 4],
    impacts: i32,
    shot: i32,
    bump: i32,
    rpm: i32,
    level: i32,
}
impl Motor {
    pub fn start() -> Self {
        let mut fd = crate::open(b"/dev/audio\0", 1);
        let mut d = [0u32; 5];
        if fd < 0
            || crate::ioctl(fd, 0x5011, d.as_mut_ptr() as usize) != 0
            || d[..3] != [48000, 2, 16]
        {
            fd = -1;
        } else {
            crate::log(b"SOUND PCM 48000\n");
        }
        Self {
            fd,
            phase: 0,
            sweep: 0,
            rng: 42,
            last: [0; 4],
            impacts: 0,
            shot: 0,
            bump: 0,
            rpm: 48,
            level: 0,
        }
    }
    pub fn pump(&mut self) {
        if self.fd < 0 {
            return;
        }
        let mut d = [0u32; 5];
        if crate::ioctl(self.fd, 0x5011, d.as_mut_ptr() as usize) != 0 {
            return;
        }
        if self.phase == 0 && self.rng == 42 {
            crate::metric(b"SOL AUDIO FREE BYTES ", d[3] as i64);
            crate::metric(b" queued ", d[4] as i64);
            crate::log(b"\n");
        }
        let n = 4000usize
            .saturating_sub(d[4] as usize / 4)
            .min(d[3] as usize / 4);
        if n == 0 {
            return;
        }
        let mut buf = [0i16; 8000];
        let a = super::street_status();
        let w = unsafe { &*(&raw const super::WORLD) };
        if a[0] > self.last[0] {
            self.shot = 8800;
        }
        if (1..4).any(|i| a[i] > self.last[i]) {
            self.bump = 5600;
        }
        if w.collisions > self.impacts || a[2] > self.last[2] {
            self.bump = (2200 + w.shake_ticks * 340).clamp(2200, 7400);
        }
        self.impacts = w.collisions;
        self.last = a;
        let playing = w.mode == super::world::MODE_DRIVING && !w.street.mob.foot && !w.settings;
        let km = w.player.speed_kmh();
        let pitch = if playing {
            (w.city.car.rpm / 25).clamp(34, 320)
        } else {
            48
        };
        let goal = if playing { 44 + km / 9 } else { 0 };
        let sin = |t: u32| crate::assets::sin((t >> 22) as i32);
        for pair in buf[..2 * n].chunks_exact_mut(2) {
            self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
            if self.rng & 63 == 0 {
                self.rpm += (pitch - self.rpm).signum();
            }
            if self.rng & 15 == 0 {
                self.level += (goal - self.level).signum();
            }
            let noise = (self.rng >> 16) as i32 - 32768;
            self.phase = self.phase.wrapping_add(self.rpm as u32 * 89478);
            let v = self.phase;
            let engine = sin(v)
                + sin(v.wrapping_mul(2)) / 3
                + sin(v.wrapping_mul(5)) / 7
                + sin(v.wrapping_mul(8)) / 12;
            let mut sample = engine * self.level / 650 + noise * km * self.level / 3_000_000;
            if playing && (w.player.drifting || (w.city.car.lock && km > 9)) {
                sample += noise / 50;
            }
            if self.shot > 0 {
                self.sweep = self
                    .sweep
                    .wrapping_add((135 + self.shot as u32 / 14) * 89478);
                sample += (sin(self.sweep) + noise / 3) * self.shot / 42000;
                self.shot -= 1;
            }
            if self.bump > 0 {
                sample += (noise + sin(v)) * self.bump / 48000;
                self.bump -= 1;
            }
            if w.mode == super::world::MODE_FAIL && w.player.hull == 0 && w.tick < 48 {
                let t = w.tick as i32;
                self.sweep = self
                    .sweep
                    .wrapping_add((51 + (13 - t).max(0).pow(2) as u32) * 89478);
                sample += (sin(self.sweep) + sin(self.sweep.wrapping_mul(3)) / 3) * (48 - t) / 145;
            }
            let y = sample.clamp(-16000, 16000) as i16;
            pair[0] = y;
            pair[1] = y;
        }
        if crate::call(1, self.fd as usize, buf.as_ptr() as usize, n * 4, 0, 0, 0)
            != (n * 4) as isize
        {
            crate::log(b"SOUND SHORT WRITE\n");
            self.fd = -1;
        }
    }
}
