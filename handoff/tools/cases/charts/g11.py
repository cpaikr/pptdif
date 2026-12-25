# whose numbering plot[2] follows
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from g7 import *
for g in (50,60,70,80,90):
    t(f"bars primary -> bars secondary, gap 150 -> {g}",chart(bar(s[:2],more='<c:gapWidth val="150"/>')+line_(s[2:],(3,4)),AX()+S2),chart(line_(s[2:])+bar(s[:2],(3,4),more=f'<c:gapWidth val="{g}"/>'),AX()+S2))
