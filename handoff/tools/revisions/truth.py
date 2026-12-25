"""How pptdif pairs the slides and shapes of real revisions, held against PowerPoint's own creation ids.

truth.py EXE OUT.json FOLDER [--threads N] [--strip]
Each revision of each deck is compared with the next. PowerPoint keeps p14:creationId on a slide and a16:creationId on a
shape through edits, so an id that is there once on both sides says what is the same. --strip takes the creation ids out
of the decks first (into FOLDER.stripped), so that pptdif can't see them: then only the other evidence is measured.
"""
import collections, glob, io, json, os, re, subprocess, sys, zipfile
from concurrent.futures import ProcessPoolExecutor
P, A, R = ('{http://schemas.openxmlformats.org/%s}' % x for x in ('presentationml/2006/main', 'drawingml/2006/main', 'officeDocument/2006/relationships'))
A16, P14 = '{http://schemas.microsoft.com/office/drawing/2014/main}creationId', '{http://schemas.microsoft.com/office/powerpoint/2010/main}creationId'
import xml.etree.ElementTree as E
def rels_of(z, part):
    d, _, n = part.rpartition('/')
    try: root = E.fromstring(z.read(f'{d}/_rels/{n}.rels'))
    except KeyError: return {}
    return {r.get('Id'): os.path.normpath(os.path.join(d, r.get('Target'))) if not r.get('Target').startswith('/') else r.get('Target')[1:] for r in root if r.get('TargetMode') != 'External'}
def deck(path):
    """[(slide creation id, {shape id: creation id}, {creation id: count})] in show order."""
    z = zipfile.ZipFile(path); main = 'ppt/presentation.xml'; rels = rels_of(z, main); out = []
    for s in E.fromstring(z.read(main)).find(P + 'sldIdLst') or []:
        root = E.fromstring(z.read(rels[s.get(R + 'id')])); c = root.find(f'{P}cSld'); own = [x for x in c.iter(P14)]
        shapes = {}
        for x in root.iter(P + 'cNvPr'):
            u = x.find('.//' + A16)
            shapes.setdefault(x.get('id'), []).append(u.get('id') if u is not None else None)
        out.append((own[-1].get('val') if own else None, {k: v[0] for k, v in shapes.items() if len(v) == 1 and v[0]}, collections.Counter(u for v in shapes.values() for u in v if u)))
    return out
def strip(src, dst):
    if os.path.exists(dst): return
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    a = zipfile.ZipFile(src)
    with zipfile.ZipFile(dst + '.part', 'w', zipfile.ZIP_DEFLATED, compresslevel=1) as b:
        for i in a.infolist():
            data = a.read(i)
            if re.match(r'ppt/(slides|slideLayouts|slideMasters)/[^/]+\.xml$', i.filename): data = re.sub(rb'<(\w+:)?creationId\b[^>]*/>', b'', data)
            b.writestr(i.filename, data)
    os.rename(dst + '.part', dst)
def once(ids): return {k for k, v in collections.Counter(i for i in ids if i).items() if v == 1}
def run(job):
    exe, a, b, stripped = job
    env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK='1'); x, y = a, b
    try:
        if stripped:
            x, y = (p.replace('/decks/', '/decks.stripped/') for p in (a, b)); strip(a, x); strip(b, y)
        p = subprocess.run([exe, 'compare', x, y, '--limit', '0', '--all'], capture_output=True, env=env, timeout=100)
        j = json.loads(p.stdout)
        if not j['ok']: return {'step': [a, b], 'error': j['error']['code']}
        da, db = deck(a), deck(b)
    except Exception as e: return {'step': [a, b], 'error': type(e).__name__ + ' ' + str(e)[:80]}
    n = collections.Counter(); notes = []
    ua, ub = once(s[0] for s in da), once(s[0] for s in db); both = ua & ub
    at_b = {s[0]: k for k, s in enumerate(db)}
    pairs = {}
    for s in j['result']['slides']:
        i, k = ((s.get(side) or {}).get('index') for side in ('base', 'other'))
        if i and k: pairs[i - 1] = k - 1
        pair = (s['id'], i, k)
        ca = da[i - 1] if i else None; cb = db[k - 1] if k else None
        if i and k:
            n['slide pairs'] += 1
            if ca[0] in both and at_b[ca[0]] == k - 1: n['slide right'] += 1
            elif ca[0] in both or cb[0] in both: n['slide wrong'] += 1; notes.append(['slide wrong', *pair, bool(s.get('inferred'))])
            elif ca[0] and cb[0]: n['slide unproven'] += 1; notes.append(['slide unproven', *pair, bool(s.get('inferred'))])
        if not (i and k): continue
        # The shapes: what a change names on both sides, and what is listed as removed though it is there.
        sa, sb = {k_: v for k_, v in ca[1].items() if ca[2][v] == 1}, {k_: v for k_, v in cb[1].items() if cb[2][v] == 1}
        shared = set(sa.values()) & set(sb.values())
        seen = set()
        for c in s['changes']:
            ids = [((c.get(side) or {}).get('shape') or {}).get('id') for side in ('base', 'other')]
            if ids == [None, None] or tuple(ids) in seen: continue
            seen.add(tuple(ids))
            u, v = sa.get(str(ids[0])), sb.get(str(ids[1]))
            if ids[0] and ids[1]:
                if u and u == v: n['shape right'] += 1
                elif (u in shared) or (v in shared): n['shape wrong'] += 1; notes.append(['shape wrong', *pair, *ids])
                elif u and v: n['shape unproven'] += 1; notes.append(['shape unproven', *pair, *ids])
            elif u in shared or v in shared: n['shape missed'] += 1; notes.append(['shape missed', *pair, *ids])
    for i, s in enumerate(da):
        if s[0] in both and i not in pairs: n['slide missed'] += 1; notes.append(['slide missed', '', i + 1, at_b[s[0]] + 1])
    return {'step': [a, b], 'n': dict(n), 'notes': notes}
if __name__ == '__main__':
    exe, out, folder = sys.argv[1:4]
    threads = int(sys.argv[sys.argv.index('--threads') + 1]) if '--threads' in sys.argv else 2
    jobs = []
    for d in sorted(glob.glob(os.path.join(os.path.abspath(folder), '*/'))):
        fs = sorted(glob.glob(d + '*.pptx')); jobs += [(exe, a, b, '--strip' in sys.argv) for a, b in zip(fs, fs[1:])]
    with ProcessPoolExecutor(threads) as ex: rows = list(ex.map(run, jobs))
    json.dump(rows, open(out, 'w'), indent=0)
    total = collections.Counter()
    for r in rows: total.update(r.get('n', {}))
    print(len(rows), 'steps,', sum('error' in r for r in rows), 'errors', collections.Counter(r['error'] for r in rows if 'error' in r))
    print(dict(sorted(total.items())))
