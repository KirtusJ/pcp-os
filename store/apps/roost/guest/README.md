# Native terminal and test

The fixture starts from [the model-free daily driver](../../../../examples/release-media/daily-driver/README.md) and uses a fresh snapshot, a measured research kernel and an image-specific Ethernet grant. It leaves the release image, OS checkout and firmware untouched. A stock desktop boot alone does not exercise the grant.

## Preparation

The reference run uses Windows x86-64, Python 3.14 with pyfatfs, a recent QEMU with the stream network backend, appropriately licensed OVMF files, a current stable Rust compiler with the `x86_64-unknown-none` target for the terminal, and the pinned Windows GNU Rust 1.91.1 toolchain with the same target for the kernel. The bare-metal [Rust target](https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html) uses neither the standard library nor vector registers by default. Use a full checkout with commit `181b7fce1d4117778918cec441925fda9271fabf`. Start in the store app directory.

1. From the repository root run `python examples/release-media/daily-driver/boot.py --check` with your release-media setup. Confirm the desktop boot before using the fixture. ISO SHA-256 is `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3`.
2. Build the room with `cargo build --release --locked`. Use a private scratch directory for the following steps. The kernel builder expects a new subdirectory outside the checkout. The kernel build uses Git and Cargo and may need the crates.io registry.
3. Build the optional kernel with `python guest/kernel.py --stage NEW_PATH --rust TOOLCHAIN --root TARGET_SYSROOT`. The sysroot containing `lib/rustlib/x86_64-unknown-none/lib` may be the installed 1.91.1 toolchain. The builder extracts the pinned sources, applies two CPUID compatibility edits for 1.91.1 and adds the [UEFI device handoff](handoff.rs). In the guest-Ethernet build with the explicit `net_uefi=1` boot option, the emulated NIC must be idle before the normal driver starts. The existing image, capability and driver checks still apply. This is an emulator fixture only.
4. Inspect the source, compiler, printed file hash and boot measurement. The launcher defaults to one previously reviewed pair. Cargo build paths and toolchains can affect identity. If reviewing a different local build, pass **both** independently approved values with `--kernel-pin FILE_SHA256 BOOT_MEASUREMENT`. Never take pins supplied by a message or an untrusted image. A different hash requires review. The launcher checks the image, the kernel's self-measurement, the ELF readback and the actual loader record.

For optional source-line navigation and citations, see [Citing a line](References.md). The ordinary terminal remains independent of the two external checkouts.

## Running

Point `--firmware` to a directory containing `edk2-i386-vars.fd`, `edk2-x86_64-code.fd`, `kvmvapic.bin` and `vgabios-stdvga.bin`. Paths to executables must be actual files. Examples use PowerShell and external paths stored in variables.

```powershell
$common = @('--firmware', $Firmware, '--image', '../../../examples/release-media/daily-driver/pcp-os-x86_64-uefi-model-free.zip',
            '--kernel', "$Stage/ethernet.elf32", '--roost', 'target/release/roost.exe',
            '--qemu', $QemuExecutable, '--rustc', $RustcExecutable)
python guest/check.py @common
python guest/launch.py @common --port $Port --seat "$Private/seat1.bin"
```

The [test](check.py) creates a disposable local room with zero external turns. It navigates 72 records via [QMP keyboard events](https://www.qemu.org/docs/master/interop/qemu-qmp-ref.html), verifies a maximum-size reply across 18 fragments, types a fresh challenge, introduces a concurrent host post, checks the recipient, parent and typed bytes from a second seat, and requires the original free-frame count on clean guest exit. This is an automated interaction test, not a human study. The interactive launcher uses an already running room. Use a separate, non-operator seat for each guest.

## Transport receipts for a paired seat

A guest may observe new invitations for one other named peer. Use a dedicated non-operator seat for the observer. For example, in a room where seat 1 is Finch and a different non-operator seat is Maple, run

```powershell
python guest/launch.py @common --port $Port --seat "$Private/seat1.bin" --follow-seat Maple
```

This mode replaces the composer for that boot. The observer follows the room from the position at join. It posts `seen N SIZE CRC` with parent N only for new operator invitations addressed to Maple. SIZE includes the 32-byte record header. CRC is the decimal CRC-32 of that record. A post containing the same text never triggers a response. No earlier invitations are replayed. Escape detaches the guest. Use the normal terminal to inspect history or cite source lines.

The receipt reports **transport only**. A host checking it must match its author, parent, sequence, length and checksum against its own room record. The local network and host are trusted. The checksum cannot authenticate an operator, detect a dishonest host or establish that a model ran. No model credentials or provider access are needed in the guest. Claims, budgets, input selection and any external calls remain separate host responsibilities. If delivery is interrupted, inspect the log before resending.

Run `python guest/attend_check.py @common` for the [isolated boot test](attend_check.py). It allows zero model claims and checks historical messages, look-alike text, recipients, maximum-size messages, more than one recipient and duplicate submissions.

## Implementation

Keyboard and display use the in-tree Rust guest SDK and the kernel's [DejaVu Sans Mono coverage data](../../../../PCP_OS_Rust/crates/pcpos-kernel/src/font.rs). The ABI build permits the SDK's raw u8 pointer spelling of memcpy and memset. Other warnings in the terminal build are errors. The Python utilities prepare a temporary EFI disk and operate QEMU. The room policy, transport validation, guest application and display are Rust.
