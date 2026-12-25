from r2 import *
A = FIX/"powerpoint-styled.pptx"
p = members(FIX/"powerpoint-saved.pptx")
S2="ppt/slides/slide2.xml"; S3="ppt/slides/slide3.xml"; C="ppt/charts/chart1.xml"
sub(p,S2,"Deck framing started","Deck framing finished in October")
sub(p,S2,'<a:pPr lvl="1"/>','<a:pPr lvl="1" algn="ctr"><a:lnSpc><a:spcPct val="150000"/></a:lnSpc></a:pPr>')
sub(p,S2,'<a:off x="7620000" y="3810000"/>','<a:off x="5620000" y="3210000"/>')
sub(p,S2,'<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>','<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent2"><a:lumMod val="75000"/></a:schemeClr></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="dash"/></a:ln>')
sub(p,S3,"<a:t>120</a:t>","<a:t>140</a:t>"); sub(p,C,"<c:v>4.3</c:v>","<c:v>5.1</c:v>"); sub(p,C,"<c:v>Category 2</c:v>","<c:v>Category Two</c:v>",0)
sub(p,"ppt/slideMasters/slideMaster1.xml",'<a:defRPr sz="4400"','<a:defRPr sz="4000"')
sub(p,"ppt/presentation.xml",'name="Opening"','name="Introduction"')
b=write(HERE/"d"/"sample-b.pptx",p)
print(run("compare",FIX/"powerpoint-saved.pptx",b,"--format","html","-o",HERE/"d"/"sample.html","--force","--no-images")[0])
cmp(FIX/"powerpoint-saved.pptx",b)
