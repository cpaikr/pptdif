# What the audit left behind

This branch is for reading. It begins at `1e58af6`, changes nothing of pptdif, and
doesn't go to main. Where things stand, and what comes next, is in PLAN.md on main
under "Unattended run, 2026-12-24". Delete the branch when the audit is finished.

| File | What it is |
| --- | --- |
| [charts-and-smartart.md](charts-and-smartart.md) | The decided fixes for the open findings on `handoff/charts-and-powerpoint`. Start here |
| [review-charts-and-smartart.md](review-charts-and-smartart.md) | The review that found them |
| [review-command-line-and-powerpoint.md](review-command-line-and-powerpoint.md) | The review whose nine faults are fixed, for whoever reviews the fixes |
| [3-pairing.md](3-pairing.md) | The brief behind `handoff/pairing` |
| [2b-what-takes-effect.md](2b-what-takes-effect.md), [4-report.md](4-report.md), [6-tests-and-docs.md](6-tests-and-docs.md) | The briefs of the items that are not begun |
| [xldif-number-formats.patch](xldif-number-formats.patch) | For xldif at `9e3e267`: number formats moved to `dif-core`. Only if the owner prefers that to pptdif reading chart dates itself |
| `tools/` | The scripts that measured pptdif |

## The tools

Each was written for one use. They were put together again from the notes of the run
after their folder had been deleted, so a later small fix may be missing. Since then
`truth.py`, `steps.py`, `twobuilds.py`, `onpage.py`, `pairs.py`, and the cases have run
once, except for `slow.py` and `a15.py`. The others have only been checked for their
syntax.

`EXE` is a build of pptdif (a release build where time matters), `REPO` is a checkout,
and `PPTDIF_NO_UPDATE_CHECK=1` belongs in the environment. `python3 -I` keeps Python
from loading code that lies beside somebody else's file. `decks/run.py`, `trip.py`,
`parity2.py`, and `cases/charts/p1.py` need python-pptx.

### The revisions

541 pairs of consecutive revisions of presentations in public repositories, which show
what people really change. They are other people's: never commit them or quote from
them. `find.py` needs a `gh` that is signed in. Search results change, so the number
will be another one.

```
python3 -I revisions/find.py found.json org:microsoft org:MicrosoftLearning org:Azure org:cncf org:MicrosoftDocs org:Azure-Samples
python3 -I revisions/fetch.py found.json decks 170
```

| Script | What it says | On the 541 pairs |
| --- | --- | --- |
| `truth.py EXE OUT.json decks [--strip]` | Slide and shape pairs held against PowerPoint's own ids; `--strip` takes the ids out first, so that the other evidence has to do | Before item 3: 23 slides wrong, 32 missed. `handoff/pairing`: 4,848 right, 21 wrong, 8 missed; with `--strip` 4,835, 23, and 20 |
| `steps.py EXE OUT.json decks` | What is listed, counted by kind and property | Compare two builds |
| `twobuilds.py OLD NEW decks OUTDIR` | Each pair that two builds list differently, and whether it has a chart or SmartArt | |
| `onpage.py EXE OUT.json decks` | Whether each difference is on the page of the report | 39,682 differences with `e9b2d1b`, none missing |
| `list.sh EXE KEY FROM TO` | The listing of one pair | |

### The public test decks

Apache POI (`test-data/slideshow` at `fbc5252`) and LibreOffice (`core` at `1f5b19a`),
719 decks in all, expected in `~/.repos/github.com/apache/poi` and
`~/.repos/github.com/LibreOffice/core`.

| Script | What it checks | Result with `1e58af6` |
| --- | --- | --- |
| `decks/run.py` | Each deck reads, equals itself, and equals what python-pptx makes of it | 700 of 719 read (701 on `handoff/charts-and-powerpoint`), all equal themselves, 686 of 687 copies equal |
| `decks/pairs.py` | Each deck against the next, both ways: ids, counts, mirroring | 692 pairs, no fault |
| `decks/places.py`, `silent.py` | One edit at each place that the fixtures lack, and what goes unsaid | On the list, or doesn't show |
| `decks/defaults.py` | Defaults written out say nothing (takes the schemas in python-pptx's repository, `spec/ISO-IEC-29500-4/xsd`) | 0 of 1,190 listed |
| `decks/fuzz.py` | Damaged decks are refused or compared | 469 decks, no crash |
| `decks/parity2.py` | Text, tables, charts, and notes against python-pptx | Every difference explained |

### Speed, tests, and cases

- `speed/perf1.py deck` and `perf2.py` write large decks into `d/` and time them,
  `mkrep.py` and `jsperf.py` do so for the report and its script (findings 36 and 37),
  and `r2.py`, `r5.py`, and `r6.py` reproduce findings of TODO.md. `lib.py` holds what
  they share. 5,000 replaced slides take 0.4 to 0.6 s of processor time.
- `tests/mutate.py CLONE LIST.py` breaks a checkout in one place at a time and says
  whether its tests notice. `keys.py`, `names.py`, and `uncovered.py` are a start for
  item 6.
- `cases/2b` and `cases/charts` hold the reviewers' small decks:
  `EXE=… REPO=… WORK=FOLDER python3 -I run.py a12.py` in `2b`, and
  `EXE=… REPO=… WORK=FOLDER python3 g10.py` in `charts`. `2b/a15.py` needs Python
  3.12, and `charts/g5.py` the name of a case.
