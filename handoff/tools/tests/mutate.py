"""Breaks the code of a checkout in one place at a time and says whether its tests notice.
mutate.py CLONE LIST.py   LIST.py defines CASES = [(name, file, old, new, [test programs or "lib"], package)]
Each file is put back after each case, whatever happens."""
import os, subprocess, sys, time, runpy
root, listed = sys.argv[1:3]
cases = runpy.run_path(listed)["CASES"]
env = dict(os.environ, CARGO_BUILD_JOBS="2", RUST_TEST_THREADS="2", PPTDIF_NO_UPDATE_CHECK="1", CARGO_TERM_COLOR="never")
for name, file, old, new, tests, package in cases:
    path = os.path.join(root, file)
    before = open(path).read()
    if before.count(old) != 1:
        print("NOT APPLIED", name, before.count(old)); continue
    began = time.time()
    try:
        open(path, "w").write(before.replace(old, new))
        select = [x for t in tests for x in (["--lib"] if t == "lib" else ["--bin", t[4:]] if t.startswith("bin:") else ["--test", t])]
        run = subprocess.run(["cargo", "test", "-p", package, "--offline", "--locked", "--no-fail-fast", *select], cwd=root, env=env, capture_output=True, text=True)
        out = run.stdout + run.stderr
        failed = sorted({l.split()[1] for l in out.splitlines() if l.startswith("test ") and l.endswith("FAILED")})
        broken = "error: could not compile" in out
        print("DOES NOT COMPILE" if broken else "caught" if failed else "NOT CAUGHT", "|", name, "|", ", ".join(failed)[:200], f"| {time.time()-began:.0f} s", flush=True)
        if broken: print("\n".join(l for l in out.splitlines() if l.startswith("error"))[:400])
    finally:
        open(path, "w").write(before)
