import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g1 import *
import re
sys.argv=[sys.argv[0]]
from h1 import cx,dat,cser
b=dat(Q,[1,2,3])
one=[ser(0,"A",Q,[1,2,3])]
def TT(w,extra=''): return f'<c:title><c:tx><c:rich><a:bodyPr/><a:p>{extra}<a:r><a:t>{w}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>'
TA='<c:title><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>'
if __name__=="__main__":
    wf=cx(b,cser())
    two("waterfall self",wf,wf)
    two("waterfall -> bar",wf,ch(chart(bar(one))),True)
    two("waterfall -> funnel",wf,cx(b,cser().replace("waterfall","funnel")),True)
    t("title automatic, axis title words -> linked/none",chart(bar(one),AX(val='<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>KRW</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>')),chart(bar(one),AX(val='<c:title><c:overlay val="0"/></c:title>')),True)
    t("title auto -> own",chart(bar(one),title=TA),chart(bar(one),title=TT("Sales")),True)
    t("title Sales -> title coloured + words",chart(bar(one),title=TT("Sales")),chart(bar(one),title=TT("Revenue",'<a:pPr><a:defRPr sz="2000" b="1"/></a:pPr>')),True)
    t("no title -> automatic",chart(bar(one)),chart(bar(one),title=TA),True)
    t("no title -> title with format",chart(bar(one)),chart(bar(one),title=TT("Revenue",'<a:pPr><a:defRPr sz="2000" b="1"/></a:pPr>')),True)
    t("auto title -> none",chart(bar(one),title=TA),chart(bar(one)),True)
    t("title spaces only -> Sales",chart(bar(one),title=TT(" ")),chart(bar(one),title=TT("Sales")),True)
    t("title 'Sales' -> spaces only",chart(bar(one),title=TT("Sales")),chart(bar(one),title=TT(" ")),True)
    t("title overlay",chart(bar(one),title=TT("Sales")),chart(bar(one),title=TT("Sales").replace('overlay val="0"','overlay val="1"')),True)
    t("number format 0% -> 0",chart(bar(one),AX(val='<c:numFmt formatCode="0%" sourceLinked="0"/>')),chart(bar(one),AX(val='<c:numFmt formatCode="0" sourceLinked="0"/>')),True)
    t("values format 0% -> 0",chart(bar([ser(0,"A",Q,[1,2,3],fmt="0%")])),chart(bar([ser(0,"A",Q,[1,2,3],fmt="0")])),True)
    t("series name 5% -> 5000",chart(bar([ser(0,"5%",Q,[1,2,3])])),chart(bar([ser(0,"5000",Q,[1,2,3])])),True)
    t("title 5% -> 5000",chart(bar(one),title=TT("5%")),chart(bar(one),title=TT("5000")),True)
