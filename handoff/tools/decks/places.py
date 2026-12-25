"""Every place in the public test decks that our own three test decks lack:
change each once, and see whether the comparison says something.
usage: places.py EXE NODE_RS OUT.json --kinds REGEX --corpus FOLDER... --known DECK...
"""
import argparse, collections, hashlib, json, os, re, subprocess, sys, threading, time, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
ap = argparse.ArgumentParser()
ap.add_argument("exe"); ap.add_argument("node"); ap.add_argument("out")
ap.add_argument("--kinds", default="."); ap.add_argument("--corpus", nargs="+"); ap.add_argument("--known", nargs="+")
ap.add_argument("--threads", type=int, default=2); ap.add_argument("--deep", type=int, default=3); ap.add_argument("--list", action="store_true")
a = ap.parse_args()
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"
TAG = re.compile(r"""<(/?)([^\s/>!?]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(/?)>|<\?.*?\?>|<!--.*?-->|<!\[CDATA\[.*?\]\]>|<![^>]*>""", re.S)
ATTR = re.compile(r"""\s+([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')""", re.S)
local = lambda n: n.rsplit(":", 1)[-1]

def kind(name):
    if not name.endswith(".xml") or not name.startswith("ppt/"): return None
    return re.sub(r"\d*\.xml$", "", name[4:]).split("_")[0]

def places(xml):
    stack, at = [], 0
    for m in TAG.finditer(xml):
        text = xml[at:m.start()]
        if stack and text.strip(): yield tuple(n for n, _ in stack), "#text", at, m.start(), text
        at = m.end()
        if m.group(2) is None: continue
        name = local(m.group(2))
        if m.group(1):
            if not stack: return
            path = tuple(n for n, _ in stack); _, start = stack.pop()
            if stack: yield path, "", start, m.end(), None
            continue
        stack.append((name, m.start()))
        path = tuple(n for n, _ in stack)
        for t in ATTR.finditer(m.group(3)):
            if t.group(1).startswith(("xmlns", "r:")): continue
            g = 2 if t.group(2) is not None else 3
            yield path, "@" + local(t.group(1)), m.start(3) + t.start(g), m.start(3) + t.end(g), t.group(g)
        if m.group(4):
            stack.pop()
            if stack: yield path, "" if m.group(3).strip() else "/", m.start(), m.end(), None

def key(k, path, what): return f"{k}: {'/'.join(path[-a.deep:])}{what}"

def other(v):
    if v in ("0", "1"): return "1" if v == "0" else "0"
    if v in ("true", "false"): return "true" if v == "false" else "false"
    if re.fullmatch(r"-?\d+", v): return str(int(v) * 2 + 50800)
    if re.fullmatch(r"[0-9A-Fa-f]{6}", v): return "123456" if v != "123456" else "654321"
    if re.fullmatch(r"-?[\d.]+", v): return v + "1"
    return v + "x"

# What the reader's own list covers.
source = Path(a.node).read_text(); block = source[source.index("pub(crate) const UNCOUNTED"):]; block = block[:block.index("\n];")]
entries = set()
for group in re.findall(r"&\[((?:\s*\"[^\"]*\",?\s*)+)\]", block): entries.update(re.findall(r'"([^"]*)"', group))
elements = {e for e in entries if "@" not in e and "/" not in e}
nested = {tuple(e.split("/")) for e in entries if "/" in e and "@" not in e}
attributes = {tuple(e.split("@")) for e in entries if "@" in e}
def covered(path, what):
    if any(n in elements for n in path) or any(p in nested for p in zip(path, path[1:])): return True
    return what.startswith("@") and (("", what[1:]) in attributes or (path[-1], what[1:]) in attributes)

known, read = set(), set()
def scan(deck):
    with zipfile.ZipFile(deck) as z:
        for i in z.infolist():
            k = kind(i.filename)
            if not k or not re.search(a.kinds, k): continue
            data = z.read(i); h = hashlib.md5(k.encode() + data).digest()
            if h in read: continue
            read.add(h)
            yield k, i.filename, data.decode("utf-8", "replace")
for deck in a.known:
    for k, _, xml in scan(deck):
        for path, what, *_ in places(xml): known.add(key(k, path, what))
KINDS = {".pptx", ".pptm", ".potx", ".ppsx"}
decks = [p for f in a.corpus for p in Path(f).rglob("*") if p.suffix.lower() in KINDS and ".git" not in p.parts and p.stat().st_size < 3_000_000]
found = {}
for deck in sorted(decks, key=lambda p: (p.stat().st_size, str(p))):
    try:
        for k, name, xml in scan(deck):
            if "strict" in deck.name: continue
            for path, what, start, end, value in places(xml):
                w = key(k, path, what)
                if w in known or w in found or "Fallback" in path: continue
                found[w] = (deck, name, path, what, start, end, value)
    except (zipfile.BadZipFile, OSError, NotImplementedError, RuntimeError, zipfile.zlib.error): continue
jobs = [(w, *v) for w, v in found.items()]
print(len(known), "places known,", len(jobs), "new", collections.Counter(w.split(":")[0] for w in found).most_common(12), flush=True)
if a.list:
    for w in sorted(found): print(w)
    sys.exit()
box = threading.local()
def members(deck):
    if getattr(box, "deck", None) != deck:
        with zipfile.ZipFile(deck) as z: box.parts = {i.filename: z.read(i) for i in z.infolist()}
        box.deck = deck
    return box.parts
def one(job):
    w, deck, name, path, what, start, end, value = job
    parts = members(deck)
    xml = parts[name].decode("utf-8", "replace")
    new = "" if value is None else (other(value) if what != "#text" else (other(value) if re.fullmatch(r"-?[\d.]+", value) else value + " changed"))
    f = Path(a.out).parent / f"edit-{Path(a.out).stem}-{threading.get_ident()}.pptx"
    with zipfile.ZipFile(f, "w", zipfile.ZIP_STORED) as z:
        for n, b in parts.items(): z.writestr(n, (xml[:start] + new + xml[end:]).encode() if n == name else b)
    p = subprocess.run([a.exe, "compare", str(deck), str(f), "--limit", "0"], capture_output=True)
    row = {"key": w, "deck": deck.name, "part": name, "path": "/".join(path) + what, "was": xml[start:end][:160], "now": new[:60], "covered": covered(path, what)}
    try: d = json.loads(p.stdout)
    except ValueError: return row | {"state": "crash", "said": [str(p.returncode), p.stderr.decode("utf-8", "replace")[-300:]]}
    if not d["ok"]: return row | {"state": "error", "said": [d["error"]["code"] + ": " + d["error"]["message"][:200]]}
    said = []
    for c in [c for s in d["result"]["slides"] for c in s["changes"]] + d["result"]["objects"]:
        for q in c.get("properties") or [{}]: said.append(f"{c['kind']} {q.get('name', c['status'])}: {json.dumps(q.get('base'), ensure_ascii=False)[:90]} => {json.dumps(q.get('other'), ensure_ascii=False)[:90]}")
        if c["kind"] in ("text", "notes", "comment", "table") and not c.get("properties"): said[-1] = f"{c['kind']} {c['status']}: {str((c.get('base') or {}).get('text'))[:60]!r} => {str((c.get('other') or {}).get('text'))[:60]!r}"
    said += [f"slide pair {s['status']}" for s in d["result"]["slides"] if s["status"] not in ("changed", "same")]
    return row | {"state": "seen" if said else "silent", "said": said[:6], "n": len(said)}
t = time.time()
jobs.sort(key=lambda j: str(j[1]))
with ThreadPoolExecutor(a.threads) as pool: rows = list(pool.map(one, jobs, chunksize=1))
Path(a.out).write_text(json.dumps(rows, ensure_ascii=False, indent=0))
c = collections.Counter((r["state"], r["covered"]) for r in rows)
print(f"{len(rows)} edits in {time.time()-t:.0f} s:", {f"{s}{' (on the list)' if v else ''}": n for (s, v), n in c.items()})
