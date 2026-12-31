// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Reports window's reports of what the line is made of (roadmap O34):
//! the material per structure and the wire data. Nothing is solved.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use eframe::egui;

use super::{Checks, Kind, Made, ReportsWindow};
use crate::library::LibraryKind;
use crate::model::Model;
use crate::run_on::{Reads, RunOn};

impl Kind {
    /// A list of what the sections taken are made of.
    pub(super) fn lists(self) -> bool {
        matches!(self, Kind::Material | Kind::WireData)
    }
}

/// The structures holding the sections `ids` of `line`.
pub(super) fn structures_of(line: &ohl_line::Line, ids: &BTreeSet<String>) -> BTreeSet<String> {
    line.sections
        .iter()
        .filter(|s| ids.contains(&s.id))
        .flat_map(|s| s.points.iter().map(|p| p.structure.clone()))
        .collect()
}

/// The files of a library, each with when it was written. Asked every
/// frame: they are not read for it.
pub(super) fn library_written(
    model: &Model,
    kind: LibraryKind,
) -> Vec<(std::path::PathBuf, Option<std::time::SystemTime>)> {
    kind.files(&model.sources)
        .into_iter()
        .map(|p| {
            let at = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
            (p, at)
        })
        .collect()
}

impl ReportsWindow {
    /// *3 Options* of the material and the structure loads.
    pub(super) fn page_each_ui(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.page_each, "Each structure on its own page")
            .on_hover_text(
                "On the printable page every structure starts a new printed page: a sheet of its \
                 own to hand on. Off: one after the other.",
            );
    }

    /// The material per structure, in the background.
    ///
    /// Expected cost: linear in the structures and their parts (no solve).
    pub(super) fn start_material(
        &mut self,
        model: &Model,
        ctx: &egui::Context,
        checks: &Checks<'_>,
    ) {
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let scope = self.scope.clone();
        let library = crate::parts_bill::library(model);
        let line = model.line.clone();
        let page_each = self.page_each;
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = 1;
        self.job.run_units = 1;
        let asked = self.asked(model, Kind::Material, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let (library, from) = library.map_err(|e| format!("parts library: {e}"))?;
            if library.files.is_empty() {
                return Err(crate::parts_bill::NO_LIBRARY.to_owned());
            }
            let on = RunOn::of(&copy, &scope, Reads::Own);
            drop(copy);
            let structures = on.checked().map(|ids| structures_of(&line, ids));
            let bill = ohl_bom::parts::parts_bill(&line, &library);
            let missing = library.missing_references();
            let inp = ohl_reports::material::Inputs {
                line: &line,
                bill: &bill,
                structures: structures.as_ref(),
                library: &from,
                missing: &missing,
                page_each,
            };
            let m = ohl_reports::material::material(&inp);
            let title = ohl_reports::title_of(&line, "Line");
            let report = ohl_reports::material::report(&inp, &m, &title, &ohl_drawing::today());
            Ok(Made::of(Kind::Material, &line.crs, report).covering(on.notes()))
        });
    }

    /// The wire data, in the background.
    ///
    /// Expected cost: milliseconds per wire type (its curves sampled).
    pub(super) fn start_wire_data(
        &mut self,
        model: &Model,
        ctx: &egui::Context,
        checks: &Checks<'_>,
    ) {
        // (What it runs on worked out with the job, off the window's thread.)
        let copy = model.shared_copy();
        let scope = self.scope.clone();
        let line = model.line.clone();
        let library = model.library.clone();
        let at = LibraryKind::Cables.location(&model.sources);
        self.done = Arc::new(AtomicUsize::new(0));
        self.total = 1;
        self.job.run_units = 1;
        let asked = self.asked(model, Kind::WireData, checks);
        self.job.start_at(ctx, model.revision(), asked, move || {
            let files = ohl_reports::wire_data::files(&at);
            let on = RunOn::of(&copy, &scope, Reads::Own);
            drop(copy);
            let inp = ohl_reports::wire_data::Inputs {
                line: &line,
                library: &library,
                files: &files,
                sections: on.checked(),
            };
            let w = ohl_reports::wire_data::wire_data(&inp);
            let title = ohl_reports::title_of(&line, "Line");
            let report = ohl_reports::wire_data::report(&inp, &w, &title, &ohl_drawing::today());
            Ok(Made::of(Kind::WireData, &line.crs, report).covering(on.notes()))
        });
    }
}
