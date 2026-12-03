"""Open an interactive PCP OS authoring VM with a selected editable input."""
import argparse
from datetime import datetime
from pathlib import Path
import subprocess
import sys

HERE=Path(__file__).resolve().parent
STUDIO=HERE.parent

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("tool",nargs="?",choices=["both","vector","paint"],default="both")
    p.add_argument("document",nargs="?",type=Path,help="SVG or a native PAINT1 document")
    p.add_argument("--dpi",type=int,help="Vector export resolution, 24–600 dpi, default 96")
    p.add_argument("--painting",type=Path,help="PAINT1 document for the combined desktop")
    p.add_argument("--check",action="store_true",help="Select each chosen program by its guest keyboard, capture it and close the test VM")
    p.add_argument("--session",type=Path,help="New session directory for removable disk, serial transcript and exports")
    p.add_argument("--qemu",type=Path);p.add_argument("--code",type=Path);p.add_argument("--vars-template",type=Path)
    a=p.parse_args()
    if a.dpi and (a.tool=="paint" or not 24<=a.dpi<=600):p.error("Use --dpi 24 through 600 with vector or both")
    if a.painting and a.tool!="both":p.error("--painting applies to the combined desktop")
    selected="vector" if a.tool=="both" else a.tool
    default="fixture-a.svg" if selected=="vector" else "painting.dat"
    document=(a.document or STUDIO/selected/default).resolve(strict=True)
    paired={"vector":("SVGProof","svgproof.elf","drawing.svg"),"paint":("Paint","paint.elf","painting.dat")}
    name,binary,guest_file=paired[selected]
    stamp=datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    session=(a.session or Path.cwd()/"pcp-studio-sessions"/(a.tool+"-"+stamp)).resolve()
    if session.exists() and any(session.iterdir()):p.error("Choose a new or empty session directory")
    session.mkdir(parents=True,exist_ok=True)
    medium=session/"workspace.img"
    command=[sys.executable,str(HERE/"pack.py"),str(medium),"--kernel",str(HERE/"runtime/kernel.elf"),
             "--loader",str(HERE/"runtime/bootx64.efi"),"--name",name,"--app",str(STUDIO/selected/binary),
             "--input",guest_file+"="+str(document)]
    if a.tool=="both":
        painting=(a.painting or STUDIO/"paint/painting.dat").resolve(strict=True)
        command.extend(["--extra-app","Paint="+str(STUDIO/"paint/paint.elf"),"--input","painting.dat="+str(painting)])
    if a.dpi:
        dpi=session/"raster.dpi";dpi.write_text(str(a.dpi)+"\n",encoding="ascii")
        command.extend(["--input","raster.dpi="+str(dpi)])
    subprocess.run(command,check=True)
    choices="SVGProof or Paint" if a.tool=="both" else name
    print(f"Enter Programs, select {choices} and press Enter. Exports appear in {session/'exports'}.",flush=True)
    run=[sys.executable,str(HERE/"run.py"),str(medium),"--out",str(session)]
    if a.check:
        name={"both":"studio-plan","vector":"vector-render","paint":"paint-reopen"}[a.tool]
        run.extend(["--plan",str(HERE/"plans"/(name+".json"))])
    else:
        run.append("--interactive")
    for flag,val in (("--qemu",a.qemu),("--code",a.code),("--vars-template",a.vars_template)):
        if val:run.extend([flag,str(val)])
    subprocess.run(run,check=True)
    from collect import collect
    files=collect(session/"serial.txt",session/"exports")
    print(f"Recovered {len(files)} completed guest exports in {session/'exports'}.")
if __name__=="__main__":main()
