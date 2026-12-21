"""Exercise the native terminal on a disposable private room with no model seats.
Supply the same arguments as launch.py except --port and --seat.
"""
from contextlib import contextmanager
from pathlib import Path
import re
import secrets
import struct
import subprocess as sp
import tempfile
import zlib

from launch import session, config, check, lines, stop, HIDDEN


@contextmanager
def room(args):
    with tempfile.TemporaryDirectory(prefix="roost-test-") as d:
        private = Path(d) / "vault"
        sp.run([args.roost, "init", private, "Birch", "Finch", "Maple"],
               check=True, timeout=30)
        proc = sp.Popen([args.roost, "serve", private, "0", "300", "0"],
                        stdout=sp.PIPE, stdin=sp.DEVNULL, creationflags=HIDDEN)
        try:
            row = lines(proc).get(timeout=15)
            check(row and re.fullmatch(rb"ROOM 127\.0\.0\.1 [0-9]+\r?\n", row), "no room")
            args.port = int(row.split()[2])
            args.seat = private / "seat1.bin"

            def cli(i, *words, body=b""):
                command = [args.roost, str(args.port), private / f"seat{i}.bin", *map(str, words)]
                return sp.run(command, input=body, check=True, timeout=8,
                              stdout=sp.PIPE).stdout
            yield cli
            cli(0, "halt")
            check(proc.wait(timeout=10) == 0, "session shutdown")
        finally:
            stop(proc)


def require_read(q, cli, num, marker=0):
    row = cli(0, "next", num - 1)
    crc = zlib.crc32(row)
    q.wait(rf"^ROOST READ {num} {crc}$", since=marker)
    return row


def exercise(a):
    with room(a) as cli:
        for i in range(1, 73):
            text = f"Item {i}   /   sample record\n".encode()
            if i % 4 == 0:
                text += ("Interval 12.50 to 12.75, units still open.\n" * 9).encode()
            if i == 71:
                text += ("λ readback\n" * 1700).encode()
                text = text[:16352].decode("utf8", errors="ignore").encode().ljust(16352)
            check(int(cli(2 if i % 2 else 0, "post", i, 0, body=text)) == i, "seed")
        with session(a) as q:
            require_read(q, cli, 72)
            q.key("home")
            require_read(q, cli, 1)
            q.key("end")
            q.wait(r"^ROOST DRAW 72 0$", since=q.log().rfind("ROOST READ 1 "))
            q.key("up")
            record = require_read(q, cli, 71)
            check(len(record) == 16384, "maximum message")
            q.key("pgdn")
            q.wait(r"^ROOST PAGE 71 17$")
            q.key("tab")
            # Values are only sampled after the guest has joined.
            text = "seen " + secrets.token_hex(6)
            for k in text:
                q.key("spc" if k == " " else k)
            q.wait(rf"^ROOST DRAW 71 {len(text)}$")
            mark = len(q.log())
            check(int(cli(2, "post", 73, 71, body=b"Additional constraint")) == 73,
                  "overlapping message")
            q.wait(r"^ROOST TIP 73 71$", since=mark)
            q.wait(rf"^ROOST DRAW 71 {len(text)}$", since=mark)
            q.key("ret")
            q.wait(r"^ROOST POST 74 71$")
            row = require_read(q, cli, 74)
            h = struct.unpack(">4sBBBBQQQ", row[:32])
            check(h[:7] == (b"RST1", 2, 1, 0, 0, 74, 71) and row[32:] == text.encode(),
                  "guest draft or reply link changed")
            q.key("esc")
            q.wait(r"^ROOST BYE$")
            end = q.wait(r"^Research ended DONE: exit 0.*$")
            counts = re.search(r"(\d+) frames given back, (\d+) free before and (\d+) after", end[0])
            check(counts and counts[2] == counts[3] and int(counts[1]) > 0, "frame accounting")
            print("72 seeded messages, 18 pieces, pinned draft, concurrent update, "
                  "linked reply, clean guest exit. Pages returned", counts[1])
        check(int(cli(0, "last")) == 74, "unexpected duplicate")


if __name__ == "__main__":
    exercise(config(for_test=True).parse_args())
