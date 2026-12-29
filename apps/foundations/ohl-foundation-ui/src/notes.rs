// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The colour of a note: red where it says that something is not on the safe
//! side or not checked ([`ohl_document::is_warning`], the words of every
//! check and its report), as in every window of the three applications
//! (2026-12-27: orange or plain here before). A test reads every frame that
//! OHL-Foundations' tests draw ([`ohl_ui::painted`]).
//!
//! And its words (`Words`): a window shows a note as the report prints it,
//! the field's name without its marks and each foot with where it stands. Such
//! a test reads that too.

use eframe::egui;
use ohl_document::{Typed, without_marks};
use ohl_foundation_calc::feet::Places;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::problem::Problem;
pub use ohl_ui::notes::Tone;

/// How the words of an answer are shown: the one place where the windows take
/// the marks out. (What is kept of it in files has the marks, but for the
/// brief of a line's table.)
#[derive(Debug, Default)]
pub(crate) struct Words {
    /// What somebody typed: its own marks stay.
    pub typed: Typed,
    pub places: Places,
}

impl Words {
    /// Of a text that names no foot, or before there are loads.
    pub fn typed(typed: Typed) -> Self {
        Self {
            typed,
            places: Places::default(),
        }
    }

    /// Of a text about `f` that names no foot.
    pub fn of_foundation(f: &FoundationType) -> Self {
        Self {
            typed: Typed::default(),
            places: Places::of_foundation(f),
        }
    }

    /// `text` as it is shown.
    pub fn of(&self, text: &str) -> String {
        self.places.said(&without_marks(text, &self.typed))
    }

    /// `all` with their texts so, each at its field.
    pub fn at_fields(&self, all: &[Problem]) -> Vec<Problem> {
        (all.iter())
            .map(|p| Problem {
                text: self.of(&p.text),
                ..p.clone()
            })
            .collect()
    }
}

/// The colour of a line that must be seen: red, else the warning colour.
pub fn colour(ui: &egui::Ui, note: &str) -> egui::Color32 {
    red_or(ui, note, ui.visuals().warn_fg_color)
}

/// The same of a line that is else in the colour `other`.
pub fn red_or(ui: &egui::Ui, note: &str, other: egui::Color32) -> egui::Color32 {
    match ohl_document::is_warning(note) {
        true => ui.visuals().error_fg_color,
        false => other,
    }
}

/// How a note is written: red where it warns, else as `other`.
pub fn tone(note: &str, other: Tone) -> Tone {
    match ohl_document::is_warning(note) || ohl_document::notes::is_over(note) {
        true => Tone::Red,
        false => other,
    }
}

/// `notes` under their headings ([`ohl_ui::notes::short_notes`]) in the box
/// `id`, `height` px high at most at first; those that do not warn as
/// `other`.
pub fn show<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &'static str,
    height: f32,
    notes: impl IntoIterator<Item = S>,
    other: Tone,
) {
    let list = ohl_ui::notes::toned(notes, |n| tone(n, other));
    ohl_ui::notes::short_notes(ui, id, height, &list);
}

/// `text` as a label, red where it is ([`red_or`]).
pub fn label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.colored_label(red_or(ui, text, ui.visuals().text_color()), text)
}
