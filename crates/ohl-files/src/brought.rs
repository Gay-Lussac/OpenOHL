// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Files brought into a folder that may have files of the same names: a
//! library file imported, a new one from a template. What is there is
//! written over only when the user said so.

use std::path::{Path, PathBuf};

use crate::write_whole;

/// What to do with the names that are taken by other contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenTaken {
    /// The files there are replaced.
    Overwrite,
    /// The files there stay, the new ones get the free names shown.
    KeepBoth,
}

/// Why nothing was written, or not all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotBrought {
    /// Names are taken that the user was not asked about (or a file asked
    /// about changed since): nothing written, these to be asked.
    Taken(Brought),
    /// Anything else, in words.
    Failed(String),
}

/// What a file's place holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum There {
    Nothing,
    /// The same content: nothing to write, nothing to ask.
    Same,
    /// Another content (one that cannot be read: empty).
    Other(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct File {
    to: PathBuf,
    content: Vec<u8>,
    there: There,
    /// The place it gets when both are kept (`to` unless that is taken).
    free: PathBuf,
}

/// Files to be written to places of their own, and what is there now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    files: Vec<File>,
}

/// The name of `path`'s file.
fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// `name` with `-2`, `-3`, … before its extension: the first that `taken`
/// does not say is taken.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2_u64..)
        .map(|n| format!("{stem}-{n}{ext}"))
        .find(|c| !taken(c))
        .expect("a name is free")
}

impl Brought {
    /// The files (place, content), and what is at the places now.
    pub fn new(files: impl IntoIterator<Item = (PathBuf, Vec<u8>)>) -> Self {
        let mut files: Vec<File> = files
            .into_iter()
            .map(|(to, content)| File {
                there: match std::fs::read(&to) {
                    Ok(t) if t == content => There::Same,
                    Ok(t) => There::Other(t),
                    Err(_) if to.symlink_metadata().is_ok() => There::Other(Vec::new()),
                    Err(_) => There::Nothing,
                },
                free: to.clone(),
                to,
                content,
            })
            .collect();
        // (Without regard to case, as the file systems of macOS and Windows
        // take names.)
        let key = |p: &Path| p.to_string_lossy().to_lowercase();
        let mut given: Vec<String> = files.iter().map(|f| key(&f.to)).collect();
        for f in files
            .iter_mut()
            .filter(|f| matches!(f.there, There::Other(_)))
        {
            let free = free_name(&name(&f.to), |c| {
                let at = f.to.with_file_name(c);
                at.symlink_metadata().is_ok() || given.contains(&key(&at))
            });
            f.free = f.to.with_file_name(free);
            given.push(key(&f.free));
        }
        Self { files }
    }

    /// How many files there are in all.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The files whose places are taken by another content: the place, and
    /// the free one beside it. Empty: nothing to ask.
    pub fn taken(&self) -> impl Iterator<Item = (&Path, &Path)> {
        self.files
            .iter()
            .filter(|f| matches!(f.there, There::Other(_)))
            .map(|f| (f.to.as_path(), f.free.as_path()))
    }

    /// Writes them, `when` what the user said about those of
    /// [`Self::taken`] (none taken: no matter), and gives where each is now.
    /// The places are looked at again first: one taken or changed since is
    /// written over by neither answer.
    pub fn write(&self, when: WhenTaken) -> Result<Vec<PathBuf>, NotBrought> {
        let now = Self::new(self.files.iter().map(|f| (f.to.clone(), f.content.clone())));
        let asked = |f: &File, now: &File| match now.there {
            There::Other(_) => {
                f.there == now.there && (when == WhenTaken::Overwrite || f.free == now.free)
            }
            There::Nothing | There::Same => true,
        };
        if !(self.files.iter().zip(&now.files)).all(|(f, n)| asked(f, n)) {
            return Err(NotBrought::Taken(now));
        }
        let mut done = Vec::new();
        for f in &now.files {
            let to = match (&f.there, when) {
                (There::Other(_), WhenTaken::KeepBoth) => &f.free,
                _ => &f.to,
            };
            if f.there != There::Same {
                let written = to
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| write_whole(to, &f.content));
                if let Err(e) = written {
                    let before = match done.len() {
                        0 => String::new(),
                        n => format!("{n} of {} written, then ", now.files.len()),
                    };
                    return Err(NotBrought::Failed(format!("{before}{}: {e}", to.display())));
                }
            }
            done.push(to.clone());
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(of: &str) -> PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-brought-{of}-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_name_taken_is_asked_about() {
        let dir = folder("asked");
        let says = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
        for (n, t) in [("a.x", "theirs"), ("a-2.x", "too"), ("same.x", "same")] {
            std::fs::write(dir.join(n), t).unwrap();
        }
        let b = Brought::new(
            [("a.x", "mine"), ("same.x", "same"), ("new.x", "new")]
                .map(|(n, t)| (dir.join(n), t.as_bytes().to_vec())),
        );
        let names: Vec<_> = b.taken().map(|(a, f)| (name(a), name(f))).collect();
        assert_eq!(names, [("a.x".to_owned(), "a-3.x".to_owned())]);
        let done = b.write(WhenTaken::KeepBoth).unwrap();
        assert_eq!(done, ["a-3.x", "same.x", "new.x"].map(|n| dir.join(n)));
        assert_eq!(
            [says("a.x"), says("a-3.x"), says("new.x")],
            ["theirs", "mine", "new"]
        );
        // (The free name shown is taken by now: asked again.)
        let Err(NotBrought::Taken(b)) = b.write(WhenTaken::KeepBoth) else {
            panic!("written unasked");
        };
        assert_eq!(
            b.taken().map(|(_, f)| name(f)).collect::<Vec<_>>(),
            ["a-4.x"]
        );
        b.write(WhenTaken::Overwrite).unwrap();
        assert_eq!([says("a.x"), says("a-2.x")], ["mine", "too"]);
    }

    /// What came to a place between the question and its answer was not
    /// asked about.
    #[test]
    fn an_answer_is_for_what_was_there() {
        let dir = folder("since");
        let at = dir.join("a.x");
        let says = || std::fs::read_to_string(&at).unwrap();
        let b = Brought::new([(at.clone(), b"mine".to_vec())]);
        assert_eq!(b.taken().count(), 0);
        for theirs in ["came", "changed"] {
            let before = Brought::new([(at.clone(), b"mine".to_vec())]);
            std::fs::write(&at, theirs).unwrap();
            for b in [&b, &before] {
                for when in [WhenTaken::Overwrite, WhenTaken::KeepBoth] {
                    assert!(matches!(b.write(when), Err(NotBrought::Taken(_))));
                    assert_eq!(says(), theirs);
                }
            }
        }
    }

    /// Two files of one name and another in the same run do not take each
    /// other's free names.
    #[test]
    fn free_names_are_given_once() {
        let dir = folder("once");
        std::fs::write(dir.join("a.x"), "1").unwrap();
        let b = Brought::new(["a.x", "A-2.x"].map(|n| (dir.join(n), b"2".to_vec())));
        assert_eq!(
            b.taken().map(|(_, f)| name(f)).collect::<Vec<_>>(),
            ["a-3.x"]
        );
        assert_eq!(free_name("roads", |n| n == "roads-2"), "roads-3");
        assert_eq!(free_name(".x", |_| false), ".x-2");
    }
}
