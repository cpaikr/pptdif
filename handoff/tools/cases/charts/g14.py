# merged boxes beside another change: is it on the opened page?
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g9 import *
A=("Alpha","Beta","Gamma"); a,b=dg(sa(*flat(*A))),dg(sa(*flat(["Alpha","Beta"],"Gamma new")))
x=html("two boxes merged and a word changed",a,b)
for m in re.findall(r'<p class="para[^>]*>[^<]*(?:<[^p/][^>]*>[^<]*</[^p][^>]*>[^<]*)*</p>',x):
    if any(w in m for w in ("Alpha","Beta","Gamma")): print("   ",m[:260])
print(re.findall(r'<label title="[^"]*"><input[^>]*>[^<]*',x))
