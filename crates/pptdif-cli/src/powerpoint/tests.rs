//! The scripts run against a stand-in for PowerPoint (`fake.ps1`), started,
//! ended, and followed by the same code as for a report.

use std::process::Child;

use tempfile::TempDir;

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

/// A folder for temporary files, and in it the log of a PowerPoint that is none.
struct Lab {
    temp: TempDir,
    shell: PathBuf,
}

const MINUTE: Duration = Duration::from_secs(60);

impl Lab {
    /// Its shell can't be started.
    fn without_powershell() -> Self {
        let temp = tempfile::Builder::new().prefix("pptdif 시험 ").tempdir().unwrap();
        Self { shell: temp.path().join("none"), temp }
    }

    /// The scripts take PowerShell: Windows has it, and elsewhere
    /// `PPTDIF_POWERSHELL` may name one. Without it there is nothing to test.
    fn new() -> Option<Self> {
        let named = std::env::var_os("PPTDIF_POWERSHELL").map(PathBuf::from);
        let shell = named.or_else(|| cfg!(windows).then(|| Host::windows().shell))?;
        Some(Self { shell, ..Self::without_powershell() })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }

    /// Where PowerPoint is as `settings` say.
    fn host(&self, settings: &str) -> Host {
        let (log, fake) = (self.path("log.txt"), include_str!("fake.ps1"));
        let common = format!("{COMMON}\n$fake = @{{ log = '{}'; {settings} }}\n{fake}\n", log.display());
        let temp = self.temp.path().to_owned();
        Host { shell: self.shell.clone(), temp, common, pptdif: std::process::id(), patience: Duration::ZERO }
    }

    /// The basic deck, as one of two kinds.
    fn deck(&self, format: DeckFormat) -> (PathBuf, Presentation) {
        let file = self.path("mine.pptx");
        std::fs::write(&file, pptdif_fixtures::basic().to_bytes()).unwrap();
        let mut deck = pptdif::read_path(&file).unwrap();
        deck.format = format;
        (file, deck)
    }

    /// Has slides 1 and 3 of one deck drawn and slide 2 of another.
    fn draw(&self, host: &Host, limit: Duration) -> Drawn {
        let [first, second] = [DeckFormat::Pptx, DeckFormat::Pptm].map(|format| self.deck(format));
        host.draw([&first.0, &second.0], [&first.1, &second.1], [vec![1, 3], vec![2]], limit).unwrap()
    }

    /// The same as far as the script, which is left alone from there on. The decks
    /// are read-only, as those of an e-mail are.
    fn start(&self, host: &Host) -> (Child, PathBuf) {
        let folder = self.path(&format!("{SCRATCH}AbC123"));
        std::fs::create_dir(&folder).unwrap();
        let jobs =
            [("1", DeckFormat::Pptx, vec![1, 3]), ("2", DeckFormat::Pptm, vec![2])].map(|(name, format, slides)| {
                let (file, deck) = self.deck(format);
                let job = job(&folder, name, &file, &deck, slides).unwrap();
                let mut rights = std::fs::metadata(&job.deck).unwrap().permissions();
                rights.set_readonly(true);
                std::fs::set_permissions(&job.deck, rights).unwrap();
                job
            });
        (host.command(EXPORT, &folder, &jobs).spawn().unwrap(), folder)
    }

    /// Waits until something was asked.
    fn wait_for(&self, call: &str) {
        let start = Instant::now();
        while !self.log().iter().any(|line| line == call) {
            assert!(start.elapsed() < 2 * MINUTE, "never asked to {call}: {:?}", self.log());
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// What was asked of PowerPoint and done, `open 1/deck.pptx -1 0 0`.
    fn log(&self) -> Vec<String> {
        let short = |part: &str| {
            let names: Vec<&str> = part.split(['/', '\\']).collect();
            names[names.len().saturating_sub(2)..].join("/")
        };
        let log = std::fs::read_to_string(self.path("log.txt")).unwrap_or_default();
        let lines = log.lines().filter(|line| line.len() > 1);
        lines.map(|line| line.split('\t').map(short).collect::<Vec<_>>().join(" ")).collect()
    }

    /// The scratch folders that are there, and what each has on record but for
    /// whose it is.
    fn left(&self) -> Vec<(String, Option<String>)> {
        let state = |folder: PathBuf| {
            let state = std::fs::read_to_string(folder.join(STATE)).ok()?;
            Some(state.lines().last()?.splitn(3, ' ').nth(2)?.to_owned())
        };
        let entries = std::fs::read_dir(self.temp.path()).unwrap().map(Result::unwrap);
        let named = entries.map(|entry| (entry.file_name().into_string().unwrap(), entry.path()));
        let mut left: Vec<_> =
            named.filter(|(name, _)| name.starts_with(SCRATCH)).map(|(name, path)| (name, state(path))).collect();
        left.sort();
        left
    }

    /// Makes files with something in them.
    fn files(&self, names: &[&str]) {
        for path in names.iter().map(|name| self.path(name)) {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "something").unwrap();
        }
    }
}

const FIRST: [&str; 6] = [
    "macros 3",
    "open 1/deck.pptx -1 0 0",
    "macros 1",
    "export 1/deck.pptx 1",
    "export 1/deck.pptx 3",
    "close 1/deck.pptx",
];
const SECOND: [&str; 5] =
    ["macros 3", "open 2/deck.pptm -1 0 0", "macros 1", "export 2/deck.pptm 2", "close 2/deck.pptm"];
/// All of a report that nothing comes in the way of.
fn whole() -> Vec<&'static str> {
    [&["start"], &FIRST[..], &SECOND, &["quit"]].concat()
}

const NOTHING: [(String, Option<String>); 0] = [];

/// The slides of each deck that have an image, with how many tables were
/// measured on them.
fn slides(drawn: &Drawn) -> [Vec<(usize, usize)>; 2] {
    [&drawn.images.base, &drawn.images.other].map(|images| {
        let mut slides: Vec<_> = images.iter().map(|(n, image)| (*n, image.tables.len())).collect();
        slides.sort_unstable();
        slides
    })
}

/// Macros are off only while a copy opens, and PowerPoint, started for this,
/// ends with it. That it is busy now and then costs nothing, nor that the one of
/// the report before is not quite gone.
#[test]
fn both_decks_are_drawn_and_closed() {
    let busy = "busy = 1, 4, 6, 7, 11, 14, 15, 20, 25, 30, 33, 41, 55, 60";
    for (settings, tables) in [("tables = 3", 1), (busy, 0), ("leaving = 9", 0)] {
        let Some(lab) = Lab::new() else { return };
        let drawn = lab.draw(&lab.host(settings), MINUTE);
        assert_eq!(lab.log(), whole(), "{settings}");
        assert_eq!(slides(&drawn), [vec![(1, 0), (3, tables)], vec![(2, 0)]], "{settings}");
        assert_eq!((drawn.images.why, drawn.left, lab.left().as_slice()), (None, None, &NOTHING[..]), "{settings}");
    }
}

/// The user's own stays as it is, whatever is in it: a deck, one in a folder that
/// is called nearly like a scratch folder, a window without one, or a deck from
/// elsewhere that is open for reading only.
#[test]
fn powerpoint_of_the_user_is_not_ended() {
    for settings in [
        r"running = $true; visible = -1; decks = 'C:\1\deck.pptx', 'D:\pptdif-images-2024\1\deck.pptx'",
        "running = $true",
        "visible = -1",
        "protected = 1",
        r"decks = 'C:\mine.pptx'",
    ] {
        let Some(lab) = Lab::new() else { return };
        let drawn = lab.draw(&lab.host(settings), MINUTE);
        let mut log = lab.log();
        log.retain(|line| line != "start");
        assert_eq!(log, [&FIRST[..], &SECOND].concat(), "{settings}");
        assert_eq!((drawn.images.why, lab.left().as_slice()), (None, &NOTHING[..]), "{settings}");
    }
}

/// What fails costs the images it is about and no others.
#[test]
fn a_failure_costs_only_its_own_images() {
    let refused = |what: &str| Some(NoImage::Refused(format!("It would not {what}")));
    let Some(lab) = Lab::new() else { return };
    let drawn = lab.draw(&lab.host("fails = 'open 1/deck.pptx -1 0 0'"), MINUTE);
    let log = [&["start", "macros 3", "macros 1"], &SECOND[..], &["quit"]].concat();
    assert_eq!(lab.log(), log, "the setting is back");
    assert_eq!((slides(&drawn), drawn.images.why), ([vec![], vec![(2, 0)]], refused("open 1/deck.pptx -1 0 0")));
    let lab = Lab::new().unwrap();
    let drawn = lab.draw(&lab.host("fails = 'export 1/deck.pptx 1'; tables = 3"), MINUTE);
    assert_eq!((slides(&drawn), drawn.images.why), ([vec![(3, 1)], vec![(2, 0)]], refused("export 1/deck.pptx 1")));
}

/// A PowerPoint that is busy for longer than anyone waits, from when the first
/// copy is open. Wherever that ends, nothing stays open or as only the scripts
/// wanted it: with the second deck, with the first copy still open, once all is
/// drawn, or for the second script.
#[test]
fn a_busy_time_that_ends_costs_images_alone() {
    for busy in ["6..87", "6..88", "6..90", "6..120"] {
        let Some(lab) = Lab::new() else { return };
        let drawn = lab.draw(&lab.host(&format!("busy = {busy}")), MINUTE);
        let log = lab.log();
        let count = |what: &str| log.iter().filter(|line| line.starts_with(what)).count();
        assert_eq!(drawn.images.why, Some(NoImage::Busy), "{busy}");
        assert_eq!(
            (count("open"), count("start"), log.last().unwrap().as_str()),
            (count("close"), 1, "quit"),
            "{log:?}"
        );
        assert_eq!(log.iter().rfind(|line| line.starts_with("macros")).unwrap(), "macros 1", "{busy}: {log:?}");
        assert_eq!(lab.left(), NOTHING, "{busy}");
    }
}

/// A dialog that stays open for all of a run. What it could not undo is on
/// record, and the next one does it, and doesn't take the setting that it finds
/// for the user's.
#[test]
fn what_a_run_cannot_undo_the_next_one_does() {
    for (held, undone) in [
        ("macros 3", &["macros 1", "quit"][..]),
        ("open 1/deck.pptx -1 0 0", &["macros 1", "close 1/deck.pptx", "quit"]),
        ("export 1/deck.pptx 1", &["close 1/deck.pptx", "quit"]),
    ] {
        let Some(lab) = Lab::new() else { return };
        let drawn = lab.draw(&lab.host(&format!("dialog = '{held}'")), MINUTE);
        assert_eq!((drawn.images.why, drawn.left), (Some(NoImage::Busy), None), "{held}");
        let before = lab.log();
        assert_eq!(before.last().unwrap(), held);
        let [(name, Some(state))] = &lab.left()[..] else { panic!("{held}: {:?}", lab.left()) };
        assert_eq!(state, if held.starts_with("export") { "True " } else { "True 1" }, "{held}");
        assert!(!lab.path(name).join("1").exists() && !lab.path(name).join("2").exists(), "no copy stays");

        let drawn = lab.draw(&lab.host(""), MINUTE);
        assert_eq!(lab.log()[before.len()..], [undone, &whole()].concat(), "{held}");
        assert_eq!((drawn.images.why, lab.left().as_slice()), (None, &NOTHING[..]), "{held}");
    }
}

#[test]
fn a_computer_without_powerpoint_is_told_apart() {
    let Some(lab) = Lab::new() else { return };
    let drawn = lab.draw(&lab.host("installed = $false"), MINUTE);
    assert_eq!((slides(&drawn), drawn.images.why), ([vec![], vec![]], Some(NoImage::NoPowerPoint)));
    assert_eq!((lab.log().as_slice(), lab.left()), (&[][..] as &[String], NOTHING.to_vec()));
}

/// A call that never comes back. What was drawn by then counts.
#[test]
fn a_script_is_ended_at_its_limit() {
    // PowerShell alone may take seconds to start on a busy computer.
    for seconds in [3, 12, 48] {
        let Some(lab) = Lab::new() else { return };
        let limit = Duration::from_secs(seconds);
        let drawn = lab.draw(&lab.host("hangs = 'export 1/deck.pptx 3'"), limit);
        if lab.log().iter().any(|line| line == "export 1/deck.pptx 3") {
            assert_eq!((slides(&drawn), drawn.images.why), ([vec![(1, 0)], vec![]], Some(NoImage::TooLong(limit))));
            assert_eq!(lab.log(), [&["start"], &FIRST[..], &["quit"]].concat());
            assert_eq!((drawn.left, lab.left().as_slice()), (None, &NOTHING[..]));
            return;
        }
    }
    panic!("it never got to slide 3");
}

/// Ctrl+C ends pptdif and not its script, which draws no more then and leaves
/// nothing behind.
#[test]
fn a_script_whose_pptdif_is_gone_clears_up() {
    let Some(lab) = Lab::new() else { return };
    let mut pptdif = Command::new(&lab.shell).args(["-NoProfile", "-Command", "Start-Sleep 600"]).spawn().unwrap();
    let host = Host { pptdif: pptdif.id(), ..lab.host("hangs = 'export 1/deck.pptx 1'") };
    let (mut script, folder) = lab.start(&host);
    lab.wait_for("export 1/deck.pptx 1");
    pptdif.kill().unwrap();
    pptdif.wait().unwrap();
    // Outside Windows, .NET looks only every 100 ms for the end of a process that
    // is not its child.
    std::thread::sleep(Duration::from_millis(500));
    std::fs::write(lab.path("log.txt.go"), "").unwrap();
    assert!(script.wait().unwrap().success());
    assert_eq!(lab.log(), ["start", FIRST[0], FIRST[1], FIRST[2], FIRST[3], FIRST[5], "quit"]);
    assert!(!folder.exists());
    // It doesn't even begin where that was before.
    let before = lab.log().len();
    let (mut script, folder) = lab.start(&host);
    assert!(script.wait().unwrap().success());
    assert!(lab.log().len() == before && !folder.exists());
}

/// Where that takes too long, as one wants the report after all.
#[test]
fn a_script_that_is_still_at_work_is_ended_by_the_next_run() {
    let Some(lab) = Lab::new() else { return };
    let (mut script, _) = lab.start(&lab.host("hangs = 'export 1/deck.pptx 1'"));
    lab.wait_for("export 1/deck.pptx 1");
    let drawn = lab.draw(&lab.host(""), MINUTE);
    assert!(!script.wait().unwrap().success());
    assert_eq!(lab.log(), [&["start"], &FIRST[..4], &["close 1/deck.pptx", "quit"], &whole()].concat());
    assert_eq!((drawn.images.why, lab.left().as_slice()), (None, &NOTHING[..]));
}

/// By what is on record, or without a record by what is open. The process that
/// has the script's id by now is this one, which goes on.
#[test]
fn the_second_script_undoes_what_is_left() {
    let copy = r"C:\T\pptdif-images-ab12cd\2\deck.potx";
    let undone = |settings: &str, state: &str| {
        let lab = Lab::new()?;
        lab.files(&["pptdif-images-Ab12cd/2/deck.potx"]);
        let folder = lab.path("pptdif-images-Ab12cd");
        std::fs::write(folder.join(STATE), state).unwrap();
        assert!(lab.host(settings).clear(&folder) && !folder.exists(), "{settings}");
        Some(lab.log())
    };
    let own = format!("{} 133", std::process::id());
    let open = format!("running = $true; security = 3; busy = 1, 3, 5; decks = '{copy}'");
    let Some(log) = undone(&open, &format!("{own} True \n{own} True 2\n")) else { return };
    assert_eq!(log, ["macros 2", "close 2/deck.potx", "quit"]);
    assert_eq!(undone(&open, &format!("{own} False \n")).unwrap(), ["close 2/deck.potx"], "one of the user's");
    let beside = format!(r"running = $true; decks = '{copy}', 'C:\mine.pptx'");
    assert_eq!(undone(&beside, &format!("{own} True \n")).unwrap(), ["close 2/deck.potx"], "a deck of the user's");
    assert_eq!(undone(&open, "").unwrap(), ["close 2/deck.potx", "quit"], "a copy without a word is a hidden one's");
    assert_eq!(undone("running = $true", "").unwrap(), [""; 0]);
    assert_eq!(undone("", &format!("{own} True 1\n")).unwrap(), [""; 0], "none is started to close nothing");
}

/// v0.0.18 left nothing on record. A copy that is open keeps its folder.
#[cfg(unix)]
#[test]
fn a_folder_that_stays_is_looked_into_and_told_of() {
    use std::os::unix::fs::PermissionsExt as _;
    let Some(lab) = Lab::new() else { return };
    let mode = |path: &Path, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    lab.files(&["pptdif-images-12-34/deck.pptx"]);
    let old = lab.path("pptdif-images-12-34");
    mode(&old, 0o500);
    let host = lab.host(&format!("running = $true; decks = '{}'", old.join("deck.pptx").display()));
    assert!(!host.clear(&old));
    assert_eq!(lab.log(), ["close pptdif-images-12-34/deck.pptx", "quit"]);
    mode(&old, 0o700);
    assert!(host.clear(&old) && !old.exists());

    let shell = lab.path("shell");
    std::fs::write(&shell, "#!/bin/sh\nchmod 500 \"$PPTDIF_OUT1\"\n").unwrap();
    mode(&shell, 0o700);
    let left = lab.draw(&Host { shell, ..lab.host("") }, MINUTE).left.unwrap();
    assert!(left.join("1").join("deck.pptx").exists());
    mode(&left.join("1"), 0o700);
}

/// PowerPoint is one for all, so a run waits while another one is at it.
#[test]
fn one_run_draws_at_a_time() {
    let lab = Lab::without_powershell();
    lab.files(&["pptdif-images-Ab12cd/1/deck.pptx"]);
    let turn = lab.host("").turn().unwrap();
    std::thread::scope(|scope| {
        let waits = scope.spawn(|| lab.draw(&lab.host(""), MINUTE).images.why);
        std::thread::sleep(Duration::from_millis(500));
        assert!(!waits.is_finished() && lab.left().len() == 1);
        drop(turn);
        assert!(matches!(waits.join().unwrap(), Some(NoImage::NoPowerShell(_))));
    });
    assert_eq!(lab.left(), NOTHING);
}

/// Whatever else is called nearly so belongs to somebody, and one of v0.0.18 may
/// be in use for some minutes.
#[test]
fn only_folders_of_pptdif_are_removed() {
    let lab = Lab::without_powershell();
    let gone = ["pptdif-images-12-34/deck.pptx", "pptdif-images-12-34/3.png", "pptdif-images-12-34/3.json"];
    lab.files(&gone);
    lab.files(&["pptdif-images-Ab12cd/2/deck.pptx", "pptdif-images-Ab12cd/2/1.png", "pptdif-images-Ab12cd/said.txt"]);
    let stay = [
        "pptdif-images-12-35/deck.pptx",
        "pptdif-images-13-34/notes.txt",
        "pptdif-images-13-35/a.png",
        "pptdif-images-2024/1/deck.pptx",
        "pptdif-images-backup/notes.txt",
        "pptdif-images-may-24/deck.pptx",
        "pptdif-images-out/1.png",
    ];
    lab.files(&stay);
    let two_hours_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    for name in ["12-34", "13-34", "13-35", "2024", "backup", "may-24", "out"] {
        let folder = lab.path(&format!("{SCRATCH}{name}"));
        // Windows opens a folder only for one that says it knows it is one.
        let mut open = OpenOptions::new();
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::custom_flags(open.write(true), 0x0200_0000);
        open.read(true).open(folder).unwrap().set_modified(two_hours_ago).unwrap();
    }
    lab.draw(&lab.host(""), MINUTE);
    let left: Vec<_> = lab.left().into_iter().map(|(name, _)| name).collect();
    assert_eq!(left, stay.map(|path| path.split('/').next().unwrap()));
}

/// Each has its own word, and leaves nothing behind.
#[test]
fn what_keeps_the_scripts_from_running_is_told_apart() {
    let lab = Lab::without_powershell();
    let (file, deck) = lab.deck(DeckFormat::Pptx);
    let missing = lab.path("missing.pptx");
    let drawn = lab.host("").draw([&file, &missing], [&deck, &deck], [vec![1], vec![1]], MINUTE);
    let Err(NoImage::NoCopy(said)) = drawn.map(|drawn| drawn.images.why) else { panic!("no copy was made") };
    assert!(said.starts_with(&missing.display().to_string()), "{said}");
    assert_eq!(lab.left(), NOTHING);
    let Some(lab) = Lab::new() else { return };
    let why = lab.draw(&Host { common: "exit 5\n".to_owned(), ..lab.host("") }, MINUTE).images.why;
    assert!(matches!(&why, Some(NoImage::NoPowerShell(said)) if said.ends_with(" 5")), "{why:?}");
}

/// The modules of a PowerShell 7 that pptdif was started from are none that 5.1
/// can load.
#[test]
fn the_folders_of_modules_are_not_handed_on() {
    let lab = Lab::without_powershell();
    let command = lab.host("").command(EXPORT, lab.temp.path(), &[]);
    assert!(command.get_envs().any(|(name, value)| name == "PSModulePath" && value.is_none()));
}
