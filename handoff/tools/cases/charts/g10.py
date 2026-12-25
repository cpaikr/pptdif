# lines that change their box; copies of a diagram on one slide; layouts; connectors; loose ends
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g9 import *
from g3 import f
f("last line of box 1 goes under the one line of box 2",[["Plan","Budget"],["Build"],["Close"]],[["Plan"],["Build","Budget"],["Close"]],True)
f("last line of box 2 goes up under the one line of box 1",[["Plan"],["Build","Budget"],["Close"]],[["Plan","Budget"],["Build"],["Close"]])
f("a line goes over the next box, which has two lines",[["Plan","Budget"],["Build","Steel"]],[["Plan"],["Build","Steel","Budget"]])
f("new line put before Beta in its own box vs in Alpha's box",["Alpha","Beta"],["Alpha",["New","Beta"]])
f("  as opposed to",["Alpha","Beta"],[["Alpha","New"],"Beta"])
f("  as opposed to a box of its own",["Alpha","Beta"],["Alpha","New","Beta"])
two("  the three against one another",dg(sa(*flat("Alpha",["New","Beta"]))),dg(sa(*flat("Alpha","New","Beta"))))
# two diagrams on a slide: the copy
fr=SAVED["ppt/slides/slide4.xml"].decode(); g_=re.search(r"<p:graphicFrame>.*?</p:graphicFrame>",fr,re.S)[0]
def dup(*b,first=None):
    m=dg(sa(*flat(*(first or b)))); rel="ppt/slides/_rels/slide4.xml.rels"
    dm=re.search(r'r:dm="(\w+)"',g_)[1]
    cp=g_.replace(f'r:dm="{dm}"','r:dm="rId77"'); cp=re.sub(r'<p:cNvPr id="\d+" name="[^"]*"','<p:cNvPr id="44" name="Diagram 43"',cp,count=1); cp=re.sub(r'<a:off x="(\d+)"','<a:off x="99999"',cp,count=1)
    m["ppt/slides/slide4.xml"]=fr.replace(g_,g_+cp).encode()
    t_=m[rel].decode(); ty=re.search(r'Type="([^"]*diagramData)"',t_)[1]
    m[rel]=t_.replace("</Relationships>",f'<Relationship Id="rId77" Type="{ty}" Target="../diagrams/data7.xml"/></Relationships>').encode()
    m["ppt/diagrams/data7.xml"]=sa(*flat(*b)).encode()
    m["[Content_Types].xml"]=m["[Content_Types].xml"].replace(b"</Types>",b'<Override PartName="/ppt/diagrams/data7.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.diagramData+xml"/></Types>')
    return m
b=("Alpha","Beta",None)
two("diagram copied within the slide",dg(sa(*flat(*b))),dup(*b))
two("copied, and the copy's Beta reworded and red",dg(sa(*flat(*b))),dup("Alpha",("Beta changed",RED),None,first=b))
two("two copies: the second's empty box filled",dup(*b),dup("Alpha","Beta","Gamma",first=b))
