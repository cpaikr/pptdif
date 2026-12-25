import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g1 import *
col=lambda c:f'<dgm:spPr><a:solidFill><a:srgbClr val="{c}"/></a:solidFill></dgm:spPr>'
G,BL=col("00FF00"),col("0000FF")
def flat(*b):
    """boxes: str, (str|list of lines, sp) or None"""
    P=[];K=[]
    for i,x in enumerate(b):
        s="<dgm:spPr/>"
        if isinstance(x,tuple): x,s=x
        if x is None: P.append(pt(i+1,sp=s))
        elif isinstance(x,list): P.append(pt(i+1,paras=[(y,0) if isinstance(y,str) else y for y in x],sp=s))
        else: P.append(pt(i+1,x,sp=s))
        K.append((0,i+1,i))
    return P,K
def f(title,a,b,old=False): d(title,flat(*a),flat(*b),old)
if __name__=="__main__":
    f("fill 1st of five",[None]*5,["Alpha"]+[None]*4)
    f("fill 2nd",["Alpha"]+[None]*4,["Alpha","Beta"]+[None]*3)
    f("fill 4th of five",["Alpha"]+[None]*4,["Alpha",None,None,"Delta",None])
    f("fill three of five",[None]*5,["Alpha","Beta","Gamma",None,None])
    f("fill 1st with two lines",[None]*3,[["Alpha","More"],None,None])
    f("fill all & one more",[None]*3,["Alpha","Beta","Gamma","Delta"])
    f("coloured empties red,none,blue: middle filled",[(None,RED),None,(None,BL)],[(None,RED),"Mid",(None,BL)])
    f("coloured empties red,green,blue: all filled",[(None,RED),(None,G),(None,BL)],[("Alpha",RED),("Beta",G),("Gamma",BL)])
    f("red,green,blue empties: green deleted",[(None,RED),(None,G),(None,BL)],[(None,RED),(None,BL)])
    f("Alpha red | Beta: Alpha emptied and Beta red",[("Alpha",RED),"Beta"],[(None,RED),("Beta",RED)])
    f("delete box in the middle",["Alpha","Beta","Gamma"],["Alpha","Gamma"])
    f("delete coloured middle",[("Alpha",RED),("Beta",G),("Gamma",BL)],[("Alpha",RED),("Gamma",BL)])
    f("merge while first box's text is rewritten",["Alpha plan","Beta plan"],[["Totally new words","Beta plan"]])
    f("split 3 lines in 3 boxes",[["Alpha","Beta","Gamma"]],["Alpha","Beta","Gamma"])
    f("merge three",["Alpha","Beta","Gamma"],[["Alpha","Beta","Gamma"]])
    f("line to box of its own, second place after others",[["Alpha","Sub"],"Beta"],["Alpha","Sub","Beta"])
    f("line Sub goes from box 1 to box 2 start",[["Alpha","Sub"],"Beta"],["Alpha",["Sub","Beta"]])
    f("line Sub goes from box 1 to box 2 end",[["Alpha","Sub"],"Beta"],["Alpha",["Beta","Sub"]])
    f("line Sub goes from box 1 end to box 3 end",[["Alpha","Sub"],["Beta","Bsub"],["Gamma","Gsub"]],["Alpha",["Beta","Bsub"],["Gamma","Gsub","Sub"]])
    f("line Sub from first to third in the middle",[["Alpha","Sub"],["Beta","Bsub"],["Gamma","Gsub"]],["Alpha",["Beta","Bsub"],["Gamma","Sub","Gsub"]])
    f("two boxes exchange second lines",[["Alpha","A2"],["Beta","B2"]],[["Alpha","B2"],["Beta","A2"]])
    f("boxes swapped whole",[["Alpha","A2"],["Beta","B2"]],[["Beta","B2"],["Alpha","A2"]])
    f("first line of box replaced by a new box",[["Alpha","Sub"],"Beta"],["Alpha",["New head","Sub"],"Beta"])
    f("same words: A,A / A,A in one",["Same","Same"],[["Same","Same"]])
    f("empty box deleted, line moved: [A][ ][B] -> [A,B]",["Alpha",None,"Beta"],[["Alpha","Beta"]])
    f("red box split: second box green",[(["Alpha","Beta"],RED)],[("Alpha",RED),("Beta",G)])
    f("red + green merged to red",[("Alpha",RED),("Beta",G)],[(["Alpha","Beta"],RED)])
    f("red box: all lines rewritten, turned green",["Intro",(["Alpha one","Beta two"],RED),"End"],["Intro",(["Xray three","Yoke four"],G),"End"])
    f("red box: text rewritten, green",["Intro",("Alpha one",RED),"End"],["Intro",("Xray three",G),"End"])
    f("boxes both rewritten and coloured",[("Alpha one",RED),("Beta two",RED)],[("Xray three",G),("Yoke four",G)])
