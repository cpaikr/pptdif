"""Finds PowerPoint files in public GitHub repositories that were committed more than once.

find.py OUT.json TERM... : one code search for each term (at most 9 a minute), then the commits of each file.
"""
import json, subprocess, sys, urllib.parse
from concurrent.futures import ThreadPoolExecutor
out, terms = sys.argv[1], sys.argv[2:]
def gh(*args):
    p = subprocess.run(['gh', 'api', '-X', 'GET', *args], capture_output=True, text=True, timeout=50)
    try: return json.loads(p.stdout) if p.returncode == 0 else None
    except ValueError: return None
def search(term):
    r = gh('search/code', '-f', f'q=extension:pptx {term}', '-f', 'per_page=100')
    return [(i['repository']['full_name'], i['path']) for i in (r or {}).get('items', []) if not i['repository'].get('fork')]
with ThreadPoolExecutor(5) as ex: found = list(ex.map(search, terms))
print({t: len(f) for t, f in zip(terms, found)})
files = sorted({x for f in found for x in f})
def commits(x):
    repo, path = x
    r = gh(f'repos/{repo}/commits', '-f', f'path={path}', '-f', 'per_page=30')
    return [(c['sha'], c['commit']['committer']['date']) for c in r or []]
with ThreadPoolExecutor(12) as ex: all_ = list(ex.map(commits, files))
rows = [{'repo': r, 'path': p, 'commits': c} for (r, p), c in zip(files, all_) if len(c) > 1]
try: old = json.load(open(out))
except FileNotFoundError: old = []
seen = {(o['repo'], o['path']) for o in old}
rows = old + [r for r in rows if (r['repo'], r['path']) not in seen]
json.dump(rows, open(out, 'w'), ensure_ascii=False, indent=0)
print(len(files), 'files;', sum(len(c) > 1 for c in all_), 'with several commits;', len(rows), 'kept in all, from', len({r['repo'] for r in rows}), 'repositories;', sum(len(r['commits']) - 1 for r in rows), 'steps')
