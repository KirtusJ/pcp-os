//! Carries TCP from one QEMU guest to port 443 of one named host.
//!
//! Usage: surfbird-gateway HOST
//!
//! Prints `GATEWAY PORT` and listens on IPv4 loopback. The guest cannot choose
//! the destination. If HTTPS_PROXY is set, the connection is made through that
//! proxy with CONNECT and never around it. TLS stays between the guest and its peer.
use std::{
    io::{self, ErrorKind, Read, Write},
    net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs},
    process::exit,
    thread,
    time::Duration,
};

const REPLY_MAX: usize = 8192;

fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').count() > 1
        && host.split('.').all(|label| {
            !label.is_empty() && label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// `http://address:port` with an optional trailing slash.
fn proxy_address(url: &str) -> io::Result<&str> {
    let address = url.strip_prefix("http://").ok_or_else(|| bad("HTTPS_PROXY must start with http://"))?;
    let address = address.strip_suffix('/').unwrap_or(address);
    if address.contains(['@', '/']) || !address.contains(':') {
        return Err(bad("HTTPS_PROXY must be http://address:port without credentials"));
    }
    Ok(address)
}

fn dial(address: &str) -> io::Result<TcpStream> {
    let mut last = bad("address did not resolve");
    for target in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&target, Duration::from_secs(10)) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Reads exactly the reply head, so no byte of the tunnel is lost.
fn connect_through(mut proxy: impl Read + Write, host: &str) -> io::Result<()> {
    write!(proxy, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n")?;
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() == REPLY_MAX {
            return Err(bad("proxy reply too large"));
        }
        proxy.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    let line = String::from_utf8_lossy(&head);
    let line = line.lines().next().unwrap_or_default();
    match line.split(' ').nth(1) {
        Some("200") if line.starts_with("HTTP/1.") => Ok(()),
        _ => Err(bad(&format!("proxy refused {host}: {line}"))),
    }
}

fn open(host: &str, proxy: Option<&str>) -> io::Result<TcpStream> {
    let Some(url) = proxy else {
        return dial(&format!("{host}:443"));
    };
    let stream = dial(proxy_address(url)?)?;
    stream.set_read_timeout(Some(Duration::from_secs(70)))?;
    connect_through(&stream, host)?;
    stream.set_read_timeout(None)?;
    Ok(stream)
}

fn serve(mut guest: TcpStream, host: &str, proxy: Option<&str>) -> io::Result<()> {
    // QEMU connects when it starts. Wait for the guest's first bytes before using the network.
    let mut first = [0; 4096];
    let n = guest.read(&mut first)?;
    if n == 0 {
        return Ok(());
    }
    let mut peer = open(host, proxy)?;
    eprintln!("GATEWAY connected {host}:443 {}", if proxy.is_some() { "through HTTPS_PROXY" } else { "directly" });
    peer.write_all(&first[..n])?;
    let (mut from_peer, mut to_guest) = (peer.try_clone()?, guest.try_clone()?);
    let down = thread::spawn(move || {
        let count = io::copy(&mut from_peer, &mut to_guest);
        let _ = to_guest.shutdown(Shutdown::Write);
        count
    });
    let up = io::copy(&mut guest, &mut peer);
    let _ = peer.shutdown(Shutdown::Both);
    let down = down.join().map_err(|_| bad("relay thread failed"))?;
    eprintln!("GATEWAY closed, up {:?}, down {:?}", up.ok().map(|u| u + n as u64), down.ok());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [host] = args.as_slice() else {
        eprintln!("usage: surfbird-gateway HOST");
        exit(2);
    };
    if !valid_host(host) {
        eprintln!("HOST must be a lower-case DNS name");
        exit(2);
    }
    let proxy = std::env::var("HTTPS_PROXY").ok().filter(|p| !p.is_empty());
    let run = || -> io::Result<()> {
        if let Some(url) = &proxy {
            proxy_address(url)?;
        }
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        println!("GATEWAY {}", listener.local_addr()?.port());
        io::stdout().flush()?;
        for guest in listener.incoming() {
            if let Err(e) = guest.and_then(|g| serve(g, host, proxy.as_deref())) {
                eprintln!("GATEWAY error: {e}");
            }
        }
        Ok(())
    };
    if let Err(e) = run() {
        eprintln!("GATEWAY error: {e}");
        exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(&'static [u8], Vec<u8>);
    impl Read for Fake {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }
    impl Write for Fake {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.1.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_tunnel_starts_right_after_the_proxy_reply() {
        let mut fake = Fake(b"HTTP/1.1 200 OK\r\nX: y\r\n\r\nTLS", Vec::new());
        connect_through(&mut fake, "a.example").unwrap();
        assert_eq!(fake.0, b"TLS");
        assert_eq!(fake.1, b"CONNECT a.example:443 HTTP/1.1\r\nHost: a.example:443\r\n\r\n");
    }
    #[test]
    fn a_refusal_or_cut_reply_is_an_error() {
        for reply in [b"HTTP/1.1 403 Forbidden\r\n\r\n".as_slice(), b"HTTP/1.1 200 OK\r\n", b"200 200\r\n\r\n", b""] {
            assert!(connect_through(Fake(reply, Vec::new()), "a.example").is_err());
        }
    }
    #[test]
    fn checks_the_host_and_the_proxy() {
        assert!(valid_host("en.wikipedia.org"));
        for host in ["", "localhost", "a..b", "a.b:80", "a.b/c", "A.b", "a.b\r\nX: y"] {
            assert!(!valid_host(host), "{host}");
        }
        assert_eq!(proxy_address("http://127.0.0.1:8080/").unwrap(), "127.0.0.1:8080");
        for url in ["https://p:1", "http://u:p@h:1", "http://h", "socks5://h:1"] {
            assert!(proxy_address(url).is_err(), "{url}");
        }
    }
}
