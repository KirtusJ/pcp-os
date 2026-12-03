"""Boot one physically separate PCP OS authoring profile and drive its existing guest keyboard."""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import queue
import shutil
import struct
import subprocess
import tempfile
import threading
import time
import zlib

HERE=Path(__file__).resolve().parent

def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def digest(data):return hashlib.sha256(data).hexdigest()

def ppm_to_png(ppm,png):
    with ppm.open("rb") as image:
        if image.readline().strip()!=b"P6":raise ValueError("Expected RGB PPM screen")
        width,height=map(int,image.readline().split())
        if image.readline().strip()!=b"255":raise ValueError("Expected eight-bit framebuffer")
        rgb=image.read()
    if len(rgb)!=width*height*3:raise ValueError("Incomplete QMP framebuffer")
    def chunk(tag,value):
        return struct.pack(">I",len(value))+tag+value+struct.pack(">I",zlib.crc32(tag+value)&0xffffffff)
    scan=b"".join(b"\0"+rgb[row*width*3:(row+1)*width*3] for row in range(height))
    png.write_bytes(b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",width,height,8,2,0,0,0))+
                    chunk(b"IDAT",zlib.compress(scan,4))+chunk(b"IEND",b""))
    return {"width":width,"height":height,"rgb_sha256":digest(rgb),"png_sha256":digest(png.read_bytes())}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("disk",type=Path)
    p.add_argument("--plan",type=Path);p.add_argument("--out",type=Path)
    p.add_argument("--qemu",type=Path)
    p.add_argument("--code",type=Path);p.add_argument("--vars-template",type=Path);p.add_argument("--interactive",action="store_true")
    p.add_argument("--open-programs",action="store_true",help="Open the PCP Programs menu before handing off the native display")
    a=p.parse_args(); disk=a.disk.resolve(strict=True);manifest=json.loads(disk.with_suffix(".json").read_text(encoding="utf8"))
    if digest(disk.read_bytes())!=manifest["sha256"]:raise ValueError("Packaged disk digest mismatch")
    located=str(a.qemu) if a.qemu and a.qemu.is_file() else shutil.which(str(a.qemu or "qemu-system-x86_64"))
    if not located:p.error("QEMU was not found. Supply --qemu with the path to qemu-system-x86_64.")
    qemu=Path(located).resolve(strict=True);share=qemu.parent/"share"
    code=(a.code or share/"edk2-x86_64-code.fd").resolve(strict=True)
    vt=(a.vars_template or share/"edk2-i386-vars.fd").resolve(strict=True)
    out=a.out or Path(tempfile.mkdtemp(prefix="pcpos-native-"))
    out=out.resolve();out.mkdir(parents=True,exist_ok=True)
    serial=out/"serial.txt"
    if serial.exists():raise ValueError("Select an empty output directory so earlier evidence is preserved")
    vars_file=out/"private-vars.fd";shutil.copyfile(vt,vars_file)
    title="PCP Native Studio" if len(manifest.get("apps",{}))>1 else "PCP Native Studio - "+manifest["name"]
    args=[str(qemu),"-name",title,"-machine","q35","-accel","tcg","-cpu","max","-m","1024",
          "-drive","if=pflash,unit=0,format=raw,readonly=on,file="+code.as_posix(),
          "-drive","if=pflash,unit=1,format=raw,file="+vars_file.as_posix(),
          "-device","qemu-xhci","-drive","if=none,id=studio,readonly=on,format=raw,file="+disk.as_posix(),
          "-device","usb-storage,drive=studio,removable=on,bootindex=1","-nic","none","-no-reboot","-vga","none",
          "-device","VGA,xres=1920,yres=1080,vgamem_mb=32","-serial","file:"+serial.as_posix(),
          "-display","sdl" if a.interactive else "none","-qmp","stdio"]
    if share.is_dir():args[1:1]=["-L",str(share)]
    plan=[] if a.interactive else json.loads(a.plan.read_text(encoding="utf8")) if a.plan else []
    report={"start":now(),"profile":manifest,"firmware_sha256":digest(code.read_bytes()),"vars_template_sha256":digest(vt.read_bytes()),
            "arguments":args,"events":[],"captures":{},"result":"running"}
    with (out/"qemu-stderr.txt").open("wb") as err:
        proc=subprocess.Popen(args,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=err,
                              creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0))
        report["new_pid"]=proc.pid
        responses=queue.Queue()
        def read_qmp():
            for line in proc.stdout:
                try:responses.put(json.loads(line))
                except ValueError:pass
            responses.put({"disconnected":True})
        threading.Thread(target=read_qmp,daemon=True).start()
        def cmd(name,arguments=None):
            seq=str(time.monotonic_ns())
            msg={"execute":name,"arguments":arguments or {},"id":seq}
            proc.stdin.write((json.dumps(msg)+"\n").encode());proc.stdin.flush()
            while True:
                r=responses.get(timeout=30)
                if "disconnected" in r:raise RuntimeError("QMP disconnected")
                if r.get("id")==seq:
                    if "error" in r:raise RuntimeError(r["error"])
                    return r["return"]
        cursor=0
        def wait_for(phrase,timeout=120):
            nonlocal cursor
            wanted=phrase.encode();deadline=time.monotonic()+timeout
            while time.monotonic()<deadline:
                if proc.poll() is not None:raise RuntimeError(f"QEMU exited: {proc.returncode}")
                if serial.is_file():
                    with serial.open("rb") as stream:
                        stream.seek(cursor);data=stream.read()
                    found=data.find(wanted)
                    if found>=0:
                        cursor+=found+len(wanted);return
                time.sleep(.16)
            raise TimeoutError(phrase)
        try:
            greeting=responses.get(timeout=15);report["greeting"]=greeting
            cmd("qmp_capabilities")
            report["block_devices"]=cmd("query-block")
            wait_for("desktop: 1920x1080",100)
            before=serial.read_bytes()
            if (manifest["kernel_measurement"]+" (measured; equal").encode() not in before or b"long mode true" not in before or b"  FAIL " in before:
                raise RuntimeError("Guest measurement, CPU mode or checks failed")
            report["boot"]={"measured":True,"long_mode":True,"passed_lines":before.count(b"  pass "),"framebuffer":[1920,1080]}
            print("Booted verified 1920x1080 guest",proc.pid,flush=True)
            if a.interactive:
                from collect import collect
                time.sleep(.35)
                if a.open_programs:
                    cmd("send-key",{"keys":[{"type":"qcode","data":"ret"}],"hold-time":75})
                    time.sleep(.6)
                temp=out/"handoff.ppm";cmd("screendump",{"filename":temp.as_posix()})
                handoff_capture=ppm_to_png(temp,out/"handoff.png");temp.unlink()
                handoff={"at":now(),"qemu_pid":proc.pid,"collector_pid":os.getpid(),"disk":str(disk),
                         "profile_sha256":manifest['sha256'],"guest_names":list(manifest.get('apps',{manifest['name']:None})),
                         "surface":"Programs" if a.open_programs else "desktop","machine":cmd("query-status"),
                         "measured_kernel":manifest['kernel_measurement'],"capture":handoff_capture,
                         "screen":str(out/"handoff.png"),"serial":str(serial),"exports":str(out/"exports")}
                (out/"exports").mkdir(exist_ok=True)
                (out/"handoff.json").write_text(json.dumps(handoff,indent=2),encoding="utf8")
                last_size=-1
                while proc.poll() is None:
                    current=serial.stat().st_size
                    if current!=last_size:
                        collect(serial,out/"exports")
                        last_size=current
                    time.sleep(.5)
                collect(serial,out/"exports")
            else:
                for step in plan:
                    if "wait" in step:wait_for(step["wait"],step.get("timeout",120))
                    elif "key" in step:
                        cmd("send-key",{"keys":[{"type":"qcode","data":step["key"]}],"hold-time":75})
                        time.sleep(.25)
                    elif "capture" in step:
                        stem=step["capture"]
                        if not stem.isidentifier():raise ValueError(stem)
                        temp=out/(stem+".ppm");png=out/(stem+".png")
                        cmd("screendump",{"filename":temp.as_posix()})
                        report["captures"][stem]=ppm_to_png(temp,png);temp.unlink()
                    elif "settle" in step:time.sleep(float(step["settle"]))
                    else:raise ValueError(step)
                    report["events"].append({"at":now(),**step})
                report["final_machine_state"]=cmd("query-status")
            report["result"]="pass"
        except Exception as exc:
            report["result"]="failed";report["error"]=repr(exc)
            if proc.poll() is None:
                try:
                    temp=out/"failure.ppm";cmd("screendump",{"filename":temp.as_posix()})
                    ppm_to_png(temp,out/"failure.png");temp.unlink()
                except Exception:pass
            raise
        finally:
            if proc.poll() is None:
                try:cmd("quit")
                except Exception:pass
                try:proc.wait(timeout=6)
                except subprocess.TimeoutExpired:proc.terminate();proc.wait()
            report["end"]=now()
            if serial.is_file():report["serial_sha256"]=digest(serial.read_bytes())
            (out/"run.json").write_text(json.dumps(report,indent=2),encoding="utf8")
            print(report["result"],out,flush=True)
if __name__=="__main__":main()
