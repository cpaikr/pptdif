from c import *
import re
theme=[n for n in BASE if re.match(r"ppt/theme/theme\d+\.xml",n)]; 
t=BASE["ppt/theme/theme1.xml"].decode(); L=re.search(r"<a:lnStyleLst>.*?</a:lnStyleLst>",t,re.S).group(0); print(theme,L[:700])
X='<a:xfrm><a:off x="100000" y="100000"/><a:ext cx="3000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
st=lambda i=1,f=0,e=0:f'<p:style><a:lnRef idx="{i}"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="{f}"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="{e}"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></p:style>'
red='<a:solidFill><a:srgbClr val="FF0000"/></a:solidFill>'
ln=lambda w,extra="",dash="solid":f'<a:ln w="{w}" cap="flat" cmpd="{extra or "sng"}" algn="ctr"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="{dash}"/></a:ln>'
def themed(a,b,c): return dict(BASE,**{"ppt/theme/theme1.xml":t.replace(L,"<a:lnStyleLst>"+a+b+c+"</a:lnStyleLst>").encode()})
M=themed(ln(9525),ln(55000,"thickThin"),ln(9525,dash="dash"))
def SM(title,a,b,m=M,**k): T(title,slide(same+a,m=m),slide(same+b,m=m),**k)
b=lambda l="",s="":sp(sppr=X+l,style=s)
own='<a:ln w="38100">'+red+'</a:ln>'
SM("own w+colour, theme line 1 -> 2 (thickThin)",b(own,st(1)),b(own,st(2)),old=True)
SM("own w+colour, theme line 1 -> 3 (dashed)",b(own,st(1)),b(own,st(3)),old=True)
SM("own w+colour, style with dashed line -> no style",b(own,st(3)),b(own),old=True)
SM("own w+colour+solid written over a dashed theme line",b(own,st(3)),b(own.replace(red,red+'<a:prstDash val="solid"/>'),st(3)))
SM("own w+colour+solid written over a solid theme line",b(own,st(1)),b(own.replace(red,red+'<a:prstDash val="solid"/>'),st(1)))
SM("theme width written",b('',st(1)),b('<a:ln w="9525"/>',st(1)))
SM("theme width written, cxn colours",b('<a:ln>'+red+'</a:ln>',st(1)),b('<a:ln w="9525">'+red+'</a:ln>',st(1)))
