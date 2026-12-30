// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where OHL-Foundations meets OpenOHL: the one crate of `apps/foundations`
//! that reads the structure application ([`support_loads`]) and asks norm
//! plugins ([`check`]). In active development.
//!
//! A structure file with its load cases becomes the loads on its
//! foundations ([`SupportLoads`]): whole load cases, every foot of one
//! solve together, each solve of a case solved in several ways a case of
//! its own — never the envelope the structure's results show
//! (`ohl_structure_link::joint_envelope`: it can hide an uplift).
//!
//! **The sign is turned round here, once** ([`FootLoad::from_reaction`]):
//! the structure's results give what a support does to the structure, the
//! file what the structure does to its foundation.

pub mod check;
pub mod check_report;
pub mod library;
mod made;
mod on_line;
pub mod open;
mod parts;
pub mod profiles;
mod sent;
pub mod stands;
pub mod steel;
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

use std::path::Path;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_foundation_model::loads::{
    CaseLoads, FailedCase, Foot, FootLoad, LOADS_FILE_FORMAT, LOADS_FILE_VERSION, SupportLoads,
};
use ohl_structure_link::state::METHOD_NOTE;
use ohl_structure_link::{
    CaseResult, CaseToRun, GroundForces, RunInput, SectionAreas, StructureCase, StructureRun,
    analyse_structure_with, cases_to_run,
};
use ohl_structure_loads::{LineValues, StructureLoadCases};
use ohl_structures::{LibraryItem as _, StructureType};

pub use made::Made;
pub use ohl_sections::SectionLibrary;
pub use ohl_structure_link::JointOptions;
pub use ohl_structure_link::made_cases::MadeCases;
pub use ohl_structure_loads::{LoadCaseRecipe, LoadTable, PlacedValues};
pub use on_line::{BY_TERRAIN, on_line, on_terrain, relief_of};

pub use stands::{FootMovements, Giving, OnGiving, Stands};

/// The name of a pole's one foot.
pub const POLE_FOOT: &str = "pole";

/// The share of a case's loads its reactions may miss before it is said.
const IMBALANCE_SAID: f64 = 1e-3;

/// What the loads on the foundations are asked of.
pub struct Ask<'a> {
    /// The structure file's text (`.ohls`).
    pub text: &'a str,
    /// Its folder (a pole or model file it names, its bolts).
    pub dir: Option<&'a Path>,
    /// The cross-section library.
    pub sections: &'a SectionLibrary,
    /// A load table in place of the file's own load cases.
    pub table: Option<&'a LoadTable>,
    /// What stands behind that table, where a program has the structure open
    /// and its load cases are not only the file's own (none: they are).
    pub behind: Option<Behind<'a>>,
    /// The load cases a design code's plugin made for the placed structure,
    /// in place of the file's own ([`Made`]); not with a table.
    pub made: Option<Made<'a>>,
    /// The extension it stands on (none: as written, or the line's).
    pub extension: Option<&'a str>,
    /// This load case only (none: every one).
    pub case: Option<&'a str>,
    /// The joint options (level 4): with either, every case is solved with
    /// and without them, and both are given.
    pub options: JointOptions,
    /// What it stands on, beside feet that do not move.
    pub stands: Stands<'a>,
    /// The program asking, for the file.
    pub software: &'a str,
}

/// What stands behind a load table: what the program that made it solves the
/// structure with.
#[derive(Clone, Copy)]
pub struct Behind<'a> {
    /// The recipes of its cases (the factor on the own weight, the loads on
    /// the members), the line's cases among them.
    pub recipes: &'a [LoadCaseRecipe],
    /// The line's values at the placed structure: its feet as measured, its
    /// legs, its own links (none: the structure on its own).
    pub line: Option<&'a PlacedValues>,
}

/// The structure behind loads, to be solved again under the factors a norm
/// puts on them ([`check::check`]). Only made load cases ([`Ask::made`]) are.
pub struct Structure<'a> {
    /// What its loads were asked with.
    pub ask: Ask<'a>,
    /// Bounds each case, as for [`support_loads`].
    pub budget: Budget,
}

/// The exit clauses of a case's solve: those the structure application
/// takes (`ohl_structures_fe::default_budget`).
pub fn default_budget() -> Budget {
    Budget::new()
        .max_iterations(200)
        .time_limit(Duration::from_secs(30))
}

/// The loads of a structure on its foundations, every load case: a pole's
/// at its ground line, else the reactions of the supports of its model,
/// turned round. What of them is from the structure's own weight comes from
/// the same structure solved under that weight alone, with the case's factor
/// on it ([`CaseLoads::of_weight`]).
///
/// Expected cost: the structure's own run (a few milliseconds per case for
/// a few hundred members), one case more per factor on the weight; `budget`
/// bounds each case.
///
/// Err: the file does not read or has no load case, it has neither members
/// nor a pole, or it has both (which loads reach which foot is not known).
///
/// Made load cases ([`Ask::made`]) are solved once more per
/// [`Made::loads_at`]; on a foundation that gives ([`Stands::giving`]) all of
/// them once more per state of its feet.
pub fn support_loads(ask: &Ask, budget: &Budget) -> Result<SupportLoads, String> {
    Ok(loads_and_giving(ask, budget)?.0)
}

/// [`support_loads`], and what came of the structure on giving feet (none:
/// not asked for).
pub fn loads_and_giving(
    ask: &Ask,
    budget: &Budget,
) -> Result<(SupportLoads, Option<OnGiving>), String> {
    let (mut out, giving) = solved_on(ask, budget, 1.0, None)?;
    for &times in ask.made.iter().flat_map(|m| m.loads_at) {
        let more = solved(ask, budget, times, None)
            .map_err(|e| format!("under {times} times the loads: {e}"))?;
        let note = made::beside(&mut out, more, times);
        out.notes.push(note);
    }
    out.check()?;
    Ok((out, giving))
}

/// [`support_loads`], the loads of made cases `times` as large. `only`:
/// these cases (none: every one asked for).
fn solved(
    ask: &Ask,
    budget: &Budget,
    times: f64,
    only: Option<&[String]>,
) -> Result<SupportLoads, String> {
    Ok(solved_on(ask, budget, times, only)?.0)
}

fn solved_on(
    ask: &Ask,
    budget: &Budget,
    times: f64,
    only: Option<&[String]>,
) -> Result<(SupportLoads, Option<OnGiving>), String> {
    let t = StructureType::parse(Path::new("structure.ohls"), ask.text).map_err(|e| e.message)?;
    let own;
    let (recipes, table) = match (&ask.made, ask.table) {
        (Some(_), Some(_)) => {
            return Err(
                "a load table and made load cases: which of the two loads the foundations".into(),
            );
        }
        (Some(made), None) => {
            let (recipes, of_made) = made.table(&t, ask, times)?;
            own = of_made;
            (recipes, &own)
        }
        (None, Some(table)) => {
            let recipes = match &ask.behind {
                Some(b) => b.recipes.to_vec(),
                None => StructureLoadCases::from_structure(&t)?,
            };
            (recipes, table)
        }
        (None, None) => {
            let recipes = StructureLoadCases::from_structure(&t)?;
            own = own_table(&t, ask, &recipes);
            (recipes, &own)
        }
    };
    let placed = match (&ask.made, &ask.behind) {
        (Some(m), _) => Some(m.line),
        (None, b) => b.and_then(|b| b.line),
    };
    // The place's own links of its points, over the type's.
    let links = placed.map_or(&[][..], |v| &v.links);
    let linked = ohl_structure_link::placed_run::with_placed_links(&t, ask.text, links)?;
    let (t, text) = match &linked {
        Some((t, text)) => (t, text.as_str()),
        None => (&t, ask.text),
    };
    let mut cases = cases_to_run(table, &recipes, ask.case);
    cases.retain(|c| only.is_none_or(|o| o.contains(&c.name)));
    if cases.is_empty() {
        return Err(match ask.case {
            Some(c) => format!("structure {}: no load case \"{c}\"", t.id),
            None => format!(
                "structure {}: no load case: make them in OHL-Structure, or give a load table",
                t.id
            ),
        });
    }
    let asked = cases.len();
    // Under its own weight alone, once per factor on it: such a case has no
    // row in the table and no recipe.
    let weights = under_weight(&cases, table);
    cases.extend(weights.iter().cloned());
    if ask.stands.moved.is_some() && placed.is_some() {
        return Err(
            "the structure stands in a line: how its feet moved is written there (OHL-Design), \
             not in a file of its own"
                .into(),
        );
    }
    let of_file = ask.stands.moved.and_then(FootMovements::of_the_steel);
    let measured = (placed.and_then(|v| v.feet.as_ref())).or(of_file.as_ref());
    let input = RunInput {
        structure: t,
        text,
        dir: ask.dir,
        sections: ask.sections,
        table,
        recipes: &recipes,
        cases: &cases,
        extension: match &ask.made {
            Some(m) => m.extension(ask.extension),
            None => ask.extension,
        },
        bolts: None,
        feet: measured,
        legs: placed.map(|v| &v.legs),
    };
    let started = Instant::now();
    let run = analyse_structure_with(&input, budget, ask.options)?;
    let took = started.elapsed();
    let has_model = ohl_structure_link::has_model(t);
    if has_model && run.pole.is_some() {
        return Err(format!(
            "structure {}: it has members and a pole: its loads would reach both the members' \
             supports and the pole's foot, and how they share them is not known; give the pole \
             as a member of the model, or as a structure of its own",
            t.id
        ));
    }
    if run.pole.is_some() && run.dz != 0.0 {
        return Err(format!(
            "structure {}: a pole on an extension: the shaft between its ground line and the \
             ground, with its wind and weight, is not in the file, so the forces on its \
             foundation are not known; give the pole with its whole height",
            t.id
        ));
    }
    let mut out = SupportLoads {
        format: LOADS_FILE_FORMAT.into(),
        version: LOADS_FILE_VERSION,
        software: ask.software.to_owned(),
        structure: t.id.clone(),
        feet: Vec::new(),
        cases: Vec::new(),
        failed: Vec::new(),
        notes: run.notes.clone(),
    };
    if ask.stands.giving.is_none() {
        out.notes.push(RIGID.to_owned());
    }
    out.notes
        .extend(ask.stands.moved.iter().flat_map(|m| m.notes()));
    if measured.is_some() {
        out.notes
            .extend([stands::RESISTANCE_LEFT, stands::CREEP].map(str::to_owned));
    }
    if measured.is_some() || ask.stands.giving.is_some() {
        out.notes.push(stands::WIRES.to_owned());
    }
    if let Some(m) = &ask.made {
        out.notes.extend(m.of_all(ask));
    }
    if run.pole.is_some() {
        // A pole's points and its ground line are counted from its feet.
        out.feet.push(Foot {
            id: POLE_FOOT.into(),
            position: [0.0, 0.0, t.foot.map_or(0.0, |f| f.si())],
            diameter: match &run.pole {
                Some(Ok(p)) => Some(p.ground_diameter),
                _ => None,
            },
            bending_stiffness: match &run.pole {
                Some(Ok(p)) => p.ground_bending_stiffness,
                _ => None,
            },
        });
    } else {
        // Every case has the same supports: those of the first solved.
        out.feet = run
            .cases
            .iter()
            .find_map(|c| Some(feet_of(c.fe.as_ref()?.as_ref().ok()?)))
            .unwrap_or_default();
    }
    // (A file of its own is made for this structure: a foot it does not have
    // is a mistake to put right, not a movement to leave out.)
    if let Some(m) = of_file.as_ref().filter(|_| !out.feet.is_empty()) {
        let (names, at): (Vec<String>, Vec<[f64; 3]>) =
            (out.feet.iter().map(|f| (f.id.clone(), f.position))).unzip();
        ohl_structure_link::giving::measured_at(m, &names, &at, run.pole.is_some())?;
    }
    let (own, alone) = run.cases.split_at(asked.min(run.cases.len()));
    // What each solve under the weight alone puts on the feet.
    let alone: Vec<(f64, Vec<Solve>)> = (weights.iter().zip(alone))
        .filter(|_| weight_known(&run, t))
        .filter_map(|(w, c)| Some((w.self_weight, solves(c, &out.feet).ok()?)))
        .collect();
    let mut unknown = false;
    for (c, asked) in own.iter().zip(&cases) {
        // Rows without a value are said by the solve too; here with their
        // place.
        let incomplete: Vec<String> = table
            .case(&c.name)
            .filter_map(|r| {
                let why = r.missing.as_ref()?;
                Some(format!("{} {}: {why}", r.at.as_str(), r.label))
            })
            .collect();
        match solves(c, &out.feet) {
            Ok(list) => out
                .cases
                .extend(list.into_iter().map(|(solve, feet, notes)| {
                    let (missing, mut notes): (Vec<String>, Vec<String>) =
                        notes.into_iter().partition(|n| left_out(n));
                    let (mut clause, mut own_factor) = (String::new(), None);
                    if let Some(m) = &ask.made {
                        (clause, own_factor) = m.clause(&c.name);
                        notes.extend(m.notes(&c.name));
                    }
                    let mut incomplete = incomplete.clone();
                    incomplete.extend(missing);
                    CaseLoads {
                        case: c.name.clone(),
                        clause,
                        own_factor,
                        of_weight: {
                            let of = of_weight(&alone, asked.self_weight, &solve, feet.len());
                            unknown |= of.is_empty();
                            of
                        },
                        solve,
                        feet,
                        incomplete,
                        notes,
                        stands: None,
                    }
                })),
            Err(why) => out.failed.push(FailedCase {
                case: c.name.clone(),
                why,
            }),
        }
    }
    if unknown {
        out.notes.push(NO_WEIGHT.to_owned());
    }
    if out.cases.is_empty() {
        let why: Vec<String> = out
            .failed
            .iter()
            .map(|f| format!("{}: {}", f.case, f.why))
            .collect();
        return Err(format!(
            "structure {}: no load case solved: {}",
            t.id,
            why.join("; ")
        ));
    }
    let giving = match &ask.stands.giving {
        Some(g) => Some(stands::on_giving(
            &stands::Again {
                input: &input,
                asked,
                budget,
                options: ask.options,
                rigid: &run,
                took,
                alone: &alone,
                measured,
                surveyed_under: (ask.stands.moved).and_then(|m| m.surveyed_under.as_deref()),
                times,
            },
            g,
            &mut out,
        )?),
        None => None,
    };
    out.check()?;
    Ok((out, giving))
}

/// What the structure's run takes of its foundations.
pub const RIGID: &str = "NOT ON THE SAFE SIDE: the structure was solved on feet that do not move. \
     Left out: the foundations' own settlement and tilt. Why it can be unsafe: a foundation that \
     tilts lets the structure lean, and its vertical loads then bend it more, so the moment on \
     the foundation can be larger than given here; feet that settle differently strain its \
     members. What makes it safe: solve it on the foundation giving under it (*The feet give*), \
     or keep a margin where the calculated movements are not small";

/// Said where the part from the structure's own weight is left out.
const NO_WEIGHT: &str = "what of the forces is from the structure's own weight is not known for \
     every load case (the structure is solved without its weight, or did not solve under it \
     alone); a norm that puts another factor on that weight than on the rest cannot be applied \
     to those";

/// A case under the structure's own weight alone for each factor `cases`
/// have on it, with names `table` does not know.
fn under_weight(cases: &[CaseToRun], table: &LoadTable) -> Vec<CaseToRun> {
    let mut out: Vec<CaseToRun> = Vec::new();
    for c in cases.iter().filter(|c| c.self_weight != 0.0) {
        if out.iter().any(|o| o.self_weight == c.self_weight) {
            continue;
        }
        let mut name = format!("own weight x {}", c.self_weight);
        while table.cases().contains(&name.as_str()) {
            name.push('\'');
        }
        out.push(CaseToRun {
            name,
            strength: 1.0,
            self_weight: c.self_weight,
        });
    }
    out
}

/// Whether the cases under the structure's own weight alone have all of it:
/// not where the model has none and only its equipment's weight is there
/// (the structure's own can stand among the loads).
fn weight_known(run: &StructureRun, t: &StructureType) -> bool {
    t.equipment.is_empty() || !run.no_self_weight
}

/// What of a solve called `solve` with `factor` on the structure's own
/// weight is from that weight, per foot; empty: not known.
fn of_weight(alone: &[(f64, Vec<Solve>)], factor: f64, solve: &str, feet: usize) -> Vec<FootLoad> {
    if factor == 0.0 {
        return vec![FootLoad::default(); feet];
    }
    alone
        .iter()
        .find(|(f, _)| *f == factor)
        .and_then(|(_, solves)| {
            // (A pole's equipment: the wind, ice and snow on it are not of
            // the weight.)
            let plain = ohl_structure_link::way_under_weight(solve);
            (solves.iter().find(|s| s.0 == solve)).or_else(|| solves.iter().find(|s| s.0 == plain))
        })
        .map(|(_, loads, _)| loads.clone())
        // No weight in the model: it can stand among the loads instead, and
        // would be taken for one of them.
        .filter(|loads| loads.iter().any(|f| f.force[2] != 0.0))
        .unwrap_or_default()
}

/// Whether a note says that loads are left out of the case: its forces on
/// the feet are then too low.
///
/// Wherever its words stand in the note (2026-12-29; before, only at its
/// start: an extension's members without an area, said after its wind, left
/// the case complete). One marked not on the safe side as well is listed as
/// that ([`open`]), and the note on how the members' capacities are is none
/// of the loads.
pub(crate) fn left_out(note: &str) -> bool {
    let of_loads = !note.contains(check::UNSAFE) && !note.starts_with(METHOD_NOTE);
    note.starts_with(ohl_document::NOT_ALL_CHECKED)
        || note.contains("linked to no joint")
        || (of_loads && ohl_document::is_open(note))
}

/// The file's own load cases evaluated without line values.
fn own_table(t: &StructureType, ask: &Ask, recipes: &[LoadCaseRecipe]) -> LoadTable {
    let areas = SectionAreas::new(t, ask.text, ask.dir, ask.sections);
    ohl_structure_loads::evaluate_with_areas(recipes, t, &LineValues::default(), &areas)
}

/// The supports of a solved case, in the model's order.
fn feet_of(r: &CaseResult) -> Vec<Foot> {
    r.reactions
        .iter()
        .map(|x| Foot {
            id: x.joint.clone(),
            position: r
                .joints
                .iter()
                .find(|j| j.id == x.joint)
                .map_or([f64::NAN; 3], |j| j.point),
            diameter: None,
            bending_stiffness: None,
        })
        .collect()
}

/// One solve: its name, the loads on the feet, its notes.
type Solve = (String, Vec<FootLoad>, Vec<String>);

/// The solves of a case, each with the loads of every foot. (Its notes without
/// the case's name, which stands beside them wherever they are said.)
fn solves(c: &StructureCase, feet: &[Foot]) -> Result<Vec<Solve>, String> {
    let said = |notes: &[String]| -> Vec<String> {
        let one = |n: &String| ohl_structure_link::state::without_case(n, &c.name);
        notes.iter().map(one).collect()
    };
    match (&c.fe, &c.pole) {
        (Some(r), _) => {
            let r = r.as_ref().map_err(Clone::clone)?;
            r.reaction_solves()
                .into_iter()
                .map(|s| {
                    let mut notes = said(&r.notes);
                    let mut sum = r.load_sum;
                    let loads = feet
                        .iter()
                        .map(|f| {
                            let x = s
                                .reactions
                                .iter()
                                .find(|x| x.joint == f.id)
                                .ok_or_else(|| format!("no reaction at foot {}", f.id))?;
                            for (s, v) in sum.iter_mut().zip(x.force) {
                                *s += v;
                            }
                            Ok(FootLoad::from_reaction(x.force, x.moment))
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    notes.extend(imbalance(sum, &loads));
                    Ok((s.solve, loads, notes))
                })
                .collect()
        }
        (None, Some(p)) => {
            let p = p.as_ref().map_err(Clone::clone)?;
            // On a base that leans: with the lean and, where that was
            // measured, without it; settled on giving ground with it alone.
            // In every way the loads of its equipment can act (2026-12-27).
            let ways = std::iter::once(("", p.ground, p.tilted)).chain(
                p.others
                    .iter()
                    .map(|o| (o.way.as_str(), o.ground, o.tilted)),
            );
            let mut of: Vec<(String, GroundForces)> = Vec::new();
            for (way, ground, tilted) in ways {
                let mut put = |on: &str, g| of.push((stands::joined(&[way, on]), g));
                match (ground, tilted, &p.settled) {
                    (Some(g), ..) => put("", g),
                    (None, Some([leaning, _]), Some(_)) => put("", leaning),
                    (None, Some([leaning, upright]), None) => {
                        put(stands::ON_MOVED, leaning);
                        put(stands::NOT_MOVED, upright);
                    }
                    (None, None, _) => {
                        return Err(
                            "the pole buckles under its vertical loads: no force at its foot"
                                .into(),
                        );
                    }
                }
            }
            Ok((of.into_iter())
                .map(|(solve, g)| {
                    let mut notes = said(&p.notes);
                    let moment = g.design_moment();
                    let of = |m: [f64; 3]| m[0].hypot(m[1]) / 1e3;
                    if of(moment) > of(g.moment) {
                        notes.push(format!(
                            "the bending moment at the ground line {:.1} kN m for the pole's lean \
                             under its loads (P-Delta), {:.1} kN m without it",
                            of(moment),
                            of(g.moment)
                        ));
                    }
                    if moment[2].abs() > g.moment[2].abs() {
                        notes.push(format!(
                            "the twist at the ground line {:.2} kN m with the pole bent under its \
                             loads, {:.2} kN m straight",
                            moment[2].abs() / 1e3,
                            g.moment[2].abs() / 1e3
                        ));
                    }
                    // The marks of the check that bear on the forces, not on
                    // the pole's strength: no weight, no P-Delta, no drag.
                    notes.extend(marks(&p.governs));
                    let load = FootLoad {
                        force: g.force,
                        moment,
                    };
                    (solve, vec![load], notes)
                })
                .collect())
        }
        (None, None) => Err("not solved".into()),
    }
}

/// The marks "[not on the safe side: …]" in what governs a pole's check.
fn marks(governs: &str) -> Vec<String> {
    const MARK: &str = "[not on the safe side:";
    governs
        .match_indices(MARK)
        .map(|(at, _)| {
            let rest = &governs[at + MARK.len()..];
            format!(
                "NOT ON THE SAFE SIDE (the pole's check): {}",
                rest.split(']').next().unwrap_or(rest).trim()
            )
        })
        .collect()
}

/// Said when the reactions do not carry the loads: `sum` of both.
fn imbalance(sum: [f64; 3], feet: &[FootLoad]) -> Option<String> {
    let off = sum.iter().fold(0.0_f64, |a, v| a.max(v.abs()));
    let largest = feet
        .iter()
        .flat_map(|f| f.force)
        .fold(0.0_f64, |a, v| a.max(v.abs()));
    (off > IMBALANCE_SAID * largest).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: the forces on the feet miss {:.2} kN of the loads, held in the \
             solve at joints no member holds (stabilised), so the foundations can carry more than \
             given here. To make it safe, give those joints a member that holds them",
            off / 1e3
        )
    })
}

#[cfg(test)]
mod left_out_tests {
    use super::left_out;

    #[test]
    fn a_load_left_out_is_found_wherever_the_note_says_it() {
        let of = "extension E: the pressure of load 1 also on its 12 member(s), 3.10 kN";
        assert!(!left_out(of));
        assert!(left_out(&format!(
            "{of}; NOT ALL CHECKED: 2 of its members without an area left out"
        )));
        assert!(left_out("wind 2: NOT CHECKED: no pressure given"));
        assert!(left_out("NOT ALL CHECKED: 3 row(s) without a value"));
        // Marked not on the safe side: in the list of those.
        assert!(!left_out(
            "NOT CHECKED, NOT ON THE SAFE SIDE: the member check is a plugin's"
        ));
        // Of the members' capacities, not of the loads.
        assert!(!left_out(
            "member capacities: buckling only, tension NOT CHECKED — method m of p"
        ));
    }
}
