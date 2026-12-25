# one line moved to the end of another box: how often box.withPrevious says what isn't so
import sys,os,itertools,json,collections; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g3 import *
n=collections.Counter(); show=[]
W_=["Plan","Budget","Steel","Build","Survey","Dredge","Close","Paint","Hand over"]
for sizes in itertools.product((1,2,3),repeat=3):
    it=iter(W_); a=[[next(it) for _ in range(k)] for k in sizes]
    for i,j in itertools.permutations(range(3),2):
        if len(a[i])<2: continue
        b=[list(x) for x in a]; b[j].append(b[i].pop())
        pa,pb=save(dg(sa(*flat(*a))),"a.pptx"),save(dg(sa(*flat(*b))),"b.pptx")
        r=json.loads(subprocess.run([NEW,"compare",pa,pb],capture_output=True,env=ENV).stdout)
        n["moves"]+=1; bad=False
        for s_ in r["result"]["slides"]:
            for c_ in s_["changes"]:
                for p in c_.get("properties",[]):
                    if p["name"]!="box.withPrevious": continue
                    for side,boxes in (("base",a),("other",b)):
                        first=[x for k in boxes for x in [True]+[False]*(len(k)-1)][c_[side]["paragraph"]-1]
                        if (p[side]=="1")==first: bad=True
        if bad:
            n["false"]+=1
            if len(show)<3: show.append((a,b))
print(dict(n)); print(show)
