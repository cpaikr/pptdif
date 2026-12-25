"""Public test decks through one build: each must read, equal itself, and
equal what python-pptx makes of it.
usage: run.py EXE OUT.json DECK..."""
import json, os, re, subprocess, sys, tempfile, time, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import pptx
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"
exe, out, decks = sys.argv[1], Path(sys.argv[2]), sys.argv[3:]
tmp = Path(tempfile.mkdtemp(dir=out.parent))

def run(*args, limit=60):
    t = time.time()
    try:
        p = subprocess.run([exe, *map(str, args)], capture_output=True, timeout=limit)
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": {"code": "TIMEOUT", "message": ""}}, limit
    try:
        return json.loads(p.stdout), time.time() - t
    except ValueError:
        return {"ok": False, "error": {"code": "NOJSON", "message": f"exit {p.returncode} {p.stdout[:80]!r} {p.stderr[:200]!r}"}}, time.time() - t

def said(env):
    lines = []
    for s in env["result"].get("slides", []):
        if s.get("status") not in ("changed", "same"):
            lines.append(f"slide pair {s.get('status')}")
        for c in s.get("changes", []):
            for q in c.get("properties") or [{}]:
                lines.append(f"{c['kind']} {q.get('name', c['status'])}: {json.dumps(q.get('base'), ensure_ascii=False)} => {json.dumps(q.get('other'), ensure_ascii=False)}")
    for o in env["result"].get("objects", []):
        for q in o.get("properties") or [{}]:
            lines.append(f"{o['kind']} {q.get('name', o['status'])}: {json.dumps(q.get('base'), ensure_ascii=False)} => {json.dumps(q.get('other'), ensure_ascii=False)}")
    return lines

def app(deck):
    try:
        with zipfile.ZipFile(deck) as z:
            x = z.read("docProps/app.xml").decode("utf-8", "replace")
        g = lambda n: (re.search(rf"<(?:\w+:)?{n}>([^<]*)<", x) or [None, ""])[1]
        return f"{g('Application')} {g('AppVersion')}"
    except Exception as e:
        return "none"

def one(deck):
    r = {"deck": deck, "app": app(deck), "size": os.path.getsize(deck)}
    env, t = run("inspect", deck)
    r["inspect"] = "ok" if env["ok"] else env["error"]["code"] + ": " + env["error"]["message"]
    r["warnings"] = [w["code"] + ": " + w["message"] for w in env.get("warnings", [])]
    env, t = run("text", deck)
    r["text"] = "ok" if env["ok"] else env["error"]["code"] + ": " + env["error"]["message"]
    env, t = run("compare", deck, deck)
    r["self"] = said(env) if env["ok"] else env["error"]["code"] + ": " + env["error"]["message"]
    r["seconds"] = round(t, 2)
    r["compare_warnings"] = [w["code"] + ": " + w["message"] for w in env.get("warnings", [])]
    copy = tmp / (re.sub(r"[^A-Za-z0-9]", "_", deck)[-60:] + Path(deck).suffix)
    try:
        pptx.Presentation(deck).save(copy)
    except Exception as e:
        r["trip"] = f"python-pptx: {type(e).__name__}: {str(e)[:100]}"
        return r
    env, t = run("compare", deck, copy)
    r["trip"] = said(env) if env["ok"] else "ERROR " + env["error"]["code"] + ": " + env["error"]["message"]
    copy.unlink(missing_ok=True)
    return r

with ThreadPoolExecutor(2) as pool:
    rows = list(pool.map(one, decks))
out.write_text(json.dumps(rows, ensure_ascii=False, indent=1))
bad = [r for r in rows if r["self"] != [] and isinstance(r["self"], list)]
print(len(rows), "decks;", sum(r["inspect"] == "ok" for r in rows), "read;", len(bad), "differ from themselves;",
      sum(isinstance(r["trip"], list) and not r["trip"] for r in rows), "round trips equal;",
      sum(isinstance(r["trip"], list) and bool(r["trip"]) for r in rows), "round trips differ;",
      sum(isinstance(r["trip"], str) for r in rows), "not tried")
print("slowest", sorted(((r["seconds"], Path(r["deck"]).name) for r in rows), reverse=True)[:5])
