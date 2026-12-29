// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The run of a placed structure** (moved here 2026-12-23 from the
//! application's Results, unchanged: the application and the run over the
//! structures of a line, [`crate::many_placed`], solve with the same
//! function): its attachment points linked as the line links them
//! ([`with_placed_links`]), its cases solved, and what the design code's
//! plugin says is left out of the cases it made written into the results
//! ([`run`]).

use std::time::Duration;

use ohl_core::budget::Budget;
use ohl_structure_loads::LoadCaseRecipe;
use ohl_structures::StructureType;

use crate::made_cases::MadeCases;
use crate::{JointOptions, RunInput, StructureRun, analyse_structure_with};

/// Iterations a case may take.
pub const ITERATIONS: u64 = 200;

/// Time a case may take.
pub const CASE_TIME: Duration = Duration::from_secs(30);

/// The title of the application's window that makes a structure's load
/// cases.
pub const MADE_WINDOW: &str = "Make the load cases";

/// The cases of `input` solved ([`analyse_structure_with`]); what the plugin
/// of the made cases `made` says is left out of them is written into the
/// results, that they are not the line's of now (`problem`: why), and what the
/// line's own load cases `of_line` say of jumpers whose own pull is missing in
/// the values the made cases take too ([`crate::own_pull_missing`]).
pub fn run(
    input: &RunInput,
    budget: &Budget,
    options: JointOptions,
    made: Option<&MadeCases>,
    problem: Option<&str>,
    of_line: &[LoadCaseRecipe],
) -> Result<StructureRun, String> {
    let mut run = analyse_structure_with(input, budget, options)?;
    if let Some(m) = made {
        m.say_in(&mut run);
        run.notes.extend(problem.map(not_current_words));
        run.notes.extend(crate::own_pull_missing(of_line));
    }
    Ok(run)
}

/// The same in words, for the results too, and for cases nobody can tell
/// it of ([`crate::made_cases::Stand::NotKnown`]).
pub fn not_current_words(problem: &str) -> String {
    format!(
        "NOT ON THE SAFE SIDE: the load cases by the design code are not, or may not be, those of \
         now ({problem}). A wire or a direction added since, or a case the plugin makes now, is \
         not among them, so the results can be too low. Loads \u{203a} {MADE_WINDOW}\u{2026} \
         makes them again"
    )
}

/// Structure `t` (its file's text `text`) as placed structure links its
/// points: the line's links (`links`, sent by OHL-Design in the
/// line-values file) written over the type's, for the placed structure's
/// solve — the line's link wins over the type's, as in the line's
/// structure check. None: no link differs (solved as written). Err: a
/// link that cannot be applied (the point or joint gone from the type,
/// a joint that takes no link): the run is refused rather than leaving
/// the point's loads on the type's joint (decided 2026-11-15: a moved point
/// never leaves loads silently on its old joint).
pub fn with_placed_links(
    t: &StructureType,
    text: &str,
    links: &[ohl_structure_loads::PlacedLink],
) -> Result<Option<(StructureType, String)>, String> {
    let differs = |l: &ohl_structure_loads::PlacedLink| {
        let now = t.points.iter().find(|p| p.label == l.label);
        match (now, &l.joint, l.unlinked) {
            (None, _, _) => true,
            (Some(p), _, true) => !p.unlinked,
            (Some(_), Some(j), false) => t
                .point_link(&l.label)
                .is_none_or(|(tj, o)| tj != j || (0..3).any(|k| (o[k] - l.offset[k]).abs() > 1e-9)),
            (Some(_), None, false) => false,
        }
    };
    let wanted: Vec<&ohl_structure_loads::PlacedLink> =
        links.iter().filter(|l| differs(l)).collect();
    if wanted.is_empty() {
        return Ok(None);
    }
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| e.to_string())?;
    for l in wanted {
        let refused = |why: String| {
            format!(
                "the line links {} differently from this structure ({why}): the run is refused \
                 until the type and the line agree (relink it in OHL-Design, or here)",
                l.describe()
            )
        };
        if !t.points.iter().any(|p| p.label == l.label) {
            return Err(refused(format!("no attachment point {} here", l.label)));
        }
        let r = match (&l.joint, l.unlinked) {
            (Some(j), false) => {
                ohl_structure_edit::links::link_point(&mut doc, t, &l.label, j, l.offset)
            }
            _ => ohl_structure_edit::links::unlink_point(&mut doc, t, &l.label),
        };
        r.map_err(refused)?;
    }
    let text = doc.to_string();
    let placed = <StructureType as ohl_structures::LibraryItem>::parse(
        std::path::Path::new("placed.ohls"),
        &text,
    )
    .map_err(|e| e.to_string())?;
    Ok(Some((placed, text)))
}
