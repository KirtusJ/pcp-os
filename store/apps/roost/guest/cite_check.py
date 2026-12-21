"""Headless PCP OS exercise on an isolated room. No network model requests."""
import re
import struct

from check import room, require_read
from launch import config, session, check


def exercise(args):
    if not args.references:
        raise ValueError("supply local checkouts with --references EMPEROR SPLENDIDA")
    with room(args) as cli:
        for i in range(1, 42):
            n = cli(2, "post", i, 0, body=b"Short note\n")
            check(int(n) == i, "queue mismatch")
        # 960-byte RLT1 pieces, first 32 bytes occupied by the record.
        # The first byte of a four-byte scalar ends the first piece.
        data = b"Title\n" + b"x"*921 + "🌑".encode() + b"\n\n"
        data += ("Text π\n" * 2048).encode()
        data = data[:16352].decode(errors="ignore").encode().ljust(16352, b"y")
        check(data[927] == 0xf0 and len(data) == 16352, "fragment boundary")
        check(int(cli(2, "post", 42, 0, body=data)) == 42, "record number")

        with session(args) as q:
            check(require_read(q, cli, 42)[32:] == data, "ingress")
            q.wait(r"^ROOST DRAW 42 0$")
            for c in "fix this":
                q.key("spc" if c == " " else c)
            q.wait(r"^ROOST DRAW 42 8$")

            def line(key, pos, used, number=42, message=data):
                # LF-delimited line endpoints, independent of visual wrapping.
                pieces = message.split(b"\n")
                if not pieces[-1]:
                    pieces.pop()
                start = sum(len(row)+1 for row in pieces[:pos-1])
                end = start + len(pieces[pos-1])
                scalar = len(message[:start].decode())
                mark = len(q.log())
                q.key(key)
                got = q.wait(rf"^ROOST LINE {number} {pos} {len(pieces)} {start} {end} {scalar} (\d+) (\d+)$", since=mark)
                check(int(got[1]) < int(got[2]), "invalid row range")
                q.wait(rf"^ROOST DRAW {number} {used}$", since=mark)
                return start, end

            line("f7", 1, 8)
            line("f7", 2, 8)
            start, end = line("f7", 3, 8)
            check(start == end, "interior empty line")
            start, end = line("f6", 2, 8)
            check((start, end) == (6, 931), "UTF-8 line")
            later = b"Different view\n"
            check(int(cli(2, "post", 43, 0, body=later)) == 43, "incoming")
            q.wait(r"^ROOST TIP 43 42$")
            draft = f"fix this [#42:L2 bytes {start}..{end}] ".encode()
            q.key("f8")
            q.wait(rf"^ROOST CITE 42 {len(draft)}$")
            check(int(cli(2, "post", 44, 0, body=b"One more")) == 44, "second arrival")
            q.wait(r"^ROOST TIP 44 42$")
            q.key("down")
            require_read(q, cli, 43)
            # A trailing LF does not add a second line. Another parent
            # cannot replace a populated reference by pressing F8 here.
            line("f6", 1, len(draft), 43, later)
            mark = len(q.log())
            q.key("f8")
            q.wait(rf"^ROOST DRAW 43 {len(draft)}$", since=mark)
            q.key("ret")
            q.wait(r"^ROOST POST 45 42$")
            reply = require_read(q, cli, 45)
            h = struct.unpack(">4sBBBBQQQ", reply[:32])
            check(h[:7] == (b"RST1", 2, 1, 0, 0, 45, 42) and reply[32:] == draft, "wrong parent or text")
            q.key("esc")
            q.wait(r"^ROOST BYE$")
            end = q.wait(r"^Research ended DONE: exit 0.*$")
            counts = re.search(r"(\d+) frames given back, (\d+) free before and (\d+) after", end[0])
            check(counts and counts[2] == counts[3] and int(counts[1]) > 0, "frame accounting")
            check("ROOST REFUSED" not in q.log(), "index disagreement")
            print("18 data pieces, 4-byte scalar split, interior blank, two appends, conflict, "
                  "one exact linked reply. Pages returned", counts[1])
        check(int(cli(0, "last")) == 45, "unexpected message")


if __name__ == "__main__":
    exercise(config(for_test=True).parse_args())
