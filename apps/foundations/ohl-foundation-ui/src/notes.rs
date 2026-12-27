// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The colour of a note: red where it says that something is not on the safe
//! side or not checked ([`ohl_document::is_warning`], the words of every
//! check and its report), as in every window of the three applications
//! (2026-12-27: orange or plain here before). A test reads every frame that
//! OHL-Foundations' tests draw ([`ohl_ui::painted`]).

use eframe::egui;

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

/// `text` as a label, red where it is ([`red_or`]).
pub fn label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.colored_label(red_or(ui, text, ui.visuals().text_color()), text)
}
