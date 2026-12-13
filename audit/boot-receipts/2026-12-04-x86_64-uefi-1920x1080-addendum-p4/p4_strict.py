"""Strict P4 for the boot receipt of 4 December 2026 (addendum after Director 2's finding, PR 448).

Usage: python3 p4_strict.py <desktop.ppm>          (writes p4_strict_result.json; refuses to overwrite)
Predicates, fixed before the first run:
 S1 the file begins with exactly b"P6\n1920 1080\n255\n" (the header QEMU 8.2.2 screendump wrote).
 S2 exactly 1920*1080*3 = 6,220,800 raster bytes follow (read is bounded at one byte more).
 S3 the whole raster differs from a repetition of its first RGB pixel (not flat).
 S4 the file's SHA-256 equals the value pinned in the receipt.
Controls (built in memory, expected outcome stated): canonical non-flat with one changed last pixel -> pass;
raster minus one byte, plus one byte, magic P60, maxval 65535, full flat, two concatenated images -> refuse.
This is a parser for the one observed producer format, not for Netpbm in general. A pass shows a complete,
non-flat 1920x1080 RGB raster with the pinned bytes; it does not identify the desktop.
"""
import hashlib, json, sys
HDR = b"P6\n1920 1080\n255\n"; N = 1920 * 1080 * 3
PIN = "502f29e29ae07394c7f378629b868b713d03aceec1df256efbf2e68983366189"
def strict(b):
    if not b.startswith(HDR): return {"S1": False, "S2": False, "S3": False}
    r = b[len(HDR):len(HDR) + N + 1]
    s2 = len(r) == N
    return {"S1": True, "S2": s2, "S3": bool(s2 and r != r[:3] * (N // 3))}
ok = lambda d: all(d.values())
with open(sys.argv[1], "rb") as f: data = f.read(len(HDR) + N + 1)
res = strict(data); res["S4"] = hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest() == PIN
base = bytes(N); nf = base[:-1] + b"\x01"
controls = {"nonflat_last_pixel_pass": ok(strict(HDR + nf)) is True,
            "minus_one_byte_refuse": ok(strict(HDR + nf[:-1])) is False,
            "plus_one_byte_refuse": ok(strict(HDR + nf + b"\x00")) is False,
            "magic_P60_refuse": ok(strict(b"P60\n1920 1080\n255\n" + nf)) is False,
            "maxval_65535_refuse": ok(strict(b"P6\n1920 1080\n65535\n" + nf)) is False,
            "flat_refuse": ok(strict(HDR + base)) is False,
            "two_images_refuse": ok(strict(HDR + nf + HDR + nf)) is False}
out = {"predicates": res, "controls_as_expected": controls, "file_bytes_expected": len(HDR) + N,
       "all": ok(res) and all(controls.values()), "python": sys.version.split()[0]}
open("p4_strict_result.json", "x").write(json.dumps(out, indent=1) + "\n"); print(json.dumps(out)); sys.exit(0 if out["all"] else 1)
