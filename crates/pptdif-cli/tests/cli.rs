//! The CLI as an external process: the process contract.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs pptdif with update checks off, so these tests stay offline;
/// `tests/release_check.rs` covers the checks.
fn pptdif<const N: usize>(args: [&str; N]) -> Run {
    let out =
        Command::new(env!("CARGO_BIN_EXE_pptdif")).args(args).env("PPTDIF_NO_UPDATE_CHECK", "1").output().unwrap();
    Run {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

/// A per-test scratch directory under the system temp dir, removed on drop.
struct Work(PathBuf);

impl Work {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("pptdif-cli-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn basic(&self) -> PathBuf {
        self.file("basic.pptx", &pptdif_fixtures::basic().to_bytes())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn envelope(run: &Run) -> Value {
    assert!(run.stdout.ends_with('\n') && run.stdout.matches('\n').count() == 1, "one line: {:?}", run.stdout);
    serde_json::from_str(&run.stdout).unwrap()
}

#[test]
fn bare_invocation_is_help() {
    let bare = pptdif([]);
    let help = pptdif(["--help"]);
    assert_eq!((bare.code, bare.stderr.as_str()), (0, ""));
    assert_eq!(bare.stdout, help.stdout);
    assert!(bare.stdout.starts_with("Compare PowerPoint presentations"));
}

#[test]
fn version_is_plain_text() {
    let run = pptdif(["--version"]);
    assert_eq!(run.code, 0);
    assert_eq!(run.stdout, format!("pptdif {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn an_invalid_invocation_is_a_json_failure_with_status_2() {
    let run = pptdif(["no-such-command"]);
    assert_eq!((run.code, run.stderr.as_str()), (2, ""));
    let env = envelope(&run);
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "invalid_invocation");
    assert_eq!(env["metadata"]["tool"], "pptdif");
    assert_eq!(env["metadata"]["contract"], "1");
}

#[test]
fn inspect_reports_structure_in_the_envelope() {
    let work = Work::new();
    let deck = work.basic();
    let run = pptdif(["inspect", s(&deck)]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let env = envelope(&run);
    assert_eq!((env["ok"].clone(), env["command"].clone()), (Value::Bool(true), Value::from("inspect")));
    let result = &env["result"];
    assert_eq!(result["file"], "basic.pptx");
    assert_eq!(result["format"], "pptx");
    assert_eq!(result["slideSize"]["widthPt"], 960.0);
    let second = &result["slides"][1];
    assert_eq!(second["index"], 2);
    assert_eq!(second["layout"], "Title and Content");
    assert_eq!((second["shapes"].clone(), second["placeholders"].clone()), (Value::from(3), Value::from(2)));
    assert_eq!(second["pictures"], 1);
    assert_eq!(env["warnings"], Value::Array(Vec::new()));
}

#[test]
fn inspect_never_prints_slide_text() {
    let work = Work::new();
    let deck = work.basic();
    for format in ["json", "text"] {
        let run = pptdif(["inspect", s(&deck), "--format", format]);
        assert_eq!(run.code, 0);
        assert!(!run.stdout.contains("Quarterly review") && !run.stdout.contains("Revenue grew"), "{}", run.stdout);
    }
}

#[test]
fn inspect_text_is_one_line_per_record() {
    let work = Work::new();
    let deck = work.basic();
    let run = pptdif(["inspect", s(&deck), "--format", "text"]);
    assert_eq!(run.code, 0);
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines[0], "basic.pptx (Pptx, 960 x 540 pt, 2 slides)");
    assert_eq!(lines[2], "2\tid 257\tshown\tTitle and Content\tshapes 3 pictures 1");
}

#[test]
fn compare_reports_changes_in_the_envelope() {
    let work = Work::new();
    let base = work.basic();
    let edited = pptdif_fixtures::basic().slide(pptdif_fixtures::content_slide("Next steps", &["Order railings"]));
    let other = work.file("edited.pptx", &edited.to_bytes());
    let run = pptdif(["compare", s(&base), s(&other)]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let env = envelope(&run);
    let result = &env["result"];
    assert_eq!(result["summary"]["slidesOnlyOther"], 1);
    assert_eq!(result["listed"], 1);
    let change = &result["slides"][0]["changes"][0];
    assert_eq!((change["kind"].clone(), change["status"].clone()), (Value::from("slide"), Value::from("onlyOther")));
    assert_eq!(change["other"]["text"], "Next steps");

    let text = pptdif(["compare", s(&base), s(&other), "--format", "text"]);
    assert_eq!(text.code, 0);
    assert!(
        text.stdout.lines().nth(1).unwrap().starts_with("p3:slide:-:slide\tslide\tadded\tslide 3"),
        "{}",
        text.stdout
    );

    let same = pptdif(["compare", s(&base), s(&base)]);
    assert_eq!(envelope(&same)["result"]["listed"], 0);

    // `--all` lists unchanged slide pairs in the text listing too.
    let all = pptdif(["compare", s(&base), s(&base), "--all", "--format", "text"]);
    let lines: Vec<&str> = all.stdout.lines().collect();
    assert_eq!(&lines[1..3], ["p1\tslide\tsame\tslide 1 -> slide 1", "p2\tslide\tsame\tslide 2 -> slide 2"]);
}

#[test]
fn text_lists_paragraphs_by_shape() {
    let work = Work::new();
    let deck = work.basic();
    let run = pptdif(["text", s(&deck), "--slide", "2"]);
    assert_eq!(run.code, 0);
    let env = envelope(&run);
    let slides = env["result"]["slides"].as_array().unwrap();
    assert_eq!(slides.len(), 1);
    assert_eq!(slides[0]["shapes"][1]["paragraphs"][0]["text"], "Revenue grew");
    assert_eq!(slides[0]["shapes"][1]["placeholder"], "body:1");

    let bad = pptdif(["text", s(&deck), "--slide", "9"]);
    assert_eq!((bad.code, envelope(&bad)["error"]["code"].clone()), (1, Value::from("invalid_argument")));
}

/// A series has no place of its own to say, so the listing says its name.
#[test]
fn the_listing_names_the_series_a_change_is_on() {
    use pptdif_fixtures::{RawDeck, RawSlide, chart_frame, chart_part};
    let work = Work::new();
    let with = |name: &str, spend: f64| {
        let part = chart_part(&["Q1", "Q2"], &[("Spend", &[spend, 12.0]), ("Budget", &[11.0, 11.0])]);
        let slide = RawSlide::new(1, &chart_frame(4, "Costs", "rIdC"));
        work.file(
            name,
            &RawDeck::new().slide(slide.part("rIdC", "chart", "charts/chart1.xml", part.as_bytes())).to_bytes(),
        )
    };
    let (base, other) = (with("a.pptx", 10.0), with("b.pptx", 10.5));
    let run = pptdif(["compare", s(&base), s(&other), "--format", "text"]);
    let line = run.stdout.lines().find(|line| line.contains("values: ")).unwrap_or_default();
    assert!(line.contains("\tSpend\t") && line.ends_with("values: [10.0,12.0] => [10.5,12.0]"), "{}", run.stdout);
}

#[test]
fn text_gives_tables_and_charts_their_structure() {
    use pptdif_fixtures::{RawDeck, RawSlide, chart_frame, frame, uri};
    let cell = |attrs: &str, paragraphs: &[&str]| {
        let body: Vec<String> = paragraphs.iter().map(|p| format!("<a:p><a:r><a:t>{p}</a:t></a:r></a:p>")).collect();
        format!("<a:tc{attrs}><a:txBody><a:bodyPr/>{}</a:txBody><a:tcPr/></a:tc>", body.concat())
    };
    let rows = [
        [cell(r#" gridSpan="2""#, &["FY | 2025"]), cell(r#" hMerge="1""#, &[""])],
        [cell("", &["Sales", "net"]), cell("", &[""])],
    ];
    let rows: Vec<String> = rows.iter().map(|r| format!(r#"<a:tr h="1">{}</a:tr>"#, r.concat())).collect();
    let grid = r#"<a:tblGrid><a:gridCol w="1"/><a:gridCol w="1"/></a:tblGrid>"#;
    let table = frame(4, "Table 3", uri::TABLE, &format!("<a:tbl><a:tblPr/>{grid}{}</a:tbl>", rows.concat()));
    let chart = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:ser>
        <c:tx><c:v>Revenue</c:v></c:tx>
        <c:cat><c:strRef><c:strCache><c:pt idx="0"><c:v>Seoul, Korea</c:v></c:pt><c:pt idx="1"><c:v>Busan</c:v></c:pt><c:pt idx="2"><c:v>Daegu</c:v></c:pt></c:strCache></c:strRef></c:cat>
        <c:val><c:numRef><c:numCache><c:formatCode>#,##0.0</c:formatCode><c:ptCount val="3"/><c:pt idx="0"><c:v>1456.78</c:v></c:pt><c:pt idx="1" formatCode="0%"><c:v>0.5</c:v></c:pt></c:numCache></c:numRef></c:val>
        </c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;
    let slide = RawSlide::new(1, &format!("{table}{}", chart_frame(5, "Chart 4", "rIdC"))).part(
        "rIdC",
        "chart",
        "charts/chart1.xml",
        chart.as_bytes(),
    );
    let work = Work::new();
    let deck = work.file("structured.pptx", &RawDeck::new().slide(slide).to_bytes());

    let env = envelope(&pptdif(["text", s(&deck)]));
    let shapes = env["result"]["slides"][0]["shapes"].as_array().unwrap();
    assert_eq!(
        shapes[0]["table"],
        serde_json::json!({"rows": [
            [
                {"text": "FY | 2025", "paragraphs": ["FY | 2025"], "span": [2, 1], "merged": false},
                {"text": "", "paragraphs": [""], "span": [1, 1], "merged": true},
            ],
            [
                {"text": "Sales net", "paragraphs": ["Sales", "net"], "span": [1, 1], "merged": false},
                {"text": "", "paragraphs": [""], "span": [1, 1], "merged": false},
            ],
        ]})
    );
    assert!(shapes[0].get("chart").is_none());
    assert_eq!(
        shapes[1]["chart"],
        serde_json::json!({"title": null, "series": [{
            "name": "Revenue",
            "formatCode": "#,##0.0",
            "points": [
                {"category": "Seoul, Korea", "value": 1456.78},
                {"category": "Busan", "value": 0.5, "formatCode": "0%"},
                {"category": "Daegu", "value": null},
            ],
        }]})
    );
    // The flattened lines stay as they were, in JSON and as text.
    assert_eq!(shapes[0]["paragraphs"][0]["text"], "FY | 2025 | ");
    let text = pptdif(["text", s(&deck), "--format", "text"]);
    assert!(
        text.stdout.ends_with(
            "  Table 3\tFY | 2025 | \n  Table 3\tSales net | \n  Chart 4\tRevenue: Seoul, Korea 1456.78, Busan 0.5, Daegu -\n"
        ),
        "{}",
        text.stdout
    );
}

#[test]
fn the_html_report_goes_to_a_file_and_never_over_a_deck() {
    let work = Work::new();
    let base = work.basic();
    let edited = pptdif_fixtures::basic().slide(pptdif_fixtures::content_slide("Next steps", &["Order railings"]));
    let other = work.file("edited.pptx", &edited.to_bytes());
    let report = work.0.join("report.html");

    let missing = pptdif(["compare", s(&base), s(&other), "--format", "html"]);
    assert_eq!((missing.code, envelope(&missing)["error"]["code"].clone()), (1, Value::from("invalid_argument")));

    let run = pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&report), "--no-images"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    let env = envelope(&run);
    assert_eq!(env["result"]["summary"]["slidesOnlyOther"], 1);
    let html = std::fs::read_to_string(&report).unwrap();
    assert!(html.starts_with("<!doctype html>") && html.contains("Next steps"));

    // An existing file needs --force; a compared deck is never replaced.
    let again = pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&report), "--no-images"]);
    assert_eq!(envelope(&again)["error"]["code"], "output_exists");
    let forced =
        pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&report), "--force", "--no-images"]);
    assert_eq!(forced.code, 0);
    let deck_before = std::fs::read(&other).unwrap();
    let over = pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&other), "--force"]);
    assert_eq!(envelope(&over)["error"]["code"], "output_exists");
    assert_eq!(std::fs::read(&other).unwrap(), deck_before);

    for flag in ["--images", "--no-images"] {
        let images = pptdif(["compare", s(&base), s(&other), flag]);
        assert_eq!(envelope(&images)["error"]["code"], "invalid_argument");
    }
}

#[test]
fn the_html_report_collapses_unchanged_slides() {
    let work = Work::new();
    let base = work.basic();
    let edited = pptdif_fixtures::basic().slide(pptdif_fixtures::content_slide("Next steps", &["Order railings"]));
    let other = work.file("edited.pptx", &edited.to_bytes());
    let report = work.0.join("report.html");
    let run = pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&report), "--no-images"]);
    assert_eq!(run.code, 0);
    let html = std::fs::read_to_string(&report).unwrap();

    // Every unchanged slide is a closed <details>; the added slide stays open.
    let sections: Vec<&str> = html.split("<section class=\"pair ").skip(1).collect();
    let same: Vec<&&str> = sections.iter().filter(|s| s.starts_with("same\"")).collect();
    assert!(!same.is_empty());
    assert!(same.iter().all(|s| s.contains("\"><details><summary><h2>") && s.contains("</details></section>")));
    assert!(!html.contains("<details open"));
    let added = sections.iter().find(|s| s.contains("Next steps")).unwrap();
    assert!(added.starts_with("added\"") && !added.contains("<details>"));
    assert!(html.contains(r#"id="expand""#));

    // The slide list shows the run of unchanged slides as one line and keeps
    // the added slide outside it.
    let nav = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
    let run = &nav[nav.find(r#"<div class="run"><div class="fold">"#).expect("folded run")..];
    let run = &run[..run.find("</a></div>").unwrap() + 4];
    assert!(run.contains(&format!("같은 슬라이드 {}장", same.len())));
    assert_eq!(run.matches(r#"class="same""#).count(), same.len());
    assert!(!run.contains("Next steps") && nav.contains("Next steps"));
}

#[test]
fn failures_carry_a_stable_code() {
    let work = Work::new();
    let missing = work.0.join("missing.pptx");
    let run = pptdif(["inspect", s(&missing)]);
    assert_eq!((run.code, run.stderr.as_str()), (1, ""));
    assert_eq!(envelope(&run)["error"]["code"], "file_not_found");

    let junk = work.file("junk.pptx", b"plain text");
    let run = pptdif(["inspect", s(&junk), "--format", "text"]);
    assert_eq!(run.code, 1);
    // Failures stay JSON even when text was asked for.
    assert_eq!(envelope(&run)["error"]["code"], "invalid_archive");
}

#[test]
fn a_hard_link_to_a_deck_is_the_deck() {
    let work = Work::new();
    let base = work.basic();
    let other = work.file("other.pptx", &pptdif_fixtures::basic().to_bytes());
    let link = work.0.join("link.html");
    std::fs::hard_link(&other, &link).unwrap();
    let before = std::fs::read(&other).unwrap();
    let run = pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&link), "--force", "--no-images"]);
    assert_eq!(envelope(&run)["error"]["code"], "output_exists");
    assert_eq!(std::fs::read(&other).unwrap(), before);
}

#[test]
fn the_report_shows_what_slide_and_kind_select() {
    let work = Work::new();
    let base = work.basic();
    let edited = pptdif_fixtures::basic().slide(pptdif_fixtures::content_slide("Next steps", &["Order railings"]));
    let other = work.file("edited.pptx", &edited.to_bytes());
    let report = work.0.join("one.html");
    let run =
        pptdif(["compare", s(&base), s(&other), "--format", "html", "-o", s(&report), "--slide", "1", "--no-images"]);
    assert_eq!(run.code, 0);
    let html = std::fs::read_to_string(&report).unwrap();
    assert!(html.contains("Quarterly review") && !html.contains("Next steps"));
}

#[test]
fn a_rewritten_slide_is_marked_for_review_in_all_formats() {
    use pptdif_fixtures::{RawDeck, RawSlide, text_shape};
    let dir = Work::new();
    let write = |name, text| {
        dir.file(
            name,
            &RawDeck::new()
                .slide(RawSlide::new(1, &text_shape(2, "End", None, text)))
                .slide(RawSlide::new(
                    1,
                    &text_shape(3, "Note", None, &format!("Travel reimbursement guidelines {name}")),
                ))
                .to_bytes(),
        )
    };
    let a = write("a.pptx", "Annual science festival 2011");
    let b = write("b.pptx", "Annual science festival 2012");
    let report = dir.0.join("pairs.html");
    let result = envelope(&pptdif(["compare", s(&a), s(&b), "--limit", "1"]));
    assert_eq!(result["result"]["slides"][0]["inferred"], true);
    assert_eq!(result["result"]["slides"][1]["inferred"], true);
    let text = pptdif(["compare", s(&a), s(&b), "--format", "text", "--limit", "1"]);
    assert_eq!(text.stdout.matches("inferred").count(), 2);
    assert!(!text.stdout.contains("\tsame\t"));
    let html = pptdif(["compare", s(&a), s(&b), "--format", "html", "--no-images", "-o", s(&report)]);
    assert_eq!(html.code, 0);
    assert!(std::fs::read_to_string(report).unwrap().contains("[추정 매칭]"));
}

/// The deck itself is a kind of its own, in the counts and in `--kind`.
#[test]
fn what_changed_in_the_deck_itself_is_a_kind() {
    let work = Work::new();
    let of_size = |cx: u32| {
        let size = format!(r#"<p:sldSz cx="{cx}" cy="6858000"/>"#);
        pptdif_fixtures::basic().presentation_xml(&size).to_bytes()
    };
    let (base, other) = (work.file("a.pptx", &of_size(9_144_000)), work.file("b.pptx", &of_size(12_192_000)));
    let env = envelope(&pptdif(["compare", s(&base), s(&other), "--kind", "deck"]));
    assert_eq!(env["result"]["summary"]["changes"]["deck"], 1);
    assert_eq!((&env["result"]["listed"], &env["warnings"]), (&Value::from(1), &serde_json::json!([])));
    let object = &env["result"]["objects"][0];
    assert_eq!((&object["kind"], &object["properties"][0]["name"]), (&"deck".into(), &"slideSize".into()));

    let others = envelope(&pptdif(["compare", s(&base), s(&other), "--kind", "theme"]));
    assert_eq!(others["result"]["listed"], 0);
}

/// `inspect` and `text` name what they don't show. `compare` lists it, so it
/// has nothing to warn of.
#[test]
fn what_is_not_shown_is_named_where_it_is_not_compared() {
    let work = Work::new();
    let all = work.file("all.pptx", &pptdif_fixtures::everything().to_bytes());
    for command in ["inspect", "text"] {
        let env = envelope(&pptdif([command, s(&all)]));
        assert_eq!(env["warnings"].as_array().unwrap().len(), 1, "{}", env["warnings"]);
        assert_eq!(env["warnings"][0]["code"], "not_compared");
        let message = env["warnings"][0]["message"].as_str().unwrap();
        assert!(message.contains("not shown here: ") && message.contains("embedded or linked object"), "{message}");
    }
    let env = envelope(&pptdif(["compare", s(&all), s(&all)]));
    assert_eq!((&env["warnings"], &env["result"]["listed"]), (&serde_json::json!([]), &0.into()));
}

/// A name in the file can't end a record of the listing, or start one.
#[test]
fn a_name_with_a_line_break_stays_on_its_line() {
    let work = Work::new();
    let showing = |slide: usize| {
        let name = "Short&#10;warning&#9;none&#x2028;";
        let show = format!(
            r#"<p:custShowLst><p:custShow name="{name}" id="0"><p:sldLst><p:sld r:id="rId{}"/></p:sldLst></p:custShow></p:custShowLst>"#,
            slide + 1
        );
        pptdif_fixtures::basic().presentation_xml(&show).to_bytes()
    };
    let (base, other) = (work.file("a.pptx", &showing(1)), work.file("b.pptx", &showing(2)));
    let run = pptdif(["compare", s(&base), s(&other), "--format", "text"]);
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{}", run.stdout);
    assert!(lines[1].contains(r"customShows.Short\nwarning\tnone\u{2028}: "), "{}", lines[1]);
}

/// Every command takes groups nested as deep as a deck may nest them, whatever
/// stack the program gets: Windows gives it 1 MB. Half of that here, since what
/// a call needs differs from one computer to another.
#[test]
fn groups_nested_as_deep_as_can_be_work() {
    use pptdif_fixtures::{RawDeck, RawSlide, group, text_shape};
    let small_stack = |args: &[&str]| {
        let exe = env!("CARGO_BIN_EXE_pptdif");
        let mut command = if cfg!(unix) {
            let mut shell = Command::new("sh");
            shell.args(["-c", r#"ulimit -s 512 && exec "$0" "$@""#, exe]);
            shell
        } else {
            Command::new(exe)
        };
        let out = command.args(args).env("PPTDIF_NO_UPDATE_CHECK", "1").output().unwrap();
        (out.status.code().expect("it ended by itself"), String::from_utf8(out.stdout).unwrap())
    };
    let work = Work::new();
    let nested = |name: &str, groups: u32, text: &str| {
        let groups = (0..groups).fold(text_shape(5, "Deep", None, text), |inner, n| group(100 + n, "Group", &inner));
        let title = text_shape(2, "Title 1", Some(("title", 0)), "Sales");
        work.file(name, &RawDeck::new().slide(RawSlide::new(1, &format!("{title}{groups}"))).to_bytes())
    };
    let fits = |groups: &u32| {
        let (code, said) = small_stack(&["inspect", s(&nested("a.pptx", *groups, "Net sales rose"))]);
        assert!(code == 0 || said.contains("nests deeper than"), "{said}");
        code == 0
    };
    let deepest = (0..=256).rev().find(fits).unwrap();
    assert!(deepest > 200, "{deepest}");
    let (a, b) = (work.0.join("a.pptx"), nested("b.pptx", deepest, "Net sales fell"));
    let report = work.0.join("report.html");
    let (code, said) = small_stack(&["text", s(&a), "--format", "text"]);
    assert!(code == 0 && said.contains("Net sales rose"), "{said}");
    let (code, said) = small_stack(&["compare", s(&a), s(&b), "--format", "text"]);
    assert!(code == 0 && said.contains("Net sales rose => Net sales fell"), "{said}");
    let (code, said) = small_stack(&["compare", s(&a), s(&b), "--format", "html", "--no-images", "-o", s(&report)]);
    assert_eq!(code, 0, "{said}");
    // On the slides, not only in the page's data.
    let html = std::fs::read_to_string(&report).unwrap();
    let slides = &html[..html.find(r#"id="diffs""#).unwrap()];
    assert!(slides.contains("Net sales rose<") && slides.contains("Net sales fell<"));
}

#[test]
fn text_says_which_slides_are_hidden() {
    let work = Work::new();
    let slide = |title: &str| pptdif_fixtures::content_slide(title, &[]);
    let raw = pptdif_fixtures::RawDeck::new().slide(slide("Shown")).slide(slide("Left out").hidden());
    let deck = work.file("deck.pptx", &raw.to_bytes());
    let slides = &envelope(&pptdif(["text", s(&deck)]))["result"]["slides"];
    assert_eq!((&slides[0]["hidden"], &slides[1]["hidden"]), (&Value::Bool(false), &Value::Bool(true)));
    let listing = pptdif(["text", s(&deck), "--format", "text"]).stdout;
    let slides: Vec<&str> = listing.lines().filter(|line| line.starts_with("slide")).collect();
    assert_eq!(slides, ["slide 1\tid 256", "slide 2\tid 257\thidden"]);
}

#[test]
fn the_listing_names_a_moved_slide() {
    let work = Work::new();
    let deck = |name: &str, titles: [&str; 4]| {
        let slides = titles.map(|title| pptdif_fixtures::content_slide(title, &[&format!("What to know of {title}")]));
        work.file(
            name,
            &slides.into_iter().fold(pptdif_fixtures::RawDeck::new(), pptdif_fixtures::RawDeck::slide).to_bytes(),
        )
    };
    let a = deck("a.pptx", ["Rent", "Travel", "Training", "Styles"]);
    let b = deck("b.pptx", ["Styles", "Rent", "Travel", "Training"]);
    let run = pptdif(["compare", s(&a), s(&b), "--format", "text"]);
    assert!(run.stdout.contains("\tslide\tmoved\tslide 4 -> slide 1\tStyles\n"), "{}", run.stdout);
}

/// One word for what became of a thing, whether it is on a slide or not, and
/// the text of what only moved, so that one sees which it was.
#[test]
fn the_listing_uses_one_word_for_each_status() {
    use pptdif_fixtures::{RawSlide, table};
    let work = Work::new();
    let rows: [&[&str]; 4] = [&["Item", "Won"], &["Rent", "120"], &["Travel", "80"], &["Training", "45"]];
    let deck = |rows: &[&[&str]], layouts: &[&str], name| {
        let slide = RawSlide::new(1, &table(4, "Costs", rows));
        work.file(name, &pptdif_fixtures::RawDeck::new().layout_names(layouts).slide(slide).to_bytes())
    };
    let a = deck(&rows, &["Title Slide", "Title and Content", "Two Content"], "a.pptx");
    let b = deck(&[rows[0], rows[3], rows[1], rows[2]], &["Title Slide", "Title and Content", "Blank"], "b.pptx");
    let listing = pptdif(["compare", s(&a), s(&b), "--format", "text"]).stdout;
    let lines: Vec<Vec<&str>> = listing.lines().skip(1).map(|line| line.split('\t').skip(1).collect()).collect();
    assert_eq!(
        lines,
        [
            vec!["table pair", "Costs -> Costs", "8 cells compared"],
            vec!["table", "moved", "slide 1 Costs row 4 -> slide 1 Costs row 2", "Training | 45"],
            vec!["layout", "removed"],
            vec!["layout", "added"],
        ],
        "{listing}"
    );
}

/// What can be told of the output before a deck is read is told then: the one
/// named here is none, and nobody notices.
#[test]
fn an_output_with_no_place_to_go_fails_first() {
    let work = Work::new();
    let junk = work.file("junk.pptx", b"not a deck");
    let old = work.file("old.html", b"the last report");
    let output = |path: &str, force: bool| {
        let run = if force {
            pptdif(["compare", s(&junk), s(&junk), "-o", path, "--force"])
        } else {
            pptdif(["compare", s(&junk), s(&junk), "-o", path])
        };
        assert_eq!((run.code, run.stderr.as_str()), (1, ""));
        envelope(&run)["error"].clone()
    };
    let slash = format!("{}/", s(&work.0.join("new")));
    let missing = work.0.join("missing").join("report.html");
    for force in [false, true] {
        for (path, says) in [(s(&work.0), "names a folder"), (&slash, "names a folder"), (s(&missing), "no folder")] {
            let error = output(path, force);
            assert_eq!(error["code"], "invalid_argument", "{path}");
            assert!(error["message"].as_str().unwrap().contains(says), "{error}");
            assert!(!error["hint"].as_str().unwrap().contains("--force"), "{error}");
        }
    }
    assert_eq!(output(s(&old), false)["code"], "output_exists");
    assert_eq!(output(s(&old), true)["code"], "invalid_archive", "nothing is wrong with the output");
    assert_eq!(output(s(&junk), true)["code"], "output_exists", "a deck");
    assert_eq!(std::fs::read(&old).unwrap(), b"the last report");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let link = work.0.join("link.html");
        symlink("nowhere.html", &link).unwrap();
        assert!(output(s(&link), true)["message"].as_str().unwrap().contains("leads nowhere"));
        std::fs::remove_file(&link).unwrap();
        let closed = work.0.join("closed");
        std::fs::create_dir(&closed).unwrap();
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(output(s(&closed.join("report.html")), false)["code"], "io_error");
    }
    let mut left: Vec<_> = std::fs::read_dir(&work.0).unwrap().map(|e| e.unwrap().file_name()).collect();
    left.retain(|name| name != "closed");
    left.sort();
    assert_eq!(left, ["junk.pptx", "old.html"]);
}

/// A disk that takes no more than the first 1,024 bytes of a file, or 512, as
/// some shells count: the write fails in the middle, behind the old report or
/// over it.
#[cfg(unix)]
#[test]
fn a_write_that_fails_leaves_what_was_there() {
    let work = Work::new();
    let deck = |name: &str, word: &str| {
        let slides =
            (1..=20).map(|n| pptdif_fixtures::content_slide(&format!("Year {n}"), &[&format!("{word} of {n}")]));
        let deck = slides.fold(pptdif_fixtures::RawDeck::new(), pptdif_fixtures::RawDeck::slide);
        work.file(name, &deck.to_bytes())
    };
    let (base, other) = (deck("a.pptx", "Costs"), deck("b.pptx", "Sales"));
    let folder = work.0.join("reports");
    std::fs::create_dir(&folder).unwrap();
    let report = folder.join("report.txt");
    let run = |shell: &str| {
        let out = Command::new("sh")
            .args(["-c", &format!(r#"trap '' XFSZ; {shell} exec "$0" "$@""#), env!("CARGO_BIN_EXE_pptdif"), "compare"])
            .args([&base, &other])
            .args(["--format", "text", "--force", "-o", s(&report)])
            .env("PPTDIF_NO_UPDATE_CHECK", "1")
            .output()
            .unwrap();
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    assert_eq!(run("ulimit -f 1;")["error"]["code"], "io_error");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "no half of a new one");
    for length in [0, 300, 40_000] {
        let old: Vec<u8> = (b'a'..=b'z').cycle().take(length).collect();
        std::fs::write(&report, &old).unwrap();
        let error = &run("ulimit -f 1;")["error"];
        assert_eq!(error["code"], "io_error");
        assert!(!error["message"].as_str().unwrap().contains("lost"), "{error}");
        assert!(std::fs::read(&report).unwrap() == old, "an old report of {length} bytes");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "and no other file");
    }
    assert_eq!(run("")["ok"], true);
    let text = std::fs::read_to_string(&report).unwrap();
    assert!(text.len() > 1_024 && text.contains("Sales of 20") && !text.contains("xyz"), "{text}");
}

/// A deck with a drawing that cannot be read, which is a warning.
fn half_read() -> Vec<u8> {
    let mut members = pptdif_fixtures::members(&pptdif_fixtures::everything().to_bytes());
    let (_, drawing) = members.iter_mut().find(|(name, _)| name == "ppt/drawings/vmlDrawing1.vml").unwrap();
    *drawing = b"<xml><v:shape></xml>".to_vec();
    pptdif_fixtures::stored(&members)
}

#[test]
fn a_warning_and_an_error_say_whose_they_are() {
    let work = Work::new();
    for folder in ["old", "new"] {
        std::fs::create_dir(work.0.join(folder)).unwrap();
    }
    let whole = pptdif_fixtures::everything().to_bytes();
    let (old, new) = (work.file("old/deck.pptx", &half_read()), work.file("new/deck.pptx", &whole));
    let unread = "pptdif does not compare what it cannot read: ppt/drawings/vmlDrawing1.vml";
    let warnings = |args: [&str; 3]| envelope(&pptdif(args))["warnings"].clone();
    // One name for both files.
    let base = serde_json::json!([{
        "code": "not_compared", "message": format!("deck.pptx (base): {unread}"), "deck": "base",
    }]);
    assert_eq!(warnings(["compare", s(&old), s(&new)]), base);
    let last = work.file("last.pptx", &whole);
    let other = serde_json::json!([{
        "code": "not_compared", "message": format!("deck.pptx: {unread}"), "deck": "other",
    }]);
    assert_eq!(warnings(["compare", s(&last), s(&old)]), other);
    // One deck by itself.
    let shown = warnings(["inspect", s(&old), "--format=json"]);
    assert_eq!((&shown[0]["message"], shown[0].get("deck")), (&Value::from(unread), None));

    let junk = work.file("junk.pptx", b"not a deck");
    let error = |args: [&str; 3]| envelope(&pptdif(args))["error"]["message"].as_str().unwrap().to_owned();
    assert!(error(["compare", s(&last), s(&junk)]).starts_with("junk.pptx: the file is not"));
    // By how it begins: a deck may be called like the start of a part's name.
    let mut damaged = pptdif_fixtures::members(&whole);
    damaged.iter_mut().find(|(name, _)| name == "ppt/slides/slide1.xml").unwrap().1 = b"<p:sld".to_vec();
    work.file("p", &pptdif_fixtures::stored(&damaged));
    let run = Command::new(env!("CARGO_BIN_EXE_pptdif"))
        .args(["compare", "p", s(&last)])
        .current_dir(&work.0)
        .env("PPTDIF_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    let said: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert!(said["error"]["message"].as_str().unwrap().starts_with("p: ppt/slides/slide1.xml is not"), "{said}");
    let missing = work.0.join("missing.pptx");
    assert_eq!(error(["compare", s(&missing), s(&last)]), format!("{} does not exist", missing.display()));
}

/// Without PowerPoint the report is drawn from the decks and says so, unless
/// no slide needed an image.
#[cfg(not(windows))]
#[test]
fn a_report_without_powerpoint_says_so() {
    let work = Work::new();
    let base = work.basic();
    let other =
        work.file("b.pptx", &pptdif_fixtures::basic().slide(pptdif_fixtures::content_slide("Next", &[])).to_bytes());
    let report = work.0.join("report.html");
    let warnings = |other: &Path| {
        let run = pptdif(["compare", s(&base), s(other), "--format", "html", "-o", s(&report), "--force"]);
        envelope(&run)["warnings"].clone()
    };
    let why = "slides are drawn schematically: slide images need PowerPoint, which runs on Windows only";
    assert_eq!(warnings(&other), serde_json::json!([{"code": "images_unavailable", "message": why}]));
    let html = std::fs::read_to_string(&report).unwrap();
    assert!(html.contains("그림을 만들지 못해") && html.contains(r#"title="슬라이드 그림은 Windows에서"#));
    assert_eq!(warnings(&base), serde_json::json!([]));
}
