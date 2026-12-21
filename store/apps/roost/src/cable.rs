//! One bound, unprivileged console seat. Only read, list, last and plain
//! posts pass this boundary. No transport of room keys over virtual Ethernet.
use crate::{
    fail,
    link::*,
    room::reject,
    service::{self, Client},
    wire::*,
    Result,
};
use std::{io::Write, net::TcpListener, time::Duration};

#[derive(Default)]
struct Last {
    number: u32,
    query: Vec<u8>,
    response: Vec<u8>,
}
impl Last {
    fn handle(
        &mut self,
        request: Part<'_>,
        exchange: impl FnOnce(&[u8]) -> Result<Vec<u8>>,
    ) -> Result<Option<Part<'_>>> {
        let s = request.serial;
        if s == 0 || s < self.number {
            return Ok(None);
        }
        if s == self.number {
            if request.data != self.query {
                return Ok(None);
            }
        } else {
            if self.number.checked_add(1) != Some(s) || request.index != 0 {
                return Ok(None);
            }
            let allowed = Header::parse(request.data).is_some_and(|h| match h.op {
                READ | LIST | LAST => request.data.len() == HEAD && h.is_cursor(),
                POST => h.can_post(1, 0) && printable(&request.data[HEAD..]),
                _ => false,
            });
            let answer = if request.data == crate::room::encode(Header::make(DETACH), &[]) {
                crate::room::encode(Header::make(ACK), &[])
            } else if allowed {
                exchange(request.data)?
            } else {
                reject("terminal operation")
            };
            if Header::parse(&answer).is_none() {
                return Err(fail("room framing"));
            }
            self.query = request.data.to_owned();
            self.response = answer;
            self.number = s;
        }
        Ok(Part::make(s, request.index, &self.response, false))
    }
}

pub fn run(c: Client, path: &str) -> Result<()> {
    let epoch: Epoch = std::fs::read(path)?.as_slice().try_into()?;
    if epoch == [0; 16] || c.roster()?.0 == 0 {
        return Err(fail("use a fresh ticket and a guest seat"));
    }
    let l = TcpListener::bind(service::local(0))?;
    println!("CABLE 127.0.0.1 {}", l.local_addr()?.port());
    std::io::stdout().flush()?;
    let (mut socket, addr) = l.accept()?;
    drop(l);
    if !addr.ip().is_loopback() {
        return Err(fail("local guest required"));
    }
    socket.set_nonblocking(false)?;
    socket.set_nodelay(true)?;
    socket.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut cached = Last::default();
    let mut frame = [0; MTU];
    loop {
        socket.set_read_timeout(Some(Duration::from_secs(90)))?;
        let packet = match service::recv(&mut socket, 14, MTU) {
            Ok(p) => p,
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|x| x.kind() == std::io::ErrorKind::UnexpectedEof) =>
            {
                println!("Cable closed after {} exchanges", cached.number);
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        let Some(req) = Part::parse(&packet, &epoch, true) else {
            continue;
        };
        if let Some(reply) = cached.handle(req, |data| c.exchange(data))? {
            let n = reply.frame(&mut frame, &epoch, false);
            service::send(&mut socket, &frame[..n])?;
            if cached.query[4] == DETACH && cached.response[4] == ACK {
                println!("Console left after {} exchanges", cached.number);
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room::encode;
    #[test]
    fn same_serial_exactly_one_exchange() {
        let mut cache = Last::default();
        let data = encode(Header::make(READ), &[]);
        let a = Part::make(1, 0, &data, true).unwrap();
        let bytes = encode(Header::make(POST), &[b'y'; PART * 2]);
        let b = cache.handle(a, |_| Ok(bytes.clone())).unwrap().unwrap();
        assert_eq!(b.data, &bytes[..PART]);
        assert_eq!(
            cache.handle(a, |_| unreachable!()).unwrap().unwrap().data,
            &bytes[..PART]
        );
        let new = encode(Header::make(LIST), &[]);
        assert!(cache
            .handle(Part::make(1, 0, &new, true).unwrap(), |_| unreachable!())
            .unwrap()
            .is_none());
        let b = cache
            .handle(Part::make(1, 1, &data, true).unwrap(), |_| unreachable!())
            .unwrap()
            .unwrap();
        assert_eq!(b.data, &bytes[PART..2 * PART]);
        let unauth = encode(Header::make(CLAIM), &[]);
        let ans = cache
            .handle(Part::make(2, 0, &unauth, true).unwrap(), |_| unreachable!())
            .unwrap()
            .unwrap();
        assert_eq!(ans.data[4], ERROR);
        assert!(cache.handle(a, |_| unreachable!()).unwrap().is_none())
    }
}
