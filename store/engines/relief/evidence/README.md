# Relief 0.1.0 verification

The Rust build ran on Windows x86-64 with Rust 1.91.1 and the x86_64-unknown-none guest target. These checks exercise an application and its renderer. The supplied Hamiltonian, preparation, basis truncation and visual scale remain model choices.

## What was checked

* Regenerating the switched trajectory using [ramp.py](../reference/ramp.py) and the packer reproduced states.bin, basis.bin and tables.bin byte for byte. The 193-state input had SHA-256 `a350294ac8f8fe99d26aa587f14de57000f8a58e3f26bbf9003d561f79cc6b95`. Repacking even and odd frames with the basis reproduced both original guest payload digests in [render.json](../reference/render.json).
* [Rust tests](../tests/engine.rs) compared all 579 integer totals with the earlier guest records and tested invalid inputs, scanline boundaries, padding and all four tile seams. The three columns after frame number in [expected.csv](expected.csv) are total mass, signed Z spin and mass across the central quarter of the x coordinate, in the original integer units. They are evaluated before lighting.
* The release exporter reconstructed all 193 frames. For each, all 3,840 columns of rows 416 through 1,847 inclusive matched the corresponding pixels of the four archived lossless guest tiles. The comparison used **772 original tiles**. It excludes the upper and lower bands with the original typography, time stamp and progress bar. [pixels.csv](pixels.csv) records SHA-256 of those original field pixels and the full unlabelled Rust image, respectively. Both use row-major RGB8 with no header.
* A separate [UEFI run](guest.json) started the supplied ELF from a temporary copy of the model-free EFI partition. It verified the kernel measurement and program hash, exercised stepping, jumping, landmarks, play and pause, and returned to the desktop with exit 0. The four clean tiles of state 101 assembled to exactly the complete exported image, SHA-256 `9d1b322019d970d46a312eb768fbac6f0d5775ee19a52499b1c7769be44e4724`. [Selected serial lines](run.txt) and the [actual fitted screen](viewer.png) are included. Only sampled states went through this new VM run. The all-state comparison ran on the host using the same Rust engine.

A second boot through the native Store launcher used the measured 256 MiB configuration and a headless QEMU adapter to supply keys. From the desktop, opening Programs and selecting relief.elf displayed state 101. Escape exited with code 0. Returning to the desktop and using F10 and Enter powered off with all kernel self-tests passing.

The release uses relative rustc inputs and path remapping. A clean rebuild from an extracted kit and a separate checkout on the tested Windows toolchain gave the same ELF. Cross-platform compiler byte identity is outside this check. The bundled [builder](../tools/build.py) does not replace the shipped guest automatically.

## Repeat

Work from the engine directory. For the host tests and full-image regression run

~~~sh
cargo test --offline --locked --release
cargo build --offline --locked --release --example export
python -IBO tools/compare.py target/release/examples/export
~~~

On Windows add .exe to the exporter path. Python 3.14.7 was used. The normal comparison needs just the standard library. To repeat the original tile comparison add `--originals PATH` for a directory containing finish0/frames and finish1/frames, with Pillow installed. The historical 772 PNG files are separate from this release. The compact records allow offline regression without them.

For a guest check, use QEMU with its matching ROMs and an unsigned OVMF firmware pair. The test uses a fresh temporary disk, a disposable copy of the firmware variables, software CPU emulation, no guest networking and a loopback QMP monitor. It requires pyfatfs and Pillow. The tested environment used pyfatfs 1.1.0, fs 2.4.16, setuptools 80.10.2 and Pillow 13.0.0. The older fs package uses pkg_resources. NumPy 2.5.5 and SciPy 1.18.1 were used separately for input reproduction.

~~~sh
python -IBO tools/guest_check.py --firmware /usr/share/OVMF --output guest-run
~~~

Use a new output directory. Optional arguments include `--qemu PATH` for the actual executable, `--elf PATH` for a rebuilt guest and `--media PATH` for the repository's [daily-driver ZIP](https://github.com/KirtusJ/pcp-os/tree/fd42b4f0397e70f0843c48524ac9488fded702f2/examples/release-media/daily-driver) when using the standalone kit. The test is pinned to ISO SHA-256 `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3` and kernel measurement `52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550`. Changes to the media require a fresh compatibility check.

The release viewer accepts no untrusted file inputs. For custom data, review the chosen field mapping and solver separately. Agreement with the records establishes reproducibility at the recorded precision.
