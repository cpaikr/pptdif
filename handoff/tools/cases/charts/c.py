import sys,os,re
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from h import *
C="ppt/charts/chart1.xml"; D="ppt/diagrams/data1.xml"
X=SAVED[C].decode()
CNS='xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
def pts(vals): return "".join(f'<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>' for i,v in enumerate(vals) if v is not None)
def scat(cats): return f'<c:cat><c:strRef><c:f>S!A</c:f><c:strCache><c:ptCount val="{len(cats)}"/>{pts(cats)}</c:strCache></c:strRef></c:cat>'
def ser(i,name,cats,vals,extra="",after="",fmt="General",order=None,vtag="val",cat=None):
    n=f'<c:tx><c:strRef><c:f>S!{i}</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx>' if name is not None else ''
    return f'<c:ser><c:idx val="{i}"/><c:order val="{i if order is None else order}"/>{n}{extra}{cat if cat is not None else scat(cats)}<c:{vtag}><c:numRef><c:f>S!B</c:f><c:numCache><c:formatCode>{fmt}</c:formatCode><c:ptCount val="{len(vals)}"/>{pts(vals)}</c:numCache></c:numRef></c:{vtag}>{after}</c:ser>'
AX=lambda cat='',val='',ids=(1,2),cp='b',vp='l',cd='0': f'<c:catAx><c:axId val="{ids[0]}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="{cd}"/><c:axPos val="{cp}"/>{cat}<c:crossAx val="{ids[1]}"/></c:catAx><c:valAx><c:axId val="{ids[1]}"/><c:scaling><c:orientation val="minMax"/>{val if val.startswith("<c:m") and "axis" not in val else ""}</c:scaling><c:delete val="0"/><c:axPos val="{vp}"/>{"" if val.startswith("<c:m") else val}<c:crossAx val="{ids[0]}"/></c:valAx>'
def bar(sers,ids=(1,2),dirn="col",grp="clustered",more=""): return f'<c:barChart><c:barDir val="{dirn}"/><c:grouping val="{grp}"/><c:varyColors val="0"/>{"".join(sers)}{more}<c:axId val="{ids[0]}"/><c:axId val="{ids[1]}"/></c:barChart>'
def line_(sers,ids=(1,2),grp="standard",more=""): return f'<c:lineChart><c:grouping val="{grp}"/><c:varyColors val="0"/>{"".join(sers)}{more}<c:marker val="1"/><c:axId val="{ids[0]}"/><c:axId val="{ids[1]}"/></c:lineChart>'
def chart(plots,axes=None,title='<c:autoTitleDeleted val="1"/>',after='<c:plotVisOnly val="1"/>',end=''):
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {CNS}><c:chart>{title}<c:plotArea><c:layout/>{plots}{AX() if axes is None else axes}</c:plotArea>{after}</c:chart>{end}<c:externalData r:id="rId3"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>'
def ch(x,**k):
    m=dict(SAVED); m[C]=x.encode(); m.update(k.get("parts",{})); return m
def dg(x):
    m=dict(SAVED); m[D]=x.encode(); return m
def t(title,a,b,old=False,n=400): two(title,ch(a),ch(b),old,n)
Q=["Q1","Q2","Q3"]
def pt(id,text="",kind="",pr="",sp="<dgm:spPr/>",paras=None):
    ps="".join(f'<a:p>{"<a:pPr lvl=%s%d%s/>"%(chr(34),l,chr(34)) if l else ""}<a:r><a:rPr lang="en-US"/><a:t>{x}</a:t></a:r></a:p>' for x,l in (paras or ([(text,0)] if text else []))) or '<a:p><a:endParaRPr lang="en-US"/></a:p>'
    return f'<dgm:pt modelId="{id}"{f" type={chr(34)}{kind}{chr(34)}" if kind else ""}>{pr or "<dgm:prSet/>"}{sp}<dgm:t><a:bodyPr/><a:lstStyle/>{ps}</dgm:t></dgm:pt>'
DOC='<dgm:pt modelId="0" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/default" qsTypeId="urn:microsoft.com/office/officeart/2005/8/quickstyle/simple1" csTypeId="urn:microsoft.com/office/officeart/2005/8/colors/accent1_2"/><dgm:spPr/></dgm:pt>'
def sa(pts,cx):
    return f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><dgm:dataModel xmlns:dgm="http://schemas.openxmlformats.org/drawingml/2006/diagram" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><dgm:ptLst>{DOC}{"".join(pts)}</dgm:ptLst><dgm:cxnLst>'+"".join(f'<dgm:cxn modelId="{100+i}" srcId="{s}" destId="{d}" srcOrd="{o}" destOrd="0"/>' for i,(s,d,o) in enumerate(cx))+'</dgm:cxnLst><dgm:bg/><dgm:whole/></dgm:dataModel>'
def d(title,a,b,old=False): two(title,dg(sa(*a)),dg(sa(*b)),old,400)
RED='<dgm:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></dgm:spPr>'
