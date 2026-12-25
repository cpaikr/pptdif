from c import *
import re
def sty(font='<a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef>'):
    return '<p:style><a:lnRef idx="0"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef>'+font+'</p:style>'
W='<a:rPr lang="en-US"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr>'
L1='<a:rPr lang="en-US"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:rPr>'
S("styled shape (text drawn in lt1): run gets white of its own", sp(style=sty()), sp(style=sty(), rpr=W))
S("styled shape: run writes lt1, which it has anyway", sp(style=sty()), sp(style=sty(), rpr=L1))
S("style's font colour lt1 -> dk1", sp(style=sty()), sp(style=sty('<a:fontRef idx="minor"><a:schemeClr val="dk1"/></a:fontRef>')))
S("style's font minor without colour against no style", sp(), sp(style='<p:style><a:lnRef idx="0"/><a:fillRef idx="0"/><a:effectRef idx="0"/><a:fontRef idx="minor"/></p:style>'))
S("style's font major against minor", sp(style=sty('<a:fontRef idx="minor"/>')), sp(style=sty('<a:fontRef idx="major"/>')))
S("insets rounded by another program", sp(), sp(body='<a:bodyPr lIns="90000" tIns="45000" rIns="90000" bIns="45000"/>'))
S("bullet details without a bullet", sp(ppr='<a:pPr><a:buNone/></a:pPr>'), sp(ppr='<a:pPr><a:buClr><a:srgbClr val="000000"/></a:buClr><a:buSzPts val="1400"/><a:buFont typeface="Arial"/><a:buNone/></a:pPr>'))
S("bullet details with a bullet", sp(ppr='<a:pPr><a:buChar char="x"/></a:pPr>'), sp(ppr='<a:pPr><a:buClr><a:srgbClr val="000000"/></a:buClr><a:buSzPct val="100000"/><a:buFont typeface="Arial"/><a:buChar char="x"/></a:pPr>'))
S("bullet size 100% of the text", sp(ppr='<a:pPr><a:buSzTx/><a:buChar char="x"/></a:pPr>'), sp(ppr='<a:pPr><a:buSzPct val="100000"/><a:buChar char="x"/></a:pPr>'))
S("lvl on a list style's level", sp(lst='<a:lstStyle><a:lvl1pPr algn="ctr"/></a:lstStyle>'), sp(lst='<a:lstStyle><a:lvl1pPr lvl="0" algn="ctr"/></a:lstStyle>'))
S("letter spacing rounded", sp(rpr='<a:rPr spc="300"/>'), sp(rpr='<a:rPr spc="299"/>'))
S("space before rounded", sp(ppr='<a:pPr><a:spcBef><a:spcPts val="800"/></a:spcBef></a:pPr>'), sp(ppr='<a:pPr><a:spcBef><a:spcPts val="799"/></a:spcBef></a:pPr>'))
S("tab at 0", sp(), sp(ppr='<a:pPr><a:tabLst><a:tab pos="0"/></a:tabLst></a:pPr>'))
# transitions
B0=slide(same)
def tr(x): return sub(B0,"ppt/slides/slide1.xml",'</p:clrMapOvr>','</p:clrMapOvr>'+x)
T("transition without an effect, speed only", B0, tr('<p:transition spd="slow"/>'))
T("transition without an effect, p14 duration", B0, tr('<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" Requires="p14"><p:transition spd="slow" p14:dur="2000"/></mc:Choice><mc:Fallback><p:transition spd="slow"/></mc:Fallback></mc:AlternateContent>'))
T("transition without an effect, advances by itself", B0, tr('<p:transition spd="slow" advTm="3000"/>'))
T("transition fade, medium", tr('<p:transition><p:fade/></p:transition>'), tr('<p:transition spd="med"><p:fade/></p:transition>'))
