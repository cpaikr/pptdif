---
name: pptdif report
description: A self-contained HTML report where every change has one number, the same on both slides.
colors:
  page: "#ffffff"
  rail: "#f4f8ff"
  rail-hover: "#dfeaff"
  rule: "#d5deee"
  edge: "#b9c7e0"
  ink: "#0a1222"
  ink-soft: "#3f4b63"
  ink-faint: "#66728a"
  accent: "#1257eb"
  added: "#067a48"
  removed: "#d0211c"
  place: "#7433e0"
  format: "#55627a"
  find: "#ffe45c"
  find-now: "#ffc21a"
  switch-off: "#7d8aa3"
  absent: "#e6eaf0"
  absent-line: "#d3d9e3"
  slide-ink: "#222222"
typography:
  display:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.35
  value-old:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "17px"
    fontWeight: 400
  title:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "16px"
    fontWeight: 600
  subtitle:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  body:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  body-small:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  label:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "12px"
    fontWeight: 400
  tag:
    fontFamily: "system-ui, Segoe UI, Malgun Gothic, Apple SD Gothic Neo, Noto Sans KR, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: "16px"
rounded:
  mark: "2px"
  tag: "3px"
  inner: "5px"
  control: "6px"
  card: "8px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  xxl: "24px"
  section: "40px"
components:
  number-tag:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.page}"
    typography: "{typography.tag}"
    rounded: "{rounded.tag}"
    padding: "0 4px"
  keycap:
    backgroundColor: "{colors.page}"
    textColor: "{colors.ink-soft}"
    typography: "{typography.tag}"
    rounded: "{rounded.tag}"
    padding: "0 4px"
  switch:
    backgroundColor: "{colors.switch-off}"
    rounded: "{rounded.card}"
    width: "28px"
    height: "16px"
  switch-on:
    backgroundColor: "{colors.accent}"
  search-field:
    backgroundColor: "{colors.page}"
    textColor: "{colors.ink}"
    typography: "{typography.body-small}"
    rounded: "{rounded.control}"
    height: "34px"
  stepper-button:
    backgroundColor: "{colors.rail}"
    textColor: "{colors.accent}"
    rounded: "{rounded.control}"
    padding: "5px 14px"
  stepper-button-hover:
    backgroundColor: "{colors.rail-hover}"
  rail:
    backgroundColor: "{colors.rail}"
    width: "264px"
  rail-row:
    textColor: "{colors.ink}"
    typography: "{typography.body-small}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "32px"
  rail-row-current:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.page}"
  detail-card:
    backgroundColor: "{colors.page}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "13px 16px 14px"
  off-slide-item:
    backgroundColor: "{colors.page}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "7px 10px"
---
# Design System: pptdif report

## Overview

**Creative North Star: "Numbered Changes"**

Every change has one number, and it is the same on both slides, in the stepper, and on the detail card, like the revision tags on an engineering drawing. The page is drafting white, the left panel a pale blue, and cobalt says both "changed" and "you are here". The slides are the change list: nothing repeats their changes in a table beside them.

The readers are auditors and valuers at their own desks, confirming each change between two versions. Type is small, figures are tabular, rules are thin, and strong colour is spent only on differences and on what is current or switched on.

The theme (colours, type, left panel, switches, keycaps, number tags, cues, card) is meant for the xldif and dsdai reports too. Each keeps its own document view in the main area.

## Colors

### Primary
- **Cobalt** (`accent`): changed content, the current row, switches that are on, the stepper's words, and focus rings.

### Status
- **Added Green** (`added`), **Removed Red** (`removed`), **Position Violet** (`place`, moved or resized), **Formatting Slate** (`format`): marks, number tags, and status words. Changed content uses Cobalt.

### Tertiary
- **Found Yellow** (`find`) and **Found Now** (`find-now`): search matches, the match counts in the list, and the match being looked at. Nothing else is yellow.

### Neutral
- **Page**, **Rail**, **Rail Hover**: the page, the left panel, and hovered rows. **Rule** divides regions; **Edge** outlines slides and controls.
- **Ink**, **Ink Soft**, **Ink Faint**: primary text, secondary text, and unchanged slides.
- **Absent** and **Absent Line**: the hatch where a deck has no such slide.

**The One Tone Rule.** A difference has one tone, set once as `--c`, and its mark, number tag, card, and status word all take it. Every tone is at least 4.5:1 on the page and the rail, so it can be text.

**The Not By Colour Alone Rule.** Each status has a cue besides colour: added a solid outline, removed a diagonal hatch, position or size a dashed outline, formatting a dotted one. Changed content is the plain tint, and a changed table cell is outlined as well, because tables often have fills of their own.

**The Unchanged Recedes Rule.** Unchanged slides are faint and regular weight, changed ones ink and semibold, in the list and in the headings.

## Typography

**Font:** the system UI stack with Korean fallbacks. The report is one offline file, so no web font is embedded.

Two weights only, 400 and 600. Hierarchy comes from weight and ink before size.

- **Display** (600, 22px): the new value on the card; the old one beside it is 17px, regular, struck through.
- **Title** (600, 16px): slide headings. **Subtitle** (600, 15px): file names and the position counter.
- **Body** (14px, 1.5) and **Body small** (13px): the page, and everything in the panel, the header's controls, and the card.
- **Label** (12px): the key list. **Tag** (600, 11px): number tags and keycaps.

**The Tabular Rule.** Numerals are tabular everywhere.

**The Plain Range Rule.** Ranges read `6 ~ 7`, with gaps `4 외 2`; an empty value reads `(없음)`. No en or em dashes in the report's own words.

## Layout

A sticky white header holds the panel button, the two file names, the slide totals, search, and the stepper. Under it a sticky 264px panel holds, from the top, the switches, the slide list (the only part that scrolls), and the key list. Slide pairs fill the rest in two equal columns, 20px apart, with 40px between pairs, and 40vh at the end so the last difference can be centred.

From 1280px the header stays on one line and long file names give way; below 1600px the totals make room while a search is on. Hiding the panel gives its width to the slides.

At 900px and below, and on a phone held sideways, the page is docked: the stepper is a 52px bar along the bottom, with buttons to the previous and next changed slide at its ends, and the detail card opens on top of it, at most 45vh tall, so neither covers the other or the header. The panel becomes a strip of switches, file names show whole, and scrolling tucks away all of the header but the search. The two slides stack upright; sideways they stay side by side and the header scrolls away, as there is no height to spare. A step scrolls both sides of the difference into the room left, or the later one where both do not fit.

On touch screens keycaps are gone, buttons are at least 38px, and a number tag answers up to 9px around it, its neighbours first.

## Elevation & Depth

Flat. Regions are divided by a rule and the panel's tint. Only the detail card floats (`0 1px 3px rgba(20,33,58,.24), 0 10px 30px rgba(20,33,58,.2)`).

## Shapes

2px on marked words, 3px on tags and keycaps, 6px on rows and controls, 8px on the card. Slides are square, as in PowerPoint, with a 1px Edge border.

## Components

### Switches
On or off, never checkboxes: 28 by 16px, cobalt when on. Each names its key on a keycap at the row's end. One that would have no effect is disabled: 펼치기 while 변경된 슬라이드만 is on, and both during a search of the whole deck. 변경된 슬라이드만 starts on, unless no slide changed; 서식 변경 표시 and 펼치기 start off, though 서식 변경 표시 starts on when formatting is all that changed. 서식 변경 표시 covers position and size changes too; while it is off, slide counts leave them out, and a slide with nothing else changed lists faintly and hides with 변경된 슬라이드만.

변경 표시 starts on. Off, the slides show clean: no tints, cues, number tags, or cards, and J, K, C, and the stepper rest, dimmed. It hides marks, not differences, so the slides listed, their counts, the other switches, search, and the scroll position stay as they were; on again, stepping goes on from the same difference.

### Slide list
Slides only, never their changes: number, title, and a count or a status word. The order and numbers are the later deck's; a removed slide sits after the slide it followed, as `이전 8`. A run of unchanged slides is one faint line. The current row is filled cobalt. During a search only slides with matches are listed, each with its count on yellow.

### Number tags
White on the difference's tone, beside the text or shape, in a layer over the slide so it is never clipped or tinted. A table has one tag at its corner for all its cells; a cell shows its own only while hovered or current. A tag never leaves its slide: where a small slide is full of them, one that would stack past the foot, or far from its mark, takes the nearest free place.

### Difference marks
A light tint (16%, or 8% under marked words) that multiplies with the slide, plus the status cue. The current difference is ringed in its tone with white between. With more than 24 changed cells in a table the cell outlines drop to a lighter 1px.

### Detail card
Opens beside the difference on the later slide, or on the earlier one when the reader points there. Number tag, kind, status word, and place, then old and new values; two plain numbers add 차이 and 증감률.

Pointing at a mark previews its card. A click, J, or K pins it, and only a pinned card has buttons, which is how the two are told apart. While one is pinned, other marks light up when pointed at but leave the card alone, so the way to it is safe, and its text can be dragged over and copied; a drag never closes it, and selects nothing outside it. Another click or step moves the pin. Esc, the X, an empty spot among the slides, or turning 변경 표시 off closes the card, and so does scrolling it off the screen, so that pointing previews again. Docked, scrolling leaves it open. A finger never previews: a tap pins.

Copying is always asked for; a click on a mark never touches the clipboard. An icon beside 이전 and 이후 copies that whole text, unwoven and uncut (one icon, 내용, where both are the same). 전체 복사, or C, copies every difference the mark stands for, those past the card's four included, as plain lines that name the slide:

```
[슬라이드 3 (이전 2)] 텍스트 변경 - 본문 · 1번째 문단
이전: 81
이후: 941
차이: +860
증감률: +1,061.7%
```

The icon turns to a check and the card's last line says what was copied, for 1.6 seconds. Where the browser blocks it, that line says to select the text and press Ctrl+C.

### Search
In the header, so it stays when the panel is hidden. It shows the position, how many matches each deck has, the Enter key once there is something to step to, and a switch that limits it to changed text. Docked, two arrow buttons step through the matches in place of the Enter key.

### Missing slide
A grey hatch with the words on a white plate, so it never reads as a blank slide.

### Motion
The current difference's ring closes in from 12px over 260ms, and switches slide in 150ms, both on `cubic-bezier(0.16, 1, 0.3, 1)`. Both stop under `prefers-reduced-motion`.

## Do's and Don'ts

### Do:
- **Do** keep one number per difference, the same wherever it appears.
- **Do** mark each difference where it sits on the slide, in its tone and with its cue.
- **Do** disable a control that would have no effect.
- **Do** name a control's key beside it.
- **Do** keep the report one offline file with system fonts.

### Don't:
- **Don't** list changes in the panel or in a table beside the slides.
- **Don't** use a status tone for decoration, or yellow for anything but search.
- **Don't** number every table cell at rest.
- **Don't** copy on a click that only means to look.
- **Don't** use dark bands, page shadows, or a second accent.
- **Don't** add motion beyond the two above.
