//! The one place pptdif starts another program: having PowerPoint export
//! slide images for the HTML report (unless `--no-images`). PowerPoint draws; it
//! never reads a deck for the comparison, which stays the same with or
//! without it.
//!
//! A hidden PowerPoint opens a copy of each deck read-only, without a window
//! and with its macros off, exports the slides the report shows as PNG into a
//! scratch folder that is removed before returning, and closes the copy.
//! PowerPoint runs one instance, which may hold the user's own presentations:
//! only the copies are closed, and PowerPoint is quit only where it was started
//! for them. A slide it gives no image of is drawn like those of a report without
//! PowerPoint; the others keep theirs.
//!
//! Two scripts for Windows PowerShell do it: `export.ps1`, and `close.ps1`, which
//! undoes what the first had to leave.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pptdif::diff::Comparison;
use pptdif::html::{Images, NoImage, SlideImage};
use pptdif::model::{DeckFormat, Presentation, Size};

/// Slide images are this many pixels wide.
const WIDTH: i64 = 1280;

const COMMON: &str = include_str!("powerpoint/common.ps1");
const EXPORT: &str = include_str!("powerpoint/export.ps1");
const CLOSE: &str = include_str!("powerpoint/close.ps1");

/// How scratch folders are called: `common.ps1` knows a copy by it.
const SCRATCH: &str = "pptdif-images-";
/// The files in one that the scripts write: what is left to undo, and what
/// went wrong.
const STATE: &str = "state.txt";
const SAID: &str = "said.txt";

/// How long `export.ps1` gets before it is ended; a dialog that waits for an
/// answer in PowerPoint would otherwise hold the command for ever: some minutes
/// to start PowerPoint and to open two decks, and some seconds for each slide.
fn limit(slides: usize) -> Duration {
    Duration::from_secs(240 + 5 * slides as u64)
}

/// How long `close.ps1` gets, and then the removal of the scratch folder, which
/// PowerPoint may hold for a moment after closing a copy.
const CLOSING: Duration = Duration::from_secs(60);
const LETTING_GO: Duration = Duration::from_secs(5);

/// The age at which a scratch folder is one that nobody will remove any more.
/// Its run was ended from outside: others wait for their turn, and those of
/// v0.0.18 and before, which didn't, had five minutes.
const FORGOTTEN: Duration = Duration::from_secs(60 * 60);

/// What came of asking PowerPoint.
#[derive(Default)]
pub struct Drawn {
    pub images: Images,
    /// The scratch folder, with copies of the decks in it, where it could not be
    /// removed.
    pub left: Option<PathBuf>,
}

impl Drawn {
    fn nothing(why: NoImage) -> Self {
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
        return Drawn::nothing(NoImage::NotWindows);
    }
    let limit = limit(slides.iter().map(Vec::len).sum());
    Host::windows().draw(files, decks, slides, limit).unwrap_or_else(|why| Drawn::nothing(NoImage::Said(why)))
}

/// Where the scripts run.
struct Host {
    /// Windows PowerShell 5.1, which comes with Windows.
    shell: PathBuf,
    /// The folder for temporary files.
    temp: PathBuf,
}

impl Host {
    fn windows() -> Self {
        // By its full path: one that PATH leads to need not be Windows' own.
        let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        Self { shell: windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"), temp: std::env::temp_dir() }
    }

    fn draw(
        &self,
        files: [&Path; 2],
        decks: [&Presentation; 2],
        slides: [Vec<usize>; 2],
        limit: Duration,
    ) -> Result<Drawn, String> {
        let _turn = self.turn();
        let folder = tempfile::Builder::new()
            .prefix(SCRATCH)
            .tempdir_in(&self.temp)
            .map_err(|e| format!("cannot make a scratch folder: {e}"))?;
        let [first, second] = slides;
        let jobs =
            [job(folder.path(), "1", files[0], decks[0], first)?, job(folder.path(), "2", files[1], decks[1], second)?];
        let why = self.run(EXPORT, folder.path(), &jobs, limit);
        if folder.path().join(STATE).exists() {
            self.run(CLOSE, folder.path(), &jobs, CLOSING);
        }
        let [base, other] = jobs.map(|job| exported(&job));
        let left = (!removed(folder.path(), LETTING_GO)).then(|| folder.path().to_owned());
        self.clear(FORGOTTEN);
        Ok(Drawn { images: Images { base, other, why }, left })
    }

    /// Waits until no other pptdif has PowerPoint draw, and keeps the next one
    /// waiting while what this gives is held. PowerPoint is one for all of them,
    /// so one could give back the setting for macros, or quit, under another.
    /// Without a file to lock it goes on: two at once are rare.
    fn turn(&self) -> Option<File> {
        let path = self.temp.join("pptdif-powerpoint.lock");
        let file = OpenOptions::new().write(true).create(true).truncate(false).open(path).ok()?;
        file.lock().ok().map(|()| file)
    }

    /// Removes the scratch folders that runs before this one could not, with the
    /// copies of decks in them.
    fn clear(&self, forgotten: Duration) {
        for entry in std::fs::read_dir(&self.temp).into_iter().flatten().flatten() {
            let age = || entry.metadata().ok()?.modified().ok()?.elapsed().ok();
            if entry.file_name().to_string_lossy().starts_with(SCRATCH) && age().is_some_and(|age| age >= forgotten) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    /// Runs a script over both jobs to its end, or ends it at `limit`: why there
    /// are no images, or not all, if anything went wrong.
    fn run(&self, script: &str, folder: &Path, jobs: &[Job; 2], limit: Duration) -> Option<NoImage> {
        let said = folder.join(SAID);
        let mut command = Command::new(&self.shell);
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg(format!("{COMMON}{script}"))
            .env("PPTDIF_STATE", folder.join(STATE))
            .env("PPTDIF_SAID", &said);
        for (k, job) in (1..).zip(jobs) {
            let list: Vec<String> = job.slides.iter().map(ToString::to_string).collect();
            command
                .env(format!("PPTDIF_DECK{k}"), &job.deck)
                .env(format!("PPTDIF_SLIDES{k}"), list.join(","))
                .env(format!("PPTDIF_OUT{k}"), &job.out)
                .env(format!("PPTDIF_WIDTH{k}"), job.width.to_string())
                .env(format!("PPTDIF_HEIGHT{k}"), job.height.to_string());
        }
        let ended = |e: std::io::Error| Some(NoImage::Said(format!("PowerShell failed: {e}")));
        let mut child = match command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(child) => child,
            Err(e) => return ended(e),
        };
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() > limit => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Some(NoImage::TooLong(limit));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(e) => return ended(e),
            }
        };
        let said = std::fs::read_to_string(said).unwrap_or_default();
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        match status.code() {
            Some(3) => Some(NoImage::NoPowerPoint),
            Some(0) if said.is_empty() => None,
            _ => {
                let said = if said.is_empty() { "no reason given" } else { &said };
                Some(NoImage::Said(format!("PowerPoint did not export them ({said})")))
            }
        }
    }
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
mod tests;
