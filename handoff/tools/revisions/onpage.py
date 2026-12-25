"""Every difference the report counts is on its page, for each step between two
revisions: python3 -I onpage.py EXE OUT.json DECKS [--threads N] [--only KEY]
Writes each report to a temporary file and deletes it."""
import json, os, re, subprocess, sys, tempfile, time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"
exe, out, decks = sys.argv[1:4]
def option(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default
threads, only = int(option("--threads", "1")), option("--only", "")
steps = []
for folder in sorted(Path(decks).iterdir()):
    if folder.is_dir() and folder.name.startswith(only):
        files = sorted(folder.glob("*.pptx"))
        steps += list(zip(files, files[1:]))
MARK = re.compile(r'data-d="([\d ]+)"')
def one(step):
    a, b = step
    key = f"{a.parent.name}-{a.stem}-{b.stem}"
    with tempfile.TemporaryDirectory() as tmp:
        page = Path(tmp) / "r.html"
        t = time.time()
        p = subprocess.run([exe, "compare", str(a), str(b), "--format", "html", "-o", str(page), "--no-images"], capture_output=True)
        took = time.time() - t
        if p.returncode:
            return key, {"error": p.stdout.decode()[:200], "s": took}
        text = page.read_text(encoding="utf-8")
    at = text.index('id="diffs">') + 11
    data = json.loads(text[at:text.index("</script>", at)])
    body = text[:at]
    shown = Counter(int(n) for m in MARK.findall(body) for n in m.split())
    lost = [n for n in range(len(data)) if n not in shown]
    return key, {"s": round(took, 2), "mb": round(len(text) / 1e6, 2), "n": len(data),
                 "lost": [[data[n]["id"], data[n]["kind"], data[n]["label"], [p[0] for p in data[n]["props"]][:6]] for n in lost]}
with ThreadPoolExecutor(threads) as pool:
    result = dict(pool.map(one, steps))
Path(out).write_text(json.dumps(result, ensure_ascii=False, indent=1))
good = {k: v for k, v in result.items() if "error" not in v}
print(len(result), "steps,", len(result) - len(good), "refused,", sum(v["n"] for v in good.values()), "differences,",
      sum(len(v["lost"]) for v in good.values()), "not on the page, in", sum(bool(v["lost"]) for v in good.values()), "steps")
print("slowest", sorted(((v["s"], k) for k, v in good.items()), reverse=True)[:4])
print("largest", sorted(((v["mb"], k) for k, v in good.items()), reverse=True)[:4])
print(Counter((l[1], l[2], tuple(l[3])) for v in good.values() for l in v["lost"]).most_common(20))
