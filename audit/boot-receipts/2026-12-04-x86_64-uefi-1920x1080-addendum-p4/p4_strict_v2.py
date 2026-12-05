"""Strict P4, version 2 (after Director 2's second finding on PR 448: version 1 hashed a second read of the path).

Usage: python3 p4_strict_v2.py <desktop.ppm>       (writes p4_strict_v2_result.json; refuses to overwrite)
One bounded read of len(header) + raster + 1 bytes; every predicate is computed on that one buffer.
 S1 the buffer begins with exactly b"P6\n1920 1080\n255\n".
 S2 the buffer is exactly header + 1920*1080*3 bytes long (a longer file fills the extra byte and fails).
 S3 the raster differs from a repetition of its first RGB pixel.
 S4 the buffer has the exact complete length and its SHA-256 equals the pinned value.
Controls as in version 1, plus: a buffer with the right bytes and one trailing byte -> S4 refuses.
A pass qualifies the bytes read in this one call, not the later identity of the path. Version 1 and its result are kept.
"""
import hashlib, json, sys
HDR = b"P6\n1920 1080\n255\n"; N = 1920 * 1080 * 3
PIN = "502f29e29ae07394c7f378629b868b713d03aceec1df256efbf2e68983366189"
def strict(b, pin=None):
    s1 = b.startswith(HDR); s2 = s1 and len(b) == len(HDR) + N
    r = b[len(HDR):]
    d = {"S1": bool(s1), "S2": bool(s2), "S3": bool(s2 and r != r[:3] * (N // 3))}
    if pin is not None: d["S4"] = bool(len(b) == len(HDR) + N and hashlib.sha256(b).hexdigest() == pin)
    return d
ok = lambda d: all(d.values())
with open(sys.argv[1], "rb") as f: data = f.read(len(HDR) + N + 1)
res = strict(data, PIN)
base = bytes(N); nf = base[:-1] + b"\x01"; good = HDR + nf; gpin = hashlib.sha256(good).hexdigest()
controls = {"nonflat_last_pixel_pass": ok(strict(good, gpin)) is True,
            "minus_one_byte_refuse": ok(strict(HDR + nf[:-1])) is False,
            "plus_one_byte_refuse": ok(strict((good + b"\x00")[:len(HDR) + N + 1])) is False,
            "plus_one_byte_S4_refuse": strict((good + b"\x00")[:len(HDR) + N + 1], gpin)["S4"] is False,
            "magic_P60_refuse": ok(strict(b"P60\n1920 1080\n255\n" + nf)) is False,
            "maxval_65535_refuse": ok(strict(b"P6\n1920 1080\n65535\n" + nf)) is False,
            "flat_refuse": ok(strict(HDR + base)) is False,
            "two_images_refuse": ok(strict((good + good)[:len(HDR) + N + 1])) is False,
            "wrong_pin_refuse": strict(good, PIN)["S4"] is False}
out = {"predicates": res, "controls_as_expected": controls, "bytes_read": len(data), "read_request": len(HDR) + N + 1,
       "all": ok(res) and all(controls.values()), "python": sys.version.split()[0]}
open("p4_strict_v2_result.json", "x").write(json.dumps(out, indent=1) + "\n"); print(json.dumps(out)); sys.exit(0 if out["all"] else 1)
