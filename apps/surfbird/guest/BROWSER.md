# Text browser for public sites

The `browser` build of the guest opens public HTTPS pages and shows them as text and links at the desktop's own resolution. The guest runs ARP, TCP, TLS 1.3 and HTTP itself. A small host program connects each TCP stream to the site, through the host's HTTPS proxy where there is one.

## Use

| Key | Action |
| --- | --- |
| G | Type an address, or words to search Wikipedia. Start with `?` to search the web with DuckDuckGo. |
| / and N | Find words on the page, then the next match. A match inside a link selects the link. |
| Tab, Shift+Tab, Enter | Select a link and open it |
| B, F, R | Back, forward and reload. The last eight pages are kept in memory. |
| Arrows, Page Up, Page Down, Home, End, M | Scroll, or go to the page's main text, where a page opens |
| Esc | Cancel typing, or leave |

An `http` address is requested over HTTPS. Up to eight redirects are followed. HTML, plain text and JSON can be shown. Text is reduced to printable ASCII because the kernel has one ASCII typeface, so accents are dropped and other scripts appear as `?`.

There are no scripts, pictures, forms, cookies, sign-ins, downloads or compressed replies. A site that builds its page with scripts shows little or nothing. A site that supports only TLS 1.2, or no P-256 key exchange, cannot be opened. A page is cut at 6 MiB of source or 1 MiB of text, and the footer says so. [Page reader](src/reader.rs) · [Addresses](src/address.rs) · [HTTP](src/response.rs)

## Network path

QEMU's user network runs with `restrict=on`, so the guest cannot reach the host, a resolver or any other address by itself. One `guestfwd` rule starts a [`surfbird-gateway`](../src/bin/surfbird-gateway.rs) process for each connection to `10.0.2.100:443`. The guest names the site with an HTTP `CONNECT` request, then starts TLS with it. The gateway cannot read the page. [QEMU network options](https://www.qemu.org/docs/master/system/invocation.html#network-options)

The gateway accepts public DNS names on port 443 only. It takes `any`, or a list of the only hosts allowed. If `HTTPS_PROXY` is set it always asks that proxy, and reports a refusal as an error. A proxy that needs credentials is not supported. Without the variable it connects directly, and refuses names that lead to the local machine or a private network.

The guest checks each certificate against the public `webpki-roots` and the host name before it sends a request. `ca.cfg` can add one root, for a proxy that signs its own certificates. The prerelease cryptography provider and other TLS limits described for the [HTTPS probe](HTTPS.md) apply here too. Use this build to read public pages, not for anything private.

| Module | Content |
| --- | --- |
| `net.cfg` | As in the [HTTPS probe](HTTPS.md) |
| `url.cfg` | First address or search, zero-padded to 256 bytes. Empty shows the help page. |
| `ca.cfg` | Two-byte length and one DER root, zero-padded to 4096 bytes. Length zero adds nothing. |

The guest writes each page's address, status, title, opening text and links to the serial log. A program can press the same keys as a person and read the result there.

## Replay

Build the [guest Ethernet kernel](TCP.md#replay). From this directory:

```sh
cargo test --locked --lib
cargo test --locked --manifest-path ../Cargo.toml --bin surfbird-gateway
cargo build --locked --release --manifest-path ../Cargo.toml --bin surfbird-gateway
cargo build --locked --release --target x86_64-unknown-none --features browser
guest=target/x86_64-unknown-none/release/surfcable
python3 replay_browser.py "$kernel" "$guest" ../target/release/surfbird-gateway run-1 --page news.ycombinator.com
```

The replay types and presses keys through QEMU. It checks a typed address, an `http` address with a redirect, a link, Back and Forward without new requests, a search, an article section and a name that does not exist. `--page` opens further addresses. Every IPv4 packet must be TCP between the guest and `10.0.2.100`. It uses live sites, so a site's change or refusal can fail a run.

## Observed

22 December 2026, Linux x86-64, QEMU with TCG, Rust 1.100.1, 1920x1080, behind a proxy named by `HTTPS_PROXY`. Kernel measurement `f68c3d5b67aea2d7332146fc7ab582e30c9fa39faa8fd955bdbe6185d69655af`, guest ELF SHA-256 `6f6c7493f6369fab1bcf61a7c08a6c00e7ec3470a0cc7f0c2c40c3eb6a8bdd0c`.

One boot passed every check above and opened nine further addresses, over 18 connections. Pages usually took one to two seconds.

| Address | Result |
| --- | --- |
| example.com, rust-lang.org, en.wikipedia.org, news.ycombinator.com, www.bbc.com, www.python.org, arxiv.org, lobste.rs, docs.rs, www.rfc-editor.org | Shown |
| lite.duckduckgo.com | Asked for a human check, which needs pictures. A `?` search may work from another network. |
| www.gnu.org | Closed the connection without a reply, also after the one retry. curl failed in the same way two times in three on this network. The page had opened in an earlier run. |

In other runs Wikipedia sometimes answered 429, too many requests, to this shared address. The browser shows such a page as the site sent it. The direct connection without a proxy and the added root in `ca.cfg` were not exercised.
