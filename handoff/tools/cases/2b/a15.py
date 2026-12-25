from c import *
import re,time
m1=sp(id=21,name="M1",text="First member words",x=200000,y=200000)
S("group child frame 1 EMU off",grp(m1),grp(m1,cho=(1,0)),old=True)
S("group child frame 0.3 pt off",grp(m1),grp(m1,cho=(3810,0)))
s=BASE; L="ppt/slideLayouts/slideLayout2.xml"; sl="ppt/slides/slide1.xml"; at='<a:xfrm><a:off x="838200" y="365125"/><a:ext cx="10515600" cy="1325563"/></a:xfrm>'
T("the master's position written on the slide",s,sub(s,sl,"<p:spPr/>",f"<p:spPr>{at}</p:spPr>") if b"<p:spPr/>" in s[sl] else s)
T("a position of its own on the slide",s,sub(s,sl,"<p:spPr/>",f'<p:spPr>{at.replace("838200","999999")}</p:spPr>') if b"<p:spPr/>" in s[sl] else s)
def timed(t,a,b,lim=12):
    pa,pb=save(a,"a.pptx"),save(b,"b.pptx")
    for w,e in (("after",NEW),("before",OLD)):
        q=time.time()
        try: r=subprocess.run(["/usr/bin/time","-l",e,"compare",pa,pb,"--format","text"],capture_output=True,env=ENV,timeout=lim); o=f"rc{r.returncode} {int(re.search(rb'(\d+)  maximum resident',r.stderr).group(1))>>20} MB, {len(r.stdout)} bytes out"
        except subprocess.TimeoutExpired: o="over the limit"
        print(f"  {t}: {os.path.getsize(pb)>>10} KB, {w} {time.time()-q:.1f}s {o}")
# one diagram and one chart that 300 frames name
d=[n for n in SAVED if n.startswith("ppt/slides/slide") and b"relIds" in SAVED[n]][0]; t=SAVED[d].decode(); f=re.search(r"<p:graphicFrame>(?:(?!</p:graphicFrame>).)*relIds.*?</p:graphicFrame>",t,re.S).group(0)
big=dict(SAVED); k="ppt/diagrams/layout1.xml"; big[k]=SAVED[k].replace(b"</dgm:layoutDef>",b"<dgm:extLst>"+b"<a:ext uri='x'><a:x v='1'/></a:ext>"*20000+b"</dgm:extLst></dgm:layoutDef>")
many=lambda n,x="":sub(big,d,f,"".join(f.replace('name="',f'name="{i}{x}',1) for i in range(n)))
timed("300 frames, one diagram",many(300),many(300,"n"))
# a theme override of 3,000 settings that 150 slides name
P="ppt/presentation.xml"; ids=[int(x) for x in re.findall(r'<p:sldId id="(\d+)"',BASE[P].decode())]
def slides(n,k,c):
    m=dict(BASE); e="".join(f'<Relationship Id="rIdQ{i}" Type="{RT}slide" Target="slides/slide{100+i}.xml"/>' for i in range(n))
    m["ppt/_rels/presentation.xml.rels"]=m["ppt/_rels/presentation.xml.rels"].replace(b"</Relationships>",e.encode()+b"</Relationships>")
    m[P]=m[P].replace(b"</p:sldIdLst>","".join(f'<p:sldId id="{max(ids)+1+i}" r:id="rIdQ{i}"/>' for i in range(n)).encode()+b"</p:sldIdLst>")
    m["[Content_Types].xml"]=m["[Content_Types].xml"].replace(b"</Types>","".join(f'<Override PartName="/ppt/slides/slide{100+i}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>' for i in range(n)).encode()+b"</Types>")
    r=m["ppt/slides/_rels/slide1.xml.rels"].replace(b"</Relationships>",f'<Relationship Id="rT" Type="{RT}themeOverride" Target="../theme/themeOverride1.xml"/></Relationships>'.encode())
    for i in range(n): m[f"ppt/slides/slide{100+i}.xml"]=slide(sp(text=f"Slide number {i} of the deck {c}"))["ppt/slides/slide1.xml"]; m[f"ppt/slides/_rels/slide{100+i}.xml.rels"]=r
    m["ppt/theme/themeOverride1.xml"]=('<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">'+"".join(f'<a:x{j} v="{c}"/>' for j in range(k))+"</a:themeOverride>").encode(); return m
timed("150 slides, one override of 3,000 settings",slides(150,3000,1),slides(150,3000,2))
