from c import *
x=lambda e:sp(cnv=f'<a:extLst><a:ext uri="{{E9DE012E-A134-456F-84FE-255F9AAD75C6}}">{e}</a:ext></a:extLst>')
S("predDERef added",sp(),x('<a16:predDERef pred="{0A1B2C3D-0000-4000-8000-000000000001}"/>'),old=True)
S("predDERef other id",x('<a16:predDERef pred="{0A1B2C3D-0000-4000-8000-000000000002}"/>'),x('<a16:predDERef pred="{0A1B2C3D-0000-4000-8000-000000000001}"/>'))
nv=lambda e:sp(ph=f'<p:extLst><p:ext uri="{{386F3935-93C4-4BCD-93E2-E3B085C9AB24}}">{e}</p:ext></p:extLst>')
S("designElem",sp(),nv('<p16:designElem xmlns:p16="http://schemas.microsoft.com/office/powerpoint/2015/main" val="1"/>'))
# the same layout position written on the slide; a slide on another layout
import re
s=BASE; sl="ppt/slides/slide1.xml"; L="ppt/slideLayouts/"+re.search(r'slideLayouts/(slideLayout\d+\.xml)',s["ppt/slides/_rels/slide1.xml.rels"].decode()).group(1)
lt=s[L].decode(); st=s[sl].decode(); ph=re.search(r'<p:ph type="(ctrTitle|title)"[^>]*/>',st); print(L,ph and ph.group(0))
m=re.search(r'type="(?:ctrTitle|title)"[^>]*/>.*?(<a:xfrm>.*?</a:xfrm>)',lt,re.S); print(m and m.group(1))
if ph and m and "<p:spPr/>" in st: T("layout's position written on the slide",s,sub(s,sl,"<p:spPr/>",f"<p:spPr>{m.group(1)}</p:spPr>"))
# control: 2007 form against 2010 form
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),"a6.py")).read().split("O(\"2010 form")[0].replace("from c import *",""))
src=open(os.path.join(os.path.dirname(os.path.abspath(__file__)),"a6.py")).read(); exec(src[src.index("cp='<p:pic>"):src.index('O("control same"')])
new7=cdeck(); o7=dict(new7); t=o7["ppt/slides/slide1.xml"].decode()
o7["ppt/slides/slide1.xml"]=re.sub(r"<p:controls>.*</p:controls>",'<p:controls><p:control spid="1027" name="CommandButton1" r:id="rC" imgW="1" imgH="1"/></p:controls>',t,flags=re.S).encode()
o7["ppt/drawings/vmlDrawing1.vml"]=VML.replace("</xml>",'<v:shape id="CommandButton1" o:spid="_x0000_s1027" type="#t" style="position:absolute;left:10pt;top:10pt;width:100pt;height:100pt"><v:imagedata o:relid="rId1" o:title=""/></v:shape></xml>').encode()
T("control in the 2007 form",new7,o7)
