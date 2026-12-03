# PCP OS Native Studio

Native Studio brings two graphics programs into the Programs menu of the PCP OS x86-64 UEFI desktop. Paint records editable brush strokes on layers. SVGProof reads path-based SVG, previews the artwork and exports a raster proof or an eligible spot-colour PDF. Both programs run inside the guest at a desktop resolution of 1920 × 1080.

## Launching the native workstation

Extract the portable workstation ZIP into a folder. The launcher requires Python 3.9 or later, QEMU with x86-64 system emulation, and a matching pair of unsigned x86-64 OVMF code and variable images. QEMU and its firmware are supplied by the host installation. Run the following command from the extracted folder. On Windows, the included **Open Native Studio.cmd** starts the same launcher.

```sh
python boot/studio.py
```

Press Enter at the desktop to open Programs, select Paint or SVGProof with the arrow keys, and press Enter. Escape returns to the desktop menu. The launcher prints the location of the session's exports folder. When QEMU or its firmware is outside the expected location, supply the executable and firmware files with `--qemu`, `--code` and `--vars-template`. Each session creates its own disk and private firmware variables.

## Editable painting and vector proofs

In Paint, use the arrow keys to position the cursor and press **A** at three positions to draw a curved stroke. **L** selects the layer, **V** toggles visibility and **S** saves the editable document and its PNG. The included PAINT1 example is 2552 × 3579 pixels. Retain the exported DAT to continue editing after shutdown.

In SVGProof, open a path-based document with explicit dimensions and a viewBox. The supplied press control uses flat Rodrick red and white. Eligible closed paths export to a vector PDF with a named RodrickRed ink. A supported drawing with a different palette can still produce a PNG. Text, masks, filters, embedded raster images and external references fall outside the supported input subset. Keep the exported SVG for editing.

```sh
python boot/studio.py vector vector/press-control.svg --dpi 300
python boot/studio.py paint paint/painting.dat
python boot/studio.py --check --session studio-check
```

The combined check boots both editors, saves the paint control and closes the VM. Its session contains the measured boot record, framebuffer captures and recovered exports. Use a fresh or empty session folder. A guest save is available after shutdown once the host has collected its completed export.

## Program sources and runtime provenance

The [Paint source package](paint/source.zip) and [SVGProof source package](vector/svgproof-source.zip) include their build scripts, pinned library sources and notices. The standalone package also includes editable controls, both x86-64 executables, the existing PCP kernel and its EFI loader. The launcher checks the expected runtime hashes before boot. The original copyright and distribution notices accompany the programs and runtime in the archive.

The Store listing identifies the release bytes by digest and immutable commit. Run `python bundle.py` in the application directory to rebuild the portable ZIP from these files. An accepted digital proof establishes how the program processed its input. Physical print reproduction and final page composition require their own checks.
