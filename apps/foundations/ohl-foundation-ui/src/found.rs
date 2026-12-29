// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the steel inside a foundation comes to, shown under the form it is
//! defined in ([`SteelInside`]).

use eframe::egui;
use ohl_document::Table;
use ohl_foundation_link::steel::{HOW, SteelInside, clash_words, of_foot};
use ohl_foundation_model::problem::Problem;
use ohl_foundation_model::steel::mm;
use ohl_ui::rows;

use crate::notes::{self, Tone, Words};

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

/// All that is found, below the form: the CSV asked for.
pub(crate) fn show(f: &SteelInside, ui: &mut egui::Ui) -> Option<String> {
    let warn = ui.visuals().warn_fg_color;
    ui.add_space(10.0);
    ui.separator();
    ohl_ui::tool_window::heading(ui, "What the steel inside comes to", HOW);
    let feet = f.quantities.feet;
    if f.clashes.is_empty() {
        ui.weak("No clash found.");
    }
    let clashes =
        (f.clashes.iter()).map(|c| Words::default().of(&f.called.said(&clash_words(c, feet))));
    notes::show(ui, "foundation-clashes", 160.0, clashes, Tone::Warning);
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
    let all = if feet == 1 {
        "Quantities".to_owned()
    } else {
        format!("Quantities, all {feet} feet together")
    };
    let mut out = None;
    egui::CollapsingHeader::new(all)
        .id_salt("foundation-quantities")
        .default_open(true)
        .show(ui, |ui| {
            for (name, t) in f.tables() {
                small_table(ui, name, &t);
            }
            let not = (f.quantities.not_counted.iter())
                .map(|n| f.called.said(&format!("Not counted: {n}")));
            notes::show(ui, "foundation-not-counted", 120.0, not, Tone::Warning);
            if ui
                .button("Quantities (CSV)\u{2026}")
                .on_hover_text("These tables as a file for a spreadsheet")
                .clicked()
            {
                out = Some(f.csv());
            }
        });
    out
}

/// What is not given, as a sentence.
fn open_words(o: &Problem) -> String {
    let text = o.text.replace("not drawn and not counted, ", "Not drawn: ");
    let mut c = text.chars();
    (c.next()).map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn small_table(ui: &mut egui::Ui, name: &str, t: &Table) {
    ui.add_space(4.0);
    let mut rows = rows::Table::new(ui, name, t.columns.len());
    let right = egui::Layout::right_to_left(egui::Align::Center);
    let cell = |ui: &mut egui::Ui, numeric: bool, text: egui::RichText| {
        if numeric {
            ui.with_layout(right, |ui| ui.label(text)).inner
        } else {
            ui.label(text)
        }
    };
    rows.header_cells(ui, |cells| {
        for c in &t.columns {
            cells.cell(|ui| cell(ui, c.numeric, egui::RichText::new(&c.name).strong()));
        }
    });
    rows.rows(ui, t.rows.len(), None, |cells, k| {
        for (text, c) in t.rows[k].0.iter().zip(&t.columns) {
            cells.cell(|ui| cell(ui, c.numeric, text.into()));
        }
    });
}
