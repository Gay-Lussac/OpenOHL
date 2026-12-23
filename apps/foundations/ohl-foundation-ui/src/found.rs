// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the steel inside a foundation comes to, shown under the form it is
//! defined in ([`SteelInside`]).

use eframe::egui;
use ohl_foundation_link::steel::{HOW, SteelInside, clash_words, of_foot};
use ohl_foundation_model::problem::Problem;
use ohl_foundation_model::steel::mm;

/// How many lines of what is not given are shown before the rest.
const SOME: usize = 6;

/// In one line over the form: what is found.
pub(crate) fn short(f: &SteelInside, ui: &mut egui::Ui) {
    let clashes: usize = f.clashes.iter().map(|c| c.number).sum();
    let others = f
        .said
        .iter()
        .filter(|p| !p.text.contains("runs into"))
        .count();
    let mut words = Vec::new();
    if clashes > 0 {
        words.push(format!("{clashes} clashes"));
    }
    if others > 0 {
        words.push(format!("{others} too near a face or out of the concrete"));
    }
    if words.is_empty() {
        if f.inside.is_empty() {
            ui.weak("Steel inside: not enough given to draw it, see below");
        } else {
            ui.weak("Steel inside: no clash found");
        }
    } else {
        let text = format!("Steel inside: {}, see below", words.join(", "));
        ui.colored_label(ui.visuals().warn_fg_color, text);
    }
}

/// All that is found, below the form.
pub(crate) fn show(f: &SteelInside, ui: &mut egui::Ui, feet: usize) {
    let warn = ui.visuals().warn_fg_color;
    ui.add_space(10.0);
    ui.separator();
    ohl_ui::tool_window::heading(ui, "What the steel inside comes to", HOW);

    if f.clashes.is_empty() {
        ui.weak("No clash found.");
    }
    for c in &f.clashes {
        ui.colored_label(warn, clash_words(c, feet));
    }
    for (k, o) in f.inside.open.iter().enumerate() {
        if k == SOME {
            egui::CollapsingHeader::new(format!("{} more not given", f.inside.open.len() - k))
                .id_salt("foundation-steel-open")
                .show(ui, |ui| {
                    for o in &f.inside.open[k..] {
                        ui.weak(open_words(o));
                    }
                });
            break;
        }
        ui.weak(open_words(o));
    }
    if !f.covers.is_empty() {
        egui::CollapsingHeader::new("Concrete over the steel")
            .default_open(true)
            .show(ui, |ui| {
                egui::Grid::new("foundation-covers")
                    .num_columns(3)
                    .spacing([12.0, 3.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for c in &f.covers {
                            ui.label(c.what.words());
                            if c.least < 0.0 {
                                ui.colored_label(warn, format!("{} out of it", mm(-c.least)));
                            } else {
                                ui.label(mm(c.least));
                            }
                            ui.weak(format!(
                                "least at number {}{}",
                                c.of.1,
                                of_foot(c.of.0, feet)
                            ));
                            ui.end_row();
                        }
                    });
            });
    }
}

/// What is not given, as a sentence.
fn open_words(o: &Problem) -> String {
    let text = o.text.replace("not drawn and not counted, ", "Not drawn: ");
    let mut c = text.chars();
    (c.next()).map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
