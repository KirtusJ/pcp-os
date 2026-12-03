"""Assemble a read-only UEFI removable disk with the unmodified PCP kernel and selected guest."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct

def digest(buf):
    return hashlib.sha256(buf).hexdigest()

KERNEL_SHA="c362b3b54846f865c28b3e75a8d6875281b8f62f4e9930aa36a74f1818fb9c7a"
LOADER_SHA="0165d1b6818d2429d73f08ca57751d131fd3a4c5611187abfb60067d7f05d442"
MEASURE="52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550"

def entry(name,attr,cluster,size=0):
    if name in (".",".."):
        short=name.ljust(11)
    else:
        stem,_,ext=name.partition(".")
        if len(stem)>8 or len(ext)>3: raise ValueError(name)
        short=stem.ljust(8)+ext.ljust(3)
    e=bytearray(32);e[:11]=short.encode("ascii");e[11]=attr
    for pos in (16,18,24):struct.pack_into("<H",e,pos,0x5d83)
    struct.pack_into("<HI",e,26,cluster,size)
    return e

def fat_disk(payload):
    sector=512; start=2048; clusters=16000; spc=2; csize=sector*spc
    fatsz=((clusters+2)*2+sector-1)//sector; root_sectors=32
    first=1+2*fatsz+root_sectors
    size=first+clusters*spc
    data=bytearray((start+size)*sector)
    data[446:462]=struct.pack("<B3sB3sII",0x80,b"\xfe\xff\xff",0xef,b"\xfe\xff\xff",start,size)
    data[510:512]=b"\x55\xaa"
    off=start*sector; b=bytearray(512); b[:3]=b"\xeb\x3c\x90"; b[3:11]=b"MSDOS5.0"
    struct.pack_into("<HBHBHHBHHHII",b,11,sector,spc,1,2,512,size,0xf8,fatsz,63,255,start,0)
    b[36]=0x80;b[38]=0x29;struct.pack_into("<I",b,39,0x50435053)
    b[43:54]=b"PCP STUDIO ";b[54:62]=b"FAT16   ";b[510:512]=b"\x55\xaa";data[off:off+512]=b
    fat=bytearray(fatsz*sector);struct.pack_into("<HH",fat,0,0xfff8,0xffff)
    cursor=2
    def alloc(buf,count=None):
        nonlocal cursor
        count=count or max(1,(len(buf)+csize-1)//csize)
        head=cursor;cursor+=count
        if cursor-2>clusters:raise ValueError("Payload exceeds the boot medium")
        for i in range(head,cursor):struct.pack_into("<H",fat,2*i,i+1 if i+1<cursor else 0xffff)
        pos=off+first*sector+(head-2)*csize
        data[pos:pos+len(buf)]=buf
        return head
    directories={"":0,"EFI":alloc(b""),"EFI/BOOT":alloc(b""),"PCPOS":alloc(b"")}
    entries={name:[] for name in directories}
    for name,cl in directories.items():
        if not name:continue
        parent,_,tail=name.rpartition("/")
        entries[name].extend([entry(".",16,cl),entry("..",16,directories[parent])])
        entries[parent].append(entry(tail,16,cl))
    for path,buf in sorted(payload.items()):
        parent,_,tail=path.rpartition("/")
        entries[parent].append(entry(tail,32,alloc(buf),len(buf)))
    for path,cl in directories.items():
        buf=b"".join(entries[path])
        if len(buf)>csize:raise ValueError("Too many directory entries")
        pos=off+(1+2*fatsz)*sector if not cl else off+first*sector+(cl-2)*csize
        data[pos:pos+len(buf)]=buf
    for copy in range(2):
        pos=off+(1+copy*fatsz)*sector;data[pos:pos+len(fat)]=fat
    return data

def main():
    o=argparse.ArgumentParser(description=__doc__);o.add_argument("output",type=Path)
    o.add_argument("--kernel",type=Path,required=True);o.add_argument("--loader",type=Path,required=True)
    o.add_argument("--app",type=Path,required=True);o.add_argument("--name",required=True)
    o.add_argument("--extra-app",action="append",default=[],metavar="MENU_NAME=PATH")
    o.add_argument("--input",action="append",default=[],metavar="GUEST_NAME=PATH")
    a=o.parse_args();kernel=a.kernel.read_bytes();loader=a.loader.read_bytes()
    if digest(kernel)!=KERNEL_SHA or digest(loader)!=LOADER_SHA:raise ValueError("Kernel or EFI loader differs from released UEFI image")
    payload={"EFI/BOOT/BOOTX64.EFI":loader,"PCPOS/KERNEL.ELF":kernel,"PCPOS/APP.ELF":a.app.read_bytes()}
    config=[f"multiboot /PCPOS/KERNEL.ELF image={MEASURE} desktop=1920x1080",f"module /PCPOS/APP.ELF {a.name}"]
    inputs={}
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,30}",a.name):raise ValueError("Invalid app name")
    apps={a.name:"PCPOS/APP.ELF"}
    for k,spec in enumerate(a.extra_app,1):
        name,separator,filename=spec.partition("=")
        if not separator or not re.fullmatch(r"[A-Za-z0-9_-]{1,30}",name) or name in apps:raise ValueError(spec)
        apps[name]=f"PCPOS/APP{k}.ELF"
        payload[apps[name]]=Path(filename).read_bytes()
        config.append(f"module /{apps[name]} {name}")
    for k,item in enumerate(a.input):
        name,sep,f=item.partition("=")
        if not sep or not re.fullmatch(r"[A-Za-z0-9_.-]{1,32}",name) or name in inputs:raise ValueError(item)
        filename=f"PCPOS/IN{k}.DAT";raw=Path(f).read_bytes()
        payload[filename]=raw;inputs[name]={"path":filename,"bytes":len(raw),"sha256":digest(raw)}
        config.append(f"module /{filename} {name}")
    payload["EFI/BOOT/GRUB.CFG"]=("\n".join(config+["boot",""])).encode("ascii")
    disk=fat_disk(payload);a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_bytes(disk)
    info={"disk":a.output.name,"sha256":digest(disk),"bytes":len(disk),"kernel_measurement":MEASURE,"name":a.name,
          "payloads":{k:digest(v) for k,v in payload.items()},"inputs":inputs,"apps":apps,"grub_config":config+["boot"]}
    a.output.with_suffix(".json").write_text(json.dumps(info,indent=2),encoding="utf8")
    print(a.output,digest(disk),flush=True)
if __name__=="__main__":main()
