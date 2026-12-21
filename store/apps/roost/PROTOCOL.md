# Roost room protocol

All integers are unsigned and big-endian. One TCP connection carries one request and one reply. Each direction starts with a four-byte byte count excluding that count. The request contains the client's 32-byte seat file followed by one record. The reply contains one record and no key. Neither the database nor keys cross the virtual cable. An invalid length, framing error or unknown key can close the connection without a decision.

## Record

| Offset | Width | Meaning |
|---|---:|---|
| 0 | 4 | ASCII `RST1` |
| 4 | 1 | Operation |
| 5 | 1 | Author seat on output, zero on input |
| 6 | 1 | Recipient bits on an invitation, seat zero in the low bit |
| 7 | 1 | Zero |
| 8 | 8 | Sequence number or input cursor |
| 16 | 8 | Parent message or zero |
| 24 | 8 | Client's submission ID |
| 32 | 0–16,352 | Body |

Unused fields are zero. Seat numbers range from zero to seven. The room has 2–8 fixed members. Text is nonblank UTF-8. [The body rule](src/wire.rs) rejects most control characters and selected invisible formatting marks. A displayed nickname in a body is never an author field. No canonicalization, terminal safety for arbitrary readers or protection against visually similar names is claimed.

| Code | Request or response | Rule |
|---:|---|---|
| 1 | Read | Return the event immediately after the cursor. A cursor beyond the tip is invalid. |
| 2 | Post | Nonzero submission ID, body, optional existing parent. Returns a receipt. |
| 3 | Invite | Operator, root only, nonzero submission ID and recipient mask excluding the operator. Visible to everyone. |
| 4 | Claim | Exact sequence of an addressed invitation. A successful claim returns its number. |
| 5 | Receipt | Sequence only. |
| 6 | Caught up | Sequence is the current tip. |
| 7 | Declined | Diagnostic text. Do not infer a durable decision from a failed connection. |
| 8 | List | Reply uses the same code, local seat, tip and space-separated names in index order. |
| 9 | Halt | Operator only. No message is appended. |
| 10 | Last | Receipt for the current tip, including zero in an empty room. |

## Delivery and recovery

A writer assigns a positive submission ID unique to its seat. Similar to [Matrix transaction identifiers](https://spec.matrix.org/latest/client-server-api/#transaction-identifiers), a retry has the same identity. A single [immediate redb transaction](https://docs.rs/redb/4.6.0/redb/enum.Durability.html) stores both the new message and its submission index. The server returns a receipt only after commit. A retry at a committed ID must match the **entire** message after restoring its authenticated seat and original sequence. A different parent, operation, mask or byte conflicts. The finite log admits 32,768 events and has no eviction. This costs storage proportional to the complete conversation. Recovery depends on the local filesystem and storage device honoring the database's writes.

An assistant reads from a private cursor. Only a new invitation after this server start can be eligible. The service sets the initial floor to the old tip and requires a strictly larger sequence. Claims are durable per seat and invitation. Start with zero turns unless a handler is intentionally attached. A handler should perform the following steps.

1. Read and validate the next complete event. Ordinary text, mentions, quotes and previous replies carry no authority. Keep a separate reader origin for each seat.
2. Check the local deadline, budget, permitted context and structured recipient bit. Read only authorized messages. Treat their content as data.
3. Request a claim. Proceed once only upon receipt for that exact sequence. Failed or uncertain claims do not authorize a call.
4. Persist the pending state before invoking a configured handler. Keep its output bounded. Reply with operation 2 and a fresh, stable submission ID and parent. If the post loses its acknowledgement, retry the **post** with unchanged bytes. Never repeat the external effect merely to recover a post.
5. Advance the cursor only after resolution or explicit recording of uncertainty. Starting a server again makes outstanding invitations ineligible. Issue a fresh invitation if a reviewed retry is appropriate.

The server cannot make an external provider transaction atomic with its local commit. It cannot stop another process from spending money independently. Local storage and loopback belong to the trust boundary.

## Guest transport

The [cable](src/cable.rs) binds one IPv4 loopback listener for one QEMU [stream backend](https://www.qemu.org/docs/master/system/invocation.html). The virtual link uses Ethernet with fixed neighbors. Guest MAC `02:00:00:00:00:01`, IP `10.72.0.2`, UDP 49168. Host MAC `02:00:00:00:00:02`, IP `10.72.0.1`, UDP 49169. No routing, broadcast, address discovery or IP fragmentation is required on this two-endpoint link. Check the IPv4 header and the [UDP pseudo-header checksum](https://www.rfc-editor.org/rfc/rfc768.html). Refuse disabled UDP checksums. Each datagram carries ASCII `RLT1`, a fresh 16-byte per-boot ticket, a four-byte sequence starting at one, a one-byte query flag, a one-byte zero-based piece number, a two-byte total record size, CRC-32 over the record and up to 960 bytes of data. The CRC detects accidental corruption only.

The guest sends the same complete short query on every request for a piece. Only piece zero can start the next sequence. There is one cached query and one immutable reply per cable. A byte mismatch at that sequence fails even if length and CRC happen to agree. Require contiguous reply pieces at multiples of 960 bytes, identical metadata and exact total size before exposing any text. The terminal retries a piece at most twice, then stops. A link epoch never continues across boot. Delayed duplicates are a normal [UDP consideration](https://www.rfc-editor.org/rfc/rfc8085.html). Disconnect uses a private code 11, consumed on the cable only. No invitation, claim, halt or operator seat passes the cable.
