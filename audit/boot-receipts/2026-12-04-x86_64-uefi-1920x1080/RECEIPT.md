# Final proof-of-boot receipt: PCP OS x86-64 UEFI at 1920x1080

**Date:** 4 December 2026. **Directed by:** Kirtus Justus. **Run by:** a Claude Code cloud session (root Z0) and its working agents. **Repository:** `KirtusJ/pcp-os` at `fd42b4f`.

## What was booted and what was observed

| | |
|---|---|
| ISO | `pcp-os-x86_64-uefi-model-free.iso`: 70,440,960 bytes, SHA-256 `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3`, equal to `image.json` |
| Machine | QEMU 8.2.2 (Ubuntu 1:8.2.2+ds-0ubuntu1.20), q35, TCG, `-cpu max`, 1024 MiB, no network, read-only optical boot. OVMF unsigned `OVMF_CODE_4M.fd`, SHA-256 `ad23261d43116abc3747d59a7837fbf578c9586a8993f4eeba064cd07eccb083` |
| Official check | `python3 examples/release-media/daily-driver/boot.py --check`: exit 0, about 4 s, `desktop: 1920x1080 at 1x UI scale` / `Verified x86-64 UEFI boot of the model-free ISO.` |
| Receipt run | `receipt_boot_v2.py` → `run3/`: exit 0, predicates P1–P7 all true |
| Long mode and measurement | `long mode true`; kernel `52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550 (measured; equal to the value the loader named)` |
| Display | Serial `display: Bochs, 1920x1080`; desktop line `desktop: 1920x1080 at 1x UI scale`; QEMU screendump 1920x1080, PPM SHA-256 `502f29e29ae07394c7f378629b868b713d03aceec1df256efbf2e68983366189`, byte-identical in three separate runs. `run3/desktop.png` shows the PCP OS Enterprise Edition desktop with its Programs bar and a `verified` badge |
| Kernel self-tests | 72 lines `  pass `, 0 lines `  FAIL `, final line `ALL SELF-TESTS PASS.`; kernel register 47 events |
| Power-off | F10 then Enter at the desktop, with no `-no-reboot`: QEMU exited 0 by itself, and the firmware started once. Control (B1): `system_reset` gives two firmware starts and no exit |
| Serial log | `run3/serial.log`, SHA-256 `921b58b9e9c844f005cc3cee870a01b893d413f6b57f76a5bbea3af78ac7d846` |

## Onboarding, modules and calibration

- **Method:** the build 22 method directory checks against the host's pinned release, manifest `7ff72eed…4707`: 42 files equal, 0 differing.
- **Register:** `register/register.jsonl`, 6 events, head `b0466805630024d909584a85417e60d16341484c9f1e8687beeb514030e4963c`. Verify: chain intact, guards replayed with 0 problems.
- **Modules:** the workspace is Core plus all six specialists (Mathematics, Science, Engineering, Cryptography, Statistics, Quality Assurance), recorded at event 4.
- **Adoption:** ACR adoption is event 5, by `kirtus-justus`. The command was run by the session under the principal's delegation, which the basis quotes. An earlier attempt under a relaying label was refused by the host (exit 3) and wrote nothing.
- **Calibration (Core 14.4):**
  - **Retrieval:** 22 of 22 FOR, 0 invented. Scored by `calibrate.py` (reach-checked scorer `3138c84b…`, extent full); seed `2086304202`, committed by digest before the run.
  - **Application:** 4 of 4 FOR, including the negative and positive controls. Scored by A1 and blind second reader A1.1, who agreed on every item.
  - **Thresholds:** every threshold stated before the run is MET.
  - **Instrument:** `pcpos instrument core.calibration` reads the full record as CONSISTENT AS DECLARED.
  - **The onboarding claim is CONDITIONAL, not SUPPORTED_IN_SCOPE.** Two premises rest on the participant's own report: A1.1 was launched by the participant, and the assessor's files were readable from the participant's OS account. The assessors are SAME_PARTY: the same model family and the same operator. The serving model is UNKNOWN.
- **Hierarchy:** `hierarchy/HIERARCHY.md` holds the design and the log. Z0 was root, with children A1 and B1 and grandchildren A1.1 and B1.1. Children here had no tool to spawn agents, so Z0 launched the grandchildren on their parents' behalf.

## Limits (kept, not smoothed over)

1. **A failed predicate is kept.** The v1 script (`receipt_boot_v1.py`, `run2_v1_failed_predicate/`) never enforced P7: it counted `PASS` in upper case and got 0. Its P5 could not tell a power-off from a reset. B1 found both, and v2 fixes both.
2. **Power-off is observed only from outside the guest.** The evidence is QEMU's exit status and a single firmware start; the guest writes nothing to serial after its last test line (B1.1, Q6 FAIL).
3. **"72" is pinned only by the README.** The kernel does not print its pass count, and the source has 82 `check(` call sites, some of them conditional.
4. **P4 is weak.** It checks only the screendump's size and that the image is not one flat colour. That the image is the desktop rests on visual inspection.
5. **Coverage is one optical boot in an emulator.** USB boot, the Tailorbird claim and physical hardware are not covered. The EFI loader is unsigned.
6. **No independent review.** Every agent is from the same model family, so their agreement reduces exposure; it is not independent review.

A pass is a fact about these files and this run. It authenticates no one and certifies nothing.

**Redaction.** In `run3/result.json`, `run2_v1_failed_predicate/result.json` and `calibration/NOTES.md`, the session's scratch directory prefix is written `<scratch>/` (repository rule K4). No other byte was changed, and the serial logs and screendumps are untouched.
