# what the report says
import sys,os,json,re; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g7 import *; from g3 import flat,RED,G,BL
def html(title,ma,mb):
    pa,pb=save(ma,"a.pptx"),save(mb,"b.pptx"); o=os.path.join(WORK,"r.html")
    r=subprocess.run([NEW,"compare",pa,pb,"--format","html","--no-images","--force","-o",o],capture_output=True,env=ENV)
    x=open(o,encoding="utf8").read()
    print("*",title)
    dec=json.JSONDecoder(); 
    for m in re.finditer(r'<script[^>]*type="application/json"[^>]*>(.*?)</script>',x,re.S):
        data=json.loads(m[1].replace("<\\/","</"))
        for d in (data if isinstance(data,list) else data.get("differences",data.get("d",[]))):
            print("    ",d.get("kind"),d.get("label"),"| fmt" if d.get("format") else "|",(d.get("base") or {}).get("text"),"->",(d.get("other") or {}).get("text"),"|",d.get("props"),"| merged",json.dumps(d.get("merged"),ensure_ascii=False)[:150])
    return x
if __name__=="__main__":
    C_=lambda x:ch(x)
    x=html("title own -> automatic",ch(chart(bar(one),title=TT("Sales"))),ch(chart(bar(one),title=TA)))
    if x.count("application/json")==0: print(re.findall(r"<script[^>]*>",x)[:6])
    html("title removed",ch(chart(bar(one),title=TT("Sales"))),ch(chart(bar(one))))
    html("plots swapped",ch(chart(line_(s[2:],more=L)+bar(s[:2],(3,4),more='<c:gapWidth val="150"/>'),AX()+S2)),ch(chart(bar(s[:2],more='<c:gapWidth val="50"/>')+line_(s[2:],(3,4)),AX()+S2)))
    html("one series added",ch(chart(bar(s[:2]))),ch(chart(bar(s))))
    html("line -> scatter",ch(chart(line_(s2))),ch(chart(scatter([xy(0,"A",Q,[1,2,3]),xy(1,"B",Q,[4,5,6])]),sax)))
    D_=lambda *b:dg(sa(*flat(*b)))
    html("two boxes merged",D_("Alpha","Beta"),D_(["Alpha","Beta"]))
    html("empty filled + coloured, one added",D_(None,"Beta"),D_(("Alpha",RED),"Beta",None))
    html("empty coloured",D_(None,"Beta"),D_((None,RED),"Beta"))
    html("empty removed",D_("Alpha",None,"Beta"),D_("Alpha","Beta"))
