from c import *
import re
s=SAVED; sl="ppt/slides/slide1.xml"
CM=[n for n in s if "modernComment" in n][0]; NT=sorted(n for n in s if "notesSlides/notesSlide" in n and "_rels" not in n)
print(s[CM].decode()[-900:]); print(NT)
E=lambda t,part,a,b,base=s,**k:T(t,base,sub(base,part,a,b),**k)
if NT:
    n=s[NT[0]].decode(); body=re.search(r'type="body".*?(<a:r>.*?</a:r>)',n,re.S).group(1); print(body)
    E("notes link",NT[0],body,body.replace("<a:t>",'<a:t>',1).replace('/><a:t>','><a:hlinkClick r:id="" action="ppaction://hlinkshowjump?jump=nextslide"/></a:rPr><a:t>'))
    E("notes bold",NT[0],body,body.replace('<a:rPr ','<a:rPr b="1" '))
    E("notes body moved",NT[0],"<p:spTree>","<p:spTree><!-- c -->")
    E("notes extra box",NT[0],"</p:spTree>",sp(id=99,text="A box on the notes page")+"</p:spTree>")
tm=lambda inner,bld="":f'<p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"><p:childTnLst><p:seq concurrent="1" nextAc="seek"><p:cTn id="2" dur="indefinite" nodeType="mainSeq"><p:childTnLst>{inner}</p:childTnLst></p:cTn></p:seq></p:childTnLst></p:cTn></p:par></p:tnLst>{bld}</p:timing>'
ef=lambda sp,i=3,pid=1,cls="entr",node="clickEffect",dur="1",extra="":f'<p:par><p:cTn id="{i}" fill="hold"><p:stCondLst><p:cond delay="indefinite"/></p:stCondLst><p:childTnLst><p:par><p:cTn id="{i+1}" presetID="{pid}" presetClass="{cls}" presetSubtype="0" fill="hold" nodeType="{node}"><p:stCondLst><p:cond delay="0"/></p:stCondLst><p:childTnLst><p:set><p:cBhvr><p:cTn id="{i+2}" dur="{dur}" fill="hold"/><p:tgtEl><p:spTgt spid="{sp}">{extra}</p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set></p:childTnLst></p:cTn></p:par></p:childTnLst></p:cTn></p:par>'
A=sp(id=11,name="A",text="First words here"); B=sp(id=12,name="B",text="Second thing there",y=2000000); A2=A.replace('id="11"','id="31"'); B2=B.replace('id="12"','id="11"')
D=lambda sh,t:slide(sh,after=t)
T("ids renumbered, effects follow",D(A+B,tm(ef(11)+ef(12,10))),D(A2+B2,tm(ef(31,20)+ef(11,40))))
T("effects swapped",D(A+B,tm(ef(11)+ef(12,10))),D(A+B,tm(ef(12)+ef(11,10))))
T("duration",D(A+B,tm(ef(11))),D(A+B,tm(ef(11,dur="2000"))))
T("by paragraph",D(A+B,tm(ef(11))),D(A+B,tm(ef(11,extra='<p:txEl><p:pRg st="0" end="0"/></p:txEl>'))))
T("effect removed, empty timeline",D(A+B,tm(ef(11))),D(A+B,tm("")))
T("empty timeline vs none",D(A+B,tm("")),D(A+B,""))
T("build list default",D(A+B,tm(ef(11),'<p:bldLst><p:bldP spid="11" grpId="0"/></p:bldLst>')),D(A+B,tm(ef(11),'<p:bldLst><p:bldP spid="11" grpId="0" build="whole" animBg="0"/></p:bldLst>')))
T("build list animBg",D(A+B,tm(ef(11),'<p:bldLst><p:bldP spid="11" grpId="0"/></p:bldLst>')),D(A+B,tm(ef(11),'<p:bldLst><p:bldP spid="11" grpId="0" animBg="1"/></p:bldLst>')))
T("effect of a deleted shape",D(A+B,tm(ef(11)+ef(12,10))),D(A,tm(ef(11))))
T("same name, two shapes, effect moves",D(A+B.replace('name="B"','name="A"'),tm(ef(11))),D(A+B.replace('name="B"','name="A"'),tm(ef(12))))
c=s[CM].decode()
E("comment status",CM,re.search(r"<p188:cm ",c).group(0),'<p188:cm status="resolved" ') if ' status="' not in c else None
E("comment date",CM,re.search(r'created="[^"]*"',c).group(0),'created="2020-01-01T00:00:00.000"')
E("comment text",CM,re.search(r"<a:t>[^<]*</a:t>",c).group(0),"<a:t>Something else entirely</a:t>")
E("comment likes",CM,"</p188:txBody>",'</p188:txBody><p188:extLst><p:ext xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" uri="{X}"><p223:reactions xmlns:p223="http://schemas.microsoft.com/office/powerpoint/2022/03/main"><p223:rxn type="like"/></p223:reactions></p:ext></p188:extLst>')
