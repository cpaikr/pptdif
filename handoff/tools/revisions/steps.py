"""Compares each revision of each deck with the next: how many slides pair, how, and what is listed.

steps.py EXE OUT.json FOLDER [--threads N] : one row for each step, with the listing's lines by kind and status.
"""
import collections, glob, json, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
exe, out, folder = sys.argv[1:4]
threads = int(sys.argv[sys.argv.index('--threads') + 1]) if '--threads' in sys.argv else 2
env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK='1')
steps = []
for d in sorted(glob.glob(os.path.join(folder, '*/'))):
    fs = sorted(glob.glob(d + '*.pptx'))
    steps += list(zip(fs, fs[1:]))
def run(step):
    a, b = step; t = time.time()
    try: p = subprocess.run([exe, 'compare', a, b, '--limit', '0'], capture_output=True, env=env, timeout=100)
    except subprocess.TimeoutExpired: return {'step': step, 'error': 'timeout', 'took': 100}
    took = round(time.time() - t, 2)
    try: j = json.loads(p.stdout)
    except ValueError: return {'step': step, 'error': f'exit {p.returncode}, no document', 'took': took}
    if not j['ok']: return {'step': step, 'error': j['error']['code'] + ': ' + j['error']['message'][:120], 'took': took}
    r = j['result']
    kinds = collections.Counter(f'{c["kind"]} {c["status"]}' for s in r['slides'] for c in s['changes'])
    kinds.update(f'{o["kind"]} {o["status"]}' for o in r['objects'])
    props = collections.Counter(f'{c["kind"]}.{p["name"]}' for s in r['slides'] for c in s['changes'] for p in c.get('properties', []))
    props.update(f'{o["kind"]}.{p["name"]}' for o in r['objects'] for p in o.get('properties', []))
    return {'step': step, 'took': took, 'slides': [r['base']['slides'], r['other']['slides']], 'summary': {k: v for k, v in r['summary'].items() if k != 'changes'}, 'inferred': sum(bool(s.get('inferred')) for s in r['slides']), 'kinds': dict(kinds), 'properties': dict(props), 'warnings': [w['code'] for w in j['warnings']]}
with ThreadPoolExecutor(threads) as ex: rows = list(ex.map(run, steps))
json.dump(rows, open(out, 'w'), ensure_ascii=False, indent=0)
good = [r for r in rows if 'error' not in r]
print(len(rows), 'steps;', len(good), 'compared;', collections.Counter(r['error'][:60] for r in rows if 'error' in r))
total = collections.Counter(); props = collections.Counter()
for r in good: total.update(r['kinds']); props.update(r['properties'])
print(sum(total.values()), 'changes:', total.most_common(40))
print('slowest', sorted(((r['took'], r['step'][0][-20:]) for r in rows), reverse=True)[:5])
