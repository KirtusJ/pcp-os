//! HTML to readable text with links, for a display that has one ASCII typeface.
//! There is no scripting, styling or image decoding. Markup never becomes text.
use super::address::Url;
use alloc::{borrow::ToOwned, string::String, vec::Vec};

const TEXT_MAX: usize = 1 << 20;
const LINKS_MAX: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Paragraph,
    Item,
    Code,
}
#[derive(Debug)]
pub struct Block {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
}
#[derive(Debug)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub url: Url,
}
#[derive(Default, Debug)]
pub struct Document {
    pub title: String,
    /// Printable ASCII, plus newlines inside code blocks.
    pub text: String,
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    /// Element ids and the text position where each begins.
    pub anchors: Vec<(String, usize)>,
    /// Where the page's own content starts, after menus.
    pub main: usize,
    /// The page was longer than this reader keeps.
    pub cut: bool,
}

/// One line of the laid-out page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
    /// First row of its block, where an item shows its mark.
    pub first: bool,
}

fn ascii(c: char, out: &mut String) {
    let same = match c {
        ' '..='~' => {
            out.push(c);
            return;
        }
        '\u{c0}'..='\u{c5}' => "A",
        '\u{c6}' => "AE",
        '\u{c7}' => "C",
        '\u{c8}'..='\u{cb}' => "E",
        '\u{cc}'..='\u{cf}' => "I",
        '\u{d1}' => "N",
        '\u{d2}'..='\u{d6}' | '\u{d8}' => "O",
        '\u{d9}'..='\u{dc}' => "U",
        '\u{df}' => "ss",
        '\u{e0}'..='\u{e5}' | '\u{101}' | '\u{103}' | '\u{105}' => "a",
        '\u{e6}' => "ae",
        '\u{e7}' | '\u{107}' | '\u{10d}' => "c",
        '\u{e8}'..='\u{eb}' | '\u{113}' | '\u{119}' | '\u{11b}' => "e",
        '\u{ec}'..='\u{ef}' | '\u{12b}' | '\u{131}' => "i",
        '\u{142}' => "l",
        '\u{f1}' | '\u{144}' | '\u{148}' => "n",
        '\u{f2}'..='\u{f6}' | '\u{f8}' | '\u{14d}' | '\u{151}' => "o",
        '\u{153}' => "oe",
        '\u{159}' => "r",
        '\u{15b}' | '\u{15f}' | '\u{161}' => "s",
        '\u{f9}'..='\u{fc}' | '\u{16b}' | '\u{16f}' | '\u{171}' => "u",
        '\u{fd}' | '\u{ff}' => "y",
        '\u{17a}' | '\u{17c}' | '\u{17e}' => "z",
        '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
        '\u{2018}' | '\u{2019}' | '\u{2032}' => "'",
        '\u{201c}' | '\u{201d}' | '\u{2033}' | '\u{ab}' | '\u{bb}' => "\"",
        '\u{2022}' | '\u{b7}' => "*",
        '\u{2026}' => "...",
        '\u{2190}' => "<-",
        '\u{2192}' => "->",
        '\u{d7}' => "x",
        '\u{a9}' => "(c)",
        '\u{ae}' => "(R)",
        '\u{b0}' => " deg",
        '\u{b1}' => "+/-",
        '\u{a3}' => "GBP ",
        '\u{20ac}' => "EUR ",
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' => "",
        // A run of characters the typeface lacks becomes one mark.
        _ if out.ends_with('?') => "",
        _ => "?",
    };
    out.push_str(same);
}

fn entity(text: &str) -> Option<(char, usize)> {
    let end = text.bytes().take(12).position(|b| b == b';')?;
    let name = &text[1..end];
    let c = if let Some(n) = name.strip_prefix('#') {
        let code = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse(), |h| u32::from_str_radix(h, 16));
        char::from_u32(code.ok()?).unwrap_or('\u{fffd}')
    } else {
        match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" | "ensp" | "emsp" | "thinsp" => ' ',
            "ndash" | "mdash" | "minus" => '-',
            "lsquo" | "rsquo" => '\'',
            "ldquo" | "rdquo" | "laquo" | "raquo" => '"',
            "hellip" => '\u{2026}',
            "middot" | "bull" => '\u{2022}',
            "copy" => '\u{a9}',
            "reg" => '\u{ae}',
            "times" => '\u{d7}',
            "larr" => '\u{2190}',
            "rarr" => '\u{2192}',
            "deg" => '\u{b0}',
            "pound" => '\u{a3}',
            "euro" => '\u{20ac}',
            "shy" | "zwnj" | "zwj" => '\u{ad}',
            "eacute" => '\u{e9}',
            "egrave" => '\u{e8}',
            "aacute" => '\u{e1}',
            "agrave" => '\u{e0}',
            "ccedil" => '\u{e7}',
            "auml" => '\u{e4}',
            "ouml" => '\u{f6}',
            "uuml" => '\u{fc}',
            "oacute" => '\u{f3}',
            "iacute" => '\u{ed}',
            "ntilde" => '\u{f1}',
            _ => return None,
        }
    };
    Some((c, end + 1))
}

fn characters(mut text: &str, mut each: impl FnMut(char)) {
    while let Some(c) = text.chars().next() {
        let (c, size) = if c == '&' { entity(text).unwrap_or(('&', 1)) } else { (c, c.len_utf8()) };
        each(c);
        text = &text[size..];
    }
}

struct Tag<'a> {
    name: String,
    close: bool,
    attributes: &'a str,
}
impl Tag<'_> {
    fn get(&self, wanted: &str) -> Option<String> {
        let mut rest = self.attributes;
        loop {
            rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
            if rest.is_empty() {
                return None;
            }
            // A stray `=` starts a name, so every pass consumes something.
            let end = rest.char_indices().skip(1).find(|(_, c)| c.is_ascii_whitespace() || matches!(c, '=' | '/'));
            let (name, tail) = rest.split_at(end.map_or(rest.len(), |(i, _)| i));
            let after = tail.trim_ascii_start();
            let mut value = "";
            rest = after;
            if let Some(v) = after.strip_prefix('=') {
                let v = v.trim_ascii_start();
                (value, rest) = match v.chars().next() {
                    Some(q @ ('"' | '\'')) => v[1..].split_once(q).unwrap_or((&v[1..], "")),
                    _ => v.split_at(v.find(|c: char| c.is_ascii_whitespace()).unwrap_or(v.len())),
                };
            }
            if name.eq_ignore_ascii_case(wanted) {
                let mut out = String::new();
                characters(value, |c| out.push(c));
                return Some(out);
            }
        }
    }
}

/// Position after the tag at the start of `html`. A quoted value may contain `>`.
fn tag_end(html: &str) -> Option<usize> {
    let (mut quote, mut value) = (None, false);
    for (i, b) in html.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'>' => return Some(i + 1),
            None if value && (b == b'"' || b == b'\'') => quote = Some(b),
            None if b == b'=' => {
                value = true;
                continue;
            }
            None if b.is_ascii_whitespace() => continue,
            None => {}
        }
        value = false;
    }
    None
}

fn find_close(html: &str, name: &str) -> Option<usize> {
    let bytes = html.as_bytes();
    (0..bytes.len().saturating_sub(name.len() + 1)).find(|&i| {
        bytes[i] == b'<'
            && bytes[i + 1] == b'/'
            && bytes[i + 2..].len() >= name.len()
            && bytes[i + 2..i + 2 + name.len()].eq_ignore_ascii_case(name.as_bytes())
            && !bytes.get(i + 2 + name.len()).is_some_and(u8::is_ascii_alphanumeric)
    })
}

struct Builder {
    base: Url,
    doc: Document,
    start: usize,
    kind: Kind,
    code: usize,
    space: bool,
    link: Option<(usize, Url)>,
    article: bool,
}
impl Builder {
    fn full(&self) -> bool {
        self.doc.text.len() >= TEXT_MAX
    }
    fn flush(&mut self) {
        let end = self.doc.text.len();
        if self.doc.text[self.start..].bytes().any(|b| b != b' ' && b != b'\n') {
            self.doc.blocks.push(Block { kind: self.kind, start: self.start, end });
        }
        self.start = end;
        self.space = false;
        self.kind = if self.code > 0 { Kind::Code } else { Kind::Paragraph };
    }
    fn write(&mut self, text: &str) {
        characters(text, |c| {
            if self.code > 0 && (c == '\n' || c == '\t') {
                self.doc.text.push_str(if c == '\n' { "\n" } else { "    " });
            } else if c.is_whitespace() && self.code == 0 {
                self.space = true;
            } else {
                if self.space && self.doc.text.len() > self.start {
                    self.doc.text.push(' ');
                }
                self.space = false;
                ascii(if c.is_whitespace() { ' ' } else { c }, &mut self.doc.text);
            }
        });
    }
    fn end_link(&mut self) {
        let Some((start, url)) = self.link.take() else {
            return;
        };
        let text = &self.doc.text[start..];
        let lead = text.len() - text.trim_start().len();
        if !text.trim().is_empty() && self.doc.links.len() < LINKS_MAX {
            self.doc.links.push(Link { start: start + lead, end: start + text.trim_end().len(), url });
        }
    }
    fn tag(&mut self, tag: &Tag) {
        if !tag.close {
            if let Some(id) = tag.get("id").filter(|id| !id.is_empty()) {
                self.doc.anchors.push((id, self.doc.text.len()));
            }
        }
        match tag.name.as_str() {
            "a" => {
                self.end_link();
                if !tag.close {
                    if let Some(name) = tag.get("name") {
                        self.doc.anchors.push((name, self.doc.text.len()));
                    }
                    if let Some(url) = tag.get("href").and_then(|h| self.base.join(&h).ok()) {
                        // Sites often separate neighbouring links with styling alone.
                        self.space |= self.doc.links.last().is_some_and(|l| l.end == self.doc.text.len());
                        self.link = Some((self.doc.text.len(), url));
                    }
                }
            }
            "base" => {
                if let Some(url) = tag.get("href").and_then(|h| self.base.join(&h).ok()) {
                    self.base = url;
                }
            }
            "img" => {
                // Only a linked picture needs words, so that the link can be seen and followed.
                if let Some(alt) = tag.get("alt").filter(|a| self.link.is_some() && !a.trim().is_empty()) {
                    self.write(&alt.replace('&', "&amp;"));
                }
            }
            "td" | "th" => {
                if self.doc.text.len() > self.start {
                    self.doc.text.push(' ');
                    self.space = true;
                }
            }
            "br" if self.code > 0 => self.doc.text.push('\n'),
            "pre" => {
                self.flush();
                self.code = if tag.close { self.code.saturating_sub(1) } else { self.code + 1 };
                self.kind = if self.code > 0 { Kind::Code } else { Kind::Paragraph };
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.flush();
                if !tag.close {
                    self.kind = Kind::Heading;
                    if tag.name == "h1" && !self.article && self.doc.main == 0 {
                        self.doc.main = self.doc.text.len();
                    }
                }
            }
            "li" | "dt" | "dd" => {
                self.flush();
                if !tag.close {
                    self.kind = Kind::Item;
                }
            }
            "main" | "article" => {
                self.flush();
                if !tag.close && !self.article {
                    self.article = true;
                    self.doc.main = self.doc.text.len();
                }
            }
            "p" | "div" | "section" | "header" | "footer" | "nav" | "aside" | "ul" | "ol" | "dl" | "table" | "tr"
            | "caption" | "thead" | "tbody" | "blockquote" | "figure" | "figcaption" | "form" | "fieldset" | "br"
            | "hr" | "body" | "center" | "address" | "details" | "summary" | "option" => {
                // A paragraph inside a list item or heading keeps that block's look until text appears.
                let (kind, empty) = (self.kind, self.doc.text[self.start..].trim().is_empty());
                self.flush();
                if empty && !tag.close && self.code == 0 {
                    self.kind = kind;
                }
            }
            _ => {}
        }
    }
}

/// Text that belongs to a program, a picture or a control rather than to the page.
const SKIPPED: [&str; 9] = ["script", "style", "svg", "template", "textarea", "select", "iframe", "math", "button"];

pub fn html(source: &str, url: &Url) -> Document {
    let mut b = Builder {
        base: url.clone(),
        doc: Document::default(),
        start: 0,
        kind: Kind::Paragraph,
        code: 0,
        space: false,
        link: None,
        article: false,
    };
    let mut rest = source;
    while !rest.is_empty() && !b.full() {
        let at = rest.find('<').unwrap_or(rest.len());
        b.write(&rest[..at]);
        rest = &rest[at..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |n| &comment[n + 3..]);
            continue;
        }
        let Some(second) = rest.as_bytes().get(1) else {
            break;
        };
        if !(second.is_ascii_alphabetic() || b"/!?".contains(second)) {
            b.write("<");
            rest = &rest[1..];
            continue;
        }
        let Some(end) = tag_end(rest) else {
            break;
        };
        let inner = &rest[1..end - 1];
        rest = &rest[end..];
        let (close, inner) = inner.strip_prefix('/').map_or((false, inner), |i| (true, i));
        let split = inner.find(|c: char| c.is_ascii_whitespace() || c == '/').unwrap_or(inner.len());
        let tag = Tag { name: inner[..split].to_ascii_lowercase(), close, attributes: &inner[split..] };
        if !close && tag.name == "title" {
            let end = find_close(rest, "title").unwrap_or(rest.len());
            if b.doc.title.is_empty() {
                let mut title = String::new();
                characters(&rest[..end], |c| ascii(if c.is_whitespace() { ' ' } else { c }, &mut title));
                b.doc.title = title.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
            }
            rest = &rest[end..];
        } else if !close && SKIPPED.contains(&tag.name.as_str()) && !inner.ends_with('/') {
            rest = find_close(rest, &tag.name).map_or("", |n| &rest[n..]);
        } else {
            b.tag(&tag);
        }
    }
    b.end_link();
    b.flush();
    b.doc.cut = b.full();
    b.doc
}

pub fn plain(source: &str) -> Document {
    let mut doc = Document::default();
    for c in source.chars() {
        if doc.text.len() >= TEXT_MAX {
            doc.cut = true;
            break;
        }
        match c {
            '\n' => doc.text.push('\n'),
            '\t' => doc.text.push_str("    "),
            '\r' => {}
            c => ascii(c, &mut doc.text),
        }
    }
    doc.blocks.push(Block { kind: Kind::Code, start: 0, end: doc.text.len() });
    doc
}

/// Windows-1252, whose only difference from ISO-8859-1 that matters here is its punctuation.
pub fn latin(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x80 => '\u{20ac}',
            0x85 => '\u{2026}',
            0x91 | 0x92 => '\'',
            0x93 | 0x94 => '"',
            0x95 => '\u{2022}',
            0x96 | 0x97 => '-',
            b => b as char,
        })
        .collect()
}

impl Document {
    pub fn rows(&self, width: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut before: Option<Kind> = None;
        for block in &self.blocks {
            if before.is_some_and(|k| k != Kind::Item || block.kind != Kind::Item) {
                rows.push(Row { start: block.start, end: block.start, kind: Kind::Paragraph, first: false });
            }
            before = Some(block.kind);
            let width = if block.kind == Kind::Item { width - 2 } else { width };
            let mut first = true;
            let mut at = block.start;
            for line in self.text[block.start..block.end].split('\n') {
                let mut left = line;
                loop {
                    let mut size = left.len();
                    if size > width {
                        size = left[..width + 1].rfind(' ').filter(|&n| n > 0).unwrap_or(width);
                    }
                    let from = at + line.len() - left.len();
                    rows.push(Row { start: from, end: from + size, kind: block.kind, first });
                    first = false;
                    left = &left[size..];
                    if block.kind != Kind::Code {
                        left = left.trim_start();
                    }
                    if left.is_empty() {
                        break;
                    }
                }
                at += line.len() + 1;
            }
        }
        rows
    }
    pub fn anchor(&self, name: &str) -> Option<usize> {
        self.anchors.iter().find(|(id, _)| id == name).map(|(_, at)| *at)
    }
    /// The next place at or after `from` that holds `words`, wrapping to the top. Case is ignored.
    pub fn find(&self, words: &str, from: usize) -> Option<usize> {
        let (text, words) = (self.text.as_bytes(), words.as_bytes());
        if words.is_empty() || words.len() > text.len() {
            return None;
        }
        let last = text.len() - words.len() + 1;
        let from = from.min(last);
        (from..last).chain(0..from).find(|&i| text[i..i + words.len()].eq_ignore_ascii_case(words))
    }
    /// Text from the start of the page's own content, on one line.
    pub fn excerpt(&self, most: usize) -> String {
        let mut out = String::new();
        // Prefer the first real paragraph after the heading over labels and notes.
        let from = self
            .blocks
            .iter()
            .find(|b| b.start >= self.main && b.kind == Kind::Paragraph && b.end - b.start >= 80)
            .map_or(self.main, |b| b.start);
        let blocks = self.blocks.iter().filter(|b| b.end > from);
        for word in blocks.flat_map(|b| self.text[b.start.max(from)..b.end].split_ascii_whitespace()) {
            if out.len() + word.len() + 1 > most {
                break;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
        out
    }
    pub fn message(title: &str, lines: &[&str]) -> Self {
        let mut doc = Self { title: title.to_owned(), ..Self::default() };
        for (i, line) in core::iter::once(&title).chain(lines).enumerate() {
            let start = doc.text.len();
            doc.text.push_str(line);
            let kind = if i == 0 { Kind::Heading } else { Kind::Paragraph };
            doc.blocks.push(Block { kind, start, end: doc.text.len() });
        }
        doc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    fn page(source: &str) -> Document {
        html(source, &Url::typed("https://a.example/dir/page").unwrap())
    }
    fn blocks(doc: &Document) -> Vec<(Kind, &str)> {
        doc.blocks.iter().map(|b| (b.kind, &doc.text[b.start..b.end])).collect()
    }
    #[test]
    fn keeps_structure_and_drops_programs() {
        let doc = page(
            "<!DOCTYPE html><title>A &amp; B\n caf\u{e9}</title><style>p{}</style><!-- <p>no</p> --><nav>Menu</nav>\
             <h1>Head</h1><p>One <b>two</b>\n three&nbsp;&#8211; \u{4e2d}\u{6587} x<script>if(a<b){'</p>'}</script><p>Next<br>line\
             <ul><li><p>First</p></li><li>Second</ul><pre>a  b\n\tc</pre><svg><title>no</title></svg>1 < 2",
        );
        assert_eq!(doc.title, "A & B cafe");
        assert_eq!(
            blocks(&doc),
            [
                (Kind::Paragraph, "Menu"),
                (Kind::Heading, "Head"),
                (Kind::Paragraph, "One two three - ? x"),
                (Kind::Paragraph, "Next"),
                (Kind::Paragraph, "line"),
                (Kind::Item, "First"),
                (Kind::Item, "Second"),
                (Kind::Code, "a  b\n    c"),
                (Kind::Paragraph, "1 < 2"),
            ]
        );
        assert_eq!(&doc.text[doc.main..doc.main + 4], "Head");
        assert_eq!(doc.excerpt(30), "Head One two three - ? x Next");
    }
    #[test]
    fn links_keep_their_words_and_targets() {
        let doc = page(
            "<a href='x?a=1&amp;b=2'> One </a> <a href=/two>Two<a href=\"javascript:x\">bad</a> <a href='#s'><img alt='Pic > a'></a>\
             <a href='/empty'></a><a data-x='<a href=/no>' href='/q'>Q</a><p id=s>Here",
        );
        let links: Vec<_> = doc.links.iter().map(|l| (&doc.text[l.start..l.end], l.url.text())).collect();
        assert_eq!(
            links,
            [
                ("One", "https://a.example/dir/x?a=1&b=2".into()),
                ("Two", "https://a.example/two".into()),
                ("Pic > a", "https://a.example/dir/page#s".into()),
                ("Q", "https://a.example/q".into()),
            ]
        );
        assert_eq!(&doc.text[doc.anchor("s").unwrap()..], "Here");
        assert!(doc.text.starts_with("One Twobad Pic > a Q"), "{}", doc.text);
    }
    #[test]
    fn find_ignores_case_and_wraps() {
        let doc = page("<p>Rook and rook</p>");
        assert_eq!([doc.find("ROOK", 0), doc.find("rook", 1), doc.find("rook", 10)], [Some(0), Some(9), Some(0)]);
        assert_eq!([doc.find("", 0), doc.find("rooks", 99), doc.find(&"r".repeat(99), 0)], [None; 3]);
    }
    #[test]
    fn base_changes_later_links() {
        let doc = page("<base href='/other/'><a href=x>x</a>");
        assert_eq!(doc.links[0].url.text(), "https://a.example/other/x");
    }
    #[test]
    fn rows_cover_every_word_within_the_width() {
        let text = format!("<p>{} {}</p><li>{}</li><li>b</li>", "word ".repeat(40), "x".repeat(75), "item ".repeat(9));
        let doc = page(&text);
        for width in 8..60 {
            let rows = doc.rows(width);
            assert!(rows.iter().all(|r| r.end - r.start <= width));
            let shown: String = rows.iter().flat_map(|r| doc.text[r.start..r.end].chars()).filter(|c| *c != ' ').collect();
            assert_eq!(shown, doc.text.replace(' ', ""));
        }
    }
    #[test]
    fn any_cut_or_damage_still_ends_with_printable_text() {
        let source = "<html><title>t\u{e9}</title><p class='a>b' x=\"y\">T&eacute;xt &#x41; &#99999999; &bogus; <a href='//b.example/\u{e9}'>l\u{ec}nk</a><!-- c --><pre>\t\u{1}z\n</pre><td>a<td>b</html>";
        for (i, _) in source.char_indices() {
            for part in [&source[..i], &source[i..]] {
                let doc = page(part);
                assert!(doc.text.bytes().all(|b| b == b'\n' || (32..127).contains(&b)), "{part}: {:?}", doc.text);
                assert!(doc.title.bytes().all(|b| (32..127).contains(&b)));
                doc.rows(20);
                doc.excerpt(50);
            }
        }
        for odd in ["<a =x= href=/y>z", "<a href>z", "<a href=>z", "<p =\"", "</", "<!", "<a/b/=//>z", "< p>"] {
            page(odd);
        }
    }
    #[test]
    fn long_pages_are_cut_and_say_so() {
        let doc = page(&"<p>some words here</p>".repeat(90_000));
        assert!(doc.cut && doc.text.len() < TEXT_MAX + 100);
        assert!(!page("<p>x").cut);
        assert!(plain(&"x\n".repeat(TEXT_MAX)).cut);
    }
}
