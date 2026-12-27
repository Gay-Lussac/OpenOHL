// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structures edited: structure types in the pylon workspace, files in
//! OHL-Structure, handles, the placed structure's editor, built types.

use ohl_foundation_model::choice::Choice;
use ohl_ui::programs::{FOUNDATIONS, Program, STRUCTURE};

use super::*;

impl Ready {
    /// Performs an edit and updates the views; whether it was made.
    /// Opens structure type `id` in the pylon workspace of the Structure
    /// types page.
    pub fn edit_type(&mut self, id: &str) {
        let kind = crate::library::LibraryKind::StructureTypes;
        let Some(path) = self
            .model
            .types
            .as_ref()
            .and_then(|(t, _)| t.path(id))
            .map(std::path::Path::to_path_buf)
        else {
            self.status = Some((format!("structure type {id}: no file read"), true));
            return;
        };
        let sources = self.model.sources.clone();
        let page = self
            .libraries
            .entry(kind)
            .or_insert_with(|| crate::library::LibraryPage::new(kind, &sources));
        if page.file.as_deref() != Some(path.as_path()) {
            if page.dirty() {
                self.status = Some((
                    "the Structure library page has unsaved changes: save or discard them first"
                        .into(),
                    true,
                ));
                self.open_page = Some((Tab::Library(kind), None));
                return;
            }
            page.add_file(&path);
        }
        page.workspace.on = true;
        page.workspace.placed = None;
        self.open_page = Some((Tab::Library(kind), None));
    }

    /// Structure `structure`'s type `id` in the structure page, opened
    /// from that structure (the Edit tool): its OHL-Structure button opens
    /// the structure with the line's loads (decided 2026-10-25).
    pub fn edit_placed_type(&mut self, id: &str, structure: &str) {
        self.edit_type(id);
        if let Some(page) = self
            .libraries
            .get_mut(&crate::library::LibraryKind::StructureTypes)
        {
            page.workspace.placed = Some(structure.to_owned());
        }
    }

    /// **Edit**: structure type `id` in the structure application, on its
    /// file (in a project, the working copy); saved there, it comes back
    /// into the line ([`Ready::structure_apps_frame`]). From placed
    /// structure `placed`: with that place's line values and typed loads.
    pub fn edit_in_structure_app(&mut self, id: &str, placed: Option<&str>) {
        match crate::structure_app::prepare_edit(&self.model, id, placed) {
            Ok((path, placed)) => self.launch_structure_app(&STRUCTURE, &path, id, placed),
            Err(e) => {
                log::info!("structure application: {e}");
                self.structure_apps.reports.push(crate::structure_app::Report {
                    title: "OHL-Structure was not started".into(),
                    text: format!("{e}: the structure type's file was not read (Project › Structures › Structure library)."),
                    error: true,
                });
                self.status = Some((e, true));
            }
        }
    }

    /// The structure application on the structure file `path` (structure
    /// `id`).
    pub fn edit_file_in_structure_app(&mut self, path: &std::path::Path, id: &str) {
        self.launch_structure_app(&STRUCTURE, path, id, None);
    }

    /// Placed structure `id` in OHL-Foundations, with its loads from the
    /// line: what it stands on is made and calculated there; what is saved
    /// and chosen there comes back ([`Ready::structure_apps_frame`]).
    pub fn open_in_foundations(&mut self, id: &str) {
        let of = self
            .model
            .line
            .structure(id)
            .and_then(|s| s.structure_type.clone());
        let ready = match &of {
            Some(t) => crate::structure_app::prepare_edit(&self.model, t, Some(id)),
            None => Err(format!(
                "{id} has no structure file: make it one first ({})",
                crate::properties::OPEN_IN_STRUCTURE_APP
            )),
        };
        match ready {
            Ok((path, placed)) => {
                self.launch_structure_app(
                    &FOUNDATIONS,
                    &path,
                    of.as_deref().unwrap_or_default(),
                    placed,
                );
            }
            Err(e) => {
                self.structure_apps
                    .reports
                    .push(crate::structure_app::Report {
                        title: "OHL-Foundations was not started".into(),
                        text: e.clone(),
                        error: true,
                    });
                self.status = Some((e, true));
            }
        }
    }

    pub(super) fn launch_structure_app(
        &mut self,
        program: &'static Program,
        path: &std::path::Path,
        id: &str,
        placed: Option<crate::structure_app::Placed>,
    ) {
        let insulators = crate::model::insulators_dir(&self.model.sources);
        let sections = self.model.sections_folder();
        let ahead = self.model.line.display.ahead_deg;
        let whose = placed.as_ref().map(|p| p.structure.clone());
        self.status = Some(
            match self.structure_apps.launch(
                program,
                path,
                id,
                Some(&insulators),
                ahead,
                Some(&sections),
                placed,
            ) {
                Ok(()) => (
                    match whose {
                        Some(s) if program == &FOUNDATIONS => format!(
                            "{s} opened in OHL-Foundations with its loads: what is \
                             saved and used there comes back into the line"
                        ),
                        Some(s) => format!(
                            "structure {id} opened in OHL-Structure with the loads \
                             of {s}: saved there, the line follows"
                        ),
                        None => format!(
                            "structure {id} opened in OHL-Structure: saved there, \
                             the line follows"
                        ),
                    },
                    false,
                ),
                Err(e) => (e, true),
            },
        );
    }

    /// Each frame: every few seconds, and before the files open in the
    /// structure application are looked at, what is missing in the working
    /// copies of the libraries is written again (all their readers find it
    /// then). Only what cannot be written is said, once.
    pub fn library_copies_frame(&mut self) {
        let every = if self.structure_apps.active() {
            crate::structure_app::POLL
        } else {
            std::time::Duration::from_secs(5)
        };
        if !self.model.library_copy.due(every) {
            return;
        }
        let failed = self.model.restore_libraries().err();
        if failed != self.copies_failed {
            if let Some(e) = &failed {
                self.status = Some((e.clone(), true));
            }
            self.copies_failed = failed;
        }
    }

    /// Each frame: the structure files open in the structure application
    /// looked at (twice a second); one saved there goes into the project
    /// and the libraries are read again, as a save of the Structure types
    /// page; typed loads saved there go into the project; the placed
    /// structures' line values written again when the line changed.
    pub fn structure_apps_frame(&mut self, ctx: &egui::Context) {
        use crate::structure_app::Change;
        if !self.structure_apps.active() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        for c in self.structure_apps.poll() {
            match c {
                Change::Structure(path, id) => self.structure_file_saved(&path, &id),
                Change::Loads(file, whose) => {
                    let made = file
                        .to_string_lossy()
                        .ends_with(ohl_structure_loads::MADE_CASES_SUFFIX);
                    let what = if made {
                        "load cases by the design code"
                    } else {
                        "typed loads"
                    };
                    self.status = Some(match self.model.store_libraries() {
                        Ok(n) if n > 0 => (format!("{what} of {whose} kept in the project"), false),
                        Ok(_) => (
                            format!("{what} of {whose} saved beside the structure file"),
                            false,
                        ),
                        Err(e) => (format!("keeping the {what} of {whose}: {e}"), true),
                    });
                }
                // Libraries imported in the structure application (its
                // File › Libraries, into the working copy's folders): into
                // the project, and read again, as a save of a library page.
                Change::Libraries(dir, id) => {
                    log::info!(
                        "structure application on {id}: library files changed in {}",
                        dir.display()
                    );
                    self.library_saved(
                        crate::library::LibraryKind::StructureTypes,
                        crate::library::PageAction::Saved(dir),
                    );
                }
                // What the structures stand on: kept, nothing read again.
                Change::Foundations(id) => self.foundations_saved(&id),
                Change::Choice(file, whose) => self.take_choice(&file, &whose),
            }
        }
        if let Some(e) = self
            .structure_apps
            .refresh_values(
                &self.model,
                self.loads.local,
                self.loads.level_for(&self.model.line),
            )
            .pop()
        {
            self.status = Some((e, true));
        }
    }

    /// Foundations or grounds saved beside the structure file of `whose`:
    /// kept in the project.
    pub(crate) fn foundations_saved(&mut self, whose: &str) {
        let stored = self.model.store_libraries();
        // (What was read of them, drawn or counted: looked at again.)
        self.model.revisions.libraries += 1;
        if self.model.foundations_shown() {
            self.refresh_views();
        }
        self.status = Some(match stored {
            Ok(n) if n > 0 => (
                format!("foundations and grounds saved for {whose} kept in the project"),
                false,
            ),
            // (A line file: read from there again.)
            Ok(_) => {
                let said = format!("foundations and grounds of {whose} saved beside its file");
                (said, false)
            }
            Err(e) => (format!("keeping the foundations and grounds: {e}"), true),
        });
    }

    /// What was chosen in OHL-Foundations for placed structure `id` to stand
    /// on (`file`), as one edit of the line; where the line says something
    /// else by now, the line stays and that is said.
    pub fn take_choice(&mut self, file: &std::path::Path, id: &str) {
        let last = self.structure_apps.taken.get(id).cloned();
        let taken = match Choice::load(file) {
            Ok(None) => return,
            Ok(Some(c)) => crate::stands_on::take(&self.model, id, &c, last.as_ref())
                .map(|edit| (c.stands_on, edit)),
            Err(e) => Err(e),
        };
        let refused = match taken {
            Ok((says, None)) => {
                self.structure_apps.taken.insert(id.to_owned(), says);
                return;
            }
            Ok((says, Some(edit))) => {
                let text = format!("{id}: {} (from OHL-Foundations)", says.words());
                let before = self
                    .model
                    .line
                    .structure(id)
                    .and_then(|s| s.foundation.clone());
                let (what, command) = (edit.what, edit.command);
                if self.perform(crate::edit::Action::Command { what, command }) {
                    log::info!("{text}");
                    self.structure_apps.taken.insert(id.to_owned(), says);
                    self.status = Some((text, false));
                    self.follow_in_window(id, before.as_deref(), edit.stands_on);
                    return;
                }
                (self.status.clone()).map_or("the edit was not made".into(), |(e, _)| e)
            }
            Err(e) => e,
        };
        log::info!("chosen in OHL-Foundations for {id}, not taken: {refused}");
        self.structure_apps
            .reports
            .push(crate::structure_app::Report {
                title: format!("What {id} stands on was not changed"),
                text: refused,
                error: false,
            });
    }

    /// Structure `id` stands on `now` and no more on `before`: its window,
    /// open meanwhile, shows it too (applied later, it would put the last one
    /// back).
    pub(crate) fn follow_in_window(
        &mut self,
        id: &str,
        before: Option<&ohl_line::StructureFoundation>,
        now: ohl_line::StructureFoundation,
    ) {
        if let Some(crate::editors::Form::Structure(f)) = &mut self.editor
            && !f.new
            && f.id == id
            && f.foundation == before.cloned().unwrap_or_default()
        {
            f.foundation = now;
        }
    }

    /// Structure file `path` (structure `id`) saved outside: stored into
    /// the project, the libraries read again; the Structure types page
    /// shows the new text when it has no changes of its own.
    pub fn structure_file_saved(&mut self, path: &std::path::Path, id: &str) {
        use crate::library::{LibraryKind, PageAction};
        let kind = LibraryKind::StructureTypes;
        // The type's attachment points' links before and after (decided
        // 2026-11-15: the two applications tell each other when points are
        // linked or moved).
        let before = crate::link_tool::type_links(&self.model, id);
        self.library_saved(kind, PageAction::Saved(path.to_path_buf()));
        let after = crate::link_tool::type_links(&self.model, id);
        let users: Vec<String> = self
            .model
            .line
            .structures
            .iter()
            .filter(|s| s.structure_type.as_deref() == Some(id))
            .map(|s| s.id.clone())
            .collect();
        let changed = crate::link_tool::type_links_changed(&users, &before, &after);
        if !changed.is_empty() {
            let text = format!("{} (from OHL-Structure)", changed.join("; "));
            log::info!("{text}");
            self.status = Some((text, false));
        }
        if let Some(page) = self.libraries.get_mut(&kind)
            && page.file.as_deref() == Some(path)
        {
            if page.dirty() {
                self.status = Some((
                    format!(
                        "structure {id} was saved in OHL-Structure; the Structure \
                         types page has changes of its own (Discard to see the saved file)"
                    ),
                    true,
                ));
            } else {
                page.open(path);
            }
        }
    }

    /// **Edit…** on structure `id` (from Properties, the Structures
    /// table): its type in the structure application with the loads of
    /// this place; one without a type has no file to open there: its
    /// structure screen, asking to make it a structure file first.
    pub fn edit_structure_in_app(&mut self, id: &str) {
        let typed = self
            .model
            .line
            .structure(id)
            .and_then(|s| s.structure_type.clone());
        match typed {
            Some(t) => self.edit_in_structure_app(&t, Some(id)),
            None => self.make_file_and_edit(id),
        }
    }

    /// Structure `id` without a type: its structure screen, with the
    /// type id asked for — saved, used and opened in the structure
    /// application.
    pub fn make_file_and_edit(&mut self, id: &str) {
        log::info!("structure application: {id} has no structure file, make it one first");
        self.edit_structure(id);
        if let Some(p) = self.placed.as_mut().filter(|p| p.id == id) {
            p.ask_file_and_edit();
            self.status = Some((
                format!(
                    "{id} has no structure file: give it a type id and press Save, use and edit"
                ),
                false,
            ));
        }
    }

    /// The structure whose drag handles the 3D view shows: the selected
    /// one (or that of the string, wire point or point selected) while its
    /// structure screen is open (`open`: whether a page is) — a structure
    /// without a type in the Structure editor, a typed one with its type on
    /// the Structure types page; none when the project cannot be edited.
    /// A drag waits while that editor, or an editor window on it, has
    /// changes the drag would not keep.
    pub fn handle_target(&self, open: impl Fn(&Tab) -> bool) -> Option<crate::handles::Target> {
        use crate::library::LibraryKind;
        self.model.can_edit().ok()?;
        let id = match &self.selection {
            Selection::Structure(id) => id,
            Selection::Attachment { structure, .. }
            | Selection::String { structure, .. }
            | Selection::Point { structure, .. } => structure,
            _ => return None,
        };
        let s = self.model.line.structure(id)?;
        let mut blocked = None;
        let grid = match &s.structure_type {
            None => {
                let p = self.placed.as_ref().filter(|p| &p.id == id)?;
                if !open(&Tab::StructureEditor) {
                    return None;
                }
                if p.dirty() {
                    blocked = Some(format!(
                        "the structure editor of {id} has changes not applied: apply or revert \
                         them before dragging its points"
                    ));
                }
                p.workspace.grid
            }
            Some(t) => {
                let kind = LibraryKind::StructureTypes;
                let page = self.libraries.get(&kind)?;
                let path = self.model.types.as_ref()?.0.path(t)?;
                if !(page.workspace.on
                    && page.file.as_deref() == Some(path)
                    && open(&Tab::Library(kind)))
                {
                    return None;
                }
                page.workspace.grid
            }
        };
        let window = match &self.editor {
            Some(crate::editors::Form::String(f)) => f.structure == *id,
            Some(crate::editors::Form::Structure(f)) => !f.new && f.id == *id,
            _ => false,
        };
        if window && blocked.is_none() {
            blocked = Some(format!(
                "a window editing {id} is open: apply or cancel it before dragging its points"
            ));
        }
        Some(crate::handles::Target {
            structure: id.clone(),
            grid,
            blocked,
        })
    }

    /// A drag of a handle in the 3D view ended: the point moved (one
    /// command, as typed in its table), or why not.
    pub fn handle_done(&mut self, done: crate::handles::Done) {
        use crate::handles::Done;
        match done {
            Done::Moved {
                structure,
                handle,
                at,
                onto,
            } => match crate::handles::command_onto(
                &self.model,
                &structure,
                &handle,
                at,
                onto.as_ref(),
            ) {
                Ok((what, command)) => {
                    log::info!("{what}");
                    if self.perform(crate::edit::Action::Command {
                        what: what.clone(),
                        command,
                    }) {
                        self.status = Some((what, false));
                        // The structure editor shows the structure as it is
                        // now (it had no changes of its own: the drag waits
                        // otherwise).
                        let now = self.placed_line().structure(&structure).cloned();
                        if let Some(p) = self.placed.as_mut().filter(|p| p.id == structure)
                            && let Some(now) = now
                        {
                            p.show(&now);
                            p.applied();
                        }
                    }
                }
                Err(e) => self.status = Some((e, true)),
            },
            Done::Refused(why) => self.status = Some((why, true)),
            Done::Cancelled => {
                self.status = Some(("drag cancelled: nothing changed".into(), false));
            }
        }
    }

    /// **Put the project's strings in a library…**: its preview window
    /// (or why not, in the status bar).
    pub fn open_string_library(&mut self) {
        match crate::string_entries::plan(&self.model) {
            Ok(plan) => {
                self.string_library =
                    Some(crate::string_library_window::Window { plan, error: None });
            }
            Err(e) => self.status = Some((e, true)),
        }
    }

    /// The preview window of **Put the project's strings in a library…**:
    /// Apply makes it one command (the strings named exactly as shown:
    /// not taken into the library again by the edit's own labelling);
    /// refused, the window stays with the reason.
    pub(crate) fn string_library_frame(&mut self, ctx: &egui::Context) {
        use crate::string_library_window::{Asked, show};
        let Some(mut w) = self.string_library.take() else {
            return;
        };
        match show(ctx, &mut w) {
            Some(Asked::Cancel) => {
                self.status = Some(("strings left as they were".into(), false));
                return;
            }
            Some(Asked::Apply) => match crate::string_entries::command(&self.model, &w.plan) {
                Ok((what, command)) => {
                    self.cataloguing = true;
                    let done = self.perform(crate::edit::Action::Command {
                        what: what.clone(),
                        command,
                    });
                    self.cataloguing = false;
                    if done {
                        self.status = Some((what, false));
                        ctx.request_repaint();
                        return;
                    }
                    w.error = self.status.as_ref().map(|s| s.0.clone());
                }
                Err(e) => w.error = Some(e),
            },
            None => {}
        }
        self.string_library = Some(w);
    }

    /// The line a structure's Edit window shows: as stored, what its
    /// strings take from their library entries not filled in (Apply would
    /// make it their own); a project that cannot be edited: as resolved.
    pub(crate) fn placed_line(&self) -> &ohl_line::Line {
        self.model.stored_line().unwrap_or(&self.model.line)
    }

    /// Opens structure `id` (one without a type) in the pylon editor.
    pub fn edit_structure(&mut self, id: &str) {
        if self
            .placed
            .as_ref()
            .is_some_and(|p| p.id != id && p.dirty())
        {
            self.status = Some((
                "the structure editor has changes not applied: apply or revert them first".into(),
                true,
            ));
        } else if self.placed.as_ref().is_none_or(|p| p.id != id) {
            match crate::placed_editor::PlacedEditor::open(self.placed_line(), id) {
                Ok(p) => self.placed = Some(p),
                Err(e) => {
                    self.status = Some((e, true));
                    return;
                }
            }
        }
        self.open_page = Some((Tab::StructureEditor, None));
    }

    /// The structure editor page.
    pub(super) fn placed_ui(&mut self, ui: &mut egui::Ui, rs: Option<&egui_wgpu::RenderState>) {
        use crate::placed_editor::PlacedAction;
        let Some(mut p) = self.placed.take() else {
            ui.label(
                "No structure open. Select a structure without a type and press \
                 Strings and points… in Properties.",
            );
            return;
        };
        let empty = ohl_structures::InsulatorLibrary::default();
        let insulators = self.model.types.as_ref().map_or(&empty, |(_, i)| i);
        // The structure as the line has it now (after an Apply, an undo…).
        p.follow(self.placed_line(), self.model.line_version);
        // The line is only read while the page is shown; the line as
        // stored is copied only for the action that changes the model
        // while reading it (2026-11-10: both were copied on every frame).
        let action = p.ui(ui, rs, insulators, self.placed_line());
        let request = p.workspace.request.take();
        match action {
            Some(PlacedAction::Apply) => {
                match p.command(self.placed_line(), insulators) {
                    Ok((what, command)) => {
                        if self.perform(crate::edit::Action::Command { what, command }) {
                            p.applied();
                            p.message = Some(("applied".into(), false));
                            // The views drawn before this page in this
                            // frame show the line as it was: drawn again
                            // now, not at the next movement of the mouse.
                            ui.ctx().request_repaint();
                        }
                    }
                    Err(e) => p.message = Some((e, true)),
                }
            }
            Some(PlacedAction::MakeType { id: type_id, edit }) => {
                let stored = self.placed_line().clone();
                let lost = p.stiffness_lost(insulators);
                match self.make_type(&p, &stored, &type_id) {
                    Ok(()) => {
                        log::info!("structure {} made structure type {type_id}", p.id);
                        let mut said = format!("{} has type {type_id} now", p.id);
                        if let Some(lost) = lost {
                            said = format!("{said}. {lost}");
                        }
                        self.status = Some((said, false));
                        self.placed = None;
                        self.edit_type(&type_id);
                        if edit {
                            self.edit_in_structure_app(&type_id, Some(&p.id));
                        }
                        return;
                    }
                    Err(e) => p.message = Some((e, true)),
                }
            }
            None => {}
        }
        match request {
            // A library entry from a string of the structure: one command
            // (the window shows the line as it is: nothing of its own).
            Some(crate::type_workspace::Request::MakeStringEntry(label)) => {
                let made = if p.dirty() {
                    Err("apply or revert this window's changes first".to_owned())
                } else {
                    crate::string_entries::plan_one(&self.model, &p.id, &label)
                        .and_then(|plan| crate::string_entries::command(&self.model, &plan))
                };
                match made {
                    Ok((what, command)) => {
                        // Exactly this entry: the other strings are not
                        // taken into the library with it.
                        self.cataloguing = true;
                        let done = self.perform(crate::edit::Action::Command {
                            what: what.clone(),
                            command,
                        });
                        self.cataloguing = false;
                        if done {
                            p.message = Some((what, false));
                            ui.ctx().request_repaint();
                        }
                    }
                    Err(e) => p.message = Some((e, true)),
                }
            }
            Some(req) => self.workspace_request(req),
            None => {}
        }
        self.placed = Some(p);
    }

    /// What the pylon editor asks: an insulator saved into the insulator
    /// library (refused when its id is taken), the insulator library
    /// opened.
    pub fn workspace_request(&mut self, req: crate::type_workspace::Request) {
        use crate::library::{LibraryKind, PageAction};
        use crate::type_workspace::Request;
        match req {
            // Taken by the page (the file as saved) or the structure
            // without a type (a file first).
            Request::EditInStructureApp => {}
            // Taken by the Edit window of a placed structure.
            Request::MakeStringEntry(_) => {}
            Request::OpenInsulators => {
                self.open_page = Some((Tab::Library(LibraryKind::Insulators), None));
            }
            Request::SaveInsulator { id, text } => {
                let taken = self
                    .model
                    .types
                    .as_ref()
                    .is_some_and(|(_, i)| i.get(&id).is_some());
                let dir = LibraryKind::Insulators.new_file_dir(&self.model.sources);
                let path = dir.join(format!(
                    "{id}.{}",
                    ohl_structures::insulators::INSULATOR_FILE_EXTENSION
                ));
                let result = if taken || path.exists() {
                    Err(format!(
                        "there is an insulator assembly {id} already (rename it in the library)"
                    ))
                } else {
                    std::fs::create_dir_all(&dir)
                        .and_then(|()| ohl_structure_edit::write_whole(&path, text.as_bytes()))
                        .map_err(|e| format!("{}: {e}", path.display()))
                };
                match result {
                    Ok(()) => {
                        self.library_saved(
                            LibraryKind::Insulators,
                            PageAction::Saved(path.clone()),
                        );
                        self.status = Some((
                            format!("insulator assembly {id} saved to the library"),
                            false,
                        ));
                    }
                    Err(e) => self.status = Some((e, true)),
                }
            }
        }
    }

    /// Whether the structure file on the Structure types page is open in
    /// OHL-Structure now: told to the page, which does not write it then.
    pub(crate) fn tell_open_there(&mut self) {
        let kind = crate::library::LibraryKind::StructureTypes;
        if let Some(page) = self.libraries.get_mut(&kind) {
            page.open_there =
                (page.file.as_deref()).is_some_and(|p| self.structure_apps.is_open(p));
        }
    }

    /// Structure file `path` written by another part of this program: the
    /// Structure types page showing it reads it again, unless it has changes
    /// of its own (its Save then asks).
    pub(crate) fn show_type_as_written(&mut self, path: &std::path::Path) {
        let kind = crate::library::LibraryKind::StructureTypes;
        if let Some(page) = self.libraries.get_mut(&kind)
            && page.file.as_deref() == Some(path)
            && !page.dirty()
        {
            let said = page.message.take();
            page.open(path);
            page.message = said;
        }
    }

    /// The folder of the project's own structure types: its folder, else a
    /// Structures folder next to the line (never the shipped library).
    pub(super) fn project_types_dir(&self) -> std::path::PathBuf {
        let sources = &self.model.sources;
        match &sources.structures {
            Some(_) => crate::library::LibraryKind::StructureTypes.new_file_dir(sources),
            None => crate::model::model_dir(sources).join("Structures"),
        }
    }

    /// Writes structure type `id` built from a pylon template (`replace`:
    /// the file of the type it replaces; refused while that is open in
    /// OHL-Structure, whose save would meet this one); the library is read
    /// again.
    pub fn save_built_type(
        &mut self,
        id: &str,
        text: &str,
        replace: Option<std::path::PathBuf>,
    ) -> Result<std::path::PathBuf, String> {
        let path = match replace {
            Some(p) if self.structure_apps.is_open(&p) => {
                return Err(format!(
                    "type {id} is open in OHL-Structure: close it there first, then build it again"
                ));
            }
            Some(p) => p,
            None => {
                let dir = self.project_types_dir();
                std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                let p = dir.join(format!("{id}.ohls"));
                if p.exists() {
                    return Err(format!("{} exists already", p.display()));
                }
                p
            }
        };
        ohl_structure_edit::write_whole(&path, text.as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.library_saved(
            crate::library::LibraryKind::StructureTypes,
            crate::library::PageAction::Saved(path.clone()),
        );
        self.show_type_as_written(&path);
        Ok(path)
    }

    /// Saves the editor's document as structure type `type_id` of the
    /// project and gives its structure that type (its own points, strings
    /// and sticks go: they come from the type).
    pub(super) fn make_type(
        &mut self,
        p: &crate::placed_editor::PlacedEditor,
        stored: &ohl_line::Line,
        type_id: &str,
    ) -> Result<(), String> {
        let kind = crate::library::LibraryKind::StructureTypes;
        if self
            .model
            .types
            .as_ref()
            .is_some_and(|(t, _)| t.path(type_id).is_some())
        {
            return Err(format!("there is a structure type {type_id} already"));
        }
        let dir = self.project_types_dir();
        let path = dir.join(format!("{type_id}.ohls"));
        if path.exists() {
            return Err(format!("{} exists already", path.display()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        ohl_structure_edit::write_whole(&path, p.type_text(type_id).as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.library_saved(kind, crate::library::PageAction::Saved(path.clone()));
        let mut s = stored
            .structure(&p.id)
            .ok_or_else(|| format!("no structure {}", p.id))?
            .clone();
        s.structure_type = Some(type_id.to_owned());
        s.points.clear();
        s.strings.clear();
        s.wires.clear();
        s.members.clear();
        s.omit.clear();
        let command = ohl_session::Command::Put {
            kind: ohl_session::Kind::Structure,
            id: p.id.clone(),
            value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
            ord: None,
        };
        if self.perform(crate::edit::Action::Command {
            what: format!("{} takes structure type {type_id}", p.id),
            command,
        }) {
            Ok(())
        } else {
            Err(self
                .status
                .clone()
                .map_or_else(|| "not changed".into(), |(m, _)| m))
        }
    }
}
