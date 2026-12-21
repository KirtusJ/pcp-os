//! State shared between the freestanding terminal and its host tests.
pub const WIDTH: usize = 92;
pub const DRAFT: usize = 3 * WIDTH;
pub const PAGE: usize = 17;
/// A line in one immutable record. Byte ranges exclude LF and are half-open.
/// Visual rows are used only to show the selection on this terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub record: u64,
    pub line: usize,
    pub total: usize,
    pub start: usize,
    pub end: usize,
    pub scalar: usize,
    pub top: usize,
    pub bottom: usize,
}
#[derive(Clone)]
pub struct Focus {
    pub tip: u64,
    pub selected: u64,
    pub first: usize,
    pub lines: usize,
    pub follow: bool,
    pub buf: [u8; DRAFT],
    pub used: usize,
    pub target: u64,
    pub mark: Option<Mark>,
}
impl Focus {
    pub fn new(n: u64) -> Self {
        Self {
            tip: n,
            selected: n,
            first: 0,
            lines: 0,
            follow: true,
            buf: [0; DRAFT],
            used: 0,
            target: 0,
            mark: None,
        }
    }
    pub fn move_to(&mut self, i: u64) {
        let min = u64::from(self.tip > 0);
        self.mark = None;
        self.selected = i.clamp(min, self.tip);
        self.first = 0;
        self.follow = self.selected == self.tip;
    }
    pub fn latest(&mut self, new_tip: u64) -> bool {
        if new_tip <= self.tip {
            return false;
        }
        self.tip = new_tip;
        if self.follow
            && self.used == 0
            && self.target == 0
            && self.first == 0
            && self.mark.is_none()
        {
            self.move_to(new_tip)
        } else {
            self.follow = false
        }
        true
    }
    pub fn page(&mut self, down: bool) {
        self.mark = None;
        self.first = if down {
            (self.first + PAGE).min(self.lines.saturating_sub(1) / PAGE * PAGE)
        } else {
            self.first.saturating_sub(PAGE)
        };
        self.follow = false;
    }
    pub fn reply(&mut self) {
        self.target = if self.target == 0 { self.selected } else { 0 }
    }
    pub fn pop(&mut self) {
        self.used = self.used.saturating_sub(1)
    }
    pub fn add(&mut self, x: u8) {
        if self.used < DRAFT && (32..127).contains(&x) {
            self.buf[self.used] = x;
            self.used += 1;
        }
    }
    pub fn sent(&mut self, n: u64) {
        self.used = 0;
        self.target = 0;
        self.tip = self.tip.max(n);
        self.move_to(n)
    }
}
pub fn ascii(k: usize, shift: bool) -> Option<u8> {
    let row: &[u8] = match k {
        2..=13 => {
            if shift {
                b"!@#$%^&*()_+"
            } else {
                b"1234567890-="
            }
        }
        16..=27 => {
            if shift {
                b"QWERTYUIOP{}"
            } else {
                b"qwertyuiop[]"
            }
        }
        30..=41 => {
            if shift {
                b"ASDFGHJKL:\"~"
            } else {
                b"asdfghjkl;'`"
            }
        }
        43..=53 => {
            if shift {
                b"|ZXCVBNM<>?"
            } else {
                b"\\zxcvbnm,./"
            }
        }
        57 => return Some(b' '),
        _ => return None,
    };
    let start = match k {
        2..=13 => 2,
        16..=27 => 16,
        30..=41 => 30,
        _ => 43,
    };
    row.get(k - start).copied()
}

/// Preserve printable ASCII, escape backslash and non-ASCII scalars, and
/// keep an escape together on the same visual row. A literal '?' stays '?'.
pub fn rows(data: &str, mut draw: impl FnMut(usize, &[u8])) -> usize {
    let mut n = 0;
    let mut line = [0u8; WIDTH];
    let mut used = 0;
    for c in data.chars() {
        if c == '\n' {
            draw(n, &line[..used]);
            used = 0;
            n += 1;
            continue;
        }
        let mut piece = [0u8; 10];
        let size = match c {
            '\\' => {
                piece[..2].copy_from_slice(b"\\\\");
                2
            }
            '\t' => {
                piece[..2].copy_from_slice(b"\\t");
                2
            }
            ' '..='~' => {
                piece[0] = c as u8;
                1
            }
            _ => {
                let mut len = 0;
                for ch in c.escape_unicode() {
                    piece[len] = ch as u8;
                    len += 1
                }
                len
            }
        };
        if used + size > WIDTH {
            let split = line[..used]
                .iter()
                .rposition(|x| *x == b' ')
                .map_or(used, |i| i + 1);
            let split = if split >= WIDTH / 2 { split } else { used };
            draw(n, &line[..split]);
            n += 1;
            for i in split..used {
                line[i - split] = line[i];
            }
            used -= split;
        }
        line[used..used + size].copy_from_slice(&piece[..size]);
        used += size;
    }
    if used != 0 || n == 0 {
        draw(n, &line[..used]);
        n += 1
    }
    n
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn draft_pinned() {
        let mut view = Focus::new(65);
        view.move_to(4);
        view.reply();
        for c in b"alpha" {
            view.add(*c)
        }
        view.move_to(65);
        assert!(view.latest(66));
        assert_eq!(view.selected, 65);
        assert_eq!(view.target, 4);
        assert_eq!(&view.buf[..view.used], b"alpha");
        assert!(!view.follow);
        view.sent(67);
        assert!(view.follow);
        assert_eq!(view.target, 0);
        assert!(view.latest(68));
        assert_eq!(view.selected, 68);
    }
    #[test]
    fn scroll_holds() {
        let mut view = Focus::new(80);
        view.lines = PAGE + 3;
        view.page(true);
        view.latest(81);
        assert_eq!(view.selected, 80);
        assert_eq!(view.first, PAGE);
        view.page(false);
        assert_eq!(view.first, 0);
        view.pop();
        for _ in 0..400 {
            view.add(b'a')
        }
        assert_eq!(view.used, DRAFT);
        for i in 0..128 {
            for shift in [false, true] {
                let _ = ascii(i, shift);
            }
        }
    }
    #[test]
    fn literal_vs_escaped() {
        let s = format!("{}≤ ? \\u{{2264}} {}", "a".repeat(WIDTH - 2), '\u{10ffff}');
        let mut lines = Vec::new();
        rows(&s, |_, b| lines.push(b.to_vec()));
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1], br"\u{2264} ? \\u{2264} \u{10ffff}");
    }
    #[test]
    fn unicode_and_wrap() {
        let mut lines = Vec::new();
        let n = rows(
            &format!(
                "{}\n\nabcπτ\tz\n{}",
                "a".repeat(WIDTH),
                "b".repeat(WIDTH + 1)
            ),
            |_, line| lines.push(line.to_vec()),
        );
        assert_eq!(n, 5);
        assert!(lines[1].is_empty());
        assert_eq!(&lines[2], br"abc\u{3c0}\u{3c4}\tz");
        assert_eq!(&lines[4], b"b");
    }
}
