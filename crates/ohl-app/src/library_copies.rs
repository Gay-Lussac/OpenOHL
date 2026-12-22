//! The working copies of projects' libraries in the system's temporary
//! folder ([`crate::model::library_workdir`]): one folder per project and
//! process, 131 MB for a whole country. They are let go when the program
//! closes, and those a stopped or crashed program left when the next one
//! starts (before 2026-12-22 they stayed for good).
//!
//! The project holds its libraries; a copy can go once nobody reads it.
//! Its process says that it runs by holding a lock on a file of its own
//! (`<pid>.lock`), which the system lets go however the process ends. Two
//! things keep a copy longer:
//! - OHL-Structure may still run after OHL-Design was closed and save into
//!   the copy: with one opened, nothing is removed at the close, and a copy
//!   left is only removed a day after its last change ([`LEFT_AFTER`]);
//! - a copy of a program before the locks tells nothing about its process:
//!   a week after its last change ([`UNKNOWN_AFTER`]).

use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

/// A copy whose process ended is removed this long after its last change.
const LEFT_AFTER: Duration = Duration::from_secs(24 * 3600);

/// A copy without a lock file (of an earlier version) likewise.
const UNKNOWN_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// The end of a process's lock file's name.
const LOCK: &str = ".lock";

/// Whether this process removes its own copies when it closes (the
/// program itself; not the tests, which close many in one process).
static AT_CLOSE: AtomicBool = AtomicBool::new(false);

/// OHL-Structure was opened on a file of the copies.
static EDITED_OUTSIDE: AtomicBool = AtomicBool::new(false);

/// This process's copies are in use: its lock taken in `root`, held until
/// the process ends. The first time, what earlier processes left there is
/// removed in the background.
pub fn claim(root: &Path) {
    static HELD: OnceLock<Option<File>> = OnceLock::new();
    HELD.get_or_init(|| {
        let own = std::process::id();
        let held = hold(root, own)
            .inspect_err(|e| log::warn!("the libraries' working copies: no lock: {e}"))
            .ok();
        let root = root.to_path_buf();
        let cleaning = std::thread::Builder::new()
            .name("library copies".into())
            .spawn(move || {
                let n = remove_left(&root, own, SystemTime::now());
                if n > 0 {
                    log::info!("{n} working copies of libraries left by earlier runs removed");
                }
            });
        if let Err(e) = cleaning {
            log::warn!("the libraries' working copies left by earlier runs stay: {e}");
        }
        held
    });
}

/// The lock file of process `pid`, locked.
fn hold(root: &Path, pid: u32) -> std::io::Result<File> {
    std::fs::create_dir_all(root)?;
    let f = open_lock(&root.join(format!("{pid}{LOCK}")), true)?;
    f.lock()?;
    Ok(f)
}

/// A lock file opened (made when `create`).
fn open_lock(path: &Path, create: bool) -> std::io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create(create)
        .truncate(false)
        .open(path)
}

/// From now on this process removes its copies when it closes.
pub fn remove_at_close() {
    AT_CLOSE.store(true, Ordering::Relaxed);
}

/// OHL-Structure edits a file of the copies: they stay at the close.
pub fn edited_outside() {
    EDITED_OUTSIDE.store(true, Ordering::Relaxed);
}

/// The program closes: its own copies in `root` go ([`remove_at_close`]),
/// unless OHL-Structure was opened on them.
pub fn closed(root: &Path) {
    if AT_CLOSE.load(Ordering::Relaxed) && !EDITED_OUTSIDE.load(Ordering::Relaxed) {
        remove_of(root, std::process::id());
    }
}

/// The copies of process `pid` in `root` removed.
fn remove_of(root: &Path, pid: u32) {
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if e.file_name().to_str().and_then(process_of) == Some(pid) {
            remove(&e.path());
        }
    }
}

/// The process a copy's folder name ends with: `<project>-<hash>-<pid>`,
/// and `….lines` for the libraries of the project's other lines. None: not
/// a name of [`crate::model::library_workdir`], never touched.
fn process_of(name: &str) -> Option<u32> {
    let mut parts = name.strip_suffix(".lines").unwrap_or(name).rsplitn(3, '-');
    let pid = parts.next()?.parse().ok()?;
    let hash = parts.next()?;
    parts.next()?;
    (hash.len() == 12 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(pid)
}

/// The copies in `root` left by processes that ended (not `own`), last
/// changed long enough before `now`, removed with their lock files; how
/// many copies.
fn remove_left(root: &Path, own: u32, now: SystemTime) -> usize {
    let old = |p: &Path, age: Duration| {
        last_change(p).is_some_and(|t| now.duration_since(t).is_ok_and(|d| d >= age))
    };
    let entries: Vec<_> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    let mut removed = 0;
    for e in &entries {
        let Some(pid) = e.file_name().to_str().and_then(process_of) else {
            continue;
        };
        if pid == own {
            continue;
        }
        // Its lock taken while the copy is removed: a new process of the
        // same number waits for it.
        let (_held, age) = match open_lock(&root.join(format!("{pid}{LOCK}")), false) {
            Ok(f) => match f.try_lock() {
                Ok(()) => (Some(f), LEFT_AFTER),
                Err(_) => continue,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (None, UNKNOWN_AFTER),
            Err(_) => continue,
        };
        if old(&e.path(), age) && remove(&e.path()) {
            removed += 1;
        }
    }
    // The lock files of processes that have no copy any more.
    let left: std::collections::HashSet<u32> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(process_of))
        .collect();
    for e in &entries {
        let name = e.file_name();
        let pid = name.to_str().and_then(|n| n.strip_suffix(LOCK));
        let Some(pid) = pid.and_then(|p| p.parse::<u32>().ok()) else {
            continue;
        };
        if pid == own || left.contains(&pid) || !old(&e.path(), LEFT_AFTER) {
            continue;
        }
        if let Ok(f) = open_lock(&e.path(), false)
            && f.try_lock().is_ok()
        {
            let _ = std::fs::remove_file(e.path());
        }
    }
    removed
}

/// The last change of anything in the folder (or of the file) `at`; none
/// when something in it cannot be read.
fn last_change(at: &Path) -> Option<SystemTime> {
    let m = std::fs::symlink_metadata(at).ok()?;
    let mut last = m.modified().ok()?;
    if m.is_dir() {
        for e in std::fs::read_dir(at).ok()? {
            last = last.max(last_change(&e.ok()?.path())?);
        }
    }
    Some(last)
}

/// A copy's folder removed (a link in its place is not followed).
fn remove(at: &Path) -> bool {
    if !std::fs::symlink_metadata(at).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    std::fs::remove_dir_all(at)
        .inspect_err(|e| log::warn!("{}: {e}", at.display()))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a test.
    fn root(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("ohl-copies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A copy named `name` with a library file in it.
    fn copy(root: &Path, name: &str) -> std::path::PathBuf {
        let d = root.join(name);
        std::fs::create_dir_all(d.join("cables")).unwrap();
        std::fs::write(d.join("cables/a.ohlw"), "x").unwrap();
        d
    }

    fn later(days: f64) -> SystemTime {
        SystemTime::now() + Duration::from_secs_f64(days * 24.0 * 3600.0)
    }

    #[test]
    fn the_process_is_read_off_the_name_and_other_names_are_left_alone() {
        let name = crate::model::library_workdir(Path::new("/x/my-line-2.ohl"));
        let name = name.file_name().unwrap().to_str().unwrap();
        assert_eq!(process_of(name), Some(std::process::id()));
        assert_eq!(
            process_of(&format!("{name}.lines")),
            Some(std::process::id())
        );
        for other in ["notes", "my-line-2", "a-b-12", "a-0123456789ab-x", "7.lock"] {
            assert_eq!(process_of(other), None, "{other}");
        }
    }

    #[test]
    fn a_copy_goes_a_day_after_its_process_ended_never_while_it_runs() {
        let r = root("left");
        let running = copy(&r, "run-0123456789ab-11");
        let ended = copy(&r, "end-0123456789ab-12");
        let lines = copy(&r, "end-0123456789ab-12.lines");
        let own = copy(&r, "own-0123456789ab-13");
        let foreign = copy(&r, "somebody's folder");
        let held = hold(&r, 11).unwrap();
        drop(hold(&r, 12).unwrap());
        assert_eq!(remove_left(&r, 13, later(0.9)), 0, "a day is waited");
        assert_eq!(remove_left(&r, 13, later(30.0)), 2);
        assert!(!ended.exists() && !lines.exists() && !r.join("12.lock").exists());
        assert!(running.exists() && own.exists() && foreign.exists());
        assert!(r.join("11.lock").exists());
        // Its process ends: gone the next time.
        drop(held);
        assert_eq!(remove_left(&r, 13, later(30.0)), 1);
        assert!(!running.exists() && own.exists() && foreign.exists());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn a_copy_of_an_earlier_version_goes_after_a_week() {
        let r = root("unknown");
        let d = copy(&r, "old-0123456789ab-21");
        assert_eq!(remove_left(&r, 1, later(6.0)), 0);
        assert!(d.join("cables/a.ohlw").exists());
        assert_eq!(remove_left(&r, 1, later(8.0)), 1);
        assert!(!d.exists());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn the_close_removes_the_own_copies_only() {
        let r = root("close");
        let (a, b) = (
            copy(&r, "a-0123456789ab-31"),
            copy(&r, "b-0123456789ab-31.lines"),
        );
        let other = copy(&r, "a-0123456789ab-32");
        remove_of(&r, 31);
        assert!(!a.exists() && !b.exists() && other.exists());
        std::fs::remove_dir_all(&r).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_a_copys_place_is_not_followed() {
        let r = root("link");
        let target = copy(&r, "kept folder");
        std::os::unix::fs::symlink(&target, r.join("a-0123456789ab-41")).unwrap();
        assert_eq!(remove_left(&r, 1, later(30.0)), 0);
        remove_of(&r, 41);
        assert!(target.join("cables/a.ohlw").exists());
        std::fs::remove_dir_all(&r).unwrap();
    }
}
