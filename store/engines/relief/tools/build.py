"""Build the release ELF via stable relative rustc inputs. Python 3.11+, Rust 1.91.1."""
from pathlib import Path
import hashlib
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-unknown-none"


def main():
    opts = tomllib.loads((ROOT / ".cargo/config.toml").read_text(encoding="utf8"))
    flags = list(opts["target"][TARGET]["rustflags"])
    flags.append(f"--remap-path-prefix={ROOT.parents[2]}=pcp-os")
    dest = Path("target", TARGET, "release")
    (ROOT/dest).mkdir(parents=True, exist_ok=True)
    # Cargo's path-dependent crate metadata can reorder the binary. Give
    # rustc invariant source names and crate identities for the release.
    def build(name, source, kind, *extra):
        output = dest/(f"lib{name}.rlib" if kind=="rlib" else name)
        subprocess.run(["rustc","--edition=2021","--target",TARGET,
                        "--crate-name",name,"--crate-type",kind,
                        "-C","opt-level=3","-C","codegen-units=1",
                        "-C","overflow-checks=yes","-C","panic=abort",
                        "-C","strip=symbols","-C","metadata=relief_0_1_0",
                        *flags,*extra,source,"-o",str(output)],cwd=ROOT,check=True)
        return str(output)
    support=build("pcp_game_guest","../../native/guest/src/lib.rs","rlib")
    engine=build("relief","src/lib.rs","rlib")
    build("relief_lab","src/main.rs","bin","--extern",f"pcp_game_guest={support}",
          "--extern",f"relief={engine}")
    elf = (ROOT/dest/"relief_lab").read_bytes()
    if not elf.startswith(b"\x7fELF\x02\x01"):
        raise RuntimeError("expected a little-endian ELF64")
    for path in (ROOT.parents[2],Path.home()):
        if len(str(path))>3 and any(k.encode() in elf for k in (str(path),path.as_posix())):
            raise RuntimeError("absolute build path in guest executable")
    print("ELF",len(elf),hashlib.sha256(elf).hexdigest())


if __name__=="__main__":
    main()
