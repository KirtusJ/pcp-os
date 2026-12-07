# PCP OS Rust optical-boot successor verifier (experimental)

**Disposition: HOLD pending compilation, regression execution and a fresh native QEMU replay.**
This is an isolated, profile-specific host audit tool, not a change to kernel authority,
the historical receipt, release workspace, or Scarlett's staged port.

## Scope and provenance

- Release checkout: `fd42b4f0397e70f0843c48524ac9488fded702f2` (the checkout abbreviation
  `fd42b4f6` in the old manifest is unresolved and is not silently treated as a valid pin).
- Kernel source input: `92623fa6759bbb4e4f27ce5aa381de213a55ae0c`,
  `PCP_OS_Rust/crates/pcpos-kernel/src/main.rs`, Git blob
  `4a2dc5af65ea10bde97392054c4be0161f779181`.
- Qualification: [PR #448, README at 743727a](https://github.com/KirtusJ/pcp-os/blob/743727aee01ad51aa436d9d78cb790513f691f46/audit/boot-receipts/2026-12-04-x86_64-uefi-1920x1080/README.md),
  and [Z5's accepted handoff](https://github.com/KirtusJ/pcp-os/pull/448#issuecomment-7443523639).
- `src/labels.txt` was derived from source call order (main.rs lines 815–817, 131–227,
  827–834, 367–384, 259–292, 301–319, 847–850, 417–444, 479–485, 895, 565
  three times, 582–658, 1023), then compared with the 72 historical run3 labels:
  exact ordered match. The source and fixture have different roles.
- Historical run3 fixture is byte-identical by Git blob
  `3851c6c8a6224d7a52cfa77ca16fdd60ad478e27` to the original at 743727a;
  the test pins its historical SHA-256. This is **serial-only** evidence, not a new
  boot or full acceptance. The failed-overall run2 and reset dispositions stand.
- The profile deliberately pins the 70,440,960-byte model-free ISO, kernel measurement,
  unsigned OVMF code, QEMU 8.2.2, 1920×1080 at 1x and the original raw PPM digest.
  A different valid image/firmware/frame is a different profile, not a reason to
  relax this oracle. The initial variables file is captured and hashed but has no
  separately trusted historical digest.

## Commands

From the repository root:

~~~sh
cargo test --locked --manifest-path PCP_OS_Rust/tools/boot-verifier/Cargo.toml
cargo run --locked --manifest-path PCP_OS_Rust/tools/boot-verifier/Cargo.toml -- serial PCP_OS_Rust/tools/boot-verifier/tests/fixtures/run3.serial
cargo run --locked --manifest-path PCP_OS_Rust/tools/boot-verifier/Cargo.toml -- verify /path/to/capture
~~~

A later **authorized** native replay on a trusted Unix host with the exact ISO
(unpacked, not ZIP), regular-file copies of the matching firmware and variables,
and QEMU 8.2.2:

~~~sh
cargo run --locked --manifest-path PCP_OS_Rust/tools/boot-verifier/Cargo.toml -- \
  capture /tmp/pcpos-fresh-replay /path/to/desktop.iso /path/to/OVMF_CODE_4M.fd \
  /path/to/OVMF_VARS_4M.fd /usr/bin/qemu-system-x86_64
~~~

Use a new, short output directory; it must not already exist. The tool creates a
private directory, copies the inputs, uses an isolated diskless/no-NIC QEMU guest
and QMP socket, starts paused, records the command acknowledgements and guest
shutdown event, and retains the final serial bytes, raw PPM and artifact digest
manifest. Failed/incomplete output remains in the directory for inspection;
never reuse or promote it. No capture runs during CI or unit tests.

## Acceptance contract

| Prior predicate | Successor evidence |
| --- | --- |
| P1 | Exact ISO size and SHA-256; firmware code SHA-256 pinned separately |
| P2 | Single exact firmware-start, kernel header, full protection record, full pinned loader command line and measurement in order |
| P3 | Exact 1920×1080 at 1x desktop record, before final register check |
| P4 | Full P6 payload length/header, nonflat pixels, exact pinned raw PPM digest |
| P5 | Exact allowed launch arguments; QMP greeting, matching capability/continue/screendump/F10/Enter acknowledgements, one RESUME, guest SHUTDOWN reason, EOF during capture and exit 0. Any reset/extra event is refused |
| P6 | Complete LF-terminated serial, reject fatal stop, failed summary, SAFE/fail/skip indicators; unique terminal summary after register and clean census |
| P7 | All 72 exact source-derived pass records in order (including three repeated batch labels); no substitutions, omissions or duplicates |
| Digest | Evaluate each retained artifact from one bounded byte buffer; return the raw SHA-256 of the exact parsed manifest and the seven matched observed artifact digests |

The strict QMP grammar allows only the two possible continue/RESUME orderings;
other event sequences are HOLD until inspected, not automatically normalized.
Historical HMP receipts lack required QMP evidence and must not pass full
`verify`. `serial` prints **SERIAL CONSISTENT ONLY**. `verify` prints
**CAPTURE CONSISTENT**, not an authenticated assertion. Any refusal returns
nonzero. No existing release claim or receipt is modified.

### Result identity

Both `verify` and `capture` print the same successful `BundleReport` format:
ordered label count, explicitly labeled serial SHA-256, manifest SHA-256,
profile ID (`pcpos-optical-boot-x86_64-uefi-1920x1080/1`) and verifier package
version. The library report also exposes all seven matched observed artifact
digests. The manifest hash is SHA-256 of the exact bounded `capture.json` byte
buffer parsed for this invocation, not a reserialization or a later path read.
Even JSON whitespace changes alter that identity. A consumer relying on a
particular manifest must compare the reported manifest digest to the expected
raw digest; serial equality alone is insufficient. Pin the verifier source or
binary identity separately: the printed package version is not a build digest.
`serial` remains a distinct `SerialReport` and never emits a manifest digest.
There is no change to the on-disk capture schema. Failure returns no successful
bundle report; preserve failed inputs and their disposition separately.

Binding regression tests use the real retained serial and constructed manifest
claims/observations to check logical and byte-representation substitutions and
refusal propagation. They do not simulate successful QEMU boot evidence or replace
production media, QMP, launch or serial predicates. A passing digest does not
authenticate an origin or prove capture freshness.

## Trust boundary and remaining gates

The tool verifies an evidence bundle under a trusted local capture operator,
not the truth of arbitrary self-authored guest strings or an independently
authenticated host. Digest consistency does not prove the QEMU process produced
the files, prevent a privileged/same-user attacker replacing files, attest the
executable, bind a remote launch to an external nonce, or validate actual
page-table/heap/frame identities, physical hardware, USB, installed media,
Tailorbird or model readiness. File checks are not race-proof against a malicious
host; QMP acknowledgements establish command acceptance, not physical key delivery.
The strict frame pin is intentionally a regression oracle, not a general desktop
recognizer. Printed terminal register and census are checked, not the register
contents or memory directly.

Required before acceptance: Rust compile and regression tests with the pinned
toolchain; inspect any CI failures; native QMP replay with positive capture and
reset/fatal/timeout controls; independently rehash and inspect the new evidence;
review and record any permitted profile variation separately. No successful
native boot, QMP exchange, or compiler run is claimed by this initial patch.
