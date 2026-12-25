from c import *
OLE="http://schemas.openxmlformats.org/presentationml/2006/ole"
def fr(inner,id=4,name="Obj"): return f'<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="{name}"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="100000" y="100000"/><a:ext cx="2000000" cy="1000000"/></p:xfrm><a:graphic><a:graphicData uri="{OLE}">{inner}</a:graphicData></a:graphic></p:graphicFrame>'
pic=lambda x="",sp='<a:xfrm><a:off x="100000" y="100000"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>',rid="rI":f'<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rid}"/>{x}<a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{sp}</p:spPr></p:pic>'
at='name="Worksheet" r:id="rO" imgW="100" imgH="50" progId="Excel.Sheet.12"'
new=lambda x="",e="<p:embed/>",at=at,**k:f'<mc:AlternateContent><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v"><p:oleObj spid="_x0000_s1026" {at}>{e}</p:oleObj></mc:Choice><mc:Fallback><p:oleObj {at}>{e}{pic(x,**k)}</p:oleObj></mc:Fallback></mc:AlternateContent>'
old=lambda e="<p:embed/>",spid="_x0000_s1026":f'<p:oleObj spid="{spid}" {at}>{e}</p:oleObj>'
VML='<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shape id="_x0000_s1026" type="#_x0000_t75" style="position:absolute;left:0;top:0;width:10pt;height:10pt"><v:imagedata o:relid="rId1" o:title=""/></v:shape></xml>'
def deck(inner,img=b"EMF one",xl=b"workbook",vml=VML,extra=(),**parts):
    r=[("rI","image","../media/o1.emf"),("rO","package","../embeddings/w1.xlsx"),("rV","vmlDrawing","../drawings/vmlDrawing1.vml"),*extra]
    p={"ppt/media/o1.emf":img,"ppt/embeddings/w1.xlsx":xl,"ppt/drawings/vmlDrawing1.vml":vml.encode(),"ppt/drawings/_rels/vmlDrawing1.vml.rels":('<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="'+RT+'image" Target="../media/o1.emf"/></Relationships>').encode()}
    p.update({k:v for k,v in parts.items()}); return slide(same+inner,rels=r,parts=p)
O=lambda title,a,b,**k:T(title,a,b,**k)
O("2010 form vs 2007 form",deck(fr(new())),deck(fr(old())))
O("image",deck(fr(new())),deck(fr(new()),img=b"EMF two"))
O("image 2007",deck(fr(old())),deck(fr(old()),img=b"EMF two"))
O("workbook",deck(fr(new())),deck(fr(new()),xl=b"other"))
O("crop",deck(fr(new())),deck(fr(new('<a:srcRect l="10000"/>'))))
O("icon",deck(fr(new())),deck(fr(new(at=at+' showAsIcon="1"'))))
O("embed->link",deck(fr(new())),deck(fr(new(e='<p:link updateAutomatic="1"/>'))))
O("progId",deck(fr(new())),deck(fr(new(at=at.replace("Excel.Sheet.12","Word.Document.12")))))
O("picture rotated in the object",deck(fr(new())),deck(fr(new(sp='<a:xfrm rot="5400000"><a:off x="100000" y="100000"/><a:ext cx="2000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'))))
O("picture recoloured",deck(fr(new())),deck(fr(new().replace('<a:blip r:embed="rI"/>','<a:blip r:embed="rI"><a:grayscl/></a:blip>'))))
O("picture missing part",deck(fr(new())),{k:v for k,v in deck(fr(new())).items() if k!="ppt/media/o1.emf"})
# controls
cp='<p:pic><p:nvPicPr><p:cNvPr id="0" name="CommandButton1"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rI"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="%d" y="127000"/><a:ext cx="1270000" cy="1270000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>'
def cdeck(x=127000,bin=b"state",ax="{8BD21D10-EC42-11CE-9E0D-00AA006002F3}",name="CommandButton1",n=1):
    one=lambda i:f'<mc:AlternateContent><mc:Choice xmlns:v="urn:schemas-microsoft-com:vml" Requires="v"><p:control spid="102{i}" name="{name}" r:id="rC" imgW="1" imgH="1"/></mc:Choice><mc:Fallback><p:control name="{name}" r:id="rC" imgW="1" imgH="1">{cp%(x*(i+1))}</p:control></mc:Fallback></mc:AlternateContent>'
    m=deck("",extra=(("rC","control","../activeX/activeX1.xml"),))
    m=sub(m,"ppt/slides/slide1.xml","</p:cSld>","<p:controls>"+"".join(one(i) for i in range(n))+"</p:controls></p:cSld>")
    m["ppt/activeX/activeX1.xml"]=f'<ax:ocx xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ax:classid="{ax}" ax:persistence="persistStreamInit" r:id="rId1"/>'.encode()
    m["ppt/activeX/_rels/activeX1.xml.rels"]=b'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary" Target="activeX1.bin"/></Relationships>'
    m["ppt/activeX/activeX1.bin"]=bin; return m
O("control same",cdeck(),cdeck())
O("control moved",cdeck(),cdeck(x=254000))
O("control nudged 1 EMU",cdeck(),cdeck(x=127001))
O("control nudged 0.2pt (tolerance 0.5)",cdeck(),cdeck(x=129540))
O("control state",cdeck(),cdeck(bin=b"other"))
O("control renamed",cdeck(),cdeck(name="Go"))
O("control added first of 2",cdeck(n=1),cdeck(n=2))
