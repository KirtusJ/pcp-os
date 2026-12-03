"""Recover complete guest-generated serial files with independent length and digest checks."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import re

VECTOR=re.compile(rb"^SVGPROOF (SVG|PNG|PDF) BEGIN bytes=(\d+) sha256=([0-9a-f]{64})\n([A-Za-z0-9+/=\n]+?)\nSVGPROOF \1 END$",re.M)
PAINT=re.compile(rb"^PAINT FILE (\d+) (PNG|DOCUMENT) (\d+)\n([A-Za-z0-9+/=\n]+?)\nPAINT ENDFILE \1 \2$",re.M)

def persist(folder,name,data):
    target=folder/name
    if target.is_file():
        if target.read_bytes()!=data:raise ValueError("Existing export has different bytes: "+name)
    else:
        temporary=target.with_suffix(target.suffix+".part")
        temporary.write_bytes(data);temporary.replace(target)

def collect(serial,folder):
    if not serial.is_file():return []
    text=serial.read_bytes().replace(b"\r",b"")
    folder.mkdir(parents=True,exist_ok=True)
    records=[];counts={}
    for match in VECTOR.finditer(text):
        kind=match[1].decode();payload=base64.b64decode(b"".join(match[4].splitlines()),validate=True)
        actual=hashlib.sha256(payload).hexdigest()
        if len(payload)!=int(match[2]) or actual!=match[3].decode():raise ValueError("Corrupt vector frame")
        counts[kind]=counts.get(kind,0)+1
        base={"SVG":"editable","PNG":"render","PDF":"press"}[kind]
        name=f"{base}-{counts[kind]:02}.{kind.lower()}"
        persist(folder,name,payload);records.append({"file":name,"bytes":len(payload),"sha256":actual,"guest_sha256_checked":True})
    for match in PAINT.finditer(text):
        n=int(match[1]);kind=match[2].decode()
        payload=base64.b64decode(b"".join(match[4].splitlines()),validate=True)
        if len(payload)!=int(match[3]):raise ValueError("Corrupt paint frame length")
        key="PAINT-"+kind;counts[key]=counts.get(key,0)+1
        name=f"painting-{counts[key]:02}."+("png" if kind=="PNG" else "dat")
        persist(folder,name,payload);records.append({"file":name,"bytes":len(payload),"sha256":hashlib.sha256(payload).hexdigest(),"guest_length_checked":True,"guest_save_number":n})
    if records:(folder/"files.json").write_text(json.dumps(records,indent=2),encoding="utf8")
    return records

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("session",type=Path);a=p.parse_args()
    print(json.dumps(collect(a.session/"serial.txt",a.session/"exports"),indent=2))
