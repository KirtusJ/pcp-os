# Sol Averno 0.1.0 verification

The checks below used Windows x64, Rust 1.91.1 and QEMU on the development PC. The native and Windows hosts share game and rendering code. Agreement can miss a shared fault.

## Boot and launch

* The native ELF ran in the PCP OS x86-64 model-free UEFI environment at 1920 × 1080. The ISO SHA-256 was `2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3`. The desktop started the game. Startup checks passed and the game exited with code zero. See [serial output from kernel entry, line endings normalized](serial.log).
* With the same distribution's measured kernel, both the [Rust launcher](launcher.log) and the [seven-game menu](menu.log) loaded the published ELF by digest. Each test entered free roam, returned to the desktop and completed the kernel register check on shutdown. Kernel ELF SHA-256 was `c362b3b54846f865c28b3e75a8d6875281b8f62f4e9930aa36a74f1818fb9c7a`. The code and read-only data measurement was `52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550`.
* An earlier launcher attempt lacked a QEMU BIOS. A different, older kernel stopped at its keyboard self-test before loading the game. A menu test reached the power-off prompt before the scripted confirmation registered. The successful runs used QEMU with its firmware, the measured daily-driver kernel and extra time for the shutdown prompt. No kernel check was relaxed.

## Executables and replay

The Store edition uses a Source Sans 3 atlas. Its game modules and driving inputs match the local session build. The two published executables rebuilt byte for byte on the development machine. The Windows archive was extracted for another check with only the executable in the test working directory. See [Windows checks and RGB hashes](windows.json).

The 19 staged native views and the last frame of the 180-step driving tape matched the Windows output at every RGB pixel. The renderer uses a 960 × 540 base with additional detail and text at 1920 × 1080. The audio smoke test checks buffer submission. Controller input used simulated packets. Neither a physical controller nor a full campaign was tested.

[Recorded drive](paseo-central-720p.mp4) · 1,367 decoded frames, silent, 1280 × 720, 30 fps. This is a fixed-step PCP OS framebuffer capture, reduced from 1080p. The replay shows simulation time. The [host-clock sample](wall.json) in the UEFI run measured about 18 fps. The emulated Store launcher was much slower.

## Recheck

From the game directory, the following developer tests use Python on Windows x64 and a Rust MSVC toolchain. Pass the path to rustc as the first argument of the Check scripts if necessary.

```powershell
./Build-Windows.ps1
python -B -O Verify-Standalone.py build/SolAverno.exe --audio
python -B -O Check-Geometry.py
python -B -O Check-Map.py
python -B -O Check-First-Shift.py
python -B -O Check-Replay.py
```

* [Geometry](geometry.json) covers 95 assets. The assembled coupe uses 7,206 vertices and 8,348 triangles including all wheels. Its largest part has 1,064 vertices in a 1,088-entry cache. The ten coupe parts passed the edge-pair and component volume tests. This does not exclude all possible intersections.
* [Routing](network.json) matched all 51,529 ordered junction pairs. The guest drove the seven bridges in both directions.
* [First Shift](first-shift.json) reached the first statement at tick 780 without a collision. [Fixed-input replay](replay.json) exercised all three time trials twice, a delivery, a block circuit and an idle run. These are finite scripted tests.
* The optional `--guest` comparison requires a separately captured full set of 19 full-resolution images, Tape.png and serial.log. The Store includes selected previews and the [input sequence](inputs.txt). The [showroom](showroom.png) and [controls](controls.png) are guest captures.
