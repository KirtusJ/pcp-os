//! HTTPS addresses for the native browser: typed text, absolute links and relative links.
use alloc::{format, string::String, vec::Vec};

/// Words typed in the address bar. A leading `?` searches the whole web instead.
pub const SEARCH: &str = "https://en.wikipedia.org/w/index.php?search=";
pub const WEB_SEARCH: &str = "https://lite.duckduckgo.com/lite/?q=";
const LONGEST: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    /// Path and query, percent-encoded, always starting with `/`.
    pub path: String,
    pub fragment: Option<String>,
}

/// A public DNS name. Single labels, numbers and names reserved for local use are refused.
pub fn public_name(host: &str) -> bool {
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

fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_graphic() && !b"\"<>\\^`{|}".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).filter(|h| bytes[i] == b'%' && h.iter().all(u8::is_ascii_hexdigit));
        if let Some(value) = hex.and_then(|h| core::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(value);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn scheme(text: &str) -> Option<(&str, &str)> {
    let (name, rest) = text.split_once(':')?;
    let ok = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    ok.then_some((name, rest))
}

fn without_dots(path: &str) -> String {
    let (path, query) = path.split_at(path.find('?').unwrap_or(path.len()));
    let mut kept: Vec<&str> = Vec::new();
    let count = path.split('/').count();
    for (i, part) in path.split('/').enumerate().skip(1) {
        let dots = part == "." || part == "..";
        if part == ".." {
            kept.pop();
        }
        if !dots {
            kept.push(part);
        } else if i == count - 1 {
            kept.push("");
        }
    }
    format!("/{}{query}", kept.join("/"))
}

impl Url {
    /// `http` is requested over HTTPS. Other schemes, ports and credentials are refused.
    fn absolute(name: &str, rest: &str) -> Result<Self, &'static str> {
        let secure = name.eq_ignore_ascii_case("https");
        if !secure && !name.eq_ignore_ascii_case("http") {
            return Err("only web addresses can be opened");
        }
        let rest = rest.strip_prefix("//").ok_or("invalid web address")?;
        let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let host = authority.strip_suffix(if secure { ":443" } else { ":80" }).unwrap_or(authority);
        let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
        if !public_name(&host) {
            return Err("not a public web address");
        }
        Self { host, path: String::from("/"), fragment: None }.at(tail)
    }
    fn at(&self, tail: &str) -> Result<Self, &'static str> {
        let (target, fragment) = match tail.split_once('#') {
            Some((t, f)) => (t, Some(decode(f))),
            None => (tail, None),
        };
        let old = self.path.split('?').next().unwrap_or("/");
        let path = match target.as_bytes().first() {
            None => self.path.clone(),
            Some(b'/') => String::from(target),
            Some(b'?') => format!("{old}{target}"),
            Some(_) => format!("{}/{target}", &old[..old.rfind('/').unwrap_or(0)]),
        };
        let path = encode(&without_dots(&path));
        if path.len() > LONGEST {
            return Err("web address too long");
        }
        Ok(Self { host: self.host.clone(), path, fragment })
    }
    pub fn join(&self, link: &str) -> Result<Self, &'static str> {
        let link: String = link.trim().chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
        let url = if let Some((name, rest)) = scheme(&link) {
            Self::absolute(name, rest)
        } else if link.starts_with("//") {
            Self::absolute("https", &link)
        } else {
            self.at(&link)
        }?;
        // Search results pass through a counting address. Go straight to the page it names.
        if url.host.ends_with("duckduckgo.com") && url.path.starts_with("/l/?") {
            let named = url.path[4..].split('&').find_map(|p| p.strip_prefix("uddg="));
            if let Some(target) = named.map(decode) {
                let (name, rest) = scheme(&target).ok_or("invalid search result")?;
                return Self::absolute(name, rest);
            }
        }
        Ok(url)
    }
    /// An address if the text looks like one, otherwise a web search for it.
    pub fn typed(text: &str) -> Result<Self, &'static str> {
        let text = text.trim();
        if text.is_empty() {
            return Err("nothing was typed");
        }
        if let Some((name, rest)) = scheme(text).filter(|(_, rest)| rest.starts_with("//")) {
            return Self::absolute(name, rest);
        }
        if !text.contains(' ') {
            if let Ok(url) = Self::absolute("https", &format!("//{text}")) {
                return Ok(url);
            }
        }
        let (prefix, text) = match text.strip_prefix('?') {
            Some(words) => (WEB_SEARCH, words.trim_start()),
            None => (SEARCH, text),
        };
        let query = encode(&text.replace('%', "%25").replace('+', "%2B").replace('&', "%26").replace('#', "%23").replace(' ', "+"));
        let (name, rest) = scheme(prefix).ok_or("invalid search address")?;
        Self::absolute(name, &format!("{rest}{query}"))
    }
    pub fn text(&self) -> String {
        match &self.fragment {
            Some(f) => format!("https://{}{}#{}", self.host, self.path, encode(f)),
            None => format!("https://{}{}", self.host, self.path),
        }
    }
    pub fn same_page(&self, other: &Self) -> bool {
        self.host == other.host && self.path == other.path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(link: &str) -> String {
        let base = Url::typed("https://a.example/b/c/d?q").unwrap();
        base.join(link).map_or_else(String::from, |u| u.text())
    }
    #[test]
    fn follows_the_rfc_3986_examples() {
        for (link, path) in [
            ("g", "/b/c/g"), ("./g", "/b/c/g"), ("g/", "/b/c/g/"), ("/g", "/g"), ("?y", "/b/c/d?y"),
            ("g?y", "/b/c/g?y"), ("#s", "/b/c/d?q#s"), ("g#s", "/b/c/g#s"), ("", "/b/c/d?q"), (".", "/b/c/"),
            ("..", "/b/"), ("../g", "/b/g"), ("../../g", "/g"), ("../../../g", "/g"), ("/./g", "/g"),
            ("g?y/../x", "/b/c/g?y/../x"), ("a b\u{e9}", "/b/c/a%20b%C3%A9"), ("%41", "/b/c/%41"),
        ] {
            assert_eq!(joined(link), format!("https://a.example{path}"), "{link}");
        }
        assert_eq!(joined("//Other.example"), "https://other.example/");
        assert_eq!(joined("http://o.example:80?x"), "https://o.example/?x");
    }
    #[test]
    fn refuses_other_schemes_and_local_or_ambiguous_hosts() {
        for link in ["javascript:alert(1)", "mailto:a@b.example", "data:text/html,x", "ftp://a.example/"] {
            assert_eq!(joined(link), "only web addresses can be opened", "{link}");
        }
        for link in [
            "//localhost/", "//127.0.0.1/", "//[::1]/", "//a.example:8443/", "//u:p@a.example/", "//metadata.google.internal/",
            "//a..example/", "//-a.example/", "//printer.local/", "//0x7f.1/", "//a\\b.example/",
        ] {
            assert_eq!(joined(link), "not a public web address", "{link}");
        }
    }
    #[test]
    fn nothing_can_add_a_header_line() {
        for text in ["https://a.example/x y\r\nHost: b", "https://a.example/?\u{0}\u{7f}"] {
            let url = Url::typed(text).unwrap();
            assert!(url.path.bytes().all(|b| b.is_ascii_graphic()));
        }
    }
    #[test]
    fn typed_text_is_an_address_or_a_search() {
        assert_eq!(Url::typed(" Example.com ").unwrap().text(), "https://example.com/");
        assert_eq!(Url::typed("example.com/a?b#c").unwrap().text(), "https://example.com/a?b#c");
        for (text, query) in [("rook bird", "rook+bird"), ("rook", "rook"), ("a&b #1 +", "a%26b+%231+%2B"), ("127.0.0.1", "127.0.0.1"), ("what: 100%", "what:+100%25")] {
            assert_eq!(Url::typed(text).unwrap().text(), format!("{SEARCH}{query}"), "{text}");
        }
        assert_eq!(Url::typed("? rook bird").unwrap().text(), format!("{WEB_SEARCH}rook+bird"));
        assert!(Url::typed("  ").is_err());
    }
    #[test]
    fn search_results_lead_to_the_named_page() {
        let base = Url::typed("?rook").unwrap();
        let link = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fen.wikipedia.org%2Fwiki%2FRook_(bird)%3Fa%3Db&rut=1";
        assert_eq!(base.join(link).unwrap().text(), "https://en.wikipedia.org/wiki/Rook_(bird)?a=b");
        assert!(base.join("//duckduckgo.com/l/?uddg=https%3A%2F%2Flocalhost%2F").is_err());
    }
}
