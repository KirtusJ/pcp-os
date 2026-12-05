#![forbid(unsafe_code)]
use pcpos_boot_verifier::{check_serial, read_bounded, verify_bundle, SERIAL_MAX};
use std::{env, path::Path, process::ExitCode};

#[cfg(unix)]
mod capture;

fn run() -> Result<(), String> {
    let a: Vec<String> = env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("serial") if a.len()==3 => {
            let b=read_bounded(Path::new(&a[2]),SERIAL_MAX)?;
            let r=check_serial(&b)?;
            println!("SERIAL CONSISTENT ONLY; {} labels; SHA-256 {}; no full boot acceptance",r.passed,r.sha256);
            Ok(())
        }
        Some("verify") if a.len()==3 => {
            let r=verify_bundle(Path::new(&a[2]))?;
            println!("CAPTURE CONSISTENT; {} labels; serial SHA-256 {}; not authenticated attestation",r.passed,r.sha256);
            Ok(())
        }
        #[cfg(unix)]
        Some("capture") if a.len()==7 => {
            capture::capture(Path::new(&a[2]),Path::new(&a[3]),Path::new(&a[4]),Path::new(&a[5]),Path::new(&a[6]))?;
            Ok(())
        }
        _ => Err("usage: pcpos-boot-verifier serial SERIAL | verify CAPTURE_DIR | capture NEW_DIR ISO OVMF_CODE OVMF_VARS ABSOLUTE_QEMU_PATH (Unix)".into()),
    }
}
fn main()->ExitCode {
    match run() {
        Ok(())=>ExitCode::SUCCESS,
        Err(e)=>{eprintln!("REFUSED / HOLD: {e}");ExitCode::from(1)}
    }
}
