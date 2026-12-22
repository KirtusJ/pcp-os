"""Fetch one HTTPS page from a PCP OS guest whose only network is a gateway to one host.

QEMU's user network runs with restrict=on. Its single forward, 10.0.2.100:443, leads to
surfbird-gateway on host loopback. The guest does ARP, TCP, TLS 1.3 and HTTP itself.
"""

import argparse
import hashlib
import json
import re
import secrets
import ssl
import struct
import subprocess
import sys
import time
from contextlib import contextmanager
from pathlib import Path

from packet_trace import GUEST_IP, GUEST_MAC, frames

PEER = bytes([10, 0, 2, 100])
SEEN = {
    "page": "SURFBIRD view article",
    "untrusted": "SURFBIRD error TLS unknown issuer",
}


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def settings(url, ca=None):
    """The three small files the guest reads. ca is a PEM root that replaces the public ones."""
    require(len(url) < 256 and url.isascii(), "page address too long or not ASCII")
    der = ssl.PEM_cert_to_DER_cert(ca.read_text()) if ca else b""
    require(len(der) <= 4094, "root certificate too large")
    return {
        "net.cfg": (443).to_bytes(2, "big") + secrets.token_bytes(10),
        "url.cfg": url.encode("ascii").ljust(256, b"\0"),
        "ca.cfg": (len(der).to_bytes(2, "big") + der).ljust(4096, b"\0"),
    }


@contextmanager
def gateway(exe, host, log):
    with log.open("wb") as err:
        p = subprocess.Popen([exe, host], stdout=subprocess.PIPE, stderr=err)
        try:
            row = re.fullmatch(rb"GATEWAY ([0-9]+)\r?\n", p.stdout.readline())
            require(row, "gateway did not start")
            yield int(row[1])
        finally:
            p.terminate()
            p.wait(timeout=8)


def netdev(port):
    return f"user,id=web,ipv6=off,restrict=on,guestfwd=tcp:10.0.2.100:443-tcp:127.0.0.1:{port}"


def packets(path):
    """Require that all IPv4 traffic is TCP between the guest and the gateway address."""
    sent = received = syn = 0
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
            syn += bool(tcp[13] & 2)
            sent += size
        else:
            received += size
    require(syn and sent > 100 and received > 100, "no TLS exchange")
    return dict(tcp_payload_bytes_sent=sent, tcp_payload_bytes_received=received)


def run(a):
    work = a.output.resolve()
    work.mkdir(parents=True)
    host = a.url.split("/")[0]
    ca = a.ca
    if a.arm == "untrusted":
        # A fresh root that signed nothing. The guest must refuse the real server under it.
        ca = work / "unrelated.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj",
                        "/CN=unrelated test root", "-keyout", "/dev/null", "-out", str(ca)],
                       check=True, stderr=subprocess.DEVNULL)
    for name, data in settings(a.url, ca).items():
        (work / name).write_bytes(data)
    elf = a.guest.read_bytes()
    (work / "surf.elf").write_bytes(elf)
    pin = hashlib.sha256(elf).hexdigest()
    tool = Path(__file__).resolve().parents[3] / "PCP_OS_Rust/crates/pcpos-kernel/tools/measure.py"
    measure = subprocess.check_output([sys.executable, str(tool), str(a.kernel)], text=True).strip()
    with gateway(a.gateway, host, work / "gateway.log") as port, (work / "qemu.log").open("wb") as err:
        vm = subprocess.Popen(
            [a.qemu, "-cpu", "max,vendor=GenuineIntel,rdrand=on", "-accel", "tcg", "-m", "256M",
             "-display", "none", "-no-reboot", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
             "-serial", "file:serial.log", "-monitor", "stdio", "-netdev", netdev(port),
             "-device", "virtio-net-pci,netdev=web,disable-modern=on,vectors=0,mac=02:00:00:00:00:01",
             "-object", "filter-dump,id=trace,netdev=web,file=guest.pcap",
             "-kernel", str(a.kernel.resolve()), "-initrd", "surf.elf,net.cfg,url.cfg,ca.cfg",
             "-append", f"auto=surf.elf then=off image={measure} net_image={pin}"],
            cwd=work, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=err)
        try:
            end = r"SURFBIRD (view article|error [^\n]*)\n"
            stop = time.monotonic() + 150
            serial = ""
            while time.monotonic() < stop and vm.poll() is None and not re.search(end, serial):
                time.sleep(0.1)
                path = work / "serial.log"
                serial = path.read_text(errors="replace") if path.exists() else ""
            if a.arm == "page" and "view article" in serial:
                vm.stdin.write(b"screendump page.ppm\nsendkey esc 50\n")
                vm.stdin.flush()
            vm.wait(timeout=20)
        finally:
            if vm.poll() is None:
                vm.kill()
                vm.wait()
    serial = (work / "serial.log").read_text(errors="replace")
    lines = [s for s in serial.splitlines() if s.startswith("SURFBIRD ")]
    require(SEEN[a.arm] in lines, f"unexpected guest result: {lines or serial[-800:]}")
    if a.arm != "page":
        require(not any("SURFBIRD HTTPS " in s for s in lines), "a response reached an unverified connection")
    receipt = dict(arm=a.arm, url=a.url, guest=pin, kernel=measure, observed=lines, **packets(work / "guest.pcap"))
    (work / "result.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(json.dumps(receipt, indent=2))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("kernel", type=Path)
    p.add_argument("guest", type=Path)
    p.add_argument("gateway", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--url", default="en.wikipedia.org/wiki/Rook_(bird)")
    p.add_argument("--ca", type=Path, help="PEM root of a proxy that signs its own certificates")
    p.add_argument("--arm", choices=SEEN, default="page")
    p.add_argument("--qemu", default="qemu-system-x86_64")
    run(p.parse_args())
