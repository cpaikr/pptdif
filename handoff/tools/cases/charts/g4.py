# blank lines to sign on, before and after
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g1 import *
def P(*lines):
    out=""
    for x in lines:
        u=""
        if isinstance(x,tuple): x,u=x
        out+=f'<a:p><a:r><a:rPr lang="en-US"{u}/><a:t xml:space="preserve">{x}</a:t></a:r></a:p>' if x else '<a:p><a:endParaRPr lang="en-US"/></a:p>'
    return slide(f'<p:sp><p:nvSpPr><p:cNvPr id="2" name="Box"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="100000" y="100000"/><a:ext cx="3000000" cy="1000000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{out}</p:txBody></p:sp>')
U=lambda n,s="sng":(" "*n,f' u="{s}"'); N=lambda n:" "*n; H=lambda n:(" "*n,' u="sng" b="1"')
def q(title,a,b): two(title,P(*a),P(*b),True)
if __name__=="__main__":
    q("a sign line added at the end",["Sign",U(20)],["Sign",U(20),U(20)])
    q("sign line longer",["Sign",U(20),"End"],["Sign",U(30),"End"])
    q("a longer line first, same behind",["Sign",U(20),"End"],["Sign",U(30),U(20),"End"])
    q("blank lines added at top",[U(20),"Name",U(20),"Date"],["","",U(20),"Name",U(20),"Date"])
    q("underline taken off one of two",["Sign",U(20),U(20),"End"],["Sign",U(20),N(20),"End"])
    q("underline taken off the first of two",["Sign",U(20),U(20),"End"],["Sign",N(20),U(20),"End"])
    q("underline put on a blank",["Sign",N(20),"End"],["Sign",U(20),"End"])
    q("underline taken off, length changed",["Sign",U(20),"End"],["Sign",N(25),"End"])
    q("three lines 10,20,30: the 20 deleted",["S",U(10),U(20),U(30),"E"],["S",U(10),U(30),"E"])
    q("three lines 10,20,30: the 10 deleted and 30 double",["S",U(10),U(20),U(30),"E"],["S",U(20),U(30,"dbl"),"E"])
    q("10,20 -> 20,10",["S",U(10),U(20),"E"],["S",U(20),U(10),"E"])
    q("all text lines new between",["Name",U(20),"Date",U(20)],["Titel",U(20),"Ort",U(20)])
    q("a bold one of 20 replaced: 20,20b,30 -> 30,20b",["S",U(20),H(20),U(30),"E"],["S",U(30),H(20),"E"])
    q("text removed above sign line",["Name",U(20),"Date",U(20)],["Name",U(20),U(20)])
    q("text removed, only its line too",["Name",U(20),"Date",U(25),"End"],["Date",U(25),"End"])
    q("line gone, another gets underline",["A",U(10),N(12),"B"],["A",N(10),U(12),"B"])
    q("tab underlined blank",["A",("\t",' u="sng"'),"B"],["A",("\t\t",' u="sng"'),"B"])
