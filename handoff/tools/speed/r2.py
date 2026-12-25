from lib import *
A = FIX/"powerpoint-saved.pptx"
S5="ppt/slides/slide5.xml"
def deck(name, shapes, slide=S5, extra=()):
    """The saved deck with `shapes` at the end of slide 5."""
    p = members(A)
    sub(p, slide, "</p:spTree>", shapes + "</p:spTree>")
    for e in extra: sub(p, *e)
    return write(HERE/"d"/f"{name}.pptx", p)
def box(i, name, text, x=0, y=0, cx=1000000, cy=400000, extra="", geom="rect", tx=True, body="<a:bodyPr/>", ppr=""):
    t = f'<p:txBody>{body}<a:lstStyle/><a:p>{ppr}<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p></p:txBody>' if tx else ''
    return f'<p:sp><p:nvSpPr><p:cNvPr id="{i}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="{geom}"><a:avLst/></a:prstGeom>{extra}</p:spPr>{t}</p:sp>'
def pair(label, a, b, *more):
    cmp(deck("a", a), deck("b", b), *more, label=label)

if __name__ == "__main__":
    # 6 startAt
    pair("6 numbered list starts at 1 -> 4", box(50,"T","First", ppr='<a:pPr><a:buAutoNum type="arabicPeriod"/></a:pPr>'), box(50,"T","First", ppr='<a:pPr><a:buAutoNum type="arabicPeriod" startAt="4"/></a:pPr>'))
    # 8 generator decks: sequential ids and names; a box is inserted in the middle
    texts = ["Revenue grew in the north","Costs fell in the south","Two offices opened in May","Staff numbers were flat","Outlook for next year is stable"]
    def gen(ts): return "".join(box(50+i, f"TextBox {i+1}", t, y=i*500000) for i,t in enumerate(ts))
    new = texts[:1] + ["The board met in June and approved the plan"] + texts[1:]
    pair("8 generator deck, a box inserted in the middle", gen(texts), gen(new))
    # 9 lines without text, recreated with other ids and names
    line = lambda i, n, y: f'<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="{i}" name="{n}"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="100000" y="{y}"/><a:ext cx="900000" cy="0"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></p:spPr></p:cxnSp>'
    pair("9 identical lines with another id and name", line(60,"Straight Connector 59",100000)+line(61,"Straight Connector 60",300000), line(70,"Straight Connector 69",100000)+line(71,"Straight Connector 70",300000))
    # 10 groups
    grp = lambda i,n,m,x=0,sp="": f'<p:grpSp><p:nvGrpSpPr><p:cNvPr id="{i}" name="{n}"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="1000000" cy="400000"/><a:chOff x="0" y="0"/><a:chExt cx="1000000" cy="400000"/></a:xfrm>{sp}</p:grpSpPr>{m}</p:grpSp>'
    m = box(80,"In group","Member text of the group")
    pair("10a group regrouped: another id, same name", grp(90,"Group 1",m), grp(95,"Group 1",m))
    pair("10b group with another id and name, moved", grp(90,"Group 1",m), grp(95,"Group 94",m,x=3000000))
    pair("10c a group's own fill", grp(90,"Group 1",m), grp(90,"Group 1",m,sp='<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'))
    # 18 formatting on changed text
    pair("18 text edited and made bold red", box(50,"T","Revenue was 1,200 in the year to June"), box(50,"T","Revenue was 1,300 in the year to June").replace('<a:rPr lang="en-US"/>','<a:rPr lang="en-US" b="1"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr>'))
    # 25 a field's own paragraph properties
    fld = lambda pp: box(50,"T","x").replace('<a:r><a:rPr lang="en-US"/><a:t>x</a:t></a:r>', f'<a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum"><a:rPr lang="en-US"/>{pp}<a:t>5</a:t></a:fld>')
    pair("25 a field's own a:pPr", fld(""), fld('<a:pPr algn="r"><a:lnSpc><a:spcPct val="200000"/></a:lnSpc><a:buNone/></a:pPr>'))
    # 12 timing root only
    p = members(A); sub(p, "ppt/slides/slide3.xml", '</p:clrMapOvr>', '</p:clrMapOvr><p:timing><p:tnLst><p:par><p:cTn id="1" dur="indefinite" restart="never" nodeType="tmRoot"/></p:par></p:tnLst></p:timing>')
    cmp(A, write(HERE/"d"/"t.pptx", p), label="12 timing with only the root node")
    # 15 resolved comment
    p = members(A); sub(p, "ppt/comments/modernComment_103_880C1AD1.xml", 'created="2026-11-26T03:45:08.867"', 'created="2026-11-26T03:45:08.867" status="resolved" complete="100000"')
    cmp(A, write(HERE/"d"/"t.pptx", p), label="15 comment resolved")
    # 24 renamed section
    p = members(A); sub(p, "ppt/presentation.xml", 'name="Opening"', 'name="Introduction"')
    cmp(A, write(HERE/"d"/"t.pptx", p), label="24 section renamed")
    # 20 theme: Korean font, line and fill styles
    p = members(A)
    t = p["ppt/theme/theme1.xml"].decode()
    print(re.findall(r'<a:font script="Hang"[^>]*>', t), re.findall(r'<a:ea [^>]*>', t))
    sub(p, "ppt/theme/theme1.xml", r'<a:font script="Hang" typeface="[^"]*"/>', '<a:font script="Hang" typeface="Batang"/>', 0, True)
    cmp(A, write(HERE/"d"/"t.pptx", p), label="20a theme's Korean font")
    p = members(A); sub(p, "ppt/theme/theme1.xml", r'<a:ln w="\d+"', '<a:ln w="99999"', 1, True)
    cmp(A, write(HERE/"d"/"t.pptx", p), label="20b theme's line styles")
