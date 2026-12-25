"""Quadratic places found by reading: gaps, comments, stacking, layouts."""
import random, sys, zipfile
from big import *
import perf1helpers as h
which = sys.argv[1:]
rng = random.Random(2)
def want(x): return not which or x in which
def twice(name, make):
    for n in SIZES[name]:
        a, b, extra_a, extra_b, rels = make(n)
        write("d/pa.pptx", a, extra_a, rels); write("d/pb.pptx", b, extra_b, rels)
        try: h.t(f"{name} {n}", "compare", "d/pa.pptx", "d/pb.pptx", "--limit", "0", limit=200)
        except h.subprocess.TimeoutExpired: print(f"{name} {n}: over 200 s", flush=True); break
SIZES = {"gaps": (10_000, 20_000, 40_000, 80_000), "comments": (5_000, 10_000, 20_000, 40_000), "stack": (5_000, 10_000, 20_000), "groups": (5_000, 10_000, 20_000)}
def gaps(n):
    A = [words(rng, 6) for _ in range(n)]
    B = [w if i % 2 else words(rng, 6) for i, w in enumerate(A)]
    return [box(5, "Body", "".join(map(para, A)))], [box(5, "Body", "".join(map(para, B)))], {}, {}, {}
CM = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p188="http://schemas.microsoft.com/office/powerpoint/2018/8/main"'
def comments(n):
    A = [words(rng, 6) + f" {i}" for i in range(n)]
    B = list(reversed(A))
    part = lambda ts: f'<p188:cmLst {CM}>' + "".join(f'<p188:cm id="{{{i:08X}-0000-4000-8000-000000000000}}" authorId="{{A}}"><p188:txBody><a:bodyPr/><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p188:txBody></p188:cm>' for i, t in enumerate(ts)) + '</p188:cmLst>'
    s = [box(5, "Body", para("text"))]
    return s, s, {"ppt/comments/c1.xml": part(A)}, {"ppt/comments/c1.xml": part(B)}, {0: [("rId9", "comments", "../comments/c1.xml")]}
def stack(n):
    A = [(10 + i, f"Box {i}", words(rng, 6)) for i in range(n)]
    B = [A[i ^ 1] if (i ^ 1) < n else A[i] for i in range(n)]
    # every pair also renamed by nothing; only the order differs
    f = lambda L: ["".join(box(i, nm, para(t)) for i, nm, t in L)]
    return f(A), f(B), {}, {}, {}
def groups(n):
    A = [(10 + i, words(rng, 6)) for i in range(n)]
    f = lambda L, tag: ["".join(box(i, f"{tag} {i}", para(t)) for i, t in L)]
    B = [A[i ^ 1] if (i ^ 1) < n else A[i] for i in range(n)]
    return f(A, "Box"), f(B, "Kasten"), {}, {}, {}
for name, make in (("gaps", gaps), ("comments", comments), ("stack", stack), ("groups", groups)):
    if want(name): twice(name, make)
