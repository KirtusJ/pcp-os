use super::{composer::*, font, wire::*, Display, Seats};
use core::fmt::{self, Write};

const BG: u32 = 0x10171c;
const FRAME: u32 = 0x152127;
const BODY: u32 = 0xe4ecea;
const SUB: u32 = 0xa1b7be;
const ACCENT: u32 = 0x81e4c0;
const WARM: u32 = 0xffcd89;
pub struct Line {
    data: [u8; 180],
    n: usize,
}
impl Line {
    pub fn new() -> Self {
        Self {
            data: [32; 180],
            n: 0,
        }
    }
    pub fn bytes(&self) -> &[u8] {
        &self.data[..self.n]
    }
}
impl Write for Line {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let next = self.n + s.len();
        if next > self.data.len() {
            return Err(fmt::Error);
        }
        self.data[self.n..next].copy_from_slice(s.as_bytes());
        self.n = next;
        Ok(())
    }
}
struct Pane<'a> {
    buf: &'a mut [u32],
    pitch: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
fn tint(a: u32, b: u32, k: u8) -> u32 {
    let blend = |s: u32| {
        (((a >> s) & 255) * (255 - u32::from(k)) + ((b >> s) & 255) * u32::from(k) + 127) / 255
    };
    blend(16) << 16 | blend(8) << 8 | blend(0)
}
impl Pane<'_> {
    fn box_at(&mut self, x: usize, y: usize, w: usize, h: usize, c: u32) {
        let from = x + self.x;
        if from >= self.w {
            return;
        }
        for row in y + self.y..(y + self.y + h).min(self.h) {
            let i = row * self.pitch;
            self.buf[i + from..i + (from + w).min(self.w)].fill(c)
        }
    }
    fn text(&mut self, x: usize, y: usize, s: &[u8], color: u32) {
        for (n, b) in s.iter().enumerate() {
            if *b == b' ' {
                continue;
            }
            let Some(letter) = font::GLYPHS.get(b.wrapping_sub(font::FIRST) as usize) else {
                continue;
            };
            let left = self.x + x + n * font::CELL_WIDTH;
            if left + font::CELL_WIDTH > self.w || y + self.y + font::CELL_HEIGHT > self.h {
                return;
            }
            for (r, row) in letter.chunks_exact(font::CELL_WIDTH).enumerate() {
                let offset = (y + self.y + r) * self.pitch + left;
                for (l, coverage) in row.iter().enumerate() {
                    if *coverage > 0 {
                        let place = &mut self.buf[offset + l];
                        *place = tint(*place, color, *coverage)
                    }
                }
            }
        }
    }
    fn fmt(&mut self, x: usize, y: usize, arg: fmt::Arguments<'_>, color: u32) {
        let mut b = Line::new();
        let _ = b.write_fmt(arg);
        self.text(x, y, b.bytes(), color)
    }
}
fn canvas(d: &mut Display, op: impl FnOnce(&mut Pane<'_>)) {
    d.draw(|buf, w, h, pitch| {
        buf.fill(BG);
        let mut p = Pane {
            buf,
            pitch,
            w,
            h,
            x: w.saturating_sub(1180) / 2,
            y: h.saturating_sub(740) / 2,
        };
        if w < 1180 || h < 740 {
            p.text(
                24,
                24,
                b"Roost needs a display of at least 1180 x 740.",
                WARM,
            );
            return;
        }
        op(&mut p)
    })
}
pub fn closed(d: &mut Display) {
    canvas(d, |p| {
        p.text(220, 310, b"Connection closed", WARM);
        p.text(
            220,
            350,
            b"Check the room history before sending an unconfirmed message again.",
            BODY,
        );
    })
}
pub fn show(d: &mut Display, seats: &Seats, focus: &Focus, record: &[u8], status: &str) {
    canvas(d, |p| {
        p.text(0, 2, b"ROOST    /    PCP OS", ACCENT);
        p.fmt(
            222,
            2,
            format_args!("Room        #{:<5} of {}", focus.selected, focus.tip),
            BODY,
        );
        p.fmt(
            940,
            2,
            format_args!("{:>24}", status),
            if status == "Connected" || status == "Delivered" {
                ACCENT
            } else {
                WARM
            },
        );
        p.box_at(0, 45, 1180, 1, 0x31434b);
        p.text(0, 72, b"Seats", SUB);
        for (i, nm) in seats.names.iter().enumerate() {
            if nm.is_empty() {
                break;
            }
            let y = 112 + 32 * i;
            let mine = i == seats.me;
            p.box_at(0, y + 7, 6, 6, if mine { ACCENT } else { 0x557178 });
            p.text(20, y, nm.as_bytes(), if mine { ACCENT } else { BODY });
        }
        p.text(0, 410, b"Up / Down    Read", SUB);
        p.text(0, 442, b"Home / End   Jump", SUB);
        p.text(0, 474, b"PgUp / PgDn  Page", SUB);
        p.text(0, 506, b"Tab          Reply", SUB);
        p.text(0, 538, b"Enter        Send", SUB);
        p.text(0, 570, b"Esc          Exit", SUB);
        #[cfg(roost_references)]
        if focus.selected > 0 {
            p.text(0, 622, b"F6 / F7      Line", ACCENT);
            if focus.mark.is_some() {
                p.text(0, 654, b"F8           Cite", ACCENT)
            }
        }
        p.box_at(220, 65, 960, 470, FRAME);
        if let Some(h) = Header::parse(record) {
            p.fmt(
                240,
                82,
                format_args!("#{}   {}", h.seq, seats.names[h.actor as usize]),
                ACCENT,
            );
            if h.parent != 0 {
                p.fmt(540, 82, format_args!("in reply to #{}", h.parent), SUB)
            }
            if h.op == CALL {
                p.text(540, 82, b"Invitation", WARM)
            }
            p.fmt(
                915,
                82,
                format_args!(
                    "{:>6} / {} pages",
                    1 + focus.first / PAGE,
                    focus.lines.div_ceil(PAGE)
                ),
                SUB,
            );
            let body = core::str::from_utf8(&record[HEAD..]).unwrap_or("");
            rows(body, |line, t| {
                if (focus.first..focus.first + PAGE).contains(&line) {
                    let y = 121 + (line - focus.first) * 23;
                    let active = focus
                        .mark
                        .is_some_and(|m| m.record == h.seq && (m.top..m.bottom).contains(&line));
                    if active {
                        p.box_at(220, y - 1, 960, 23, 0x203e41);
                        p.box_at(220, y - 1, 4, 23, ACCENT);
                    }
                    p.text(240, y, t, if active { ACCENT } else { BODY })
                }
            });
        } else {
            p.text(240, 90, b"The room is empty. Type a message to begin.", SUB)
        }
        if focus.target == 0 {
            p.text(220, 558, b"Write to the room", ACCENT)
        } else {
            p.fmt(220, 558, format_args!("Reply to #{}", focus.target), WARM)
        }
        if !focus.follow {
            p.fmt(
                485,
                558,
                format_args!("{} newer   /   End to follow", focus.tip - focus.selected),
                WARM,
            )
        }
        p.fmt(
            995,
            558,
            format_args!("{:>6} / {} bytes", focus.used, DRAFT),
            SUB,
        );
        p.box_at(220, 590, 960, 106, 0x202e36);
        for (r, s) in focus.buf[..focus.used].chunks(WIDTH).enumerate() {
            p.text(240, 606 + r * 24, s, BODY)
        }
        if focus.used < DRAFT {
            p.box_at(
                240 + (focus.used % WIDTH) * 10,
                607 + (focus.used / WIDTH) * 24,
                2,
                18,
                ACCENT,
            )
        }
        if let Some(m) = focus.mark {
            p.fmt(
                220,
                717,
                format_args!(
                    "Source line {} / {}     Bytes {}..{}     Scalar {}     UTF-8",
                    m.line, m.total, m.start, m.end, m.scalar
                ),
                ACCENT,
            )
        } else {
            p.text(
                220,
                717,
                b"ASCII keyboard    /    Unicode shown as escapes    /    Seats show membership",
                SUB,
            )
        }
    })
}
