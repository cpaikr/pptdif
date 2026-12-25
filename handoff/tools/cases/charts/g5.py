# costs: the earlier numbers, smaller, and new shapes of input
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
arg=sys.argv[1]; sys.argv=[sys.argv[0]]
from g3 import *; from g4 import P,U,N
from h1 import go,cx,dat,cser
if arg=="1":
    b=dat(Q,[1,2,3])
    for n in (20000,80000): go(f"{n} axisId",cx(b,cser(more='<cx:axisId val="1"/>'*n)))
    ml='<c:cat><c:multiLvlStrRef><c:f>A</c:f><c:multiLvlStrCache><c:ptCount val="4000"/><c:lvl>%s</c:lvl><c:lvl><c:pt idx="0"><c:v>%s</c:v></c:pt></c:lvl></c:multiLvlStrCache></c:multiLvlStrRef></c:cat>'%(pts(["a"]*4000),"x"*100000)
    go("100 KB outer label at 4000 points",ch(chart(bar([ser(0,"N",None,[1],cat=ml)]))))
    go("100 KB id, unused data",cx(b+dat(Q,[1]*4000,i="7"*100000,attr=' formatCode="0"'),cser()))
    go("3000 series on one point of 100 KB",cx(dat(["x"*100000],[1]),"".join(cser() for _ in range(3000))))
    go("40000 kinds",cx(b,"".join(f'<cx:series layoutId="k{i}"/>' for i in range(40000))),cx(b,"".join(f'<cx:series layoutId="k{40000-i}"/>' for i in range(40000))))
if arg=="2":
    n=20000
    go(f"{n} sign lines, one side underlined other length",P("S",*[U(5)]*n,"E"),P("S",*[N(7)]*n,"E"))
    go(f"{n} sign lines vs blank unseen",P("S",*[U(5)]*n,"E"),P("S",*[N(5)]*n,"E"))
    go(f"{n} sign lines vs half",P("S",*[U(1+i%7) for i in range(n)],"E"),P("S",*[U(1+i%5) for i in range(n//2)],"E"))
    U5=[(" "*5)]
    big=lambda k,u:pt(1,sp="<dgm:spPr/>").replace('<a:p><a:endParaRPr lang="en-US"/></a:p>',(f'<a:p><a:r><a:rPr{u}/><a:t>     </a:t></a:r></a:p>')*k)
    K=[(0,1,0)]
    go(f"{n} underlined blanks in one box vs an empty box",dg(sa([big(n,' u="sng"')],K)),dg(sa([pt(1)],K)))
    go(f"{n} blanks then a new text in one box",dg(sa([big(n,' u="sng"').replace("</dgm:t>","<a:p><a:r><a:t>Zed</a:t></a:r></a:p></dgm:t>")],K)),dg(sa([pt(1)],K)))
if arg=="3":
    n=20000
    A=flat(*[None]*n); B=flat(*[f"Box {i}" for i in range(n)])
    go(f"{n} empties all filled",dg(sa(*A)),dg(sa(*B)))
    go(f"{n} empties vs half",dg(sa(*A)),dg(sa(*flat(*[None]*(n//2)))))
    go(f"{n} lines in a box split",dg(sa(*flat([f"L {i}" for i in range(n)]))),dg(sa(*flat(*[f"L {i}" for i in range(n)]))))
if arg=="4":
    n=2000
    go("2000 bar plots each side, kinds alternating",ch(chart("".join((bar if i%2 else line_)([]) for i in range(n)))),ch(chart("".join((line_ if i%2 else bar)([]) for i in range(n)))))
    go("20000 plots",ch(chart("".join(bar([],more='<c:gapWidth val="5"/>') for i in range(20000)))),ch(chart("".join(bar([]) for i in range(20000)))))
    go("5000 series renamed",ch(chart(bar([ser(i,f"S{i}",["a"],[i]) for i in range(5000)]))),ch(chart(bar([ser(i,f"T{i}",["a"],[i]) for i in range(5000)]))))
