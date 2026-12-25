"""Writes each default the schemas give into a deck that leaves it out, one at a time, and 1/0 as true/false:
compare must list nothing. usage: defaults.py EXE OUT.json DECK... [--per-deck N]"""
import argparse, collections, concurrent.futures, json, os, re, subprocess, sys, tempfile, threading, zipfile
import xml.etree.ElementTree as ET
from pathlib import Path
X = "{http://www.w3.org/2001/XMLSchema}"
D = Path(os.path.expanduser("~/.repos/github.com/scanny/python-pptx/spec/ISO-IEC-29500-4/xsd"))
P = "http://schemas.openxmlformats.org/presentationml/2006/main"; A = "http://schemas.openxmlformats.org/drawingml/2006/main"
NS = {"pml.xsd": P, "dml-main.xsd": A}; PREFIX = {"p": P, "a": A}
types, groups, attr_groups, roots, simple = {}, {}, {}, {}, {}
for f, ns in NS.items():
    r = ET.parse(D / f).getroot(); own = {}
    for t in r:
        if t.tag == X + "complexType": types[(ns, t.get("name"))] = (t, ns)
        if t.tag == X + "group": groups[(ns, t.get("name"))] = (t, ns)
        if t.tag == X + "attributeGroup": attr_groups[(ns, t.get("name"))] = (t, ns)
        if t.tag == X + "element": roots[(ns, t.get("name"))] = (t.get("type"), ns)
        if t.tag == X + "simpleType": simple[(ns, t.get("name"))] = t
def q(name, ns):
    if name is None: return None
    if ":" in name:
        pre, n = name.split(":", 1); return (PREFIX.get(pre, pre), n)
    return (ns, name)
cache = {}
def describe(key):
    """({attribute: (type, default)}, {(ns, child): type key})"""
    if key in cache: return cache[key]
    cache[key] = ({}, {})
    if key not in types: return cache[key]
    node, ns = types[key]; attrs, kids = {}, {}
    def walk(n, ns):
        for c in n:
            if c.tag == X + "attribute":
                if c.get("name"): attrs[c.get("name")] = (c.get("type"), c.get("default"))
            elif c.tag == X + "attributeGroup" and c.get("ref"):
                k = q(c.get("ref"), ns)
                if k in attr_groups: walk(attr_groups[k][0], attr_groups[k][1])
            elif c.tag == X + "extension":
                base = describe(q(c.get("base"), ns)); attrs.update(base[0]); kids.update(base[1]); walk(c, ns)
            elif c.tag == X + "element":
                if c.get("ref"):
                    k = q(c.get("ref"), ns)
                    if k in roots: kids[k] = q(roots[k][0], roots[k][1])
                else: kids[(ns, c.get("name"))] = q(c.get("type"), ns)
            elif c.tag == X + "group" and c.get("ref"):
                k = q(c.get("ref"), ns)
                if k in groups: walk(groups[k][0], groups[k][1])
            else: walk(c, ns)
    walk(node, ns); cache[key] = (attrs, kids); return cache[key]
TOKEN = re.compile(r"<!--.*?-->|<\?.*?\?>|<!\[CDATA\[.*?\]\]>|<(/?)([\w.:-]+)((?:\s+[\w.:-]+\s*=\s*(?:\"[^\"]*\"|'[^']*'))*)\s*(/?)>", re.S)
ATTR = re.compile(r"([\w.:-]+)\s*=\s*(\"[^\"]*\"|'[^']*')")
def places(x):
    """Every element with a schema type: its path, type, where its tag ends its name, and its attributes."""
    stack = []; scope = [{}]
    for m in TOKEN.finditer(x):
        if m.group(2) is None: continue
        if m.group(1):
            if stack: stack.pop(); scope.pop()
            continue
        attrs = [(a.group(1), a.group(2)[1:-1], m.start(3) + a.start(2) + 1) for a in ATTR.finditer(m.group(3))]
        ns = dict(scope[-1])
        for n, v, _ in attrs:
            if n == "xmlns": ns[""] = v
            elif n.startswith("xmlns:"): ns[n[6:]] = v
        pre, name = m.group(2).split(":", 1) if ":" in m.group(2) else ("", m.group(2))
        full = (ns.get(pre, pre), name)
        if stack:
            parent = stack[-1][1]
            key = describe(parent)[1].get(full) if parent else None
            if key is None and full in roots: key = q(roots[full][0], roots[full][1])
        else: key = q(*roots[full]) if full in roots else None
        path = (stack[-1][0] + "/" if stack else "") + name
        if key: yield path, key, m.end(2), attrs
        if not m.group(4): stack.append((path, key)); scope.append(ns)
ap = argparse.ArgumentParser(); ap.add_argument("exe"); ap.add_argument("out"); ap.add_argument("decks", nargs="+"); ap.add_argument("--threads", type=int, default=2); ap.add_argument("--only", default=".")
o = ap.parse_args(); PART = re.compile(r"ppt/(slides/slide|slideLayouts/slideLayout|slideMasters/slideMaster|theme/theme|presentation|tableStyles)\d*\.xml$")
tmp = tempfile.mkdtemp(prefix="defaults-"); local = threading.local(); results = []; seen = set()
def edit(deck, part, new):
    out = Path(tmp) / f"{threading.get_ident()}.pptx"
    with zipfile.ZipFile(deck) as z, zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as w:
        for i in z.infolist(): w.writestr(i.filename, new if i.filename == part else z.read(i))
    r = subprocess.run([o.exe, "compare", deck, str(out), "--limit", "0"], capture_output=True, text=True, env=dict(os.environ, PPTDIF_NO_UPDATE_CHECK="1"))
    d = json.loads(r.stdout)
    if not d["ok"]: return ["ERROR " + d["error"]["message"]]
    res = d["result"]; said = [f"{p['name']}: {p['base']!r} => {p['other']!r}"[:160] for s in res["slides"] for c in s["changes"] for p in c.get("properties", []) or [{"name": c["kind"], "base": c["status"], "other": ""}]]
    return said + [f"{p['name']}: {p['base']!r} => {p['other']!r}"[:160] for c in res["objects"] for p in c.get("properties", [])]
jobs = []
for deck in o.decks:
    with zipfile.ZipFile(deck) as z:
        for n in z.namelist():
            if not PART.match(n): continue
            x = z.read(n).decode("utf-8")
            for path, key, at, attrs in places(x):
                have = {a for a, _, _ in attrs}; short = "/".join(path.split("/")[-2:]); kind = PART.match(n).group(1).split("/")[0]
                for name, (ty, default) in describe(key)[0].items():
                    if default is not None and name not in have:
                        k = (kind, short, name, "default")
                        if k not in seen and re.search(o.only, f"{short}@{name}"): seen.add(k); jobs.append((deck, n, k, default, lambda x=x, at=at, name=name, default=default: x[:at] + f' {name}="{default}"' + x[at:]))
                    if ty == "xsd:boolean":
                        for a, v, pos in attrs:
                            if a == name and v in ("0", "1"):
                                k = (kind, short, name, "bool")
                                if k not in seen and re.search(o.only, f"{short}@{name}"): seen.add(k); jobs.append((deck, n, k, "true" if v == "1" else "false", lambda x=x, pos=pos, v=v: x[:pos] + ("true" if v == "1" else "false") + x[pos + 1:]))
def run(j):
    deck, part, k, value, make = j
    return {"deck": Path(deck).name, "part": part, "kind": k[0], "place": f"{k[1]}@{k[2]}", "test": k[3], "value": value, "said": edit(deck, part, make().encode())}
with concurrent.futures.ThreadPoolExecutor(o.threads) as ex: results = list(ex.map(run, jobs))
Path(o.out).write_text(json.dumps(results, indent=1, ensure_ascii=False))
noisy = [r for r in results if r["said"]]
print(len(results), "written out,", len(noisy), "listed though nothing changed")
by = collections.defaultdict(list)
for r in noisy: by[(r["test"], r["place"], r["value"])].append(r)
for (t, place, value), rs in sorted(by.items()): print(f"  {t:7} {place}={value!r:14} in {sorted({r['kind'] for r in rs})}: {rs[0]['said'][0]}")
