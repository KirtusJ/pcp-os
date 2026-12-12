"""Pack the selected Store sources, native support and tested ELF into a stable ZIP."""
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import argparse

ENGINE=Path(__file__).resolve().parents[1]
ROOT=ENGINE.parents[2]
GUEST=ROOT/"store/native/guest"


def files():
    for item in (".cargo/config.toml",".gitattributes","Cargo.toml","Cargo.lock","guest.ld",
                 "README.md","dist/relief.elf"):
        yield ENGINE/item
    for name,suffixes in {
        "src":{".rs"}, "examples":{".rs"}, "tests":{".rs"}, "tools":{".py"},
        "assets":{".bin"}, "reference":{".md",".c",".py",".json"},
        "evidence":{".txt",".md",".csv",".png",".json"}
    }.items():
        for f in (ENGINE/name).iterdir():
            if f.is_file() and f.suffix in suffixes:
                yield f
    yield GUEST/"Cargo.toml"
    yield from (GUEST/"src").glob("*.rs")
    yield from (GUEST/"tests").glob("*.rs")
    yield ROOT/"PCP_OS_Rust/NOTICE.md"


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output",type=Path,help="new output ZIP")
    args=parser.parse_args()
    entries={}
    for p in files():
        data=p.read_bytes()
        if p.suffix not in {".bin",".elf",".png"}:
            data=data.replace(b"\r\n",b"\n")
        entries[p.relative_to(ROOT).as_posix()]=data
    entries["START.md"]=b"""# Relief 0.1.0 for PCP OS

Begin with [the engine guide](store/engines/relief/README.md).
Run build and test commands inside store/engines/relief.
Keep store/native/guest beside it. See [the notice](PCP_OS_Rust/NOTICE.md).
"""
    entries["SHA256SUMS.txt"]="".join(
        f"{sha256(data).hexdigest()}  {name}\n" for name,data in sorted(entries.items())
    ).encode()
    with ZipFile(args.output,"x") as z:
        for name,data in sorted(entries.items()):
            info=ZipInfo(name,date_time=(2026,12,12,0,0,0))
            info.create_system=3
            info.external_attr=0o100644<<16
            z.writestr(info,data,compress_type=ZIP_DEFLATED,compresslevel=9)
    with ZipFile(args.output) as z:
        if z.testzip() is not None or set(z.namelist())!=set(entries):
            raise RuntimeError("archive inventory or CRC")
        for name,data in entries.items():
            if z.read(name)!=data:
                raise RuntimeError(name)
    print(len(entries),"entries",sha256(args.output.read_bytes()).hexdigest())


if __name__=="__main__":
    main()
