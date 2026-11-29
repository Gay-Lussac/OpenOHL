// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The earlier layout at the joints a run leaves** (O44 L34, decision
//! 16 of 2026-11-29: *"16 can be removed if approved"*; built, in active
//! development, not approved yet).
//!
//! A run writes the joints it lays out and leaves every other joint
//! exactly as it was, with why. On a file laid out before, a joint the
//! run now leaves so keeps what the **earlier** layout made there: its
//! plates and the values it set at the member ends (cut, shift, what the
//! end bolts onto, its bolts) — steel a stricter rule of today would not
//! lay out, listed as left with its reasons, but still drawn, counted and
//! checked.
//!
//! - **Listed, always** ([`LayoutRun::earlier`]): per such joint the
//!   plates and the member ends the earlier layout set, read from the
//!   written file's layout record ([`left`]). Lay out joints shows the
//!   list before Apply.
//! - **Taken out only when asked** ([`LayoutSettings::take_out_left`],
//!   off by default; [`take_out`]): the plates the layout made there and
//!   its values at the member ends go, as a run takes them out before it
//!   writes a joint anew; the joint is then as never laid out (its
//!   members drawn to the work point), still listed for a hand detail
//!   with its reasons. **Values given by hand stay**, and a splice the
//!   layout made that was changed by hand since stays. The members' rolls
//!   stay (a roll is the whole member's, weighed by the run). Said in the
//!   run's notes with the counts and the joints; the clashes at the joints
//!   asked are counted again on the file as it then is.
//!
//! Nothing is taken out silently, and nothing at a joint the run wrote:
//! there the run itself replaced the earlier layout.
//!
//! [`LayoutSettings::take_out_left`]: crate::LayoutSettings::take_out_left

use std::collections::BTreeSet;

use ohl_structures::{LibraryItem, StructureType};

use crate::layout_run::{LayoutRecord, LayoutRun, RunAsk};

/// The note's start where the earlier layout is taken out (the run's
/// notes).
pub const TAKEN_OUT_NOTE: &str = "the earlier layout taken out at";
/// The note's start where it is kept (the run's notes).
pub const KEPT_NOTE: &str = "an earlier layout kept at";

/// What an earlier layout left at a joint a run leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlierLeft {
    /// The joint.
    pub joint: String,
    /// The plates and splices the earlier layout made there (ids).
    pub plates: Vec<String>,
    /// The members whose end there carries values the earlier layout set.
    pub ends: Vec<String>,
}

impl EarlierLeft {
    /// In words: "N7: plates P3, P4; ends of D1, D2".
    pub fn words(&self) -> String {
        let mut parts = Vec::new();
        if !self.plates.is_empty() {
            parts.push(format!(
                "plate{} {}",
                if self.plates.len() == 1 { "" } else { "s" },
                self.plates.join(", ")
            ));
        }
        if !self.ends.is_empty() {
            parts.push(format!(
                "the end{} of {}",
                if self.ends.len() == 1 { "" } else { "s" },
                self.ends.join(", ")
            ));
        }
        format!("{}: {}", self.joint, parts.join("; "))
    }
}

/// The plates and the member ends in `list`.
pub fn counts(list: &[EarlierLeft]) -> (usize, usize) {
    (
        list.iter().map(|e| e.plates.len()).sum(),
        list.iter().map(|e| e.ends.len()).sum(),
    )
}

/// What an earlier layout left at the joints `run` leaves (asked, not
/// written), by the layout record of the file as the run wrote it: the
/// plates it made there and the member ends with a value it set (the
/// record's marks that are no field of the file — a lap, an end bolted
/// flat — do not count). In the run's order; joints with neither left out.
pub fn left(run: &LayoutRun) -> Result<Vec<EarlierLeft>, String> {
    let not_written: Vec<&str> = run
        .joints
        .iter()
        .filter(|o| !o.written)
        .map(|o| o.joint.as_str())
        .collect();
    if not_written.is_empty() {
        return Ok(Vec::new());
    }
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &run.text)
        .map_err(|e| e.message)?;
    let rec = LayoutRecord::of(&t);
    if rec.made.is_empty() && rec.ends.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for j in not_written {
        let plates: Vec<String> = rec
            .made
            .iter()
            .filter(|(_, (pj, _))| pj == j)
            .map(|(id, _)| id.clone())
            .collect();
        let ends: Vec<String> = rec
            .ends
            .iter()
            .filter(|((_, ej), fields)| {
                ej == j
                    && fields.iter().any(|f| {
                        f != crate::layout_run::LAP && !f.starts_with(crate::layout_run::PULLED)
                    })
            })
            .map(|((m, _), _)| m.clone())
            .collect();
        if !plates.is_empty() || !ends.is_empty() {
            out.push(EarlierLeft {
                joint: j.to_owned(),
                plates,
                ends,
            });
        }
    }
    Ok(out)
}

/// The note of `list`: taken out (`out`) or kept.
pub fn note(list: &[EarlierLeft], out: bool) -> Option<String> {
    if list.is_empty() {
        return None;
    }
    let (plates, ends) = counts(list);
    let joints: Vec<&str> = list.iter().take(12).map(|e| e.joint.as_str()).collect();
    let more = if list.len() > 12 { ", …" } else { "" };
    Some(if out {
        format!(
            "{TAKEN_OUT_NOTE} {} joint(s) this run leaves ({}{more}): {plates} plate(s) it made \
             and its values at {ends} member end(s) — asked for (off by default); values given by \
             hand kept; the joints stay listed for a hand detail with why (L34, decision 16)",
            list.len(),
            joints.join(", ")
        )
    } else {
        format!(
            "{KEPT_NOTE} {} joint(s) this run leaves ({}{more}): {plates} plate(s) it made and \
             its values at {ends} member end(s) stay in the file, listed as left with why — a \
             run takes them out only when asked (Lay out joints: Take the earlier layout out at \
             the joints left; ohl-structure-layout run --take-out-left; L34, decision 16)",
            list.len(),
            joints.join(", ")
        )
    })
}

/// `run` with what an earlier layout left at the joints it leaves taken
/// out of its file ([`LayoutRun::earlier`], [module](self)): the note
/// added, the clashes after counted again at the joints asked. Nothing to
/// take out, or taken out already: `run` as it is.
pub fn take_out(mut run: LayoutRun, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    if run.earlier.is_empty() || run.earlier_out {
        return Ok(run);
    }
    let joints: BTreeSet<String> = run.earlier.iter().map(|e| e.joint.clone()).collect();
    run.text = crate::layout_run::take_out_joints(&run.text, &joints)?;
    let asked: BTreeSet<String> = run.joints.iter().map(|o| o.joint.clone()).collect();
    run.clashes.1 = crate::layout_run::clashes_at(&run.text, ask, &asked)?;
    run.earlier_out = true;
    run.notes.retain(|n| !n.starts_with(KEPT_NOTE));
    if let Some(n) = note(&run.earlier, true) {
        run.notes.push(n);
    }
    Ok(run)
}

/// After a run: what an earlier layout left at the joints it leaves
/// listed, said in the notes, and taken out where the settings ask
/// ([`LayoutSettings::take_out_left`]).
///
/// [`LayoutSettings::take_out_left`]: crate::LayoutSettings::take_out_left
pub(crate) fn after_run(mut run: LayoutRun, ask: &RunAsk<'_>) -> Result<LayoutRun, String> {
    run.earlier = left(&run)?;
    run.earlier_out = false;
    if run.earlier.is_empty() {
        return Ok(run);
    }
    if ask.settings.take_out_left {
        return take_out(run, ask);
    }
    if let Some(n) = note(&run.earlier, false) {
        run.notes.push(n);
    }
    Ok(run)
}
