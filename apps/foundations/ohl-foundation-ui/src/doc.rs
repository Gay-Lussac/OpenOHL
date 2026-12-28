// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A file being edited: its text, what was changed, and the file on disk.
//!
//! The text is the truth: a field writes one value into it and all else
//! stays, byte for byte. What was read and not changed is never written
//! anew from its values.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ohl_structure_edit::{NotWritten, write_over, write_whole};
use toml_edit::DocumentMut;

use crate::files::written;

/// Most steps kept to undo.
const STEPS: usize = 500;

/// A text of before, and what was done then.
struct Step {
    what: String,
    text: String,
}

/// The file on disk beside what was last read or saved of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Disk {
    /// The same.
    Same,
    /// Written by someone else since, while there are changes here.
    Changed(String),
    /// Not there any more, or not readable.
    Gone,
}

/// Why a text was not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotSaved {
    /// It is in no file yet.
    NoFile,
    /// The file is not what was last read of it: to be asked.
    Changed,
    Failed(String),
}

/// A text with its file.
pub(crate) struct Doc {
    /// Its file (none: in none yet).
    path: Option<PathBuf>,
    /// The file's text as last read or saved; for one in no file, the text
    /// it began with.
    base: String,
    seen: Option<SystemTime>,
    pub disk: Disk,
    /// Why the file could not be read at all.
    pub unread: Option<String>,
    text: String,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The field whose changes make one step while it is typed in.
    open: Option<String>,
}

impl Doc {
    /// The file at `path`.
    pub fn read(path: PathBuf) -> Self {
        let mut d = Self::new(String::new());
        // (Its time first: written once more while it is read, it is read
        // again.)
        d.seen = written(&path);
        match std::fs::read_to_string(&path) {
            Ok(t) => {
                d.base.clone_from(&t);
                d.text = t;
            }
            Err(e) => d.unread = Some(e.to_string()),
        }
        d.path = Some(path);
        d
    }

    /// One in no file yet.
    pub fn new(text: String) -> Self {
        Self {
            path: None,
            base: text.clone(),
            seen: None,
            disk: Disk::Same,
            unread: None,
            text,
            undo: Vec::new(),
            redo: Vec::new(),
            open: None,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Its file's text, as last read or saved.
    pub fn base(&self) -> &str {
        without_mark(&self.base)
    }

    /// The text without the mark some editors begin a file with.
    pub fn plain(&self) -> &str {
        without_mark(&self.text)
    }

    /// Whether it has changes its file does not have.
    pub fn unsaved(&self) -> bool {
        self.text != self.base
    }

    /// Looks at the file: true when the text was read anew. With changes
    /// here nothing is taken, [`Self::disk`] says what is there.
    pub fn look(&mut self) -> bool {
        let Some(path) = &self.path else {
            return false;
        };
        let now = written(path);
        if now == self.seen {
            return false;
        }
        let read = std::fs::read_to_string(path);
        self.seen = now;
        match read {
            Ok(t) => {
                let was_unread = self.unread.take().is_some();
                if t == self.base && !was_unread {
                    self.disk = Disk::Same;
                    return false;
                }
                if self.unsaved() {
                    self.disk = Disk::Changed(t);
                    return false;
                }
                self.replace(t);
                true
            }
            Err(_) if self.unsaved() => {
                self.disk = Disk::Gone;
                false
            }
            Err(e) => {
                self.unread = Some(e.to_string());
                true
            }
        }
    }

    /// The file's text instead of the one here, to be undone.
    fn replace(&mut self, text: String) {
        self.end();
        let old = std::mem::replace(&mut self.text, text.clone());
        if !old.is_empty() {
            self.keep("the file read again", old);
        }
        self.base = text;
        self.disk = Disk::Same;
    }

    /// Takes what is on disk; the changes here can be undone back to.
    pub fn take_disk(&mut self) {
        if let Disk::Changed(t) = std::mem::replace(&mut self.disk, Disk::Same) {
            self.replace(t);
        }
    }

    /// Goes on with the text here: saved, it takes the place of what is on
    /// disk now.
    pub fn keep_mine(&mut self) {
        if let Disk::Changed(t) = std::mem::replace(&mut self.disk, Disk::Same) {
            self.base = t;
        }
    }

    fn keep(&mut self, what: &str, text: String) {
        self.undo.push(Step {
            what: what.to_owned(),
            text,
        });
        let more = self.undo.len().saturating_sub(STEPS);
        self.undo.drain(..more);
        self.redo.clear();
    }

    /// One change, `what` in words. Changes with the same `field` one after
    /// the other are one step, each made from the text before the first: a
    /// value deleted and typed anew keeps its place and its comment.
    pub fn edit(
        &mut self,
        what: &str,
        field: Option<&str>,
        change: impl FnOnce(&mut DocumentMut) -> Result<(), String>,
    ) -> Result<(), String> {
        let going_on = field.is_some() && self.open.as_deref() == field;
        if !going_on {
            self.end();
        }
        let from = match self.undo.last() {
            Some(s) if going_on => s.text.clone(),
            _ => self.text.clone(),
        };
        let mut doc: DocumentMut = without_mark(&from)
            .parse()
            .map_err(|e: toml_edit::TomlError| e.to_string())?;
        change(&mut doc)?;
        let text = spliced(&from, &doc.to_string());
        if !going_on {
            if text == from {
                return Ok(());
            }
            self.keep(what, from);
            self.open = field.map(str::to_owned);
        }
        self.text = text;
        Ok(())
    }

    /// The field typed in is left: its changes are one step, or none.
    pub fn end(&mut self) {
        if self.open.take().is_some() && self.undo.last().is_some_and(|s| s.text == self.text) {
            self.undo.pop();
        }
    }

    /// The changes of `field` going on taken back as if they had not been
    /// made: a drag given up.
    pub fn give_up(&mut self, field: &str) {
        if self.open.as_deref() == Some(field) {
            self.open = None;
            if let Some(s) = self.undo.pop() {
                self.text = s.text;
            }
        }
    }

    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|s| s.what.as_str())
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|s| s.what.as_str())
    }

    /// Takes the last step back: what it was.
    pub fn undo(&mut self) -> Option<String> {
        self.end();
        swap(&mut self.undo, &mut self.redo, &mut self.text)
    }

    /// Makes it again.
    pub fn redo(&mut self) -> Option<String> {
        self.end();
        swap(&mut self.redo, &mut self.undo, &mut self.text)
    }

    /// Writes it to its file, or to `to`, which is its file from then on.
    /// `over`: also where the file is not what was last read of it.
    pub fn save(&mut self, to: Option<&Path>, over: bool) -> Result<PathBuf, NotSaved> {
        let path = (to.or(self.path.as_deref()))
            .ok_or(NotSaved::NoFile)?
            .to_owned();
        if self.path.as_deref() == Some(&path) && !over {
            if let Err(e) = write_over(&path, &self.base, &self.text) {
                self.disk = match e {
                    NotWritten::Changed(t) => Disk::Changed(t),
                    NotWritten::Gone => Disk::Gone,
                    NotWritten::Failed(e) => return Err(NotSaved::Failed(e)),
                };
                return Err(NotSaved::Changed);
            }
        } else {
            write_whole(&path, self.text.as_bytes())
                .map_err(|e| NotSaved::Failed(format!("{}: {e}", path.display())))?;
        }
        self.end();
        self.base.clone_from(&self.text);
        self.seen = written(&path);
        (self.disk, self.unread) = (Disk::Same, None);
        self.path = Some(path.clone());
        Ok(path)
    }
}

/// The last text of `from` in place of `text`, that one kept in `to`.
fn swap(from: &mut Vec<Step>, to: &mut Vec<Step>, text: &mut String) -> Option<String> {
    let s = from.pop()?;
    let now = std::mem::replace(text, s.text);
    to.push(Step {
        what: s.what.clone(),
        text: now,
    });
    Some(s.what)
}

fn without_mark(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// `new` with every line of `old` that did not change as it stood there: its
/// line end, a mark at the start, no line end at the last.
fn spliced(old: &str, new: &str) -> String {
    let mark = &old[..old.len() - without_mark(old).len()];
    let bare = |l: &str| l.trim_end_matches(['\n', '\r']).to_owned();
    let before: Vec<&str> = without_mark(old).split_inclusive('\n').collect();
    let after: Vec<&str> = new.split_inclusive('\n').collect();
    let same = |(a, b): &(&&str, &&str)| bare(a) == bare(b);
    let first = (before.iter().zip(&after)).take_while(same).count();
    let last = (before.iter().rev().zip(after.iter().rev()))
        .take_while(same)
        .count()
        .min(before.len().min(after.len()) - first);
    let end = if old.contains("\r\n") { "\r\n" } else { "\n" };
    let (old_ones, new_ones) = (
        &before[first..before.len() - last],
        &after[first..after.len() - last],
    );
    // (Line for line where none came or went.)
    let end_of = |k: usize| match old_ones.get(k) {
        Some(l) if old_ones.len() == new_ones.len() => &l[bare(l).len()..],
        _ => end,
    };
    let changed = (new_ones.iter().enumerate()).map(|(k, l)| bare(l) + end_of(k));
    let lines = (before[..first].iter().map(|l| (*l).to_owned()))
        .chain(changed)
        .chain((before[before.len() - last..].iter()).map(|l| (*l).to_owned()));
    let mut out = String::with_capacity(new.len());
    for l in lines {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(end);
        }
        out.push_str(&l);
    }
    format!("{mark}{out}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree;

    fn file(tag: &str, text: &str) -> PathBuf {
        let path = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-doc-{tag}-{}", std::process::id())),
        );
        std::fs::write(&path, text).unwrap();
        path
    }

    /// Written by someone else, a while later.
    fn write_later(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let f = std::fs::File::options().write(true).open(path).unwrap();
        f.set_modified(later).unwrap();
    }

    fn depth(d: &mut Doc, v: &str) {
        d.edit("depth", Some("depth"), |doc| {
            if v.is_empty() {
                tree::remove(doc, "depth");
                Ok(())
            } else {
                tree::set(doc, "depth", v.into())
            }
        })
        .unwrap();
    }

    /// Line ends, the mark at the start, a last line without its end: as they
    /// were but in the line changed.
    #[test]
    fn what_is_not_changed_stays_byte_for_byte() {
        for text in [
            "\u{feff}# head\r\nid = 'x'   # odd\r\ndepth = \"1 m\"  # why\r\nzz = [1,2 ,3]",
            "depth = \"1 m\"  # why\nid = 'x'\n\n\n",
            "\u{feff}depth = \"1 m\"  # why",
            "id = 'x'\r\ndepth = \"1 m\"  # why\n# mixed\r\n",
        ] {
            let mut d = Doc::new(text.to_owned());
            depth(&mut d, "2 m");
            assert_eq!(d.text(), text.replace("1 m", "2 m"), "{text:?}");
            d.end();
            assert_eq!(d.undo().as_deref(), Some("depth"));
            assert_eq!(d.text(), text);
            assert!(!d.unsaved());
        }
    }

    #[test]
    fn a_line_added_at_the_end_ends_the_one_before() {
        let mut d = Doc::new("a = 1\r\nb = 2".to_owned());
        d.edit("c", None, |doc| tree::set(doc, "c", 3.into()))
            .unwrap();
        assert!(d.text().starts_with("a = 1\r\nb = 2\r\nc = 3"));
    }

    #[test]
    fn a_field_typed_in_is_one_step_and_keeps_its_comment() {
        let text = "depth = \"1 m\"  # why\nid = 'x'\n";
        let mut d = Doc::new(text.to_owned());
        for v in ["", "3", "32", "3 m"] {
            depth(&mut d, v);
        }
        assert_eq!(d.text(), text.replace("1 m", "3 m"));
        d.end();
        depth(&mut d, "4 m");
        depth(&mut d, "3 m");
        d.end();
        assert_eq!(d.undo_name(), Some("depth"));
        d.undo();
        assert_eq!(d.text(), text, "typed back is no step");
        assert!(d.undo().is_none());
        assert_eq!(d.redo().as_deref(), Some("depth"));
        assert_eq!(d.text(), text.replace("1 m", "3 m"));
    }

    /// Saved, the file is another one than before (written beside, renamed):
    /// no change by another program. A later one still is.
    #[test]
    fn its_own_save_is_no_change_from_outside() {
        let path = file("own", "a = 1\n");
        let mut d = Doc::read(path.clone());
        for v in 2..5 {
            d.edit("a", None, |doc| tree::set(doc, "a", v.into()))
                .unwrap();
            d.save(None, false).unwrap();
            assert!(!d.look() && d.disk == Disk::Same && !d.unsaved());
        }
        write_later(&path, "a = 9\n");
        assert!(d.look());
        assert_eq!(d.text(), "a = 9\n");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_file_written_meanwhile_is_never_written_over_unasked() {
        let path = file("over", "a = 1\n");
        let mut d = Doc::read(path.clone());
        // Without changes here it is read again.
        write_later(&path, "a = 2\n");
        assert!(d.look());
        assert_eq!((d.text(), d.unsaved()), ("a = 2\n", false));
        let set = |d: &mut Doc, v: i64| {
            d.edit("a", None, |doc| tree::set(doc, "a", v.into()))
                .unwrap();
        };
        set(&mut d, 3);
        // Written the moment before it is saved: seen all the same.
        std::fs::write(&path, "a = 4\n").unwrap();
        assert_eq!(d.save(None, false), Err(NotSaved::Changed));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 4\n");
        assert_eq!(d.disk, Disk::Changed("a = 4\n".into()));
        // The file's taken: the change here comes back with undo.
        d.take_disk();
        assert_eq!((d.text(), d.unsaved()), ("a = 4\n", false));
        d.undo();
        assert_eq!((d.text(), d.unsaved()), ("a = 3\n", true));
        // Asked, and mine kept.
        assert!(d.save(None, false).is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 3\n");
        set(&mut d, 5);
        std::fs::remove_file(&path).unwrap();
        assert!(!d.look());
        assert_eq!(d.disk, Disk::Gone);
        assert_eq!(d.save(None, false), Err(NotSaved::Changed));
        assert!(d.save(None, true).is_ok());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 5\n");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            Doc::new(String::new()).save(None, true),
            Err(NotSaved::NoFile)
        );
    }
}
