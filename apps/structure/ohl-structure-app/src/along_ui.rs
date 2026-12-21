// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Between two structures** (2026-12-21): what a copy names of the
//! libraries goes with it, and a paste where a cross-section or a steel is
//! missing, or is another one of the same name, writes it into the
//! structure's own `Sections/copied-sections.ohlsec`
//! ([`ohl_structure_link::bring_along`]); said before, written on the paste
//! only, a step of undo of its own under the paste's.

use std::path::PathBuf;

use eframe::egui;
use ohl_structure_edit::clip::Clip;
use ohl_structure_link::bring_along::{Brought, COPIED_FILE, bring_along, with_used};
use toml_edit::DocumentMut;

use crate::app::StructureApp;

impl StructureApp {
    /// `clip` with what it names of this structure's libraries.
    pub(crate) fn give_used(&mut self, clip: &mut Clip) {
        let Some(at) = self.section_library_at() else {
            return;
        };
        let files = self.section_editor.files(&at);
        let docs: Vec<&DocumentMut> = files.iter().filter_map(|f| f.doc()).collect();
        let bolts = self.bolt_library();
        with_used(clip, &docs, &self.loads.sections, &bolts.0);
    }

    /// `clip` made ready for this structure's libraries.
    pub(crate) fn brought(&mut self, clip: &Clip) -> Result<Brought, String> {
        let bolts = self.bolt_library();
        let f = self.file.as_ref().ok_or("No structure open")?;
        bring_along(clip, f.structure(), &self.loads.sections, &bolts.0)
    }

    /// The file what comes along is written into, or why there is none: it is
    /// always the structure's own, in its folder.
    pub(crate) fn copied_file(&self) -> Result<PathBuf, String> {
        let own = self
            .file
            .as_ref()
            .and_then(|f| f.path()?.parent())
            .map(|d| d.join("Sections"))
            .ok_or("Save the structure first: what comes along is written beside it")?;
        match self.section_library_at() {
            Some(at) if at == own => Ok(own.join(COPIED_FILE)),
            at => Err(format!(
                "What comes along is written beside the structure, but its cross-sections are \
                 read from {}: add them there first",
                at.unwrap_or_default().display()
            )),
        }
    }

    /// Writes what structure file `after` needs of `b` into
    /// [`StructureApp::copied_file`], before the paste itself. What to say of
    /// it (empty: nothing was needed).
    pub(crate) fn write_along(&mut self, b: &Brought, after: &str) -> Result<String, String> {
        let now = self
            .copied_file()
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok());
        let Some(text) = b.library_text(now.as_deref(), after)? else {
            return Ok(String::new());
        };
        let path = self.copied_file()?;
        crate::section_editor::write(&path, &text)?;
        self.library_edited("what a paste brings along", &path, now, text);
        Ok(format!(
            " Its cross-sections and steels that were missing are in Sections/{COPIED_FILE} (the \
             next undo after the paste's takes them out)."
        ))
    }

    /// What comes along, before the paste: `words` ([`Brought::words`]).
    /// False: it cannot be written, said.
    pub(crate) fn along_words(&self, ui: &mut egui::Ui, words: &[String]) -> bool {
        if words.is_empty() {
            return true;
        }
        for w in words.iter().take(8) {
            ui.label(w);
        }
        if words.len() > 8 {
            ui.label(format!("and {} more", words.len() - 8));
        }
        match self.copied_file() {
            Ok(_) => {
                ui.label(
                    egui::RichText::new(format!("written into Sections/{COPIED_FILE}")).weak(),
                );
                true
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                false
            }
        }
    }
}
