from c import *
import re
s=SAVED; P="ppt/presentation.xml"; M="ppt/slideMasters/slideMaster1.xml"
layouts=sorted(n for n in s if re.match(r"ppt/slideLayouts/slideLayout\d+\.xml",n))
L=layouts[0]
def E(title,part,a,b,base=s,count=1,**k): T(title,base,sub(base,part,a,b,count),**k)
print(re.search(r"<p:presentation[^>]*>",s[P].decode()).group(0)[-250:]); print(re.search(r"<p:sldMaster[^>]*>",s[M].decode()).group(0)[-120:]); print(re.search(r"<p:sldLayout[^>]*>",s[L].decode()).group(0)[-120:])
E("master preserve",M,"<p:sldMaster ",'<p:sldMaster preserve="1" ')
E("master hf",M,"<p:txStyles>",'<p:hf hdr="0" ftr="0"/><p:txStyles>')
E("layout userDrawn off",L,' userDrawn="1"','') if b'userDrawn="1"' in s[L] else None
E("layout type",L,' type="title"',' type="obj"')
E("removePersonalInfoOnSave",P,"<p:presentation ",'<p:presentation removePersonalInfoOnSave="1" ')
E("showSpecialPls",P,"<p:presentation ",'<p:presentation showSpecialPlsOnTitleSld="0" ')
E("showSpecialPls default",P,"<p:presentation ",'<p:presentation showSpecialPlsOnTitleSld="1" ')
E("photoAlbum",P,"<p:defaultTextStyle>",'<p:photoAlbum/><p:defaultTextStyle>')
E("kinsoku",P,"<p:defaultTextStyle>",'<p:kinsoku lang="ja-JP" invalStChars="!" invalEndChars="("/><p:defaultTextStyle>')
E("modifyVerifier",P,"<p:defaultTextStyle>",'<p:modifyVerifier cryptProviderType="rsaAES" hashData="abc" saltData="x" spinCount="1"/><p:defaultTextStyle>')
sl="ppt/slides/slide1.xml"
E("slide transition",sl,"</p:clrMapOvr>",'</p:clrMapOvr><p:transition spd="slow"><p:push dir="u"/></p:transition>')
tr=sub(s,sl,"</p:clrMapOvr>",'</p:clrMapOvr><p:transition><p:push/></p:transition>')
T("transition default written",tr,sub(tr,sl,"<p:transition><p:push/>",'<p:transition spd="fast" advClick="true"><p:push dir="l"/>'))
E("transition advTm",sl,"<p:transition>",'<p:transition advTm="5000">',base=tr)
E("empty transition",sl,"</p:clrMapOvr>",'</p:clrMapOvr><p:transition/>')
E("transition manual only",sl,"</p:clrMapOvr>",'</p:clrMapOvr><p:transition advClick="0"/>')
E("slide name",sl,"<p:cSld>",'<p:cSld name="X">')
# custom shows and links to them
def show(sm,id,order,name="Short"):
    ids=re.findall(r'<p:sldId id="\d+" r:id="(rId\d+)"',s[P].decode())
    return sub(sm,P,"<p:defaultTextStyle>",f'<p:custShowLst><p:custShow name="{name}" id="{id}"><p:sldLst>'+"".join(f'<p:sld r:id="{ids[i]}"/>' for i in order)+'</p:sldLst></p:custShow></p:custShowLst><p:defaultTextStyle>')
def linked(id,ret=""):
    return sub(s,sl,"</p:spTree>",sp(id=99,name="Go",cnv=f'<a:hlinkClick r:id="" action="ppaction://customshow?id={id}{ret}"/>')+"</p:spTree>")
T("show renumbered with its link",show(linked(0),0,[0,1]),show(linked(4),4,[0,1]))
T("show link return",show(linked(0),0,[0,1]),show(linked(0,"&amp;return=true"),0,[0,1]))
T("show order",show(s,0,[0,1]),show(s,0,[1,0]))
T("show link to a show that is gone",show(linked(0),0,[0,1]),linked(0))
T("show renamed",show(linked(0),0,[0,1]),show(linked(0),0,[0,1],name="Long"))
