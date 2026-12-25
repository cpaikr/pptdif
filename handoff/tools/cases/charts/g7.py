import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g2 import *
R2="".join
s2=[ser(0,"A",Q,[1,2,3]),ser(1,"B",Q,[4,5,6])]
def ax(kind,ids,more="",d="0",p="b",pre=""): return f'<c:{kind}><c:axId val="{ids[0]}"/><c:scaling><c:orientation val="minMax"/>{pre}</c:scaling><c:delete val="{d}"/><c:axPos val="{p}"/>{more}<c:crossAx val="{ids[1]}"/></c:{kind}>'
xy=lambda i,n,x,y,b="":f'<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{n}</c:v></c:tx><c:xVal><c:numRef><c:f>a</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{len(x)}"/>{pts(x)}</c:numCache></c:numRef></c:xVal><c:yVal><c:numRef><c:f>b</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{len(y)}"/>{pts(y)}</c:numCache></c:numRef></c:yVal>{b}</c:ser>'
scatter=lambda ss,st="lineMarker":f'<c:scatterChart><c:scatterStyle val="{st}"/><c:varyColors val="0"/>{R2(ss)}<c:axId val="1"/><c:axId val="2"/></c:scatterChart>'
sax=ax("valAx",(1,2))+ax("valAx",(2,1),p="l")
if __name__=="__main__":
    t("line -> scatter, X axis max fixed",chart(line_(s2)),chart(scatter([xy(0,"A",[1,2,3],[1,2,3]),xy(1,"B",[1,2,3],[4,5,6])]),ax("valAx",(1,2),pre='<c:max val="9"/>')+ax("valAx",(2,1),p="l")),True)
    t("category -> date axis, major unit 3 months, step of labels gone",chart(line_(s2),ax("catAx",(1,2),'<c:tickLblSkip val="4"/>')+ax("valAx",(2,1),p="l")),chart(line_(s2),ax("dateAx",(1,2),'<c:baseTimeUnit val="months"/><c:majorUnit val="3"/><c:majorTimeUnit val="months"/>')+ax("valAx",(2,1),p="l")),True)
    t("bar -> line, category axis put on top",chart(bar(s2)),chart(line_(s2),AX(cp="t")),True)
    t("column -> bar (lying), value axis put on the other side",chart(bar(s2)),chart(bar(s2,dirn="bar"),AX(cp="l",vp="t")),True)
    t("bar -> stacked lying bar",chart(bar(s2)),chart(bar(s2,dirn="bar",grp="stacked",more='<c:overlap val="100"/>'),AX(cp="l",vp="b")),True)
    t("line -> area; marker/smooth",chart(line_([ser(0,"A",Q,[1,2,3],after='<c:smooth val="0"/>')])),chart(f'<c:areaChart><c:grouping val="standard"/>{ser(0,"A",Q,[1,2,3])}<c:axId val="1"/><c:axId val="2"/></c:areaChart>'),True)
    t("line -> stacked area",chart(line_(s2)),chart(f'<c:areaChart><c:grouping val="stacked"/>{R2(s2)}<c:axId val="1"/><c:axId val="2"/></c:areaChart>'),True)
    t("stacked bar -> pie (stacking follows)",chart(bar(s2,grp="stacked")),chart(f'<c:pieChart><c:varyColors val="1"/>{s2[0]}</c:pieChart>',axes=''),True)
    t("table under the chart -> pie",chart(bar(s2),AX()+'<c:dTable><c:showKeys val="1"/></c:dTable>'),chart(f'<c:pieChart><c:varyColors val="1"/>{s2[0]}</c:pieChart>',axes=''),True)
    t("bar -> bar+line, both labelled per series",chart(bar(s2)),chart(bar(s2[:1])+line_([ser(1,"B",Q,[4,5,6],extra='<c:marker><c:symbol val="none"/></c:marker>'+L)])),True)
    t("gridlines of value axis gone with line, minor added",chart(bar(s2),AX(val='<c:majorGridlines/>')),chart(line_(s2),AX(val='<c:minorGridlines/>')),True)
    t("deck saved w/o val: overlay/autoTitleDeleted defaults",chart(bar(s2),title=TT("X")),chart(bar(s2),title=TT("X").replace('<c:overlay val="0"/>','').replace('<c:autoTitleDeleted val="0"/>','')),True)
    t("python-pptx: dispBlanksAs/plotVisOnly left out",chart(bar(s2),after='<c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/>'),chart(bar(s2),after=''),True)
