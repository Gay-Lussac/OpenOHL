// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The working copies of a project's libraries: files OHL-Design writes out
//! of the project, which OHL-Structure and OHL-Foundations edit too.
//!
//! The project holds the libraries. A file that is not there says nothing:
//! the system may have cleaned the folder, or its writing stopped half way.
//! So what a program deletes there it **notes by name** ([`remove_file`]),
//! and only a file noted is taken out of the project; any other is written
//! again.
//!
//! The note is an empty file at the same place under `removed/` in the
//! copy's folder. The copy is known by a file of its own ([`MARK`]); a file
//! deleted anywhere else is only deleted.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, io};

/// The file that makes a folder a working copy.
pub const MARK: &str = "working-copy.txt";

/// The folder of the notes.
const REMOVED: &str = "removed";

/// How far above a library file its working copy's folder is looked for
/// (`structures/Foundations/<file>` is the deepest).
const LEVELS: usize = 4;

const WORDS: &str = "OHL-Design's working copy of the libraries of a project.\n\
                     The project holds them: this folder is written again when it is needed.\n";

/// Makes `root` a working copy.
pub fn mark(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    fs::write(root.join(MARK), WORDS)
}

/// The working copy `file` lies in, if any.
fn root_of(file: &Path) -> Option<&Path> {
    file.ancestors()
        .skip(1)
        .take(LEVELS)
        .find(|d| d.join(MARK).is_file())
}

/// Deletes the library file `file`, and in a working copy notes it, so that
/// the project lets it go too.
pub fn remove_file(file: &Path) -> io::Result<()> {
    if let Some(root) = root_of(file)
        && let Ok(name) = file.strip_prefix(root)
    {
        // (Noted first: a note beside a file still there counts for nothing.)
        let note = root.join(REMOVED).join(name);
        if let Some(d) = note.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(note, "")?;
    }
    fs::remove_file(file)
}

/// What was deleted on purpose in the working copy `root` and is not there:
/// the paths in it. A note of a file written again since is let go.
///
/// Another program may be deleting one meanwhile, its note written and the
/// file still there: that note stays, and counts once the file is gone.
pub fn removed(root: &Path) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let notes = root.join(REMOVED);
    let mut dirs = vec![(notes.clone(), LEVELS)];
    while let Some((dir, levels)) = dirs.pop() {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let at = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if levels > 1 {
                    dirs.push((at, levels - 1));
                }
            } else if let Ok(name) = at.strip_prefix(&notes) {
                match (written(&root.join(name)), written(&at)) {
                    (None, _) => {
                        out.insert(name.to_owned());
                    }
                    (Some(file), Some(note)) if file > note => {
                        let _ = fs::remove_file(&at);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The note of `name` in the working copy `root` let go: the project was
/// told.
pub fn forget(root: &Path, name: &Path) -> io::Result<()> {
    match fs::remove_file(root.join(REMOVED).join(name)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// When the file `at` was last written; none where there is none.
fn written(at: &Path) -> Option<SystemTime> {
    let m = fs::metadata(at).ok()?;
    // (Where the system keeps no times, a file there is only there.)
    Some(m.modified().unwrap_or(SystemTime::UNIX_EPOCH))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let d = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-working-{tag}-{}", std::process::id())),
        );
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("structures/Foundations")).unwrap();
        for f in ["a.ohls", "b.ohls", "Foundations/c.ohlfo"] {
            fs::write(d.join("structures").join(f), "x").unwrap();
        }
        d
    }

    /// Only what was deleted by name is noted; a file that went by itself
    /// is not.
    #[test]
    fn a_deletion_is_noted_a_loss_is_not() {
        let d = folder("noted");
        mark(&d).unwrap();
        fs::remove_file(d.join("structures/a.ohls")).unwrap();
        assert!(removed(&d).is_empty());
        remove_file(&d.join("structures/b.ohls")).unwrap();
        remove_file(&d.join("structures/Foundations/c.ohlfo")).unwrap();
        let noted = removed(&d);
        assert_eq!(noted.len(), 2, "{noted:?}");
        assert!(noted.contains(Path::new("structures/b.ohls")));
        // Written again: no longer deleted, also when it goes by itself later.
        let minute = std::time::Duration::from_secs(60);
        let b = d.join("structures/b.ohls");
        fs::write(&b, "y").unwrap();
        let file = fs::File::options().write(true).open(&b).unwrap();
        // (Not yet deleted, only noted: the note stays.)
        file.set_modified(SystemTime::now() - minute).unwrap();
        assert_eq!(removed(&d).len(), 1);
        fs::remove_file(&b).unwrap();
        assert_eq!(removed(&d).len(), 2);
        fs::write(&b, "y").unwrap();
        let file = fs::File::options().write(true).open(&b).unwrap();
        file.set_modified(SystemTime::now() + minute).unwrap();
        assert_eq!(removed(&d).len(), 1);
        fs::remove_file(&b).unwrap();
        let left = removed(&d);
        let c = Path::new("structures/Foundations/c.ohlfo");
        assert!(left.len() == 1 && left.contains(c), "{left:?}");
        forget(&d, c).unwrap();
        assert!(removed(&d).is_empty());
        forget(&d, c).unwrap();
    }

    /// A folder of the user's own gets no notes.
    #[test]
    fn elsewhere_a_file_is_only_deleted() {
        let d = folder("plain");
        remove_file(&d.join("structures/a.ohls")).unwrap();
        assert!(!d.join("structures/a.ohls").exists() && !d.join(REMOVED).exists());
        assert!(remove_file(&d.join("structures/none.ohls")).is_err());
    }
}
