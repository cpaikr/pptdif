# compact output: only what is listed, after and (if it differs) before; checks the mirror in JSON
import os,sys,json,subprocess
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from h import *
def js(pa,pb,exe=NEW):
    r=subprocess.run([exe,"compare",pa,pb,"--format","json","--limit","0"],capture_output=True,env=ENV,timeout=20)
    d=json.loads(r.stdout)
    if not d["ok"]: return None,"ERR "+d["error"]["code"]+" "+d["error"]["message"][:120]
    out=[]
    for s in d["result"]["slides"]:
        for c in s["changes"]:
            f=lambda x:None if not x else (x.get("slide"),(x.get("shape") or {}).get("name"),x.get("paragraph"),x.get("row"),x.get("column"),x.get("text"))
            out.append((c["kind"],c["status"],f(c.get("base")),f(c.get("other")),json.dumps([[p["name"],p["base"],p["other"]] for p in c.get("properties",[])],ensure_ascii=False)))
    for c in d["result"]["objects"]:
        out.append((c["kind"],c["status"],c.get("base"),c.get("other"),json.dumps([[p["name"],p["base"],p["other"]] for p in c.get("properties",[])],ensure_ascii=False)))
    return out,[w["message"] for w in d.get("warnings",[])]
def turn(l):
    st={"onlyBase":"onlyOther","onlyOther":"onlyBase"}
    return sorted((k,st.get(s,s),b,a,json.dumps([[n,y,x] for n,x,y in json.loads(p)],ensure_ascii=False)) for k,s,a,b,p in l)
def show(l):
    if l is None: return ["(error)"]
    out=[]
    for k,s,a,b,p in l:
        nm=lambda x: "-" if x is None else x if isinstance(x,str) else "/".join(str(v) for v in x[1:] if v is not None)
        out.append(f"{k} {s} {nm(a)[:60]} -> {nm(b)[:60]} "+"; ".join(f"{n}: {json.dumps(x,ensure_ascii=False)[:150]} => {json.dumps(y,ensure_ascii=False)[:150]}" for n,x,y in json.loads(p)))
    return out or ["NOTHING"]
def T(title,ma,mb,old=False):
    pa,pb=save(ma,"a.pptx"),save(mb,"b.pptx")
    (f,w),(r,_)=js(pa,pb),js(pb,pa)
    print("*",title); print("     "+"\n     ".join(show(f)))
    if w: print("     WARN",w)
    if f is not None and r is not None and sorted(f)!=turn(r): print("     !! NOT MIRRORED\n       "+"\n       ".join(show(r)))
    if old: 
        o,w=js(pa,pb,OLD); print("   before:\n     "+"\n     ".join(show(o)),w or "")
same=sp(id=90,name="Same",text="The quarterly figures of the northern region",y=4000000)
def S(title,a,b,**k): T(title,slide(same+a),slide(same+b),**k)
