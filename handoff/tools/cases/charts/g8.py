import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g7 import *
import json
t("line -> scatter with straight lines (nothing but the kind)",chart(line_(s2)),chart(scatter([xy(0,"A",Q,[1,2,3]),xy(1,"B",Q,[4,5,6])]),sax),True)
t("scatter -> line",chart(scatter([xy(0,"A",Q,[1,2,3]),xy(1,"B",Q,[4,5,6])]),sax),chart(line_(s2)),True)
rad=f'<c:radarChart><c:radarStyle val="marker"/><c:varyColors val="0"/>{R2(s2)}<c:axId val="1"/><c:axId val="2"/></c:radarChart>'
t("line -> radar",chart(line_(s2)),chart(rad),True)
t("bar+line -> line+scatter?",chart(bar(s2[:1])+line_(s2[1:])),chart(line_(s2)),True)
# 4 series: two go to the secondary axis and get stacked
s4=[ser(i,n,Q,v) for i,(n,v) in enumerate([("A",[1,2,3]),("B",[4,5,6]),("C",[7,8,9]),("D",[2,2,2])])]
sec=AX()+S2
t("C and D go to the secondary axis, clustered",chart(bar(s4)),chart(bar(s4[:2])+bar(s4[2:],(3,4)),sec),True)
t("C and D go to the secondary axis, stacked to 100 %",chart(bar(s4)),chart(bar(s4[:2])+bar(s4[2:],(3,4),grp="percentStacked",more='<c:overlap val="100"/>'),sec),True)
t("C and D become stacked lines with labels",chart(bar(s4)),chart(bar(s4[:2])+line_(s4[2:],grp="stacked",more=L)),True)
