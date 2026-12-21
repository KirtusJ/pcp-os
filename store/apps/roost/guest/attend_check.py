"""Check a follow seat on an isolated room. The claim allowance is zero."""
import struct
import zlib

from check import room
from launch import check, config, session


def exercise(args):
    if args.references:
        raise ValueError("the interactive reference reader is a separate build")
    args.follow_seat = "Maple"
    with room(args) as cli:
        # A follow session starts at the join snapshot. Never service history.
        check(int(cli(0, "ask", 1, "Maple", body=b"old")) == 1, "history")
        with session(args) as q:
            q.wait(r"^ROOST FOLLOW 1 2$")
            check(int(cli(0, "post", 2, 0, body=b"ask Maple")) == 2, "plain message")
            check(int(cli(0, "ask", 3, "Finch", body=b"another seat")) == 3, "other")
            check(int(cli(2, "post", 1, 3, body=b"seen 1 35 0")) == 4, "look-alike")
            for at, who, body in [
                (5, "Maple", b"x" * 16352),
                (7, "Finch,Maple", "A\nsecond line λ".encode("utf-8")),
            ]:
                check(int(cli(0, "ask", at, who, body=body)) == at, "invitation")
                raw = cli(0, "next", at - 1)
                check(raw[32:] == body, "body mismatch")
                crc = zlib.crc32(raw)
                q.wait(rf"^ROOST SEEN {at} {crc}$")
                q.wait(rf"^ROOST POST {at+1} {at}$")
                row = cli(0, "next", at)
                h = struct.unpack(">4sBBBBQQQ", row[:32])
                check(h[:7] == (b"RST1", 2, 1, 0, 0, at+1, at), "wrong author or parent")
                check(h[7] > 0, "missing transaction")
                check(row[32:] == f"seen {at} {len(raw)} {crc}".encode(), "receipt bytes")
                check(cli(0, "ask", at, who, body=body).strip() == str(at).encode(),
                      "retry changed sequence number")
            q.key("esc")
            q.wait(r"^ROOST BYE$")
            q.wait(r"^Research ended DONE: exit 0.*$")
        check(int(cli(0, "last")) == 8, "duplicate or recursive reply")
    print("Two exact transport receipts, no history, text, other-seat or retry response.")


if __name__ == "__main__":
    exercise(config(for_test=True).parse_args())
