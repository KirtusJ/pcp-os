"""Optional local build inputs for checked references. No clone or package download."""
from io import BytesIO
from pathlib import Path, PurePosixPath
import os
import subprocess as sp
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parent
E = "473ffee04430c64282e1ab010e7dc5d08f30a5de"
S = "3a8ac9daa874eeea330b6314bc44caceccec1fe3"
FOLD = "languages/x86-64/fold"


def sources(repo, commit, items, dest):
    """Only named files from a known Git tree. Never use modified worktree files."""
    cmd = ["git", "--no-replace-objects", "-C", repo, "archive", "--format=tar", commit, "--", *items]
    data = sp.run(cmd, check=True, stdout=sp.PIPE, timeout=60).stdout
    with tarfile.open(fileobj=BytesIO(data), mode="r:") as entries:
        for member in entries:
            if member.isdir():
                continue
            name = PurePosixPath(member.name)
            if (not member.isreg() or name.is_absolute() or ".." in name.parts
                    or not all(c.isascii() and (c.isalnum() or c in "/._-") for c in member.name)):
                raise ValueError("unexpected archive member")
            target = dest.joinpath(*name.parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with target.open("xb") as out:
                out.write(entries.extractfile(member).read())


def prepare(temp, flags, repos):
    emperor, splendida = repos
    sources(emperor, E, [FOLD+"/src", FOLD+"/applications/utf8/scalars.ft01",
                          *(FOLD+"/packed/"+p for p in ("binding.rs", "linked.rs",
                            "query.rs"))], temp/"Emperor")
    sources(splendida, S, ["src"], temp/"Splendida")
    folder = temp/"Emperor"/FOLD
    deps = ["-L", "dependency="+str(temp)]
    for name, src in [("emperor_fold", folder/"src/lib.rs"),
                      ("splendida", temp/"Splendida/src/lib.rs"),
                      ("emperor_linked", folder/"packed/binding.rs")]:
        out = temp/("lib"+name+".rlib")
        # Only the final binding needs both libraries.
        sp.run([*flags, "--crate-type", "rlib", "--crate-name", name,
                *(deps if name == "emperor_linked" else ()), src, "-o", out],
               cwd=temp, check=True, timeout=90)
        deps += ["--extern", name+"="+str(out)]
    return [*deps, "--cfg", "roost_references"], {
        "ROOST_SCALAR_POLICY": str(folder/"applications/utf8/scalars.ft01")}


def exercise(emperor, splendida, compiler):
    with tempfile.TemporaryDirectory(prefix="roost-unit-") as tmp:
        d = Path(tmp)
        flags = [compiler, "--edition=2021", "-O", "-Dwarnings", "-Coverflow-checks=yes"]
        extra, env = prepare(d, flags, [emperor, splendida])
        test = d/("reference-test.exe" if sys.platform.startswith("win") else "reference-test")
        sp.run([*flags, *extra, "--test", ROOT/"references_test.rs", "-o", test],
               cwd=d, env=dict(os.environ, **env), check=True, timeout=90)
        sp.run([test, "--nocapture"], cwd=d, check=True, timeout=60)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("references.py EMPEROR_REPO SPLENDIDA_REPO RUSTC")
    exercise(*(Path(arg).resolve(strict=True) for arg in sys.argv[1:]))
