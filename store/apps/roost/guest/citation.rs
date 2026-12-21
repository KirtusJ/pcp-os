//! Build-time optional. Byte offsets are relative to the original body.
//! Run only on a complete message that passed link and room validation.
#![forbid(unsafe_code)]
use crate::{
    composer::{rows, Focus, Mark, DRAFT, PAGE},
    link::PART,
    wire::{HEAD, MAX},
};
use core::fmt::{self, Write};
use emperor_linked::{Abi, Aligned, Binding, Layout, Observation};
use splendida::{events::Audit, fold::Table, packed};

const LF: &[u8] = b"FT01\0\x09\0\0\x0a\0\x01\xff\0\0";
const UTF: &[u8] = include_bytes!(env!("ROOST_SCALAR_POLICY"));

fn bind<'a>(policy: &'static [u8], store: &'a mut Aligned<1024>) -> Option<Binding<'a>> {
    let rows = packed::derive(packed::Layout::P32, policy).ok()?;
    store.0.copy_from_slice(rows.as_bytes());
    Binding::check(Layout::P32, Abi::SystemV, policy, &store.0).ok()
}

// Walk the original application partitions of a completed RLT1 record.
// The room header consumes space only in the first piece. Never feed
// lengths from a device descriptor or a wire field to native code.
fn scan(b: Binding<'_>, text: &[u8], ordinal: usize, width: usize) -> Option<Observation> {
    let table = Table::parse(b.evidence().policy()).ok()?;
    let mut verify = Audit::start(&table, ordinal as u64);
    let mut cursor = b.query(ordinal as u64);
    let first = width.checked_sub(HEAD)?.min(text.len());
    let (head, tail) = text.split_at(first);
    for data in core::iter::once(head).chain(tail.chunks(width)) {
        let current = cursor.push(data).ok()?;
        verify.verify(data, current).ok()?;
    }
    Some(verify.accepted())
}

#[derive(Clone, Copy)]
pub enum Direction {
    Previous,
    Next,
}

fn locate(text: &str, id: u64, old: Option<Mark>, dir: Direction) -> Option<Mark> {
    let data = text.as_bytes();
    if id == 0 || data.is_empty() || data.len() > MAX - HEAD {
        return None;
    }
    let mut blank = Aligned([0; 1024]);
    let lf = bind(LF, &mut blank)?;
    let n = usize::try_from(scan(lf, data, usize::MAX, PART)?.count).ok()?
        + usize::from(!data.ends_with(b"\n"));
    let line = match (old, dir) {
        (None, Direction::Previous) => n,
        (None, Direction::Next) => 1,
        (Some(m), _) if m.record != id || m.total != n || m.line == 0 || m.line > n => return None,
        (Some(m), Direction::Previous) => m.line.saturating_sub(1).max(1),
        (Some(m), Direction::Next) => (m.line + 1).min(n),
    };
    let start = if line == 1 {
        0
    } else {
        usize::try_from(scan(lf, data, line - 2, PART)?.offset?)
            .ok()?
            .checked_add(1)?
    };
    let end = match scan(lf, data, line - 1, PART)?.offset {
        Some(i) => usize::try_from(i).ok()?,
        None if line == n => data.len(),
        None => return None,
    };
    let pre = text.get(..start)?;
    let body = text.get(start..end)?;
    let scalar = pre.chars().count();
    let utf = bind(UTF, &mut blank)?;
    let result = scan(utf, data, scalar, PART)?;
    if result.offset != Some(start as u64)
        || result.state != 0
        || result.count != text.chars().count() as u64
    {
        return None;
    }
    let top = if pre.is_empty() {
        0
    } else {
        rows(pre, |_, _| {})
    };
    let bottom = top + rows(body, |_, _| {});
    Some(Mark {
        record: id,
        line,
        total: n,
        start,
        end,
        scalar,
        top,
        bottom,
    })
}

pub fn navigate(v: &mut Focus, id: u64, body: &str, dir: Direction) -> Option<Mark> {
    if id != v.selected {
        return None;
    }
    let m = locate(body, id, v.mark, dir)?;
    if m.bottom > v.lines {
        return None;
    }
    v.first = (m.top / PAGE) * PAGE;
    v.follow = false;
    v.mark = Some(m);
    Some(m)
}

struct Label {
    n: usize,
    raw: [u8; 80],
}
impl Write for Label {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.n + s.len();
        self.raw
            .get_mut(self.n..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

/// Never change a conflicting parent or partially append a citation.
/// An inserted label is ordinary editable text. This does not send it.
pub fn cite(v: &mut Focus, id: u64) -> Result<(), &'static str> {
    let m = v.mark.ok_or("Choose a line first")?;
    if v.selected != id || m.record != id || id == 0 {
        return Err("Selection changed");
    }
    if v.target != 0 && v.target != id {
        return Err("Other reply pinned");
    }
    let mut label = Label { n: 0, raw: [0; 80] };
    let gap = if v.used > 0 && v.buf[v.used - 1] != b' ' {
        " "
    } else {
        ""
    };
    write!(
        label,
        "{gap}[#{id}:L{} bytes {}..{}] ",
        m.line, m.start, m.end
    )
    .map_err(|_| "Reference too long")?;
    if label.n > DRAFT - v.used {
        return Err("No room in draft");
    }
    v.buf[v.used..v.used + label.n].copy_from_slice(&label.raw[..label.n]);
    v.used += label.n;
    v.target = id;
    v.follow = false;
    Ok(())
}

#[test]
fn split_against_char_indices() {
    let mut src = String::new();
    for _ in 0..37 {
        src.push_str("🦜\nÉ矛x\t");
    }
    let mut raw = Aligned([0; 1024]);
    let b = bind(UTF, &mut raw).unwrap();
    let indices: Vec<_> = src.char_indices().map(|(i, _)| i as u64).collect();
    let mut trials = 0;
    for width in HEAD..=PART {
        for ord in [0, 7, 13, 97, indices.len() - 1, indices.len(), usize::MAX] {
            let result = scan(b, src.as_bytes(), ord, width).unwrap();
            assert_eq!(result.offset, indices.get(ord).copied());
            assert_eq!(result.state, 0);
            assert_eq!(result.count, indices.len() as u64);
            trials += 1;
        }
    }
    assert!(scan(b, src.as_bytes(), 0, HEAD - 1).is_none());
    println!("{trials} scalar lookups across reconstructed record partitions");
}
