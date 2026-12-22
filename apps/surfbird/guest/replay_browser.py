"""Drive the Surfbird text browser in a PCP OS guest with a keyboard, against live sites.

QEMU's user network runs with restrict=on. Its single forward, 10.0.2.100:443, starts one
surfbird-gateway process for each connection. The guest does TCP, TLS 1.3 and HTTP itself.
"""

import argparse
import hashlib
import json
import re
import secrets
import shlex
import ssl
import struct
import subprocess
import sys
import time
from pathlib import Path

from packet_trace import GUEST_IP, GUEST_MAC, frames

PEER = bytes([10, 0, 2, 100])
NIC = "virtio-net-pci,netdev=web,disable-modern=on,vectors=0,mac=02:00:00:00:00:01,romfile="
PLAIN = {" ": "spc", "-": "minus", "=": "equal", "[": "bracket_left", "]": "bracket_right", ";": "semicolon",
         "'": "apostrophe", "`": "grave_accent", "\\": "backslash", ",": "comma", ".": "dot", "/": "slash"}
SHIFTED = dict(zip('!@#$%^&*()_+{}:"~|<>?', [*"1234567890", "minus", "equal", "bracket_left", "bracket_right",
               "semicolon", "apostrophe", "grave_accent", "backslash", "comma", "dot", "slash"]))


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def settings(start="", ca=None):
    """The three small files the guest reads. ca is the PEM root of a proxy that signs its own certificates."""
    require(len(start) < 256 and start.isascii(), "start address too long or not ASCII")
    der = ssl.PEM_cert_to_DER_cert(ca.read_text()) if ca else b""
    require(len(der) <= 4094, "root certificate too large")
    return {
        "net.cfg": (443).to_bytes(2, "big") + secrets.token_bytes(10),
        "url.cfg": start.encode("ascii").ljust(256, b"\0"),
        "ca.cfg": (len(der).to_bytes(2, "big") + der).ljust(4096, b"\0"),
    }


def netdev(gateway, log, hosts=("any",)):
    """QEMU starts the command without a shell. Its option parser needs commas doubled."""
    command = shlex.join([str(Path(gateway).resolve()), str(Path(log).resolve()), *hosts]).replace(",", ",,")
    return f"user,id=web,ipv6=off,restrict=on,guestfwd=tcp:10.0.2.100:443-cmd:{command}"


class Browser:
    """command(name, **arguments) sends one QMP command. log() returns the serial text so far."""

    def __init__(self, command, log, alive=lambda: True):
        self.command, self.log, self.alive = command, log, alive

    def press(self, name, shift=False):
        names = ["shift", name] if shift else [name]
        for down in (True, False):
            keys = names if down else names[::-1]
            self.command("input-send-event", events=[
                dict(type="key", data=dict(down=down, key=dict(type="qcode", data=k))) for k in keys])
            time.sleep(0.012)

    def type(self, text):
        for c in text:
            if c in SHIFTED or c.isupper():
                self.press(SHIFTED.get(c, c.lower()), shift=True)
            else:
                self.press(PLAIN.get(c, c))

    def wait(self, pattern, since, seconds=90):
        end = time.monotonic() + seconds
        while time.monotonic() < end and self.alive():
            text = self.log()[since:]
            hit = re.search(pattern, text[: text.rfind("\n") + 1], re.M)
            if hit:
                return hit
            require("SURFBIRD error" not in text, "guest error: " + text[-300:])
            time.sleep(0.05)
        raise RuntimeError(f"no {pattern!r} in the guest log: {self.log()[since:][-600:]}")

    def page(self, since):
        """Wait for the next page and read what the guest reported about it."""
        ready = self.wait(r"^SURFBIRD ready (\d+) (\d+) (\d+)$", since)
        part = self.log()[since:][: ready.start()]
        one = lambda key: (re.findall(rf"^SURFBIRD {key} (.*)$", part, re.M) or [""])[-1].strip()
        links = re.findall(r"^SURFBIRD link (\d+) (\S+) (.*)$", part, re.M)
        return dict(url=one("page"), status=int(ready[1]), rows=int(ready[2]), link_count=int(ready[3]), title=one("title"),
                    text=one("text"), error=one("page-error"), requests=re.findall(r"^SURFBIRD open (.*)$", part, re.M),
                    links=[dict(number=int(n), url=u, words=w.strip()) for n, u, w in links])

    def act(self, name, shift=False):
        mark = len(self.log())
        self.press(name, shift)
        self.wait(r"^SURFBIRD view ", mark)

    def visit(self, text):
        mark = len(self.log())
        self.act("g")
        self.type(text)
        self.press("ret")
        return self.page(mark)

    def key_page(self, name):
        mark = len(self.log())
        self.press(name)
        return self.page(mark)

    def view(self, mark):
        """The selected link after a key, or -1."""
        return int(self.wait(r"^SURFBIRD view \d+ (-?\d+)$", mark)[1])

    def follow(self, link):
        """Find a reported link by its words, as a reader would, and open it."""
        self.act("home")
        self.act("slash")
        self.type(link["words"][:40])
        mark = len(self.log())
        self.press("ret")
        for _ in range(40):
            if self.view(mark) == link["number"]:
                return self.key_page("ret")
            mark = len(self.log())
            self.press("n")
        raise RuntimeError(f"link {link} was not reached")


class Monitor:
    def __init__(self, vm):
        self.vm = vm
        vm.stdout.readline()
        self.command("qmp_capabilities")

    def command(self, name, **arguments):
        self.vm.stdin.write(json.dumps(dict(execute=name, arguments=arguments)).encode() + b"\n")
        self.vm.stdin.flush()
        while True:
            row = self.vm.stdout.readline()
            require(row, "QEMU stopped")
            reply = json.loads(row)
            if "event" not in reply:
                require("return" in reply, str(reply))
                return reply["return"]


def packets(path):
    """Require that all IPv4 traffic is TCP between the guest and the gateway address."""
    count = dict(connections=0, tcp_payload_bytes_sent=0, tcp_payload_bytes_received=0)
    for packet in frames(path.read_bytes()):
        if packet[12:14] != b"\x08\x00":
            continue
        ip = packet[14:]
        ends = (ip[12:16], ip[16:20])
        require(ip[9] == 6 and set(ends) == {GUEST_IP, PEER}, "traffic outside the gateway")
        tcp = ip[(ip[0] & 15) * 4 : int.from_bytes(ip[2:4], "big")]
        size = len(tcp) - (tcp[12] >> 4) * 4
        if ends[0] == GUEST_IP:
            require(packet[6:12] == GUEST_MAC and struct.unpack_from("!H", tcp, 2)[0] == 443, "wrong sender")
            count["connections"] += tcp[13] & 18 == 2
            count["tcp_payload_bytes_sent"] += size
        else:
            count["tcp_payload_bytes_received"] += size
    return count


def tour(b, shot, pages):
    """Address, search, links, history, fragment, refusals. Every step checks what the guest reports."""
    plain = b.visit("example.com")
    require(plain["status"] == 200 and plain["title"] == "Example Domain", f"example.com: {plain}")
    yield "address", plain
    home = b.visit("http://www.rust-lang.org/")
    require(home["status"] == 200 and home["url"] == "https://rust-lang.org/" and home["links"], f"redirect: {home}")
    yield "http address and redirect", home
    shot("list")
    there = b.follow(home["links"][0])
    require(there["status"] == 200 and there["requests"][0].split("#")[0] == home["links"][0]["url"].split("#")[0], f"link: {there}")
    yield "link", there
    back = b.key_page("b")
    require(back["url"] == home["url"] and not back["requests"], f"back: {back}")
    ahead = b.key_page("f")
    require(ahead["url"] == there["url"] and not ahead["requests"], f"forward: {ahead}")
    found = b.visit("rook bird nesting colony")
    require(found["status"] == 200 and "search" in found["url"], f"search: {found}")
    yield "search", found
    shot("search")
    article = b.visit("en.wikipedia.org/wiki/Rook_(bird)#Behaviour_and_ecology")
    require("Corvus frugilegus" in article["text"], f"article: {article}")
    yield "article", article
    shot("article")
    for name, address in (("missing name", "https://no-such-name-4f1c.example.com/"),):
        lost = b.visit(address)
        require(lost["status"] == 0 and lost["error"], f"{name}: {lost}")
        yield name, lost
    for address in pages:
        yield address, b.visit(address)
        shot(re.sub(r"[^a-z0-9]+", "-", address.lower())[:40])


def run(a):
    work = a.output.resolve()
    work.mkdir(parents=True)
    for name, data in settings("", a.ca).items():
        (work / name).write_bytes(data)
    elf = a.guest.read_bytes()
    (work / "surf.elf").write_bytes(elf)
    pin = hashlib.sha256(elf).hexdigest()
    tool = Path(__file__).resolve().parents[3] / "PCP_OS_Rust/crates/pcpos-kernel/tools/measure.py"
    measure = subprocess.check_output([sys.executable, str(tool), str(a.kernel)], text=True).strip()
    serial = work / "serial.log"
    results = []
    with (work / "qemu.log").open("wb") as err:
        vm = subprocess.Popen(
            [a.qemu, "-cpu", "max,vendor=GenuineIntel,rdrand=on", "-accel", "tcg", "-m", "512M", "-vga", "none",
             "-device", "VGA,xres=1920,yres=1080", "-display", "none", "-no-reboot", "-serial", "file:serial.log",
             "-monitor", "none", "-qmp", "stdio", "-netdev", netdev(a.gateway, work / "gateway.log"), "-device", NIC,
             "-object", "filter-dump,id=trace,netdev=web,file=guest.pcap", "-kernel", str(a.kernel.resolve()),
             "-initrd", "surf.elf,net.cfg,url.cfg,ca.cfg",
             "-append", f"auto=surf.elf then=off image={measure} net_image={pin}"],
            cwd=work, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err)
        try:
            q = Monitor(vm)
            b = Browser(q.command, lambda: serial.read_text(errors="replace") if serial.exists() else "", lambda: vm.poll() is None)
            shot = lambda name: q.command("screendump", filename=str(work / f"{name}.png"), format="png")
            b.wait(r"^SURFBIRD ready ", 0)
            shot("welcome")
            began = time.monotonic()
            for step, page in tour(b, shot, a.page):
                took = round(time.monotonic() - began, 1)
                results.append(dict(step=step, seconds=took, **page))
                print(f"{took:5}s {step}: {page['status']} {page['title']!r} rows={page['rows']} links={page['link_count']} {page['error']}", flush=True)
                began = time.monotonic()
            mark = len(b.log())
            b.press("esc")
            b.wait(r"surf.elf ended DONE: exit 0", mark, 15)
        finally:
            vm.terminate()
            vm.wait(timeout=10)
    receipt = dict(guest=pin, kernel=measure, network=packets(work / "guest.pcap"), pages=results)
    (work / "result.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt["network"]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("kernel", type=Path)
    p.add_argument("guest", type=Path)
    p.add_argument("gateway", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--page", action="append", default=[], help="another address to open, may be repeated")
    p.add_argument("--ca", type=Path)
    p.add_argument("--qemu", default="qemu-system-x86_64")
    run(p.parse_args())
