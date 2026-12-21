//! Ordered observation by a guest named separately from its paired host.
//! No command interpretation, invitation, claim, or credential in the guest.
use super::*;

pub(super) fn observe(
    d: &mut Buffers,
    display: &mut Display,
    guest: usize,
    peer: usize,
    mut cursor: u64,
) -> Option<()> {
    if peer == 0 || peer >= MEMBER_MAX || guest == peer {
        return None;
    }
    trace("FOLLOW", guest as u64, peer as u64);
    let mut tx = u64::from_le_bytes(EPOCH[..8].try_into().ok()?) & 0x3fff_ffff_ffff_ffff;
    loop {
        if display.next_press() == Some(1) {
            let k = d.net.call(Header::make(DETACH), &[], &mut d.buf)?;
            if Header::parse(&d.buf[..k])?.op != ACK {
                return None;
            }
            log(b"ROOST BYE\n");
            return Some(());
        }
        let request = Header {
            seq: cursor,
            ..Header::make(READ)
        };
        let k = d.net.call(request, &[], &mut d.event)?;
        let h = Header::parse(&d.event[..k])?;
        if h.op == EMPTY {
            sleep_us(300_000);
            continue;
        }
        if !matches!(h.op, CALL | POST)
            || h.seq != cursor.checked_add(1)?
            || !printable(&d.event[HEAD..k])
            || h.actor as usize >= MEMBER_MAX
        {
            return None;
        }
        cursor = h.seq;
        if !paired(h, guest, peer) {
            continue;
        }
        let crc = checksum(&d.event[..k]);
        trace("SEEN", cursor, u64::from(crc));
        let mut line = screen::Line::new();
        write!(line, "seen {cursor} {k} {crc}").ok()?;
        tx = tx.checked_add(1)?;
        let send = Header {
            txn: tx,
            parent: cursor,
            ..Header::make(POST)
        };
        let n = d.net.call(send, line.bytes(), &mut d.buf)?;
        let ack = Header::parse(&d.buf[..n])?;
        if ack.op != ACK || ack.seq <= cursor {
            return None;
        }
        trace("POST", ack.seq, cursor);
    }
}

// Follow typed invitations only. Following arbitrary posts or receipts from
// another guest could create a feedback cycle even without a paid adapter.
fn paired(h: Header, guest: usize, peer: usize) -> bool {
    guest > 0
        && guest < MEMBER_MAX
        && peer > 0
        && peer < MEMBER_MAX
        && guest != peer
        && h.op == CALL
        && h.actor == 0
        && h.parent == 0
        && h.to & (1 << peer) != 0
}
