// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Kept details** (2026-12-21): Edit › Keep as a detail… writes a joint's
//! detail or several members as a file beside the structure
//! ([`ohl_structure_edit::kept`]); Edit › Use a kept detail… lists those and
//! the invented examples shipped, and puts the one chosen down as a paste of
//! it would. Its section of the manual: [`KEPT_PAGE`].

use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_structure_edit::kept::{KEPT_EXTENSION, KEPT_FOLDER, Kept, SHIPPED_FOLDER, file_name};

use crate::app::StructureApp;

/// Its page and section of the manual.
pub(crate) const KEPT_PAGE: (&str, &str) = ("user-guide/structure-tools", "kept-details");

/// Keep as a detail….
pub(crate) struct KeepWindow {
    clip: ohl_structure_edit::clip::Clip,
    pub name: String,
    pub description: String,
    pub tags: String,
}

/// A kept detail found.
pub(crate) struct Found {
    pub path: PathBuf,
    /// Shipped with the program: an invented example.
    pub example: bool,
    pub kept: Result<Kept, String>,
}

/// Use a kept detail….
pub(crate) struct UseWindow {
    pub found: Vec<Found>,
    pub search: String,
    pub chosen: Option<usize>,
}

/// The kept details beside the structure in `dir`, then the examples.
pub(crate) fn find(dir: Option<&Path>) -> Vec<Found> {
    let mut out = Vec::new();
    let shipped = crate::help::shipped(SHIPPED_FOLDER);
    let places = dir
        .map(|d| (d.join(KEPT_FOLDER), false))
        .into_iter()
        .chain(shipped.map(|d| (d, true)));
    for (folder, example) in places {
        let mut files = ohl_core::files::files_with_extension(&folder, KEPT_EXTENSION);
        files.sort();
        for path in files {
            let kept = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| Kept::read(&t));
            out.push(Found {
                path,
                example,
                kept,
            });
        }
    }
    out
}

impl StructureApp {
    fn structure_dir(&self) -> Option<PathBuf> {
        self.file
            .as_ref()
            .and_then(|f| f.path()?.parent().map(Path::to_owned))
    }

    /// Opens Keep as a detail… for what is selected.
    pub(crate) fn open_keep_window(&mut self) {
        let clip = self.copy_takes().and_then(|w| {
            let mut c = self.clip_of(&w)?;
            self.give_used(&mut c);
            Ok(c)
        });
        match clip {
            Ok(clip) => {
                self.keep_window = Some(KeepWindow {
                    clip,
                    name: String::new(),
                    description: String::new(),
                    tags: String::new(),
                });
            }
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// Opens Use a kept detail….
    pub(crate) fn open_use_window(&mut self) {
        self.use_window = Some(UseWindow {
            found: find(self.structure_dir().as_deref()),
            search: String::new(),
            chosen: None,
        });
    }

    /// The kept detail in file `p` put down as a paste of it would.
    pub(crate) fn use_kept_file(&mut self, p: &Path) {
        match std::fs::read_to_string(p)
            .map_err(|e| format!("{}: {e}", p.display()))
            .and_then(|t| Kept::read(&t))
        {
            Ok(k) => self.paste_text(&k.clip.text()),
            Err(e) => self.message = Some((e, true)),
        }
    }

    /// The window Keep as a detail….
    pub(crate) fn keep_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.keep_window.take() else {
            return;
        };
        let dir = self.structure_dir();
        let path = dir
            .as_ref()
            .map(|d| d.join(KEPT_FOLDER).join(file_name(&w.name)));
        let why = match (&dir, &path) {
            (None, _) => Some("Save the structure first: details are kept beside it"),
            _ if w.name.trim().is_empty() => Some("Give it a name"),
            (_, Some(p)) if p.exists() => {
                Some("A kept detail of this name is there already: give it another")
            }
            _ => None,
        };
        let (mut open, mut keep, mut cancel) = (true, false, false);
        egui::Window::new("Keep as a detail")
            .id(egui::Id::new("keep-detail-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(460.0)
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    &format!(
                        "{} is kept as a file beside the structure, to be used again here or in \
                         another structure.",
                        capital(&w.clip.words())
                    ),
                    "Written into the folder Details beside the structure, one file per detail. \
                     Edit › Use a kept detail… puts it down as a paste of it would, and the \
                     Libraries panel lists it. It takes its cross-sections and steels with it. \
                     Where it is used it is checked like any other detail: nothing kept counts \
                     as passing.",
                    KEPT_PAGE.1,
                    || crate::help::open_section(KEPT_PAGE.0, KEPT_PAGE.1),
                );
                egui::Grid::new("keep-fields")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Name");
                        ui.text_edit_singleline(&mut w.name)
                            .on_hover_text("Also the file's name");
                        ui.end_row();
                        ui.label("Description");
                        ui.text_edit_singleline(&mut w.description)
                            .on_hover_text("What it is, in a few words: shown in the list");
                        ui.end_row();
                        ui.label("Tags");
                        ui.text_edit_singleline(&mut w.tags)
                            .on_hover_text("Words to find it by, with commas between");
                        ui.end_row();
                    });
                if let Some(p) = &path {
                    // Where beside the structure (the whole path on hover).
                    let short = p
                        .file_name()
                        .map(|f| format!("{KEPT_FOLDER}/{}", f.to_string_lossy()))
                        .unwrap_or_default();
                    ui.label(
                        egui::RichText::new(format!("written to {short} beside the structure"))
                            .weak(),
                    )
                    .on_hover_text(p.display().to_string());
                }
                use ohl_ui::tool_window::{Keys, Pressed, buttons};
                match buttons(ui, "Keep it", why.is_none(), why, Keys::Both) {
                    Some(Pressed::Action) => keep = true,
                    Some(Pressed::Cancel) => cancel = true,
                    None => {}
                }
            });
        if keep && let Some(p) = path {
            let k = Kept {
                name: w.name.trim().to_owned(),
                description: w.description.trim().to_owned(),
                tags: w
                    .tags
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned)
                    .collect(),
                kept: ohl_structure_export::report::today(),
                clip: w.clip,
            };
            let written = p
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| ohl_structure_edit::write_whole(&p, k.text().as_bytes()));
            self.message = Some(match written {
                Ok(()) => (format!("kept: {} in {}", k.name, p.display()), false),
                Err(e) => (format!("{}: {e}", p.display()), true),
            });
            // (The Libraries panel lists it at its next look.)
            self.libs.listing = None;
            return;
        }
        if open && !cancel {
            self.keep_window = Some(w);
        }
    }

    /// The window Use a kept detail….
    pub(crate) fn use_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.use_window.take() else {
            return;
        };
        let (mut open, mut chosen_path, mut cancel) = (true, None, false);
        egui::Window::new("Use a kept detail")
            .id(egui::Id::new("use-kept-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(520.0)
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "Pick a detail, then Use it: it is put down as a paste of it would be.",
                    "A joint's detail opens the list of the joints of this structure it fits, \
                     each looked at in its place. A part opens Paste members: click the joint \
                     where it goes. The examples are invented, to show what this is for: they \
                     follow no standard and are no design. Nothing used counts as passing: run \
                     Results after.",
                    KEPT_PAGE.1,
                    || crate::help::open_section(KEPT_PAGE.0, KEPT_PAGE.1),
                );
                ui.horizontal(|ui| {
                    ui.label("Search");
                    ui.text_edit_singleline(&mut w.search)
                        .on_hover_text("Words of its name, description, tags or kind");
                });
                if w.found.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "None kept yet: select a joint or members, then Edit › Keep as a \
                             detail….",
                        )
                        .weak(),
                    );
                }
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (k, f) in w.found.iter().enumerate() {
                            match &f.kept {
                                Ok(kept) if kept.matches(&w.search) => {
                                    let mut words = format!("{} — {}", kept.name, kept.kind());
                                    if f.example {
                                        words.push_str(" — invented example");
                                    }
                                    let r = ui
                                        .selectable_label(w.chosen == Some(k), words)
                                        .on_hover_text(f.path.display().to_string());
                                    if r.clicked() {
                                        w.chosen = Some(k);
                                    }
                                    if r.double_clicked() {
                                        chosen_path = Some(f.path.clone());
                                    }
                                    if !kept.description.is_empty() {
                                        ui.label(egui::RichText::new(&kept.description).weak());
                                    }
                                }
                                Ok(_) => {}
                                Err(e) => {
                                    ui.colored_label(
                                        ui.visuals().error_fg_color,
                                        format!("{}: {e}", f.path.display()),
                                    );
                                }
                            }
                        }
                    });
                use ohl_ui::tool_window::{Keys, Pressed, buttons};
                match buttons(
                    ui,
                    "Use it",
                    w.chosen.is_some(),
                    Some("Pick one in the list first"),
                    Keys::Both,
                ) {
                    Some(Pressed::Action) => {
                        chosen_path = w.chosen.map(|k| w.found[k].path.clone());
                    }
                    Some(Pressed::Cancel) => cancel = true,
                    None => {}
                }
            });
        if let Some(p) = chosen_path {
            self.use_kept_file(&p);
            return;
        }
        if open && !cancel {
            self.use_window = Some(w);
        }
    }
}

/// `s` with a capital first letter.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}
