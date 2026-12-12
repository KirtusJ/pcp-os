"""Check the Rust PPM stream against archived lossless guest crops.

No NumPy needed. The optional originals argument points to the directory
holding finish0/frames and finish1/frames in the historical capture.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile

ROOT=Path(__file__).resolve().parents[1]
WIDTH=3840
HEIGHT=2160
TOP=416
END=1848


def require(ok,msg):
    if not ok:
        raise RuntimeError(msg)


def archived(folder,i):
    from PIL import Image
    canvas=Image.new("RGB",(WIDTH,END-TOP))
    for j in range(4):
        tile=folder/("finish"+str(i%2))/"frames"/f"{4*i+j:03}.png"
        with Image.open(tile) as part:
            require(part.mode=="RGB" and part.size==(1920,1080),tile)
            canvas.paste(part,(1920*(j%2),1080*(j//2)-TOP))
    return canvas.tobytes()


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("exporter",type=Path)
    ap.add_argument("--originals",type=Path)
    ap.add_argument("--write-reference",type=Path)
    a=ap.parse_args()
    path=ROOT/"evidence"/"pixels.csv"
    require(not a.write_reference or a.originals,"reference creation requires original capture")
    records=["frame,original_field_sha256,full_rgb_sha256"]
    with tempfile.TemporaryFile() as log, subprocess.Popen(
            [str(a.exporter.resolve()),"all","-"],stdout=subprocess.PIPE,stderr=log) as p:
        try:
            for i in range(193):
                require([p.stdout.readline() for _ in range(3)]==
                        [b"P6\n",b"3840 2160\n",b"255\n"],f"header {i}")
                raw=p.stdout.read(WIDTH*HEIGHT*3)
                require(len(raw)==WIDTH*HEIGHT*3,f"short frame {i}")
                body=raw[TOP*WIDTH*3:END*WIDTH*3]
                if a.originals:
                    ref=archived(a.originals,i)
                    require(body==ref,f"reference field differs at {i}")
                records.append(f"{i},{hashlib.sha256(body).hexdigest()},{hashlib.sha256(raw).hexdigest()}")
                if i%48==0:
                    print("frame",i,flush=True)
            require(not p.stdout.read(1) and p.wait()==0,"export status")
        finally:
            if p.poll() is None:
                p.kill()
        log.seek(0)
        require(log.read().decode().splitlines()==(ROOT/"evidence"/"expected.csv").read_text().splitlines()[1:],
                "field metrics")
    if a.write_reference:
        with a.write_reference.open("x",encoding="ascii",newline="\n") as out:
            out.write("\n".join(records)+"\n")
    else:
        require(records==path.read_text().splitlines(),"pixel regression")
    print("PASS 193 frames, 579 field metrics, 193 field and full-frame RGB digests")


if __name__=="__main__":
    main()
