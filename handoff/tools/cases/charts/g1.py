import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import c
from c import *
import h
def body2(pa,pb,exe=NEW,n=300):
    c_,o=run(pa,pb,exe=exe); ls=[l.split("\t") for l in o.split("\n")[1:] if l.strip() and 'table pair' not in l]
    if c_: return f"rc{c_} {o[:n]}"
    return ("\n        ".join((l[1]+" "+l[2]+" | "+" | ".join(l[4:]))[:n] for l in ls) or "NOTHING")
h.body=body2
s=[ser(i,n,Q,v) for i,(n,v) in enumerate([("A",[1,2,3]),("B",[4,5,6]),("C",[7,8,9])])]
L='<c:dLbls><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>'
S2=AX(ids=(3,4),cd='1',vp='r')
if __name__=="__main__":
    B=chart(bar(s))
    t("C becomes line; the new line plot shows labels (plot level)",B,chart(bar(s[:2])+line_(s[2:],more=L)),True)
    t("C onto secondary axis, that plot stacked + labels",B,chart(bar(s[:2])+bar(s[2:],(3,4),grp="stacked",more=L),AX()+S2),True)
    t("combined: the line plot (with labels) goes back to bars",chart(bar(s[:2])+line_(s[2:],more=L)),B,True)
    t("swap plots of a combined chart: bar prim/line sec -> line prim/bar sec, gap of the bars",chart(bar(s[:2],more='<c:gapWidth val="150"/>')+line_(s[2:],(3,4)),AX()+S2),chart(line_(s[2:])+bar(s[:2],(3,4),more='<c:gapWidth val="50"/>'),AX()+S2),True)
    t("same, gap set on the line-first side",chart(line_(s[2:],more=L)+bar(s[:2],(3,4),more='<c:gapWidth val="150"/>'),AX()+S2),chart(bar(s[:2],more='<c:gapWidth val="50"/>')+line_(s[2:],(3,4)),AX()+S2),True)
    t("axis settings follow: bars' axis 0..100 stays with the bars when they go secondary",chart(bar(s[:2])+line_(s[2:],(3,4)),AX(val='<c:max val="100"/>')+S2),chart(line_(s[2:])+bar(s[:2],(3,4)),AX()+AX(ids=(3,4),cd='1',vp='r',val='<c:max val="100"/>')),True)
    t("same chart, plots written in the other order (another program)",chart(bar(s[:2])+line_(s[2:],(3,4)),AX()+S2),chart(line_(s[2:],(3,4))+bar(s[:2]),AX()+S2),True)
    t("two bar plots: which is stacked is swapped",chart(bar(s[:2],grp="stacked",more='<c:overlap val="100"/>')+bar(s[2:],(3,4)),AX()+S2),chart(bar(s[:2])+bar(s[2:],(3,4),grp="stacked",more='<c:overlap val="100"/>'),AX()+S2),True)
