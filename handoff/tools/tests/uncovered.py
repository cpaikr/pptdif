"""Lines of shipped code that no test runs, from cargo llvm-cov's JSON."""
import json, sys
src = sys.argv[1]; only = sys.argv[2:]
d = json.load(open(sys.argv[1].replace('/src', '/cov.json')))['data'][0]
total = {}
for f in d['files']:
    name = f['filename'].split('/crates/')[-1]
    if '/src/' not in name or name.startswith('pptdif-fixtures') or '/examples/' in name: continue
    s = f['summary']
    total[name] = (s['lines']['count'], s['lines']['covered'], s['regions']['count'], s['regions']['covered'])
    lines = open(f['filename']).read().split('\n')
    # segments: line, col, count, hasCount, isRegionEntry, isGap
    segs = f['segments']; dead = []
    for a, b in zip(segs, segs[1:]):
        if a[3] and a[2] == 0 and not a[5]:
            if (a[0], a[1]) != (b[0], b[1]): dead.append((a[0], a[1], b[0], b[1]))
    if only and not any(o in name for o in only): continue
    if dead: print(f'== {name}: {s["lines"]["covered"]}/{s["lines"]["count"]} lines, {len(dead)} spots')
    last = 0
    for l1, c1, l2, c2 in dead:
        text = lines[l1 - 1].strip() if l1 != l2 else lines[l1 - 1][c1 - 1:c2 - 1]
        if l1 == last and l1 == l2 and len(text) < 3: continue
        print(f'  {l1}{"-" + str(l2) if l2 != l1 else ""}: {text[:130]}'); last = l1
print({k: f'{v[1]}/{v[0]}' for k, v in total.items()})
