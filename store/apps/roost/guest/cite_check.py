"""Headless PCP OS exercise on an isolated room. No network model requests."""
import hashlib
import re
import struct

from check import room, require_read
from launch import config, session, check


def check_text(image):
    """Inspect the exact local ELF handed to the guest, without running it here."""
    check(image[:6] == b"\x7fELF\x02\x01", "ELF64")
    start, = struct.unpack_from("<Q", image, 32)
    stride, count = struct.unpack_from("<HH", image, 54)
    check(56 <= stride and 0 < count and start + stride * count <= len(image),
          "program headers")
    flags = []
    matches = []
    for offset in range(len(image) - 69 + 1):
        digest = hashlib.sha256(image[offset:offset+69]).hexdigest()
        if digest == "1766a8fe1a0c57098b10da12d9386ef47c699b9f036392c54856da5407181b6a":
            matches.append(offset)
    check(len(matches) == 1, "P32F count")
    for i in range(count):
        tag, mode, pos, _, _, size, _, _ = struct.unpack_from("<II6Q", image, start + stride*i)
        if tag == 1 and pos <= matches[0] and matches[0]+69 <= pos+size:
            check(pos+size <= len(image), "ELF segment length")
            flags.append(mode)
    check(flags == [5], "P32F must be in one readable executable load segment")
    print("One 69-byte P32F System V leaf in the ELF text")
    return matches[0]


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
            elf = (q.t / "console.elf").read_bytes()
            at = check_text(elf)
            # A changed copy is data only. It never reaches the VM.
            changed = bytearray(elf)
            changed[at + 20] ^= 1
            try:
                check_text(changed)
            except ValueError as reason:
                check(str(reason) == "P32F count", "unexpected refusal")
            else:
                raise ValueError("changed copy passed")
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
