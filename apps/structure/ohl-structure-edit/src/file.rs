// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A structure file being edited: its text, the structure as last read,
//! the undo and redo of whole edits, saving.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use ohl_structures::{LibraryItem, StructureType};
use toml_edit::DocumentMut;

use crate::NotWritten;

/// Most edits kept for undo.
const UNDO_STEPS: usize = 500;

/// The next revision, unique among every file of the process.
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

fn next_revision() -> u64 {
    NEXT_REVISION.fetch_add(1, Ordering::Relaxed)
}

/// What follows an edit (2026-11-18: the automatic joint layout lays out
/// again the joints an edit touches, in the same undo step): given the
/// file before and after the edit ([`Edited`]), the text to keep instead
/// and a message for the edit (none: nothing to change).
pub type AfterEdit = Arc<dyn Fn(&Edited<'_>) -> Option<(String, String)> + Send + Sync>;

/// An edit as [`AfterEdit`] is given it: the file before (its text and as
/// read) and after (its text and document), so that what follows need not
/// read the file again.
#[derive(Debug, Clone, Copy)]
pub struct Edited<'a> {
    /// The text before.
    pub before_text: &'a str,
    /// The structure before, as read.
    pub before: &'a StructureType,
    /// The text after.
    pub after_text: &'a str,
    /// The document after.
    pub after: &'a DocumentMut,
}

/// [`AfterEdit`] kept by a file (cloned with it, shown by name only).
#[derive(Clone, Default)]
pub struct Follow(Option<AfterEdit>);

impl std::fmt::Debug for Follow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Follow(set)"
        } else {
            "Follow(none)"
        })
    }
}

/// One step of the history: the text before (undo) or after (redo) it.
#[derive(Debug, Clone)]
struct Step {
    what: String,
    text: String,
}

/// A structure file being edited. Every change goes through
/// [`StructureFile::edit`]: one undo step each, or one for a whole group
/// ([`StructureFile::begin`] … [`StructureFile::end`], e.g. a drag).
#[derive(Debug, Clone)]
pub struct StructureFile {
    /// Where it is read from and saved to (none: not saved yet).
    path: Option<PathBuf>,
    doc: DocumentMut,
    /// The text of `doc`, written once per revision (asked for every frame:
    /// hashed, compared with the saved one).
    text: OnceLock<String>,
    /// Changes with every change of the text, unique among the files: what
    /// is worked out from the file is kept while it stays.
    revision: u64,
    /// The structure as last read (kept while the text does not read).
    read: Arc<StructureType>,
    /// Why the text does not read now.
    error: Option<String>,
    /// The text on disk (unsaved changes when different).
    saved: String,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// A group of edits open: the text before it.
    group: Option<Step>,
    /// What follows each edit ([`StructureFile::set_follow`]).
    follow: Follow,
    /// What the last edits' follow said, for the edit's message.
    followed: Option<String>,
}

impl StructureFile {
    /// The file `path`, read (refused when it does not read).
    pub fn open(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut f = Self::parse(&text, Some(path))?;
        f.saved = text;
        Ok(f)
    }

    /// From `text` (a file `path` or none: not saved yet). Points the file
    /// places along a member (written before 2026-10-21) are put on a
    /// joint inserted there, as the structure reads them
    /// ([`crate::links::insert_joints_on_members`]), and joints and members
    /// written inline (`member = [{…}]`) are written one table each
    /// ([`crate::edits::tables_form`]): the file shows changes not saved
    /// yet.
    pub fn parse(text: &str, path: Option<&Path>) -> Result<Self, String> {
        let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
        let name = path.unwrap_or(Path::new("structure.ohls"));
        let mut read = StructureType::parse(name, text).map_err(|e| e.to_string())?;
        // Joints and members written inline (`member = [{…}]`): one table
        // each, the form every edit finds them in (the same data).
        let turned = crate::edits::tables_form(&mut doc);
        if crate::links::insert_joints_on_members(&mut doc)? || turned {
            read = StructureType::parse(name, &doc.to_string()).map_err(|e| e.to_string())?;
        }
        crate::body::check(&read)?;
        Ok(Self {
            path: path.map(Path::to_path_buf),
            doc,
            text: OnceLock::new(),
            revision: next_revision(),
            read: Arc::new(read),
            error: None,
            saved: if path.is_some() {
                text.to_owned()
            } else {
                String::new()
            },
            undo: Vec::new(),
            redo: Vec::new(),
            group: None,
            follow: Follow::default(),
            followed: None,
        })
    }

    /// Where it is saved.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The text as edited.
    pub fn text(&self) -> String {
        self.text_ref().to_owned()
    }

    /// The text as edited, without a copy.
    pub fn text_ref(&self) -> &str {
        self.text.get_or_init(|| self.doc.to_string())
    }

    /// The text's revision: another after every change (edit, undo, redo,
    /// reload), never the same for two files.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The file as edited.
    pub fn doc(&self) -> &DocumentMut {
        &self.doc
    }

    /// The structure as last read.
    pub fn structure(&self) -> &StructureType {
        &self.read
    }

    /// The structure as last read, shared (no copy).
    pub fn structure_arc(&self) -> Arc<StructureType> {
        Arc::clone(&self.read)
    }

    /// Why the text as edited does not read (the structure shown is the
    /// last that did).
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// How many edits can be undone (the place of an edit made elsewhere,
    /// e.g. in the section library, in the same history).
    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    /// How many undone edits can be redone.
    pub fn redo_steps(&self) -> usize {
        self.redo.len()
    }

    /// Changes not saved.
    pub fn dirty(&self) -> bool {
        self.text_ref() != self.saved
    }

    /// What follows each edit from now on (none: nothing): given the file
    /// before and after an edit, the text to keep and a message — in the
    /// same undo step ([`StructureFile::edit`]).
    pub fn set_follow(&mut self, follow: Option<AfterEdit>) {
        self.follow = Follow(follow);
    }

    /// Something follows edits.
    pub fn has_follow(&self) -> bool {
        self.follow.0.is_some()
    }

    /// What the edits' follow said since last asked (the edit's message).
    pub fn take_followed(&mut self) -> Option<String> {
        self.followed.take()
    }

    /// Makes an edit (`what`, in words): `f` changes the file given the
    /// structure as last read. One undo step when the text changed (none
    /// inside a group); the redo is dropped. A file whose recipes take a
    /// pressure of the line after the edit is raised to version 6
    /// ([`crate::raise_for_line_pressures`]). What follows the edit
    /// ([`StructureFile::set_follow`]) is in the same step.
    pub fn edit<R>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut DocumentMut, &StructureType) -> R,
    ) -> R {
        self.edit_with(what, f, true)
    }

    /// [`StructureFile::edit`] without what follows edits (the automatic
    /// joint layout's own run).
    pub fn edit_alone<R>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut DocumentMut, &StructureType) -> R,
    ) -> R {
        self.edit_with(what, f, false)
    }

    fn edit_with<R>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut DocumentMut, &StructureType) -> R,
        follow: bool,
    ) -> R {
        let before = self.text();
        let r = f(&mut self.doc, &self.read);
        crate::raise_for_line_pressures(&mut self.doc);
        let mut after = self.doc.to_string();
        if follow
            && after != before
            && let Some(hook) = self.follow.0.clone()
            && let Some((text, said)) = hook(&Edited {
                before_text: &before,
                before: &self.read,
                after_text: &after,
                after: &self.doc,
            })
            && let Ok(doc) = text.parse::<DocumentMut>()
        {
            self.doc = doc;
            after = text;
            if !said.is_empty() {
                self.followed = Some(said);
            }
        }
        // `f` had the document: its text is written again in any case.
        self.text = OnceLock::new();
        if after != before {
            if self.group.is_none() {
                self.push_undo(Step {
                    what: what.to_owned(),
                    text: before,
                });
            }
            self.redo.clear();
            self.reread(&after);
        }
        r
    }

    /// Opens a group: the edits until [`StructureFile::end`] are one undo
    /// step (`what`). A group already open stays.
    pub fn begin(&mut self, what: &str) {
        if self.group.is_none() {
            self.group = Some(Step {
                what: what.to_owned(),
                text: self.text(),
            });
        }
    }

    /// Closes the group: one undo step when it changed the text.
    pub fn end(&mut self) {
        if let Some(step) = self.group.take()
            && step.text != self.text_ref()
        {
            self.push_undo(step);
        }
    }

    /// A group is open.
    pub fn in_group(&self) -> bool {
        self.group.is_some()
    }

    fn push_undo(&mut self, step: Step) {
        self.undo.push(step);
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
    }

    /// What undo would take back.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.last().map(|s| s.what.as_str())
    }

    /// What redo would make again.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|s| s.what.as_str())
    }

    /// Takes back the last edit; what it was.
    pub fn undo(&mut self) -> Option<String> {
        self.end();
        let step = self.undo.pop()?;
        let now = self.text();
        self.set_text(&step.text);
        self.redo.push(Step {
            what: step.what.clone(),
            text: now,
        });
        Some(step.what)
    }

    /// Makes the last edit taken back again; what it was.
    pub fn redo(&mut self) -> Option<String> {
        self.end();
        let step = self.redo.pop()?;
        let now = self.text();
        self.set_text(&step.text);
        self.push_undo(Step {
            what: step.what.clone(),
            text: now,
        });
        Some(step.what)
    }

    fn set_text(&mut self, text: &str) {
        if let Ok(doc) = text.parse::<DocumentMut>() {
            self.doc = doc;
            self.text = OnceLock::new();
        }
        self.reread(text);
    }

    fn reread(&mut self, text: &str) {
        self.revision = next_revision();
        let path = self
            .path
            .clone()
            .unwrap_or_else(|| PathBuf::from("structure.ohls"));
        match StructureType::parse(&path, text)
            .map_err(|e| e.message)
            .and_then(|t| crate::body::check(&t).map(|()| t))
        {
            Ok(t) => {
                self.read = Arc::new(t);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// `text`, what its file says now, instead of the one here: one step to
    /// undo. Refused, nothing changed, where it does not read.
    pub fn take(&mut self, text: &str) -> Result<(), String> {
        self.end();
        let new = Self::parse(text, self.path.as_deref())?;
        self.push_undo(Step {
            what: "the file read again".to_owned(),
            text: self.text(),
        });
        self.redo.clear();
        self.saved = text.to_owned();
        let text = new.text();
        self.set_text(&text);
        Ok(())
    }

    /// Saves to its file (or `to`, which it is then saved to from now on).
    /// Refused while the text does not read; and, unless `over`, where its
    /// file is not what was last read or saved of it
    /// ([`NotWritten::Changed`], [`NotWritten::Gone`]: to be asked).
    pub fn save(&mut self, to: Option<&Path>, over: bool) -> Result<PathBuf, NotWritten> {
        self.end();
        let failed = NotWritten::Failed;
        if let Some(e) = &self.error {
            return Err(failed(format!("the file does not read: {e}")));
        }
        let path = to
            .map(Path::to_path_buf)
            .or_else(|| self.path.clone())
            .ok_or_else(|| failed("no file yet: Save as".to_owned()))?;
        let text = self.text();
        StructureType::parse(&path, &text).map_err(|e| failed(e.to_string()))?;
        if self.path.as_deref() == Some(&path) && !over {
            crate::write_over(&path, &self.saved, &text)?;
        } else {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)
                    .map_err(|e| failed(format!("{}: {e}", dir.display())))?;
            }
            crate::write_whole(&path, text.as_bytes())
                .map_err(|e| failed(format!("{}: {e}", path.display())))?;
        }
        self.saved = text;
        self.path = Some(path.clone());
        Ok(path)
    }
}
