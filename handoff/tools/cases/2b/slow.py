import sys,os,time,subprocess
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from h import *
def go(title,ma,mb,limit=50):
    pa,pb=save(ma,"a.pptx"),save(mb,"b.pptx")
    kb=os.path.getsize(pb)//1024
    for who,exe in (("after",NEW),("before",OLD)):
        t=time.time()
        try:
            r=subprocess.run([exe,"compare",pa,pb,"--format","text"],capture_output=True,env=ENV,timeout=limit)
            u=f"rc{r.returncode} "+r.stdout.decode()[:90].replace("\n"," ")
        except subprocess.TimeoutExpired: u="TIMEOUT"
        print(f"{title}: {kb} KB, {who} {time.time()-t:.1f}s {u}",flush=True)
which=sys.argv[1]; n=int(sys.argv[2])
if which=="props":   # one replaced word whose run holds n unknown properties
    odd=lambda v:"".join(f'<a:x{i} v="{v}"/>' for i in range(n))
    go(f"props {n}",slide(sp(rpr=f"<a:rPr>{odd(1)}</a:rPr>",text="3")),slide(sp(rpr=f"<a:rPr>{odd(2)}</a:rPr>",text="5")))
if which=="blank":   # n lines to sign on, n blank lines of another length
    pa="".join(f'<a:p><a:r><a:rPr u="sng"/><a:t>  </a:t></a:r></a:p>' for i in range(n))
    pb="".join(f'<a:p><a:r><a:rPr/><a:t>   </a:t></a:r></a:p>' for i in range(n))
    go(f"blank {n}",slide(sp().replace("</p:txBody>",pa+"</p:txBody>")),slide(sp().replace("</p:txBody>",pb+"</p:txBody>")))
if which=="vml":     # n drawings that are missing, n controls that name a shape in none of them
    rels=[(f"v{i}","vmlDrawing",f"../drawings/v{i}.vml") for i in range(n)]
    ctl='<p:controls>'+"".join(f'<p:control spid="{i}" name="c"/>' for i in range(n))+'</p:controls>'
    m=lambda x:sub(slide(sp(text=x),rels=rels),"ppt/slides/slide1.xml","</p:cSld>",ctl+"</p:cSld>")
    go(f"vml {n}",m("a"),m("b"))
