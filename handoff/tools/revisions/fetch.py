"""Downloads the revisions of the files find.py found: decks/<file>/<revision>.pptx, oldest first, at most 5 of each.

fetch.py FOUND.json FOLDER [SECONDS]
"""
import hashlib, json, os, sys, time, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor
rows, folder = json.load(open(sys.argv[1])), sys.argv[2]
end = time.time() + float(sys.argv[3] if len(sys.argv) > 3 else 50)
MOST = 15_000_000
def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'fetch'}), timeout=30) as r:
        if int(r.headers.get('Content-Length') or 0) > MOST: return None
        data = r.read(MOST + 1)
        return data if len(data) <= MOST else None
def one(job):
    key, k, repo, sha, path = job
    to = os.path.join(folder, key, f'{k:02}.pptx')
    if os.path.exists(to): return 'there'
    if time.time() > end: return 'later'
    where = f'{repo}/{sha}/{urllib.parse.quote(path)}'
    try:
        data = get(f'https://raw.githubusercontent.com/{where}')
        if data and data.startswith(b'version https://git-lfs'):
            data = get(f'https://media.githubusercontent.com/media/{where}')
    except Exception as e: return type(e).__name__ + ' ' + str(e)[:40]
    if not data: return 'too large'
    if not data.startswith(b'PK'): return 'no archive'
    os.makedirs(os.path.dirname(to), exist_ok=True)
    with open(to + '.part', 'wb') as f: f.write(data)
    os.rename(to + '.part', to)
    return 'read'
jobs = []
for r in rows:
    key = hashlib.sha1(f'{r["repo"]}/{r["path"]}'.encode()).hexdigest()[:10]
    r['key'] = key
    newest = r['commits'][:5][::-1]
    jobs += [(key, k, r['repo'], sha, r['path']) for k, (sha, _) in enumerate(newest)]
jobs.sort(key=lambda j: (j[1], j[0]))
with ThreadPoolExecutor(10) as ex: said = list(ex.map(one, jobs))
import collections
print(collections.Counter(said))
json.dump({r['key']: [r['repo'], r['path'], len(r['commits'])] for r in rows}, open(os.path.join(folder, 'index.json'), 'w'), ensure_ascii=False, indent=0)
