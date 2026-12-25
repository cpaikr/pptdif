"""Damages decks at random and expects an answer each time: a document, exit 0 or 1, no panic, and soon.

fuzz.py EXE SECONDS [--seed N] [--threads N] [--keep FOLDER]
Prints each failure with the seed of its case; `--case N` runs one case again and keeps its deck.
"""
import json, os, random, re, subprocess, sys, tempfile, time, zipfile
from concurrent.futures import ThreadPoolExecutor
exe, seconds = sys.argv[1], float(sys.argv[2])
arg = lambda n, d: sys.argv[sys.argv.index(n) + 1] if n in sys.argv else d
seed0, threads, case = int(arg('--seed', 1)), int(arg('--threads', 1)), arg('--case', None)
env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK='1')
R = os.path.expanduser('~/.repos/github.com')
decks = [os.environ.get('REPO', '.') + '/fixtures/powerpoint/powerpoint-saved.pptx', os.environ.get('REPO', '.') + '/fixtures/powerpoint/powerpoint-styled.pptx']
for root in ('apache/poi/test-data/slideshow', 'LibreOffice/core'):
    for d, _, fs in os.walk(os.path.join(R, root)):
        decks += sorted(os.path.join(d, f) for f in fs if f.lower().endswith(('.pptx', '.pptm')) and os.path.getsize(os.path.join(d, f)) < 150_000)
EXTREME = ['', '0', '-1', '1', '2147483647', '-2147483648', '4294967296', '9223372036854775807', '-9223372036854775808', '99999999999999999999999', '1e309', 'NaN', '-0', '0.0000001', 'true', '\u202e', 'a' * 5000, '&#10;', '&#x10FFFF;', '한글', '../../../x', 'rId1', 'rId999', '%', '100%', '-100%', '1.7976931348623157e308']
TAG = re.compile(r'<(/?)([A-Za-z_][\w.:-]*)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|\'[^\']*\'))*)\s*(/?)>')
def elements(t):
    """(start, end) of every element, by matching tags."""
    out, stack = [], []
    for m in TAG.finditer(t):
        if m.group(1):
            if stack: s = stack.pop(); out.append((s, m.end()))
        elif m.group(4): out.append((m.start(), m.end()))
        else: stack.append(m.start())
    return out
def damage(rng, t):
    for _ in range(rng.choice([1, 1, 1, 2, 3, 6])):
        kind = rng.randrange(9)
        if kind <= 2:
            at = [m for m in re.finditer(r'="([^"]*)"', t)]
            if at: m = rng.choice(at); t = t[:m.start(1)] + rng.choice(EXTREME) + t[m.end(1):]
            continue
        es = elements(t)
        if not es: return t
        s, e = rng.choice(es); piece = t[s:e]
        if kind == 3: t = t[:s] + t[e:]
        elif kind == 4 and len(piece) < 200_000: t = t[:e] + piece * rng.choice([1, 2, 50]) + t[e:]
        elif kind == 5: a, b = rng.choice(es); t = t[:s] + (t[a:b] if b - a < 200_000 else '') + t[e:]
        elif kind == 6 and len(piece) < 20_000:
            head = re.match(r'<([\w:.-]+)[^>]*>', piece); n = rng.choice([1, 3, 40, 300])
            if head and not head.group(0).endswith('/>'): t = t[:s] + head.group(0) * n + piece + f'</{head.group(1)}>' * n + t[e:]
        elif kind == 7:
            texts = [m for m in re.finditer(r'>([^<>]+)<', t)]
            if texts: m = rng.choice(texts); t = t[:m.start(1)] + rng.choice(EXTREME) + t[m.end(1):]
        elif kind == 8: a, b = rng.choice(es); lo, hi = sorted([(s, e), (a, b)]); t = t if lo[1] > hi[0] else t[:lo[0]] + t[hi[0]:hi[1]] + t[lo[1]:hi[0]] + t[lo[0]:lo[1]] + t[hi[1]:]
    return t
work = arg('--keep', None) or tempfile.mkdtemp()
def one(n):
    rng = random.Random(n); src = decks[rng.randrange(len(decks))]
    out = os.path.join(work, f'{n}.pptx')
    try:
        with zipfile.ZipFile(src) as a:
            names = [i.filename for i in a.infolist()]
            hit = set(rng.sample([x for x in names if x.endswith(('.xml', '.rels'))], rng.choice([1, 1, 2])))
            with zipfile.ZipFile(out, 'w', zipfile.ZIP_STORED) as b:
                for i in a.infolist():
                    data = a.read(i)
                    if i.filename in hit: data = damage(rng, data.decode('utf-8', 'replace')).encode('utf-8', 'replace')
                    b.writestr(i.filename, data)
    except (zipfile.BadZipFile, ValueError, KeyError, NotImplementedError, RuntimeError): return n, None, []
    faults, codes = [], []
    html = os.path.join(work, f'{n}.html')
    for a in (['compare', src, out], ['compare', out, src, '--format', 'text'], ['compare', out, out], ['text', out], ['inspect', out], ['compare', src, out, '--format', 'html', '-o', html, '--no-images']):
        t = time.time()
        try: p = subprocess.run([exe, *a], capture_output=True, env=env, timeout=20)
        except subprocess.TimeoutExpired: faults.append(f'{a[0]} takes over 20 s'); continue
        took = time.time() - t
        if took > 4: faults.append(f'{" ".join(a[:1] + a[3:5])} took {took:.1f} s')
        if p.stderr: faults.append(f'{a[0]} stderr: {p.stderr[:200]!r}')
        if p.returncode not in (0, 1): faults.append(f'{a[0]} exit {p.returncode}'); continue
        if a[-2:] == ['--format', 'text'] and p.returncode == 0: continue
        try: d = json.loads(p.stdout)
        except Exception: faults.append(f'{a[0]}: no JSON: {p.stdout[:100]!r}'); continue
        if d['ok'] != (p.returncode == 0): faults.append('ok and exit disagree')
        if not d['ok']: codes.append(d['error']['code']); (d['error']['code'] == 'internal_error') and faults.append(f'{a[0]}: {d["error"]["message"][:300]}')
        elif a == ['compare', out, out] and d['result']['listed']: faults.append(f'differs from itself: {json.dumps(d["result"]["slides"][:1] or d["result"]["objects"][:1], ensure_ascii=False)[:300]}')
    if os.path.exists(html): os.remove(html)
    if not faults and case is None: os.remove(out)
    return n, codes, faults
if case is not None: print(one(int(case)), work); sys.exit()
start, n, ran, seen, bad = time.time(), seed0 * 1_000_000, 0, {}, 0
with ThreadPoolExecutor(threads) as ex:
    while time.time() - start < seconds:
        for k, codes, faults in ex.map(one, range(n, n + 20 * threads)):
            if codes is None: continue
            ran += 1; key = codes[0] if codes else 'reads'; seen[key] = seen.get(key, 0) + 1
            if faults: bad += 1; print(f'* case {k}:', *faults[:3], sep='\n    ', flush=True)
        n += 20 * threads
print(f'{ran} damaged decks in {time.time() - start:.0f} s, {bad} with a fault; {seen}')
