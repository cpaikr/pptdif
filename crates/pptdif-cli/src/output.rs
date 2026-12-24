//! The file `-o` names: refused before a deck is read where that can be told
//! by then, and written whole or not at all.

use std::fs::{File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write as _};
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
    if decks.iter().any(|deck| same_file::is_same_file(path, deck).unwrap_or(false)) {
        return refused(
            ErrorCode::OutputExists,
            format!("{shown} is a compared deck"),
            "choose another output file; a compared deck is never replaced",
        );
    }
    if path.is_dir() || path.to_string_lossy().ends_with(std::path::is_separator) {
        return refused(
            ErrorCode::InvalidArgument,
            format!("-o names a folder, not a file: {shown}"),
            "name the file as well, for example report.html",
        );
    }
    let folder = folder_of(path);
    if !folder.is_dir() {
        return refused(
            ErrorCode::InvalidArgument,
            format!("there is no folder {} for the output", folder.display()),
            "make the folder first, or name a file somewhere else",
        );
    }
    let old = match std::fs::metadata(path) {
        Ok(_) if !force => return Err(already_exists(path)),
        Ok(old) => Some(old),
        Err(_) if path.is_symlink() => {
            return refused(
                ErrorCode::InvalidArgument,
                format!("{shown} is a link that leads nowhere"),
                "name the file itself",
            );
        }
        Err(_) => None,
    };
    // Neither trial changes anything. A device or a pipe has no folder to
    // write in, and opening it could already say something to its other end.
    let tried = match old {
        Some(old) if !old.is_file() => Ok(()),
        Some(_) => OpenOptions::new().write(true).open(path).and_then(|_| beside(path)).map(drop),
        None => beside(path).map(drop),
    };
    tried.map_err(|e| failed(path, &e))
}

/// Writes the output. What [`check`] found may be otherwise by now, minutes
/// after, so it looks once more.
pub fn write(path: &Path, decks: [&Path; 2], force: bool, text: &str) -> Result<(), Failure> {
    check(path, decks, force)?;
    put(path, force, |file| file.write_all(text.as_bytes())).map_err(|e| {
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

fn folder_of(path: &Path) -> &Path {
    path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

/// A new file in the folder of `path`, which goes away with its handle.
fn beside(path: &Path) -> io::Result<tempfile::NamedTempFile> {
    tempfile::Builder::new().prefix(PREFIX).tempfile_in(folder_of(path))
}

/// Puts what `write` writes at `path`, all of it or nothing.
fn put(path: &Path, force: bool, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let old = match std::fs::metadata(path) {
        Ok(old) if force => old,
        _ => {
            // Made here or not at all: a file that somebody else put there
            // since the check stays as it is.
            let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
            return write(&mut file).inspect_err(|_| drop(std::fs::remove_file(path)));
        }
    };
    if !old.is_file() {
        return write(&mut OpenOptions::new().write(true).open(path)?);
    }
    // Written beside the old file and moved into its place in one step, so
    // that there is always one whole file. A link is followed, not replaced.
    let path = std::fs::canonicalize(path)?;
    let mut file = beside(&path)?;
    write(file.as_file_mut())?;
    // A report that was closed to others stays closed to them.
    file.as_file().set_permissions(Permissions::clone(&old.permissions()))?;
    file.as_file().sync_all()?;
    file.persist(&path).map(drop).map_err(|e| e.error)
}

#[cfg(test)]
mod tests {
    use std::fs::{read_dir, read_to_string, write};

    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect()
    }

    #[test]
    fn a_write_that_fails_leaves_the_old_file_and_no_other() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("report.html");
        let partly = |file: &mut File| {
            file.write_all(b"<!doctype")?;
            Err(io::Error::other("the disk is full"))
        };
        for force in [false, true] {
            assert!(put(&path, force, partly).is_err());
            assert_eq!(names(folder.path()), [""; 0], "force {force}");
        }
        write(&path, "the last report").unwrap();
        assert!(put(&path, true, partly).is_err());
        assert_eq!(read_to_string(&path).unwrap(), "the last report");
        assert_eq!(names(folder.path()), ["report.html"]);
    }

    #[test]
    fn a_file_made_since_the_check_is_kept_without_force() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("report.html");
        check(&path, [Path::new("a"), Path::new("b")], false).unwrap();
        assert_eq!(names(folder.path()), [""; 0], "the check leaves nothing");
        write(&path, "theirs").unwrap();
        let ours = |file: &mut File| file.write_all(b"ours");
        assert_eq!(put(&path, false, ours).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(read_to_string(&path).unwrap(), "theirs");
        put(&path, true, ours).unwrap();
        assert_eq!(read_to_string(&path).unwrap(), "ours");
        assert_eq!(names(folder.path()), ["report.html"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_replaced_file_keeps_its_permissions_and_the_link_to_it() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let folder = tempfile::tempdir().unwrap();
        let (kept, link) = (folder.path().join("kept"), folder.path().join("link.html"));
        std::fs::create_dir(&kept).unwrap();
        let path = kept.join("report.html");
        write(&path, "the last report").unwrap();
        std::fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        symlink(&path, &link).unwrap();
        super::write(&link, [Path::new("a"), Path::new("b")], true, "the new report").unwrap();
        assert!(link.is_symlink());
        assert_eq!(read_to_string(&path).unwrap(), "the new report");
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(names(&kept), ["report.html"]);
    }
}
