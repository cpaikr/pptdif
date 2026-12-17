---
version: 1
slug: "crates-pptdif-src-html-rs"
primary_target: "crates/pptdif/src/html.rs"
related_targets: ["crates/pptdif/src/html/report.css","crates/pptdif/src/html/report.js"]
---

# HTML report

Mode: Operate. Audience: auditors and valuers at their own desk, internal. Job: confirm every change between two deck revisions. Must stay: features, keys (J/K, Shift, O, E, F, B, /, Enter, Alt+C, Esc), data, one offline file. The same theme goes to xldif and dsdai next.

## Direction contract

THESIS: Every change has one number, and that number is the same on both slides, in the stepper, and on the detail card. It refuses the category default of a change table beside the document.

OWN-WORLD: Drafting white and cobalt. White page, pale blue rail (#f4f8ff), hairline rules, one sans family, cobalt (#1257eb) for changed content and for where you are; green added, red removed, violet position, slate formatting. Small solid number tags, as revision tags on a drawing.

STORY: The reviewer sees how many changes there are and which slides hold them, presses J, and reads each old and new value on a small card beside the numbered place until the stepper reads N / N.

FIRST VIEWPORT: Slim white header with both file names, counts, search, and the stepper at the right; a 264px rail with the switches, a list of slides only, with a count or status word each and the current slide filled cobalt, and the keys; the first slide pair filling the rest with number tags at its changes. The user's steer on the sketch: do not list every change on the left.

FORM: Revision tags of engineering drawings; sixth on the ordered list. seed:d3a987e19acfe6ed

FINISH: "unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance"
