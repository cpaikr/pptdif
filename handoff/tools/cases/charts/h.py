import zipfile, io, subprocess, os, json, re, sys
S=os.path.dirname(os.path.abspath(__file__))
R=os.environ.get("REPO",".")+"/"
NEW=os.environ.get('EXE','pptdif'); OLD=os.environ.get('OLD',NEW)
ENV=dict(os.environ,PPTDIF_NO_UPDATE_CHECK="1")
def load(p):
    z=zipfile.ZipFile(p); return {n:z.read(n) for n in z.namelist()}
import tempfile; WORK=tempfile.mkdtemp(prefix="w2-",dir=os.environ.get("WORK"))
def save(m,name):
    p=os.path.join(WORK,name)
    with zipfile.ZipFile(p,"w",zipfile.ZIP_DEFLATED) as z:
        for n,b in m.items(): z.writestr(n,b)
    return p
def run(a,b,fmt="text",exe=NEW,extra=()):
    r=subprocess.run([exe,"compare",a,b,"--format",fmt,*extra],capture_output=True,env=ENV)
    return r.returncode,r.stdout.decode("utf8","replace")+r.stderr.decode("utf8","replace")
def sub(m,part,old,new,count=1):
    m=dict(m); t=m[part].decode("utf8")
    assert old in t,(part,old)
    m[part]=t.replace(old,new,count).encode("utf8"); return m
def cmp(title,a,b,old=False,both=False,cut=600):
    pa,pb=save(a,"a.pptx"),save(b,"b.pptx")
    print("##",title)
    c,o=run(pa,pb); print("  ","rc",c,"|",(o[:cut]).replace("\n","\n   "))
    if both:
        c,o=run(pb,pa); print("   REV rc",c,"|",(o[:cut]).replace("\n","\n   "))
    if old:
        c,o=run(pa,pb,exe=OLD); print("   OLD rc",c,"|",(o[:cut]).replace("\n","\n   "))
BASE=load(R+"fixtures/powerpoint/powerpoint-styled.pptx")
SAVED=load(R+"fixtures/powerpoint/powerpoint-saved.pptx")
NS='xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main"'
RT="http://schemas.openxmlformats.org/officeDocument/2006/relationships/"
GRP='<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>'
def sp(id=2,name="Box",text="Hello world",rpr="",ppr="",body="<a:bodyPr/>",lst="<a:lstStyle/>",sppr=None,style="",nv="",cnv="",runs=None,ph="",x=100000,y=100000):
    if sppr is None: sppr='<a:xfrm><a:off x="%d" y="%d"/><a:ext cx="3000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'%(x,y)
    if runs is None: runs='<a:r>%s<a:t>%s</a:t></a:r>'%(rpr or '<a:rPr lang="en-US"/>',text)
    return f'<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"{nv}>{cnv}</p:cNvPr><p:cNvSpPr/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{sppr}</p:spPr>{style}<p:txBody>{body}{lst}<a:p>{ppr}{runs}</a:p></p:txBody></p:sp>'
def slide(shapes,after="",bg="",attrs="",m=None,rels=(),parts={},n=1):
    m=dict(m or BASE)
    m[f"ppt/slides/slide{n}.xml"]=(f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<p:sld {NS}{attrs}><p:cSld>{bg}<p:spTree>{GRP}{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>{after}</p:sld>').encode()
    if rels:
        k=f"ppt/slides/_rels/slide{n}.xml.rels"
        t=m[k].decode()
        t=t.replace("</Relationships>","".join(f'<Relationship Id="{i}" Type="{ty if ty.startswith("http") else RT+ty}" Target="{ta}"{mo}/>' for i,ty,ta,mo in [(*r,"")[:4] if len(r)==3 else r for r in rels])+"</Relationships>")
        m[k]=t.encode()
    m.update(parts); return m
def q(title,a,b,**k): cmp(title,slide(a),slide(b),**k)
def body(pa,pb,exe=NEW,n=300):
    c,o=run(pa,pb,exe=exe); ls=[l for l in o.split("\n")[1:] if l.strip()]
    if c: return f"rc{c} {o[:n]}"
    return ("\n        ".join(l[:n] for l in ls) or "NOTHING")
def two(title,ma,mb,old=False,n=300):
    pa,pb=save(ma,"a.pptx"),save(mb,"b.pptx")
    f,r=body(pa,pb,n=n),body(pb,pa,n=n)
    flag="" if (f=="NOTHING")==(r=="NOTHING") and f.count("\n")==r.count("\n") else "   !!MIRROR "+r
    print(f"* {title}\n        {f}{flag}")
    if old: print("    OLD "+body(pa,pb,OLD,n))
def s2(title,a,b,**k): two(title,slide(a),slide(b),**k)
def tbl(rows,pr='<a:tblPr firstRow="1"/>',grid=(1000000,1000000),h=370840,id=4,name="Table",x=100000,y=2000000):
    return f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{name}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="2000000" cy="741680"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl>{pr}<a:tblGrid>'+"".join(f'<a:gridCol w="{w}"/>' for w in grid)+'</a:tblGrid>'+"".join(f'<a:tr h="{h}">'+"".join(r)+'</a:tr>' for r in rows)+'</a:tbl></a:graphicData></a:graphic></p:graphicFrame>'
def tc(t="",pr="<a:tcPr/>",lst="<a:lstStyle/>",body="<a:bodyPr/>",rpr='<a:rPr lang="en-US"/>',ppr="",at=""):
    r=f'<a:r>{rpr}<a:t>{t}</a:t></a:r>' if t else '<a:endParaRPr lang="en-US"/>'
    return f'<a:tc{at}><a:txBody>{body}{lst}<a:p>{ppr}{r}</a:p></a:txBody>{pr}</a:tc>'
def grp(inner,id=20,name="Group 1",off=(0,0),ext=(5000000,5000000),cho=None,che=None,pr="",nv=""):
    cho=cho or off; che=che or ext
    return f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{id}" name="{name}"{nv}/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{off[0]}" y="{off[1]}"/><a:ext cx="{ext[0]}" cy="{ext[1]}"/><a:chOff x="{cho[0]}" y="{cho[1]}"/><a:chExt cx="{che[0]}" cy="{che[1]}"/></a:xfrm>{pr}</p:grpSpPr>{inner}</p:grpSp>'
def cxn(id=30,name="Line",x=100000,y=100000,cx=1000000,cy=0,ln='<a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>',c=""):
    return f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvCxnSpPr>{c}</p:cNvCxnSpPr><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom>{ln}</p:spPr></p:cxnSp>'
