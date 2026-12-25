"""Write large decks by hand: python3 big.py KIND N OUT [variant]"""
import sys, zipfile, random
NS='xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
REL="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
CT="application/vnd.openxmlformats-officedocument.presentationml"
def rels(es): return '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'+"".join(f'<Relationship Id="{i}" Type="{REL}/{k}" Target="{t}"/>' for i,k,t in es)+'</Relationships>'
def tree(shapes): return f'<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>'
def write(path, slides, extra=None, slide_rels=None):
    with zipfile.ZipFile(path,"w",zipfile.ZIP_DEFLATED, compresslevel=1) as z:
        n=len(slides)
        z.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>'+f'<Override PartName="/ppt/presentation.xml" ContentType="{CT}.presentation.main+xml"/>'+"".join(f'<Override PartName="/ppt/slides/slide{i+1}.xml" ContentType="{CT}.slide+xml"/>' for i in range(n))+f'<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{CT}.slideLayout+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{CT}.slideMaster+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>')
        z.writestr("_rels/.rels", rels([("rId1","officeDocument","ppt/presentation.xml")]))
        z.writestr("ppt/presentation.xml", f'<p:presentation {NS}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>'+"".join(f'<p:sldId id="{256+i}" r:id="rId{i+2}"/>' for i in range(n))+'</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/></p:presentation>')
        z.writestr("ppt/_rels/presentation.xml.rels", rels([("rId1","slideMaster","slideMasters/slideMaster1.xml")]+[(f"rId{i+2}","slide",f"slides/slide{i+1}.xml") for i in range(n)]))
        z.writestr("ppt/slideMasters/slideMaster1.xml", f'<p:sldMaster {NS}>{tree("")}<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId2"/></p:sldLayoutIdLst><p:txStyles/></p:sldMaster>')
        z.writestr("ppt/slideMasters/_rels/slideMaster1.xml.rels", rels([("rId1","theme","../theme/theme1.xml"),("rId2","slideLayout","../slideLayouts/slideLayout1.xml")]))
        z.writestr("ppt/slideLayouts/slideLayout1.xml", f'<p:sldLayout {NS}>{tree("").replace("<p:cSld>",chr(60)+"p:cSld name="+chr(34)+"L"+chr(34)+">")}</p:sldLayout>')
        z.writestr("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels([("rId1","slideMaster","../slideMasters/slideMaster1.xml")]))
        z.writestr("ppt/theme/theme1.xml", '<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="T"><a:themeElements/></a:theme>')
        for i,s in enumerate(slides):
            z.writestr(f"ppt/slides/slide{i+1}.xml", f'<p:sld {NS}>{tree(s)}</p:sld>')
            z.writestr(f"ppt/slides/_rels/slide{i+1}.xml.rels", rels([("rId1","slideLayout","../slideLayouts/slideLayout1.xml")]+(slide_rels or {}).get(i,[])))
        for name,b in (extra or {}).items(): z.writestr(name,b)
def para(t): return f"<a:p><a:r><a:t>{t}</a:t></a:r></a:p>"
def box(i,name,paras,x=0,y=0): return f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="914400" cy="300000"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/>{paras}</p:txBody></p:sp>'
def table(i,name,rows):
    cols=max(len(r) for r in rows)
    return f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{i}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="0" y="0"/><a:ext cx="9144000" cy="3000000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>'+'<a:gridCol w="914400"/>'*cols+'</a:tblGrid>'+"".join('<a:tr h="370840">'+"".join(f'<a:tc><a:txBody><a:bodyPr/>{para(c)}</a:txBody><a:tcPr/></a:tc>' for c in r)+'</a:tr>' for r in rows)+'</a:tbl></a:graphicData></a:graphic></p:graphicFrame>'
WORDS="revenue cost margin growth plan budget office staff client audit review report north south east west board meeting risk control asset loan interest profit market price volume order supply demand".split()
def words(rng,k): return " ".join(rng.choice(WORDS) for _ in range(k))
