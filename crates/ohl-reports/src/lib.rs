// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Reports of a line as documents (roadmap O34, part 1): post-processing
//! of the line's own solves, no calculation of their own.
//!
//! - [`summary`]: the **line summary** — statistics, structures, the
//!   attachment points, mid-span and low points of every span in a chosen
//!   weather case with the ground under them, the sections with their
//!   sagging data (the Sagging panel's), the wire lengths (the bill of
//!   materials' cut lengths) and the circuits.
//! - [`criteria`]: the **criteria report** — the weather cases, the
//!   final conditions, the rule files (clearance, tension and other
//!   rules, each file as written), the load cases and the settings.
//! - [`heights`]: the **structure heights**, flagged above an optional
//!   limit (aviation marking: the limit is given, never assumed).
//! - [`clearances`]: the **clearance report** (part 2, roadmap O24 item
//!   3) — the findings of a vertical or radial clearance check with a
//!   cross-section drawn at each.
//! - [`wire_clearances`]: the **wire clearance report** (part 3) — the
//!   findings of the wire clearance check (between wires, to other
//!   lines, the ground and points) with a cross-section at each.
//! - [`internal`]: the **internal clearance report** (part 3) — the
//!   parts at each structure against its body, with a view to scale at
//!   the worst rows.
//! - [`span_report`]: the **wind and weight spans** — per structure and
//!   wire point, by weather case and condition of the wires, the back, the
//!   ahead and the whole.
//! - [`departure`]: the **departure angles and the blowout** — each wire's
//!   direction back and ahead of its wire points in the wind from both
//!   sides, and how far each span reaches beside the alignment.
//! - [`usage`]: the **usage** — the governing rows of the wire tension, the
//!   string and the structure checks in one document.
//! - [`structure_loads`]: the **structure loads** — per structure and load
//!   case the loads at its points, with a drawing of the forces.
//! - [`alignment_points`]: the **alignment points** — stations,
//!   coordinates, angles and lengths.
//! - [`material`]: the **material per structure** — the bill of parts as a
//!   page, structure by structure and added up.
//! - [`wire_data`]: the **wire data** — every field of the wire types the
//!   line uses with their source, and their curves ([`wire_curves`]).
//! - [`project_notes`]: the **project's notes** on the first page.
//! - [`gis`]: the reports' points and lines as **KML** (WGS84) and as
//!   **shapefiles** (the line's coordinate system).
//!
//! Each is one printable document ([`ohl_document::Document`]) that says
//! which state and which weather case every value is in, and what is NOT
//! ON THE SAFE SIDE.

pub mod alignment_points;
pub mod clearances;
pub mod criteria;
pub mod departure;
pub mod figure;
pub mod gis;
pub mod heights;
pub mod internal;
pub mod material;
pub mod project_notes;
pub mod sheet_tables;
mod sides;
pub mod span_report;
pub mod structure_loads;
pub mod summary;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
pub mod usage;
pub mod wire_clearances;
pub mod wire_curves;
pub mod wire_data;

pub use ohl_construction::chart::Run;
pub use ohl_document::{Document, Judgement, Table, WARNING};

/// The ground the reports read heights from: a terrain surface and where
/// it comes from, in words.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    /// The surface.
    pub terrain: &'a ohl_terrain::Terrain,
    /// Where it comes from (`survey file …`, `surface …`).
    pub words: &'a str,
}

impl Ground<'_> {
    /// The ground's height at (x, y), if there is ground there.
    pub fn at(&self, p: ohl_line::Point) -> Option<f64> {
        self.terrain.height(p[0], p[1])
    }
}

/// A report as made: what OHL-Design's window and `ohl report` show and
/// write of it.
#[derive(Debug, Clone)]
pub struct Report {
    /// The printable page.
    pub document: Document,
    /// Its main table.
    pub table: ohl_document::Table,
    /// Its other tables, each with its name (`every case`: a file's name
    /// too).
    pub others: Vec<(&'static str, ohl_document::Table)>,
    /// Its points and lines (none: it has no geometry).
    pub layers: Option<Vec<gis::ReportLayer>>,
    /// What it holds, in one line (how it is judged: the document's,
    /// [`Document::judgement`]).
    pub verdict: String,
    /// What is not on the safe side or not checked.
    pub not_safe: Vec<String>,
    /// How its values are defined.
    pub notes: Vec<String>,
}

/// `v` with `d` decimals.
pub(crate) fn fmt(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}

/// `v` with `d` decimals, or empty.
pub(crate) fn opt(v: Option<f64>, d: usize) -> String {
    v.map_or(String::new(), |v| fmt(v, d))
}

/// The line's name, else `fallback`.
pub fn title_of(line: &ohl_line::Line, fallback: &str) -> String {
    if line.name.trim().is_empty() {
        fallback.to_owned()
    } else {
        line.name.clone()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};

    /// The repository's root.
    pub fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The example line with its weather cases and the shipped wire
    /// library.
    pub fn example() -> (
        ohl_line::Line,
        ohl_cables::Library,
        Vec<ohl_weather::WeatherCase>,
    ) {
        let ex = root().join("examples/synthetic-line");
        let mut line = ohl_line::Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let cases = ohl_weather::WeatherCases::load(&ex.join("weather-cases.ohlwc")).unwrap();
        line.set_weather_cases(&cases.cases);
        let library = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
        (line, library, cases.cases)
    }

    /// The example's survey as a terrain surface.
    pub fn survey() -> ohl_terrain::Terrain {
        ohl_terrain::Terrain::load(&root().join("examples/synthetic-line/synthetic-survey.csv"))
            .unwrap()
    }
}
