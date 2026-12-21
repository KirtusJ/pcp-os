//! Endian-neutral room records, also used by the freestanding guest.
pub const MAX: usize = 16_384;
pub const HEAD: usize = 32;
pub const READ: u8 = 1;
pub const POST: u8 = 2;
pub const CALL: u8 = 3;
pub const CLAIM: u8 = 4;
pub const ACK: u8 = 5;
pub const EMPTY: u8 = 6;
pub const ERROR: u8 = 7;
pub const LIST: u8 = 8;
pub const HALT: u8 = 9;
pub const LAST: u8 = 10;
pub const MEMBER_MAX: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub op: u8,
    pub actor: u8,
    pub to: u8,
    pub seq: u64,
    pub parent: u64,
    pub txn: u64,
}
impl Header {
    pub fn make(op: u8) -> Self {
        Self {
            op,
            ..Self::default()
        }
    }
    pub fn parse(b: &[u8]) -> Option<Self> {
        if !(HEAD..=MAX).contains(&b.len()) || b[..4] != *b"RST1" || b[7] != 0 {
            return None;
        }
        Some(Self {
            op: b[4],
            actor: b[5],
            to: b[6],
            seq: u64::from_be_bytes(b[8..16].try_into().ok()?),
            parent: u64::from_be_bytes(b[16..24].try_into().ok()?),
            txn: u64::from_be_bytes(b[24..32].try_into().ok()?),
        })
    }
    pub fn put(self, b: &mut [u8]) {
        b[..4].copy_from_slice(b"RST1");
        b[4..8].copy_from_slice(&[self.op, self.actor, self.to, 0]);
        b[8..16].copy_from_slice(&self.seq.to_be_bytes());
        b[16..24].copy_from_slice(&self.parent.to_be_bytes());
        b[24..32].copy_from_slice(&self.txn.to_be_bytes());
    }
    pub fn is_cursor(self) -> bool {
        self.actor == 0 && self.to == 0 && self.parent == 0 && self.txn == 0
    }
    pub fn can_post(self, peer: u8, mask: u8) -> bool {
        if self.seq != 0 || self.actor != 0 || self.txn == 0 || self.to & !mask != 0 {
            return false;
        }
        match self.op {
            POST => self.to == 0,
            CALL => peer == 0 && self.to != 0 && self.to & 1 == 0,
            _ => false,
        }
    }
}
pub fn printable(b: &[u8]) -> bool {
    match core::str::from_utf8(b) {
       Ok(s)=>!s.trim().is_empty() && s.chars().all(|c|c=='\n' || c=='\t' ||
         !(c.is_control() || matches!(c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}'))),
       Err(_)=>false
    }
}
pub fn nickname(s: &str) -> bool {
    (1..=16).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut a = [0; HEAD];
        let mut h = Header::make(POST);
        h.txn = 12345;
        h.parent = 87;
        h.put(&mut a);
        assert_eq!(Header::parse(&a), Some(h));
        for i in 0..HEAD {
            assert_eq!(Header::parse(&a[..i]), None)
        }
        a[7] = 1;
        assert!(Header::parse(&a).is_none());
    }
    #[test]
    fn no_text_routing() {
        let mut h = Header::make(POST);
        h.txn = 42;
        assert!(printable(b"@all /ask"));
        assert!(h.can_post(2, 7));
        h.to = 2;
        assert!(!h.can_post(0, 7));
        h.op = CALL;
        assert!(h.can_post(0, 7));
        assert!(!h.can_post(1, 7));
        h.to = 5;
        assert!(!h.can_post(0, 7));
        h.to = 8;
        assert!(!h.can_post(0, 7));
        for b in [
            b" ".as_slice(),
            b"\x1b[1m",
            b"\x00",
            b"\xe2\x80\xaeX",
            b"\xff",
        ] {
            assert!(!printable(b))
        }
    }
}
