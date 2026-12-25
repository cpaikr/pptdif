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
    try: t("  json", "compare","d/pa.pptx","d/pb.pptx","--limit","0")
    except subprocess.TimeoutExpired: print("  json: over the time limit")
    if html:
        try:
            t("  html", "compare","d/pa.pptx","d/pb.pptx","--format","html","-o","d/p.html","--force","--no-images")
            print(f"    report {os.path.getsize('d/p.html')/1e6:.1f} MB")
        except subprocess.TimeoutExpired: print("  html: over the time limit")
which = sys.argv[1:]
rng = random.Random(1)
def want(x): return not which or x in which
if want("deck"):
    a=[]; b=[]
    for s in range(500):
        boxes=[[words(rng,8) for _ in range(5)] for _ in range(10)]
        a.append("".join(box(10+i,f"Box {i}","".join(map(para,ps)),y=i*400000) for i,ps in enumerate(boxes)))
        nb=[list(ps) for ps in boxes]
        if s%2: nb[3][2]=words(rng,8)
        b.append("".join(box(10+i,f"Box {i}","".join(map(para,ps)),y=i*400000) for i,ps in enumerate(nb)))
    pair("500 slides of 10 boxes, half edited", a, b)
if want("para"):
    for n in (20_000, 200_000):
        ws=[rng.choice(WORDS) for _ in range(n)]
        wb=[w if i%3 else rng.choice(WORDS) for i,w in enumerate(ws)]
        pair(f"one paragraph of {n} words, a third changed", [box(5,"Body",para(" ".join(ws)))], [box(5,"Body",para(" ".join(wb)))])
if want("shapes"):
    for n in (5_000, 20_000):
        A=[words(rng,6) for _ in range(n)]
        B=[w+" more" for w in A]
        pair(f"{n} shapes on one slide, all edited", ["".join(box(10+i,f"Box {i}",para(w)) for i,w in enumerate(A))], ["".join(box(10+i,f"Box {i}",para(w)) for i,w in enumerate(B))])
