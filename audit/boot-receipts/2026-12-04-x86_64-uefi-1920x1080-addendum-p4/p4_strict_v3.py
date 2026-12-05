"""Strict P4, version 3 (after Director 2's third finding on PR 448, comment 7426252825: version 2 wrote its result
with an unchecked, unclosed write, so a failed write could leave a partial file with stdout all=true and exit 0).

Usage: python3 p4_strict_v3.py <desktop.ppm>       (writes p4_strict_v3_result.json in the current directory)
Predicates S1-S4 and the nine controls are those of version 2, unchanged, on one bounded read.
Publication, new in this version:
 W1 refuse before reading if the result file exists (exit 3).
 W2 write the JSON to a temporary file in the same directory, flush, fsync and close it, each checked.
 W3 publish by hard link to the final name, which fails if the name exists; then remove the temporary file.
 W4 print the result and exit 0/1 by the predicates only after W3 succeeded. A failure in W2 or W3 exits 2,
    prints nothing on stdout, and leaves no file under the final name.
Exit codes: 0 all true, published, printed; 1 a predicate or control false, published, printed; 2 not published
(input unreadable, or W2/W3 failed); 3 result exists, nothing done; 4 published but the result could not be printed.
The published file, not stdout or the exit code alone, is the record: read it back.
Not covered: crash durability of the directory entry, Windows, a filesystem without hard links.
Versions 1 and 2 and their results are kept.
"""
import hashlib, json, os, sys
OUT = "p4_strict_v3_result.json"
def say(m):
    try: sys.stderr.write(m + "\n"); sys.stderr.flush()
    except (OSError, ValueError): pass
if os.path.lexists(OUT): say("refusing: " + OUT + " exists"); sys.exit(3)
HDR = b"P6\n1920 1080\n255\n"; N = 1920 * 1080 * 3
PIN = "502f29e29ae07394c7f378629b868b713d03aceec1df256efbf2e68983366189"
def strict(b, pin=None):
    s1 = b.startswith(HDR); s2 = s1 and len(b) == len(HDR) + N
    r = b[len(HDR):]
    d = {"S1": bool(s1), "S2": bool(s2), "S3": bool(s2 and r != r[:3] * (N // 3))}
    if pin is not None: d["S4"] = bool(len(b) == len(HDR) + N and hashlib.sha256(b).hexdigest() == pin)
    return d
ok = lambda d: all(d.values())
try:
    with open(sys.argv[1], "rb") as f: data = f.read(len(HDR) + N + 1)
except (OSError, IndexError) as e: say("not published, input unreadable: %r" % (e,)); sys.exit(2)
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
tmp = "%s.tmp.%d" % (OUT, os.getpid())
try:
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
    with os.fdopen(fd, "wb") as f:
        payload = (json.dumps(out, indent=1) + "\n").encode()
        if f.write(payload) != len(payload): raise OSError("short write")
        f.flush(); os.fsync(f.fileno())
    if os.path.getsize(tmp) != len(payload): raise OSError("size mismatch after close")
    os.link(tmp, OUT)
except OSError as e:
    try: os.unlink(tmp)
    except OSError: pass
    say("not published: %r" % (e,)); sys.exit(2)
try: os.unlink(tmp)
except OSError: pass
try: print(json.dumps(out)); sys.stdout.flush()
except (OSError, ValueError, AttributeError): say("published; result could not be printed"); os._exit(4)
sys.exit(0 if out["all"] else 1)
