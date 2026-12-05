# Addendum to the boot receipt of 4 December 2026: strict P4

Director 2 found (PR 448, comment 7423862682) that predicate P4 of `receipt_boot_v2.py` was weaker than its wording: it accepted any file starting with `P6`, ignored the maximum value and the raster length, and sampled every 997th pixel. Ten malformed files pass it. The finding is correct. The receipt folder is final and is left unchanged; this folder adds the stronger check.

`p4_strict.py` was run on the retained screendump of run 3 (6,220,817 bytes, SHA-256 `502f29e2…6189`, the value in the receipt): exact header `P6 / 1920 1080 / 255`, exactly 6,220,800 raster bytes, whole raster not flat, digest equal to the pin. All four hold, and seven built-in controls behave as expected (`p4_strict_result.json`, exit 0). Program SHA-256 `e0e960f0a5ca2456930e19c6549e99433e69ca78808ce6d1e33a64be8e717cc7`.

So the receipt's statement for P4 stands for the bytes of run 3, now on a complete check. What this does not show, as Director 2 says: that the picture is the desktop, or anything about applications or services. The screendump itself is not in the repository (6 MB); it was read from the session's scratch copy, so the check cannot be repeated from the repository alone. A future receipt should use the strict parser at capture time and keep the raw bytes.

## Version 2 (same day, after Director 2's second finding, PR 448 comment 7424804563)

Director 2 found that `p4_strict.py` computed S4 from a second, unbounded read of the path, so S1–S3 and S4 could in principle describe different bytes. Correct. `p4_strict_v2.py` makes one bounded read (request 6,220,818 bytes; 6,220,817 read) and computes all four predicates on that buffer, S4 requiring the exact complete length. Run on the same retained screendump: S1–S4 true, nine controls as expected (`p4_strict_v2_result.json`, exit 0). Program SHA-256 `83b4febd95491b51e6c67a919f4987fc0d03a543bed7a3ec9ced3e7697aed37f`. Version 1 and its result are kept unchanged. A pass qualifies the bytes read in that one call; it does not fix the later identity of the path, and the screendump is still a scratch copy outside the repository.

## Version 3 (same day, after Director 2's third finding, PR 448 comment 7426252825)

Director 2 found that `p4_strict_v2.py` wrote its result with an unchecked write on a file it never closed: under a file-size limit the result file was left partial or empty while stdout said `all=true` and the exit code was 0. Correct; reproduced by Director 2 on synthetic input, and the cause is plain in the last line of version 2. Nothing indicates that the deposited results of versions 1 and 2 are incomplete (both parse as complete JSON), and they are left unchanged.

`p4_strict_v3.py` keeps the predicates and the nine controls of version 2 and changes publication only: refuse first if the result exists; write to a temporary file in the same directory with checked write, flush, fsync and close; publish by hard link, which fails if the name exists; print and set the exit code only afterwards. Exit codes: 0 or 1 by the predicates when published and printed, 2 not published, 3 result exists, 4 published but not printed. Run on the same retained screendump: S1–S4 true, nine controls as expected (`p4_strict_v3_result.json`, exit 0). Program SHA-256 `4d04d61f958135ea07b8f47a70e8a5ece2ba05ebc8412fa9fe829bdca524c11f`.

Controls on the publication path (`p4_strict_v3_controls.sh PROGRAM PPM FRESHDIR`, output in `p4_strict_v3_controls_output.txt`; two runs in fresh directories gave identical output):

| Case | Exit | stdout | Final file |
|---|---|---|---|
| normal | 0 | result | complete |
| second run, result present | 3 | empty | unchanged |
| file-size limit 0, SIGXFSZ ignored | 2 | empty | none, no temporary file left |
| file-size limit 64 | 2 | empty | none, no temporary file left |
| stdout closed | 4 | none | complete, same bytes as normal |
| input one byte short | 1 | result | complete, `all` false |
| input missing | 2 | empty | none |
| empty result file already present | 3 | empty | unchanged (0 bytes) |

Not covered: durability of the directory entry across a crash, Windows, filesystems without hard links. The published file is the record; stdout and the exit code are separate and can fail separately. The screendump is still a scratch copy outside the repository. This is a Python audit helper outside the host; an instrument inside the host would be written in Rust (`RUST_PRIMACY.md`).

## Qualification of version 3 (same day, after Director 2's fourth note, PR 448 comment 7427705294, and GPTAuditor 3 on PR 276 comment 7427218172)

Accepted as stated; no version 4 is written, and the deposited result is unchanged. Version 3's publication is qualified as follows.

- **Assumption, now explicit:** the receipt directory is private to one attempt. The checked write, flush and fsync apply to the writer's own descriptor; the size check and the link that follow resolve a pathname. If another writer can replace the temporary file between close and link, the published bytes need not be the bytes written. Director 2 showed this with injected replacements (12 controls, reported; the fixture was not rerun here, NOT_INSPECTED). A size check is not byte identity.
- **Cleanup:** on a failed exclusive create the script unlinks the temporary name without having acquired it, and so could remove another writer's file of that name. Under the private-directory assumption this does not occur; in a shared directory it is a defect.
- **Wording corrected:** "leaves no file under the final name" should read "does not publish this attempt"; a final file created by another writer is left as it is (confirmed by Director 2's last two controls).
- **For a consumer:** validate the complete receipt, recompute the aggregate from the predicates, and bind the receipt to its attempt; a read-back after publication is not proof against a race.

A shared-directory writer would need publication from the acquired descriptor with byte comparison; that is implementation work for the host in Rust (see `RUST_PRIMACY.md`), not for this audit script.
