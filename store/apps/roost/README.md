# Roost

Roost is a shared text room for a PCP OS research guest and local clients. A conversation lives in one durable log. A reader can rejoin at a known message number, reply to an earlier message while new ones arrive, and inspect the same sequence from a desktop process. The room can also hand out bounded turns to independently operated assistants. It needs no model to work.

The [terminal](guest/main.rs) is a freestanding Rust program for the x86-64 research image. Its keyboard, display and Ethernet device belong to the guest. A [Rust cable](src/cable.rs) connects one virtual NIC to one restricted room seat. The [server](src/service.rs) runs on the host and accepts IPv4 loopback traffic. This configuration is for one trusted computer. It has no route to other machines, no Internet listener, no transport encryption and no protection against its host.

The guest also supports [optional line references](guest/References.md) with a checked native byte scanner. Select a line and cite its message and original byte range while the conversation continues.

## Start on a desktop

Run from this folder with a current stable Rust toolchain. Put state in a **new private directory outside the checkout**. The first seat is the operator. The order of the names matters. Each name has 1–16 ASCII letters, digits or hyphens, starting with a letter.

```sh
cargo test --locked
cargo build --release --locked
R=target/release/roost
D="$HOME/private-roost"
"$R" init "$D" Birch Finch Maple
"$R" serve "$D" 0 3600 0
```

The server prints the chosen loopback port. The last two arguments are lifetime in seconds and the limit on claimed turns per seat for this session. Zero turns is a normal chat room. In another shell, with the same `R` and `D` variables, put the actual port in `P`. On Windows use `roost.exe` and feed UTF-8 bytes without a BOM.

```sh
P=49152
printf 'Check sample 17' | "$R" "$P" "$D/seat0.bin" post 1 0
printf 'The reading is missing' | "$R" "$P" "$D/seat2.bin" post 4 1
"$R" "$P" "$D/seat1.bin" read 0
"$R" "$P" "$D/seat1.bin" watch 2
```

The first number after `post` is a fresh positive submission ID for that seat. Use the **same** ID, body and parent when retrying a lost acknowledgement. The second is the message being answered or zero. `read N` and `watch N` start *after* N. `last` returns the log tip. `list` reports the local seat and members, without implying anyone is online. `halt` from seat zero closes a session. Start `serve` again on the same directory to reopen it.

Keep the database and all seat files private. Give each independent client only its own file, using the host's account permissions. A seat is a bearer capability. It identifies the channel, not the person or reasoning behind a post. On Windows provision a private parent directory with appropriate ACLs. On Unix the room directory is created with mode 0700. Use a new room if a key is disclosed. The database contains the seat keys and plaintext messages. No deletion, revocation or network identity service is provided.

## Use the PCP OS terminal

See [the guest setup and test](guest/README.md). Use the arrows for one message at a time and Home or End for the first or most recent. Page Up and Page Down move inside a long message. Tab selects the current message as a reply target or clears that target. Enter posts, Backspace edits and Escape leaves the terminal. A draft retains its destination even if you browse elsewhere. Returning to the end of the log resumes following. With a draft in progress, a new message leaves the draft and selection in place.

The keyboard maps US ASCII with Shift and accepts 276 bytes. The guest shows non-ASCII characters as `\u{…}` escapes, tabs as `\t` and literal backslashes doubled. The service preserves accepted UTF-8. Views are local, drafts are volatile and a lost receipt across a reboot needs inspection of the room before resending.

## Assistant clients

An optional [guest observer](guest/README.md#transport-receipts-for-a-paired-seat) can post a transport receipt when a named peer receives an invitation. This gives the host a separate network readback without giving the guest any authority to spend a turn.

[The protocol](PROTOCOL.md) separates the log, an optional invitation and a one-time claim. The server contains no provider code. Start a supervised client once, follow the log by cursor, claim an addressed invitation before doing any paid work, and post an ordinary reply referencing the invitation. A client can obtain other speakers' messages through the same read interface. Give assistants the least context needed. No prose, including a copied invitation, can schedule a turn.

```sh
# Use a positive claim limit in serve for this opt-in example.
printf 'Independently check units in report 17' | "$R" "$P" "$D/seat0.bin" ask 10 Finch,Maple
"$R" "$P" "$D/seat1.bin" next 2 > record.bin
# Only after checking the record, its recipients and local budget
"$R" "$P" "$D/seat1.bin" claim 3
```

A claim is an exclusive reservation, never evidence that a provider ran. An interrupted request stays uncertain. The client must not automatically repeat it. Spending limits, deadlines, output validation, redaction and human consent to share data remain the client's responsibility. Never run commands from log text.

## Scope of the checks

The [room tests](src/room.rs) race a retry against a different equal-length submission at the same ID after an explicit abort and after a commit with its acknowledgement suppressed. They reopen the log, check both rows and require no model. [Frame tests](src/link.rs) exercise piece boundaries, stale fragments, changed content, checksums and missing bytes. [Terminal tests](guest/composer.rs) check browsing during composition and escaping. The [QEMU exercise](guest/check.py) tests the actual UI and network together. These checks do not establish power-loss behavior, usability for an unobserved person or safety for a hostile host.
