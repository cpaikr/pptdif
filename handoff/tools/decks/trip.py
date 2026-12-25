"""Loads and saves a deck with python-pptx, which writes every part again, and compares: nothing may differ.
target/venv/bin/python trip.py EXE DECK..."""
import json, os, subprocess, sys, tempfile
from pathlib import Path
import pptx
os.environ["PPTDIF_NO_UPDATE_CHECK"] = "1"
exe, *decks = sys.argv[1:]
for d in decks:
    out = Path(tempfile.mkdtemp()) / "trip.pptx"
    pptx.Presentation(d).save(out)
    for a, b in ((d, out), (out, d)):
        r = json.loads(subprocess.run([exe, "compare", str(a), str(b), "--limit", "0"], capture_output=True).stdout)
        if not r["ok"]: print(d, r["error"]); continue
        print(Path(d).name, sum(r["result"]["summary"]["changes"].values()), [(c["kind"], c["properties"]) for p in r["result"]["slides"] for c in p["changes"]][:5], [(c["kind"], c["properties"]) for c in r["result"]["objects"]][:5])
