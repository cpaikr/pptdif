"""Every key path of the JSON that compare, inspect and text print for some decks, and whether a CLI test names the key."""
import json, os, re, subprocess, sys, glob
exe, src = sys.argv[1], sys.argv[2]
env = dict(os.environ, PPTDIF_NO_UPDATE_CHECK='1')
P = os.path.expanduser('~/.repos/github.com/apache/poi/test-data/slideshow/')
F = os.environ.get('REPO', '.') + '/fixtures/powerpoint/'
seen = {}
def walk(v, p):
    if isinstance(v, dict):
        for k, x in v.items():
            free = p.endswith(('.changes', '.omitted')) and not isinstance(x, (list,))
            walk(x, p + '.' + ('*' if free and (p.endswith('.omitted') or p.count('omitted')) else k))
    elif isinstance(v, list):
        for x in v: walk(x, p + '[]')
    else: seen.setdefault(re.sub(r'\.(base|other)(?=\.|$)', '.SIDE', p), (type(v).__name__, str(v)[:40]))
def run(*a):
    r = subprocess.run([exe, *a], capture_output=True, text=True, env=env)
    walk(json.loads(r.stdout), a[0])
for d in (F + 'powerpoint-saved.pptx', F + 'powerpoint-styled.pptx', P + 'bar-chart.pptx', P + '45545_Comment.pptx'):
    run('inspect', d); run('text', d)
run('compare', F + 'powerpoint-saved.pptx', F + 'powerpoint-styled.pptx', '--limit', '20')
run('compare', F + 'powerpoint-saved.pptx', F + 'powerpoint-styled.pptx', '--limit', '0')
run('compare', P + '60810.pptx', P + 'bug64693.pptx', '--limit', '0')
run('compare', '/nonexistent.pptx', F + 'powerpoint-saved.pptx')
tests = ''.join(open(f).read() for f in glob.glob(src + '/crates/pptdif-cli/tests/*.rs'))
for k, (t, eg) in sorted(seen.items()):
    key = re.sub(r'\[\]', '', k).split('.')[-1]
    named = 'tested ' if f'"{key}"' in tests else 'NOWHERE'
    print(f'{named} {k:75} {t:9} {eg}')
