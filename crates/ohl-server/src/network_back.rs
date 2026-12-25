// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The work coming back** (O17, the one country-wide model's C4; ADR-0013;
//! decided 2026-12-09: "should be a offline working set but also be
//! imported back as a new branch as default to be compared to the
//! existing. if multiple branches in the model then it should also be
//! multiple new branches (e.g. construction phases)").
//!
//! [`NetHost::import_branches`] takes an exported project file — an
//! offline working set or an export of chosen routes, recorded on the
//! network ([`ohl_store_pg::offline`]) — and makes **one new branch over
//! the exported routes per project line of the file** (its `main` and
//! every branch made on the desktop), each from the export's base (its
//! bases per route the route revisions recorded with the export), never
//! merged and never new routes; its page *What this branch changes*
//! compares it with main. Decided 2026-12-12 (the plan's new questions
//! 1–5, as recommended):
//!
//! 1. a file whose line does not come from a recorded export of this
//!    network is refused (work files made elsewhere come in through the
//!    importer, the versions per route's question 16);
//! 2. an object added on the desktop under an id the model has outside
//!    the export is renamed `BRANCH-id`, what refers to it following (the
//!    session's own rename, as the join renames), listed;
//! 3. library files changed on the desktop are left out of the branch and
//!    listed (an addition is a library request);
//! 4. a project line brought back already is refused, naming the branch
//!    it made (a later state of it comes as a further branch);
//! 5. the branches are named `FILE-PROJECTLINE` (`-2`, `-3`, … when
//!    taken), made by the importing user, listed with the branches until
//!    merged or removed.
//!
//! Each project line is brought back **all or nothing** — verified as a
//! bundle is (every revision and blob against its hash, every parent
//! known, the line coming from the export's revision), its changes applied
//! on its branch as one command decided by the importing user's rights on
//! that branch now and the rules of shared towers, then committed; a line
//! refused leaves nothing (its branch removed again) and the others still
//! come. Refused for the whole file: no export record, an export this
//! network does not know, another user's export, plugins other than the
//! model's set. Read-only objects of the export (its context and the
//! routes met) changed in the file are not brought back, listed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use ohl_session::join::{NETWORK_KINDS, fresh_id};
use ohl_session::offline::{OfflineChanges, offline_changes, tree_object_hashes};
use ohl_session::rights::UserRights;
use ohl_session::versions::{Bundle, MAIN, short};
use ohl_session::{Command, Kind, Session};
use ohl_store_pg::offline::OfflineExport;

use super::NetHost;
use crate::{BranchesBack, LineBack, Op};

/// The longest `FILE-PROJECTLINE` before a number is added (characters).
const NAME_MAX: usize = 80;

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// `text` as a part of a branch name: letters, digits, `_`, `.` and `-`
/// kept, anything else `-` (a file's extension `.ohl` dropped).
fn word(text: &str) -> String {
    let text = text.strip_suffix(".ohl").unwrap_or(text);
    let w: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let w = w.trim_matches('-');
    if w.is_empty() {
        "file".to_owned()
    } else {
        w.to_owned()
    }
}

/// A project file and its SQLite companions copied (a scratch copy to
/// rename in).
fn copy_project(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to).map_err(s)?;
    for ext in ["-wal", "-shm"] {
        let f = PathBuf::from(format!("{}{ext}", from.display()));
        if f.exists() {
            std::fs::copy(&f, format!("{}{ext}", to.display())).map_err(s)?;
        }
    }
    Ok(())
}

/// What a project line brings, sorted: the objects to put and delete on
/// its branch; library files and read-only objects left out (listed).
struct Sorted {
    puts: Vec<(Kind, String, serde_json::Value)>,
    deletes: Vec<(Kind, String)>,
    libraries: Vec<String>,
    read_only: Vec<String>,
}

fn sort(
    changes: OfflineChanges,
    exported: &BTreeMap<(Kind, String), String>,
    wanted: &BTreeSet<(Kind, String)>,
) -> Sorted {
    let mut out = Sorted {
        puts: Vec::new(),
        deletes: Vec::new(),
        libraries: changes
            .libraries
            .iter()
            .map(|(k, n)| format!("{k}/{n}"))
            .collect(),
        read_only: Vec::new(),
    };
    let read_only = |k: &(Kind, String)| exported.contains_key(k) && !wanted.contains(k);
    for (kind, id, value) in changes.puts {
        let key = (kind, id);
        if kind == Kind::Library {
            out.libraries.push(key.1);
        } else if read_only(&key) {
            out.read_only.push(format!("{} {}", kind.as_str(), key.1));
        } else {
            out.puts.push((kind, key.1, value));
        }
    }
    for key in changes.deletes {
        if key.0 == Kind::Library {
            out.libraries.push(key.1);
        } else if read_only(&key) {
            out.read_only.push(format!("{} {}", key.0.as_str(), key.1));
        } else {
            out.deletes.push(key);
        }
    }
    out.libraries.sort();
    out.libraries.dedup();
    out
}

impl NetHost {
    /// Brings exported project file `path` (named `file_name` by its
    /// user) back for `user` (acting with `rights`) as new branches over
    /// its routes, one per project line (see the module's notes). Refused
    /// whole: not an export of this network, another user's, plugins other
    /// than the model's set; each line refused alone otherwise (listed).
    pub(super) fn import_branches(
        &mut self,
        user: &str,
        rights: &UserRights,
        path: &Path,
        file_name: &str,
    ) -> Result<BranchesBack, String> {
        let started = Instant::now();
        let what = format!("branches from {file_name}");
        let refuse = |h: &mut Self, why: String| -> String {
            h.audit_refused(user, &what, &why);
            h.sanitise(rights, &why)
        };
        let file = match Session::open_read_only(path) {
            Ok(f) => f,
            Err(e) => {
                return Err(refuse(
                    self,
                    format!("{file_name}: not a project file ({e})"),
                ));
            }
        };
        let Some(meta) = file.offline_meta().map_err(s)? else {
            return Err(refuse(
                self,
                format!(
                    "{file_name} was not exported from a network (it has no export record): a \
                     project made apart comes in through the import, not as branches"
                ),
            ));
        };
        let Some(row) = self.net.offline_export(&meta.export).map_err(s)? else {
            return Err(refuse(
                self,
                format!(
                    "this network does not know export {} of {file_name}: it was not exported \
                     from this network",
                    short(&meta.export)
                ),
            ));
        };
        if row.base != meta.base || row.model != meta.model {
            return Err(refuse(
                self,
                format!(
                    "{file_name}: its export record differs from the network's (changed by hand)"
                ),
            ));
        }
        if row.user != user {
            return Err(refuse(
                self,
                format!(
                    "export {} was made by another user: its work comes back by them",
                    row.id
                ),
            ));
        }
        let code = row.model.clone();
        if !self.models.contains_key(&code) {
            return Err(refuse(self, format!("the network has no line {code} now")));
        }
        let worked = file.offline_plugins().map_err(s)?;
        if let Some(why) =
            crate::plugin_gate::bundle_refusal(&code, &self.models[&code].plugins, &worked)
        {
            return Err(refuse(self, why));
        }
        let exported = tree_object_hashes(&row.tree).map_err(s)?;
        let wanted: BTreeSet<(Kind, String)> = row.wanted.iter().cloned().collect();
        let stem = word(file_name);
        let mut lines = Vec::new();
        let names: Vec<String> = file
            .lines()
            .map_err(s)?
            .into_iter()
            .map(|l| l.name)
            .collect();
        for line in names {
            let back = self.line_back(
                user, rights, path, &file, &meta.user, &row, &exported, &wanted, &stem, &line,
            );
            lines.push(match back {
                Ok(b) => b,
                Err(why) => {
                    self.audit_refused(user, &format!("{what}, branch {line}"), &why);
                    LineBack {
                        line: line.clone(),
                        refused: Some(self.sanitise(rights, &why)),
                        ..LineBack::default()
                    }
                }
            });
        }
        let made: Vec<&str> = lines.iter().filter_map(|l| l.branch.as_deref()).collect();
        let detail = format!(
            "{file_name}, export {}: {} branch(es) made ({}), {} refused, {} unchanged",
            row.id,
            made.len(),
            made.join(", "),
            lines.iter().filter(|l| l.refused.is_some()).count(),
            lines.iter().filter(|l| l.unchanged).count()
        );
        if let Err(e) = self.net.audit(user, "import branches", &code, &detail) {
            super::log(&format!("the audit: {e}"));
        }
        Ok(BranchesBack {
            model: code,
            export: row.id,
            routes: row.routes.clone(),
            lines,
            seconds: started.elapsed().as_secs_f64(),
        })
    }

    /// A free branch name `FILE-PROJECTLINE` (`-2`, `-3`, … when taken)
    /// on model `code`.
    fn free_branch_name(&self, code: &str, stem: &str, line: &str) -> String {
        let mut base = format!("{stem}-{}", word(line));
        if base.chars().count() > NAME_MAX {
            base = base.chars().take(NAME_MAX).collect();
        }
        let session = &self.models[code].session;
        let records = session.route_branches().unwrap_or_default();
        let taken = |n: &str| session.is_line(n) || records.contains_key(n);
        let mut name = base.clone();
        let mut k = 1;
        while taken(&name) {
            k += 1;
            name = format!("{base}-{k}");
        }
        name
    }

    /// Project line `line` of exported file `file` (at `path`) brought
    /// back as a branch (see [`Self::import_branches`]); an error: nothing
    /// of it kept.
    #[allow(clippy::too_many_arguments)]
    fn line_back(
        &mut self,
        user: &str,
        rights: &UserRights,
        path: &Path,
        file: &Session,
        file_user: &str,
        row: &OfflineExport,
        exported: &BTreeMap<(Kind, String), String>,
        wanted: &BTreeSet<(Kind, String)>,
        stem: &str,
        line: &str,
    ) -> Result<LineBack, String> {
        let code = row.model.clone();
        let mut back = LineBack {
            line: line.to_owned(),
            ..LineBack::default()
        };
        if file.has_uncommitted(line).map_err(s)? {
            return Err(format!(
                "branch \"{line}\" has changes not committed: commit them on the desktop first \
                 (they would not come back)"
            ));
        }
        if file.branch_revision(line).map_err(s)?.as_deref() == Some(row.export.as_str()) {
            back.unchanged = true;
            return Ok(back);
        }
        let bundle = file.offline_bundle_of(line).map_err(s)?;
        let head = bundle.head.clone();
        let mut changes = offline_changes(&bundle, &row.export, &row.tree).map_err(s)?;
        // Brought back already (by this or an earlier import): the record
        // read again, earlier lines of this file noted in it.
        let again = self.net.offline_export(&row.export).map_err(s)?;
        if let Some((_, b)) = again
            .as_ref()
            .and_then(|r| r.brought_back.iter().find(|(h, _)| *h == head))
        {
            return Err(format!(
                "branch \"{line}\" (head {}) was brought back already, as branch {b}",
                short(&head)
            ));
        }
        back.revisions = changes.revisions.len();
        let name = self.free_branch_name(&code, stem, line);
        // The branch over the exported routes, from the export's base.
        let routes: Vec<String> = row.routes.clone();
        self.apply(
            None,
            user,
            &code,
            MAIN,
            Op::CreateRouteBranch {
                name: name.clone(),
                routes,
                from: row.base.clone(),
                description: format!(
                    "Brought back from {stem}, branch {line} (export {} of {user})",
                    row.id
                ),
            },
        )?;
        let result = (|| -> Result<(), String> {
            // Objects added on the desktop under an id the model has
            // (at the export's base or on main now): renamed in a copy of
            // the file, what refers to them following.
            let clashes = self.clashes(&code, &name, &changes, exported);
            if !clashes.is_empty() {
                let (renamed, again) =
                    self.renamed_changes(path, file_user, line, &name, row, &clashes)?;
                back.renamed = renamed;
                changes = again;
            }
            let sorted = sort(changes.clone(), exported, wanted);
            back.libraries_left_out = sorted.libraries;
            back.read_only_ignored = sorted.read_only;
            back.puts = sorted.puts.len();
            back.deletes = sorted.deletes.len();
            // What changed on main since the export, on what it changes:
            // conflicts listed, never settled.
            for (k, id) in sorted
                .puts
                .iter()
                .map(|(k, id, _)| (*k, id.clone()))
                .chain(sorted.deletes.iter().cloned())
            {
                let (at_base, now) = {
                    let m = &self.models[&code];
                    (
                        m.session.line_object_value(&name, k, &id),
                        m.session.line_object_value(MAIN, k, &id),
                    )
                };
                if at_base != now {
                    back.conflicts.push(if self.visible(rights, &code, k, &id) {
                        format!("{} {id}", k.as_str())
                    } else {
                        "an object you may not see".to_owned()
                    });
                }
            }
            if sorted.puts.is_empty() && sorted.deletes.is_empty() {
                return Err(format!(
                    "branch \"{line}\" changes nothing that comes back (only what is left out: \
                     library files or read-only objects)"
                ));
            }
            let mut commands: Vec<Command> = sorted
                .puts
                .into_iter()
                .map(|(kind, id, value)| Command::Put {
                    kind,
                    id,
                    value,
                    ord: None,
                })
                .collect();
            commands.extend(
                sorted
                    .deletes
                    .into_iter()
                    .map(|(kind, id)| Command::Delete {
                        kind,
                        id,
                        confirm: false,
                    }),
            );
            let message = format!(
                "Brought back from {stem}, branch {line} (export {}, {} revision(s), head {}): {}",
                row.id,
                changes.revisions.len(),
                short(&head),
                changes
                    .revisions
                    .iter()
                    .map(|(_, _, m)| m.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            self.apply(
                None,
                user,
                &code,
                &name,
                Op::Do {
                    command: Command::Batch { commands },
                },
            )?;
            self.apply(None, user, &code, &name, Op::Commit { message })
        })();
        if let Err(e) = result {
            // All or nothing: the branch goes again (its record with it).
            let _ = self.apply(
                None,
                user,
                &code,
                MAIN,
                Op::DeleteLine { name: name.clone() },
            );
            return Err(e);
        }
        if let Err(e) = self.net.note_brought_back(row.id, &head, &name) {
            super::log(&format!("offline export {}: {e}", row.id));
        }
        // What this branch changes, against main (its page has the rest).
        if let Ok(work) = self.models[&code].session.route_branch_work(&name) {
            back.routes_changed = work.changed_routes().into_iter().collect();
            back.routes_reached = work.reached.into_iter().collect();
        }
        back.branch = Some(name);
        Ok(back)
    }

    /// The objects `changes` adds under an id model `code` has outside
    /// the export — on branch `name` (the export's base) or on main now.
    fn clashes(
        &self,
        code: &str,
        name: &str,
        changes: &OfflineChanges,
        exported: &BTreeMap<(Kind, String), String>,
    ) -> Vec<(Kind, String)> {
        let session = &self.models[code].session;
        changes
            .puts
            .iter()
            .map(|(k, id, _)| (*k, id.clone()))
            .filter(|key| !exported.contains_key(key) && key.0 != Kind::Library)
            .filter(|(k, id)| {
                session.line_object_value(name, *k, id).is_some()
                    || session.line_object_value(MAIN, *k, id).is_some()
            })
            .collect()
    }

    /// `clashes` renamed `BRANCH-id` (`BRANCH` the branch `name`) in a
    /// scratch copy of the file at `path`, on its project line `line`, by
    /// the file's user `file_user` (the session's own rename: what refers
    /// to them follows), committed there; the line's changes worked out
    /// again from the copy. Refused: a kind the session does not rename.
    fn renamed_changes(
        &mut self,
        path: &Path,
        file_user: &str,
        line: &str,
        name: &str,
        row: &OfflineExport,
        clashes: &[(Kind, String)],
    ) -> Result<(Vec<String>, OfflineChanges), String> {
        let code = &row.model;
        let mut renames: Vec<(Kind, String, String)> = Vec::new();
        for (kind, id) in clashes {
            let renamable = NETWORK_KINDS.contains(&kind.as_str()) || *kind == Kind::System;
            if !renamable {
                return Err(format!(
                    "{} {id} added on the desktop has an id the model has: rename it there and \
                     bring the file again (only routes, alignments and their points, structures, \
                     sections, jumpers, spacers and systems are renamed here)",
                    kind.as_str()
                ));
            }
            let session = &self.models[code].session;
            let to = fresh_id(name, id, |c| -> Result<bool, String> {
                Ok(session.line_object_value(name, *kind, c).is_some()
                    || session.line_object_value(MAIN, *kind, c).is_some()
                    || renames.iter().any(|(k, _, t)| k == kind && t == c))
            })?;
            renames.push((*kind, id.clone(), to));
        }
        crate::keep_private_dir(&self.copies)?;
        let scratch = self
            .copies
            .join(format!("back-scratch-{}.ohl", crate::random_code(16)));
        let done = (|| -> Result<OfflineChanges, String> {
            copy_project(path, &scratch)?;
            // The copy read as a whole line (the part's rule keeps renames
            // to the whole line): none of the export's objects names an
            // id it does not hold, so only the desktop's own objects
            // follow a rename.
            {
                let copy = Session::open(&scratch).map_err(s)?;
                copy.store()
                    .delete_meta(ohl_session::part::PART_KEY)
                    .map_err(s)?;
                copy.checkpoint().map_err(s)?;
            }
            let mut copy = Session::open(&scratch).map_err(s)?;
            copy.select_line(line).map_err(s)?;
            for (kind, from, to) in &renames {
                let command = if *kind == Kind::System {
                    Command::RenameSystem {
                        id: from.clone(),
                        new_id: to.clone(),
                    }
                } else {
                    Command::Rename {
                        kind: *kind,
                        id: from.clone(),
                        new_id: to.clone(),
                    }
                };
                copy.apply(file_user, command)
                    .map_err(|e| format!("renaming {} {from}: {e}", kind.as_str()))?;
            }
            copy.commit(file_user, &format!("Renamed for branch {name}"))
                .map_err(s)?;
            let bundle: Bundle = copy.offline_bundle_of(line).map_err(s)?;
            drop(copy);
            offline_changes(&bundle, &row.export, &row.tree).map_err(s)
        })();
        super::offline::remove_project(&scratch);
        let changes = done?;
        Ok((
            renames
                .into_iter()
                .map(|(k, from, to)| format!("{} {from} → {to}", k.as_str()))
                .collect(),
            changes,
        ))
    }
}
