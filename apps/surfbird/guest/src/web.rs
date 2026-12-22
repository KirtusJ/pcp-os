//! A text browser for public HTTPS sites. Every page uses a new TCP and TLS connection that the
//! guest opens through a host gateway with an HTTP CONNECT request.
extern crate alloc;
use super::{
    https::{p256_wire, tls_error, BootClock},
    page_text::text,
    record, send,
    tcp::{network, Connection, Ethernet},
    Stream,
};
use alloc::{format, string::String, sync::Arc, vec::Vec};
use core::{
    alloc::{GlobalAlloc, Layout},
    cell::UnsafeCell,
    ptr::NonNull,
};
use linked_list_allocator::Heap;
use pcp_game_guest::{ink::Frame, load, log, sleep_us, time_us, Display};
use rustls::{
    client::UnbufferedClientConnection, pki_types::CertificateDer, unbuffered::ConnectionState,
    ClientConfig, RootCertStore,
};
use smoltcp::{
    iface::{Interface, SocketStorage},
    wire::Ipv4Address,
};
use surfbird_cable::{
    address::Url,
    reader::{html, latin, plain, Document, Kind, Row},
    response::{self, Body, Head},
};

/// The only peer on this network. QEMU connects it to a gateway process.
const GATEWAY: Ipv4Address = Ipv4Address::new(10, 0, 2, 100);
const PAGE_MAX: usize = 6 * 1024 * 1024;
const REDIRECTS: usize = 8;
const NO_REPLY: &str = "the site closed the connection without a reply";
const LINKS_REPORTED: usize = 600;
const KEPT_PAGES: usize = 8;
const HEAP: usize = 48 * 1024 * 1024;

struct Memory(UnsafeCell<Heap>);
#[repr(C, align(4096))]
struct Space(UnsafeCell<[u8; HEAP]>);
// The guest process has one thread and takes no interrupts.
unsafe impl Sync for Memory {}
unsafe impl Sync for Space {}
static SPACE: Space = Space(UnsafeCell::new([0; HEAP]));
#[global_allocator]
static MEMORY: Memory = Memory(UnsafeCell::new(Heap::empty()));
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let heap = &mut *self.0.get();
        if heap.size() == 0 {
            heap.init(SPACE.0.get().cast(), HEAP);
        }
        heap.allocate_first_fit(layout).map_or(core::ptr::null_mut(), NonNull::as_ptr)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        if let Some(at) = NonNull::new(at) {
            (*self.0.get()).deallocate(at, layout);
        }
    }
}

struct Buffers {
    page: [u8; PAGE_MAX],
    incoming: [u8; 65536],
    outgoing: [u8; 32768],
    rx: [u8; 65535],
    tx: [u8; 8192],
}
static mut BUFFERS: Buffers = Buffers {
    page: [0; PAGE_MAX],
    incoming: [0; 65536],
    outgoing: [0; 32768],
    rx: [0; 65535],
    tx: [0; 8192],
};

struct Network {
    link: Option<(Ethernet, Interface)>,
    port: u16,
    local: u16,
    tls: Arc<ClientConfig>,
}
struct Reply {
    head: Head,
    length: usize,
    cut: bool,
}

fn roots() -> Result<RootCertStore, &'static str> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // ca.cfg: two-byte big-endian length, one DER certificate, zero padding. It adds the
    // root of a proxy that signs its own certificates. Length zero adds nothing.
    let mut file = [0; 4096];
    if !load(b"ca.cfg\0", &mut file) {
        return Err("invalid ca.cfg");
    }
    let length = u16::from_be_bytes([file[0], file[1]]) as usize;
    if length > 0 {
        let der = file.get(2..2 + length).ok_or("invalid ca.cfg")?;
        roots.add(CertificateDer::from(der.to_vec())).map_err(|_| "unusable root certificate")?;
    }
    Ok(roots)
}

impl Network {
    fn new() -> Result<Self, &'static str> {
        let (device, iface, port, random) = network()?;
        let mut provider = rustls_rustcrypto::provider();
        p256_wire::restrict(&mut provider)?;
        let tls = ClientConfig::builder_with_details(Arc::new(provider), Arc::new(BootClock))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(tls_error)?
            .with_root_certificates(roots()?)
            .with_no_client_auth();
        Ok(Self { link: Some((device, iface)), port, local: random % 16384, tls: Arc::new(tls) })
    }
    fn get(&mut self, url: &Url, buffers: &mut Buffers) -> Result<Reply, &'static str> {
        let Buffers { page, incoming, outgoing, rx, tx } = buffers;
        let (device, iface) = self.link.take().ok_or("network unavailable")?;
        self.local = (self.local + 1) % 16384;
        let mut storage = [SocketStorage::EMPTY];
        let mut conn =
            Connection::open(device, iface, (GATEWAY, self.port), 49152 + self.local, rx, tx, &mut storage)?;
        let result = conn
            .wait()
            .and_then(|()| tunnel(&mut conn, &url.host))
            .and_then(|()| request(&mut conn, self.tls.clone(), url, page, incoming, outgoing));
        let closed = conn.close();
        self.link = Some((conn.device, conn.iface));
        closed.and(result)
    }
}

/// Ask the gateway for the host. Its reply is one short head, sent before any peer byte.
fn tunnel(stream: &mut impl Stream, host: &str) -> Result<(), &'static str> {
    let deadline = time_us() + 80_000_000;
    let ask = format!("CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n");
    send(stream, ask.as_bytes(), deadline)?;
    let (mut head, mut used) = ([0; 256], 0);
    while !head[..used].ends_with(b"\r\n\r\n") {
        if used == head.len() {
            return Err("invalid gateway reply");
        }
        stream.poll()?;
        let n = stream.read(&mut head[used..used + 1])?;
        used += n;
        if n == 0 {
            if time_us() >= deadline {
                return Err("gateway timeout");
            }
            sleep_us(1000);
        }
    }
    match head.get(..12) {
        Some(b"HTTP/1.1 200") => Ok(()),
        Some(b"HTTP/1.1 403") => Err("the gateway does not allow this site"),
        _ => Err("the site could not be reached"),
    }
}

fn request(
    stream: &mut impl Stream,
    config: Arc<ClientConfig>,
    url: &Url,
    page: &mut [u8],
    input: &mut [u8],
    output: &mut [u8],
) -> Result<Reply, &'static str> {
    let name = String::from(&*url.host).try_into().map_err(|_| "invalid TLS name")?;
    let mut tls = UnbufferedClientConnection::new(config, name).map_err(tls_error)?;
    let ask = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Surfbird/1 (text browser)\r\nAccept: text/html, text/plain;q=0.8\r\nAccept-Language: en\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
        url.path, url.host
    );
    let (mut have, mut encoded, mut requested) = (0, 0, false);
    let mut start = Vec::new();
    let mut found: Option<(Head, Body)> = None;
    let mut length = 0;
    let deadline = time_us() + 60_000_000;
    while time_us() < deadline {
        let status = tls.process_tls_records(&mut input[..have]);
        let mut discard = status.discard;
        let (mut need_read, mut ended) = (false, false);
        match status.state.map_err(tls_error)? {
            ConnectionState::EncodeTlsData(mut data) => {
                encoded += data.encode(&mut output[encoded..]).map_err(|_| "TLS encode overflow")?;
            }
            ConnectionState::TransmitTlsData(data) => {
                send(stream, &output[..encoded], deadline)?;
                data.done();
                encoded = 0;
            }
            ConnectionState::WriteTraffic(mut writer) if !requested => {
                log(b"SURFBIRD certificate chain and hostname verified\n");
                let n = writer.encrypt(ask.as_bytes(), output).map_err(|_| "TLS request overflow")?;
                send(stream, &output[..n], deadline)?;
                requested = true;
            }
            ConnectionState::BlockedHandshake | ConnectionState::WriteTraffic(_) => need_read = true,
            ConnectionState::ReadTraffic(mut reader) => {
                while let Some(data) = reader.next_record() {
                    let data = data.map_err(tls_error)?;
                    discard += data.discard;
                    let mut payload = data.payload;
                    let head_part;
                    if found.is_none() {
                        start.extend_from_slice(payload);
                        let Some(head) = response::head(&start)? else {
                            if start.len() > 65536 {
                                return Err("the site's reply headers are too large");
                            }
                            continue;
                        };
                        head_part = start.split_off(head.body);
                        payload = &head_part;
                        let body = Body::new(head.framing);
                        found = Some((head, body));
                    }
                    if let Some((_, body)) = &mut found {
                        if !body.feed(payload, page, &mut length)? {
                            let (head, _) = found.ok_or("missing reply")?;
                            return Ok(Reply { head, length, cut: true });
                        }
                    }
                }
            }
            ConnectionState::PeerClosed | ConnectionState::Closed => ended = true,
            _ => return Err("unexpected TLS state"),
        }
        // A redirect or an error can be acted on without waiting for its body.
        let finished = found.as_ref().is_some_and(|(h, b)| b.done() || (h.location.is_some() && h.status / 100 == 3));
        if finished || ended {
            let (head, body) = found.ok_or(NO_REPLY)?;
            let cut = ended && !body.close();
            return Ok(Reply { head, length, cut });
        }
        if discard > have {
            return Err("invalid TLS input accounting");
        }
        input.copy_within(discard..have, 0);
        have -= discard;
        if need_read {
            if have == input.len() {
                return Err("TLS input overflow");
            }
            loop {
                stream.poll()?;
                let Ok(n) = stream.read(&mut input[have..]) else {
                    // Closed without a TLS goodbye. What arrived may be incomplete.
                    let (head, body) = found.ok_or(NO_REPLY)?;
                    return Ok(Reply { head, length, cut: !body.done() });
                };
                if n > 0 {
                    have += n;
                    break;
                }
                if time_us() >= deadline {
                    return Err(if requested { "the site stopped sending" } else { "the site did not finish the TLS handshake" });
                }
                sleep_us(1000);
            }
        }
    }
    Err("the page took too long")
}

/// What is being typed: words to find on the page, or an address.
struct Line {
    find: bool,
    text: String,
}
struct Visit {
    url: Option<Url>,
    status: u16,
    doc: Document,
    rows: Vec<Row>,
    top: usize,
    focus: Option<usize>,
}

const COLUMNS: usize = 110;
const ROW: usize = 24;
const TOP: usize = 116;
const BG: u32 = 0x10252c;
const BAR: u32 = 0x1a363f;
const INK: u32 = 0xdce5e6;
const STRONG: u32 = 0xf7faf9;
const DIM: u32 = 0x9fb8bb;
const LINK: u32 = 0x79dcd3;

impl Visit {
    fn new(url: Option<Url>, status: u16, doc: Document) -> Self {
        let rows = doc.rows(COLUMNS);
        let mut visit = Self { url, status, doc, rows, top: 0, focus: None };
        visit.jump();
        visit
    }
    fn message(url: Option<Url>, title: &str, lines: &[&str]) -> Self {
        Self::new(url, 0, Document::message(title, lines))
    }
    /// Go to the place the address names, if the page has it.
    fn jump(&mut self) {
        let fragment = self.url.as_ref().and_then(|u| u.fragment.as_deref());
        if let Some(at) = fragment.and_then(|f| self.doc.anchor(f)) {
            self.show_text(at);
        } else if fragment.is_some_and(str::is_empty) {
            self.top = 0;
        } else if self.status == 200 && fragment.is_none() {
            // Menus stay above. Home shows them.
            self.show_text(self.doc.main);
        }
    }
    fn show_text(&mut self, at: usize) {
        self.top = self.row_of(at);
        self.focus = None;
    }
    fn row_of(&self, at: usize) -> usize {
        self.rows.partition_point(|r| r.end <= at && r.start < at).min(self.rows.len().saturating_sub(1))
    }
    fn scroll(&mut self, to: isize, visible: usize) {
        let last = self.rows.len().saturating_sub(visible);
        self.top = to.clamp(0, last as isize) as usize;
    }
    /// Show the next match. If it is in a link, select that link.
    fn find(&mut self, words: &str, after: Option<usize>, visible: usize) -> Option<usize> {
        let from = after.map_or_else(|| self.rows.get(self.top).map_or(0, |r| r.start), |at| at + 1);
        let at = self.doc.find(words, from)?;
        let row = self.row_of(at);
        if after.is_none() || row < self.top || row >= self.top + visible {
            self.scroll(row as isize - (visible / 3) as isize, visible);
        }
        self.focus = self.doc.links.iter().position(|l| l.start < at + words.len() && at < l.end);
        Some(at)
    }
    /// Tab moves between links, starting from what is on the screen.
    fn tab(&mut self, back: bool, visible: usize) {
        let links = &self.doc.links;
        let on_screen = |i: usize| (self.top..self.top + visible).contains(&self.row_of(links[i].start));
        let next = match self.focus.filter(|&i| on_screen(i)) {
            Some(i) if back => i.checked_sub(1),
            Some(i) => Some(i + 1),
            None if back => (0..links.len()).rev().find(|&i| self.row_of(links[i].start) < self.top + visible),
            None => (0..links.len()).find(|&i| self.row_of(links[i].start) >= self.top),
        };
        let Some(next) = next.filter(|&i| i < links.len()) else {
            return;
        };
        let row = self.row_of(links[next].start);
        self.focus = Some(next);
        if row < self.top || row >= self.top + visible {
            self.scroll(row as isize - (visible / 3) as isize, visible);
        }
    }
}

fn draw(display: &mut Display, visit: &Visit, typing: Option<&Line>, note: &str) -> usize {
    let mut visible = 0;
    display.draw(|px, w, h, pitch| {
        px.fill(BG);
        let mut f = Frame { px, pitch };
        let left = w.saturating_sub(COLUMNS * 10) / 2;
        let wide = COLUMNS * 10;
        visible = h.saturating_sub(TOP + 56) / ROW;
        let heading = if typing.is_some_and(|t| t.find) { "Find on this page" } else { "Surfbird" };
        text(&mut f, left, 14, heading, LINK);
        f.rect(left as i32 - 12, 40, wide as i32 + 24, 32, BAR);
        let address = visit.url.as_ref().map_or_else(String::new, Url::text);
        let shown = typing.map_or(&*address, |t| &t.text);
        // Show the end while typing and the start while reading.
        let from = if typing.is_some() { shown.len().saturating_sub(COLUMNS - 2) } else { 0 };
        let shown = &shown[from..shown.len().min(from + COLUMNS - 2)];
        text(&mut f, left, 46, shown, STRONG);
        if typing.is_some() {
            f.rect((left + shown.len() * 10) as i32 + 2, 45, 2, 22, LINK);
        }
        let title = &visit.doc.title[..visit.doc.title.len().min(COLUMNS)];
        text(&mut f, left, 82, title, DIM);
        for (i, row) in visit.rows.iter().skip(visit.top).take(visible).enumerate() {
            let y = TOP + i * ROW;
            let indent = if row.kind == Kind::Item { 20 } else { 0 };
            if row.kind == Kind::Item && row.first {
                f.rect(left as i32 + 4, y as i32 + 9, 5, 5, DIM);
            }
            if row.kind == Kind::Code {
                f.rect(left as i32 - 12, y as i32, wide as i32 + 24, ROW as i32, BAR);
            }
            let color = if row.kind == Kind::Heading { STRONG } else { INK };
            text(&mut f, left + indent, y, &visit.doc.text[row.start..row.end], color);
            if row.kind == Kind::Heading {
                f.rect(left as i32, y as i32 + 21, ((row.end - row.start) * 10) as i32, 1, DIM);
            }
            let first = visit.doc.links.partition_point(|l| l.end <= row.start);
            for (n, link) in visit.doc.links.iter().enumerate().skip(first) {
                if link.start >= row.end {
                    break;
                }
                let (a, b) = (link.start.max(row.start), link.end.min(row.end));
                let (x, size) = (left + indent + (a - row.start) * 10, (b - a) * 10);
                let focused = visit.focus == Some(n);
                f.rect(x as i32, y as i32, size as i32, 21, if focused { LINK } else { BG });
                text(&mut f, x, y, &visit.doc.text[a..b], if focused { BG } else { LINK });
                f.rect(x as i32, y as i32 + 21, size as i32, 1, LINK);
            }
        }
        let y = h.saturating_sub(40);
        f.rect(left as i32, y as i32 - 8, wide as i32, 1, BAR);
        let focused = visit.focus.map(|n| visit.doc.links[n].url.text());
        let help = "G Address  / Find  N Next  Tab Link  Enter Open  B Back  F Forward  R Reload  M Main text  Esc Exit";
        let foot = if note.is_empty() { focused.as_deref().unwrap_or(help) } else { note };
        text(&mut f, left, y, &foot[..foot.len().min(COLUMNS - 8)], DIM);
        let through = if visit.rows.len() <= visible { 100 } else { (visit.top + visible).min(visit.rows.len()) * 100 / visit.rows.len() };
        let place = format!("{through}%");
        text(&mut f, left + wide - place.len() * 10, y, &place, DIM);
    });
    visible
}

fn open(net: &mut Network, target: &Url) -> Visit {
    let buffers = unsafe { &mut *(&raw mut BUFFERS) };
    let mut url = target.clone();
    let fail = |url: &Url, why: &str| {
        record("page-error", why);
        Visit::message(Some(url.clone()), "This page could not be opened", &[why, "Press R to try again, B to go back or G for another address."])
    };
    for _ in 0..=REDIRECTS {
        record("open", &url.text());
        let mut result = net.get(&url, buffers);
        if matches!(result, Err(NO_REPLY)) {
            // Nothing was received, so asking once more cannot repeat an effect.
            record("retry", &url.text());
            sleep_us(50_000);
            result = net.get(&url, buffers);
        }
        let reply = match result {
            Ok(reply) => reply,
            Err(why) => return fail(&url, why),
        };
        record("status", &format!("{}", reply.head.status));
        if let Some(to) = reply.head.location.as_deref().filter(|_| reply.head.status / 100 == 3) {
            match url.join(to) {
                Ok(mut next) => {
                    next.fragment = next.fragment.or(url.fragment.take());
                    url = next;
                    continue;
                }
                Err(why) => return fail(&url, why),
            }
        }
        let bytes = &buffers.page[..reply.length];
        let source = if reply.head.latin { latin(bytes) } else { String::from_utf8_lossy(bytes).into_owned() };
        let mut doc = match reply.head.kind {
            Some(response::Kind::Html) => html(&source, &url),
            Some(response::Kind::Text) => plain(&source),
            None if reply.length == 0 => Document::message("The site sent an empty page", &[]),
            None => return fail(&url, "This file is not text, so it cannot be shown here."),
        };
        if doc.blocks.is_empty() {
            let title = core::mem::take(&mut doc.title);
            doc = Document::message(&title, &["This page has no text without scripts."]);
        }
        doc.cut |= reply.cut;
        record("page-bytes", &format!("{}", reply.length));
        return Visit::new(Some(url), reply.head.status, doc);
    }
    fail(&url, "The site redirected too many times.")
}

/// What a program driving the keyboard needs to know about the page on the screen.
fn report(visit: &Visit) {
    record("page", &visit.url.as_ref().map_or_else(String::new, Url::text));
    record("title", &visit.doc.title);
    record("text", &visit.doc.excerpt(900));
    let from = visit.doc.links.iter().position(|l| l.start >= visit.doc.main).unwrap_or(0);
    for (n, link) in visit.doc.links.iter().enumerate().skip(from).take(LINKS_REPORTED) {
        let words = visit.doc.text[link.start..link.end].replace('\n', " ");
        record("link", &format!("{n} {} {}", link.url.text(), &words[..words.len().min(100)]));
    }
    record("ready", &format!("{} {} {}", visit.status, visit.rows.len(), visit.doc.links.len()));
}

const PLAIN: &[u8; 58] = b"\0\x001234567890-=\0\0qwertyuiop[]\0\0asdfghjkl;'`\0\\zxcvbnm,./\0\0\0 ";
const SHIFT: &[u8; 58] = b"\0\0!@#$%^&*()_+\0\0QWERTYUIOP{}\0\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0\0\0 ";

pub(super) fn browse() -> Result<(), &'static str> {
    let mut display = Display::current();
    let mut net = Network::new()?;
    let mut first = [0; 256];
    if !load(b"url.cfg\0", &mut first) {
        return Err("invalid url.cfg");
    }
    let end = first.iter().position(|&b| b == 0).unwrap_or(first.len());
    let start = core::str::from_utf8(&first[..end]).map_err(|_| "invalid url.cfg")?;
    let welcome = Visit::message(
        None,
        "Welcome to Surfbird",
        &[
            "Press G, type an address such as example.com and press Enter.",
            "Other words search Wikipedia. Start with a question mark to search the web.",
            "Pages are shown as text and links. Scripts, pictures and forms are not supported.",
        ],
    );
    let mut history = alloc::vec![welcome];
    let mut at = 0;
    let mut typing: Option<Line> = None;
    let mut sought = String::new();
    let mut place = None;
    let mut go = if start.is_empty() { None } else { Some(Url::typed(start)?) };
    let mut replace = false;
    let mut visible = draw(&mut display, &history[at], None, "");
    record("ready", "0 0 0");
    loop {
        if let Some(url) = go.take() {
            let here = &mut history[at];
            // Another place on the page that is already open needs no request.
            let same = !replace && url.fragment.is_some() && here.status != 0 && here.url.as_ref().is_some_and(|u| u.same_page(&url));
            if same {
                here.url = Some(url);
                here.jump();
            } else {
                draw(&mut display, &history[at], Some(&Line { find: false, text: url.text() }), "Opening the page");
                let visit = open(&mut net, &url);
                if replace {
                    history[at] = visit;
                } else {
                    history.truncate(at + 1);
                    history.push(visit);
                    if history.len() > KEPT_PAGES {
                        history.remove(0);
                    }
                    at = history.len() - 1;
                }
            }
            replace = false;
            place = None;
            let note = if history[at].doc.cut { "This page is longer than Surfbird can show. The end is missing." } else { "" };
            visible = draw(&mut display, &history[at], None, note);
            report(&history[at]);
        }
        let Some(key) = display.next_press() else {
            sleep_us(3000);
            continue;
        };
        let mut note = "";
        if let Some(line) = &mut typing {
            match key {
                1 => typing = None,
                14 => {
                    line.text.pop();
                }
                28 if line.find => {
                    sought = core::mem::take(&mut line.text);
                    typing = None;
                    place = history[at].find(&sought, None, visible);
                    note = if place.is_some() { "" } else { "Not found on this page" };
                }
                28 => match Url::typed(&line.text) {
                    Ok(url) => {
                        go = Some(url);
                        typing = None;
                    }
                    Err(why) => note = why,
                },
                _ => {
                    let table = if display.held[42] || display.held[54] { SHIFT } else { PLAIN };
                    if let Some(&c) = table.get(key).filter(|&&c| c != 0 && line.text.len() < 1000) {
                        line.text.push(c as char);
                    }
                }
            }
        } else {
            let visit = &mut history[at];
            let (top, page) = (visit.top as isize, visible.saturating_sub(2) as isize);
            match key {
                1 => return Ok(()),
                34 => typing = Some(Line { find: false, text: String::new() }),
                53 => typing = Some(Line { find: true, text: String::new() }),
                49 => {
                    place = visit.find(&sought, place, visible);
                    note = if place.is_some() { "" } else { "Not found on this page" };
                }
                15 => visit.tab(display.held[42] || display.held[54], visible),
                28 => go = visit.focus.map(|n| visit.doc.links[n].url.clone()),
                19 => {
                    go = visit.url.clone();
                    replace = go.is_some();
                }
                50 => visit.show_text(visit.doc.main),
                72 => visit.scroll(top - 1, visible),
                80 => visit.scroll(top + 1, visible),
                73 => visit.scroll(top - page, visible),
                81 | 57 => visit.scroll(top + page, visible),
                71 => visit.scroll(0, visible),
                79 => visit.scroll(isize::MAX, visible),
                48 | 14 if at > 0 => {
                    at -= 1;
                    place = None;
                    report(&history[at]);
                }
                33 if at + 1 < history.len() => {
                    at += 1;
                    place = None;
                    report(&history[at]);
                }
                _ => continue,
            }
        }
        if go.is_none() {
            visible = draw(&mut display, &history[at], typing.as_ref(), note);
            record("view", &format!("{} {}", history[at].top, history[at].focus.map_or(-1, |n| n as isize)));
        }
    }
}
