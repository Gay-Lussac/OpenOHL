// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The note of the wires a field could not take, first in the results of the
//! field windows (the note itself: [`ohl_electrical::unsolved`]).

use eframe::egui;
pub(crate) use ohl_electrical::unsolved::{Taken, is, note, places};

/// The notes of `notes` that are, drawn before anything else of a result.
pub(crate) fn first(ui: &mut egui::Ui, notes: &[String]) {
    for n in notes.iter().filter(|n| is(n)) {
        // (Wrapped to the window: the results scroll both ways.)
        ui.add(
            egui::Label::new(egui::RichText::new(n).color(ui.visuals().error_fg_color))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );
    }
}

/// What a saved run's summary adds.
pub(crate) fn summary(notes: &[String]) -> &'static str {
    if notes.iter().any(|n| is(n)) {
        "; NOT ON THE SAFE SIDE: wires not solved are missing from it (its notes)"
    } else {
        ""
    }
}
