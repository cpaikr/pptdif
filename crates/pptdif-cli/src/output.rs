//! The file `-o` names: refused before a deck is read where that can be told
//! by then, and written so that a write that fails leaves what was there.

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Read as _, Seek as _, Write as _};
use std::path::Path;

use dif_cli::Failure;
use pptdif::{Error, ErrorCode};

/// The name of a file while it is written, and of one that only tries whether
/// the folder takes any.
const PREFIX: &str = ".pptdif-";

/// Fails where `path` can't take the output: a compared deck even with
/// `force`, and by identity, so that a link to a deck is the deck; a folder; a
/// name in a folder that is not there or takes no files; a file that exists,
/// unless `force` says to replace it.
pub fn check(path: &Path, decks: [&Path; 2], force: bool) -> Result<(), Failure> {
    let refused = |code, message: String, hint: &str| Err(Error::new(code, message).with_hint(hint).into());
    let shown = path.display();
    let old = existing(path).map_err(|e| failed(path, &e))?;
    // Only a file can be a deck, and opening a pipe to compare them would wait
    // for its other end.
    if old.as_ref().is_some_and(Metadata::is_file)
        && decks.iter().any(|deck| same_file::is_same_file(path, deck).unwrap_or(false))
    {
        return refused(
            ErrorCode::OutputExists,
            format!("{shown} is a compared deck"),
            "choose another output file; a compared deck is never replaced",
        );
    }
    if old.as_ref().is_some_and(Metadata::is_dir) || path.to_string_lossy().ends_with(std::path::is_separator) {
        return refused(
            ErrorCode::InvalidArgument,
            format!("-o names a folder, not a file: {shown}"),
            "name the file as well, for example report.html",
        );
    }
    // Windows would write a hidden stream of a file named like what is before
    // the colon.
    if cfg!(windows) && path.file_name().is_some_and(|name| name.to_string_lossy().contains(':')) {
        return refused(
            ErrorCode::InvalidArgument,
            format!("a file name cannot hold a colon on Windows: {shown}"),
            "name the file without it",
        );
    }
    let folder = folder_of(path);
    if !existing(folder).map_err(|e| failed(path, &e))?.is_some_and(|folder| folder.is_dir()) {
        return refused(
            ErrorCode::InvalidArgument,
            format!("there is no folder {} for the output", folder.display()),
            "make the folder first, or name a file somewhere else",
        );
    }
    // Neither trial changes anything. A device or a pipe is not tried: opening
    // it could already say something to its other end.
    let tried = match old {
        Some(_) if !force => return Err(already_exists(path)),
        Some(old) if !old.is_file() => Ok(()),
        Some(_) => open(path).map(drop),
        None if path.is_symlink() => {
            return refused(
                ErrorCode::InvalidArgument,
                format!("{shown} is a link that leads nowhere"),
                "name the file itself",
            );
        }
        None => beside(path).map(drop),
    };
    tried.map_err(|e| failed(path, &e))
}

/// Writes the output. What [`check`] found may be otherwise by now, minutes
/// after, so it looks once more.
pub fn write(path: &Path, decks: [&Path; 2], force: bool, text: &str) -> Result<(), Failure> {
    check(path, decks, force)?;
    put(path, force, text.as_bytes()).map_err(|e| {
        if !force && e.kind() == ErrorKind::AlreadyExists { already_exists(path) } else { failed(path, &e) }
    })
}

fn already_exists(path: &Path) -> Failure {
    Error::new(ErrorCode::OutputExists, format!("{} already exists", path.display()))
        .with_hint("pass --force to replace it")
        .into()
}

fn failed(path: &Path, error: &io::Error) -> Failure {
    Error::new(ErrorCode::IoError, format!("writing {}: {error}", path.display())).into()
}

/// What is at `path`, or nothing. Any other answer of the system, such as that
/// the name is too long or a folder on the way is closed, is an error.
fn existing(path: &Path) -> io::Result<Option<Metadata>> {
    match std::fs::metadata(path) {
        Ok(found) => Ok(Some(found)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

fn folder_of(path: &Path) -> &Path {
    path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// A new file in the folder of `path`, which goes away with its handle.
fn beside(path: &Path) -> io::Result<tempfile::NamedTempFile> {
    let mut file = tempfile::Builder::new();
    file.prefix(PREFIX);
    // Open to others as any new file is, and not to its owner alone.
    #[cfg(unix)]
    file.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    file.tempfile_in(folder_of(path))
}

/// An old file, to be read and written over.
fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new().read(true).write(true).open(path)
}

fn put(path: &Path, force: bool, text: &[u8]) -> io::Result<()> {
    match if force { existing(path)? } else { None } {
        Some(old) if old.is_file() => over(path, text),
        Some(_) => OpenOptions::new().write(true).open(path)?.write_all(text),
        None => new(path, text),
    }
}

/// Writes a new file: all of it beside `path` first, so that one that fails, or
/// is ended on the way, leaves no half of a report under its name.
fn new(path: &Path, text: &[u8]) -> io::Result<()> {
    let mut new = beside(path)?;
    new.write_all(text)?;
    taken(new.as_file())?;
    // Under its name in one step, unless somebody else put a file there since
    // the check: that one stays as it is.
    let Err(refused) = new.persist_noclobber(path) else { return Ok(()) };
    if refused.error.kind() == ErrorKind::AlreadyExists {
        return Err(refused.error);
    }
    // Some file systems can't do that.
    drop(refused);
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let written = file.write_all(text).and_then(|()| taken(&file));
    written.inspect_err(|_| drop(std::fs::remove_file(path)))
}

/// Writes over an old file, which so keeps its owner, its rights, and every link
/// to it. One that fails puts back what was there.
///
/// Only a run that is ended from outside in the moment this takes leaves
/// neither: the old report with something behind it, or the new one over a part
/// of the old.
fn over(path: &Path, text: &[u8]) -> io::Result<()> {
    let mut file = open(path)?;
    let mut old = Vec::new();
    (&file).take(text.len() as u64).read_to_end(&mut old)?;
    let length = file.metadata()?.len();
    let (first, rest) = text.split_at(old.len());
    // What is longer than the old report goes behind it first: that alone takes
    // room, so a full disk shows here, where nothing is lost yet.
    let grown = file.write_all(rest).and_then(|()| taken(&file));
    let done = grown.and_then(|()| {
        file.rewind()?;
        file.write_all(first)?;
        taken(&file)?;
        if length > text.len() as u64 { file.set_len(text.len() as u64) } else { Ok(()) }
    });
    done.map_err(|e| match back(&mut file, &old, length) {
        Ok(()) => e,
        Err(not) => io::Error::new(e.kind(), format!("{e}, and a part of what was there is lost: {not}")),
    })
}

/// Gives a file its old length and its old beginning again.
fn back(file: &mut File, old: &[u8], length: u64) -> io::Result<()> {
    if file.metadata()?.len() > length {
        file.set_len(length)?;
    }
    // No more than what is another by now: the rest may be refused just as the
    // new text was.
    let mut now = Vec::new();
    file.rewind()?;
    (&*file).take(old.len() as u64).read_to_end(&mut now)?;
    let end = old.iter().zip(&now).rposition(|(old, now)| old != now).map_or(0, |last| last + 1);
    file.rewind()?;
    file.write_all(&old[..end])?;
    taken(file)
}

/// Asks whether what was written has its place on the disk: a share, for one,
/// may take it first and look for room later. Any other answer says nothing of
/// that, such as that of a share which doesn't know the question.
fn taken(file: &File) -> io::Result<()> {
    match file.sync_all() {
        Err(e) if matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{read_dir, read_to_string, write};

    use super::*;

    const DECKS: [&str; 2] = ["a.pptx", "b.pptx"];

    fn names(folder: &Path) -> Vec<String> {
        read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }

    /// The new text over the old, whichever is the longer.
    #[test]
    fn an_old_file_is_written_over_to_its_end() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("report.html");
        write(&path, "the last report").unwrap();
        for text in ["the new report, which is longer", "short", "", "again"] {
            super::write(&path, DECKS.map(Path::new), true, text).unwrap();
            assert_eq!(read_to_string(&path).unwrap(), text);
        }
        assert_eq!(names(folder.path()), ["report.html"]);
    }

    /// The deck may have got its name since the check, minutes ago.
    #[test]
    fn a_deck_is_not_written_over_after_the_check_either() {
        let folder = tempfile::tempdir().unwrap();
        let deck = folder.path().join("a.pptx");
        write(&deck, "a deck").unwrap();
        for force in [false, true] {
            let refused = super::write(&deck, [&deck, Path::new("b.pptx")], force, "the report").unwrap_err();
            assert_eq!(refused.code, "output_exists");
            assert_eq!(read_to_string(&deck).unwrap(), "a deck", "force {force}");
        }
    }

    #[test]
    fn a_file_made_since_the_check_is_kept_without_force() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("report.html");
        check(&path, DECKS.map(Path::new), false).unwrap();
        assert_eq!(names(folder.path()), [""; 0], "the check leaves nothing");
        write(&path, "theirs").unwrap();
        assert_eq!(put(&path, false, b"ours").unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(read_to_string(&path).unwrap(), "theirs");
        put(&path, true, b"ours").unwrap();
        assert_eq!(read_to_string(&path).unwrap(), "ours");
        assert_eq!(names(folder.path()), ["report.html"]);
    }

    /// The old file is still the same file, so what the system knows of it but
    /// this program doesn't, such as an access control list, stays with it.
    #[cfg(unix)]
    #[test]
    fn a_replaced_file_stays_the_same_file() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
        let folder = tempfile::tempdir().unwrap();
        let (kept, link) = (folder.path().join("kept"), folder.path().join("link.html"));
        std::fs::create_dir(&kept).unwrap();
        let path = kept.join("report.html");
        write(&path, "the last report, which was longer").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::hard_link(&path, folder.path().join("second name")).unwrap();
        symlink(&path, &link).unwrap();
        let old = path.metadata().unwrap();
        super::write(&link, DECKS.map(Path::new), true, "the new report").unwrap();
        assert!(link.is_symlink());
        assert_eq!(read_to_string(&path).unwrap(), "the new report");
        let new = path.metadata().unwrap();
        assert_eq!((new.ino(), new.mode() & 0o777, new.nlink()), (old.ino(), 0o644, 2));
        assert_eq!(names(&kept), ["report.html"]);
    }

    /// A new file is open to whom any other new file is.
    #[cfg(unix)]
    #[test]
    fn a_new_file_has_the_usual_permissions() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let (path, usual) = (folder.path().join("report.html"), folder.path().join("usual"));
        super::write(&path, DECKS.map(Path::new), false, "the report").unwrap();
        write(&usual, "").unwrap();
        let mode = |path: &Path| path.metadata().unwrap().permissions().mode();
        assert_eq!(mode(&path), mode(&usual));
    }

    /// The old file may take what its folder doesn't, a new file.
    #[cfg(unix)]
    #[test]
    fn a_file_in_a_closed_folder_is_written_over() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("report.html");
        write(&path, "the last report").unwrap();
        let mode = |mode| std::fs::set_permissions(folder.path(), std::fs::Permissions::from_mode(mode)).unwrap();
        mode(0o500);
        let written = super::write(&path, DECKS.map(Path::new), true, "new");
        mode(0o700);
        assert!(written.is_ok());
        assert_eq!(read_to_string(&path).unwrap(), "new");
    }

    /// What the system says of a name is said before the comparison, in its
    /// words, and a pipe is not opened to find out what it is.
    #[cfg(unix)]
    #[test]
    fn names_that_cannot_be_are_refused_and_a_pipe_is_not_touched() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let said = |path: &Path, force| check(path, DECKS.map(Path::new), force).err().map(|e| (e.code, e.message));
        let (code, message) = said(&folder.path().join("n".repeat(300)), false).unwrap();
        assert!(code == "io_error" && message.contains("too long"), "{message}");
        let closed = folder.path().join("closed");
        std::fs::create_dir_all(closed.join("in it")).unwrap();
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
        let refused = said(&closed.join("in it").join("report.html"), false).unwrap();
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(refused.0 == "io_error" && refused.1.contains("denied"), "{refused:?}");
        let pipe = folder.path().join("pipe");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        assert_eq!(said(&pipe, true), None);
        assert_eq!(said(&pipe, false).unwrap().0, "output_exists");
    }
}
