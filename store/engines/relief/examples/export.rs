//! External example using the same library as the guest. Writes P6 PPM, or a
//! stream of consecutive PPMs with "all". Pass a packed state file optionally.
use relief::{illuminate, oscillator::*, paint, Point, Viewport, AREA, HEIGHT, WIDTH};
use std::{
    env, fs,
    io::{self, Write},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: export INDEX|all OUTPUT.ppm|- [states.bin]".into());
    }
    let file;
    let data: &[u8] = if args.len() == 3 {
        file = fs::read(&args[2])?;
        &file
    } else {
        DEMO
    };
    if data.is_empty() || !data.len().is_multiple_of(FRAME_BYTES) {
        return Err("invalid frame count".into());
    }
    let frames = data.len() / FRAME_BYTES;
    let range = if args[0] == "all" {
        0..frames
    } else {
        let n = args[0].parse::<usize>()?;
        if n >= frames {
            return Err("frame outside trajectory".into());
        }
        n..n + 1
    };
    let sink: Box<dyn Write> = if args[1] == "-" {
        Box::new(io::stdout().lock())
    } else {
        Box::new(fs::File::create_new(&args[1])?)
    };
    let mut writer = io::BufWriter::new(sink);
    let mut mid = vec![Complex::ZERO; SCRATCH];
    let mut wave = vec![Complex::ZERO; AREA];
    let mut mesh = vec![Point::ZERO; AREA];
    let mut rgb = vec![0; WIDTH * HEIGHT];
    let mut row = vec![0; 3 * WIDTH];
    for n in range {
        synthesize(data, n, &mut mid, &mut wave).map_err(|e| format!("frame {n}: {e:?}"))?;
        let totals = surface(&wave, &mut mesh).map_err(|e| format!("{e:?}"))?;
        illuminate(&mut mesh).unwrap();
        paint(&mesh, &mut rgb, Viewport::FULL).unwrap();
        eprintln!("{n},{},{},{}", totals.mass, totals.spin_z, totals.stripe);
        write!(writer, "P6\n{WIDTH} {HEIGHT}\n255\n")?;
        for line in rgb.chunks_exact(WIDTH) {
            for (ch, c) in row.chunks_exact_mut(3).zip(line) {
                ch.copy_from_slice(&c.to_be_bytes()[1..]);
            }
            writer.write_all(&row)?;
        }
    }
    writer.flush()?;
    Ok(())
}
