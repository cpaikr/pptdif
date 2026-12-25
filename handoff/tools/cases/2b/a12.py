from c import *
import re
red='<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'
C=lambda p:tbl([[tc("Name"),tc("Value")],[tc("Alpha",pr=f"<a:tcPr>{p}</a:tcPr>"),tc("12")]],pr="<a:tblPr/>")
b=lambda w,f="<a:noFill/>",x="":f'<a:lnL w="{w}"{x}>{f}</a:lnL>'
S("invisible border, other width",C(b(12700)),C(b(0)),old=True)
S("invisible border vs nothing (no style)",C(""),C(b(12700)))
S("border w only vs nothing",C(""),C('<a:lnL w="12700"/>'))
S("border default ends",C(b(12700,red)),C(b(12700,red+'<a:prstDash val="solid"/><a:round/><a:headEnd type="none" w="med" len="med"/>',' cap="flat" cmpd="sng" algn="ctr"')))
S("border colour",C(b(12700,red)),C(b(12700,red.replace("FF0000","00FF00"))))
S("run outline off, other width",sp(rpr='<a:rPr><a:ln w="1"><a:noFill/></a:ln></a:rPr>'),sp())
# table style that gives borders with ends
# theme override on a slide
ov=lambda c:f'<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:clrScheme name="X"><a:accent1><a:srgbClr val="{c}"/></a:accent1></a:clrScheme></a:themeOverride>'.encode()
O=lambda c:slide(same,rels=[("rT","themeOverride","../theme/themeOverride1.xml")],parts={"ppt/theme/themeOverride1.xml":ov(c)})
T("theme override colour",O("112233"),O("445566"))
T("theme override added",slide(same),O("445566"))
# media
vid=lambda x="":f'<p:pic><p:nvPicPr><p:cNvPr id="8" name="Clip"/><p:cNvPicPr/><p:nvPr><a:videoFile r:link="rM"/><p:extLst><p:ext uri="{{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}}"><p14:media r:embed="rE">{x}</p14:media></p:ext></p:extLst></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rP"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
MR=[("rM","video","../media/m1.mp4"),("rE","http://schemas.microsoft.com/office/2007/relationships/media","../media/m1.mp4"),("rP","image","../media/p1.png")]
V=lambda x="",m=b"movie",p=b"\x89PNG":slide(same+vid(x),rels=MR,parts={"ppt/media/m1.mp4":m,"ppt/media/p1.png":p})
T("video content",V(),V(m=b"other movie")); T("poster",V(),V(p=b"\x89PNG2")); T("trim",V(),V('<p14:trim st="1000"/>')); T("trim+fade default",V(),V('<p14:fade in="0" out="0"/>'))
T("video missing",V(),{k:v for k,v in V().items() if k!="ppt/media/m1.mp4"})
# svg picture
pic=lambda e="",fill='<a:stretch><a:fillRect/></a:stretch>',bl="":f'<p:pic><p:nvPicPr><p:cNvPr id="8" name="Pic"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill{bl}><a:blip r:embed="rP">{e}</a:blip>{fill}</p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="100" cy="100"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
svg='<a:extLst><a:ext uri="{96DAC541-7B7A-43D3-8B79-37D633B846F1}"><asvg:svgBlip xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main" r:embed="rS"/></a:ext></a:extLst>'
PR=[("rP","image","../media/p1.png"),("rS","image","../media/s.svg")]
Q=lambda x,sv=b"<svg/>":slide(same+x,rels=PR,parts={"ppt/media/p1.png":b"\x89PNG","ppt/media/s.svg":sv})
T("svg changed, png the same",Q(pic(svg)),Q(pic(svg),b"<svg><g/></svg>")); T("picture dpi rotWithShape",Q(pic()),Q(pic(bl=' dpi="0" rotWithShape="1"'))); T("stretch negative",Q(pic()),Q(pic(fill='<a:stretch><a:fillRect l="-5000"/></a:stretch>')))
T("alphaModFix 100%",Q(pic()),Q(pic('<a:alphaModFix/>'))); T("alphaModFix 50",Q(pic()),Q(pic('<a:alphaModFix amt="50000"/>'))); T("lum 0",Q(pic()),Q(pic('<a:lum/>')))
# theme line behind a textless shape
t=BASE["ppt/theme/theme1.xml"].decode(); L=re.search(r"<a:lnStyleLst>.*?</a:lnStyleLst>",t,re.S).group(0)
M=dict(BASE,**{"ppt/theme/theme1.xml":t.replace(L,L.replace('val="solid"','val="dash"')).encode()})
X='<a:xfrm><a:off x="100000" y="100000"/><a:ext cx="3000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>'
st='<p:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="0"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>'
own='<a:ln w="38100">'+red+'</a:ln>'
T("theme lines dashed: styled box loses its style, own colour+width",slide(same+sp(text="",sppr=X+own,style=st),m=M),slide(same+sp(text="",sppr=X+own),m=M),old=True)
