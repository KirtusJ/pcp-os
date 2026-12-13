"""B1 negative control: system_reset instead of F10+Enter; expected Q1 FALSE (QEMU does not exit, banner twice).
Predicate fixed first: Q1 with -no-reboot REMOVED, after the desktop line and F10+Enter, QEMU exits by itself
with status 0 within 60 s and the serial log shows the firmware banner (BdsDxe) only once (a reset would reboot
into firmware again and print it again, and QEMU would not exit).
"""
import hashlib, json, socket, subprocess, sys, time, zipfile
from pathlib import Path
HERE = Path("/home/user/pcp-os/examples/release-media/daily-driver")
out = Path(sys.argv[1]); assert not any(out.iterdir())
image = json.loads((HERE/"image.json").read_text())
with zipfile.ZipFile(HERE/image["archive"]) as z:
    (out/"desktop.iso").write_bytes(z.read(image["filename"]))
assert hashlib.sha256((out/"desktop.iso").read_bytes()).hexdigest() == image["sha256"]
for a, b in [("OVMF_CODE_4M.fd","code.fd"),("OVMF_VARS_4M.fd","vars.fd")]:
    (out/b).write_bytes(Path("/usr/share/OVMF",a).read_bytes())
mon = out/"m.sock"
cmd = ["qemu-system-x86_64","-machine","q35","-accel","tcg","-cpu","max","-m","1024",
 "-drive","if=pflash,unit=0,format=raw,readonly=on,file=code.fd","-drive","if=pflash,unit=1,format=raw,file=vars.fd",
 "-drive","media=cdrom,format=raw,readonly=on,file=desktop.iso","-boot","order=d","-nic","none",
 "-display","none","-monitor",f"unix:{mon},server,nowait","-serial","file:serial.log"]
def hmp(line):
    s=socket.socket(socket.AF_UNIX); s.connect(str(mon)); s.settimeout(5); time.sleep(0.2); s.recv(65536)
    s.sendall((line+"\n").encode()); time.sleep(0.5)
    try: r=s.recv(65536)
    except socket.timeout: r=b""
    s.close(); return r.decode(errors="replace")
t0=time.monotonic(); g=subprocess.Popen(cmd,cwd=out); log=out/"serial.log"; desk=False
while time.monotonic()-t0<180 and not desk and g.poll() is None:
    desk = log.exists() and "\ndesktop: " in log.read_text(errors="replace"); time.sleep(0.2)
time.sleep(3); status_before = hmp("info status")
hmp("system_reset")
try: rc=g.wait(timeout=60)
except subprocess.TimeoutExpired:
    st=hmp("info status"); g.kill(); g.wait(); rc=f"timeout ({st.strip()[-60:]})"
txt=log.read_text(errors="replace"); banners=txt.count("BdsDxe: starting")
(out/"desktop.iso").unlink()
res={"desktop":desk,"status_before":status_before.strip()[-40:],"qemu_exit":rc,"bdsdxe_starting_count":banners,
     "seconds":round(time.monotonic()-t0,2),"Q1": rc==0 and banners==1 and desk}
print(json.dumps(res)); (out/"result.json").open("x").write(json.dumps(res,indent=1))
sys.exit(0 if res["Q1"] else 1)
