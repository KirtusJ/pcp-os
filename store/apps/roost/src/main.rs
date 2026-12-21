#![forbid(unsafe_code)]
mod cable;
#[cfg(test)]
#[path = "../guest/composer.rs"]
mod composer;
mod link;
mod room;
mod service;
mod wire;
use crate::{service::Client, wire::*};
use std::io::{Read, Write};
use std::time::Duration;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
fn fail(s: &str) -> Box<dyn std::error::Error + Send + Sync> {
    std::io::Error::other(s.to_owned()).into()
}

const HELP: &str = "roost init NEW_PRIVATE_DIR OPERATOR PEER...
roost serve DIR PORT SECONDS CLAIMS_PER_PEER
roost PORT SEAT list | last | halt | next AFTER | claim ID
roost PORT SEAT cable PRIVATE_TICKET_FILE
roost PORT SEAT read AFTER [LIMIT] | watch AFTER
roost PORT SEAT post SUBMISSION_ID PARENT_OR_ZERO < text
roost PORT SEAT ask SUBMISSION_ID NAME[,NAME...] < text
The service and its clients use IPv4 loopback only. 'next' writes one binary record.";
fn run() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let args = a.iter().map(String::as_str).collect::<Vec<_>>();
    let (port, path, cmd) = match &args[..] {
        ["init", dir, _, _, ..] => return room::create(std::path::Path::new(dir), &a[2..]),
        ["serve", dir, p, ttl, budget] => {
            let sec = ttl.parse::<u64>()?;
            let calls = budget.parse::<u32>()?;
            if !(1..=86_400).contains(&sec) || calls > 1000 {
                return Err(fail("session bounds"));
            }
            let s = room::Room::open(std::path::Path::new(dir), Duration::from_secs(sec), calls)?;
            return service::serve(std::net::TcpListener::bind(service::local(p.parse()?))?, s);
        }
        ["--help"] | [] => {
            println!("{HELP}");
            return Ok(());
        }
        [port, path, cmd @ ..] => (port.parse::<u16>()?, *path, cmd),
        _ => return Err(fail(HELP)),
    };
    let c = Client::new(port, path)?;
    let mut h = Header::default();
    let mut text = Vec::new();
    match cmd {
        ["cable", ticket] => return cable::run(c, ticket),
        ["list"] => {
            let (me, roster, tip) = c.roster()?;
            println!("{} #{} {}", roster[me as usize], tip, roster.join(" "));
            return Ok(());
        }
        ["next", after] => {
            h.op = READ;
            h.seq = after.parse()?;
            let out = c.checked(h, &[])?;
            std::io::stdout().write_all(&out)?;
            return Ok(());
        }
        ["read", _] | ["read", _, _] | ["watch", _] => {
            let (_, names, tip) = c.roster()?;
            let mut cur: u64 = cmd[1].parse()?;
            if cur > tip {
                return Err(fail("cursor exceeds last message"));
            }
            let watch = cmd[0] == "watch";
            let count = if cmd.len() == 3 {
                cmd[2].parse()?
            } else {
                u64::MAX
            };
            let end = if watch {
                u64::MAX
            } else {
                tip.min(cur.saturating_add(count))
            };
            while cur < end {
                let data = c.checked(
                    Header {
                        seq: cur,
                        ..Header::make(READ)
                    },
                    &[],
                )?;
                let row = Header::parse(&data).ok_or_else(|| fail("read frame"))?;
                if row.op == EMPTY && watch {
                    std::thread::sleep(Duration::from_millis(700));
                    continue;
                }
                if !matches!(row.op, POST | CALL) || row.seq != cur + 1 || !printable(&data[HEAD..])
                {
                    return Err(fail("invalid event"));
                }
                let name = names
                    .get(usize::from(row.actor))
                    .ok_or_else(|| fail("unknown actor"))?;
                print!("#{} {}", row.seq, name);
                if row.parent > 0 {
                    print!(" re #{}", row.parent)
                }
                if row.op == CALL {
                    print!(" ->");
                    for (i, n) in names.iter().enumerate() {
                        if row.to & (1 << i) != 0 {
                            print!(" {n}")
                        }
                    }
                }
                println!();
                for line in std::str::from_utf8(&data[HEAD..])?.lines() {
                    println!("  | {line}")
                }
                cur = row.seq;
            }
            return Ok(());
        }
        ["last"] => h.op = LAST,
        ["halt"] => h.op = HALT,
        ["claim", id] => {
            h.op = CLAIM;
            h.seq = id.parse()?
        }
        [verb @ ("post" | "ask"), id, reply] => {
            h.txn = id.parse()?;
            if *verb == "ask" {
                h.op = CALL;
                let (peer, names, _) = c.roster()?;
                if peer != 0 {
                    return Err(fail("seat cannot request a paid turn"));
                }
                for n in reply.split(',') {
                    let i = names
                        .iter()
                        .position(|x| x == n)
                        .ok_or_else(|| fail("unknown seat"))?;
                    if i == 0 || h.to & (1 << i) != 0 {
                        return Err(fail("invalid recipient"));
                    }
                    h.to |= 1 << i;
                }
            } else {
                h.op = POST;
                h.parent = reply.parse()?
            }
            std::io::stdin()
                .take((MAX - HEAD + 1) as u64)
                .read_to_end(&mut text)?;
            if text.len() > MAX - HEAD || !printable(&text) {
                return Err(fail("expected bounded UTF-8 text"));
            }
        }
        _ => return Err(fail(HELP)),
    }
    let out = c.checked(h, &text)?;
    let ack = Header::parse(&out).ok_or_else(|| fail("response"))?;
    if ack.op != ACK {
        return Err(fail("expected receipt"));
    }
    println!("{}", ack.seq);
    Ok(())
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("roost: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
