#!/bin/bash
# controls for p4_strict_v3.py: $1 program, $2 ppm, $3 fresh directory
P=$1; PPM=$2; W=$3; mkdir -p $W/{a,b,c,d,e,f,g} || exit 9
lim(){ python3 -c "
import resource,signal,os,sys
signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
resource.setrlimit(resource.RLIMIT_FSIZE,($1,$1))
os.execv(sys.executable,[sys.executable,'$P','$PPM'])"; }
cd $W/a; python3 $P $PPM >out.txt 2>err.txt; echo "a normal rc=$? stdout=$(stat -c %s out.txt) result_sha=$(sha256sum p4_strict_v3_result.json | cut -c1-64)"
python3 $P $PPM >out2.txt 2>err2.txt; echo "a2 retry rc=$? stdout=$(stat -c %s out2.txt) result_sha=$(sha256sum p4_strict_v3_result.json | cut -c1-64)"
cd $W/b; lim 0 2>&1 >out.txt | cat >err.txt; echo "b fsize0 rc=${PIPESTATUS[0]} stdout=$(stat -c %s out.txt) final=$(ls | grep -c result) tmp=$(ls | grep -c tmp)"
cd $W/c; lim 64 2>&1 >out.txt | cat >err.txt; echo "c fsize64 rc=${PIPESTATUS[0]} stdout=$(stat -c %s out.txt) final=$(ls | grep -c result) tmp=$(ls | grep -c tmp)"
cd $W/d; python3 $P $PPM >&- 2>err.txt; echo "d closed-stdout rc=$? result_sha=$(sha256sum p4_strict_v3_result.json | cut -c1-64)"
cd $W/e; head -c 6220816 $PPM > short.ppm; python3 $P short.ppm >out.txt 2>err.txt; echo "e short-input rc=$? all=$(python3 -c "import json;print(json.load(open('p4_strict_v3_result.json'))['all'])")"
cd $W/f; python3 $P /nonexistent.ppm >out.txt 2>err.txt; echo "f missing-input rc=$? stdout=$(stat -c %s out.txt) final=$(ls | grep -c result)"
cd $W/g; : > p4_strict_v3_result.json; python3 $P $PPM >out.txt 2>err.txt; echo "g existing-empty rc=$? stdout=$(stat -c %s out.txt) size=$(stat -c %s p4_strict_v3_result.json)"
