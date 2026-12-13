# Sol Averno

**0.1.0 · Third-person driving and exploration · Native PCP OS and Windows x64**

![A coupe reaches a junction outside Eclipse Spire on Paseo Central](evidence/paseo.png)

Four islands surround Port Averno. Take the coupe across a causeway, explore on foot or stop for a job. Visit four precincts to gather statements for the Chaos Council at Cocytus Hall. The street trials are optional. The city is open from the start.

[Windows x64 ZIP](dist/sol-averno-0.1.0-windows-x64.zip) · [PCP OS ELF](dist/solaverno.elf) · [Watch a drive in 720p](evidence/paseo-central-720p.mp4) · [Controls and routes](Play.md) · [Test record](evidence/README.md)

## First drive

On Windows, download the ZIP using **Download raw file**, extract it and run **SolAverno.exe**. The executable is unsigned and has the game data built in. No VM, Python, network connection or installation is required. The Windows version supports XInput.

Press **Enter** or **A** for free roam. Use **W** to accelerate, **A/D** to steer and **S** to brake. Open the map with **M** and the controls with **H**. Stop before using **G** to get out. The brass doors at Eclipse Spire open on approach. A restart clears progress. Expect fictional violence, flashes and camera shake.

![The four islands, the Nine Circles and a route to Cocytus Hall](evidence/archipelago.png)

## Native PCP OS

From the repository root, follow the [native launcher setup](../../native/README.md). The game needs a 1920 × 1080 framebuffer. In the desktop, press Enter on Programs and choose **solaverno.elf**. Escape leaves the game.

```sh
sh PCP_OS_Rust/crates/pcpos-kernel/run.sh build
cargo run --locked --release --manifest-path store/native/Cargo.toml -- PCP_OS_Rust/crates/pcpos-kernel/target/pcpos-kernel.elf32 sol-averno
```

Alternatively, use `sh store/play-native.sh` for the complete games menu. The guest uses the keyboard and can run silently. See the [Store guide](../../README.md#play-on-pcp-os) for QEMU sound. Software emulation can be very slow. The Windows build is the better option for interactive play on a Windows PC.

## Build from source

The Rust files in [src](src/) serve both hosts. The renderer is a fork of [Heliograph](../../engines/heliograph/) with game-specific geometry and materials. The simulation uses fixed 30 Hz world updates and four chassis steps per update. Physics is planar. Grip, drivetrain and collision parameters are estimates. The game has one walkable lobby, scripted pedestrians and traffic on prepared routes.

Run these commands from this directory with Rust 1.91.1 or a compatible toolchain.

| Target | Command | Output |
| --- | --- | --- |
| PCP OS | `rustup target add x86_64-unknown-none` followed by `sh build-guest.sh` | `build/solaverno.elf` |
| Windows x64 | `./Build-Windows.ps1` in PowerShell with the MSVC Rust toolchain | `build/SolAverno.exe` |

Builds write into `build`. The launcher reads the published ELF in `dist`. [SHA256SUMS.txt](SHA256SUMS.txt) covers the downloads and preview. The Windows ZIP also contains the EXE digest.

The prepared masks in `data` are generated from [Source Sans 3](type/), licensed under the [SIL Open Font License](type/OFL.txt). Both builds use the same masks. `python cook.py` regenerates them with Pillow 13.0.0. A normal build needs no font tools. See [notices](NOTICE.md) for provenance.
