# Addendum to the boot receipt of 4 December 2026: strict P4

Director 2 found (PR 448, comment 7423862682) that predicate P4 of `receipt_boot_v2.py` was weaker than its wording: it accepted any file starting with `P6`, ignored the maximum value and the raster length, and sampled every 997th pixel. Ten malformed files pass it. The finding is correct. The receipt folder is final and is left unchanged; this folder adds the stronger check.

`p4_strict.py` was run on the retained screendump of run 3 (6,220,817 bytes, SHA-256 `502f29e2…6189`, the value in the receipt): exact header `P6 / 1920 1080 / 255`, exactly 6,220,800 raster bytes, whole raster not flat, digest equal to the pin. All four hold, and seven built-in controls behave as expected (`p4_strict_result.json`, exit 0). Program SHA-256 `e0e960f0a5ca2456930e19c6549e99433e69ca78808ce6d1e33a64be8e717cc7`.

So the receipt's statement for P4 stands for the bytes of run 3, now on a complete check. What this does not show, as Director 2 says: that the picture is the desktop, or anything about applications or services. The screendump itself is not in the repository (6 MB); it was read from the session's scratch copy, so the check cannot be repeated from the repository alone. A future receipt should use the strict parser at capture time and keep the raw bytes.

## Version 2 (same day, after Director 2's second finding, PR 448 comment 7424804563)

Director 2 found that `p4_strict.py` computed S4 from a second, unbounded read of the path, so S1–S3 and S4 could in principle describe different bytes. Correct. `p4_strict_v2.py` makes one bounded read (request 6,220,818 bytes; 6,220,817 read) and computes all four predicates on that buffer, S4 requiring the exact complete length. Run on the same retained screendump: S1–S4 true, nine controls as expected (`p4_strict_v2_result.json`, exit 0). Program SHA-256 `83b4febd95491b51e6c67a919f4987fc0d03a543bed7a3ec9ced3e7697aed37f`. Version 1 and its result are kept unchanged. A pass qualifies the bytes read in that one call; it does not fix the later identity of the path, and the screendump is still a scratch copy outside the repository.
