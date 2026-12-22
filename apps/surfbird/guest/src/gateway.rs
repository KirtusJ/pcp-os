//! One HTTPS page through a host gateway. The guest runs TCP, TLS and HTTP itself.
//! The gateway sees the guest's TLS records and chooses only where to carry them.
extern crate alloc;
use super::{
    https::{p256_wire, tls_error, BootClock},
    page_text::text,
    record, send, Stream, H, PIXELS, W,
};
use alloc::{format, sync::Arc};
use pcp_game_guest::{ink::Frame, load, log, sleep_us, time_us, Display};
use rustls::{
    client::UnbufferedClientConnection, pki_types::CertificateDer, unbuffered::ConnectionState,
    ClientConfig, RootCertStore,
};
use surfbird_cable::{
    article::{address, read, Article, Body},
    https_prefix::document_headers,
};

/// The only peer on this network. QEMU forwards it to the gateway process.
pub(super) const ADDRESS: [u8; 4] = [10, 0, 2, 100];
const PAGE_MAX: usize = 1024 * 1024;
static mut PAGE: [u8; PAGE_MAX] = [0; PAGE_MAX];
static mut URL: [u8; 256] = [0; 256];
static mut INCOMING: [u8; 32768] = [0; 32768];
static mut OUTGOING: [u8; 32768] = [0; 32768];
static mut HEAD: [u8; 32768] = [0; 32768];

fn roots() -> Result<RootCertStore, &'static str> {
    let mut roots = RootCertStore::empty();
    // ca.cfg: two-byte big-endian length, one DER certificate, zero padding.
    // It replaces the public roots, for a network whose proxy signs its own certificates.
    let mut file = [0; 4096];
    if !load(b"ca.cfg\0", &mut file) {
        return Err("invalid ca.cfg");
    }
    let length = u16::from_be_bytes([file[0], file[1]]) as usize;
    if length == 0 {
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    } else {
        let der = file.get(2..2 + length).ok_or("invalid ca.cfg")?;
        roots
            .add(CertificateDer::from(der.to_vec()))
            .map_err(|_| "unusable root certificate")?;
    }
    Ok(roots)
}

pub(super) fn visit(stream: &mut impl Stream) -> Result<Article, &'static str> {
    let url = unsafe { &mut *(&raw mut URL) };
    if !load(b"url.cfg\0", url) {
        return Err("invalid url.cfg");
    }
    let (host, path) = address(url)?;
    let mut provider = rustls_rustcrypto::provider();
    p256_wire::restrict(&mut provider)?;
    let config = ClientConfig::builder_with_details(Arc::new(provider), Arc::new(BootClock))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(tls_error)?
        .with_root_certificates(roots()?)
        .with_no_client_auth();
    let name = host.try_into().map_err(|_| "invalid TLS name")?;
    let mut tls = UnbufferedClientConnection::new(Arc::new(config), name).map_err(tls_error)?;
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Surfbird-native-HTTPS-probe/1\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
    );
    let input = unsafe { &mut *(&raw mut INCOMING) };
    let output = unsafe { &mut *(&raw mut OUTGOING) };
    let head = unsafe { &mut *(&raw mut HEAD) };
    let page = unsafe { &mut *(&raw mut PAGE) };
    let (mut have, mut encoded, mut head_len, mut used, mut looked) = (0, 0, 0, 0, 0);
    let mut requested = false;
    let mut body: Option<Body> = None;
    let deadline = time_us() + 90_000_000;
    while time_us() < deadline {
        let status = tls.process_tls_records(&mut input[..have]);
        let mut discard = status.discard;
        let mut need_read = false;
        match status.state.map_err(tls_error)? {
            ConnectionState::EncodeTlsData(mut data) => {
                encoded += data
                    .encode(&mut output[encoded..])
                    .map_err(|_| "TLS encode overflow")?;
            }
            ConnectionState::TransmitTlsData(data) => {
                send(stream, &output[..encoded], deadline)?;
                data.done();
                encoded = 0;
            }
            ConnectionState::WriteTraffic(mut writer) if !requested => {
                log(b"SURFBIRD certificate chain and hostname verified\n");
                let n = writer
                    .encrypt(request.as_bytes(), output)
                    .map_err(|_| "TLS request overflow")?;
                send(stream, &output[..n], deadline)?;
                requested = true;
            }
            ConnectionState::BlockedHandshake | ConnectionState::WriteTraffic(_) => need_read = true,
            ConnectionState::ReadTraffic(mut reader) => {
                while let Some(data) = reader.next_record() {
                    let data = data.map_err(tls_error)?;
                    discard += data.discard;
                    let mut payload = data.payload;
                    if body.is_none() {
                        let before = head_len;
                        let n = payload.len().min(head.len() - before);
                        head[before..before + n].copy_from_slice(&payload[..n]);
                        head_len += n;
                        match document_headers(&head[..head_len])? {
                            Some((line, start, framing)) => {
                                record("HTTPS", core::str::from_utf8(line).map_err(|_| "invalid status")?);
                                payload = &payload[start - before..];
                                body = Some(Body::new(framing));
                            }
                            None if head_len == head.len() => return Err("HTTPS response headers too large"),
                            None => continue,
                        }
                    }
                    if let Some(body) = &mut body {
                        body.feed(payload, page, &mut used)?;
                    }
                }
            }
            _ => return Err("TLS closed before a readable paragraph"),
        }
        if discard > have {
            return Err("invalid TLS input accounting");
        }
        input.copy_within(discard..have, 0);
        have -= discard;
        let ended = body.as_ref().is_some_and(Body::done);
        // Rescan after each further 16 KiB so a long page costs few passes.
        if ended || used - looked >= 16384 {
            looked = used;
            if let Some(article) = read(&page[..used]) {
                record("page-bytes-read", &format!("{used}"));
                return Ok(article);
            }
            if ended {
                return Err("page has no readable paragraph");
            }
        }
        if need_read {
            if have == input.len() {
                return Err("TLS input overflow");
            }
            loop {
                stream.poll()?;
                let n = stream.read(&mut input[have..])?;
                if n > 0 {
                    have += n;
                    break;
                }
                if time_us() >= deadline {
                    return Err("HTTPS receive timeout");
                }
                sleep_us(1000);
            }
        }
    }
    Err("HTTPS timeout")
}

fn wrapped(frame: &mut Frame, mut y: usize, rows: usize, mut line: &str, color: u32) -> usize {
    for _ in 0..rows {
        if line.is_empty() {
            break;
        }
        let cut = if line.len() <= 58 {
            line.len()
        } else {
            line[..59].rfind(' ').filter(|&n| n > 0).unwrap_or(58)
        };
        text(frame, 24, y, &line[..cut], color);
        line = line[cut..].trim_start();
        y += 22;
    }
    y
}

/// Shows the page until Esc.
pub(super) fn show(article: &Article) {
    let mut display = Display::new(W, H);
    let pixels = unsafe { &mut *(&raw mut PIXELS) };
    pixels.fill(0x10252c);
    let mut frame = Frame { px: pixels, pitch: W };
    text(&mut frame, 24, 14, "Surfbird", 0x85ddd1);
    let y = wrapped(&mut frame, 46, 2, article.title.as_str(), 0xf4f6f7);
    frame.rect(24, y as i32 + 4, 592, 1, 0x48636a);
    wrapped(&mut frame, y + 14, 9, article.text.as_str(), 0xd0dada);
    text(&mut frame, 24, 332, "Server identity checked by TLS.    Esc  Exit", 0xa8d2ce);
    display.show(pixels);
    record("article-title", article.title.as_str());
    record("article-text", article.text.as_str());
    log(b"SURFBIRD view article\n");
    loop {
        display.poll();
        if display.pressed[1] {
            return;
        }
        sleep_us(3000);
    }
}
