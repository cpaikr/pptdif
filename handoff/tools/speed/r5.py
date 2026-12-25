"""31 the rewrite pass's budget; 23 blank cells in table rows."""
import random
from big import *
from lib import run, HERE, cmp
rng = random.Random(3)
import json
def warnings(a, b):
    out = json.loads(run("compare", a, b)[1])
    return out["result"]["summary"], out["metadata"].get("warnings") or out.get("warnings")
# one slide replaced in a deck with much text
for n, per in ((200, 60), (200, 200)):
    A = [box(5, "Body", "".join(para(words(rng, 12)) for _ in range(per))) for _ in range(n)]
    B = list(A); B[50] = box(5, "Body", "".join(para(words(rng, 12)) for _ in range(per)))
    B[120] = box(5, "Body", "".join(para(words(rng, 12)) for _ in range(per)))
    write("d/pa.pptx", A); write("d/pb.pptx", B)
    s, w = warnings("d/pa.pptx", "d/pb.pptx")
    print(n, per, {k: v for k, v in s.items() if v}, w)
# 23: rows with many blank cells
def row(label, fig, k=8): return [label] + [""] * k + [fig]
base = [["Item"] + [f"Q{i}" for i in range(8)] + ["Total"], row("Rent", "100"), row("Travel", "200"), row("Phone", "300")]
other = [base[0], row("Rent", "100"), row("Insurance", "950"), row("Training", "870"), row("Phone", "300")]
write("d/pa.pptx", [table(5, "T", base)]); write("d/pb.pptx", [table(5, "T", other)])
cmp("d/pa.pptx", "d/pb.pptx", label="23 one line replaced by two others, eight blank cells in each")
base2 = [[c for c in r if c or r is base[0]] for r in base]; base2[0] = ["Item", "Total"]
other2 = [[c for c in r if c] for r in other]; other2[0] = ["Item", "Total"]
write("d/pa.pptx", [table(5, "T", base2)]); write("d/pb.pptx", [table(5, "T", other2)])
cmp("d/pa.pptx", "d/pb.pptx", label="23 the same without the blank cells")
