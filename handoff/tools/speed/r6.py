"""38 masters pair by position: a second master put before the first."""
from lib import *
import re
A = FIX/"powerpoint-saved.pptx"
def with_master(first):
    """The saved deck with another master (its own theme and one layout), as
    pasting a slide with its source formatting leaves; no slide uses it."""
    p = members(A)
    m = p["ppt/slideMasters/slideMaster1.xml"].decode()
    m = re.sub(r"<p:sldLayoutIdLst>.*?</p:sldLayoutIdLst>", '<p:sldLayoutIdLst><p:sldLayoutId id="2147483700" r:id="rId1"/></p:sldLayoutIdLst>', m, flags=re.S)
    m = m.replace('sz="4400"', 'sz="2800"')
    p["ppt/slideMasters/slideMaster2.xml"] = m.encode()
    R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
    p["ppt/slideMasters/_rels/slideMaster2.xml.rels"] = f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout12.xml"/><Relationship Id="rId2" Type="{R}/theme" Target="../theme/theme7.xml"/></Relationships>'.encode()
    p["ppt/slideLayouts/slideLayout12.xml"] = p["ppt/slideLayouts/slideLayout1.xml"]
    p["ppt/slideLayouts/_rels/slideLayout12.xml.rels"] = f'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster2.xml"/></Relationships>'.encode()
    p["ppt/theme/theme7.xml"] = p["ppt/theme/theme1.xml"].replace(b'name="Office Theme"', b'name="Client Theme"')
    new = '<p:sldMasterId id="2147483690" r:id="rId90"/>'
    old = '<p:sldMasterId id="2147483648" r:id="rId1"/>'
    sub(p, "ppt/presentation.xml", old, new + old if first else old + new)
    sub(p, "ppt/_rels/presentation.xml.rels", "</Relationships>", f'<Relationship Id="rId90" Type="{R}/slideMaster" Target="slideMasters/slideMaster2.xml"/></Relationships>')
    ct = "[Content_Types].xml"
    sub(p, ct, "</Types>", '<Override PartName="/ppt/slideMasters/slideMaster2.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout12.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme7.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/></Types>')
    return p
cmp(A, write(HERE/"d"/"m2.pptx", with_master(False)), label="38a another master after the first")
cmp(A, write(HERE/"d"/"m1.pptx", with_master(True)), label="38b another master before the first")
