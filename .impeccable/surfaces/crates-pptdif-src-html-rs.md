---
version: 1
slug: "crates-pptdif-src-html-rs"
primary_target: "crates/pptdif/src/html.rs"
related_targets: []
---

# HTML report

## Direction contract

THESIS: The slides are the change list. Every difference sits where it is on both slides, numbered across the report and stepped through by key; the report refuses the category default of a slide thumbnail above a grid of change rows.

OWN-WORLD: Seoul metro signage. Pale ground (#eef0ec), dark sign band (#1f2a37) for the header and tooltip head, line colours as status: orange changed, green added, red removed, blue moved. The slide list is a metro line: a track with a station per slide, filled, ring, or square by status, dashed where unchanged slides fold.

STORY: A reviewer opens the file, sees how many differences there are, presses n until the counter reads N / N, and can say for each one what it was and what it is now (81 → 941) without leaving the slide.

FIRST VIEWPORT: Sign band across the top with both file names, counts, prev/next and the position counter at the right; slide list down the left; the first changed pair side by side filling the rest, outlines visible at slide scale.

FORM: Side-by-side slide pairs with on-slide marks; first on the ordered list. seed:786a2ce0f9989ae0

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
