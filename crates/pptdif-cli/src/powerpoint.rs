//! The one place pptdif starts another program: having PowerPoint export
//! slide images for the HTML report (unless `--no-images`). PowerPoint draws; it
//! never reads a deck for the comparison, which stays the same with or
//! without it.
//!
//! A hidden PowerPoint opens a copy of each deck read-only, without a window
//! and with its macros off, exports the slides the report shows as PNG into a
//! scratch folder that is removed before returning, and closes the copy.
//! PowerPoint runs one instance, which may hold the user's own presentations:
//! only the copies are closed, and PowerPoint is quit only when nothing else is
//! open. A slide it gives no image of is drawn like those of a report without
//! PowerPoint; the others keep theirs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pptdif::diff::Comparison;
use pptdif::html::{Images, SlideImage};
use pptdif::model::{DeckFormat, Presentation, Size};

/// Slide images are this many pixels wide.
const WIDTH: i64 = 1280;

/// Exports the slides of both decks in one PowerPoint session: starting
/// PowerPoint takes most of the time (45 seconds cold, observed 2026-11-26), so
/// it is paid once. Everything the script is told comes in the environment, so
/// nothing in a path is ever read as code.
const EXPORT: &str = r"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$app = New-Object -ComObject PowerPoint.Application
# No macro of a deck runs while it is drawn (msoAutomationSecurityForceDisable).
# PowerPoint may be the user's own, so what it allowed goes back afterwards; the
# file keeps it in case this script is ended before.
$security = [int]$app.AutomationSecurity
[IO.File]::WriteAllText($env:PPTDIF_SECURITY, [string]$security)
$app.AutomationSecurity = 3
# Only the first failure is told: a full pipe would hold the script.
$told = $false
try {
  foreach ($k in 1, 2) {
    $path = [Environment]::GetEnvironmentVariable('PPTDIF_DECK' + $k)
    $slides = [Environment]::GetEnvironmentVariable('PPTDIF_SLIDES' + $k)
    if (-not $path -or -not $slides) { continue }
    $out = [Environment]::GetEnvironmentVariable('PPTDIF_OUT' + $k)
    $width = [int][Environment]::GetEnvironmentVariable('PPTDIF_WIDTH' + $k)
    $height = [int][Environment]::GetEnvironmentVariable('PPTDIF_HEIGHT' + $k)
    try {
      # ReadOnly, not Untitled, no window.
      $deck = $app.Presentations.Open($path, -1, 0, 0)
    } catch {
      if (-not $told) { $told = $true; [Console]::Error.WriteLine($_.Exception.Message) }
      continue
    }
    try {
      foreach ($n in $slides.Split(',')) {
        try {
          $slide = $deck.Slides.Item([int]$n)
          $slide.Export((Join-Path $out ($n + '.png')), 'PNG', $width, $height)
        } catch {
          if (-not $told) { $told = $true; [Console]::Error.WriteLine($_.Exception.Message) }
          continue
        }
        # Query the layout after export. A failed measurement must not
        # discard the image or any other table's measurements.
        $layouts = @{}
        foreach ($shape in $slide.Shapes) {
          try {
            if ($shape.HasTable -ne -1) { continue }
            $rows = $shape.Table.Rows
            $cols = $shape.Table.Columns
            $layouts[[string]$shape.Id] = @{
              x = [long]($shape.Left * 12700)
              y = [long]($shape.Top * 12700)
              cx = [long]($shape.Width * 12700)
              cy = [long]($shape.Height * 12700)
              heights = @(for ($i=1; $i -le $rows.Count; $i++) { [long]($rows.Item($i).Height * 12700) })
              widths = @(for ($i=1; $i -le $cols.Count; $i++) { [long]($cols.Item($i).Width * 12700) })
            }
          } catch { continue }
        }
        if ($layouts.Count) {
          $json = ConvertTo-Json -InputObject $layouts -Depth 4 -Compress
          [IO.File]::WriteAllText((Join-Path $out ($n + '.json')), $json)
        }
      }
    } finally { $deck.Close() }
  }
} finally {
  $app.AutomationSecurity = $security
  if ($app.Presentations.Count -eq 0) { $app.Quit() }
}
";

/// Closes the copies that [`EXPORT`] opened and was ended with, and undoes what
/// it had changed.
const CLOSE: &str = r"
$ErrorActionPreference = 'Stop'
$app = New-Object -ComObject PowerPoint.Application
foreach ($deck in @($app.Presentations)) {
  if ($deck.FullName -eq $env:PPTDIF_DECK1 -or $deck.FullName -eq $env:PPTDIF_DECK2) { $deck.Close() }
}
if (Test-Path -LiteralPath $env:PPTDIF_SECURITY) {
  $app.AutomationSecurity = [int][IO.File]::ReadAllText($env:PPTDIF_SECURITY)
}
if ($app.Presentations.Count -eq 0) { $app.Quit() }
";

/// How long [`EXPORT`] gets before it is ended; a dialog that waits for an
/// answer in PowerPoint would otherwise hold the command for ever: some minutes
/// to start PowerPoint and to open two decks, and some seconds for each slide.
fn limit(slides: usize) -> Duration {
    Duration::from_secs(240 + 5 * slides as u64)
}

/// How long [`CLOSE`] gets, and then the removal of the scratch folder, which
/// PowerPoint may hold for a moment after closing a copy.
const CLOSING: Duration = Duration::from_secs(30);
const LETTING_GO: Duration = Duration::from_secs(5);

/// What came of asking PowerPoint.
#[derive(Default)]
pub struct Drawn {
    pub images: Images,
    /// The scratch folder, with copies of the decks in it, where it could not be
    /// removed.
    pub left: Option<PathBuf>,
}

impl Drawn {
    fn nothing(why: String) -> Self {
        Self { images: Images { why: Some(why), ..Images::default() }, left: None }
    }
}

/// Images of the slides that the report of `comparison` draws open.
pub fn slide_images(files: [&Path; 2], decks: [&Presentation; 2], comparison: &Comparison) -> Drawn {
    let slides = Images::wanted(comparison);
    if slides.iter().all(Vec::is_empty) {
        return Drawn::default();
    }
    if !cfg!(windows) {
        return Drawn::nothing("slide images need PowerPoint, which runs on Windows only".to_owned());
    }
    draw(files, decks, slides).unwrap_or_else(Drawn::nothing)
}

fn draw(files: [&Path; 2], decks: [&Presentation; 2], slides: [Vec<usize>; 2]) -> Result<Drawn, String> {
    let folder = tempfile::Builder::new()
        .prefix("pptdif-images-")
        .tempdir()
        .map_err(|e| format!("cannot make a scratch folder: {e}"))?;
    let [first, second] = slides;
    let limit = limit(first.len() + second.len());
    let jobs =
        [job(folder.path(), "1", files[0], decks[0], first)?, job(folder.path(), "2", files[1], decks[1], second)?];
    let why = run(EXPORT, folder.path(), &jobs, limit).unwrap_or_else(|why| {
        // What it was about to do, a second and short run does.
        let _ = run(CLOSE, folder.path(), &jobs, CLOSING);
        Some(why)
    });
    let [base, other] = jobs.map(|job| exported(&job));
    let left = (!removed(folder.path(), LETTING_GO)).then(|| folder.path().to_owned());
    Ok(Drawn { images: Images { base, other, why }, left })
}

/// One deck's export: the copy's path as COM takes it, the slides, and where
/// their images go.
struct Job {
    deck: String,
    slides: Vec<usize>,
    out: PathBuf,
    width: i64,
    height: i64,
}

/// A path as COM takes it: `canonicalize` gives `\\?\C:\...` and
/// `\\?\UNC\server\share\...`, which PowerPoint refuses.
fn com_path(path: &Path) -> String {
    let text = path.display().to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
    }
}

/// What the copy is called: PowerPoint goes by the ending, and refuses a deck
/// with macros that is named like one without. The user's own file may be named
/// in any way.
const fn copy_name(format: DeckFormat) -> &'static str {
    match format {
        DeckFormat::Pptx => "deck.pptx",
        DeckFormat::Pptm => "deck.pptm",
        DeckFormat::Potx => "deck.potx",
        DeckFormat::Potm => "deck.potm",
        DeckFormat::Ppsx => "deck.ppsx",
        DeckFormat::Ppsm => "deck.ppsm",
    }
}

fn job(folder: &Path, name: &str, file: &Path, deck: &Presentation, slides: Vec<usize>) -> Result<Job, String> {
    // PowerPoint opens a copy: the deck itself may be open in PowerPoint,
    // and closing it there would close the user's window.
    let out = folder.join(name);
    let copy = out.join(copy_name(deck.format));
    std::fs::create_dir(&out)
        .and_then(|()| std::fs::copy(file, &copy))
        .map_err(|e| format!("cannot copy {}: {e}", file.display()))?;
    let copy = std::fs::canonicalize(&copy).map_err(|e| format!("cannot resolve the copy: {e}"))?;
    let size = deck.slide_size.unwrap_or(Size { cx: 12_192_000, cy: 6_858_000 });
    Ok(Job { deck: com_path(&copy), slides, out, width: WIDTH, height: (WIDTH * size.cy / size.cx.max(1)).max(1) })
}

/// Runs a script over both jobs to its end: the first thing it had to say, if
/// anything went wrong. Fails where it was ended at `limit` or never started.
fn run(script: &str, folder: &Path, jobs: &[Job; 2], limit: Duration) -> Result<Option<String>, String> {
    // Windows PowerShell by its full path: one that PATH leads to need not be
    // Windows' own.
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let mut command = Command::new(windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("PPTDIF_SECURITY", folder.join("security.txt"));
    for (k, job) in (1..).zip(jobs) {
        let list: Vec<String> = job.slides.iter().map(ToString::to_string).collect();
        command
            .env(format!("PPTDIF_DECK{k}"), &job.deck)
            .env(format!("PPTDIF_SLIDES{k}"), list.join(","))
            .env(format!("PPTDIF_OUT{k}"), &job.out)
            .env(format!("PPTDIF_WIDTH{k}"), job.width.to_string())
            .env(format!("PPTDIF_HEIGHT{k}"), job.height.to_string());
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start PowerShell: {e}"))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "PowerPoint did not finish within {} seconds (a dialog may be open in PowerPoint)",
                    limit.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => return Err(format!("PowerShell failed: {e}")),
        }
    }
    let run = child.wait_with_output().map_err(|e| format!("PowerShell failed: {e}"))?;
    let said = String::from_utf8_lossy(&run.stderr);
    let first = said.lines().map(str::trim).find(|line| !line.is_empty());
    Ok(match first {
        Some(first) => Some(format!("PowerPoint did not export them ({first})")),
        None if run.status.success() => None,
        None => Some("PowerPoint did not export them (no reason given)".to_owned()),
    })
}

/// The images that are there, as `data:` URIs, with what was measured of the
/// tables on them. One that the script was ended in the middle of is not whole.
fn exported(job: &Job) -> HashMap<usize, SlideImage> {
    /// How every PNG ends.
    const END: &[u8] = b"IEND\xaeB`\x82";
    let read = |n: usize| {
        let bytes = std::fs::read(job.out.join(format!("{n}.png"))).ok().filter(|bytes| bytes.ends_with(END))?;
        let uri = format!("data:image/png;base64,{}", pptdif::html::base64(&bytes));
        let tables = std::fs::read(job.out.join(format!("{n}.json")))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        Some((n, SlideImage { uri, tables }))
    };
    job.slides.iter().filter_map(|&n| read(n)).collect()
}

/// Whether the folder is gone, tried again until `patience` is over.
fn removed(folder: &Path, patience: Duration) -> bool {
    let start = Instant::now();
    loop {
        match std::fs::remove_dir_all(folder) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                if start.elapsed() >= patience {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            _ => return true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn com_paths_keep_drive_and_share_roots() {
        let p = |s: &str| com_path(Path::new(s));
        assert_eq!(p(r"\\?\C:\decks\a.pptx"), r"C:\decks\a.pptx");
        assert_eq!(p(r"\\?\UNC\server\share\a.pptx"), r"\\server\share\a.pptx");
        assert_eq!(p(r"C:\decks\a.pptx"), r"C:\decks\a.pptx");
    }

    /// Five minutes for a dozen slides, as before there was a share for each,
    /// and enough for a long deck that changed throughout.
    #[test]
    fn the_limit_grows_with_the_slides() {
        assert_eq!([0, 12, 1_000].map(|slides| limit(slides).as_secs()), [240, 300, 5_240]);
    }

    /// In the order in which they run: macros off, then open; the user's own
    /// setting goes back on the way out, whichever script takes it.
    #[test]
    fn macros_are_off_before_a_deck_opens() {
        let at = |script: &str, part: &str| script.find(part).unwrap_or_else(|| panic!("no {part}"));
        let order = ["$security = [int]$app.AutomationSecurity", "$app.AutomationSecurity = 3", ".Presentations.Open("];
        let mut places = order.map(|part| at(EXPORT, part)).to_vec();
        places.push(EXPORT.rfind("} finally {").unwrap());
        places.push(at(EXPORT, "$app.AutomationSecurity = $security"));
        assert!(places.is_sorted(), "{places:?}");
        assert!(at(CLOSE, "$deck.Close()") < at(CLOSE, "$app.AutomationSecurity = [int]"));
        assert!(!CLOSE.contains(".Open("));
    }

    /// The copy is named for what the deck is, not as the user named it.
    #[test]
    fn a_copy_keeps_the_kind_of_its_deck() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("deck.of.mine");
        let deck = pptdif_fixtures::basic().to_bytes();
        std::fs::write(&file, &deck).unwrap();
        let mut read = pptdif::read_path(&file).unwrap();
        read.format = DeckFormat::Ppsm;
        let job = job(folder.path(), "1", &file, &read, vec![1]).unwrap();
        assert!(job.deck.ends_with("deck.ppsm"), "{}", job.deck);
        assert_eq!(std::fs::read(&job.deck).unwrap(), deck);
        assert_eq!((job.width, job.height), (1280, 720));
        assert!(removed(folder.path(), Duration::ZERO) && !file.exists());
    }

    /// Slide 2 has none, and the script was ended while it wrote slide 3.
    #[test]
    fn images_are_taken_slide_by_slide() {
        let folder = tempfile::tempdir().unwrap();
        let png = b"\x89PNG\r\n\x1a\n....IEND\xaeB`\x82";
        for (name, bytes) in [("1.png", &png[..]), ("3.png", &png[..15]), ("1.json", b"not json"), ("4.png", png)] {
            std::fs::write(folder.path().join(name), bytes).unwrap();
        }
        let layout = r#"{"4":{"x":1,"y":2,"cx":3,"cy":4,"widths":[5],"heights":[6]}}"#;
        std::fs::write(folder.path().join("4.json"), layout).unwrap();
        let out = folder.path().to_owned();
        let images = exported(&Job { deck: String::new(), slides: vec![1, 2, 3, 4], out, width: 1, height: 1 });
        let mut drawn: Vec<_> = images.iter().map(|(n, image)| (*n, image.tables.len())).collect();
        drawn.sort_unstable();
        assert_eq!(drawn, [(1, 0), (4, 1)]);
        assert!(images[&1].uri.starts_with("data:image/png;base64,iVBORw0KGgo"));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_stays_is_noticed() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let held = folder.path().join("held");
        std::fs::create_dir(&held).unwrap();
        std::fs::write(held.join("deck.pptx"), "a copy").unwrap();
        let mode = |mode| std::fs::set_permissions(&held, std::fs::Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        assert!(!removed(folder.path(), Duration::ZERO));
        mode(0o700);
        assert!(removed(folder.path(), Duration::ZERO));
    }
}
