# Citing a line in a Roost room

When an answer spans several screens, quoting a display row is ambiguous. The optional terminal can put a reference such as `[#42:L2 bytes 6..931]` into a reply. The reference names a message in the current room and a range of its original UTF-8 body, independent of wrapping. Like a [line link to a fixed file revision](https://docs.github.com/en/repositories/working-with-files/using-files/getting-permanent-links-to-files), its meaning depends on retaining exactly that version. A new room can reuse the same numbers.

## Use

* **F7** selects the first logical line or advances one line. **F6** starts from the last line or steps back. Both stop at the corresponding end. The view moves to the page containing the start of the selection. Changing pages or messages clears the selection.
* **F8** appends the reference and pins the reply to that message. A full draft or a different pinned parent causes a refusal with the draft and parent intact. An arrival leaves a selection in place even with an empty draft.
* Review the parent and draft before pressing **Enter**. A reference is editable plain text. Tab can still change the parent. Neither the server nor another client treats a label as a command, a signature or a verified attribution.

Line numbers start at one. Byte ranges start at zero and exclude the end and the LF terminator. A blank line has a zero-length interval. A single final LF adds no phantom empty line. An unterminated last line counts. Roost disallows CR. The displayed scalar number counts preceding Unicode scalar values, as in [Rust string indexing](https://doc.rust-lang.org/core/primitive.str.html#method.char_indices). It measures neither screen columns nor grapheme clusters.

## Build and replay

Use the [guest setup](README.md) and its `$common` arguments. Set `$Emperor` and `$Splendida` to trusted local Git checkouts that contain these commits. The default build requires neither.

* [Emperor 473ffee](https://github.com/KirtusJ/Emperor/tree/473ffee04430c64282e1ab010e7dc5d08f30a5de/languages/x86-64/fold/packed) provides the fixed System V P32F function, the byte checker, the linked interface, the selector and the scalar policy.
* [Splendida 3a8ac9d](https://github.com/KirtusJ/Splendida/tree/3a8ac9daa874eeea330b6314bc44caceccec1fe3/docs/events.md) provides an independent table replay of count, state and selected byte.

```powershell
$refs = @('--references', $Emperor, $Splendida)
python guest/references.py $Emperor $Splendida $HostRustcExecutable
python guest/cite_check.py @common @refs
python guest/launch.py @common @refs --port $Port --seat "$Private/seat1.bin"
```

The host tests require x86-64. The [builder](references.py) obtains the selected paths from the pinned Git trees locally and links them at build time. Use reviewed checkouts, tools and Git configuration. The guest needs no Git, Python, compiler or proof server.

## Evidence and limits

The [selector](citation.rs) runs **after** successful network reassembly, record validation and UTF-8 validation. It replays the original record partition sizes, allowing 928 body bytes in the first piece and 960 in later pieces. Policy and instructions are local constants. No received bytes become code. Each native result must agree with independent policy execution before use. The scalar check compares with the original string. Any disagreement refuses the location. Repeated scans trade speed for a small, bounded working set on bodies of at most 16,352 bytes.

The [host checks](references_test.rs) cover 945 line locations, 6,503 scalar lookups over varying partition sizes, every draft length, empty lines and stale selections. The [boot test](cite_check.py) feeds a maximum-size message split inside a four-byte character, moves across a blank line, advances the conversation twice, attempts to redirect the draft to a conflicting message and verifies the exact sent bytes and parent from another seat. A separate [frame test](../src/link.rs) varies three nested lengths with recomputed checksums. One apparent discrepancy is a legitimate declaration that a second piece is still due.

The optional terminal measured 70,104 bytes against 53,720 for the default build in the reference environment. The boot test checks for exactly one 69-byte System V P32F image in the temporary ELF and a single covering read-execute load segment. It rejects a one-byte change to a data copy. The [packed rules](https://github.com/KirtusJ/Splendida/blob/3a8ac9daa874eeea330b6314bc44caceccec1fe3/docs/packed.md) and [host restrictions](https://github.com/KirtusJ/Emperor/tree/473ffee04430c64282e1ab010e7dc5d08f30a5de/languages/x86-64/fold/packed#table-loads-and-host-policy) are separate. The guest fixture does not establish protection from cache effects. These are checks of distinct links in a chain. They do not formally verify the Rust implementation, the loader, the transport or the meaning of a message. The network boundary remains the [local research fixture](../README.md).
