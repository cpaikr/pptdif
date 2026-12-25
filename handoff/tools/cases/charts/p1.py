# python-pptx: the same figures as every kind of chart; what is said besides the kind
import os,subprocess,json,itertools,collections,sys
from pptx import Presentation
from pptx.util import Inches
from pptx.chart.data import CategoryChartData,XyChartData,BubbleChartData
from pptx.enum.chart import XL_CHART_TYPE as K
W=os.environ["WORK"]; E=os.environ["EXE"]
kinds="COLUMN_CLUSTERED BAR_STACKED LINE LINE_MARKERS AREA PIE DOUGHNUT RADAR RADAR_FILLED XY_SCATTER XY_SCATTER_SMOOTH BUBBLE".split()
def make(k):
    p=Presentation(); s=p.slides.add_slide(p.slide_layouts[5]); s.shapes.title.text="Sales by quarter"
    if k.startswith("XY"): d=XyChartData(); a=d.add_series("North"); [a.add_data_point(x,y) for x,y in ((1,2),(2,3),(3,5))]
    elif k=="BUBBLE": d=BubbleChartData(); a=d.add_series("North"); [a.add_data_point(x,y,1) for x,y in ((1,2),(2,3),(3,5))]
    else: d=CategoryChartData(); d.categories=["Q1","Q2","Q3"]; d.add_series("North",(2,3,5))
    s.shapes.add_chart(getattr(K,k),Inches(1),Inches(2),Inches(6),Inches(4),d); f=os.path.join(W,f"pp-{k}.pptx"); p.save(f); return f
F={k:make(k) for k in kinds}
for a,b in itertools.combinations(kinds,2):
    j=json.loads(subprocess.run([E,"compare",F[a],F[b],"--limit","0"],capture_output=True).stdout)
    out=[]
    for s in j["result"]["slides"]:
        for c in s["changes"]:
            out+=[("" if c["status"]=="changed" else c["status"]+" ")+p["name"]+(f"={p['base']}>{p['other']}")[:60] for p in c.get("properties",[]) if p["name"] not in ("kinds","workbook","categories","categories.numberFormat")] or ([] if c.get("properties") else [c["kind"]+" "+c["status"]])
    print(f"{a} > {b}: "+"; ".join(out))
