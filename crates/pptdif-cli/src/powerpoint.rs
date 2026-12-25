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
//! undoes what the first had to leave. That is on record in the scratch folder,
//! and where `close.ps1` can't undo it either, or nobody is there to start it, the
//! next run does.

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

/// How scratch folders are called, with six letters or digits after it.
const SCRATCH: &str = "pptdif-images-";
/// What is in one: a folder for each copy and the images of its slides, and the
/// files that the scripts write, what is left to undo and what went wrong.
const COPIES: [&str; 2] = ["1", "2"];
const STATE: &str = "state.txt";
const SAID: &str = "said.txt";

/// How long `export.ps1` gets before it is ended; a dialog that waits for an
/// answer in PowerPoint would otherwise hold the command for ever: some minutes
/// to start PowerPoint and to open two decks, and some seconds for each slide.
fn limit(slides: usize) -> Duration {
    Duration::from_secs(240 + 5 * slides as u64)
}

/// How long `close.ps1` gets.
const CLOSING: Duration = Duration::from_secs(60);

/// The age at which a scratch folder of v0.0.18 or before is one that nobody
/// will remove any more. Those versions wait for no turn, so one may be at work;
/// they had five minutes.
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
    Host::windows().draw(files, decks, slides, limit).unwrap_or_else(Drawn::nothing)
}

/// Where the scripts run.
struct Host {
    /// Windows PowerShell 5.1, which comes with Windows.
    shell: PathBuf,
    /// The folder for temporary files.
    temp: PathBuf,
    /// What each script begins with.
    common: String,
    /// The process they work for.
    pptdif: u32,
    /// How long the removal of a folder is tried: PowerPoint may hold a copy for
    /// a moment after closing it.
    patience: Duration,
}

impl Host {
    fn windows() -> Self {
        // By its full path: one that PATH leads to need not be Windows' own.
        let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        Self {
            shell: windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
            temp: std::env::temp_dir(),
            common: COMMON.to_owned(),
            pptdif: std::process::id(),
            patience: Duration::from_secs(5),
        }
    }

    fn draw(
        &self,
        files: [&Path; 2],
        decks: [&Presentation; 2],
        slides: [Vec<usize>; 2],
        limit: Duration,
    ) -> Result<Drawn, NoImage> {
        let turn = self.turn();
        if turn.is_some() {
            for folder in std::fs::read_dir(&self.temp).into_iter().flatten().flatten().map(|entry| entry.path()) {
                if is_left_behind(&folder) {
                    self.clear(&folder);
                }
            }
        }
        let folder = tempfile::Builder::new().prefix(SCRATCH).tempdir_in(&self.temp);
        let folder = folder.map_err(|e| NoImage::NoCopy(e.to_string()))?;
        let [first, second] = slides;
        let jobs = [
            job(folder.path(), COPIES[0], files[0], decks[0], first)?,
            job(folder.path(), COPIES[1], files[1], decks[1], second)?,
        ];
        let why = self.run(EXPORT, folder.path(), &jobs, limit);
        let [base, other] = jobs.map(|job| exported(&job));
        // What stays there is for the next run.
        let folder = folder.keep();
        let left = (!self.clear(&folder)).then_some(folder);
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

    /// Undoes what a scratch folder has on record and removes it. Where that is in
    /// vain the record stays, for the next run. Whether no copy of a deck is left.
    fn clear(&self, folder: &Path) -> bool {
        let state = folder.join(STATE);
        // Without a record there may still be a copy open that keeps the folder.
        if !state.exists() && removed(folder, self.patience) {
            return true;
        }
        self.run(CLOSE, folder, &[], CLOSING);
        if state.exists() {
            COPIES.map(|copy| removed(&folder.join(copy), self.patience)) == [true, true]
        } else {
            removed(folder, self.patience)
        }
    }

    /// Runs a script over a scratch folder to its end, or ends it at `limit`: why
    /// there are no images, or not all, if anything went wrong.
    fn run(&self, script: &str, folder: &Path, jobs: &[Job], limit: Duration) -> Option<NoImage> {
        let failed = |e: std::io::Error| Some(NoImage::NoPowerShell(e.to_string()));
        let mut child = match self.command(script, folder, jobs).spawn() {
            Ok(child) => child,
            Err(e) => return failed(e),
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
                Err(e) => return failed(e),
            }
        };
        let said = std::fs::read_to_string(folder.join(SAID)).unwrap_or_default();
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        match (status.code(), said.as_str()) {
            (Some(3), _) => Some(NoImage::NoPowerPoint),
            (Some(0), "") => None,
            // A script says what stops it, so this one never got to run.
            (_, "") => Some(NoImage::NoPowerShell(status.to_string())),
            (_, "busy") => Some(NoImage::Busy),
            _ => Some(NoImage::Refused(said)),
        }
    }

    fn command(&self, script: &str, folder: &Path, jobs: &[Job]) -> Command {
        let mut command = Command::new(&self.shell);
        command
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"])
            .arg(format!("{}{script}", self.common))
            // PowerShell 7, where pptdif may have been started from one, leaves the
            // folders of its own modules there, which 5.1 can't load. Without it, 5.1
            // finds its own.
            .env_remove("PSModulePath")
            .env("PPTDIF_PID", self.pptdif.to_string())
            .env("PPTDIF_FOLDER", folder)
            .env("PPTDIF_STATE", folder.join(STATE))
            .env("PPTDIF_SAID", folder.join(SAID))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for (k, job) in (1..).zip(jobs) {
            let list: Vec<String> = job.slides.iter().map(ToString::to_string).collect();
            command
                .env(format!("PPTDIF_DECK{k}"), &job.deck)
                .env(format!("PPTDIF_SLIDES{k}"), list.join(","))
                .env(format!("PPTDIF_OUT{k}"), &job.out)
                .env(format!("PPTDIF_WIDTH{k}"), job.width.to_string())
                .env(format!("PPTDIF_HEIGHT{k}"), job.height.to_string());
        }
        // Without a part in the user's console, so that Ctrl+C there, and closing
        // it, end pptdif alone, and the script can still undo what it did.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
        command
    }
}

/// Whether this is a scratch folder that nobody uses any more, which whoever has
/// the turn can tell: a run makes its folder in its turn. It is one by its name
/// and by what is in it, as it goes with all of that.
fn is_left_behind(folder: &Path) -> bool {
    let name = folder.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let Some(name) = name.strip_prefix(SCRATCH) else { return false };
    let number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let holds = |known: &dyn Fn(&str) -> bool| {
        std::fs::read_dir(folder).is_ok_and(|mut entries| {
            entries.all(|entry| entry.is_ok_and(|entry| entry.file_name().to_str().is_some_and(known)))
        })
    };
    if name.len() == 6 && name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return holds(&|name| COPIES.contains(&name) || [STATE, SAID].contains(&name));
    }
    // v0.0.18 and before: the process and the time, with a deck and its images.
    let age = || folder.metadata().ok()?.modified().ok()?.elapsed().ok();
    name.split_once('-').is_some_and(|(process, time)| number(process) && number(time))
        && age().is_some_and(|age| age >= FORGOTTEN)
        && holds(&|name| {
            name == "deck.pptx"
                || name.split_once('.').is_some_and(|(slide, kind)| number(slide) && ["png", "json"].contains(&kind))
        })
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

fn job(folder: &Path, name: &str, file: &Path, deck: &Presentation, slides: Vec<usize>) -> Result<Job, NoImage> {
    // PowerPoint opens a copy: the deck itself may be open in PowerPoint,
    // and closing it there would close the user's window.
    let out = folder.join(name);
    let copy = out.join(copy_name(deck.format));
    let copied = std::fs::create_dir(&out).and_then(|()| std::fs::copy(file, &copy));
    let copy = copied.and_then(|_| std::fs::canonicalize(&copy));
    let copy = copy.map_err(|e| NoImage::NoCopy(format!("{}: {e}", file.display())))?;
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
