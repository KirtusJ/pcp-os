#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native terminal for the PCP OS research image with an Ethernet grant.
use pcp_guest::{call, exit, log, open, sleep_us, time_us, Display};
mod attend;
#[cfg(roost_references)]
mod citation;
mod composer;
#[path = "../../../../PCP_OS_Rust/crates/pcpos-kernel/src/font.rs"]
mod font;
#[path = "../src/link.rs"]
mod link;
mod screen;
#[path = "../src/wire.rs"]
#[allow(dead_code)]
mod wire;
use composer::*;
use core::fmt::Write as _;
use link::*;
use wire::*;
pcp_guest::entry!(run);

static EPOCH: &Epoch = include_bytes!(env!("ROOST_TICKET"));

struct Link {
    fd: usize,
    seq: u32,
    tx: Frame,
    rx: Frame,
}
impl Link {
    fn call(&mut self, query: Header, typed: &[u8], dst: &mut [u8; MAX]) -> Option<usize> {
        if typed.len() > DRAFT {
            return None;
        }
        let mut input = [0; HEAD + DRAFT];
        query.put(&mut input);
        input[HEAD..HEAD + typed.len()].copy_from_slice(typed);
        let req = &input[..HEAD + typed.len()];
        self.seq = self.seq.checked_add(1)?;
        let mut parts = Receive::new(self.seq);
        loop {
            let next = Part::make(self.seq, parts.index, req, true)?;
            let len = next.frame(&mut self.tx, EPOCH, true);
            let mut received = false;
            for _ in 0..3 {
                if call(1, self.fd, self.tx.as_ptr() as usize, len, 0, 0, 0) != len as isize {
                    return None;
                }
                let due = time_us().saturating_add(2_500_000);
                while time_us() < due {
                    let n = call(0, self.fd, self.rx.as_mut_ptr() as usize, MTU, 0, 0, 0);
                    if n == -11 {
                        sleep_us(3000);
                        continue;
                    }
                    if !(14..=MTU as isize).contains(&n) {
                        return None;
                    }
                    let Some(part) = Part::parse(&self.rx[..n as usize], EPOCH, false) else {
                        continue;
                    };
                    if self.seq != part.serial || part.index != parts.index {
                        continue;
                    }
                    match parts.accept(part, dst).ok()? {
                        Some(total) => return Some(total),
                        None => {
                            received = true;
                            break;
                        }
                    }
                }
                if received {
                    break;
                }
            }
            if !received {
                return None;
            }
        }
    }
}
struct Buffers {
    net: Link,
    buf: [u8; MAX],
    event: [u8; MAX],
}
static mut DATA: Buffers = Buffers {
    net: Link {
        fd: 0,
        seq: 0,
        tx: [0; MTU],
        rx: [0; MTU],
    },
    buf: [0; MAX],
    event: [0; MAX],
};

pub struct Seats<'a> {
    pub names: [&'a str; MEMBER_MAX],
    pub me: usize,
}
fn trace(s: &str, n: u64, id: u64) {
    let mut b = screen::Line::new();
    let _ = writeln!(b, "ROOST {s} {n} {id}");
    log(b.bytes())
}
fn terminal(d: &mut Buffers, display: &mut Display) -> Option<()> {
    let fd = open(b"/dev/ethernet\0", 2);
    if fd < 0 {
        log(b"ROOST no Ethernet grant\n");
        return None;
    }
    d.net.fd = fd as usize;
    let n = d.net.call(Header::make(LIST), &[], &mut d.buf)?;
    let roster = Header::parse(&d.buf[..n])?;
    if roster.op != LIST || roster.actor as usize >= MEMBER_MAX || roster.actor == 0 {
        return None;
    }
    let mut seats = Seats {
        names: [""; MEMBER_MAX],
        me: roster.actor as usize,
    };
    // Copy only the bounded name list. Event traffic reuses the receive buffer.
    let mut text = [0; MEMBER_MAX * 17];
    let members = text.get_mut(..n - HEAD)?;
    members.copy_from_slice(&d.buf[HEAD..n]);
    for (i, nm) in core::str::from_utf8(members).ok()?.split(' ').enumerate() {
        if !nickname(nm) {
            return None;
        }
        *seats.names.get_mut(i)? = nm;
    }
    if seats.names[seats.me].is_empty() {
        return None;
    }
    trace("JOIN", seats.me as u64, roster.seq);
    if let Some(name) = option_env!("ROOST_FOLLOW") {
        let peer = seats
            .names
            .iter()
            .position(|s| *s == name && !s.is_empty())?;
        return attend::observe(d, display, seats.me, peer, roster.seq);
    }
    let mut view = Focus::new(roster.seq);
    let mut dirty = true;
    let mut shown = 0;
    let mut count = 0;
    let mut status = "Connected";
    let mut poll = time_us();
    let mut txid = u64::from_le_bytes(EPOCH[..8].try_into().ok()?) & 0x3fff_ffff_ffff_ffff;
    loop {
        let now = time_us();
        if now >= poll {
            let n = d.net.call(Header::make(LAST), &[], &mut d.buf)?;
            let tip = Header::parse(&d.buf[..n])?;
            if tip.op != ACK || tip.seq < view.tip {
                return None;
            }
            if view.latest(tip.seq) {
                dirty = true;
                trace("TIP", view.tip, view.selected)
            }
            poll = now.saturating_add(650_000);
        }
        while let Some(key) = display.next_press() {
            dirty = true;
            #[cfg(roost_references)]
            if !matches!(key, 64..=66)
                && matches!(
                    status,
                    "Reviewing line"
                        | "Reference in draft"
                        | "Other reply pinned"
                        | "No room in draft"
                        | "Choose a line first"
                        | "Location refused"
                        | "Reference too long"
                        | "Selection changed"
                )
            {
                status = "Connected";
            }
            match key {
                1 => {
                    let n = d.net.call(Header::make(DETACH), &[], &mut d.buf)?;
                    if Header::parse(&d.buf[..n])?.op != ACK {
                        return None;
                    }
                    log(b"ROOST BYE\n");
                    return Some(());
                }
                #[cfg(roost_references)]
                64..=66 => {
                    if shown == 0 || shown != view.selected || count <= HEAD {
                        status = "Wait for a message";
                    } else if key == 66 {
                        status = match citation::cite(&mut view, shown) {
                            Ok(()) => {
                                trace("CITE", shown, view.used as u64);
                                "Reference in draft"
                            }
                            Err(reason) => reason,
                        };
                    } else {
                        let dir = if key == 64 {
                            citation::Direction::Previous
                        } else {
                            citation::Direction::Next
                        };
                        let text = core::str::from_utf8(&d.event[HEAD..count]).ok()?;
                        if let Some(m) = citation::navigate(&mut view, shown, text, dir) {
                            let mut line = screen::Line::new();
                            let _ = writeln!(
                                line,
                                "ROOST LINE {} {} {} {} {} {} {} {}",
                                m.record,
                                m.line,
                                m.total,
                                m.start,
                                m.end,
                                m.scalar,
                                m.top,
                                m.bottom
                            );
                            log(line.bytes());
                            status = "Reviewing line";
                        } else {
                            // An old selection must never survive a failed query.
                            view.mark = None;
                            status = "Location refused";
                            trace("REFUSED", shown, key as u64);
                        }
                    }
                }
                14 => view.pop(),
                15 => view.reply(),
                71 => view.move_to(1),
                72 | 75 => view.move_to(view.selected.saturating_sub(1)),
                79 => view.move_to(view.tip),
                77 | 80 => view.move_to(view.selected + 1),
                73 | 81 => {
                    view.page(key == 81);
                    trace("PAGE", view.selected, view.first as u64)
                }
                28 if view.buf[..view.used].iter().any(|c| *c != b' ') => {
                    txid = txid.checked_add(1)?;
                    let h = Header {
                        txn: txid,
                        parent: view.target,
                        ..Header::make(POST)
                    };
                    status = "Delivery unconfirmed";
                    screen::show(display, &seats, &view, &d.event[..count], status);
                    let len = d.net.call(h, &view.buf[..view.used], &mut d.buf)?;
                    let ack = Header::parse(&d.buf[..len])?;
                    if ack.op == ACK && ack.seq > 0 {
                        trace("POST", ack.seq, h.parent);
                        view.sent(ack.seq);
                        status = "Delivered";
                    } else {
                        status = "Declined, draft retained"
                    }
                }
                _ => {
                    if let Some(c) = ascii(key, display.held[42] || display.held[54]) {
                        view.add(c)
                    }
                }
            }
        }
        if view.selected != shown {
            let h = Header {
                seq: view.selected - 1,
                ..Header::make(READ)
            };
            count = d.net.call(h, &[], &mut d.event)?;
            let evt = Header::parse(&d.event[..count])?;
            if !matches!(evt.op, POST | CALL)
                || evt.seq != view.selected
                || seats.names.get(evt.actor as usize)?.is_empty()
                || !printable(&d.event[HEAD..count])
            {
                return None;
            }
            view.lines = rows(core::str::from_utf8(&d.event[HEAD..count]).ok()?, |_, _| {});
            shown = view.selected;
            #[cfg(roost_references)]
            if status == "Wait for a message" {
                status = "Connected";
            }
            trace("READ", shown, u64::from(checksum(&d.event[..count])));
            dirty = true
        }
        if dirty {
            screen::show(display, &seats, &view, &d.event[..count], status);
            dirty = false;
            trace("DRAW", view.selected, view.used as u64)
        }
        sleep_us(18_000)
    }
}
#[no_mangle]
pub extern "C" fn run() -> ! {
    log(b"ROOST START\n");
    let mut display = Display::current();
    // The native loader enters once, with one thread. No callback or other
    // function may acquire this process's static scratch space again.
    let d = unsafe { &mut *core::ptr::addr_of_mut!(DATA) };
    if terminal(d, &mut display).is_some() {
        exit(0)
    }
    log(b"ROOST LINK STOPPED\n");
    screen::closed(&mut display);
    // Never replay an uncertain submission across a new boot.
    for _ in 0..80 {
        if display.next_press() == Some(1) {
            break;
        }
        sleep_us(50_000);
    }
    exit(1)
}
