import sys,os
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from h import *
# table cells: defaults written out where nothing gives anything else
def t(title,a,b): two(title,slide(tbl(a,pr=P)),slide(tbl(b,pr=P)),old=True)
for P in ('<a:tblPr/>','<a:tblPr><a:tableStyleId>{5940675A-B579-460E-94D1-54222C63F5DA}</a:tableStyleId></a:tblPr>'):
    print("==",P[:40])
    R=lambda r:[[tc("Name"),tc("Value")],[tc("Alpha",rpr=r),tc("12")]]
    t("cell b=0 written",R('<a:rPr/>'),R('<a:rPr b="0"/>'))
    t("cell i=0",R('<a:rPr/>'),R('<a:rPr i="0"/>'))
    t("cell u=none strike",R('<a:rPr/>'),R('<a:rPr u="none" strike="noStrike" cap="none"/>'))
    C=lambda p:[[tc("Name"),tc("Value")],[tc("Alpha",pr=p),tc("12")]]
    t("cell noFill",C('<a:tcPr/>'),C('<a:tcPr><a:noFill/></a:tcPr>'))
    t("cell margins",C('<a:tcPr/>'),C('<a:tcPr marL="91440" anchor="t"/>'))
    L=lambda p:[[tc("Name"),tc("Value")],[tc("Alpha",ppr=p),tc("12")]]
    t("cell algn=l",L(''),L('<a:pPr algn="l"/>'))
    t("cell marL",L(''),L('<a:pPr marL="0" indent="0"><a:buNone/></a:pPr>'))
    t("cell gridSpan=1",[[tc("Name"),tc("Value")],[tc("Alpha"),tc("12")]],[[tc("Name",at=' gridSpan="1" rowSpan="1" hMerge="0"'),tc("Value")],[tc("Alpha"),tc("12")]])
P='<a:tblPr/>'
g=lambda i,at="":[[tc("Name",at=i),tc("Value",at=at)],[tc("Alpha"),tc("12")]]
t("merge right",g(''),g(' gridSpan="2"',' hMerge="1"'))
t("wrong span",g(''),g(' gridSpan="2"'))
t("bodyPr of a cell",[[tc("N"),tc("V")]],[[tc("N",body='<a:bodyPr wrap="none"/>'),tc("V")]])
