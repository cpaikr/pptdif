import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
sys.argv=[sys.argv[0]]
from g1 import *; from h1 import go,cx,dat,cser
OLDX=OLD
for n in (1000,3000):
    ml='<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache><c:ptCount val="%d"/><c:lvl>%s</c:lvl><c:lvl><c:pt idx="0"><c:v>%s</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat>'%(n,pts(["a"]*n),"x"*100000)
    x=ch(chart(bar([ser(0,"N",None,[1],cat=ml)])))
    go(f"100 KB outer label at {n} points",x); go("   before",x,exe=OLDX)
n=3000
x=cx(dat(["x"*100000],[1]),"".join(cser(name=f"s{i}") for i in range(n)))
go("3000 series on one label of 100 KB",x); go("   before",x,exe=OLDX)
y=cx(dat(["x"*100000]+["y"],[1]),"".join(cser(name=f"s{i}") for i in range(n)))
go("3000 series, label added (compare)",x,y); go("   before",x,y,exe=OLDX)
