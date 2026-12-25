import re, glob
tests = {f: open(f).read() for f in glob.glob('crates/*/tests/**/*.rs', recursive=True)}
src = {f: open(f).read() for f in glob.glob('crates/*/src/**/*.rs', recursive=True)}
docs = ['skills/pptdif/references/comparing.md', 'skills/pptdif/SKILL.md', 'README.md', 'ARCHITECTURE.md', 'skills/pptdif/references/installation.md']
for d in docs:
    names = []
    text = re.sub(r'```.*?```', '', open(d).read(), flags=re.S)
    for m in re.finditer(r'`([^`\n]+)`', text):
        n = m.group(1).strip()
        if n not in names: names.append(n)
    print('==', d)
    for n in names:
        if ' ' in n and not n.startswith('--'): continue
        if '/' in n or n.endswith(('.rs', '.md', '.py', '.exe', '.toml')): continue
        key = re.sub(r'\[\]$', '', n).split('.')[-1] if '.' in n and not n.startswith('-') else n
        key = key.split('[')[0].split(':')[0] if not n.startswith('-') else n.split()[0]
        inT = [f.split('/')[-1] for f, t in tests.items() if re.search(r'(?<![\w-])' + re.escape(key) + r'(?![\w-])', t)]
        if not inT:
            inS = [f.split('/')[-1] for f, t in src.items() if re.search(r'(?<![\w-])' + re.escape(key) + r'(?![\w-])', t)]
            print(f'   {n:45} in no test; source: {", ".join(inS[:5]) or "-"}')
