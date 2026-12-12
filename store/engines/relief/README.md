# Relief 0.1.0

**Scientific field renderer for PCP OS** · `kirtusj/relief` · x86-64 native guest · Rust library

[Viewer ELF](dist/relief.elf) · [Source and replay kit](https://github.com/KirtusJ/pcp-os/blob/master/store/engines/relief/dist/relief-0.1.0.zip) · [Verification](evidence/README.md) · [Research sources](reference/README.md)

![The PCP OS guest showing state 101 of a two-mode oscillator. Two pale ridges are separated by a band of orange and turquoise.](evidence/viewer.png)

Relief takes a sampled field and draws a shaded surface. It renders any rectangular viewport of a 3840 × 2160 canvas, including four independently drawn 1920 × 1080 tiles. A second application can use the same allocation-free library without adopting the example simulation.

The viewer opens at state 101 of a **simulated spin coupled to two oscillator modes**. The guest reconstructs each state from spectral coefficients. Height follows the square root of the position density. Turquoise indicates positive local Z spin, orange negative and cream balanced. Lighting serves only to make the surface legible. The two horizontal axes are oscillator coordinates. Times and coordinates are dimensionless. The 512 × 512 numerical grid and the 4K output resolution have different meanings.

## Open the guest

In a PCP OS checkout with the native launcher's measured ELF32 kernel, run from the repository root. Replace KERNEL with the actual file path.

~~~sh
cargo run --locked --release --manifest-path store/native/Cargo.toml -- KERNEL relief
~~~

On the current desktop, press Enter on Programs and Enter again on relief.elf. The [native launcher instructions](https://github.com/KirtusJ/pcp-os/tree/master/store/native) cover kernel preparation and QEMU. The downloadable kit includes the guest and its Rust sources. It uses the repository's launcher or the UEFI check below. It contains no emulator, operating system image or firmware.

| Key | Action |
|---|---|
| Left / Right | Move by one state, stopping at the ends |
| A / D | Move by twelve states |
| Space | Advance to the next landmark, wrapping to state zero |
| P | Play the sequence in a loop or pause. Playback follows rendering speed. |
| 1 / 2 / 3 / 4 | Inspect upper left, upper right, lower left or lower right at full pixel resolution |
| 0 | Return to the fitted view with legend and time |
| Esc | Exit to PCP OS |

Manual navigation pauses playback. A guest screen can take seconds to redraw under software emulation. The executable requests console, display and keys. It opens no data files at runtime and needs no network, model download or installed fonts. The native launcher can show additional default guest permissions.

## Build or reuse

Run the following inside **store/engines/relief** so Cargo sees the bare-metal linker configuration. Rust 1.91.1 was used for this release. Keep the sibling store/native/guest crate in place. The extracted kit preserves that layout.

~~~sh
rustup target add x86_64-unknown-none
cargo test --offline --locked --release
cargo build --offline --locked --release --target x86_64-unknown-none --features guest --bin relief
cargo build --offline --locked --release --example export
cargo run --offline --locked --release --example export -- 101 field.ppm
~~~

For a release build run `python -IB tools/build.py` from the same directory with Python 3.11 or newer. It calls rustc with fixed crate identities, relative input names, and remapped diagnostic paths. It reports the SHA-256 of target/x86_64-unknown-none/release/relief_lab. The Store ELF uses that configuration. Copy this output to dist/relief.elf when preparing a new release. After refreshing the evidence, run `python -IB tools/kit.py OUTPUT.zip` with a new filename to package the engine and its guest dependency. The direct Cargo command above is for development and can embed local paths.

The export command writes a new full-resolution P6 PPM without interface labels. The program rejects an existing output file. The exporter also accepts `all -` to stream consecutive PPMs to standard output, with integer measurement rows on standard error. Use a binary-safe pipe. For instance in a POSIX shell with FFmpeg installed, from this same directory,

~~~sh
target/release/examples/export all - 2>fields.csv | ffmpeg -v error -f image2pipe -framerate 24 -vcodec ppm -i - -c:v libx264 -crf 12 -pix_fmt yuv420p -n relief.mp4
~~~

The file plays at a chosen presentation rate. Movie compression is unsuitable for numerical regression. Use the raw pixels or CSV instead.

### Draw a different field

The Rust library owns no global buffers. Allocate one row-major array of 512 × 512 points, choose a height in canvas pixels from 0 through 2160 and a signed palette coordinate from −128 through 128 for each point. Zero height reveals the coordinate grid. Zero balance selects the neutral color. Use a consistent physical scale across frames.

~~~rust
use relief::{illuminate, paint, Point, Viewport, AREA, GRID};

fn render(mut sample: impl FnMut(usize, usize) -> (u16, i16))
    -> Result<Vec<u32>, relief::Error>
{
    let mut mesh = vec![Point::ZERO; AREA];
    for (i, p) in mesh.iter_mut().enumerate() {
        let (height, balance) = sample(i % GRID, i / GRID);
        *p = Point::new(height, balance)?;
    }
    illuminate(&mut mesh)?;
    let v = Viewport::quadrant(0)?;
    let mut pixels = vec![0; v.stride * v.height];
    paint(&mesh, &mut pixels, v)?;
    Ok(pixels)
}
~~~

Call illuminate once per fresh unlit grid. Reuse the shaded grid across tiles. Coordinates and stride are in pixels, the origin is top left and packed color is 0x00RRGGBB. Viewport clipping preserves the interpolation denominator, so a join agrees with the corresponding rectangle of the full raster. A guest can use static buffers instead of Vec. See [the native entry point](src/main.rs).

### Supply a compatible oscillator trajectory

The included adapter assumes the fixed joint spin/parity sector of the example. For other state spaces use the point API. To supply the same model with other parameters, produce a finite normalized complex NumPy array of shape (frames, 68, 48) in x-mode, y-mode order. The external packer validates shape, finiteness, amplitude limits and frame norm. It requires NumPy. Use a new output directory.

~~~sh
python -IB tools/prepare.py trajectory.npy packed
cargo run --locked --offline --release --example export -- 0 alternate.ppm packed/states.bin
~~~

The three little-endian assets define the reproduction contract.

| Asset | Contents |
|---|---|
| states.bin | Consecutive 26,112-byte frames. Each of 68 × 48 coefficients is a real and imaginary signed 32-bit integer scaled by 2²³. |
| basis.bin | 512 × 68 signed 32-bit Hermite samples scaled by 2¹⁸ at cell centers across a span of 11.2 oscillator units. |
| tables.bin | 100,001 height and 193 × 193 lighting entries as unsigned 16-bit integers, followed by 257 palette and 2,160 sky colors as unsigned 32-bit integers. |

The guest embeds the particular 193-state demonstration. Its state indices, time scale, labels and landmarks describe that trajectory. The exporter accepts other lengths. Use [the solver notes](reference/README.md) for the original trajectory and [verification guide](evidence/README.md) for checks.

Developed for Kirtus Justus with OpenAI Codex assistance. PCP OS proprietary terms apply. The example supplies a theoretical calculation and a rendering regression fixture. No experimental observation is claimed.
