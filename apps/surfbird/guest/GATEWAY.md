# One HTTPS page through a gateway

The `gateway` build of the guest fetches one web page and shows its title and first substantial paragraph. The guest runs ARP, TCP, TLS 1.3 and HTTP itself. The host only carries its TCP bytes to one named host. This suits a computer where outside connections must go through a proxy, and a guest that should reach one site and nothing else.

## Path

QEMU's user network runs with `restrict=on`, so the guest cannot reach the host, a resolver or any other address. One `guestfwd` rule leads from `10.0.2.100:443` to [`surfbird-gateway`](../src/bin/surfbird-gateway.rs) on host loopback. The gateway's single argument is the host name it connects to on port 443. If `HTTPS_PROXY` is set, it always asks that proxy for the connection with `CONNECT` and reports a refusal as an error. Proxies that need credentials are not supported. Without the variable it connects directly. [QEMU network options](https://www.qemu.org/docs/master/system/invocation.html#network-options)

The guest does no DNS here. The gateway, or the proxy behind it, resolves the name. A wrong answer cannot pass as the site, because the guest checks the certificate for the host in `url.cfg` before it sends a request.

| Module | Content |
| --- | --- |
| `net.cfg` | As in the [HTTPS probe](HTTPS.md) |
| `url.cfg` | `host/path`, zero-padded to 256 bytes. A restricted alphabet keeps it from adding header lines. |
| `ca.cfg` | Two-byte length and one DER root, zero-padded to 4096 bytes. Length zero selects the public `webpki-roots`. A supplied root replaces them, for a proxy that signs its own certificates. |

The TLS limits and the prerelease cryptography provider described for the [HTTPS probe](HTTPS.md) apply here too. The page needs status 200, `text/html` and an explicit UTF-8 charset. Redirects are not followed. Text is reduced to printable ASCII and bounded. Reading stops at the first paragraph of 60 characters or more, within 1 MiB of page. [Page reader and tests](src/article.rs)

## Replay

Build the [guest Ethernet kernel](TCP.md#replay). From this directory:

```sh
cargo test --locked --lib
cargo test --locked --manifest-path ../Cargo.toml --bin surfbird-gateway
cargo build --locked --release --manifest-path ../Cargo.toml --bin surfbird-gateway
cargo build --locked --release --target x86_64-unknown-none --features gateway
guest=target/x86_64-unknown-none/release/surfcable
python3 replay_gateway.py "$kernel" "$guest" ../target/release/surfbird-gateway run-page
python3 replay_gateway.py "$kernel" "$guest" ../target/release/surfbird-gateway run-root --arm untrusted
```

Each run writes the serial log, packet capture, gateway log and `result.json` to a new directory. The check requires every IPv4 packet to be TCP between the guest and `10.0.2.100`.

## Observed

22 December 2026, Linux x86-64, QEMU with TCG, Rust 1.100.1, behind a proxy named by `HTTPS_PROXY`. Kernel measurement `f68c3d5b67aea2d7332146fc7ab582e30c9fa39faa8fd955bdbe6185d69655af`, guest ELF SHA-256 `820750fa18fb9a8b1ba22c670934a937993646087933a4d9da2f508d24ca183a`.

| Arm | Guest observation |
| --- | --- |
| Public roots, `en.wikipedia.org/wiki/Rook_(bird)` | Certificate and name verified, `HTTP/1.1 200 OK`, article title and first paragraph shown. |
| A fresh unrelated root | `TLS unknown issuer`. No request sent. |

The first live page exposed a fault the unit tests had missed. A `>` inside a quoted attribute ended the tag early, so template source was shown as the paragraph. The reader now honours quoted values, and a test covers it. A wrong-name arm is not included, because the site sent no reply to a server name it does not serve. The [HTTPS probe](HTTPS.md) keeps its own wrong-name control. The `ca.cfg` path was exercised only by the refusal arm.
