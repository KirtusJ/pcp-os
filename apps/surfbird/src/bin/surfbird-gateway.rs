//! Connects one TCP stream from a QEMU guest to port 443 of a public host.
//!
//! Usage: surfbird-gateway LOG any
//!        surfbird-gateway LOG HOST...
//!
//! QEMU starts one process for each guest connection (`guestfwd=...-cmd:`) with the stream as
//! standard input and output. The guest names a host with an HTTP CONNECT request. The host must
//! be a public DNS name and, unless `any` is given, one of those listed. If HTTPS_PROXY is set,
//! the connection is made through that proxy and never around it. Otherwise an address on the
//! local machine or a private network is refused. TLS stays between the guest and its peer.
use std::{
    fs::OpenOptions,
    io::{self, ErrorKind, Read, Write},
    net::{IpAddr, Shutdown, TcpStream, ToSocketAddrs},
    process::exit,
    thread,
    time::Duration,
};

const HEAD_MAX: usize = 8192;

fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

/// The same rule as the guest's `address::public_name`, checked again outside the guest.
fn public_name(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let last = labels[labels.len() - 1];
    host.len() <= 253
        && labels.len() > 1
        && !["local", "localhost", "internal", "arpa", "test", "invalid"].contains(&last)
        && last.bytes().any(|b| b.is_ascii_lowercase())
        && labels.iter().all(|l| {
            (1..=63).contains(&l.len())
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
        })
}

/// An address on the public Internet. IPv6 is limited to 2000::/3 without its embedded-IPv4 and
/// documentation ranges.
fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(matches!(a, 0 | 10 | 127 | 224..=255)
                || (a, b) == (169, 254)
                || (a, b) == (192, 168)
                || a == 172 && (16..32).contains(&b)
                || a == 100 && (64..128).contains(&b)
                || a == 198 && (18..20).contains(&b)
                || matches!((a, b, c), (192, 0, 0) | (192, 0, 2) | (198, 51, 100) | (203, 0, 113)))
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            a & 0xe000 == 0x2000 && a != 0x2002 && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        }
    }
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

fn dial(address: &str, allowed: fn(IpAddr) -> bool) -> io::Result<TcpStream> {
    let mut last = bad("no usable address");
    for target in address.to_socket_addrs()?.filter(|t| allowed(t.ip())) {
        match TcpStream::connect_timeout(&target, Duration::from_secs(10)) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Reads exactly one head, so no byte of what follows is lost.
fn read_head(mut from: impl Read) -> io::Result<Vec<u8>> {
    let (mut head, mut byte) = (Vec::new(), [0]);
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() == HEAD_MAX {
            return Err(bad("head too large"));
        }
        from.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    Ok(head)
}

fn connect_through(mut proxy: impl Read + Write, host: &str) -> io::Result<()> {
    write!(proxy, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n")?;
    let head = String::from_utf8_lossy(&read_head(&mut proxy)?).into_owned();
    let line = head.lines().next().unwrap_or_default();
    match line.split(' ').nth(1) {
        Some("200") if line.starts_with("HTTP/1.") => Ok(()),
        _ => Err(bad(&format!("proxy refused: {line}"))),
    }
}

fn open(host: &str, proxy: Option<&str>) -> io::Result<TcpStream> {
    let Some(url) = proxy else {
        return dial(&format!("{host}:443"), public_address);
    };
    let stream = dial(proxy_address(url)?, |_| true)?;
    stream.set_read_timeout(Some(Duration::from_secs(70)))?;
    connect_through(&stream, host)?;
    stream.set_read_timeout(None)?;
    Ok(stream)
}

/// The host in the guest's `CONNECT host:443` request.
fn asked(head: &[u8]) -> Option<&str> {
    let line = std::str::from_utf8(head).ok()?.split("\r\n").next()?;
    let host = line.strip_prefix("CONNECT ")?.strip_suffix(" HTTP/1.1")?.strip_suffix(":443")?;
    public_name(host).then_some(host)
}

fn pump(mut from: impl Read, mut to: impl Write) -> io::Result<u64> {
    let (mut buffer, mut count) = ([0; 16384], 0);
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(count);
        }
        to.write_all(&buffer[..n])?;
        to.flush()?;
        count += n as u64;
    }
}

fn serve(mut log: impl Write, allowed: &[String], proxy: Option<&str>) -> io::Result<()> {
    let (mut input, mut output) = (io::stdin(), io::stdout());
    let head = read_head(&mut input)?;
    let mut answer = |status: &str| -> io::Result<()> {
        write!(output, "HTTP/1.1 {status}\r\n\r\n")?;
        output.flush()
    };
    let Some(host) = asked(&head).filter(|h| allowed.is_empty() || allowed.iter().any(|a| a == h)) else {
        writeln!(log, "refused {}", String::from_utf8_lossy(&head).lines().next().unwrap_or_default().escape_debug())?;
        return answer("403 Forbidden");
    };
    let mut peer = match open(host, proxy) {
        Ok(peer) => peer,
        Err(e) => {
            writeln!(log, "failed {host}: {e}")?;
            return answer("502 Bad Gateway");
        }
    };
    answer("200 OK")?;
    writeln!(log, "opened {host}:443 {}", if proxy.is_some() { "through HTTPS_PROXY" } else { "directly" })?;
    let from_guest = peer.try_clone()?;
    // This thread ends with the process once the peer has nothing more to send.
    thread::spawn(move || {
        let _ = pump(io::stdin(), &from_guest);
        let _ = from_guest.shutdown(Shutdown::Write);
    });
    let count = pump(&mut peer, io::stdout());
    writeln!(log, "closed {host}, {count:?} bytes to the guest")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: surfbird-gateway LOG any | surfbird-gateway LOG HOST...";
    let [log, hosts @ ..] = args.as_slice() else {
        eprintln!("{usage}");
        exit(2);
    };
    let any = hosts == ["any"];
    if hosts.is_empty() || !(any || hosts.iter().all(|h| public_name(h))) {
        eprintln!("{usage}");
        exit(2);
    }
    let proxy = std::env::var("HTTPS_PROXY").ok().filter(|p| !p.is_empty());
    let done = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .and_then(|log| serve(log, if any { &[] } else { hosts }, proxy.as_deref()));
    exit(i32::from(done.is_err()));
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
    fn only_a_public_name_on_port_443_can_be_asked_for() {
        assert_eq!(asked(b"CONNECT en.wikipedia.org:443 HTTP/1.1\r\nHost: x\r\n\r\n"), Some("en.wikipedia.org"));
        for ask in ["GET / HTTP/1.1", "CONNECT a.example:80 HTTP/1.1", "CONNECT a.example HTTP/1.1", "CONNECT 127.0.0.1:443 HTTP/1.1",
                    "CONNECT localhost:443 HTTP/1.1", "CONNECT metadata.google.internal:443 HTTP/1.1", "CONNECT [::1]:443 HTTP/1.1",
                    "CONNECT A.example:443 HTTP/1.1", "CONNECT a.example b:443 HTTP/1.1", "CONNECT a..b:443 HTTP/1.1"] {
            assert_eq!(asked(format!("{ask}\r\n\r\n").as_bytes()), None, "{ask}");
        }
    }
    #[test]
    fn local_and_private_addresses_are_not_public() {
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "224.0.0.1",
                   "255.255.255.255", "::1", "::", "fe80::1", "fd00::1", "::ffff:127.0.0.1", "64:ff9b::7f00:1", "2002:7f00:1::", "2001:db8::1", "ff02::1"] {
            assert!(!public_address(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111", "2001:4860:4860::8888"] {
            assert!(public_address(ip.parse().unwrap()), "{ip}");
        }
    }
    #[test]
    fn checks_the_proxy() {
        assert_eq!(proxy_address("http://127.0.0.1:8080/").unwrap(), "127.0.0.1:8080");
        for url in ["https://p:1", "http://u:p@h:1", "http://h", "socks5://h:1"] {
            assert!(proxy_address(url).is_err(), "{url}");
        }
    }
}
