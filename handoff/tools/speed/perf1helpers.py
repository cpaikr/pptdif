import random, subprocess, os, sys, time, resource
from big import *
from lib import BASE, HERE
os.environ["PPTDIF_NO_UPDATE_CHECK"]="1"
EXE = os.environ.get("EXE", str(BASE))
def t(label, *args, limit=240):
    p = subprocess.run(["/usr/bin/time","-l",EXE,*map(str,args)],capture_output=True,timeout=limit)
    err=p.stderr.decode()
    real=[l for l in err.splitlines() if " real" in l]
    mem=[l for l in err.splitlines() if "maximum resident" in l]
    out=p.stdout[:160].decode("utf-8","replace").replace("\n"," | ")
    print(f"{label}: exit {p.returncode} {real[0].split()[0] if real else '?'} s, {int(mem[0].split()[0])/1e6:.0f} MB; stdout {len(p.stdout)/1e6:.1f} MB; {out[:140]}", flush=True)
    return p
def pair(label, a, b, html=True):
    write("d/pa.pptx", a); write("d/pb.pptx", b)
    print(f"[{label}] {os.path.getsize('d/pa.pptx')/1e6:.1f} MB files")
