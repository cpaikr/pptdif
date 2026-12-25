"""What `pptdif inspect` and `pptdif text` read against python-pptx, deck by deck:
text frames, table cells with their merges, charts with every series' name,
categories, and values, notes, ids, layouts, hidden.
  target/venv/bin/python -I parity2.py EXE OUT.json LIST PART/PARTS
LIST holds one path a line. Prints what differs as counts; OUT.json has where."""
import collections, json, math, os, subprocess, sys
from pptx import Presentation
from pptx.oxml.ns import qn
exe, out, listing, part = sys.argv[1:5]
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"
k, n = map(int, part.split("/"))
decks = [d for i, d in enumerate(open(listing).read().split("\n")) if d and i % n == k]
C = "{http://schemas.openxmlformats.org/drawingml/2006/chart}"
def text_of(p): return p.text.replace("\v", "\n")
def chart_of(frame):
    space, rows = frame.chart._chartSpace, []
    for ser in space.iter(C + "ser"):
        def points(tag):
            for name in tag:
                node = ser.find(C + name)
                if node is None: continue
                caches = [c for c in node.iter(C + "numCache", C + "strCache", C + "numLit", C + "strLit", C + "multiLvlStrCache")]
                if not caches: return []
                cache = caches[0]
                count = cache.find(C + "ptCount")
                size = int(count.get("val")) if count is not None else 0
                levels = cache.findall(C + "lvl") or [cache]
                got = {}
                for level in reversed(levels):
                    last = None
                    own = {int(p.get("idx")): p.findtext(C + "v") for p in level.findall(C + "pt")}
                    for i in range(max([size] + [j + 1 for j in own])):
                        got.setdefault(i, []).append(own.get(i))
                return [got.get(i) for i in range(max([size] + [j + 1 for j in got] if got else [size]))]
            return []
        tx = ser.find(C + "tx")
        name = None
        if tx is not None:
            v = [p.findtext(C + "v") for p in tx.iter(C + "pt")] or [tx.findtext(C + "v")]
            name = " ".join(x for x in v if x) or None
        def number(v):
            try: f = float(v[-1])
            except (TypeError, ValueError): return None
            return f if math.isfinite(f) else None
        rows.append([name, [number(v) if v else None for v in points(["val", "yVal"])], [v[-1] if v else None for v in points(["cat", "xVal"])]])
    return rows
def theirs(path):
    slides = []
    for slide in Presentation(path).slides:
        text, tables, charts = [], [], []
        def walk(shapes):
            for s in shapes:
                if s._element.tag.endswith("}grpSp"): walk(s.shapes); continue
                if s.has_text_frame: text.append([text_of(p) for p in s.text_frame.paragraphs])
                if getattr(s, "has_table", False) and s.has_table:
                    rows = []
                    for tr in s._element.iter(qn("a:tr")):
                        row = []
                        for tc in tr.findall(qn("a:tc")):
                            ps = tc.find(qn("a:txBody"))
                            said = [] if ps is None else ["".join(("\n" if e.tag == qn("a:br") else (e.findtext(qn("a:t")) or "")) for e in p if e.tag in (qn("a:r"), qn("a:br"), qn("a:fld"))) for p in ps.findall(qn("a:p"))]
                            row.append([said, [int(tc.get("gridSpan", 1)), int(tc.get("rowSpan", 1))], tc.get("hMerge") in ("1", "true") or tc.get("vMerge") in ("1", "true")])
                        rows.append(row)
                    tables.append(rows)
                if getattr(s, "has_chart", False) and s.has_chart: charts.append(chart_of(s))
        walk(slide.shapes)
        notes = []
        if slide.has_notes_slide and slide.notes_slide.notes_text_frame is not None:
            notes = [text_of(p) for p in slide.notes_slide.notes_text_frame.paragraphs if p.text.strip()]
        slides.append({"id": slide.slide_id, "hidden": slide._element.get("show") in ("0", "false"), "layout": slide.slide_layout.name or None,
                       "text": sorted(t for t in text if any(x.strip() for x in t)), "tables": tables, "charts": charts, "notes": notes,
                       "alternate": b"AlternateContent" in slide.part.blob})
    return slides
def run(command, path):
    p = subprocess.run([exe, command, path], capture_output=True)
    e = json.loads(p.stdout)
    return e["result"] if e["ok"] else None
def ours(path):
    a, b = run("inspect", path), run("text", path)
    if not a or not b: return None
    slides = []
    for s, t in zip(a["slides"], b["slides"]):
        text = sorted([p["text"] for p in h["paragraphs"]] for h in t["shapes"] if h["kind"] in ("shape", "connector", "picture") and any(p["text"].strip() for p in h["paragraphs"]))
        tables = [[[[c["paragraphs"], c["span"], c["merged"]] for c in r] for r in h["table"]["rows"]] for h in t["shapes"] if h.get("table")]
        charts = [[[x.get("name"), [p.get("value") for p in x["points"]], [p.get("category") for p in x["points"]]] for x in h["chart"]["series"]] for h in t["shapes"] if h.get("chart")]
        slides.append({"id": s["id"], "hidden": s["hidden"], "layout": s["layout"], "text": text, "tables": tables, "charts": charts,
                       "notes": [p["text"] for p in (t.get("notes") or []) if p["text"].strip()]})
    return slides
total, where = collections.Counter(), []
for deck in decks:
    try: other = theirs(deck)
    except Exception as e: total["python-pptx can't read it"] += 1; continue
    try: mine = ours(deck)
    except Exception as e: mine = None
    if mine is None: total["pptdif refuses it"] += 1; where.append([deck, "refused"]); continue
    total["decks"] += 1
    if len(mine) != len(other): total["slides count"] += 1; where.append([deck, "count", len(mine), len(other)]); continue
    for i, (a, b) in enumerate(zip(mine, other), 1):
        total["slides"] += 1; total["tables"] += len(b["tables"]); total["charts"] += len(b["charts"])
        for f in ("id", "hidden", "layout", "text", "tables", "charts", "notes"):
            if f == "tables":  # an empty table is not listed by `text`
                x, y = a[f], [t for t in b[f] if any(any(p for p in c[0]) for r in t for c in r)]
            elif f == "charts": x, y = [c for c in a[f]], [c for c in b[f] if c]
            else: x, y = a[f], b[f]
            if x != y:
                kind = f + (" (alternate content)" if b["alternate"] else "")
                total["differs: " + kind] += 1
                where.append([deck, i, kind, x, y])
json.dump(where, open(out, "w"), ensure_ascii=False)
print(dict(total))
