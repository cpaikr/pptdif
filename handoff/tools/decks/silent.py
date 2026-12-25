"""silent.py OUT.json [REGEX]: edits that nobody is told about and no entry of the list covers, grouped by the end of the place."""
import collections, json, re, sys
from pathlib import Path
rows = json.loads(Path(sys.argv[1]).read_text()); only = re.compile(sys.argv[2] if len(sys.argv) > 2 else "")
groups = collections.defaultdict(list)
for r in rows:
    if r["state"] == "silent" and not r["covered"] and only.search(r["path"]):
        end = r["path"].split("/")
        if r["path"].endswith("/"): end = end[:-1]; end[-1] += "/"
        groups["/".join(end[-2:])].append(r)
print(sum(map(len, groups.values())), "silent,", len(groups), "ends")
for k, rs in sorted(groups.items(), key=lambda g: (-len(g[1]), g[0])):
    r = rs[0]
    print(f"{len(rs):3} {k[-60:]:60} {r['was'][:60]!r} => {r['now'][:20]!r}  {r['deck'][:34]}")
