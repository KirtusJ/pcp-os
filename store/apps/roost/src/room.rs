//! Operation admission is independent of the sender's prose.
use super::{fail, Result};
use crate::wire::*;
use redb::{Database, Durability, ReadableDatabase, ReadableTable, TableDefinition};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const MEMBERS: TableDefinition<u8, &[u8]> = TableDefinition::new("v1.members");
const LOG: TableDefinition<u64, &[u8]> = TableDefinition::new("v1.events");
const REQUEST: TableDefinition<u128, u64> = TableDefinition::new("v1.submissions");
const JOB: TableDefinition<u128, u8> = TableDefinition::new("v1.receipts");
const LIMIT: u64 = 32_768;
pub const SECRET: usize = 32;

pub fn fresh<const N: usize>() -> Result<[u8; N]> {
    let mut data = [0u8; N];
    getrandom::getrandom(&mut data).map_err(|_| fail("OS random source unavailable"))?;
    Ok(data)
}
pub fn create(dir: &Path, names: &[String]) -> Result<()> {
    if !(2..=MEMBER_MAX).contains(&names.len())
        || names
            .iter()
            .enumerate()
            .any(|(i, n)| !nickname(n) || names[..i].iter().any(|a| a.eq_ignore_ascii_case(n)))
    {
        return Err(fail(
            "use 2 to 8 distinct ASCII names, beginning with a letter",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(dir)?;
    }
    #[cfg(not(unix))]
    std::fs::create_dir(dir)?;
    let db = Database::create(dir.join("room.db"))?;
    let mut w = db.begin_write()?;
    w.set_durability(Durability::Immediate)?;
    w.open_table(LOG)?;
    w.open_table(REQUEST)?;
    w.open_table(JOB)?;
    {
        let mut table = w.open_table(MEMBERS)?;
        for (i, name) in names.iter().enumerate() {
            let key = fresh::<SECRET>()?;
            let mut data = key.to_vec();
            data.extend_from_slice(name.as_bytes());
            table.insert(i as u8, data.as_slice())?;
            std::fs::write(dir.join(format!("seat{i}.bin")), key)?;
        }
    }
    w.commit()?;
    Ok(())
}

pub struct Room {
    db: Database,
    pub names: Vec<String>,
    keys: Vec<[u8; SECRET]>,
    pub last: u64,
    floor: u64,
    pub deadline: Instant,
    remaining: [u32; MEMBER_MAX],
    pub closed: bool,
}
pub fn encode(h: Header, body: &[u8]) -> Vec<u8> {
    let mut v = vec![0; HEAD];
    h.put(&mut v);
    v.extend_from_slice(body);
    v
}
pub fn reject(why: &str) -> Vec<u8> {
    encode(Header::make(ERROR), why.as_bytes())
}
fn receipt(n: u64) -> Vec<u8> {
    encode(
        Header {
            seq: n,
            ..Header::make(ACK)
        },
        &[],
    )
}
fn index(peer: u8, seq: u64) -> u128 {
    (u128::from(peer) << 64) | u128::from(seq)
}

impl Room {
    pub fn open(dir: &Path, lifetime: Duration, quota: u32) -> Result<Self> {
        let db = Database::open(dir.join("room.db"))?;
        let mut names = vec![];
        let mut keys = vec![];
        let last = {
            let r = db.begin_read()?;
            let seats = r.open_table(MEMBERS)?;
            for (i, row) in seats.iter()?.enumerate() {
                let (k, val) = row?;
                let bytes = val.value();
                if i >= MEMBER_MAX || k.value() != i as u8 || bytes.len() <= SECRET {
                    return Err(fail("invalid seat"));
                }
                let name = std::str::from_utf8(&bytes[SECRET..])?;
                if !nickname(name) {
                    return Err(fail("invalid name"));
                }
                keys.push(bytes[..SECRET].try_into()?);
                names.push(name.to_owned());
            }
            if keys.len() < 2 {
                return Err(fail("missing seat"));
            }
            let table = r.open_table(LOG)?;
            let tip = table.last()?.map_or(0, |(n, _)| n.value());
            tip
        };
        Ok(Self {
            db,
            names,
            keys,
            last,
            floor: last,
            deadline: Instant::now()
                .checked_add(lifetime)
                .ok_or_else(|| fail("invalid lifetime"))?,
            remaining: [quota; MEMBER_MAX],
            closed: false,
        })
    }
    pub fn authenticate(&self, key: &[u8]) -> Option<u8> {
        self.keys.iter().position(|x| key == x).map(|i| i as u8)
    }
    pub fn active(&self) -> bool {
        !self.closed && Instant::now() < self.deadline
    }
    pub fn handle(&mut self, peer: u8, bytes: &[u8]) -> Result<Vec<u8>> {
        if !self.active() || peer as usize >= self.names.len() {
            return Ok(reject("unavailable"));
        }
        let Some(h) = Header::parse(bytes) else {
            return Ok(reject("framing"));
        };
        let mask = ((1u16 << self.names.len()) - 1) as u8;
        if h.can_post(peer, mask) {
            if !printable(&bytes[HEAD..]) || h.parent > self.last || (h.op == CALL && h.parent != 0)
            {
                return Ok(reject("body or parent"));
            }
            let key = index(peer, h.txn);
            let mut w = self.db.begin_write()?;
            w.set_durability(Durability::Immediate)?;
            let n;
            {
                let mut log = w.open_table(LOG)?;
                let mut submitted = w.open_table(REQUEST)?;
                let existing = submitted.get(key)?.map(|v| v.value());
                if let Some(old) = existing {
                    let event = log.get(old)?.ok_or_else(|| fail("missing event"))?;
                    let candidate = encode(
                        Header {
                            actor: peer,
                            seq: old,
                            ..h
                        },
                        &bytes[HEAD..],
                    );
                    return Ok(if event.value() == candidate {
                        receipt(old)
                    } else {
                        reject("submission conflict")
                    });
                }
                if self.last >= LIMIT {
                    return Ok(reject("room full"));
                }
                n = self.last + 1;
                let row = encode(
                    Header {
                        actor: peer,
                        seq: n,
                        ..h
                    },
                    &bytes[HEAD..],
                );
                log.insert(n, row.as_slice())?;
                submitted.insert(key, n)?;
            }
            w.commit()?;
            self.last = n;
            return Ok(receipt(n));
        }
        if bytes.len() != HEAD || !h.is_cursor() {
            return Ok(reject("not permitted"));
        }
        match h.op {
            LIST if h.seq == 0 => Ok(encode(
                Header {
                    actor: peer,
                    seq: self.last,
                    ..Header::make(LIST)
                },
                self.names.join(" ").as_bytes(),
            )),
            LAST if h.seq == 0 => Ok(receipt(self.last)),
            HALT if h.seq == 0 && peer == 0 => {
                self.closed = true;
                Ok(receipt(self.last))
            }
            READ if h.seq < self.last => {
                let r = self.db.begin_read()?;
                let log = r.open_table(LOG)?;
                let row = log.get(h.seq + 1)?.ok_or_else(|| fail("missing event"))?;
                Ok(row.value().to_vec())
            }
            READ if h.seq == self.last => Ok(encode(
                Header {
                    seq: self.last,
                    ..Header::make(EMPTY)
                },
                &[],
            )),
            CLAIM if peer != 0 && h.seq > self.floor && h.seq <= self.last => {
                let k = index(peer, h.seq);
                let mut w = self.db.begin_write()?;
                w.set_durability(Durability::Immediate)?;
                {
                    let log = w.open_table(LOG)?;
                    let row = log.get(h.seq)?.ok_or_else(|| fail("missing event"))?;
                    let msg = Header::parse(row.value()).ok_or_else(|| fail("corrupt event"))?;
                    let mut jobs = w.open_table(JOB)?;
                    if msg.op != CALL
                        || msg.actor != 0
                        || msg.parent != 0
                        || msg.seq != h.seq
                        || msg.to & (1 << peer) == 0
                        || jobs.get(k)?.is_some()
                        || self.remaining[peer as usize] == 0
                    {
                        return Ok(reject("ineligible"));
                    }
                    jobs.insert(k, peer)?;
                }
                w.commit()?;
                self.remaining[peer as usize] -= 1;
                Ok(receipt(h.seq))
            }
            _ => Ok(reject("unavailable command or cursor")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(op: u8, seq: u64) -> Vec<u8> {
        encode(
            Header {
                seq,
                ..Header::make(op)
            },
            &[],
        )
    }
    fn posted(id: u64, parent: u64, s: &[u8]) -> Vec<u8> {
        encode(
            Header {
                txn: id,
                parent,
                ..Header::make(POST)
            },
            s,
        )
    }
    fn rejected(b: &[u8]) -> bool {
        Header::parse(b).unwrap().op == ERROR
    }
    fn demo() -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("roost-{:x}", u64::from_le_bytes(fresh().unwrap())));
        create(&d, &["A".into(), "B".into(), "C".into()]).unwrap();
        d
    }
    fn open(d: &Path) -> Room {
        Room::open(d, Duration::from_secs(45), 1).unwrap()
    }
    #[test]
    fn concurrent_redelivery() {
        use crate::service::{self, Client};
        use std::{net::TcpListener, sync::Barrier, thread};
        // Put exactly the real payload and index in a transaction. The cut is
        // deliberate. Neither the abort nor the commit produces a client ACK.
        for committed in [false, true] {
            let d = demo();
            let mut db = open(&d);
            let x = posted(72, 0, b"entry-a");
            let y = posted(72, 0, b"entry-b");
            if committed {
                drop(db.handle(1, &x).unwrap());
            } else {
                let w = db.db.begin_write().unwrap();
                let exact = encode(
                    Header {
                        actor: 1,
                        seq: 1,
                        ..Header::parse(&x).unwrap()
                    },
                    &x[HEAD..],
                );
                w.open_table(LOG)
                    .unwrap()
                    .insert(1, exact.as_slice())
                    .unwrap();
                w.open_table(REQUEST)
                    .unwrap()
                    .insert(index(1, 72), 1)
                    .unwrap();
                w.abort().unwrap();
            }
            let svc = TcpListener::bind(service::local(0)).unwrap();
            let port = svc.local_addr().unwrap().port();
            let server = thread::spawn(move || service::serve(svc, db).unwrap());
            let client =
                |i| Client::new(port, d.join(format!("seat{i}.bin")).to_str().unwrap()).unwrap();
            let barrier = Barrier::new(2);
            let race = |p: &[u8]| {
                let c = client(1);
                barrier.wait();
                c.exchange(p).unwrap()
            };
            let (left, right) = thread::scope(|pool| {
                let a = pool.spawn(|| race(&x));
                let b = pool.spawn(|| race(&y));
                (a.join().unwrap(), b.join().unwrap())
            });
            let (good, bad) = if left == receipt(1) {
                assert!(rejected(&right));
                (&x, &y)
            } else {
                assert!(!committed);
                assert!(rejected(&left));
                assert_eq!(right, receipt(1));
                (&y, &x)
            };
            assert_eq!(client(0).exchange(&req(HALT, 0)).unwrap(), receipt(1));
            server.join().unwrap();
            let mut db = open(&d);
            assert_eq!(db.handle(1, good).unwrap(), receipt(1));
            assert!(rejected(&db.handle(1, bad).unwrap()));
            assert_eq!(
                db.handle(1, &posted(73, 0, &bad[HEAD..])).unwrap(),
                receipt(2)
            );
            assert_eq!(&db.handle(0, &req(READ, 0)).unwrap()[HEAD..], &good[HEAD..]);
            assert_eq!(&db.handle(0, &req(READ, 1)).unwrap()[HEAD..], &bad[HEAD..]);
            assert_eq!(db.last, 2);
            drop(db);
            std::fs::remove_dir_all(d).unwrap()
        }
    }
    #[test]
    fn split_frames_over_tcp() {
        use crate::service::{self, Client};
        use std::{
            io::Write,
            net::{TcpListener, TcpStream},
            thread,
        };
        let d = demo();
        let db = open(&d);
        let svc = TcpListener::bind(service::local(0)).unwrap();
        let port = svc.local_addr().unwrap().port();
        let server = thread::spawn(move || service::serve(svc, db).unwrap());
        let mut bytes = std::fs::read(d.join("seat1.bin")).unwrap();
        bytes.extend_from_slice(&posted(8, 0, b"split"));
        let mut stream = TcpStream::connect(service::local(port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .write_all(&(bytes.len() as u32).to_be_bytes())
            .unwrap();
        // Deliberately deliver data well after the header was ready.
        thread::sleep(Duration::from_millis(80));
        stream.write_all(&bytes).unwrap();
        assert_eq!(service::recv(&mut stream, HEAD, MAX).unwrap(), receipt(1));
        let c = Client::new(port, d.join("seat0.bin").to_str().unwrap()).unwrap();
        assert_eq!(c.exchange(&req(HALT, 0)).unwrap(), receipt(1));
        server.join().unwrap();
        std::fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn lost_ack_recovery() {
        let d = demo();
        let m = posted(92, 0, b"alpha");
        let mut s = open(&d);
        assert!(rejected(&s.handle(0, &posted(1, 1, b"future")).unwrap()));
        drop(s.handle(1, &m).unwrap());
        drop(s);
        let mut s = open(&d);
        assert_eq!(s.handle(1, &m).unwrap(), receipt(1));
        assert!(rejected(&s.handle(1, &posted(92, 0, b"bravo")).unwrap()));
        assert!(rejected(&s.handle(1, &posted(92, 1, b"alpha")).unwrap()));
        assert_eq!(s.handle(2, &m).unwrap(), receipt(2));
        let b = s.handle(2, &req(READ, 0)).unwrap();
        let first = Header::parse(&b).unwrap();
        assert_eq!(
            (first.actor, first.seq, &b[HEAD..]),
            (1, 1, b"alpha".as_slice())
        );
        assert_eq!(s.last, 2);
        drop(s);
        std::fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn admission() {
        let d = demo();
        let mut s = open(&d);
        let mut h = Header {
            to: 2,
            txn: 7,
            ..Header::make(CALL)
        };
        let m = encode(h, b"one");
        assert!(rejected(&s.handle(1, &m).unwrap()));
        assert_eq!(s.handle(0, &m).unwrap(), receipt(1));
        for i in [0, 2] {
            assert!(rejected(&s.handle(i, &req(CLAIM, 1)).unwrap()))
        }
        assert_eq!(s.handle(1, &req(CLAIM, 1)).unwrap(), receipt(1));
        assert!(rejected(&s.handle(1, &req(CLAIM, 1)).unwrap()));
        h.txn += 1;
        h.to = 6;
        h.parent = 1;
        assert!(rejected(&s.handle(0, &encode(h, b"two")).unwrap()));
        h.parent = 0;
        assert_eq!(s.handle(0, &encode(h, b"two")).unwrap(), receipt(2));
        assert!(rejected(&s.handle(1, &req(CLAIM, 2)).unwrap()));
        drop(s);
        let mut s = open(&d);
        assert!(rejected(&s.handle(2, &req(CLAIM, 2)).unwrap()));
        assert_eq!(s.handle(0, &posted(11, 0, b"@C /ask")).unwrap(), receipt(3));
        assert!(rejected(&s.handle(2, &req(CLAIM, 3)).unwrap()));
        drop(s);
        std::fs::remove_dir_all(d).unwrap()
    }
}
