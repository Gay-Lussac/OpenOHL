// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The notes of a result in their box ([`ohl_ui::notes::short_notes`],
//! 2026-12-29): the headings with their numbers, what is over a limit, not
//! checked or not on the safe side in red and first; a click opens the short
//! lines, another the whole text; and the colour of a note that stands alone
//! ([`colour`]).
//!
//! **A test holds it**: every frame that a test of this application draws is
//! read ([`ohl_ui::painted`]), and a line with those words in another colour
//! than red fails it. The violet of a usage ([`crate::results_tab`]) is the
//! class of a result, not a note.

use eframe::egui;
use ohl_ui::notes::{Tone, short_notes, toned};

/// How a line that stands alone is written: red with the words that warn in
/// every report ([`ohl_structure_link::state::is_warning`]), else plain.
pub(crate) fn tone(note: &str) -> Tone {
    match ohl_structure_link::state::is_warning(note) {
        true => Tone::Red,
        false => Tone::Plain,
    }
}

/// How a note of a box is written: red also where it says that a limit is
/// passed (alone, such a line has the colour of its usage or of its link).
pub(crate) fn boxed(note: &str) -> Tone {
    match ohl_document::notes::is_over(note) {
        true => Tone::Red,
        false => tone(note),
    }
}

/// The colour of a line that must be seen: red where it says that something
/// is not on the safe side or not checked ([`tone`]), as in every window of
/// the three applications (2026-12-27: orange or violet in some), else the
/// warning colour.
pub(crate) fn colour(ui: &egui::Ui, note: &str) -> egui::Color32 {
    red_or(ui, note, ui.visuals().warn_fg_color)
}

/// The same of a line that is else in the colour `other`.
pub(crate) fn red_or(ui: &egui::Ui, note: &str, other: egui::Color32) -> egui::Color32 {
    match tone(note) {
        Tone::Red => ui.visuals().error_fg_color,
        _ => other,
    }
}

/// `text` in small, weak where it is not red ([`red_or`]).
pub(crate) fn small(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let colour = red_or(ui, text, ui.visuals().weak_text_color());
    ui.label(egui::RichText::new(text).small().color(colour))
}

/// `text` as a label, red where it is ([`red_or`]).
pub(crate) fn label(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let text: String = text.into();
    let colour = red_or(ui, &text, ui.visuals().text_color());
    ui.label(egui::RichText::new(text).color(colour))
}

/// `notes` under their headings in the box `id`, `height` px high at most at
/// first; nothing without any.
pub(crate) fn show<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &'static str,
    height: f32,
    notes: impl IntoIterator<Item = S>,
) {
    short_notes(ui, id, height, &toned(notes, boxed));
}

/// The same of notes that all must be seen: those that are not red in the
/// warning colour ([`colour`]).
pub(crate) fn show_warnings<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &'static str,
    height: f32,
    notes: impl IntoIterator<Item = S>,
) {
    let tone = |n: &str| match boxed(n) {
        Tone::Red => Tone::Red,
        _ => Tone::Warning,
    };
    short_notes(ui, id, height, &toned(notes, tone));
}
