import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from c import *
import time,resource,subprocess
def go(title,a,b=None,cmd="compare",exe=NEW,limit=40):
    pa=save(a,"ha.pptx"); pb=save(b if b is not None else a,"hb.pptx")
    args=[exe,"inspect",pa] if cmd=="inspect" else [exe,"compare",pa,pb,"--format","text"]
    raw=max(len(a.get(C,b"")),len(a.get(D,b"")))
    t0=time.time(); p=subprocess.Popen(["/usr/bin/time","-l",*args],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=ENV)
    try: o,e=p.communicate(timeout=limit)
    except subprocess.TimeoutExpired:
        subprocess.run(["pkill","-9","-P",str(p.pid)]); p.kill(); o,e=p.communicate(); e+=b" KILLED after %ds"%limit
    e=e.decode(); rss=re.search(r"(\d+)\s+maximum resident",e); cpu=re.search(r"([\d.]+) user",e)
    print(f"# {title}: {os.path.getsize(pa)//1024} KB file, {raw//1024} KB part; {time.time()-t0:.1f}s cpu {cpu and cpu[1]} rss {int(rss[1])//2**20 if rss else '?'} MB {'KILLED' if 'KILLED' in e else ''} rc {p.returncode} | {o[:160]!r}",flush=True)
CX='xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
def cx(data,series,axes='<cx:axis id="0"><cx:catScaling/></cx:axis><cx:axis id="1"><cx:valScaling/></cx:axis>',title=''):
    m=dict(SAVED); m[C]=f'<?xml version="1.0"?><cx:chartSpace {CX}><cx:chartData>{data}</cx:chartData><cx:chart>{title}<cx:plotArea><cx:plotAreaRegion>{series}</cx:plotAreaRegion>{axes}</cx:plotArea></cx:chart></cx:chartSpace>'.encode()
    k=[n for n in m if n.startswith("ppt/slides/_rels") and b"charts/chart1.xml" in m[n]][0]
    m[k]=re.sub(rb'Type="[^"]*"( Target="\.\./charts/chart1\.xml")',rb'Type="http://schemas.microsoft.com/office/2014/relationships/chartEx"\1',m[k])
    m[k]=re.sub(rb'(Target="\.\./charts/chart1\.xml" )Type="[^"]*"',rb'\1Type="http://schemas.microsoft.com/office/2014/relationships/chartEx"',m[k])
    k=[n for n in m if n.startswith("ppt/slides/slide") and b"drawingml/2006/chart\"" in m[n]][0]
    m["[Content_Types].xml"]=m["[Content_Types].xml"].replace(b"application/vnd.openxmlformats-officedocument.drawingml.chart+xml",b"application/vnd.ms-office.chartex+xml")
    return m
def dat(cats,vals,i=0,fc="General",attr=""): return f'<cx:data id="{i}"><cx:strDim type="cat"><cx:f>A</cx:f><cx:lvl ptCount="{len(cats)}">'+"".join(f'<cx:pt idx="{n}">{x}</cx:pt>' for n,x in enumerate(cats))+f'</cx:lvl></cx:strDim><cx:numDim type="val"><cx:f>B</cx:f><cx:lvl ptCount="{len(vals)}" formatCode="{fc}">'+"".join(f'<cx:pt idx="{n}"{attr}>{x}</cx:pt>' for n,x in enumerate(vals))+'</cx:lvl></cx:numDim></cx:data>'
def cser(kind="waterfall",more="",data=0,name="S",at=""): return f'<cx:series layoutId="{kind}"{at}><cx:tx><cx:txData><cx:f>C</cx:f><cx:v>{name}</cx:v></cx:txData></cx:tx>{more}<cx:dataId val="{data}"/></cx:series>'
if __name__=="__main__":
    k=int(sys.argv[1]) if len(sys.argv)>1 else 0
    base=dat(Q,[1,2,3])
    go("plain cx",cx(base,cser()))
    for n in (20000,40000,80000):
        go(f"{n} axisId on one series",cx(base,cser(more='<cx:axisId val="1"/>'*n)))
    # an outer level's long label at every point
    for pn,ln in ((2000,100000),(4000,100000)):
        ml='<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache><c:ptCount val="%d"/><c:lvl>%s</c:lvl><c:lvl><c:pt idx="0"><c:v>%s</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat>'%(pn,pts(["a"]*pn),"x"*ln)
        x=ch(chart(bar([ser(0,"N",None,[1],cat=ml)])))
        go(f"long outer label {ln} at {pn} points, inspect",x,cmd="inspect"); go("  same, item1",x,cmd="inspect",exe=OLD)
    for pn,ln in ((2000,100000),(4000,100000)):
        dd=dat(Q,[1]*pn,i="7"*ln,attr=' formatCode="0"')
        go(f"long id {ln} of unused data, {pn} points with a format",cx(base+dd,cser()),cmd="inspect")
