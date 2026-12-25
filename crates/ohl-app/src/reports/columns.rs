// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The columns left out of a report (roadmap O34, 2026-12-25): chosen in a
//! menu over the results, per report, kept on this computer; left out alike
//! of the table shown, its CSV and the printable page, which says it.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui;
use ohl_document::Document;

use super::{Kind, ReportsWindow};

/// The columns left out, by report ([`Kind::stem`]).
pub type LeftOut = BTreeMap<String, BTreeSet<String>>;

/// Where they are kept in the app's memory.
fn kept_id() -> egui::Id {
    egui::Id::new("reports-columns-left-out")
}

impl ReportsWindow {
    /// The columns left out of the reports of `kind`.
    pub(super) fn left_out(&mut self, ctx: &egui::Context, kind: Kind) -> BTreeSet<String> {
        self.left_out
            .get_or_insert_with(|| {
                ctx.data_mut(|d| d.get_persisted::<LeftOut>(kept_id()))
                    .unwrap_or_default()
            })
            .get(kind.stem())
            .cloned()
            .unwrap_or_default()
    }

    /// Leaves `columns` out of the reports of `kind` from now on.
    pub(super) fn leave_out(&mut self, ctx: &egui::Context, kind: Kind, columns: BTreeSet<String>) {
        let all = self.left_out.get_or_insert_default();
        all.insert(kind.stem().to_owned(), columns);
        let kept = all.clone();
        ctx.data_mut(|d| d.insert_persisted(kept_id(), kept));
    }
}

/// The **Columns** menu of the report `document`: ticked, shown; it stays
/// open. Changes `left`, and says whether it did.
pub(super) fn menu(ui: &mut egui::Ui, document: &Document, left: &mut BTreeSet<String>) -> bool {
    let before = left.clone();
    crate::menu::options_menu(ui, "Columns", |ui| {
        if ui
            .add_enabled(!left.is_empty(), egui::Button::new("Show all"))
            .clicked()
        {
            left.clear();
        }
        ui.label(
            egui::RichText::new("Of every table of the report; the first of each always stays")
                .small()
                .weak(),
        );
        ui.separator();
        for name in document.columns() {
            let mut on = !left.contains(name);
            if ui.checkbox(&mut on, name).changed() {
                if on {
                    left.remove(name);
                } else {
                    left.insert(name.to_owned());
                }
            }
        }
    });
    if !left.is_empty() {
        ui.label(
            egui::RichText::new(format!("{} left out", left.len()))
                .small()
                .weak(),
        )
        .on_hover_text(
            "Columns not ticked in the Columns menu: not in the table, its CSV and the printable \
             page, which says it",
        );
    }
    *left != before
}
