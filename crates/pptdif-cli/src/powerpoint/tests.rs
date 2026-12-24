//! The scripts run against a stand-in for PowerPoint (`fake.ps1`), and all
//! around them against one for PowerShell.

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

/// What came of a script that ran against the stand-in for PowerPoint.
#[derive(Debug, PartialEq)]
struct Ran {
    log: Vec<String>,
    why: Option<NoImage>,
    /// What is left to undo.
    state: Option<String>,
    /// The slides of each deck that were drawn, with how many tables were
    /// measured on them.
    drawn: [Vec<(usize, usize)>; 2],
}

/// Runs a script over slides 1 and 3 of one deck and 2 of another, against a
/// stand-in as `settings` describes it. That takes PowerShell: Windows has it,
/// and elsewhere `PPTDIF_POWERSHELL` may name one. Without it there is nothing
/// to test, which is `None`.
fn against_fake(settings: &str, script: &str, state: Option<&str>) -> Option<Ran> {
    let named = std::env::var_os("PPTDIF_POWERSHELL").map(PathBuf::from);
    let shell = named.or_else(|| cfg!(windows).then(|| Host::windows().shell))?;
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().join("pptdif-images-abc123");
    let jobs = [("1", "deck.pptx", vec![1, 3]), ("2", "deck.pptm", vec![2])].map(|(name, copy, slides)| {
        let out = folder.join(name);
        std::fs::create_dir_all(&out).unwrap();
        Job { deck: out.join(copy).display().to_string(), slides, out, width: 1280, height: 720 }
    });
    if let Some(state) = state {
        std::fs::write(folder.join(STATE), state).unwrap();
    }
    let log = folder.join("log.txt");
    let fake = include_str!("fake.ps1");
    let script = format!("$fake = @{{ log = '{}'; {settings} }}\n{fake}\n{script}", log.display());
    let host = Host { shell, temp: temp.path().to_owned() };
    let why = host.run(&script, &folder, &jobs, Duration::from_secs(120));
    let drawn = jobs.map(|job| {
        let mut slides: Vec<_> = exported(&job).iter().map(|(n, image)| (*n, image.tables.len())).collect();
        slides.sort_unstable();
        slides
    });
    let log = std::fs::read_to_string(log).unwrap_or_default().lines().map(str::to_owned).collect();
    Some(Ran { log, why, state: std::fs::read_to_string(folder.join(STATE)).ok(), drawn })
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

fn log(parts: &[&[&str]]) -> Vec<String> {
    parts.concat().into_iter().map(str::to_owned).collect()
}

fn said(what: &str) -> NoImage {
    NoImage::Said(format!("PowerPoint did not export them ({what})"))
}

/// Macros are off only while a copy opens, and PowerPoint, started for this,
/// ends with it. That it is busy now and then costs nothing.
#[test]
fn both_decks_are_drawn_and_closed() {
    for (settings, tables) in [("tables = 3", 1), ("busy = 1, 4, 6, 7, 11, 14, 15, 20, 25, 30, 33, 41, 55, 60", 0)] {
        let Some(ran) = against_fake(settings, EXPORT, None) else { return };
        let log = log(&[&["start"], &FIRST, &SECOND, &["quit"]]);
        let drawn = [vec![(1, 0), (3, tables)], vec![(2, 0)]];
        assert_eq!(ran, Ran { log, why: None, state: None, drawn }, "{settings}");
    }
}

/// The user's own stays as it is, whatever is in it: a deck, a window without
/// one, or a deck from elsewhere that is open for reading only.
#[test]
fn powerpoint_of_the_user_is_not_ended() {
    for settings in [
        r"running = $true; visible = -1; decks = 'C:\1\deck.pptx', 'C:\pptdif-images-1.pptx'",
        "running = $true; security = 1",
        "visible = -1",
        "protected = 1",
        r"decks = 'C:\mine.pptx'",
    ] {
        let Some(mut ran) = against_fake(settings, EXPORT, None) else { return };
        ran.log.retain(|line| line != "start");
        assert_eq!(ran.log, log(&[&FIRST, &SECOND]), "{settings}");
        assert_eq!((ran.why, ran.state), (None, None), "{settings}");
    }
}

/// What fails costs the images it is about and no others.
#[test]
fn a_failure_costs_only_its_own_images() {
    let Some(ran) = against_fake("fails = 'open 1/deck.pptx -1 0 0'", EXPORT, None) else { return };
    assert_eq!(ran.log, log(&[&["start", "macros 3", "macros 1"], &SECOND, &["quit"]]), "the setting is back");
    assert_eq!((ran.why, ran.state), (Some(said("It would not open 1/deck.pptx -1 0 0")), None));
    assert_eq!(ran.drawn, [vec![], vec![(2, 0)]]);
    let ran = against_fake("fails = 'export 1/deck.pptx 1'; tables = 3", EXPORT, None).unwrap();
    assert_eq!((ran.why, ran.state), (Some(said("It would not export 1/deck.pptx 1")), None));
    assert_eq!(ran.drawn, [vec![(3, 1)], vec![(2, 0)]]);
}

/// A dialog that stays open: the script gives up by itself, and what it could
/// not undo is on record.
#[test]
fn a_powerpoint_that_stays_busy_is_left_to_the_second_script() {
    let Some(ran) = against_fake("dialog = 'export 1/deck.pptx 1'", EXPORT, None) else { return };
    assert_eq!(ran.log, ["start", "macros 3", "open 1/deck.pptx -1 0 0", "macros 1", "export 1/deck.pptx 1"]);
    assert_eq!((ran.why, ran.state.as_deref()), (Some(said("Call was rejected by callee.")), Some("True ")));
    let ran = against_fake("dialog = 'macros 3'", EXPORT, None).unwrap();
    assert_eq!((ran.log.last().unwrap().as_str(), ran.state.as_deref()), ("macros 3", Some("True 1")));
}

#[test]
fn a_computer_without_powerpoint_is_told_apart() {
    let Some(ran) = against_fake("installed = $false", EXPORT, None) else { return };
    assert_eq!(ran, Ran { log: vec![], why: Some(NoImage::NoPowerPoint), state: None, drawn: [vec![], vec![]] });
}

/// A run that was ended from outside leaves its copy open in a PowerPoint
/// without a window. The next one ends both.
#[test]
fn copies_of_an_earlier_run_are_closed() {
    let settings = r"running = $true; decks = 'C:\T\pptdif-images-Ab12cd\1\deck.potx'";
    let Some(ran) = against_fake(settings, EXPORT, None) else { return };
    assert_eq!(ran.log, log(&[&["close 1/deck.potx"], &FIRST, &SECOND, &["quit"]]));
}

#[test]
fn the_second_script_undoes_what_is_left() {
    let copy = r"'C:\T\pptdif-images-Ab12cd\2\deck.pptx'";
    let undone = |settings: &str, state| Some(against_fake(settings, CLOSE, Some(state))?.log);
    let open = format!("running = $true; security = 3; busy = 1, 3, 5; decks = {copy}");
    let Some(log) = undone(&open, "True 2") else { return };
    assert_eq!(log, ["macros 2", "close 2/deck.pptx", "quit"]);
    assert_eq!(undone(&open, "False ").unwrap(), ["close 2/deck.pptx"], "one of the user's");
    let beside = format!(r"running = $true; decks = {copy}, 'C:\mine.pptx'");
    assert_eq!(undone(&beside, "True ").unwrap(), ["close 2/deck.pptx"], "a deck of the user's");
    assert_eq!(undone("", "True 1").unwrap(), [""; 0], "none is started to close nothing");
}

/// The basic deck twice, drawn with `export` and `close` in place of the two
/// scripts: what came of it, and what was asked.
#[cfg(unix)]
fn draw(temp: &Path, export: &str, close: &str, limit: Duration) -> (Drawn, String) {
    for (name, script) in [("export", export), ("close", close)] {
        std::fs::write(temp.join(name), script).unwrap();
    }
    let file = temp.join("mine.pptx");
    std::fs::write(&file, pptdif_fixtures::basic().to_bytes()).unwrap();
    let deck = pptdif::read_path(&file).unwrap();
    let shell = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/powerpoint/fake-powershell.sh");
    let host = Host { shell, temp: temp.to_owned() };
    let drawn = host.draw([&file, &file], [&deck, &deck], [vec![1], vec![1]], limit).unwrap();
    (drawn, std::fs::read_to_string(temp.join("asked")).unwrap())
}

/// The names in a folder that belong to scratch folders.
#[cfg(unix)]
fn scratch(temp: &Path) -> Vec<String> {
    let names = std::fs::read_dir(temp).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    names.filter(|name| name.starts_with(SCRATCH)).collect()
}

#[cfg(unix)]
const PNG: &str = r#"printf '\211PNG....IEND\256B`\202' > "$PPTDIF_OUT2/1.png""#;

#[cfg(unix)]
#[test]
fn the_second_script_runs_where_something_is_left() {
    let minute = Duration::from_secs(60);
    let temp = tempfile::tempdir().unwrap();
    let left =
        format!("{PNG}\nprintf 'True 1' > \"$PPTDIF_STATE\"\nprintf 'It is\\r\\n busy.' > \"$PPTDIF_SAID\"\nexit 1");
    let (drawn, asked) = draw(temp.path(), &left, r#"cat "$PPTDIF_STATE" "$PPTDIF_DECK1" > "$here/found""#, minute);
    assert_eq!((asked.as_str(), drawn.images.why), ("export\nclose\n", Some(said("It is busy."))));
    let found = std::fs::read(temp.path().join("found")).unwrap();
    assert_eq!(found, [b"True 1".to_vec(), pptdif_fixtures::basic().to_bytes()].concat(), "while the copies are there");
    assert_eq!((drawn.images.base.len(), drawn.images.other.len(), drawn.left), (0, 1, None));
    assert_eq!(scratch(temp.path()), [""; 0]);

    let temp = tempfile::tempdir().unwrap();
    let (drawn, asked) = draw(temp.path(), PNG, "", minute);
    assert_eq!((asked.as_str(), drawn.images.why), ("export\n", None));
}

#[cfg(unix)]
#[test]
fn a_script_is_ended_at_its_limit() {
    let temp = tempfile::tempdir().unwrap();
    let limit = Duration::from_millis(300);
    let start = Instant::now();
    let hangs = format!("{PNG}\nprintf 'True ' > \"$PPTDIF_STATE\"\nexec sleep 60");
    let (drawn, asked) = draw(temp.path(), &hangs, "", limit);
    assert_eq!((asked.as_str(), drawn.images.why), ("export\nclose\n", Some(NoImage::TooLong(limit))));
    assert_eq!(drawn.images.other.len(), 1, "what it had drawn by then counts");
    assert!(start.elapsed() < Duration::from_secs(30));
}

/// PowerPoint is one for all, so a run waits while another one is at it. Then
/// it takes away what a run could not that was ended from outside.
#[cfg(unix)]
#[test]
fn one_run_draws_at_a_time_and_clears_up_after_others() {
    let temp = tempfile::tempdir().unwrap();
    let old = temp.path().join(format!("{SCRATCH}old")).join("1");
    let new = temp.path().join(format!("{SCRATCH}new"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir(&new).unwrap();
    std::fs::write(old.join("deck.pptx"), "somebody's deck").unwrap();
    let two_hours_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    File::open(old.parent().unwrap()).unwrap().set_modified(two_hours_ago).unwrap();

    let host = Host { shell: PathBuf::new(), temp: temp.path().to_owned() };
    let turn = host.turn().unwrap();
    let path = temp.path().to_owned();
    let waits = std::thread::spawn(move || draw(&path, "", "", Duration::from_secs(60)).1);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!temp.path().join("asked").exists() && old.exists());
    drop(turn);
    assert_eq!(waits.join().unwrap(), "export\n");
    assert_eq!(scratch(temp.path()), [format!("{SCRATCH}new")], "that one may be in use");
}
