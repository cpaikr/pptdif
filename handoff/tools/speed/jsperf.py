"""Times the report's own script: python3 jsperf.py REPORT.html ..."""
import re, subprocess, sys, tempfile, time, html
from pathlib import Path
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
HERE = Path(__file__).resolve().parent
BEFORE = "<script>window.T0=performance.now();</script>"
AFTER = """<script>(function(){var out={script:Math.round(performance.now()-T0),marks:document.querySelectorAll('[data-d]').length,nodes:document.querySelectorAll('*').length};
function key(c){var t=performance.now();document.dispatchEvent(new KeyboardEvent('keydown',{code:c,key:c.slice(-1).toLowerCase(),bubbles:true,cancelable:true}));document.body.offsetHeight;return Math.round(performance.now()-t);}
out.J=[key('KeyJ'),key('KeyJ'),key('KeyJ')];out.F=[key('KeyF'),key('KeyF')];
var f=document.getElementById('find');f.value='revenue';var t=performance.now();f.dispatchEvent(new KeyboardEvent('keydown',{code:'Enter',key:'Enter'}));f.dispatchEvent(new Event('input'));f.dispatchEvent(new KeyboardEvent('keydown',{code:'Enter',key:'Enter'}));out.search=Math.round(performance.now()-t);out.found=document.getElementById('found').textContent;
out.pos=document.getElementById('pos').textContent;
document.documentElement.textContent='RESULT'+JSON.stringify(out);})();</script>"""
for f in sys.argv[1:]:
    text = Path(f).read_text(encoding="utf-8")
    at = text.rindex("<script>"); end = text.rindex("</script>") + 9
    page = HERE / "d" / "timed.html"
    page.write_text(text[:at] + BEFORE + text[at:end] + AFTER + text[end:], encoding="utf-8")
    t = time.time()
    try:
        p = subprocess.run([CHROME, "--headless=new", "--disable-gpu", "--no-first-run", f"--user-data-dir={HERE/'chrome-profile'}", "--window-size=1500,1100", "--dump-dom", page.as_uri()], capture_output=True, timeout=300)
        got = re.search(r"RESULT(\{.*?\})<", html.unescape(p.stdout.decode("utf-8", "replace")))
        print(Path(f).name, f"{len(text)/1e6:.1f} MB, browser {time.time()-t:.1f} s", got and got[1], flush=True)
    except subprocess.TimeoutExpired:
        print(Path(f).name, f"{len(text)/1e6:.1f} MB: over 300 s", flush=True)
