//! The working copies of projects' libraries in OpenOHL's cache folder
//! ([`crate::model::library_workdir`]): one folder per project and
//! process, 131 MB for a whole country. They are let go when the program
//! closes, and those a stopped or crashed program left when the next one
//! starts (before 2026-12-22 they stayed for good).
//!
//! The project holds its libraries, a copy proves nothing: what is missing
//! there is written again before it is read or kept ([`restore`]), and only
//! a file a command deleted by name leaves the project
//! ([`ohl_structure_edit::working_copy`]). Until 2026-12-24 the copies were
//! in the system's temporary folder, where macOS deletes what was not read
//! for three days, and a file missing was deleted from the project.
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
//!
//! What OHL-Structure or OHL-Foundations saves into a copy left (OHL-Design
//! closed or crashed) is not in the project: it is offered when the project
//! is open again ([`left_behind`]), and such a copy stays a month
//! ([`UNTAKEN_AFTER`]).

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use ohl_session::Session;
use ohl_structure_edit::working_copy;

use crate::model::{PROJECT_LIBRARIES, library_folder};

/// A copy whose process ended is removed this long after its last change.
const LEFT_AFTER: Duration = Duration::from_secs(24 * 3600);

/// A copy without a lock file (of an earlier version) likewise.
const UNKNOWN_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// A copy holding files the project never took stays this long.
const UNTAKEN_AFTER: Duration = Duration::from_secs(30 * 24 * 3600);

/// The end of a process's lock file's name.
const LOCK: &str = ".lock";

/// Whether this process removes its own copies when it closes (the
/// program itself; not the tests, which close many in one process).
static AT_CLOSE: AtomicBool = AtomicBool::new(false);

/// OHL-Structure was opened on a file of the copies.
static EDITED_OUTSIDE: AtomicBool = AtomicBool::new(false);

/// The name of the folder of the working copies.
pub const FOLDER: &str = "ohl-design-libraries";

/// Where the working copy of project `file` goes: [`root`]. In the tests
/// beside the project instead, so that it goes with the test's folder (until
/// 2026-12-28 all of them shared one folder, where 42 000 copies stayed).
pub fn root_for(file: &Path) -> PathBuf {
    #[cfg(test)]
    {
        if let Some(d) = beside_a_test_project(file) {
            return d;
        }
        // (A benchmark's own file.)
        if let Some(of_this_process) = root().parent() {
            crate::temp_dirs::removed_at_end(of_this_process);
        }
    }
    #[cfg(not(test))]
    let _ = file;
    root().to_path_buf()
}

/// The folder of the copies beside the test's project `file` (none for one
/// that lies in no folder of its own in the temporary folder).
#[cfg(test)]
fn beside_a_test_project(file: &Path) -> Option<PathBuf> {
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (dir, temporary) = (whole(file.parent()?), whole(&std::env::temp_dir()));
    (dir != temporary && dir.starts_with(temporary)).then(|| dir.join(FOLDER))
}

/// Whether `path` is in a working copy.
pub fn holds(path: &Path) -> bool {
    let of_a_test = cfg!(test) && path.iter().any(|n| n == FOLDER);
    of_a_test || path.starts_with(root())
}

/// Where the working copies are: OpenOHL's cache folder, the user's own
/// (where there is none, the temporary folder: [`older_root`]; in the tests
/// [`root_for`]).
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let own = ohl_io::cache::dir().filter(|_| !cfg!(test));
        own.and_then(|d| {
            let d = d.join(FOLDER);
            made(&d)
                .and_then(|()| std::fs::canonicalize(&d))
                .inspect_err(|e| log::warn!("{}: {e}", d.display()))
                .ok()
        })
        .unwrap_or_else(older_root)
    })
}

/// Where they were until 2026-12-24: the system's temporary folder (in the
/// tests, a folder of this process in it: never another program's copies).
fn older_root() -> PathBuf {
    let t = std::env::temp_dir();
    let mut t = std::fs::canonicalize(&t).unwrap_or(t);
    if cfg!(test) {
        t.push(format!("ohl-app-copies-{}", std::process::id()));
    }
    t.join(FOLDER)
}

/// Folder `d` made, only its user's to enter.
fn made(d: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(d)
}

/// What is known of a project's working copy beside the files in it.
#[derive(Debug, Default)]
pub struct Known {
    /// The folders made in it ([`library_folder`]), empty ones too.
    folders: Vec<&'static str>,
    /// The kinds read from other files, never written into it.
    elsewhere: Vec<&'static str>,
    /// When each file was last written, as the project holds it: written
    /// again it gets this time, so that nobody takes it for a new one.
    written: Mutex<HashMap<PathBuf, SystemTime>>,
    /// When it was last looked at ([`Known::due`]).
    looked: Mutex<Option<Instant>>,
}

impl Known {
    /// A folder of the copy `work`, made.
    pub fn folder(&mut self, work: &Path, kind: &'static str) -> Result<PathBuf, String> {
        let name = library_folder(kind);
        let dir = work.join(name);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        if !self.folders.contains(&name) {
            self.folders.push(name);
        }
        Ok(dir)
    }

    /// Library `kind` is read from other files.
    pub fn read_elsewhere(&mut self, kind: &'static str) {
        self.elsewhere.push(kind);
    }

    /// The file `at` is as the project holds it.
    pub fn as_kept(&self, at: &Path) {
        if let Ok(t) = std::fs::metadata(at).and_then(|m| m.modified()) {
            let mut written = self.written.lock().unwrap_or_else(|e| e.into_inner());
            written.insert(at.to_path_buf(), t);
        }
    }

    /// Whether the copy was not looked at for `every`; then it is now.
    pub fn due(&self, every: Duration) -> bool {
        let mut looked = self.looked.lock().unwrap_or_else(|e| e.into_inner());
        let due = looked.is_none_or(|t| t.elapsed() >= every);
        if due {
            *looked = Some(Instant::now());
        }
        due
    }
}

/// The text library file `kind` is written with into a working copy.
pub fn text_of(kind: &str, text: String) -> String {
    match kind {
        "weather" => crate::model::without_wind_side(&text).unwrap_or(text),
        _ => text,
    }
}

/// What is missing in the working copy `work` (cleaned by the system, its
/// writing stopped half way) written again from the project; how many files.
/// A file there is left as it is, and one deleted on purpose stays away.
///
/// Expected cost: one look at each file (a few microseconds each); texts
/// are read only of the kinds that miss one.
pub fn restore(work: &Path, known: &Known, session: &Session) -> Result<usize, String> {
    if !work.join(working_copy::MARK).is_file() {
        working_copy::mark(work).map_err(|e| format!("{}: {e}", work.display()))?;
    }
    for f in &known.folders {
        let dir = work.join(f);
        if !dir.is_dir() {
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    let mut missing: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (kind, name) in session.engine_library_names() {
        let Some((kind, _)) = PROJECT_LIBRARIES.iter().find(|(k, _)| *k == kind) else {
            continue;
        };
        if !known.elsewhere.contains(kind) && !work.join(library_folder(kind)).join(&name).exists()
        {
            missing.entry(kind).or_default().push(name);
        }
    }
    if missing.is_empty() {
        return Ok(0);
    }
    // (After the look: a file deleted meanwhile was noted before.)
    let removed = working_copy::removed(work);
    let mut n = 0;
    for (kind, names) in missing {
        let files = session
            .engine_library_files(kind)
            .map_err(|e| e.to_string())?;
        for (name, text) in files.into_iter().filter(|(n, _)| names.contains(n)) {
            let of_copy = Path::new(library_folder(kind)).join(&name);
            if removed.contains(&of_copy) {
                continue;
            }
            let at = work.join(of_copy);
            let mut written = known.written.lock().unwrap_or_else(|e| e.into_inner());
            ohl_io::cache::write_replacing(&at, text_of(kind, text).as_bytes())
                .map_err(|e| format!("{}: {e}", at.display()))?;
            let before = written.get(&at).copied();
            let kept = before.is_some_and(|t| {
                let file = File::options().write(true).open(&at);
                file.and_then(|f| f.set_modified(t)).is_ok()
            });
            if !kept && let Ok(t) = std::fs::metadata(&at).and_then(|m| m.modified()) {
                written.insert(at, t);
            }
            n += 1;
        }
    }
    if n > 0 {
        log::info!("{n} library files missing in the working copy written again");
    }
    Ok(n)
}

/// This process's copies are in use: its lock taken in `root`, held until
/// the process ends. The first time, what earlier processes left there, and
/// where the copies were before, is removed in the background.
pub fn claim(root: &Path) {
    static HELD: OnceLock<Option<Locked>> = OnceLock::new();
    HELD.get_or_init(|| {
        let own = std::process::id();
        let held = hold(root, own)
            .inspect_err(|e| log::warn!("the libraries' working copies: no lock: {e}"))
            .ok();
        let root = root.to_path_buf();
        let cleaning = std::thread::Builder::new()
            .name("library copies".into())
            .spawn(move || {
                let mut n = remove_left(&root, own, SystemTime::now());
                let older = older_root();
                if older != root {
                    n += remove_left(&older, own, SystemTime::now());
                    // (Only once nothing is left in it.)
                    let _ = std::fs::remove_dir(older);
                }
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

/// A lock file locked, until it is dropped. Let go by name, not by closing
/// the file: a program started at that moment has the open file too for some
/// microseconds, and with it the lock. (Its process ended meanwhile, a copy
/// is taken for one in use: it stays until the next start.)
struct Locked(File);

impl Drop for Locked {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The lock file of process `pid`, locked.
fn hold(root: &Path, pid: u32) -> std::io::Result<Locked> {
    made(root)?;
    let f = open_lock(&root.join(format!("{pid}{LOCK}")), true)?;
    f.lock()?;
    Ok(Locked(f))
}

/// Lock file `f` locked, unless another process holds it.
fn free(f: File) -> Option<Locked> {
    f.try_lock().is_ok().then_some(Locked(f))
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
            Ok(f) => match free(f) {
                Some(held) => (Some(held), LEFT_AFTER),
                None => continue,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (None, UNKNOWN_AFTER),
            Err(_) => continue,
        };
        let age = if untaken(&e.path()).is_empty() {
            age
        } else {
            UNTAKEN_AFTER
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
        if let Some(_held) = open_lock(&e.path(), false).ok().and_then(free) {
            let _ = std::fs::remove_file(e.path());
        }
    }
    removed
}

/// The project holds what is in the copy `work` as it was at `then`
/// ([`left_behind`]: what is written there later, and never taken, is found
/// by its time).
pub fn in_step(work: &Path, then: SystemTime) {
    let mark = File::options()
        .write(true)
        .open(work.join(working_copy::MARK));
    if let Err(e) = mark.and_then(|f| f.set_modified(then)) {
        log::warn!("{}: {e}", work.display());
    }
}

/// The library files of the copy `work` written since the project took it
/// last ([`in_step`]): kind, path, when.
fn untaken(work: &Path) -> Vec<(&'static str, PathBuf, SystemTime)> {
    let written = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    // (A copy of a version before 2026-12-24 tells nothing.)
    let Some(taken) = written(&work.join(working_copy::MARK)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (kind, ext) in PROJECT_LIBRARIES {
        for f in crate::model::kind_files(&work.join(library_folder(kind)), kind, ext) {
            if let Some(t) = written(&f).filter(|t| *t > taken) {
                out.push((kind, f, t));
            }
        }
    }
    out
}

/// A library file saved into a copy after OHL-Design was closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// The copy.
    pub work: PathBuf,
    /// Its library kind.
    pub kind: &'static str,
    /// Its name.
    pub name: String,
    /// What it says.
    pub text: String,
    /// When it was saved.
    pub at: SystemTime,
}

/// What was saved into the copies of the project whose copy is `work` left
/// by processes that ended, and the project does not hold: the latest of
/// each file, by kind and name.
pub fn left_behind(work: &Path, session: &Session) -> Vec<Left> {
    let Some((root, name)) = work.parent().zip(work.file_name().and_then(|n| n.to_str())) else {
        return Vec::new();
    };
    let Some((project, own)) = name.rsplit_once('-') else {
        return Vec::new();
    };
    let mut out: BTreeMap<(&str, String), Left> = BTreeMap::new();
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let of = e.file_name();
        let Some((_, pid)) = (of.to_str().and_then(|n| n.rsplit_once('-')))
            .filter(|(p, pid)| *p == project && *pid != own)
        else {
            continue;
        };
        // (One still running takes its files itself.)
        let ended = open_lock(&root.join(format!("{pid}{LOCK}")), false)
            .map_or(true, |f| free(f).is_some());
        if !ended {
            continue;
        }
        for (kind, path, at) in untaken(&e.path()) {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            let Some((name, text)) = name.zip(std::fs::read_to_string(&path).ok()) else {
                continue;
            };
            let left = Left {
                work: e.path(),
                kind,
                name: name.clone(),
                text,
                at,
            };
            // (An older one of the same file is done with.)
            let before = out.remove(&(kind, name.clone()));
            let (last, older) = match before {
                Some(b) if b.at >= at => (b, Some(left)),
                b => (left, b),
            };
            if let Some(o) = older {
                settled(&o);
            }
            out.insert((kind, name), last);
        }
    }
    out.retain(|(kind, name), l| {
        let held = session.library_texts(kind);
        let taken = held.get(name).is_some_and(|t| t.text() == l.text);
        // (Not offered once the project's has changed again, either.)
        if taken {
            settled(l);
        }
        !taken
    });
    out.into_values().collect()
}

/// File `l` of a copy left is done with: as old as what the project took,
/// unless it was saved again since.
fn settled(l: &Left) {
    let at = l.work.join(library_folder(l.kind)).join(&l.name);
    let written = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if written(&at) == Some(l.at)
        && let Some(taken) = written(&l.work.join(working_copy::MARK))
    {
        let file = File::options().write(true).open(&at);
        if let Err(e) = file.and_then(|f| f.set_modified(taken)) {
            log::warn!("{}: {e}", at.display());
        }
    }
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
        let d = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-copies-{name}-{}", std::process::id())),
        );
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

    /// A program started while a lock is held has the lock file open too
    /// until it runs: the lock is let go all the same.
    #[test]
    fn a_lock_let_go_is_free_although_a_program_starting_has_its_file() {
        let r = root("starting");
        let ended = copy(&r, "end-0123456789ab-12");
        let held = hold(&r, 12).unwrap();
        let of_the_program = held.0.try_clone().unwrap();
        drop(held);
        assert_eq!(remove_left(&r, 13, later(30.0)), 1);
        assert!(!ended.exists());
        drop(of_the_program);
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
