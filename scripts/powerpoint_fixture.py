#!/usr/bin/env python3
"""Has PowerPoint write the public fixtures under fixtures/powerpoint/.

Usage:
  python -I scripts/powerpoint_fixture.py [--styled]

Every word in it is invented. PowerPoint builds the decks from nothing and
saves them as `powerpoint-saved.pptx` and `powerpoint-styled.pptx` (table
styles, cell fills, merges, shape styles, and inherited fills and lines; `--styled`
writes only this one, which needs no window). They exist because a
file-format fact counts as verified only once it has been seen in a file
PowerPoint saved: `crates/pptdif/tests/powerpoint_saved.rs` reads them and
states what was seen.

The files are committed, so this script runs only to change them. It needs
Windows, PowerPoint, and pywin32. PowerPoint stamps a deck with its author
and the folder it was saved in; the script removes the personal
information, saves through a neutral folder, and refuses to finish if the
user's name, account, or home folder appears anywhere in the file.
"""

from __future__ import annotations

import getpass
import io
import os
import re
import shutil
import struct
import sys
import tempfile
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "fixtures" / "powerpoint"

PP_SAVE_AS_OPEN_XML = 24
PP_ALERTS_NONE = 1
# ppRDIAll would also delete the comments the deck exists to show.
PP_RDI_PERSONAL = 4
PP_RDI_PROPERTIES = 8
XL_COLUMN_CLUSTERED = 51
MSO_ANIM_EFFECT_FADE = 10
MSO_TRUE = -1


def png(path: Path) -> None:
    """A 4x4 single-colour PNG, written without any imaging library."""
    width = height = 4
    raw = b"".join(b"\x00" + b"\x2a\x6f\xb4" * width for _ in range(height))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def build(app, saved: Path, image: Path, signers: list[str]) -> list[str]:
    """Fills a new deck and saves it, adding to `signers` the names Office
    signs with. Returns notes on features this PowerPoint could not write."""
    # Charts and SmartArt fail without a document window (observed
    # 2026-11-26), so the deck shows on screen while it is built.
    pres = app.Presentations.Add(WithWindow=True)
    try:
        return fill(app, pres, saved, image, signers)
    finally:
        # Close only the deck this script made: PowerPoint runs one
        # instance, which may hold the user's own presentations.
        pres.Close()


def fill(app, pres, saved: Path, image: Path, signers: list[str]) -> list[str]:
    """Builds the slides of `pres` and saves it."""
    notes = []
    layouts = pres.SlideMaster.CustomLayouts
    title_layout, content_layout = layouts(1), layouts(2)

    # 1: a title slide with notes.
    s1 = pres.Slides.AddSlide(1, title_layout)
    s1.Shapes.Placeholders(1).TextFrame.TextRange.Text = "Harbour project review"
    s1.Shapes.Placeholders(2).TextFrame.TextRange.Text = "Planning team"
    s1.NotesPage.Shapes.Placeholders(2).TextFrame.TextRange.Text = "Open with the timeline."

    # 2: bullets at two levels, a picture, and a group of two boxes.
    s2 = pres.Slides.AddSlide(2, content_layout)
    s2.Shapes.Placeholders(1).TextFrame.TextRange.Text = "Progress"
    body = s2.Shapes.Placeholders(2).TextFrame.TextRange
    body.Text = "Pier foundations done\rDeck framing started\rRailings ordered"
    body.Paragraphs(3).IndentLevel = 2
    s2.Shapes.AddPicture(str(image), 0, MSO_TRUE, 600, 300, 80, 80)
    a = s2.Shapes.AddTextbox(1, 40, 380, 120, 40)
    a.TextFrame.TextRange.Text = "North"
    b = s2.Shapes.AddTextbox(1, 180, 380, 120, 40)
    b.TextFrame.TextRange.Text = "South"
    s2.Shapes.Range([a.Name, b.Name]).Group()
    s2.TimeLine.MainSequence.AddEffect(s2.Shapes.Placeholders(2), MSO_ANIM_EFFECT_FADE)

    # 3: a table and a chart.
    s3 = pres.Slides.AddSlide(3, content_layout)
    s3.Shapes.Placeholders(1).TextFrame.TextRange.Text = "Budget"
    s3.Shapes.Placeholders(2).Delete()
    table = s3.Shapes.AddTable(3, 2, 40, 120, 400, 120).Table
    for r, row in enumerate([("Item", "Cost"), ("Timber", "120"), ("Steel", "80")], start=1):
        for c, text in enumerate(row, start=1):
            table.Cell(r, c).Shape.TextFrame.TextRange.Text = text
    try:
        chart = s3.Shapes.AddChart2(-1, XL_COLUMN_CLUSTERED, 480, 120, 400, 300).Chart
        chart.ChartData.Activate()
        # The chart's data is a workbook embedded in the deck, which Excel
        # signs with its own user name; PowerPoint's removal does not reach
        # it.
        workbook = chart.ChartData.Workbook
        signers.append(str(workbook.Application.UserName))
        workbook.RemovePersonalInformation = True
        workbook.Close()
    except Exception as e:  # noqa: BLE001 - a missing feature is a note, not a failure
        notes.append(f"no chart: {e}")

    # 4: a hidden slide with a SmartArt diagram and a comment.
    s4 = pres.Slides.AddSlide(4, content_layout)
    s4.Shapes.Placeholders(1).TextFrame.TextRange.Text = "Backup"
    s4.SlideShowTransition.Hidden = MSO_TRUE
    try:
        s4.Shapes.AddSmartArt(app.SmartArtLayouts(1), 40, 120, 400, 250)
    except Exception as e:  # noqa: BLE001
        notes.append(f"no SmartArt: {e}")
    try:
        s4.Comments.Add2(20, 20, "Reviewer", "RV", "Check the totals.", "None", "Reviewer")
    except Exception as e:  # noqa: BLE001
        notes.append(f"no comment: {e}")

    # 5: written formatting over inherited: a moved placeholder, a bold
    # and resized run, a centred paragraph, and a text box in another font.
    s5 = pres.Slides.AddSlide(5, content_layout)
    s5.Shapes.Placeholders(1).TextFrame.TextRange.Text = "Styles"
    body5 = s5.Shapes.Placeholders(2)
    body5.Left, body5.Top = 100, 160
    r5 = body5.TextFrame.TextRange
    r5.Text = "Plain line\rBold line\rCentred line"
    r5.Paragraphs(2).Font.Bold = MSO_TRUE
    r5.Paragraphs(2).Font.Size = 32
    r5.Paragraphs(3).ParagraphFormat.Alignment = 2
    box5 = s5.Shapes.AddTextbox(1, 500, 420, 300, 40)
    box5.TextFrame.TextRange.Text = "Boxed note"
    box5.TextFrame.TextRange.Font.Name = "Arial"
    box5.TextFrame.TextRange.Font.Size = 20

    # Two sections.
    props = pres.SectionProperties
    props.AddBeforeSlide(1, "Opening")
    props.AddBeforeSlide(3, "Details")

    pres.RemoveDocumentInformation(PP_RDI_PERSONAL)
    pres.RemoveDocumentInformation(PP_RDI_PROPERTIES)
    pres.SaveAs(str(saved), PP_SAVE_AS_OPEN_XML)
    return notes


def build_styled(app, saved: Path) -> None:
    """A deck whose formatting is mostly not on its slides: a master body
    placeholder with a fill and a line, and a table and shapes that
    name a style."""
    pres = app.Presentations.Add(WithWindow=False)
    try:
        body = pres.SlideMaster.Shapes.Placeholders(2)
        body.Fill.ForeColor.RGB = 0x3366CC  # BGR
        body.Line.Visible = MSO_TRUE
        body.Line.ForeColor.RGB = 0x0000FF
        body.Line.Weight = 3
        layouts = pres.SlideMaster.CustomLayouts
        # 1: inherits both; 2: its own line colour; 3: neither.
        for i, title in enumerate(("Inherited", "Recoloured line", "Cleared"), start=1):
            slide = pres.Slides.AddSlide(i, layouts(2))
            slide.Shapes.Placeholders(1).TextFrame.TextRange.Text = title
            slide.Shapes.Placeholders(2).TextFrame.TextRange.Text = "Body"
        pres.Slides(2).Shapes(2).Line.ForeColor.RGB = 0xFF0000
        pres.Slides(3).Shapes(2).Fill.Visible = 0
        pres.Slides(3).Shapes(2).Line.Visible = 0

        # 4: a table of another style and options, a background, merged
        # cells, and a filled cell.
        s4 = pres.Slides.AddSlide(4, layouts(7))
        table = s4.Shapes.AddTable(3, 3, 40, 120, 400, 120).Table
        table.ApplyStyle("{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}", False)
        table.FirstRow, table.HorizBanding = False, False
        table.LastRow, table.FirstCol = True, True
        table.Background.Fill.ForeColor.RGB = 0x00FF00
        table.Cell(1, 1).Merge(table.Cell(1, 2))
        table.Cell(2, 1).Merge(table.Cell(3, 1))
        table.Cell(2, 2).Shape.Fill.ForeColor.RGB = 0x00FFFF

        # 5: shape styles from the gallery, on the body placeholder and two
        # boxes.
        s5 = pres.Slides.AddSlide(5, layouts(2))
        s5.Shapes.Placeholders(1).Delete()
        s5.Shapes(1).TextFrame.TextRange.Text = "Styled body"
        s5.Shapes(1).ShapeStyle = 3
        for left, style in ((40, 3), (200, 40)):
            box = s5.Shapes.AddShape(1, left, 440, 120, 60)
            box.TextFrame.TextRange.Text = "Styled box"
            box.ShapeStyle = style

        pres.RemoveDocumentInformation(PP_RDI_PERSONAL)
        pres.RemoveDocumentInformation(PP_RDI_PROPERTIES)
        pres.SaveAs(str(saved), PP_SAVE_AS_OPEN_XML)
    finally:
        pres.Close()


def office_user_name() -> str:
    """The name Office signs documents and comments with."""
    import winreg

    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Office\Common\UserInfo") as key:
            return str(winreg.QueryValueEx(key, "UserName")[0])
    except OSError:
        return ""


def personal_strings(user_names: list[str]) -> list[str]:
    """The names a file must not carry: the account, its home folder, the
    machine, and the names Office signs with (whole and in parts)."""
    home = Path.home()
    found = {getpass.getuser(), home.name, str(home), os.environ.get("USERDOMAIN", ""), os.environ.get("COMPUTERNAME", "")}
    for name in user_names:
        found |= {name, *name.replace(",", " ").split()}
    # "user" as an account name would match `userId` in every file. Names
    # in scripts without spaces between words (Korean, Japanese) are short.
    return sorted(s for s in found if len(s) >= 2 and s.lower() not in {"user", "users"})


# Who wrote or last saved a package, in docProps/core.xml.
SIGNATURE = re.compile(rb"<(?:\w+:)?(creator|lastModifiedBy)>\s*([^<\s][^<]*)</")


def leaks(label: str, data: bytes, needles: list[str]) -> list[str]:
    """Personal names in a package and in every package embedded in it (a
    chart's workbook), and any author or last editor recorded at all: Office
    may sign with a name none of the needles spell."""
    out = []
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        for name in z.namelist():
            member = z.read(name)
            where = f"{label}:{name}"
            if member.startswith(b"PK\x03\x04"):
                out += leaks(where, member, needles)
                continue
            for form in ("utf-8", "utf-16-le"):
                text = member.decode(form, errors="ignore").lower()
                out += [f"{where} holds {n!r}" for n in needles if n.lower() in text]
            # Only the field's name is printed, never its value.
            out += [f"{where} records a {m.group(1).decode()}" for m in SIGNATURE.finditer(member)]
    return sorted(set(out))


def main() -> int:
    import win32com.client as win32

    # A neutral folder: PowerPoint records the folder a deck was saved in.
    work = Path(tempfile.mkdtemp(prefix="p", dir=os.environ.get("SystemDrive", "C:") + "\\"))
    try:
        return write(win32, work, styled_only="--styled" in sys.argv[1:])
    finally:
        shutil.rmtree(work, ignore_errors=True)


def write(win32, work: Path, styled_only: bool) -> int:
    saved, image = work / "powerpoint-saved.pptx", work / "dot.png"
    styled = work / "powerpoint-styled.pptx"
    png(image)
    app = win32.DispatchEx("PowerPoint.Application")
    signers = [office_user_name()]
    try:
        app.DisplayAlerts = PP_ALERTS_NONE
        notes = [] if styled_only else build(app, saved, image, signers)
        build_styled(app, styled)
    finally:
        # Quit only an instance this script alone was using.
        if app.Presentations.Count == 0:
            app.Quit()
    needles = personal_strings(signers)
    written = [styled] if styled_only else [saved, styled]
    problems = [p for path in written for p in leaks(path.name, path.read_bytes(), needles)]
    if problems:
        print("\n".join(problems))
        print("not written: the file would carry personal information")
        return 1
    OUT.mkdir(parents=True, exist_ok=True)
    for path in written:
        shutil.copyfile(path, OUT / path.name)
        print(f"wrote {OUT / path.name} ({path.stat().st_size} bytes)")
    for n in notes:
        print(f"note: {n}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
