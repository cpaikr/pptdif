import random, sys
from big import *
from lib import run, BASE
import os
EXE = os.environ.get("EXE", str(BASE))
rng = random.Random(5)
def make(name, a, b):
    write("d/pa.pptx", a); write("d/pb.pptx", b)
    c, out, err = run("compare", "d/pa.pptx", "d/pb.pptx", "--format", "html", "-o", f"d/{name}.html", "--force", "--no-images", exe=EXE)
    print(name, c, out[:200])
for n in (500, 2000, 5000):
    A = [words(rng, 6) for _ in range(n)]
    f = lambda L: ["".join(box(10+i, f"Box {i}", para(w), x=(i%40)*300000, y=(i//40)*50000) for i, w in enumerate(L))]
    make(f"boxes{n}", f(A), f([w + " more" for w in A]))
A = [[words(rng, 1) + str(i*20+j) for j in range(20)] for i in range(500)]
make("table", [table(5, "T", A)], [table(5, "T", [[x + "x" if (i+j) % 2 else x for j, x in enumerate(r)] for i, r in enumerate(A)])])
a = []; b = []
for s in range(300):
    boxes = [[words(rng, 8) for _ in range(5)] for _ in range(10)]
    a.append("".join(box(10+i, f"Box {i}", "".join(map(para, ps)), y=i*400000) for i, ps in enumerate(boxes)))
    nb = [[words(rng, 8) if k == 2 else p for k, p in enumerate(ps)] for ps in boxes]
    b.append("".join(box(10+i, f"Box {i}", "".join(map(para, ps)), y=i*400000) for i, ps in enumerate(nb)))
make("deck300", a, b)
