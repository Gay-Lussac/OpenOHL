// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The notes of a result in their box ([`ohl_ui::notes`]): what is not on
//! the safe side or not checked in red and first, a red one that does not
//! fit counted above the box (2026-12-26); and the colour of a note that
//! stands alone ([`colour`]).
//!
//! **A test holds it**: every frame that a test of this application draws is
//! read ([`ohl_ui::painted`]), and a line with those words in another colour
//! than red fails it. The violet of a usage ([`crate::results_tab`]) is the
//! class of a result, not a note.

use eframe::egui;
use ohl_ui::notes::{Tone, toned};

/// How a note is written: red with the words that warn in every report
/// ([`ohl_structure_link::state::is_warning`]), else plain.
pub(crate) fn tone(note: &str) -> Tone {
    match ohl_structure_link::state::is_warning(note) {
        true => Tone::Red,
        false => Tone::Plain,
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

/// `notes` in the box `id`, `height` px high at first; nothing without any.
pub(crate) fn show<S: AsRef<str>>(
    ui: &mut egui::Ui,
    id: &'static str,
    height: f32,
    notes: impl IntoIterator<Item = S>,
) {
    let list = toned(notes, tone);
    if !list.is_empty() {
        ohl_ui::notes::notes(ui, id, height, &list);
    }
}
