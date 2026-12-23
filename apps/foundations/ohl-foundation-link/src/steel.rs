// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the steel defined inside a foundation comes to under a structure: where
//! it lies, what is in the same place, the concrete over it. By geometry from the
//! measures given; no verdict.

use std::collections::HashSet;

use ohl_foundation_calc::column::feet_higher;
use ohl_foundation_model::clash::{Clash, Clashes, Cover, alike};
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Inside, Profiles, What};
use ohl_foundation_model::problem::Problem;
use ohl_foundation_model::steel::{InsideParts, mm};

/// How much less than the cover given is said, m.
const SHORT: f64 = 0.0005;

/// All of it.
pub struct SteelInside {
    /// Where every bar and piece lies.
    pub inside: Inside,
    /// What is in the same place, alike together.
    pub clashes: Vec<Clashes>,
    /// Where each clash is, by the foot it is under.
    pub places: Vec<(Option<usize>, [f64; 3])>,
    /// The least concrete over each kind.
    pub covers: Vec<Cover>,
    /// The covers given, by kind, m.
    pub given: Vec<(What, f64)>,
    /// What is said at a field or a table.
    pub said: Vec<Problem>,
    /// What clashes.
    parts: HashSet<(Option<usize>, What, usize)>,
}

/// The cover given for `what`, and the way to it.
fn cover_given(p: &InsideParts, what: What) -> Option<(f64, String)> {
    use What::{AboveAcross, AboveAlong, BelowAcross, BelowAlong, Link, Upright};
    let base = p.base;
    let (given, table) = match what {
        Upright | Link if base == "block" => (p.cage?.cover, "bars"),
        Upright | Link => (p.cage?.cover, "chimney_bars"),
        BelowAlong | BelowAcross | AboveAlong | AboveAcross => (p.pad?.cover, "pad_bars"),
        _ => return None,
    };
    Some((given?.si(), format!("{base}.{table}.cover")))
}

/// The table `what` is defined in.
fn table_of(p: &InsideParts, what: What) -> String {
    let base = p.base;
    let table = match what {
        What::Stub => "stub",
        What::Cleat | What::CleatBolt => "stub.cleat.0",
        What::EndPlate => "stub.end_plate",
        What::BasePlate | What::Grout => "base_plate",
        What::AnchorBolt | What::BoltEnd => "base_plate.bolts",
        What::ShearKey => "base_plate.shear_key",
        What::Upright | What::Link if base == "block" => "bars",
        What::Upright | What::Link => "chimney_bars",
        What::BelowAlong => "pad_bars.below_along",
        What::BelowAcross => "pad_bars.below_across",
        What::AboveAlong => "pad_bars.above_along",
        What::AboveAcross => "pad_bars.above_across",
        What::BeamAbove => return "frame.bars.above".into(),
        What::BeamBelow => return "frame.bars.below".into(),
        What::BeamLink => return "frame.bars.links".into(),
        What::Ring => "pile_head_bars",
    };
    format!("{base}.{table}")
}

fn problem(at: String, text: String) -> Problem {
    Problem {
        at,
        with: Vec::new(),
        of: String::new(),
        text,
    }
}

/// Under which foot, in words.
pub fn of_foot(k: Option<usize>, feet: usize) -> String {
    match k {
        Some(k) if feet > 1 => format!(", foot {}", k + 1),
        _ => String::new(),
    }
}

/// `c` in words.
pub fn clash_words(c: &Clashes, feet: usize) -> String {
    let [a, b] = c.what.map(What::words);
    let [(_, m), (_, n)] = c.worst.parts;
    let times = if c.number == 1 {
        "once".to_owned()
    } else {
        format!("{} times", c.number)
    };
    format!(
        "{a} runs into {b}: {times}, at most {} deep (numbers {m} and {n}{})",
        mm(c.worst.by),
        of_foot(c.worst.foot, feet)
    )
}

impl SteelInside {
    /// What `f` comes to under `feet` in `ground`, where a chimney down a slope
    /// is longer (none: nothing of the steel is given).
    pub fn of(
        f: &FoundationType,
        feet: &[[f64; 3]],
        ground: Option<&GroundProfile>,
        profiles: &Profiles,
    ) -> Option<Self> {
        if !f.has_steel() || feet.is_empty() {
            return None;
        }
        let bodies = f.bodies_higher(feet, &feet_higher(f, ground, feet), None);
        let inside = f.inside_of(feet, &bodies, profiles);
        let all: Vec<Clash> = inside.clashes();
        let covers = inside.covers(&bodies);
        let clashes = alike(&all);
        let p = f.inside_parts();
        let mut said = Vec::new();
        for c in &clashes {
            // (At what is defined later in the file: what was typed last.)
            let at = c.what.map(|w| table_of(&p, w));
            let text = clash_words(c, feet.len());
            said.push(problem(at[0].clone(), text.clone()));
            if at[1] != at[0] {
                said.push(problem(at[1].clone(), text));
            }
        }
        for c in &covers {
            let where_ = of_foot(c.of.0, feet.len());
            if let Some((given, at)) = cover_given(&p, c.what) {
                if c.least < given - SHORT {
                    said.push(problem(
                        at,
                        format!(
                            "{} number {}{where_}: only {} of concrete over it",
                            c.what.words(),
                            c.of.1,
                            mm(c.least.max(0.0))
                        ),
                    ));
                }
            } else if c.least < 0.0 {
                said.push(problem(
                    table_of(&p, c.what),
                    format!(
                        "{} number {}{where_} stands out of the concrete by {}",
                        c.what.words(),
                        c.of.1,
                        mm(-c.least)
                    ),
                ));
            }
        }
        for (what, diameter) in thickest(&inside) {
            if let Some((given, at)) = cover_given(&p, what)
                && given < diameter - 1e-9
            {
                said.push(problem(
                    at,
                    format!(
                        "less than the diameter of the {} it covers, {}",
                        what.words(),
                        mm(diameter)
                    ),
                ));
            }
        }
        let parts = (all.iter())
            .flat_map(|c| {
                c.parts
                    .into_iter()
                    // (A slab's bars clash with a foot's.)
                    .flat_map(|(w, n)| [(c.foot, w, n), (None, w, n)])
            })
            .collect();
        let given = (covers.iter())
            .filter_map(|c| Some((c.what, cover_given(&p, c.what)?.0)))
            .collect();
        Some(Self {
            places: all.iter().map(|c| (c.foot, c.at)).collect(),
            given,
            inside,
            clashes,
            covers,
            said,
            parts,
        })
    }

    /// Whether bar or piece `nr` of `what` under `foot` runs into something.
    pub fn clashes(&self, foot: Option<usize>, what: What, nr: usize) -> bool {
        self.parts.contains(&(foot, what, nr))
    }
}

/// The outermost kinds of bar with their diameter, m.
fn thickest(inside: &Inside) -> Vec<(What, f64)> {
    let mut out: Vec<(What, f64)> = Vec::new();
    for b in &inside.bars {
        if !out.iter().any(|o| o.0 == b.what) {
            out.push((b.what, b.diameter));
        }
    }
    out
}

/// What the numbers of all this are.
pub const HOW: &str = "By geometry from the measures given, no verdict. A clash is two pieces of \
     steel in the same place by more than 1 mm; bars tied to each other touch. Bends are taken \
     sharp: a bar bent with a radius is a little shorter. Nothing here says that the steel is \
     enough.";
