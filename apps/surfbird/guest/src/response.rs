//! HTTP/1.1 response heads and body framing for the native browser.
use alloc::string::String;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Framing {
    Chunked,
    Fixed(usize),
    UntilClose,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Html,
    Text,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub location: Option<String>,
    pub kind: Option<Kind>,
    /// ISO-8859-1 or windows-1252. Everything else is read as UTF-8.
    pub latin: bool,
    pub framing: Framing,
    /// Position of the first body byte.
    pub body: usize,
}

/// `None` until the whole head has arrived.
pub fn head(bytes: &[u8]) -> Result<Option<Head>, &'static str> {
    let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Ok(None);
    };
    let mut lines = bytes[..end].split(|&b| b == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l));
    let line = lines.next().unwrap_or_default();
    let digits = line.get(9..12).filter(|d| {
        line.starts_with(b"HTTP/1.") && line[8] == b' ' && d.iter().all(u8::is_ascii_digit) && matches!(line.get(12), None | Some(b' '))
    });
    let status = digits.ok_or("invalid HTTP status line")?.iter().fold(0, |n, d| n * 10 + u16::from(d - b'0'));
    let mut out = Head { status, location: None, kind: None, latin: false, framing: Framing::UntilClose, body: end + 4 };
    let (mut length, mut chunked) = (None, false);
    for field in lines {
        let at = field.iter().position(|&b| b == b':').ok_or("invalid HTTP field")?;
        let (name, value) = (&field[..at], field[at + 1..].trim_ascii());
        if name.is_empty() || !name.iter().copied().all(super::token_byte) {
            return Err("invalid HTTP field name");
        }
        let is = |known: &str| name.eq_ignore_ascii_case(known.as_bytes());
        if is("Content-Length") {
            let n = core::str::from_utf8(value).ok().filter(|v| v.bytes().all(|b| b.is_ascii_digit()));
            let n = n.and_then(|v| v.parse::<usize>().ok()).ok_or("invalid content length")?;
            if length.is_some_and(|old| old != n) {
                return Err("conflicting content lengths");
            }
            length = Some(n);
        } else if is("Transfer-Encoding") {
            if chunked || !value.eq_ignore_ascii_case(b"chunked") {
                return Err("unsupported transfer encoding");
            }
            chunked = true;
        } else if is("Content-Encoding") && !value.eq_ignore_ascii_case(b"identity") {
            return Err("the site sent a compressed page");
        } else if is("Location") {
            out.location = core::str::from_utf8(value).ok().map(String::from);
        } else if is("Content-Type") {
            let value = String::from_utf8_lossy(value).to_ascii_lowercase();
            let mut parts = value.split(';').map(str::trim);
            out.kind = match parts.next().unwrap_or_default() {
                "text/html" | "application/xhtml+xml" => Some(Kind::Html),
                "application/json" => Some(Kind::Text),
                t if t.starts_with("text/") => Some(Kind::Text),
                _ => None,
            };
            let charset = parts.find_map(|p| p.strip_prefix("charset=")).unwrap_or_default();
            out.latin = matches!(charset.trim_matches('"'), "iso-8859-1" | "windows-1252" | "latin1");
        }
    }
    out.framing = match (chunked, length) {
        (true, Some(_)) => return Err("ambiguous HTTP framing"),
        (true, None) => Framing::Chunked,
        (false, Some(n)) => Framing::Fixed(n),
        (false, None) => Framing::UntilClose,
    };
    Ok(Some(out))
}

/// Removes HTTP framing from a response body that arrives in arbitrary pieces.
pub struct Body {
    framing: Framing,
    left: usize,
    line: [u8; 64],
    line_len: usize,
    after_data: bool,
    done: bool,
}
impl Body {
    pub fn new(framing: Framing) -> Self {
        let left = if let Framing::Fixed(n) = framing { n } else { 0 };
        Self { framing, left, line: [0; 64], line_len: 0, after_data: false, done: framing == Framing::Fixed(0) }
    }
    pub fn done(&self) -> bool {
        self.done
    }
    /// The peer closed the connection cleanly. False means the body was cut short.
    pub fn close(&self) -> bool {
        self.done || self.framing == Framing::UntilClose
    }
    /// Appends decoded bytes at `page[*used..]`. Returns false once the page is full.
    pub fn feed(&mut self, mut input: &[u8], page: &mut [u8], used: &mut usize) -> Result<bool, &'static str> {
        while !input.is_empty() && !self.done {
            let take = match self.framing {
                Framing::UntilClose => input.len(),
                Framing::Chunked if self.left == 0 => {
                    let byte = input[0];
                    input = &input[1..];
                    self.size_byte(byte)?;
                    continue;
                }
                _ => self.left.min(input.len()),
            };
            let room = take.min(page.len() - *used);
            page[*used..*used + room].copy_from_slice(&input[..room]);
            *used += room;
            if room < take {
                return Ok(false);
            }
            input = &input[take..];
            if self.framing != Framing::UntilClose {
                self.left -= take;
                if self.left == 0 {
                    self.after_data = true;
                    self.done = self.framing != Framing::Chunked;
                }
            }
        }
        Ok(true)
    }
    fn size_byte(&mut self, byte: u8) -> Result<(), &'static str> {
        *self.line.get_mut(self.line_len).ok_or("invalid chunk size")? = byte;
        self.line_len += 1;
        let line = &self.line[..self.line_len];
        if self.after_data {
            if !b"\r\n".starts_with(line) {
                return Err("invalid chunk end");
            }
            if line.len() == 2 {
                self.after_data = false;
                self.line_len = 0;
            }
            return Ok(());
        }
        let Some(line) = line.strip_suffix(b"\r\n") else {
            return Ok(());
        };
        // Extensions after a semicolon carry nothing this reader uses.
        let digits = line.split(|&b| b == b';').next().unwrap_or_default().trim_ascii_end();
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err("invalid chunk size");
        }
        let digits = core::str::from_utf8(digits).map_err(|_| "invalid chunk size")?;
        self.left = usize::from_str_radix(digits, 16).map_err(|_| "invalid chunk size")?;
        self.line_len = 0;
        // The connection is not reused, so trailers are ignored.
        self.done = self.left == 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec, vec::Vec};

    fn decode(framing: Framing, wire: &[u8], step: usize) -> Result<(Vec<u8>, bool), &'static str> {
        let (mut body, mut page, mut used) = (Body::new(framing), vec![0; 4096], 0);
        for piece in wire.chunks(step) {
            body.feed(piece, &mut page, &mut used)?;
        }
        page.truncate(used);
        Ok((page, body.done()))
    }
    #[test]
    fn reads_a_redirect_and_a_page() {
        let text = b"HTTP/1.1 301 Moved\r\nlocation: /new\r\nContent-Length: 0\r\n\r\n";
        for cut in 0..text.len() {
            assert_eq!(head(&text[..cut]), Ok(None));
        }
        let h = head(text).unwrap().unwrap();
        assert_eq!((h.status, h.location.as_deref(), h.framing), (301, Some("/new"), Framing::Fixed(0)));
        let h = head(b"HTTP/1.1 200\r\nContent-Type: Text/HTML; Charset=\"ISO-8859-1\"\r\nTransfer-Encoding: chunked\r\n\r\nx").unwrap().unwrap();
        assert_eq!((h.kind, h.latin, h.framing), (Some(Kind::Html), true, Framing::Chunked));
        assert_eq!(head(b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\n\r\n").unwrap().unwrap().kind, None);
    }
    #[test]
    fn refuses_ambiguous_or_malformed_heads() {
        for fields in ["Content-Length: 1\r\nTransfer-Encoding: chunked", "Content-Length: 1\r\nContent-Length: 2", "Content-Length: +1",
                       "Content-Encoding: gzip", "Transfer-Encoding: gzip", "Transfer-Encoding : chunked", " folded: x", "none"] {
            assert!(head(format!("HTTP/1.1 200 OK\r\n{fields}\r\n\r\n").as_bytes()).is_err(), "{fields}");
        }
        for line in ["HTTP/2 200", "HTTP/1.1 20", "HTTP/1.1 2000", "ICY 200 OK", ""] {
            assert!(head(format!("{line}\r\n\r\n").as_bytes()).is_err(), "{line}");
        }
    }
    #[test]
    fn removes_chunk_framing_at_every_split() {
        let page: Vec<u8> = (0..500u32).map(|n| (n * 7) as u8).collect();
        let mut wire = Vec::new();
        for part in page.chunks(37) {
            wire.extend_from_slice(format!("{:x};a=b\r\n", part.len()).as_bytes());
            wire.extend_from_slice(part);
            wire.extend_from_slice(b"\r\n");
        }
        wire.extend_from_slice(b"0\r\nTrailer: x\r\n\r\n");
        for step in 1..wire.len() {
            assert_eq!(decode(Framing::Chunked, &wire, step), Ok((page.clone(), true)));
        }
    }
    #[test]
    fn refuses_bad_framing_and_stops_at_a_full_page() {
        for wire in ["zz\r\n", "\r\n", "1\r\nabc", "10000000000000000\r\n", "1\na\r\n0\r\n"] {
            assert!(decode(Framing::Chunked, wire.as_bytes(), 1).is_err(), "{wire}");
        }
        let (mut page, mut used) = ([0; 4], 0);
        assert_eq!(Body::new(Framing::Fixed(9)).feed(b"abcdef", &mut page, &mut used), Ok(false));
        assert_eq!((&page, used), (b"abcd", 4));
        let mut cut = Body::new(Framing::Fixed(9));
        cut.feed(b"a", &mut [0; 9], &mut 0).unwrap();
        assert!(!cut.close() && Body::new(Framing::UntilClose).close());
    }
}
