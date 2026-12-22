//! Bounded reading of one HTML page: its title and first substantial paragraph, as printable ASCII.
use crate::https_prefix::Framing;

pub const TITLE_MAX: usize = 120;
pub const TEXT_MAX: usize = 600;
const PARAGRAPH_MIN: usize = 60;

/// Removes HTTP framing from a response body that arrives in arbitrary pieces.
pub struct Body {
    framing: Framing,
    left: usize,
    line: [u8; 18],
    line_len: usize,
    after_data: bool,
    done: bool,
}
impl Body {
    pub fn new(framing: Framing) -> Self {
        let left = match framing {
            Framing::Fixed(n) => n,
            _ => 0,
        };
        Self {
            framing,
            left,
            line: [0; 18],
            line_len: 0,
            after_data: false,
            done: matches!(framing, Framing::Fixed(0)),
        }
    }
    pub fn done(&self) -> bool {
        self.done
    }
    /// Appends decoded bytes at `page[*used..]`. A page larger than the buffer is an error.
    pub fn feed(
        &mut self,
        mut input: &[u8],
        page: &mut [u8],
        used: &mut usize,
    ) -> Result<(), &'static str> {
        while !input.is_empty() {
            if self.done {
                return Err("bytes after the response body");
            }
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
            page.get_mut(*used..*used + take)
                .ok_or("page too large")?
                .copy_from_slice(&input[..take]);
            *used += take;
            input = &input[take..];
            if !matches!(self.framing, Framing::UntilClose) {
                self.left -= take;
                if self.left == 0 {
                    self.after_data = true;
                    self.done = matches!(self.framing, Framing::Fixed(_));
                }
            }
        }
        Ok(())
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
        let Some(digits) = line.strip_suffix(b"\r\n") else {
            return Ok(());
        };
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err("invalid chunk size");
        }
        self.left = core::str::from_utf8(digits)
            .ok()
            .and_then(|d| usize::from_str_radix(d, 16).ok())
            .ok_or("invalid chunk size")?;
        self.line_len = 0;
        // Trailers are not needed. The connection closes after this response.
        self.done = self.left == 0;
        Ok(())
    }
}

/// Printable ASCII with single spaces, cut at a fixed size.
pub struct Line<const N: usize> {
    bytes: [u8; N],
    length: usize,
    space: bool,
}
impl<const N: usize> Line<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            length: 0,
            space: false,
        }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }
    fn push(&mut self, c: char) {
        let byte = match c {
            c if c.is_whitespace() => {
                self.space = self.length > 0;
                return;
            }
            '\u{2018}' | '\u{2019}' => b'\'',
            '\u{201c}' | '\u{201d}' => b'"',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => b'-',
            '\u{200b}'..='\u{200f}' | '\u{feff}' => return,
            ' '..='~' => c as u8,
            _ => b'?',
        };
        if core::mem::take(&mut self.space) {
            self.put(b' ');
        }
        self.put(byte);
    }
    fn put(&mut self, byte: u8) {
        if let Some(slot) = self.bytes.get_mut(self.length) {
            *slot = byte;
            self.length += 1;
        }
    }
}

pub struct Article {
    pub title: Line<TITLE_MAX>,
    pub text: Line<TEXT_MAX>,
}

fn is_tag(page: &[u8], at: usize, name: &[u8]) -> bool {
    page.get(at + 1..at + 2 + name.len()).is_some_and(|t| {
        t[..name.len()].eq_ignore_ascii_case(name) && !t[name.len()].is_ascii_alphanumeric()
    })
}
/// The position after the tag or comment that starts at `at`. A quoted attribute value may contain `>`.
fn tag_end(page: &[u8], at: usize) -> Option<usize> {
    if page[at..].starts_with(b"<!--") {
        return Some(at + 4 + page[at + 4..].windows(3).position(|w| w == b"-->")? + 3);
    }
    let mut quote = None;
    for (i, &b) in page[at..].iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'>' => return Some(at + i + 1),
            // A quote opens a value only after `=`. Elsewhere it is an ordinary character.
            None if (b == b'"' || b == b'\'')
                && page[at..at + i].trim_ascii_end().ends_with(b"=") =>
            {
                quote = Some(b)
            }
            None => {}
        }
    }
    None
}
/// The inner bytes of the next `name` element and the position after them.
fn element<'a>(page: &'a [u8], from: usize, name: &[u8]) -> Option<(&'a [u8], usize)> {
    let mut at = from;
    loop {
        at += page.get(at..)?.iter().position(|&b| b == b'<')?;
        let start = tag_end(page, at)?;
        if is_tag(page, at, name) {
            let end = closing(page, start, name)?;
            return Some((&page[start..end], end));
        }
        at = match [b"script".as_slice(), b"style"].into_iter().find(|n| is_tag(page, at, n)) {
            Some(raw) => closing(page, start, raw)?,
            None => start,
        };
    }
}
fn closing(page: &[u8], from: usize, name: &[u8]) -> Option<usize> {
    let mut at = from;
    loop {
        at += page.get(at..)?.windows(2).position(|w| w == b"</")?;
        let tag = page.get(at + 2..at + 3 + name.len())?;
        if tag[..name.len()].eq_ignore_ascii_case(name) && !tag[name.len()].is_ascii_alphanumeric() {
            return Some(at);
        }
        at += 2;
    }
}

fn entity(source: &str) -> Option<(char, usize)> {
    let end = source.bytes().take(12).position(|b| b == b';')?;
    let name = &source[1..end];
    let c = if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => n.parse(),
        };
        char::from_u32(code.ok()?)?
    } else {
        match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => ' ',
            "ndash" | "mdash" => '-',
            _ => return None,
        }
    };
    Some((c, end + 1))
}

/// Text of an element without tags. The contents of `style`, `script` and `sup` are left out.
fn plain<const N: usize>(html: &[u8]) -> Line<N> {
    let mut line = Line::new();
    let mut at = 0;
    while at < html.len() {
        if html[at] == b'<' {
            let Some(start) = tag_end(html, at) else {
                break;
            };
            let skipped = [b"style".as_slice(), b"script", b"sup"]
                .into_iter()
                .find(|n| is_tag(html, at, n));
            at = match skipped {
                Some(name) => closing(html, start, name).unwrap_or(start),
                None => start,
            };
            continue;
        }
        let end = html[at..].iter().position(|&b| b == b'<').map_or(html.len(), |n| at + n);
        for piece in html[at..end].utf8_chunks() {
            let mut rest = piece.valid();
            while let Some(c) = rest.chars().next() {
                let (c, size) = match c {
                    '&' => entity(rest).unwrap_or(('&', 1)),
                    _ => (c, c.len_utf8()),
                };
                line.push(c);
                rest = &rest[size..];
            }
            if !piece.invalid().is_empty() {
                line.push('\u{fffd}');
            }
        }
        at = end;
    }
    line
}

/// `None` means the bytes so far do not yet hold a title and a complete, substantial paragraph.
pub fn read(page: &[u8]) -> Option<Article> {
    let (title, mut at) = element(page, 0, b"title")?;
    loop {
        let (inner, end) = element(page, at, b"p")?;
        let text = plain::<TEXT_MAX>(inner);
        if text.length >= PARAGRAPH_MIN {
            return Some(Article {
                title: plain(title),
                text,
            });
        }
        at = end;
    }
}

/// Splits a configured `host/path`. Both parts use a small ASCII alphabet, so
/// neither can add a header line or another host to the request.
pub fn address(config: &[u8]) -> Result<(&str, &str), &'static str> {
    let end = config.iter().position(|&b| b == 0).unwrap_or(config.len());
    let text = core::str::from_utf8(&config[..end]).map_err(|_| "invalid page address")?;
    let slash = text.find('/').ok_or("page address has no path")?;
    let (host, path) = text.split_at(slash);
    let host_ok = !host.is_empty()
        && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-.".contains(&b));
    let path_ok = path.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-._~()%,'?&=:!*".contains(&b));
    if config[end..].iter().any(|&b| b != 0) || !host_ok || !path_ok {
        return Err("invalid page address");
    }
    Ok((host, path))
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::{string::String, vec, vec::Vec};

    const PAGE: &str = "<!DOCTYPE html><html><head><title>Rook (bird) &#8211; Wiki</title><style>p{}</style></head>\
        <body><pre>x</pre><p class=\"empty\"></p><p>Short.</p><p>The <b>rook</b><style>.a{b:c}</style> \
        (<i>Corvus\n frugilegus</i>)<sup class=\"r\"><a>[1]</a></sup> is a member of the family Corvidae &amp; \
        nests in colonies \u{2013} caf\u{e9}s aside.</p><p>Later</p>";

    fn decode(framing: Framing, wire: &[u8], step: usize) -> Result<(Vec<u8>, bool), &'static str> {
        let (mut body, mut page, mut used) = (Body::new(framing), vec![0; 4096], 0);
        for piece in wire.chunks(step) {
            body.feed(piece, &mut page, &mut used)?;
        }
        page.truncate(used);
        Ok((page, body.done()))
    }

    #[test]
    fn finds_the_first_substantial_paragraph_only_when_complete() {
        let article = read(PAGE.as_bytes()).unwrap();
        assert_eq!(article.title.as_str(), "Rook (bird) - Wiki");
        assert_eq!(
            article.text.as_str(),
            "The rook (Corvus frugilegus) is a member of the family Corvidae & nests in colonies - caf?s aside."
        );
        let close = PAGE.find(" aside.</p>").unwrap() + " aside.</p>".len();
        for cut in 0..close {
            assert!(read(&PAGE.as_bytes()[..cut]).is_none(), "cut {cut}");
        }
        assert!(read(&PAGE.as_bytes()[..close]).is_some());
    }
    #[test]
    fn output_is_bounded_printable_ascii() {
        let page = std::format!("<title>{}</title><p>{}</p>", "t\u{1b}".repeat(900), "\u{7}a &#0; ".repeat(900));
        let article = read(page.as_bytes()).unwrap();
        assert_eq!(article.title.as_str().len(), TITLE_MAX);
        assert_eq!(article.text.as_str().len(), TEXT_MAX);
        assert!(article.title.as_str().bytes().chain(article.text.as_str().bytes()).all(|b| (32..127).contains(&b)));
    }
    #[test]
    fn removes_chunk_framing_at_every_split() {
        let mut wire = Vec::new();
        for part in PAGE.as_bytes().chunks(37) {
            wire.extend_from_slice(std::format!("{:x}\r\n", part.len()).as_bytes());
            wire.extend_from_slice(part);
            wire.extend_from_slice(b"\r\n");
        }
        wire.extend_from_slice(b"0\r\n");
        for step in 1..wire.len() {
            assert_eq!(decode(Framing::Chunked, &wire, step), Ok((PAGE.as_bytes().to_vec(), true)));
        }
    }
    #[test]
    fn refuses_bad_framing() {
        for wire in ["zz\r\n", "\r\n", "1;x=y\r\na", "1\r\nabc", "0\r\nx", "10000000000000000\r\n", "1\na\r\n0\r\n"] {
            assert!(decode(Framing::Chunked, wire.as_bytes(), 1).is_err(), "{wire}");
        }
        assert!(decode(Framing::Fixed(3), b"abcd", 1).is_err());
        assert_eq!(decode(Framing::Fixed(3), b"abc", 2), Ok((b"abc".to_vec(), true)));
        assert!(decode(Framing::Fixed(9999), &[b'a'; 5000], 100).is_err());
    }
    #[test]
    fn an_address_cannot_extend_the_request() {
        assert_eq!(address(b"en.wikipedia.org/wiki/Rook_(bird)\0\0"), Ok(("en.wikipedia.org", "/wiki/Rook_(bird)")));
        for bad in ["", "host", "/path", "a.b/x y", "a.b/x\r\nHost: c", "a.b:80/x", "A.b/x", "u@a.b/x", "a.b/x\0y"] {
            assert!(address(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(address(&[0xff, b'/']).is_err());
    }
    #[test]
    fn markup_inside_attributes_comments_and_scripts_is_not_content() {
        let long = "wrong ".repeat(20);
        let page = std::format!(
            "<title>T</title><!-- <p>{long}</p> --><script>'<p>{long}</p>'</script>\
             <div data-mw='{{\"a\":\"<ref name=\\\"x\\\">{long}</ref><p>{long}</p>\"}}' title=\"a>b\">\
             <p data-x = '>' class=it's>{}<span title=\"<sup>\">right</span></p></div>",
            "right ".repeat(20)
        );
        let article = read(page.as_bytes()).unwrap();
        assert!(article.text.as_str().starts_with("right right"));
        assert!(!article.text.as_str().contains("wrong") && article.text.as_str().ends_with("right right"));
    }
    #[test]
    fn unusual_markup_ends() {
        for page in ["<", "<title", "<title>", "<title>a</title", "<title>a</title><p", "<title>a</title><p>&", "</"] {
            assert!(read(page.as_bytes()).is_none());
        }
        let page = String::from("<title>a</title><p>& &; &bogus; &#xffffffff; ") + &"b".repeat(80) + "<sup>open</p>";
        assert!(read(page.as_bytes()).unwrap().text.as_str().starts_with("& &; &bogus; &#xffffffff; bbb"));
    }
}
