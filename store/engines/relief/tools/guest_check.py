"""Optional external test harness for a disposable, network-free UEFI VM."""
from pathlib import Path
from hashlib import sha256
import argparse
import json
import socket
import struct
import subprocess
import tempfile
import time
import uuid
import zipfile
from pyfatfs.PyFatFS import PyFatFS
from PIL import Image

ENGINE = Path(__file__).resolve().parents[1]
ISO = "2e76936c78dccb2c269c898651f839b18dd9319b33a3d02b21f501325a741ab3"
KERNEL = "52f8ab52fbb216fc765c845988a827635b3a1e351de36345b2e39ef0df485550"


def require(ok, msg):
    if not ok:
        raise RuntimeError(msg)


def stage(folder, archive, elf):
    with zipfile.ZipFile(archive) as z:
        iso = z.read("pcp-os-x86_64-uefi-model-free.iso")
    require(sha256(iso).hexdigest() == ISO, "daily-driver ISO changed")
    table, count, stride = struct.unpack_from("<QII", iso, 584)
    efi = uuid.UUID("c12a7328-f81f-11d2-ba4b-00a0c93ec93b").bytes_le
    (slot,) = [i for i in range(table*512, table*512+count*stride, stride) if iso[i:i+16] == efi]
    first, last = struct.unpack_from("<QQ", iso, slot+32)
    fat = folder/"boot.fat"
    fat.write_bytes(iso[first*512:(last+1)*512])
    with PyFatFS(str(fat), preserve_case=True) as fs:
        paths = {p.upper(): p for p in fs.walk.files()}
        cfg = paths["/EFI/BOOT/GRUB.CFG"]
        lines = fs.readtext(cfg).splitlines()
        (loader,) = [i for i,s in enumerate(lines) if s.lstrip().startswith("multiboot ")]
        (boot,) = [i for i,s in enumerate(lines) if s.strip() == "boot"]
        lines[loader] += " auto=Relief then=menu"
        lines.insert(boot, "module /PCPOS/RELIEF.ELF Relief")
        fs.writebytes(cfg, ("\n".join(lines)+"\n").encode())
        fs.writebytes("/PCPOS/RELIEF.ELF", elf)
        require(fs.readbytes("/PCPOS/RELIEF.ELF")==elf, "EFI payload")
        fs.writebytes("/startup.nsh", b"fs0:\\EFI\\BOOT\\BOOTX64.EFI\r\n")
    mbr = bytearray(2048*512)
    mbr[446:462] = struct.pack("<B3sB3sII",0,b"\0\2\0",0xef,b"\xfe\xff\xff",2048,fat.stat().st_size//512)
    mbr[510:512] = b"\x55\xaa"
    (folder/"boot.raw").write_bytes(mbr+fat.read_bytes())


def monitor(port, identity, command, args):
    with socket.create_connection(("127.0.0.1",port),timeout=10) as sock:
        with sock.makefile("rwb") as f:
            require("QMP" in json.loads(f.readline()), "QMP greeting")
            def rpc(name, arguments):
                f.write(json.dumps(dict(execute=name, arguments=arguments,id="relief")).encode()+b"\n")
                f.flush()
                while True:
                    response=json.loads(f.readline())
                    if response.get("id")=="relief":
                        require("return" in response, str(response))
                        return response["return"]
            rpc("qmp_capabilities",{})
            require(rpc("query-uuid",{})["UUID"].lower()==identity, "unexpected guest")
            rpc(command,args)


def test(vm, port, identity, folder, elf, output):
    def serial():
        path=folder/"serial.log"
        return path.read_text(errors="replace") if path.exists() else ""

    def wait(marker):
        deadline=time.monotonic()+100
        while time.monotonic()<deadline:
            text=serial()
            if marker in text:
                return
            if vm.poll() is not None or "Relief ended" in text or "panic" in text:
                break
            time.sleep(.1)
        raise RuntimeError(marker+" missing\n"+serial()[-1100:])

    def send(key):
        monitor(port,identity,"send-key",{"keys":[{"type":"qcode","data":key}],"hold-time":30})

    refs={int(row.split(",")[0]):row.replace(","," ")
          for row in (ENGINE/"evidence/expected.csv").read_text().splitlines()[1:]}
    record=dict(iso=ISO,kernel=KERNEL,elf=sha256(elf).hexdigest(),captures={})
    for key,index,part in [(None,101,0),("1",101,1),("2",101,2),("3",101,3),("4",101,4),
                           ("right",102,4),("0",102,0),("spc",144,0),("a",132,0)]:
        if key:
            send(key)
        wait(f"VIEW {index} {part}\n")
        require(("FIELD "+refs[index]+"\n") in serial(), "field mismatch")
        time.sleep(.2)
        monitor(port,identity,"screendump",{"filename":"screen.ppm"})
        with Image.open(folder/"screen.ppm") as image:
            require(image.size==(1920,1080) and image.mode=="RGB","frame format")
            name=f"{index:03}-{part}"
            image.save(output/(name+".png"))
            record["captures"][name]=sha256(image.tobytes()).hexdigest()
        print("PASS",name,flush=True)
    # Validate the complete unlabelled 4K image against the host raster.
    canvas=Image.new("RGB",(3840,2160))
    for j in range(4):
        with Image.open(output/f"101-{j+1}.png") as part:
            canvas.paste(part,(1920*(j%2),1080*(j//2)))
    expected=(ENGINE/"evidence/pixels.csv").read_text().splitlines()[102].split(",")
    require(expected[0]=="101" and sha256(canvas.tobytes()).hexdigest()==expected[2],"4K tile seams")
    record["joined_101_sha256"]=expected[2]
    send("p")
    wait("VIEW 133 0\n")
    send("p")
    time.sleep(.25)
    send("esc")
    wait("Relief ended DONE: exit 0")
    text=serial()
    require("RELIEF EXIT" in text and record["elf"] in text and
            KERNEL+" (measured; equal" in text and "  FAIL " not in text, "startup or exit")
    record["exit"]=0
    (output/"check.json").write_text(json.dumps(record,indent=2)+"\n")
    print("PASS measured kernel, payload, fields, navigation and exit")


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--qemu",default="qemu-system-x86_64")
    parser.add_argument("--firmware",required=True,type=Path)
    parser.add_argument("--media",type=Path,default=ENGINE.parents[2]/"examples/release-media/daily-driver/pcp-os-x86_64-uefi-model-free.zip")
    parser.add_argument("--output",type=Path,required=True)
    parser.add_argument("--elf",type=Path,default=ENGINE/"dist/relief.elf")
    args=parser.parse_args()
    elf=args.elf.read_bytes()
    args.output.mkdir(parents=True,exist_ok=False)
    with tempfile.TemporaryDirectory() as tmp:
        folder=Path(tmp)
        stage(folder,args.media,elf)
        pairs=[("OVMF_CODE_4M.fd","OVMF_VARS_4M.fd"),("edk2-x86_64-code.fd","edk2-i386-vars.fd")]
        for c,v in pairs:
            if (args.firmware/c).is_file() and (args.firmware/v).is_file():
                (folder/"code.fd").write_bytes((args.firmware/c).read_bytes())
                (folder/"vars.fd").write_bytes((args.firmware/v).read_bytes())
                break
        else:
            raise ValueError("supply matched UEFI code and variables files")
        with socket.socket() as s:
            s.bind(("127.0.0.1",0))
            port=s.getsockname()[1]
        identity=str(uuid.uuid4())
        cmd=[args.qemu,"-machine","q35","-accel","tcg","-cpu","max","-uuid",identity,
             "-m","1024","-nic","none","-no-reboot","-display","none","-monitor","none",
             "-drive","if=pflash,unit=0,format=raw,readonly=on,file=code.fd",
             "-drive","if=pflash,unit=1,format=raw,file=vars.fd",
             "-drive","if=ide,media=disk,format=raw,snapshot=on,file=boot.raw",
             "-boot","order=c","-vga","none","-device","VGA,vgamem_mb=32,xres=1920,yres=1080",
             "-serial","file:serial.log","-qmp",f"tcp:127.0.0.1:{port},server=on,wait=off"]
        with subprocess.Popen(cmd,cwd=folder,creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0)) as vm:
            try:
                test(vm,port,identity,folder,elf,args.output)
            finally:
                if vm.poll() is None:
                    vm.kill()
                vm.wait()
                if (folder/"serial.log").exists():
                    (args.output/"serial.log").write_bytes((folder/"serial.log").read_bytes())


if __name__=="__main__":
    main()
