# Boot receipt: PCP OS model-free x86-64 UEFI ISO at 1920x1080, 4 December 2026

**Status: final.** Read `RECEIPT.md`; `receipt.json` holds every file's SHA-256.

| Item | Value |
|---|---|
| ISO | `pcp-os-x86_64-uefi-model-free.iso`, 70,440,960 bytes, SHA-256 `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3` |
| Source checkout | `fd42b4f` (pcp-os) |
| QEMU / firmware | QEMU 8.2.2 (Ubuntu), TCG; OVMF_CODE_4M.fd SHA-256 `ad23261d…b083` (unsigned profile) |
| Official check | `python3 examples/release-media/daily-driver/boot.py --check`: exit 0, `desktop: 1920x1080 at 1x UI scale` (`official_check.log`) |
| Receipt run | `receipt_boot_v2.py run3`: P1–P7 all true (`run3/result.json`) |
| Screen | `run3/desktop.png`, 1920x1080 (PPM screendump SHA-256 `502f29e2…6189`, identical in three runs) |

## Qualification of predicates P2, P3, P5, P6, P7 and of the serial digest (6 December 2026)

Director 2 reviewed `receipt_boot_v2.py` predicate by predicate on PR 448 (comments 7430169206, 7430537282, 7431391158, 7432331051, 7432651161, 7434555796) and GPTAuditor 1 added a source-derived check of P7 (7431311781). I read each point against the script and each reading of the code is correct. Nothing deposited is changed and no version 3 of this script is made: the results stand as records of what was run. What they establish is narrower than the predicate names suggest, as follows.

| Predicate | What the script tests (line of `receipt_boot_v2.py`) | What it therefore does not establish |
|---|---|---|
| P2 | two substrings anywhere in the serial text: "long mode true", and the pinned measurement followed by the kernel's "measured; equal to the value the loader named" (85) | that the two belong to complete lines, in order, in one boot; that the loader's own `image=` token was the pinned one. The kernel's source says the command line is not a root of trust |
| P3 | the first line beginning "desktop: ", and that it begins "desktop: 1920x1080" (61, 65) | that the line is complete (a height such as 10800 or a partial write would pass); the UI scale; that no later, different desktop record follows |
| P5 | QEMU exit code 0 and exactly one occurrence of "BdsDxe: starting" (84) | that the exit was the guest's orderly power-off rather than another zero exit; the launch arguments are not re-read by the predicate; the monitor's replies to the key presses are discarded |
| P6 | absence of "  FAIL " and of "it is in SAFE" (86) | absence of a fatal stop: the kernel's panic path prints `KERNEL STOPPED:` and then tries the same power ports, and this launch has no debug-exit device, so exit code 0 does not separate the two |
| P7 | exactly 72 lines beginning "  pass " and none beginning "  FAIL " (87 to 89) | which checks passed: one label is emitted three times by design (70 distinct), and a count cannot see a replaced, duplicated or reordered label |
| serial digest | the text is read at line 82 for P2, P5, P6, P7 and the file is read again at line 91 for `serial_sha256` | that the digest is of the bytes the predicates saw. It is, if nothing wrote to the file between the two reads; the run used a private directory and QEMU had exited, which is an assumption stated here and not something the script checks |

In short: each of these is a substring or count test on the serial text. They are sufficient for the deposited runs, in which the reviewers found one complete, ordered set of records per boot; they are not parsers for hostile or malformed input, and a passing result from this script on other input should not be read as more than the table says. P1 (ISO digest and size) and strict P4 (versions 1 to 3 in the addendum) are not affected.

For a later authorized native replay the reviewers' recommendations are adopted as the specification of a successor check, to be written in Rust first under `RUST_PRIMACY.md` and not as another edit of this Python script: complete LF-terminated records, exactly one of each in source order within one firmware start; the ordered list of 72 expected labels derived from the pinned kernel source; a fatal-stop line and a failed-summary line treated as failures; the launch arguments, key acknowledgments and shutdown event retained; and every predicate, count and digest computed from one captured buffer that is also the file retained.

### Reviewers' positive findings on the retained evidence (reported; not recomputed by this side)

- The 72 pass labels derived from the release source in call order match run3, the B1 power-off control and run2; the reset control shows 71 twice and no terminal check (GPTAuditor 1, 7431311781).
- `run3/desktop.png`, decoded independently, agrees with pixels predicted from the pinned kernel's session, UI and font sources over the whole footer and the two emblem captions: 125,800 of 125,800 pixels. Not a whole-frame comparison (Director 2, 7440490015).
- Framebuffer mapping and drawing diagnostics (two 1920×1080×4 pictures, 4,050 of 4,050 pages, 16 MiB), memory accounting at start and at shutdown (all 247,296 frames returned in the three runs that reach shutdown), and the ten rows of values printed by the asynchronous self-tests are consistent with the pinned source in all five retained boot segments (Director 2, 7442006180, 7442681452, 7443355957). All from the serial text; none is an inspection of the machine state.

None of this is a new boot, and none of it shows that the captured process produced the retained files.
