"""Opt-in UEFI research fixture. Prepares a temporary disk and launches a
separate Roost cable and QEMU process. Does not import a model or request turns.
Requires Python 3.11+, pyfatfs, rustc with x86_64-unknown-none and QEMU.
"""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import queue
import re
import secrets
import shutil
import struct
import uuid
import zipfile
import subprocess as sp
import tempfile
import threading
import time
import warnings

HERE = Path(__file__).resolve().parent
STORE = HERE.parents[2]
ISO = "2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3"
KERNEL = "21eab034adc30a089538ebb4f35c5b2301eb0a21711813e7529015957f966306"
MEASURE = "8337c67cc9b1b9b1177cca6b2b808a3850bd9b45b4c7490f08a904d60d693d8e"
HIDDEN = getattr(sp, "CREATE_NO_WINDOW", 0)


def check(ok, why):
    if not ok:
        raise ValueError(why)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def build(t, rustc, sources=None, follow=None):
    ticket = t / "ticket"
    ticket.write_bytes(secrets.token_bytes(16))
    out = t / "console.elf"
    lib = t / "libpcp_guest.rlib"
    flags = [rustc, "--target=x86_64-unknown-none", "--edition=2021",
             "-Cpanic=abort", "-Copt-level=s", "-Ccode-model=large",
             "-Cno-redzone=yes", "-Crelocation-model=static", "-Cstrip=symbols",
             "-Coverflow-checks=yes", "-Dwarnings"]
    # Existing guest ABI types memset/memcpy with u8 rather than c_void pointers.
    sp.run(flags + ["-A", "suspicious-runtime-symbol-definitions",
                    "--crate-name", "pcp_guest", "--crate-type", "rlib",
                    STORE / "native/guest/src/lib.rs", "-o", lib],
           timeout=75, check=True, cwd=t)
    layout = STORE / "engines/relief/guest.ld"
    extra, env = [], {}
    if sources is not None:
        from references import prepare
        extra, env = prepare(t, flags, sources)
    build_env = dict(os.environ, ROOST_TICKET=str(ticket), **env)
    build_env.pop("ROOST_FOLLOW", None)
    if follow is not None:
        check(re.fullmatch("[A-Za-z][A-Za-z0-9-]{0,15}", follow), "invalid seat")
        build_env["ROOST_FOLLOW"] = follow
    sp.run(flags + extra + ["--extern", "pcp_guest=" + str(lib), "-Clink-arg=-T" + str(layout),
                    HERE / "main.rs", "-o", out], cwd=t, check=True, timeout=75,
           env=build_env)
    return ticket, out


def disk(t, args, elf, pin):
    with warnings.catch_warnings():
        warnings.filterwarnings("ignore", message="pkg_resources is deprecated.*")
        from pyfatfs.PyFatFS import PyFatFS
    image = t / "console.raw"
    # Derive a throwaway EFI disk from the stock release, never from a user's VM.
    if args.image.suffix.lower() == ".zip":
        with zipfile.ZipFile(args.image) as zf:
            member = zf.getinfo("pcp-os-x86_64-uefi-model-free.iso")
            check(member.file_size == 70_440_960, "wrong release size")
            iso = zf.read(member)
    else:
        check(args.image.stat().st_size == 70_440_960, "wrong ISO size")
        iso = args.image.read_bytes()
    check(hashlib.sha256(iso).hexdigest() == ISO, "unexpected model-free release")
    table, count, stride = struct.unpack_from("<QII", iso, 512 + 72)
    efi = uuid.UUID("c12a7328-f81f-11d2-ba4b-00a0c93ec93b").bytes_le
    indexes = [table*512 + i*stride for i in range(count)]
    slot, = [i for i in indexes if iso[i:i+16] == efi]
    first, last = struct.unpack_from("<QQ", iso, slot+32)
    sectors = 1+last-first
    boot = bytearray(2048*512)
    boot[446:462] = struct.pack("<B3sB3sII", 0, b"\0\2\0", 0xef, b"\xfe\xff\xff", 2048, sectors)
    boot[510:512] = b"\x55\xaa"
    with image.open("xb") as f:
        f.write(boot)
        f.write(iso[first*512:(last+1)*512])
    shutil.copyfile(args.firmware / "edk2-i386-vars.fd", t / "vars.fd")
    kernel = args.kernel.read_bytes()
    check(hashlib.sha256(kernel).hexdigest() == args.kernel_pin[0], "unexpected fixture kernel")
    measurement = args.kernel_pin[1]
    check(re.fullmatch(r"[a-f0-9]{64}", measurement), "invalid expected boot measurement")
    with PyFatFS(str(image), offset=2048*512, preserve_case=True) as fs:
        names = {p.upper(): p for p in fs.walk.files()}
        grub = names["/EFI/BOOT/GRUB.CFG"]
        fs.writebytes("/startup.nsh", b"fs0:\\EFI\\BOOT\\BOOTX64.EFI\r\n")
        line = f"multiboot /PCPOS/NETKERN.ELF image={measurement} edition=enterprise auto=Research then=menu net_uefi=1 net_image={pin}"
        check(len(line) < 250, "loader limit")
        fs.writebytes("/PCPOS/NETKERN.ELF", kernel)
        fs.writebytes("/PCPOS/NET.ELF", elf.read_bytes())
        fs.writebytes(grub, (line + "\nmodule /PCPOS/NET.ELF Research\nboot\n").encode("ascii"))
        check(hashlib.sha256(fs.readbytes("/PCPOS/NET.ELF")).hexdigest() == pin,
              "guest image readback")


def lines(proc):
    events = queue.Queue(maxsize=200)
    def read():
        try:
            for row in proc.stdout:
                events.put(row)
        finally:
            events.put(None)
    threading.Thread(target=read, daemon=True).start()
    return events


def stop(p):
    if p is not None and p.poll() is None:
        p.terminate()
        try:
            p.wait(timeout=8)
        except sp.TimeoutExpired:
            p.kill()
            p.wait(timeout=8)


class Monitor:
    def __init__(self, proc, t):
        self.proc, self.t = proc, t
        self.events = lines(proc)
        check("QMP" in json.loads(self.events.get(timeout=20)), "QMP handshake")
        self.command("qmp_capabilities")

    def command(self, op, **args):
        self.proc.stdin.write(json.dumps(dict(execute=op, arguments=args)).encode()+b"\n")
        self.proc.stdin.flush()
        for _ in range(60):
            reply = json.loads(self.events.get(timeout=15))
            if "event" not in reply:
                check("return" in reply, str(reply)[:160])
                return reply["return"]
        raise ValueError("QMP event bound")

    def key(self, name):
        self.command("send-key", keys=[dict(type="qcode", data=name)], **{"hold-time": 35})
        time.sleep(.08)

    def log(self):
        f = self.t / "serial.log"
        return f.read_text(encoding="utf8", errors="replace") if f.exists() else ""

    def wait(self, pattern, seconds=30, since=0):
        deadline = time.monotonic() + seconds
        while self.proc.poll() is None and time.monotonic() < deadline:
            text = self.log()[since:]
            check("ended FAULT" not in text and "KERNEL STOPPED:" not in text, "guest fault")
            # Ignore incomplete trailing serial lines.
            hit = re.search(pattern, text[:text.rfind("\n")+1], re.M)
            if hit:
                return hit
            if "Research ended" in text:
                break
            time.sleep(.08)
        raise ValueError("missing guest receipt: " + pattern)


@contextmanager
def session(args, interactive=False):
    check(shutil.disk_usage(tempfile.gettempdir()).free > args.image.stat().st_size + 2**30,
          "temporary image reserve")
    with tempfile.TemporaryDirectory(prefix="pcp-roost-") as temp:
        t = Path(temp)
        follow = getattr(args, "follow_seat", None)
        check(not (follow and args.references), "observer and interactive mode are separate")
        ticket, elf = build(t, args.rustc, args.references, follow)
        pin = digest(elf)
        disk(t, args, elf, pin)
        cable = vm = None
        fw = args.firmware
        with (t / "qemu.log").open("wb") as log:
            try:
                cable = sp.Popen([args.roost, str(args.port), args.seat, "cable", ticket],
                                 stdout=sp.PIPE, stdin=sp.DEVNULL, cwd=t, creationflags=HIDDEN)
                row = lines(cable).get(timeout=15)
                check(row and re.fullmatch(rb"CABLE 127\.0\.0\.1 [0-9]+\r?\n", row), "no cable")
                port = int(row.split()[2])
                stream = "stream,id=link,server=off,addr.type=inet,addr.host=127.0.0.1,addr.port=" + str(port)
                qcmd = [args.qemu, "-name", "PCP OS Roost", "-L", fw, "-machine", "q35",
                        "-accel", "tcg", "-cpu", "max", "-smp", "1", "-m", "256",
                        "-drive", "if=pflash,unit=0,format=raw,readonly=on,file=" + str(fw/"edk2-x86_64-code.fd"),
                        "-drive", "if=pflash,unit=1,format=raw,file=vars.fd",
                        "-drive", "if=ide,media=disk,format=raw,snapshot=on,file=console.raw",
                        "-boot", "order=c", "-netdev", stream,
                        "-device", "virtio-net-pci,netdev=link,disable-modern=on,vectors=0,mac=02:00:00:00:00:01,romfile=",
                        "-no-reboot", "-vga", "none", "-device", "VGA,xres=1920,yres=1080",
                        "-monitor", "none", "-serial", "file:serial.log", "-qmp", "stdio"]
                if not interactive:
                    qcmd.extend(["-display", "none"])
                vm = sp.Popen(qcmd, cwd=t, stdin=sp.PIPE, stdout=sp.PIPE, stderr=log,
                               creationflags=HIDDEN)
                q = Monitor(vm, t)
                pattern = r"^ROOST FOLLOW [1-7] [1-7]$" if follow else r"^ROOST DRAW [0-9]+ 0$"
                q.wait(pattern, 95)
                buf = q.log()
                check("PCP virtual Ethernet handoff OK" in buf and
                      (args.kernel_pin[1] + " (measured; equal") in buf and
                      re.search(r"starting Research \(\d+ bytes, SHA-256 " + pin, buf),
                      "missing guest measurements")
                print("Measured guest", pin, elf.stat().st_size, "bytes", flush=True)
                yield q
            except Exception:
                print("QEMU", (t / "qemu.log").read_bytes()[-250:])
                serial = t / "serial.log"
                if serial.exists():
                    print("Last boot messages", serial.read_bytes()[-640:])
                raise
            finally:
                stop(vm)
                stop(cable)


def config(for_test=False):
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--kernel-pin", nargs=2, metavar=("FILE_SHA256", "BOOT_MEASUREMENT"),
                   default=(KERNEL, MEASURE), help="operator-approved pair for a local kernel build")
    p.add_argument("--references", type=lambda x: Path(x).resolve(strict=True),
                   metavar=("EMPEROR", "SPLENDIDA"), nargs=2,
                   help="optional checked source-line references using pinned local checkouts")
    flags = ["firmware", "qemu", "image", "kernel", "roost", "rustc"]
    if not for_test:
        p.add_argument("--follow-seat", help="issue transport receipts for one room member")
        flags.append("seat")
        p.add_argument("--port", required=True, type=int)
    for flag in flags:
        p.add_argument("--" + flag, required=True, type=lambda x: Path(x).resolve(strict=True))
    return p


if __name__ == "__main__":
    with session(config().parse_args(), interactive=True) as q:
        while q.proc.poll() is None and "Research ended" not in q.log():
            time.sleep(.25)
