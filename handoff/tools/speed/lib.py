"""Helpers: edit a member of a deck, write decks by hand, run pptdif."""
import io, json, os, re, subprocess, sys, zipfile
from pathlib import Path
HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "base" / "pptdif"
FIX = Path(os.environ.get("REPO", ".")) / "fixtures" / "powerpoint"
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"

def members(path):
    with zipfile.ZipFile(path) as z:
        return {i.filename: z.read(i) for i in z.infolist()}

def write(path, parts):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for n, b in parts.items():
            z.writestr(n, b if isinstance(b, bytes) else b.encode())
    return path

def edit(src, dst, **edits):
    raise NotImplementedError

def sub(parts, name, old, new, count=1, regex=False):
    text = parts[name].decode()
    if regex:
        out, n = re.subn(old, new, text, count=count, flags=re.S)
    else:
        n = text.count(old)
        out = text.replace(old, new, count) if count else text.replace(old, new)
    assert n, (name, old[:80])
    parts[name] = out.encode()
    return parts

def run(*args, exe=BASE, timeout=120):
    p = subprocess.run([str(exe), *map(str, args)], capture_output=True, timeout=timeout)
    return p.returncode, p.stdout.decode("utf-8", "replace"), p.stderr.decode("utf-8", "replace")

def cmp(a, b, *more, exe=BASE, label=""):
    code, out, err = run("compare", a, b, "--format", "text", *more, exe=exe)
    print(f"--- {label} (exit {code})")
    print(out.rstrip()[:2500])
    if err: print("STDERR", err[:500])
