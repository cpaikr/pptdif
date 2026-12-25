import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g2 import *
b=dat(Q,[1,2,3])
ax=lambda c="",v="",at="":f'<cx:axis id="0"><cx:catScaling/>{c}</cx:axis><cx:axis id="1"><cx:valScaling{at}/>{v}</cx:axis>'
ti='<cx:title><cx:tx><cx:txData><cx:v>KRW</cx:v></cx:txData></cx:tx></cx:title>'
two("waterfall -> box plot, axis max and title",cx(b,cser(),ax()),cx(b,cser("boxWhisker"),ax(v=ti,at=' max="9"')))
two("waterfall -> funnel, value axis gone, category axis title",cx(b,cser(),ax()),cx(b,cser("funnel"),f'<cx:axis id="0"><cx:catScaling/>{ti}</cx:axis>'))
two("bar -> waterfall, axis max and title",ch(chart(bar(one))),cx(b,cser(),ax(v=ti,at=' max="9"')))
two("bar with gridlines -> waterfall without",ch(chart(bar(one),AX(val='<c:majorGridlines/>'))),cx(b,cser(),ax()))
two("waterfall layout settings -> bar",cx(b,cser(more='<cx:layoutPr><cx:subtotals><cx:idx val="2"/></cx:subtotals></cx:layoutPr>')),ch(chart(bar(one))))
s_=X
two("PowerPoint's own chart: title taken away as PowerPoint does",ch(chart(bar(one),title=TT("Sales"))),ch(chart(bar(one))))
