"""Compares each public deck with the next one, both ways round, and checks what holds of every comparison.

pairs.py EXE OUT.json [--threads N] [--step K]
"""
import collections, json, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
exe, out = sys.argv[1:3]
arg = lambda n, d: int(sys.argv[sys.argv.index(n) + 1]) if n in sys.argv else d
threads, step = arg('--threads', 2), arg('--step', 1)
env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK='1')
R = os.path.expanduser('~/.repos/github.com')
decks = []
for root in ('apache/poi/test-data/slideshow', 'LibreOffice/core'):
    for d, _, fs in os.walk(os.path.join(R, root)):
        decks += [os.path.join(d, f) for f in fs if f.lower().endswith(('.pptx', '.pptm', '.potx', '.ppsx', '.ppsm', '.potm'))]
decks.sort(key=lambda p: (os.path.basename(p).lower(), p))
def run(a, b):
    p = subprocess.run([exe, 'compare', a, b, '--limit', '0'], capture_output=True, env=env, timeout=120)
    try: return p.returncode, json.loads(p.stdout)
    except Exception: return p.returncode, None
turn = {'onlyBase': 'onlyOther', 'onlyOther': 'onlyBase'}
def flat(r, swap):
    rows = []
    for s in r['slides']:
        for c in s['changes']:
            props = [(p['name'], json.dumps(p['other' if swap else 'base'], sort_keys=True), json.dumps(p['base' if swap else 'other'], sort_keys=True)) for p in c.get('properties', [])]
            m = c.get('marks') or {}
            st = turn.get(c['status'], c['status']) if swap else c['status']
            rows.append(json.dumps([c['kind'], st, c.get('other' if swap else 'base'), c.get('base' if swap else 'other'), sorted(props), m.get('other' if swap else 'base'), m.get('base' if swap else 'other')], sort_keys=True))
    for o in r['objects']:
        props = [(p['name'], json.dumps(p['other' if swap else 'base'], sort_keys=True), json.dumps(p['base' if swap else 'other'], sort_keys=True)) for p in o.get('properties', [])]
        st = turn.get(o['status'], o['status']) if swap else o['status']
        rows.append(json.dumps([o['kind'], st, o.get('other' if swap else 'base'), o.get('base' if swap else 'other'), sorted(props)], sort_keys=True))
    return collections.Counter(rows)
def check(i):
    a, b = decks[i], decks[(i + step) % len(decks)]
    name = f'{os.path.basename(a)} -> {os.path.basename(b)}'; t = time.time()
    (ca, ja), (cb, jb) = run(a, b), run(b, a)
    took = time.time() - t; bad = []
    if ja is None or jb is None: return name, took, [f'no document: exit {ca}, {cb}'], 0
    if ca or cb:
        return name, took, [] if (ca, cb) == (1, 1) and ja['error']['code'] in ('invalid_archive', 'invalid_xml', 'unsupported_format') else [f'exit {ca} {cb}: {ja["error"]}'], -1
    n = 0
    for r in (ja['result'], jb['result']):
        ids = [c['id'] for s in r['slides'] for c in s['changes']] + [o['id'] for o in r['objects']]
        n = len(ids)
        double = [k for k, v in collections.Counter(ids).items() if v > 1]
        if double: bad.append(f'{len(double)} ids twice: {double[:3]}')
        if r['listed'] != len(ids): bad.append(f'listed {r["listed"]} but {len(ids)} there')
        if sum(r['summary']['changes'].values()) != len(ids): bad.append(f'summary {sum(r["summary"]["changes"].values())} but {len(ids)} there')
        if r['omitted']: bad.append('omitted with --limit 0')
        kinds = collections.Counter([c['kind'] for s in r['slides'] for c in s['changes']] + [o['kind'] for o in r['objects']])
        if any(kinds.get(k, 0) != v for k, v in r['summary']['changes'].items()): bad.append('summary by kind differs')
        for s in r['slides']:
            for c in s['changes']:
                for p in c.get('properties', []):
                    if p['base'] == p['other']: bad.append(f'{c["id"]} {p["name"]} says the same on both sides')
        for o in r['objects']:
            for p in o.get('properties', []):
                if p['base'] == p['other']: bad.append(f'{o["id"]} {p["name"]} says the same on both sides')
    x, y = flat(ja['result'], False), flat(jb['result'], True)
    if x != y: bad.append(f'not mirrored: {sum((x - y).values())} only one way, {sum((y - x).values())} only the other; ' + ' | '.join([k[:230] for k in list((x - y))[:1] + list((y - x))[:1]]))
    return name, took, bad, n
with ThreadPoolExecutor(threads) as ex: rows = list(ex.map(check, range(len(decks))))
json.dump(rows, open(out, 'w'), ensure_ascii=False, indent=0)
print(len(decks), 'decks;', sum(r[3] >= 0 for r in rows), 'pairs compared;', sum(max(r[3], 0) for r in rows), 'changes;', sum(bool(r[2]) for r in rows), 'with a fault')
for name, took, bad, n in rows:
    if bad: print('*', name, n, *bad[:4], sep='\n    ')
print('slowest:', [(round(r[1], 1), r[0]) for r in sorted(rows, key=lambda r: -r[1])[:4]])
