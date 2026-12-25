from c import *
import re
s=SAVED
rel=lambda i,k,t,x="":f'<Relationship Id="{i}" Type="{RT}{k}" Target="{t}"{x}/>'
def rels(*r): return ('<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'+"".join(r)+'</Relationships>').encode()
R="ppt/charts/_rels/chart1.xml.rels"
print(s[R].decode()[:900])
# chart with a picture drawn in it (user shapes)
us=('<c:userShapes xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:cdr="http://schemas.openxmlformats.org/drawingml/2006/chartDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><cdr:relSizeAnchor><cdr:from><cdr:x>0</cdr:x><cdr:y>0</cdr:y></cdr:from><cdr:to><cdr:x>1</cdr:x><cdr:y>1</cdr:y></cdr:to><cdr:pic><cdr:nvPicPr><cdr:cNvPr id="2" name="P"/><cdr:cNvPicPr/></cdr:nvPicPr><cdr:blipFill><a:blip r:embed="rId1"/></cdr:blipFill><cdr:spPr/></cdr:pic></cdr:relSizeAnchor></c:userShapes>').encode()
c=s["ppt/charts/chart1.xml"].decode()
def withpic(img,extra=None):
    m=dict(s); m["ppt/charts/chart1.xml"]=c.replace("</c:chartSpace>",'<c:userShapes r:id="rIdU"/></c:chartSpace>').encode()
    m[R]=s[R].replace(b"</Relationships>",(rel("rIdU","chartUserShapes","../drawings/drawing9.xml")+"</Relationships>").encode())
    m["ppt/drawings/drawing9.xml"]=us; m["ppt/drawings/_rels/drawing9.xml.rels"]=rels(rel("rId1","image","../media/pic9.png")); m["ppt/media/pic9.png"]=img
    return m
T("picture inside a chart (user shapes) swapped",withpic(b"\x89PNG one"),withpic(b"\x89PNG another picture"),old=True)
m=dict(s); m["ppt/charts/style1.xml"]=re.sub(rb'id="\d+"',b'id="227"',s["ppt/charts/style1.xml"],count=1); 
T("chart style part",s,m); print(s["ppt/charts/style1.xml"][:200])
m=dict(s); m["ppt/charts/colors1.xml"]=s["ppt/charts/colors1.xml"].replace(b"accent1",b"accent6"); T("chart colours part",s,m)
def ch(a,b): m=dict(s); assert a in c,a; m["ppt/charts/chart1.xml"]=c.replace(a,b,1).encode(); return m
print(re.sub(r"\s+"," ",c)[:1500])
