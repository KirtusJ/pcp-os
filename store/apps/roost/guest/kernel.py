"""Build the opt-in Ethernet kernel from the PCP OS source. No system install."""
from pathlib import Path
import hashlib, json, os, shutil, subprocess as sp, zipfile
HERE = Path(__file__).resolve().parent
REV = "181b7fce1d4117778918cec441925fda9271fabf"
TARGET = "x86_64-unknown-none"
HOST = "x86_64-pc-windows-gnu"
PARTS = ("Cargo.toml Cargo.lock vectors crates/pcpos-kernel/src crates/pcpos-kernel/Cargo.lock "
         "crates/pcpos-kernel/.cargo crates/pcpos-kernel/Cargo.toml crates/pcpos-kernel/tools/measure.py "
         "crates/pcpos-kernel/linker.ld crates/pcpos-core crates/pcpos-model-media").split()
def digest(p):
    with p.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()
def build(stage, rust, root):
    repo = HERE.parents[3]
    stage = stage.resolve()
    rust = rust.resolve(strict=True)
    root = root.resolve(strict=True)
    # Keep outputs outside the checkout. No changes to its boot path.
    if stage.is_relative_to(repo) or not (root/"lib"/"rustlib"/TARGET/"lib").is_dir():
        raise ValueError("Use a new scratch path and an installed bare-metal target")
    stage.mkdir()
    env={k:v for k,v in os.environ.items() if k.upper() in {
        "USERPROFILE","APPDATA","SYSTEMROOT","SYSTEMDRIVE","COMSPEC","WINDIR","HOMEDRIVE",
        "HOMEPATH","TEMP","TMP","LOCALAPPDATA","PROGRAMDATA","NUMBER_OF_PROCESSORS","PATH","PATHEXT"}}
    tools=rust/("lib/rustlib/"+HOST+"/bin")
    linker=tools/"rust-lld.exe"
    env.update(PATH=os.pathsep.join([str(rust/"bin"),str(tools),str(Path(os.environ["SystemRoot"])/"System32"),str(Path(os.environ["SystemRoot"])),str(Path(shutil.which("git", mode=os.X_OK)).parent)]),
               CARGO_HOME=str(stage/"cargo"),CARGO_BUILD_JOBS="2",
               CARGO_TARGET_X86_64_UNKNOWN_NONE_LINKER=str(linker))
    def run(*args,cwd=stage):
        return sp.check_output(args,env=env,cwd=cwd,timeout=200).decode().strip()
    version=run(rust/"bin/rustc.exe","--version")
    if not version.startswith("rustc 1.91.1 "):
        raise SystemExit("unexpected host compiler")
    src=stage/"source"
    src.mkdir(exist_ok=True)
    archive=run("git","-C",str(repo),"-c","core.autocrlf=false","archive","-o",str(stage/"inputs.zip"),
                "--format=zip",REV+":PCP_OS_Rust",*PARTS)
    with zipfile.ZipFile(stage/"inputs.zip") as f:
        f.extractall(src)
    k=src/"crates/pcpos-kernel"
    # On x86-64 leaf 1 is available. Rust 1.91.1 still marks this intrinsic unsafe.
    # These two mechanical compatibility edits precede the explicit virtual-device handoff.
    compat={}
    for path in ("arch.rs","arch/elapsed.rs"):
        fn=k/"src"/path
        old=b"if core::arch::x86_64::__cpuid(1).edx & (1 << 16) == 0"
        new=b"if (unsafe { core::arch::x86_64::__cpuid(1) }).edx & (1 << 16) == 0"
        raw=fn.read_bytes()
        if raw.count(old)!=1: raise SystemExit("unexpected CPUID source")
        fn.write_bytes(raw.replace(old,new))
        compat[path]=digest(fn)
    handoff=HERE/"handoff.rs"
    driver=k/"src/dev/virtio_tx.rs"
    driver.write_bytes(driver.read_bytes()+b"\n"+handoff.read_bytes().replace(b"\r\n",b"\n"))
    boot=k/"src/main.rs"
    hook=b"    let bus = dev::bus_scan();"
    if boot.read_bytes().count(hook)!=1: raise SystemExit("unexpected driver discovery")
    boot.write_bytes(boot.read_bytes().replace(hook,hook+b"""
    #[cfg(feature = "guest-ethernet")]
    if failed == 0 && boot.exact_command_line().is_some_and(|s|
        s.split_ascii_whitespace().filter(|w| *w == "net_uefi=1").count() == 1) {
        match dev::virtio_tx::fixture_handoff(&bus) {
            Ok(status) => say!("PCP virtual Ethernet handoff OK: {}", status),
            Err(reason) => {
                say!("PCP virtual Ethernet handoff failed: {}", reason);
                arch::stop(false)
            }
        }
    }
"""))
    flags=["--sysroot="+str(root), "--remap-path-prefix="+str(stage)+"=pcpos",
           "--remap-path-prefix="+str(rust)+"=toolchain"]
    run(rust/"bin/cargo.exe","build","--locked","--release","--features","guest-ethernet,proposals",
        "--config","target."+TARGET+".rustflags="+json.dumps(flags),cwd=k)
    compiled=k/("target/"+TARGET+"/release/pcpos-kernel")
    out=stage/"ethernet.elf32"
    run(tools/"rust-objcopy.exe","-I","elf64-x86-64","-O","elf32-i386",compiled,out)
    import sys
    measured=run(sys.executable,"-IB","-X","utf8",k/"tools/measure.py",out)
    report=dict(revision=REV,compiler=version,target=TARGET,stdlib=TARGET,inputs=digest(stage/"inputs.zip"),handoff=digest(handoff),
                measurement=measured,cpuid_compat=compat,image=digest(out),features=["guest-ethernet","proposals"])
    print(json.dumps(report,indent=2))
    (stage/"build.json").write_text(json.dumps(report,indent=2)+"\n",encoding="utf8")
    if digest(out) != "21eab034adc30a089538ebb4f35c5b2301eb0a21711813e7529015957f966306":
        print("Different kernel build. Review the source, compiler, image and measurement before using a local pin.")

if __name__ == "__main__":
    import argparse
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--stage", type=Path, required=True)
    p.add_argument("--rust", type=Path, required=True, help="Rust 1.91.1 Windows GNU toolchain")
    p.add_argument("--root", type=Path, required=True, help="sysroot with x86_64-unknown-none")
    build(**vars(p.parse_args()))
