//! A single private virtual cable with fixed neighbors. There is no forwarding.
//! A query is repeated unchanged to fetch each piece of its cached response.
use crate::wire::{HEAD, MAX};
pub const DETACH: u8 = 11;
pub const MTU: usize = 1514;
pub const PART: usize = 960;
pub const RECORD: usize = 42 + 32;
const HOST_MAC: [u8; 6] = [2, 0, 0, 0, 0, 2];
const GUEST_MAC: [u8; 6] = [2, 0, 0, 0, 0, 1];
const HOST_IP: [u8; 4] = [10, 72, 0, 1];
const GUEST_IP: [u8; 4] = [10, 72, 0, 2];
const GUEST_PORT: u16 = 49168;
const HOST_PORT: u16 = 49169;
pub type Epoch = [u8; 16];
pub type Frame = [u8; MTU];

fn read(b: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([b[offset], b[offset + 1]])
}
fn put(b: &mut [u8], offset: usize, n: u16) {
    b[offset..offset + 2].copy_from_slice(&n.to_be_bytes())
}
fn sum(b: &[u8]) -> u32 {
    b.chunks(2)
        .map(|c| ((c[0] as u32) << 8) + u32::from(*c.get(1).unwrap_or(&0)))
        .sum()
}
fn check(mut s: u32) -> u16 {
    while s > 65535 {
        s = (s >> 16) + (s & 65535)
    }
    !(s as u16)
}
fn udp(b: &[u8]) -> u16 {
    check(sum(&b[26..34]) + 17 + (b.len() - 34) as u32 + sum(&b[34..]))
}
fn route(guest_sender: bool) -> ([u8; 6], [u8; 6], [u8; 4], [u8; 4], u16, u16) {
    if guest_sender {
        (
            GUEST_MAC, HOST_MAC, GUEST_IP, HOST_IP, GUEST_PORT, HOST_PORT,
        )
    } else {
        (
            HOST_MAC, GUEST_MAC, HOST_IP, GUEST_IP, HOST_PORT, GUEST_PORT,
        )
    }
}
pub fn checksum(b: &[u8]) -> u32 {
    let mut c = u32::MAX;
    for &v in b {
        c ^= u32::from(v);
        for _ in 0..8 {
            c = (c >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(c & 1))
        }
    }
    !c
}

#[derive(Clone, Copy)]
pub struct Part<'a> {
    pub serial: u32,
    pub index: u8,
    pub total: usize,
    pub crc: u32,
    pub data: &'a [u8],
}
impl<'a> Part<'a> {
    pub fn make(serial: u32, index: u8, bytes: &'a [u8], query: bool) -> Option<Self> {
        let n = bytes.len();
        if serial == 0
            || !(HEAD..=MAX).contains(&n)
            || (query && n > PART)
            || usize::from(index) * PART >= MAX
        {
            return None;
        }
        let start = if query { 0 } else { usize::from(index) * PART };
        if start >= n {
            return None;
        }
        Some(Self {
            serial,
            index,
            total: n,
            crc: checksum(bytes),
            data: &bytes[start..n.min(start + PART)],
        })
    }
    pub fn frame(self, out: &mut Frame, epoch: &Epoch, query: bool) -> usize {
        let n = RECORD + self.data.len();
        let frame = &mut out[..n];
        frame[..RECORD].fill(0);
        let (source, dest, src, dst, sp, dp) = route(query);
        frame[..6].copy_from_slice(&dest);
        frame[6..12].copy_from_slice(&source);
        put(frame, 12, 0x800);
        frame[14] = 0x45;
        put(frame, 16, (n - 14) as u16);
        put(frame, 18, self.serial as u16);
        put(frame, 20, 0x4000);
        frame[22] = 64;
        frame[23] = 17;
        frame[26..30].copy_from_slice(&src);
        frame[30..34].copy_from_slice(&dst);
        let ip = check(sum(&frame[14..34]));
        put(frame, 24, ip);
        put(frame, 34, sp);
        put(frame, 36, dp);
        put(frame, 38, (n - 34) as u16);
        frame[42..46].copy_from_slice(b"RLT1");
        frame[46..62].copy_from_slice(epoch);
        frame[62..66].copy_from_slice(&self.serial.to_be_bytes());
        frame[66] = u8::from(query);
        frame[67] = self.index;
        put(frame, 68, self.total as u16);
        frame[70..74].copy_from_slice(&self.crc.to_be_bytes());
        frame[74..].copy_from_slice(self.data);
        let v = udp(frame);
        put(frame, 40, if v == 0 { 65535 } else { v });
        n
    }
    pub fn parse(b: &'a [u8], epoch: &Epoch, query: bool) -> Option<Self> {
        let (source, dest, src, dst, sp, dp) = route(query);
        if !(RECORD + 1..=RECORD + PART).contains(&b.len())
            || b[..6] != dest
            || b[6..12] != source
            || read(b, 12) != 0x800
            || b[14] != 0x45
            || usize::from(read(b, 16)) != b.len() - 14
            || read(b, 20) != 0x4000
            || b[22] == 0
            || b[23] != 17
            || check(sum(&b[14..34])) != 0
            || b[26..30] != src
            || b[30..34] != dst
            || read(b, 34) != sp
            || read(b, 36) != dp
            || usize::from(read(b, 38)) != b.len() - 34
            || read(b, 40) == 0
            || udp(b) != 0
            || &b[42..46] != b"RLT1"
            || b[46..62] != *epoch
            || b[66] != u8::from(query)
        {
            return None;
        }
        let serial = u32::from_be_bytes(b[62..66].try_into().ok()?);
        let index = b[67];
        let total = usize::from(read(b, 68));
        let start = usize::from(index) * PART;
        let crc = u32::from_be_bytes(b[70..74].try_into().ok()?);
        let data = &b[RECORD..];
        if serial == 0 || !(HEAD..=MAX).contains(&total) || start >= MAX {
            return None;
        }
        if query {
            if total != data.len() || crc != checksum(data) {
                return None;
            }
        } else if start >= total || data.len() != (total - start).min(PART) {
            return None;
        }
        Some(Self {
            serial,
            index,
            total,
            crc,
            data,
        })
    }
}

#[cfg(any(test, target_os = "none"))]
pub struct Receive {
    serial: u32,
    meta: Option<(usize, u32)>,
    pub index: u8,
}
#[cfg(any(test, target_os = "none"))]
impl Receive {
    pub fn new(serial: u32) -> Self {
        Self {
            serial,
            meta: None,
            index: 0,
        }
    }
    /// Only return the length of a complete, checked message. Discard the
    /// receiver on protocol error, keep it for a timeout of this same piece.
    pub fn accept(&mut self, p: Part<'_>, out: &mut [u8; MAX]) -> Result<Option<usize>, ()> {
        if p.serial != self.serial
            || p.index != self.index
            || self.meta.is_some_and(|m| m != (p.total, p.crc))
        {
            return Err(());
        }
        let start = usize::from(p.index) * PART;
        if p.total > MAX || start >= p.total || p.data.len() != (p.total - start).min(PART) {
            return Err(());
        }
        let end = start + p.data.len();
        out[start..end].copy_from_slice(p.data);
        self.meta = Some((p.total, p.crc));
        self.index += 1;
        if end < p.total {
            return Ok(None);
        }
        if checksum(&out[..end]) != p.crc {
            return Err(());
        }
        Ok(Some(end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_length_boundary() {
        assert_eq!(checksum(b"123456789"), 0xcbf43926);
        let data: Vec<_> = (0..MAX).map(|i| (i * 137) as u8).collect();
        for n in (0..=MAX.div_ceil(PART))
            .flat_map(|i| [i * PART, (i * PART).saturating_sub(1), i * PART + 1])
            .chain([HEAD, MAX - 1, MAX])
            .filter(|k| (HEAD..=MAX).contains(k))
        {
            let mut out = [0; MAX];
            let mut frame = [0; MTU];
            let mut rx = Receive::new(42);
            let mut completed = None;
            while completed.is_none() {
                let p = Part::make(42, rx.index, &data[..n], false).unwrap();
                let size = p.frame(&mut frame, &[8; 16], false);
                let part = Part::parse(&frame[..size], &[8; 16], false).unwrap();
                completed = rx.accept(part, &mut out).unwrap();
            }
            assert_eq!(completed, Some(n));
            assert_eq!(&out[..n], &data[..n])
        }
    }
    // Keep the rest of the validation satisfied so a different guard
    // cannot accidentally explain a length refusal. No live I/O.
    #[test]
    fn checked_extents_before_receive() {
        let mut f = [0; MTU];
        let mut cases = 0;
        for query in [true, false] {
            for len in [HEAD, HEAD + 1, PART - 1, PART] {
                let data = vec![51u8; len];
                let t = [9; 16];
                let n = Part::make(19, 0, &data, query)
                    .unwrap()
                    .frame(&mut f, &t, query);
                assert_eq!(n, RECORD + len);
                assert!(Part::parse(&f[..n], &t, query).is_some());
                for (at, subtract) in [(16, 14), (38, 34), (68, RECORD)] {
                    for off in [-1i32, 1i32] {
                        let mut wrong = f;
                        let size = (n - subtract) as i32 + off;
                        put(&mut wrong, at, size as u16);
                        put(&mut wrong, 24, 0);
                        let c = check(sum(&wrong[14..34]));
                        put(&mut wrong, 24, c);
                        put(&mut wrong, 40, 0);
                        let u = udp(&wrong[..n]);
                        put(&mut wrong, 40, if u == 0 { u16::MAX } else { u });
                        assert_eq!(check(sum(&wrong[14..34])), 0);
                        assert_eq!(udp(&wrong[..n]), 0);
                        // A full first reply fragment can legitimately announce
                        // that another fragment follows. Wait for completion.
                        if !query && len == PART && at == 68 && off == 1 {
                            let p = Part::parse(&wrong[..n], &t, query).unwrap();
                            let mut r = Receive::new(19);
                            assert_eq!(r.accept(p, &mut [0; MAX]), Ok(None));
                        } else {
                            assert!(Part::parse(&wrong[..n], &t, query).is_none());
                        }
                        cases += 1
                    }
                }
            }
        }
        assert_eq!(cases, 48);
    }
    #[test]
    fn interrupted() {
        let data = [42; MAX];
        let mut out = [0; MAX];
        let mut rx = Receive::new(55);
        let first = Part::make(55, 0, &data, false).unwrap();
        let mut frame = [0; MTU];
        let n = first.frame(&mut frame, &[4; 16], false);
        for j in 0..n {
            assert!(Part::parse(&frame[..j], &[4; 16], false).is_none())
        }
        assert!(Part::parse(&frame[..n], &[5; 16], false).is_none());
        for j in 0..n {
            frame[j] ^= 1;
            assert!(Part::parse(&frame[..n], &[4; 16], false).is_none());
            frame[j] ^= 1;
        }
        assert_eq!(rx.accept(first, &mut out), Ok(None));
        assert!(rx.accept(first, &mut out).is_err());
        assert!(rx
            .accept(Part::make(55, 2, &data, false).unwrap(), &mut out)
            .is_err());
        assert!(rx
            .accept(Part::make(56, 1, &data, false).unwrap(), &mut out)
            .is_err());
        let mut other = data;
        other[1] = 0;
        assert!(rx
            .accept(Part::make(55, 1, &other, false).unwrap(), &mut out)
            .is_err());
        let mut p = Part::make(55, 0, &data[..40], false).unwrap();
        p.crc ^= 1;
        assert!(Receive::new(55).accept(p, &mut out).is_err());
    }
}
