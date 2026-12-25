import json,os,sys
for r in json.load(open(sys.argv[1])):
    for n in r.get('notes',[]):
        if n[0] in sys.argv[2].split(','): print(os.path.basename(os.path.dirname(r['step'][0]))[:10],*[os.path.basename(p)[:2] for p in r['step']],n)
