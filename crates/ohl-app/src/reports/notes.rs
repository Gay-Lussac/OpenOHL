// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! *4 The project's notes* of the Reports window (roadmap O34, decided
//! 2026-12-25): the text printed on the first page of every report, kept in
//! the project ([`ohl_reports::project_notes`]), edited here as a draft and
//! kept with one command, undone as one.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

use eframe::egui;
use ohl_reports::project_notes::{FILE, KIND, beside, of_files, read, write};

use crate::model::Model;

/// The notes as they are kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kept {
    /// The text (empty: none).
    pub text: String,
    /// Why they do not read.
    pub error: Option<String>,
}

impl Kept {
    fn of(read: Result<String, String>) -> Self {
        match read {
            Ok(text) => Self { text, error: None },
            Err(e) => Self {
                text: String::new(),
                error: Some(e),
            },
        }
    }
}

/// Being edited.
#[derive(Debug, Clone)]
struct Draft {
    text: String,
    /// What was kept when it was begun.
    was: String,
}

/// The section's state.
#[derive(Default)]
pub struct NotesEdit {
    /// Printed on the first page (unticked: not).
    pub left_out: bool,
    /// The texts being edited, by project line.
    drafts: BTreeMap<String, Draft>,
    /// To be kept in the project ([`keep`]), asked by the button.
    pub(crate) asked: Option<String>,
    /// The other lines' notes, while the menu that offers them is open.
    others: Option<Vec<(String, String)>>,
    /// The notes beside a single line file, with when it was written.
    beside: Option<(PathBuf, Option<SystemTime>, Kept)>,
}

impl NotesEdit {
    /// The notes of the project line shown, else those beside the line
    /// file.
    pub fn kept(&mut self, model: &Model) -> Kept {
        if let Some(s) = model.session() {
            return Kept::of(
                s.library_files(KIND)
                    .map_err(|e| e.to_string())
                    .and_then(|f| of_files(&f)),
            );
        }
        let path = beside(&model.sources.file);
        let at = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some((p, t, kept)) = &self.beside
            && *p == path
            && *t == at
        {
            return kept.clone();
        }
        let kept = Kept::of(read(&path));
        self.beside = Some((path, at, kept.clone()));
        kept
    }

    /// The text printed with a report now (empty: none, or left out).
    pub fn printed(&mut self, model: &Model) -> String {
        if self.left_out {
            return String::new();
        }
        self.kept(model).text
    }

    /// The draft of the line shown goes: what was asked is kept.
    pub(crate) fn done(&mut self, model: &Model) {
        if let Some(s) = model.session() {
            self.drafts.remove(s.current_line());
        }
    }

    /// The section's controls.
    pub(super) fn ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let kept = self.kept(model);
        let mut printed = !self.left_out;
        ui.checkbox(&mut printed, "On the first page of the report")
            .on_hover_text(
                "The notes are printed under the report's result, and once at the start of a \
                 document of several reports. Not ticked: the report without them.",
            );
        self.left_out = !printed;
        if let Some(e) = &kept.error {
            crate::menu::error_label(ui, format!("Not printed: {e}"));
        }
        let Some(session) = model.session() else {
            let path = beside(&model.sources.file);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let words = if kept.text.is_empty() {
                format!(
                    "A single line file keeps no notes: a file {name} beside it is read \
                     (user guide), or open a project (.ohl) to write them here."
                )
            } else {
                format!("From {name} beside the line file:\n\n{}", kept.text)
            };
            ui.label(egui::RichText::new(words).small().weak());
            return;
        };
        let line = session.current_line().to_owned();
        let mut draft = self.drafts.remove(&line);
        // (Notes that do not read, a newer program's, are not written over.)
        let may = match &kept.error {
            Some(e) => Err(e.clone()),
            None => model.may_write(),
        };
        let mut text = draft
            .as_ref()
            .map_or_else(|| kept.text.clone(), |d| d.text.clone());
        let r = egui::ScrollArea::vertical()
            .id_salt("project-notes")
            .max_height(150.0)
            .show(ui, |ui| {
                ui.add_enabled(
                    may.is_ok(),
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text(
                            "The client, the basis of the design, what a reader has to know",
                        ),
                )
            })
            .inner;
        if let Err(why) = &may {
            r.on_disabled_hover_text(why);
        } else if r.changed() {
            draft
                .get_or_insert_with(|| Draft {
                    text: String::new(),
                    was: kept.text.clone(),
                })
                .text
                .clone_from(&text);
        }
        let changed = draft.as_ref().is_some_and(|d| d.text != kept.text);
        let other = draft.as_ref().is_some_and(|d| d.was != kept.text) && changed;
        if other {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(
                    "The notes were changed in the project since you began: Keep replaces them \
                     by yours, Discard shows them.",
                )
                .small(),
            );
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    changed && may.is_ok(),
                    egui::Button::new("Keep in the project"),
                )
                .on_hover_text("One change of the project, undone as one (Edit › Undo)")
                .on_disabled_hover_text(may.clone().err().unwrap_or("Nothing changed".into()))
                .clicked()
            {
                self.asked = Some(text.clone());
            }
            if ui
                .add_enabled(changed, egui::Button::new("Discard"))
                .on_hover_text("Back to the notes as the project has them")
                .on_disabled_hover_text("Nothing changed")
                .clicked()
            {
                draft = None;
            }
            // The other lines of the project that have notes: looked for
            // when the menu is opened, not every frame.
            let mut taken = None;
            let menu = ui
                .add_enabled_ui(may.is_ok(), |ui| {
                    ui.menu_button("Take the notes of line…", |ui| {
                        let others = self
                            .others
                            .get_or_insert_with(|| others_with_notes(session, &line));
                        for (name, theirs) in others.iter() {
                            if ui.button(name).on_hover_text(theirs).clicked() {
                                taken = Some(theirs.clone());
                                ui.close();
                            }
                        }
                        if others.is_empty() {
                            ui.weak("No other line of the project has notes");
                        }
                    })
                })
                .inner;
            if menu.inner.is_none() {
                self.others = None;
            }
            if let Some(text) = taken {
                draft = Some(Draft {
                    text,
                    was: kept.text.clone(),
                });
            }
        });
        if let Some(d) = draft {
            self.drafts.insert(line, d);
        }
        if changed {
            ui.label(
                egui::RichText::new("Not kept yet: a report is printed with the notes kept.")
                    .small()
                    .weak(),
            );
        }
    }
}

/// The project's lines besides `line` that have notes: name, text.
fn others_with_notes(session: &ohl_session::Session, line: &str) -> Vec<(String, String)> {
    let lines = session.lines().unwrap_or_default();
    lines
        .into_iter()
        .filter(|l| l.name != line)
        .filter_map(|l| {
            let text = of_files(&session.line_library_files(&l.name, KIND).ok()?).ok()?;
            (!text.is_empty()).then_some((l.name, text))
        })
        .collect()
}

/// Keeps `text` as the notes of the project line shown (empty: removes
/// them): one command, on the server when the project is joined.
pub fn keep(model: &mut Model, text: &str) -> Result<(), String> {
    let (kind, name) = (KIND.to_owned(), FILE.to_owned());
    let op = if text.trim().is_empty() {
        ohl_server::Op::DeleteLibrary { kind, name }
    } else {
        ohl_server::Op::PutLibrary {
            kind,
            name,
            text: write(text),
        }
    };
    model
        .project_op("the project's notes", op)
        .map(|_| ())
        .map_err(|e| e.to_string())
}
