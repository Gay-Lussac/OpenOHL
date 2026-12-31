// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A field against the limit given, as both field windows show it
//! (2026-12-31): the verdict on top, by how much a row is over, a value and
//! its margin in the tables. What is compared, and how, is
//! [`ohl_electrical::limit`]'s.

use eframe::egui;
use ohl_document::limit::{margin, over, shown};
use ohl_electrical::limit::{Judged, Kind, over_from};
use ohl_electrical::magnetic::FieldCut;

/// The verdict before the results, with `notes` below it; without a limit
/// none.
pub(crate) fn verdict(ui: &mut egui::Ui, judged: Option<&Judged>, notes: &[String]) {
    if let Some(j) = judged {
        let (found, text) = j.found();
        crate::check_ui::verdict(ui, found, &text, false, notes);
    }
}

/// What a saved run's summary says of its limit.
pub(crate) fn summary(judged: Option<&Judged>) -> String {
    judged.map_or(String::new(), |j| format!("; {}", j.counted()))
}

/// By how much output `k` of `kind` is over the limit.
pub(crate) fn over_text(judged: Option<&Judged>, kind: Kind, k: usize) -> Option<String> {
    judged?.over(kind, k)
}

/// A cut's largest value and its note. With a limit the value compared, at
/// the run's height above the ground: beside the wires a field is over any
/// limit.
pub(crate) fn cut(
    judged: Option<&Judged>,
    k: usize,
    c: &FieldCut,
    unit: &str,
    digits: usize,
) -> (String, String) {
    let largest = c.values.values.iter().copied().fold(0.0, f64::max);
    let wires = format!("{largest:.digits$} {unit}");
    let Some(j) = judged else {
        return (wires, "at the wires; isolines at the levels".into());
    };
    let Some(p) = j.places.get(&(Kind::Cut, k)) else {
        let note = "at the wires; not compared with the limit: no ground known under it";
        return (wires, note.into());
    };
    let from = over_from(&c.values, j.limit).map_or(String::new(), |h| {
        format!(", over the limit from {h:.1} m above the ground up")
    });
    (
        format!("{} {unit}", shown(p.value, Some(j.limit), 3)),
        format!(
            "{} m above the ground; {wires} at the wires{from}",
            j.height
        ),
    )
}

/// A volume's note: its surfaces are drawn, no value of it is compared.
pub(crate) fn volume(judged: Option<&Judged>, note: String) -> String {
    match (judged, note.is_empty()) {
        (None, _) => note,
        (_, true) => "not compared with the limit".into(),
        _ => format!("not compared with the limit; {note}"),
    }
}

/// A value and its margin to `limit`, two cells of a table: both red over it,
/// a dash without a limit.
pub(crate) struct Cells {
    value: f64,
    limit: Option<f64>,
    digits: usize,
}

impl Cells {
    pub(crate) fn new(value: f64, limit: Option<f64>, digits: usize) -> Self {
        Self {
            value,
            limit,
            digits,
        }
    }

    fn label(&self, ui: &mut egui::Ui, text: String) {
        let mut text = egui::RichText::new(text);
        if self.limit.is_some_and(|l| over(self.value, l)) {
            text = text.color(ui.visuals().error_fg_color);
        }
        ui.label(text);
    }

    pub(crate) fn value(&self, ui: &mut egui::Ui) {
        self.label(ui, shown(self.value, self.limit, self.digits));
    }

    pub(crate) fn margin(&self, ui: &mut egui::Ui) {
        let text = (self.limit).map(|l| margin(self.value, l, self.digits));
        self.label(ui, text.unwrap_or_else(|| "—".into()));
    }
}
