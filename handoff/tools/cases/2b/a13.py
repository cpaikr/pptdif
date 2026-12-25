from c import *
import re,time
# damaged VML, controls and objects around it; HTML and the other formats on odd decks
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),"a6.py")).read().split("O(\"2010 form")[0].replace("from c import *",""))
base=deck(fr(old()))
for n,v in {"empty":"","unclosed":VML[:-9],"not utf8":"\udcff","unquoted":VML.replace('id="_x0000_s1026"','id=_x0000_s1026'),"condition open":"<![if gte mso 9"+VML,"two shapes one id":VML.replace("</xml>",VML[VML.index("<v:shape"):]),"css junk":VML.replace("left:0;","left:NaNpt;top:infpt;width:1e400pt;height:;:;")}.items():
    m=dict(base); m["ppt/drawings/vmlDrawing1.vml"]=v.encode("utf8","surrogateescape"); T("vml "+n,base,m)
def al(*c,n=1): return "<mc:AlternateContent>"+"".join(c)+"</mc:AlternateContent>"
ch=lambda r,x:f'<mc:Choice xmlns:v="urn:v" xmlns:ma="urn:ma" Requires="{r}">{x}</mc:Choice>'; fb=lambda x:f"<mc:Fallback>{x}</mc:Fallback>"
a,b=sp(id=50,name="X",text="Inside a block"),sp(id=50,name="X",text="Inside a changed block")
S("v choice only",al(ch("v",a)),al(ch("v",b)))
S("v choice + empty fallback",al(ch("v",a),fb("")),al(ch("v",b),fb("")))
S("v + empty p14 + fallback",al(ch("v",""),ch("p14",""),fb(a)),al(ch("v",""),ch("p14",""),fb(b)))
S("ma + fallback",al(ch("ma",a),fb(a)),al(ch("ma",a),fb(b)))
S("p14 v (both)",al(ch("p14 v",a),fb(a)),al(ch("p14 v",a),fb(b)))
t=time.time(); deep="".join('<mc:AlternateContent>'+ch("v","")[:-len("</mc:Choice>")] for _ in range(60)); print(len(deep))
nest=lambda x,k: x if k==0 else al(ch("v",nest(x,k-1)),fb(nest("",0)))
S("nested foreign 40",nest(a,40),nest(b,40)); print("%.1fs"%(time.time()-t))
pa,pb=save(deck(fr(new())),"a.pptx"),save(deck(fr(new('<a:srcRect l="10000"/>'))),"b.pptx")
for x in (["--format","html"],["--format","text","--kind","shape"],["--slide","1"],["--align","position"],["--tolerance","0"]):
    r=subprocess.run([NEW,"compare",pa,pb,*x,*(["--no-images"] if "html" in x else [])],capture_output=True,env=ENV); print(x,r.returncode,len(r.stdout),r.stdout.count(b"\n") if "html" not in x else "",r.stderr[:80])
