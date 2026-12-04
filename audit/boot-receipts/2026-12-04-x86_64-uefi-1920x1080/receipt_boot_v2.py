"""Receipt boot of the PCP OS model-free x86-64 UEFI ISO.

Predicates, fixed before the first run:
  P1 ISO bytes and SHA-256 equal image.json.
  P2 serial shows "long mode true" and the kernel measurement equal to image.json.
  P3 serial shows a line "desktop: 1920x1080 ...".
  P4 a QEMU screendump taken after P3 is exactly 1920x1080 and is not one flat colour.
  P5 after F10 + Enter the guest powers off on its own (QEMU exits 0) within 120 s, with no
     -no-reboot flag, and the firmware line "BdsDxe: starting" appears exactly once (no reset).
  P6 serial contains no "  FAIL " line and no "it is in SAFE".
  P7 exactly 72 serial lines begin "  pass " (README states 72) and none begins "  FAIL ".
v2 (after B1 review of v1): P7 enforced; P5 distinguishes power-off from reset; serial hashed as raw bytes.
Writes into a fresh output directory; refuses to reuse one.
"""
import hashlib, json, os, shutil, socket, subprocess, sys, time, zipfile
from pathlib import Path

REPO = Path("/home/user/pcp-os")
HERE = REPO / "examples/release-media/daily-driver"
out = Path(sys.argv[1]).resolve()
out.mkdir(parents=True, exist_ok=False)
image = json.loads((HERE / "image.json").read_text())
res = {"predicates": {}, "image_json": image}

with zipfile.ZipFile(HERE / image["archive"]) as z:
    info = z.getinfo(image["filename"])
    h = hashlib.sha256()
    with z.open(info) as s, (out / "desktop.iso").open("xb") as d:
        for c in iter(lambda: s.read(1 << 20), b""):
            h.update(c); d.write(c)
res["iso_sha256"] = h.hexdigest(); res["iso_bytes"] = info.file_size
res["predicates"]["P1"] = h.hexdigest() == image["sha256"] and info.file_size == image["bytes"]

shutil.copyfile("/usr/share/OVMF/OVMF_CODE_4M.fd", out / "code.fd")
shutil.copyfile("/usr/share/OVMF/OVMF_VARS_4M.fd", out / "vars.fd")
mon = out / "monitor.sock"
cmd = ["qemu-system-x86_64", "-machine", "q35", "-accel", "tcg", "-cpu", "max", "-m", "1024",
       "-drive", "if=pflash,unit=0,format=raw,readonly=on,file=code.fd",
       "-drive", "if=pflash,unit=1,format=raw,file=vars.fd",
       "-drive", "media=cdrom,format=raw,readonly=on,file=desktop.iso",
       "-boot", "order=d", "-nic", "none",
       "-display", "none", "-monitor", f"unix:{mon},server,nowait", "-serial", "file:serial.log"]
res["qemu_command"] = cmd
res["qemu_version"] = subprocess.run(["qemu-system-x86_64", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
res["ovmf_code_sha256"] = hashlib.sha256((out / "code.fd").read_bytes()).hexdigest()
t0 = time.monotonic()
g = subprocess.Popen(cmd, cwd=out)
log = out / "serial.log"

def hmp(line):
    s = socket.socket(socket.AF_UNIX); s.connect(str(mon)); s.settimeout(5)
    time.sleep(0.2); s.recv(65536)
    s.sendall((line + "\n").encode()); time.sleep(0.5)
    try: r = s.recv(65536)
    except socket.timeout: r = b""
    s.close(); return r.decode(errors="replace")

desk = None
while time.monotonic() - t0 < 180 and desk is None:
    txt = log.read_text(errors="replace") if log.exists() else ""
    desk = next((l for l in txt.splitlines() if l.startswith("desktop: ")), None)
    if g.poll() is not None: break
    time.sleep(0.2)
res["desktop_line"] = desk; res["seconds_to_desktop"] = round(time.monotonic() - t0, 2)
res["predicates"]["P3"] = bool(desk and desk.startswith("desktop: 1920x1080"))
time.sleep(5)
hmp(f"screendump {out/'desktop.ppm'}")
time.sleep(1)
ppm = (out / "desktop.ppm").read_bytes() if (out / "desktop.ppm").exists() else b""
w = hgt = None; flat = True
if ppm.startswith(b"P6"):
    parts = ppm.split(b"\n", 3); w, hgt = map(int, parts[1].split()); pix = parts[3]
    flat = len(set(pix[i:i+3] for i in range(0, len(pix), 3 * 997))) <= 1
res["screendump"] = {"width": w, "height": hgt, "sha256": hashlib.sha256(ppm).hexdigest(), "flat": flat}
res["predicates"]["P4"] = (w, hgt) == (1920, 1080) and not flat
hmp("sendkey f10"); time.sleep(1.5); hmp("sendkey ret")
try:
    rc = g.wait(timeout=120)
except subprocess.TimeoutExpired:
    g.kill(); rc = "timeout"
res["qemu_exit"] = rc; res["seconds_total"] = round(time.monotonic() - t0, 2)
txt = log.read_text(errors="replace")
res["bdsdxe_starting_count"] = txt.count("BdsDxe: starting")
res["predicates"]["P5"] = rc == 0 and res["bdsdxe_starting_count"] == 1
res["predicates"]["P2"] = "long mode true" in txt and (image["kernel_measurement"] + " (measured; equal to the value the loader named)") in txt
res["predicates"]["P6"] = "  FAIL " not in txt and "it is in SAFE" not in txt
passes = [l for l in txt.splitlines() if l.startswith("  pass ")]
res["kernel_pass_lines"] = len(passes)
res["predicates"]["P7"] = len(passes) == 72 and not any(l.startswith("  FAIL ") for l in txt.splitlines())
res["kernel_summary_lines"] = [l for l in txt.splitlines() if "checks" in l.lower() or "power" in l.lower()][-6:]
res["serial_sha256"] = hashlib.sha256(log.read_bytes()).hexdigest()
res["screendump_png"] = None
os.remove(out / "desktop.iso")
(out / "result.json").open("x").write(json.dumps(res, indent=1))
print(json.dumps(res, indent=1))
sys.exit(0 if all(res["predicates"].values()) else 1)
