"""What a change to pptdif does to the listing of every real step:
python3 -I twobuilds.py OLD NEW DECKS OUTDIR [--threads N] [--only KEY] [--part I/N]
Compares each step with both builds and keeps what differs between the two listings
as OUTDIR/KEY-FROM-TO.diff. Says for each whether either deck has a chart or SmartArt:
an item about charts should change nothing where there is neither."""
import difflib, os, re, subprocess, sys, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
old, new, decks, outdir = sys.argv[1:5]
def option(name, default): return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default
threads, only = int(option("--threads", "2")), option("--only", "")
i, n = map(int, option("--part", "0/1").split("/"))
env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK="1")
os.makedirs(outdir, exist_ok=True)
steps = []
for folder in sorted(Path(decks).iterdir()):
    if folder.is_dir() and folder.name.startswith(only):
        files = sorted(folder.glob("*.pptx")); steps += list(zip(files, files[1:]))
steps = steps[i::n]
def graphic(path):
    try:
        with zipfile.ZipFile(path) as z:
            names = z.namelist()
            return ("C" if any(re.match(r"ppt/charts/chart", x) for x in names) else "") + ("S" if any(x.startswith("ppt/diagrams/data") for x in names) else "")
    except zipfile.BadZipFile: return ""
def listing(exe, a, b):
    p = subprocess.run([exe, "compare", str(a), str(b), "--format", "text", "--limit", "0"], capture_output=True, env=env)
    return (p.stdout.decode("utf8", "replace") + p.stderr.decode("utf8", "replace")).splitlines(), p.returncode
def one(step):
    a, b = step
    (x, cx), (y, cy) = listing(old, a, b), listing(new, a, b)
    if x == y and cx == cy: return None
    d = [l for l in difflib.unified_diff(x, y, "old", "new", lineterm="", n=0) if not l.startswith("@@")][2:]
    name = f"{a.parent.name}-{a.stem}-{b.stem}"
    Path(outdir, name + ".diff").write_text(f"exit {cx} -> {cy}\n" + "\n".join(d) + "\n")
    return name, graphic(a) or graphic(b), sum(l[0] == "-" for l in d), sum(l[0] == "+" for l in d), (cx, cy)
with ThreadPoolExecutor(threads) as pool: rows = [r for r in pool.map(one, steps) if r]
print(len(steps), "steps,", len(rows), "list something else")
for title, group in (("with a chart (C) or SmartArt (S)", [r for r in rows if r[1]]), ("WITHOUT either", [r for r in rows if not r[1]])):
    print(f"-- {title}: {len(group)}")
    for r in sorted(group, key=lambda r: -r[3])[:60]: print("  ", r[0], r[1], f"-{r[2]} +{r[3]}", "" if r[4][0] == r[4][1] else f"exit {r[4]}")
