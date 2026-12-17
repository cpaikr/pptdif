---
name: pptdif report
description: A self-contained HTML report where the slides are the change list.
colors:
  ground: "#eef0ec"
  surface: "#f8f9f6"
  ink: "#1b2430"
  ink-soft: "#4a5563"
  rule: "#cfd4cc"
  sign: "#1f2a37"
  sign-ink: "#f4f5f2"
  sign-soft: "#b9c3cf"
  sign-raised: "#2a3747"
  sign-raised-hover: "#34445a"
  sign-raised-active: "#233040"
  sign-edge: "#44536a"
  sign-warn: "#ffd2a8"
  track: "#8b949e"
  mark: "#ffd98a"
  line-changed: "#e26b0a"
  line-added: "#00a84d"
  line-removed: "#d12c2c"
  line-moved: "#2f6fd8"
  text-changed: "#a94c00"
  text-added: "#00753a"
  text-removed: "#b01f1f"
  text-moved: "#2257b0"
  line-format: "#9b51e0"
  slide-paper: "#ffffff"
  slide-ink: "#222222"
typography:
  display:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "22px"
    fontWeight: 700
    letterSpacing: "-0.01em"
  headline:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "20px"
    fontWeight: 700
    letterSpacing: "-0.01em"
  title:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "16px"
    fontWeight: 700
  body:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "tnum"
  body-small:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  label:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "12px"
    fontWeight: 400
  label-badge:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "11px"
    fontWeight: 700
    lineHeight: "18px"
rounded:
  hairline: "2px"
  chip: "3px"
  tag: "4px"
  control: "6px"
  sign: "8px"
  pill: "10px"
spacing:
  xxs: "4px"
  xs: "6px"
  sm: "8px"
  sm-plus: "10px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  xxl: "24px"
  section: "40px"
components:
  sign-band:
    backgroundColor: "{colors.sign}"
    textColor: "{colors.sign-ink}"
    padding: "12px 20px"
  button-ride:
    backgroundColor: "{colors.sign-raised}"
    textColor: "{colors.sign-ink}"
    rounded: "{rounded.control}"
    padding: "7px 14px"
    width: "64px"
  button-ride-hover:
    backgroundColor: "{colors.sign-raised-hover}"
  button-ride-active:
    backgroundColor: "{colors.sign-raised-active}"
  position-counter:
    textColor: "{colors.sign-ink}"
    typography: "{typography.headline}"
    width: "96px"
  slide-number-tag:
    backgroundColor: "{colors.sign}"
    textColor: "{colors.sign-ink}"
    rounded: "{rounded.tag}"
    padding: "1px 8px"
  change-count-pill:
    backgroundColor: "{colors.sign}"
    textColor: "{colors.sign-ink}"
    typography: "{typography.label-badge}"
    rounded: "{rounded.pill}"
    padding: "0 6px"
  tooltip:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sign}"
    width: "440px"
  tooltip-head:
    backgroundColor: "{colors.sign}"
    textColor: "{colors.sign-ink}"
    padding: "6px 10px"
  off-slide-item:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "6px 10px"
  slide-list:
    width: "248px"
---

# Design System: pptdif report

## Overview

**Creative North Star: "The Metro Sign"**

The report reads like Seoul metro signage. A dark sign band carries what is compared, the counts, and the ride through the differences; the slide list is drawn as a metro line with one station per slide; and the four line colours are the only status vocabulary. Everything else is a pale, quiet ground so the slides and their marks carry the page.

The slides are the change list. Each difference is outlined where it sits on both slides, numbered across the report, and stepped through by key, with a sign-styled tooltip giving both values. There are no change tables beside the slides. Density is high and calm: small type, tabular numbers, thin rules, and colour spent only on differences.

**Key Characteristics:**
- Dark sign band (header, tooltip head) on a pale grey-green ground.
- Four line colours as status: orange changed, green added, red removed, blue moved.
- Every status has a shape cue as well as a colour: solid, dashed, double, filled, ring, square.
- Slides drawn to scale, with type in container units of the slide width.
- One file, system fonts, nothing fetched.

## Colors

A neutral paper-and-signage palette with four saturated line colours reserved for status.

### Primary
- **Sign Navy** (`sign`): the header band, tooltip head, slide number tags, change count pills, and the outline of the current difference. It is the "you are here" colour.
- **Sign Raised / Hover / Active / Edge**: the ride buttons inside the band, one step lighter than the band, with a lighter edge.

### Status lines
- **Changed Orange** (`line-changed`), **Added Green** (`line-added`), **Removed Red** (`line-removed`), **Moved Blue** (`line-moved`): outlines, stations, count dots, tooltip status chips and the tooltip head's bottom stripe. Tints are mixed from the same colour (9% at rest, 22% on hover, 45% for the current halo).
- **Status text** (`text-changed`, `text-added`, `text-removed`, `text-moved`): darker shades of each line colour for status words set on the pale ground, where the line colour itself is too light to read.
- Moved Blue doubles as the focus ring colour.

### Neutral
- **Ground** (`ground`): the page. **Surface** (`surface`): tooltip body, empty-slide placeholder, off-slide items, the hollow of a station.
- **Ink** / **Ink Soft**: primary and secondary text. **Rule**: dividers and the scrollbar.
- **Track** (`track`): the metro line in the slide list and the header's bottom rule.
- **Sign Ink** / **Sign Soft**: primary and secondary text on the band. **Sign Warn**: warning text on the band.
- **Marker** (`mark`): text highlight and selection.
- **Slide Paper** / **Slide Ink**: the drawn slide's default fill and text, standing in for PowerPoint's own.

**The Four Lines Rule.** Orange, green, red, and blue mean changed, added, removed, and moved, everywhere and only that. Never use them for decoration, links, or emphasis.

**The Formatting Line Rule.** Violet (`line-format`) marks a difference that is formatting only, so a restyle never reads as an edit of the words: its tint and a dotted outline on the slide, its tooltip chip and stripe, and the swatch on the 서식 toggle. A mark that also carries a content difference keeps that difference's status colour.

**The Not By Colour Alone Rule.** Every status carries a second cue: removed is dashed or a ring, moved is a double outline or a square, added and changed are filled stations. A new status mark must have one too.

## Typography

**Font:** the system UI stack with Korean fallbacks (`system-ui`, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR). The report is one offline file, so no web font is embedded.

**Character:** plain signage lettering; hierarchy comes from weight and the dark band, not from a second family.

### Hierarchy
- **Display** (700, 22px, -0.01em): the before and after values in the tooltip.
- **Headline** (700, 20px, -0.01em): the position counter in the sign band.
- **Title** (700, 16px): file names in the band and slide pair headings.
- **Body** (400, 14px, 1.5): the page default, with tabular numerals throughout.
- **Body small** (13px): counts, toggles, slide list rows, status words, off-slide items, tooltip text.
- **Label** (12px): pane labels, slide numbers in the list, tooltip head and property tables.
- **Badge** (700, 11px, 18px line): change count pills.

**The Tabular Rule.** Numerals are tabular everywhere (`font-variant-numeric: tabular-nums`) so counters and figures do not jitter.

**The Struck Old Value Rule.** An old value is soft ink, regular weight, struck through in Removed Red (2px, 1px in long text); the new value is full ink. An arrow sits between them.

## Layout

A sticky sign band across the top, a sticky 248px column on the left (the slide list over the key list), and slide pairs filling the rest as two equal columns with a 20px gap. The slide list's top offset follows the measured band height (`--head`). Pairs are separated by 40px; unchanged pairs fold to a one-line heading with 8px below. The pairs column ends with 40vh of padding so the last difference can be centred.

Spacing steps are 4, 6, 8, 10, 12, 16, 20, 24, and 40px. Below 900px the band stacks into one column, the slide list is hidden (pair headings already list every slide), and the panes stack.

## Elevation & Depth

Flat by default. Depth appears in three places only: the drawn slide sits on a soft two-layer shadow, the tooltip floats on a stronger one, and the current difference gets a navy outline with a tinted halo. The sign band separates from the page by colour and a 4px track-grey rule, not by shadow.

### Shadow Vocabulary
- **Slide** (`0 1px 2px rgba(27,36,48,.12), 0 4px 14px rgba(27,36,48,.08)`): every drawn slide.
- **Tooltip** (`0 2px 4px rgba(27,36,48,.18), 0 12px 32px rgba(27,36,48,.22)`): the floating sign.
- **Current halo** (`0 0 0 6px` of the status colour at 45%): the difference you are on.

## Shapes

Small, functional corners: 2px on highlights, 3px on tooltip status chips and moved stations, 4px on slide number tags, 6px on ride buttons and off-slide items, 8px on the tooltip, 10px pills for counts. Slides themselves are square-cornered, as in PowerPoint. Stations are circles (10px at rest, 14px when something changed) except moved, which is a rounded square. Unchanged runs fold into a dashed segment of the track.

## Components

### Sign band (header)
Navy band with file names joined by an arrow, status counts with their station marks, prev/next ride buttons around the position counter ("3 / 12"), and three toggles, each with its key on a small keycap: changed slides only (O), expand unchanged slides (E), and formatting (F, on by default; off, formatting differences are neither drawn nor stepped to). A warning line spans the band's width when the comparison reports one.

### Ride buttons
Raised navy (6px radius, 7px 14px padding, 64px minimum), lighter on hover, darker on press. Keys j and k step through differences, with Shift from changed slide to changed slide; Escape dismisses the tooltip.

### Key list
Pinned to the bottom left under the slide list, which scrolls above it, behind a 1px rule. Each row is a key as a keycap (surface fill, 1px rule border with a 2px bottom, 3px radius, 600 11px ink) and what it does in soft ink Label text. Hidden on touch devices, in windows under 560px high, below 900px wide, and when there are no differences.

### Slide list (metro line)
A 4px track through every row; a station per slide, filled, ring, or square by status, ringed in navy where you are. Rows show slide number, title, and a navy count pill. Unchanged runs fold into one dashed row that opens on click.

### Slide pair
Heading with a navy number tag ("3 → 4"), title, and the status word in its status text colour; then two panes, each labelled with file name and slide number. A missing side is a surface-coloured placeholder with a rule-coloured inset border.

### Difference marks
A 2px outline in the status colour, offset 1px, over a 9% tint; dashed for removed, 4px double for moved. Hover deepens the tint to 22% and the outline to 3px on both sides; the current difference gets a 3px navy outline, a 45% halo, and the arrival motion.

### Tooltip (the sign)
Surface card with an 8px radius and a navy head striped 4px in the status colour, holding kind, a white-on-colour status chip, location, and "n / N". The body shows short values on one 22px line, long values as an old/new list, and property changes as a small table. When both sides of a changed paragraph, table cell, or notes paragraph are each one number, a 13px line under the values gives 차이 and 증감률 in 15px bold ink, as in xldif's report. At most four differences are listed, then a count of the rest.

### Off-slide items
Notes, comments, and deck-level changes have no place on a slide, so they appear as surface rows with a 2px inset outline in the status colour, sharing the hover and current treatments.

### Motion
One motion only: the current difference arrives with its halo contracting from 22px over 420ms on `cubic-bezier(0.16, 1, 0.3, 1)`. It is removed under `prefers-reduced-motion`.

## Do's and Don'ts

### Do:
- **Do** keep the sign band navy (`sign`) and put only comparison identity, counts, navigation, and toggles in it.
- **Do** mark every difference on the slide where it sits, in its status colour, with its shape cue.
- **Do** set status words on the pale ground in the darker `text-*` shades, not the line colours.
- **Do** use tabular numerals and the system stack; the report must work offline as one file.
- **Do** give every interactive element the 2px Moved Blue focus ring with a 2px offset.

### Don't:
- **Don't** add a change table or list beside the slides; the slides are the change list.
- **Don't** use the four line colours for anything but status.
- **Don't** convey a status by colour alone.
- **Don't** add motion beyond the arrival of the current difference, and never without a reduced-motion fallback.
- **Don't** fetch fonts, images, or scripts; everything is inline.
