// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A file a user edits, written so that a crash or a power cut in the middle
//! leaves the old one or the new one whole, never half of one.

use std::ffi::OsString;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Writes `bytes` to the file at `path`: beside it first, flushed to the disk,
/// then renamed over it. Its folder has to be there.
///
/// As if it had been written directly:
/// - a symbolic link stays one, the file it leads to is written;
/// - its permissions stay, and on macOS and Linux its owner and group;
/// - one that cannot be written (read-only, open in a program that keeps
///   others out) is refused, with the same error.
///
/// It is written directly, as safe as that is, where nothing can be put
/// beside it or renamed over it, where another name leads to the same file
/// (a hard link, seen on macOS and Linux only: a rename would part the two),
/// and where it is no ordinary file. A full disk is no such case: it is an
/// error, and the old file stays.
///
/// What goes with the old file: on Windows, permissions given to that file
/// alone (the new one has its folder's); on Linux, extended attributes and
/// access lists. A crash between writing and renaming leaves
/// `<name>.<numbers>.tmp` beside it. Whether a rename is one step on a network
/// drive is up to its server.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // (What is written directly is written at `path` as given: a device such as
    // /dev/stdout is reached by that name only.)
    let is_link = fs::symlink_metadata(path).is_ok_and(|m| m.is_symlink());
    let at = match is_link.then(|| fs::canonicalize(path)) {
        _ if path.starts_with("/dev") => return directly(path, bytes),
        None => path.to_owned(),
        Some(Ok(file)) => file,
        // (A link to nothing yet: writing through it makes the file.)
        Some(Err(_)) => return directly(path, bytes),
    };
    let old = match fs::metadata(&at) {
        Ok(m) if !m.is_file() || has_other_names(&m) => return directly(path, bytes),
        Ok(m) => {
            // (A rename asks the folder alone: a read-only file would go.)
            OpenOptions::new().write(true).open(&at)?;
            Some(m)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => return directly(path, bytes),
    };
    let beside = beside(&at);
    let file = match begin(&beside, &at, old.as_ref()) {
        Ok(f) => f,
        Err(e) => {
            let _ = fs::remove_file(&beside);
            return if is_full(&e) {
                Err(e)
            } else {
                directly(path, bytes)
            };
        }
    };
    if let Err(e) = put(file, bytes) {
        let _ = fs::remove_file(&beside);
        return Err(e);
    }
    let renamed = fs::rename(&beside, &at);
    if renamed.is_ok() {
        flush_folder(&at);
    }
    or_directly(renamed, &beside, &at, bytes)
}

/// Where the file could not be renamed: written directly, the one beside it
/// kept until that is done.
fn or_directly(renamed: io::Result<()>, beside: &Path, at: &Path, bytes: &[u8]) -> io::Result<()> {
    if renamed.is_ok() {
        return Ok(());
    }
    let file = File::create(at).inspect_err(|_| {
        let _ = fs::remove_file(beside);
    })?;
    // (Now the old one is gone: the only whole one is not taken away.)
    put(file, bytes).map_err(|e| {
        let words = format!("{e}; the whole of it is in {}", beside.display());
        io::Error::new(e.kind(), words)
    })?;
    let _ = fs::remove_file(beside);
    Ok(())
}

fn directly(at: &Path, bytes: &[u8]) -> io::Result<()> {
    put(File::create(at)?, bytes)
}

/// All of `bytes` in the file and on the disk.
fn put(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    // (A pipe or a device has no disk to reach.)
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Ok(());
    }
    match file.sync_all() {
        Err(e) if !cannot_flush(&e) => Err(e),
        _ => Ok(()),
    }
}

/// A name beside `at` no other write takes, of this program or another, on
/// this computer or another. Its end is no library's, so nobody reads it.
fn beside(at: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let nanos = now.map_or(0, |d| d.subsec_nanos());
    let mut name = at.file_name().map_or_else(OsString::new, OsString::from);
    name.push(format!(".{}-{n}-{nanos}.tmp", std::process::id()));
    at.with_file_name(name)
}

/// The empty file `beside`, with what `old`, the file at `at`, has besides its
/// text.
fn begin(beside: &Path, at: &Path, old: Option<&Metadata>) -> io::Result<File> {
    let Some(old) = old else {
        return OpenOptions::new().write(true).create_new(true).open(beside);
    };
    // (A copy, as the system makes one: with its permissions, on macOS also
    // its tags and access list.)
    fs::copy(at, beside)?;
    keep_owner(beside, old)?;
    OpenOptions::new().write(true).truncate(true).open(beside)
}

fn is_full(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge
    )
}

/// Whether the drive has no flushing, as some on a network: the file is
/// written then, and when it reaches the disk is up to them.
fn cannot_flush(e: &io::Error) -> bool {
    // ENOTTY, ENOTSUP, EOPNOTSUPP; ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED.
    let codes: &[i32] = if cfg!(target_os = "macos") {
        &[25, 45, 102]
    } else if cfg!(windows) {
        &[1, 50]
    } else {
        &[25, 95]
    };
    matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput)
        || e.raw_os_error().is_some_and(|c| codes.contains(&c))
}

#[cfg(unix)]
fn has_other_names(m: &Metadata) -> bool {
    std::os::unix::fs::MetadataExt::nlink(m) > 1
}

#[cfg(not(unix))]
fn has_other_names(_: &Metadata) -> bool {
    false
}

#[cfg(unix)]
fn keep_owner(beside: &Path, old: &Metadata) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, chown};
    let new = fs::metadata(beside)?;
    if (new.uid(), new.gid()) != (old.uid(), old.gid()) {
        chown(beside, Some(old.uid()), Some(old.gid()))?;
        // (Another owner can take some of them away.)
        fs::set_permissions(beside, old.permissions())?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn keep_owner(_: &Path, _: &Metadata) -> io::Result<()> {
    Ok(())
}

/// The rename itself on the disk, where the system can: without it a power cut
/// can bring the old file back, whole.
fn flush_folder(at: &Path) {
    if cfg!(unix)
        && let Some(dir) = at.parent()
    {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let _ = File::open(dir).and_then(|d| d.sync_all());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-whole-{tag}-{}", std::process::id())),
        );
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut all: Vec<String> = (fs::read_dir(dir).unwrap())
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        all.sort();
        all
    }

    fn text(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn made_then_written_over_and_nothing_beside() {
        let dir = folder("plain");
        let at = dir.join("pad-2.8.ohlfo");
        write_whole(&at, b"a longer first text").unwrap();
        write_whole(&at, b"short").unwrap();
        assert_eq!(text(&at), "short");
        assert_eq!(names(&dir), ["pad-2.8.ohlfo"]);
        // No folder is made: as a direct write.
        let none = dir.join("none/a");
        assert_eq!(
            write_whole(&none, b"x").unwrap_err().kind(),
            ErrorKind::NotFound
        );
        // Nor a folder written over.
        fs::create_dir(dir.join("folder")).unwrap();
        assert!(write_whole(&dir.join("folder"), b"x").is_err());
        assert_eq!(names(&dir), ["folder", "pad-2.8.ohlfo"]);
    }

    /// Where the rename is refused: written directly, nothing left; where that
    /// cannot begin either, the old one stays.
    #[test]
    fn not_renamed_it_is_written_directly() {
        let dir = folder("refused");
        let (at, beside) = (dir.join("a"), dir.join("b"));
        let no = || Err(io::Error::from(ErrorKind::PermissionDenied));
        fs::write(&at, "old").unwrap();
        fs::write(&beside, "new").unwrap();
        or_directly(no(), &beside, &at, b"new").unwrap();
        assert_eq!((text(&at), names(&dir)), ("new".into(), vec!["a".into()]));
        fs::write(&beside, "newer").unwrap();
        fs::create_dir(dir.join("d")).unwrap();
        assert!(or_directly(no(), &beside, &dir.join("d"), b"newer").is_err());
        assert_eq!(names(&dir), ["a", "d"]);
    }

    /// Named as long as a name can be, there is none beside it.
    #[test]
    fn a_name_too_long_for_one_beside_it() {
        let dir = folder("long");
        let name = "n".repeat(250);
        for t in ["one", "two"] {
            write_whole(&dir.join(&name), t.as_bytes()).unwrap();
            assert_eq!(text(&dir.join(&name)), t);
        }
        assert_eq!(names(&dir), [name]);
    }

    /// What the flush costs (`--release --ignored --nocapture`).
    #[test]
    #[ignore = "a measurement"]
    fn how_long_a_write_takes() {
        let at = folder("time").join("a");
        for size in [10_000, 1_000_000] {
            let bytes = vec![b'x'; size];
            let time = |f: &dyn Fn()| {
                let start = std::time::Instant::now();
                (0..50).for_each(|_| f());
                start.elapsed() / 50
            };
            let whole = time(&|| write_whole(&at, &bytes).unwrap());
            let plain = time(&|| fs::write(&at, &bytes).unwrap());
            println!("{size} bytes: {whole:.1?} whole, {plain:.1?} written directly");
        }
    }

    #[test]
    fn a_read_only_file_is_refused() {
        let dir = folder("read-only");
        let at = dir.join("a");
        fs::write(&at, "old").unwrap();
        let mut p = fs::metadata(&at).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&at, p.clone()).unwrap();
        // (Who may do everything is refused nothing.)
        if let Err(direct) = OpenOptions::new().write(true).open(&at) {
            let e = write_whole(&at, b"new").unwrap_err();
            assert_eq!(e.raw_os_error(), direct.raw_os_error());
            assert_eq!(text(&at), "old");
        }
        assert_eq!(names(&dir), ["a"]);
        #[allow(clippy::permissions_set_readonly_false)]
        p.set_readonly(false);
        fs::set_permissions(&at, p).unwrap();
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

        fn mode(path: &Path, mode: u32) {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        }

        /// The old file is another one than the new: whoever reads it goes on
        /// reading the whole old text.
        #[test]
        fn a_reader_meets_the_old_or_the_new_one_whole() {
            let dir = folder("reader");
            let at = dir.join("a");
            let of = |k: usize| k.to_string().repeat(20_000);
            write_whole(&at, of(0).as_bytes()).unwrap();
            std::thread::scope(|s| {
                for k in 1..4 {
                    let at = &at;
                    s.spawn(move || {
                        for _ in 0..10 {
                            write_whole(at, of(k).as_bytes()).unwrap();
                        }
                    });
                }
                for _ in 0..200 {
                    let t = text(&at);
                    assert!((0..4).any(|k| t == of(k)), "{} long", t.len());
                }
            });
            assert_eq!(names(&dir), ["a"]);
        }

        #[test]
        fn a_link_stays_one_and_its_file_is_written() {
            let dir = folder("link");
            let (real, links) = (dir.join("real"), dir.join("links"));
            fs::create_dir(&real).unwrap();
            fs::create_dir(&links).unwrap();
            fs::write(real.join("a"), "old").unwrap();
            // One to another one, each from its own folder.
            symlink("../real/a", links.join("b")).unwrap();
            symlink("b", links.join("c")).unwrap();
            write_whole(&links.join("c"), b"new").unwrap();
            assert_eq!(text(&real.join("a")), "new");
            for l in ["b", "c"] {
                assert!(links.join(l).symlink_metadata().unwrap().is_symlink());
            }
            assert_eq!((names(&real), names(&links).len()), (vec!["a".into()], 2));
            // To a file not there yet.
            symlink("../real/z", links.join("z")).unwrap();
            write_whole(&links.join("z"), b"made").unwrap();
            assert_eq!(text(&real.join("z")), "made");
            assert!(links.join("z").symlink_metadata().unwrap().is_symlink());
        }

        #[test]
        fn permissions_owner_and_other_names_stay() {
            let dir = folder("mode");
            let at = dir.join("a");
            fs::write(&at, "old").unwrap();
            for m in [0o600, 0o640, 0o666, 0o755] {
                mode(&at, m);
                let old = fs::metadata(&at).unwrap();
                write_whole(&at, b"new").unwrap();
                let new = fs::metadata(&at).unwrap();
                assert_eq!(new.mode() & 0o7777, m);
                assert_eq!((new.uid(), new.gid()), (old.uid(), old.gid()));
                assert_ne!(new.ino(), old.ino(), "renamed, not written over");
            }
            fs::hard_link(&at, dir.join("b")).unwrap();
            write_whole(&at, b"both").unwrap();
            assert_eq!(text(&dir.join("b")), "both");
            assert_eq!(names(&dir), ["a", "b"]);
        }

        /// A command line tool told to write to its output or to nowhere.
        #[test]
        fn a_device_is_written_as_it_is() {
            for d in ["/dev/null", "/dev/stdout"] {
                write_whole(Path::new(d), b"\n").unwrap();
            }
            let dir = folder("device");
            symlink("/dev/null", dir.join("a")).unwrap();
            write_whole(&dir.join("a"), b"x").unwrap();
            assert_eq!(names(&dir), ["a"]);
        }

        #[test]
        fn a_folder_that_takes_no_new_file() {
            let dir = folder("closed");
            let at = dir.join("a");
            fs::write(&at, "old").unwrap();
            mode(&dir, 0o555);
            let closed = fs::write(dir.join("probe"), "").is_err();
            let written = write_whole(&at, b"new");
            let new = write_whole(&dir.join("new"), b"x");
            mode(&dir, 0o755);
            written.unwrap();
            assert_eq!(text(&at), "new");
            // (Who may do everything is refused nothing.)
            if closed {
                assert_eq!(new.unwrap_err().kind(), ErrorKind::PermissionDenied);
                assert_eq!(names(&dir), ["a"]);
            }
        }
    }
}
