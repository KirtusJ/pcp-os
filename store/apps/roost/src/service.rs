use crate::{
    fail,
    room::{self, Room, SECRET},
    wire::*,
    Result,
};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(3);
pub fn local(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}
pub fn recv(stream: &mut TcpStream, min: usize, max: usize) -> Result<Vec<u8>> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if !(min..=max).contains(&n) {
        return Err(fail("record length"));
    }
    let mut b = vec![0; n];
    let until = Instant::now() + WAIT;
    let mut at = 0;
    while at < n {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(fail("record deadline"));
        }
        stream.set_read_timeout(Some(left))?;
        let k = stream.read(&mut b[at..])?;
        if k == 0 {
            return Err(fail("short record"));
        }
        at += k;
    }
    Ok(b)
}
pub fn send(stream: &mut TcpStream, b: &[u8]) -> Result<()> {
    stream.write_all(&u32::try_from(b.len())?.to_be_bytes())?;
    stream.write_all(b)?;
    Ok(())
}
fn request(mut stream: TcpStream, state: &Mutex<Room>) -> Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(WAIT))?;
    stream.set_write_timeout(Some(WAIT))?;
    stream.set_nodelay(true)?;
    let input = recv(&mut stream, SECRET + HEAD, SECRET + MAX)?;
    let out = {
        let mut s = state.lock().map_err(|_| fail("stopped"))?;
        let Some(who) = s.authenticate(&input[..SECRET]) else {
            return Err(fail("admission"));
        };
        match s.handle(who, &input[SECRET..]) {
            Ok(bytes) => bytes,
            Err(e) => {
                s.closed = true;
                eprintln!("storage stopped: {e}");
                room::reject("storage error")
            }
        }
    };
    send(&mut stream, &out)
}
pub fn serve(l: TcpListener, s: Room) -> Result<()> {
    l.set_nonblocking(true)?;
    let s = Arc::new(Mutex::new(s));
    let (tx, rx) = mpsc::sync_channel::<TcpStream>(24);
    let queue = Arc::new(Mutex::new(rx));
    let mut handles = Vec::new();
    for _ in 0..4 {
        let queue = queue.clone();
        let shared = s.clone();
        handles.push(thread::spawn(move || loop {
            let stream = match queue.lock() {
                Ok(q) => q.recv(),
                Err(_) => break,
            };
            let Ok(st) = stream else { break };
            // Abandoned and partial frames are local to that connection.
            let _ = request(st, &shared);
        }));
    }
    println!("ROOM 127.0.0.1 {}", l.local_addr()?.port());
    std::io::stdout().flush()?;
    while s.lock().map_err(|_| fail("service stopped"))?.active() {
        match l.accept() {
            Ok((socket, addr)) => {
                if addr.ip().is_loopback() {
                    let _ = tx.try_send(socket);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10))
            }
            Err(e) => return Err(e.into()),
        }
    }
    drop(tx);
    for handle in handles {
        handle.join().map_err(|_| fail("service worker"))?;
    }
    Ok(())
}

pub struct Client {
    port: u16,
    key: [u8; SECRET],
}
impl Client {
    pub fn new(port: u16, key_path: &str) -> Result<Self> {
        let key = std::fs::read(key_path)?;
        Ok(Self {
            port,
            key: key.as_slice().try_into()?,
        })
    }
    pub fn exchange(&self, request: &[u8]) -> Result<Vec<u8>> {
        if !(HEAD..=MAX).contains(&request.len()) {
            return Err(fail("invalid request size"));
        }
        let mut stream = TcpStream::connect_timeout(&local(self.port), WAIT)?;
        stream.set_read_timeout(Some(WAIT))?;
        stream.set_write_timeout(Some(WAIT))?;
        stream.set_nodelay(true)?;
        let mut p = self.key.to_vec();
        p.extend_from_slice(request);
        send(&mut stream, &p)?;
        let answer = recv(&mut stream, HEAD, MAX)?;
        if Header::parse(&answer).is_none() {
            return Err(fail("response framing"));
        }
        Ok(answer)
    }
    pub fn checked(&self, h: Header, b: &[u8]) -> Result<Vec<u8>> {
        let out = self.exchange(&room::encode(h, b))?;
        if out[4] == ERROR {
            return Err(fail(&format!(
                "room declined: {}",
                std::str::from_utf8(&out[HEAD..])?
            )));
        }
        Ok(out)
    }
    pub fn roster(&self) -> Result<(u8, Vec<String>, u64)> {
        let a = self.checked(Header::make(LIST), &[])?;
        let h = Header::parse(&a).ok_or_else(|| fail("missing roster"))?;
        let names: Vec<_> = std::str::from_utf8(&a[HEAD..])?
            .split(' ')
            .map(str::to_owned)
            .collect();
        if h.op != LIST
            || names.len() > MEMBER_MAX
            || h.actor as usize >= names.len()
            || names.iter().any(|n| !nickname(n))
        {
            return Err(fail("bad roster"));
        }
        Ok((h.actor, names, h.seq))
    }
}
