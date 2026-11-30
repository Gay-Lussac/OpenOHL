// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A plate's thickness by the checks** (O44 L34, decision 23 of
//! 2026-11-29; built, in active development, not approved yet).
//!
//! Without load cases the layout cannot know a plate's forces: the
//! detailing practice's least thickness and the bound of the plate's free
//! length choose its thickness, and the checks do not (said in the run's
//! notes). **With load cases** (the file's own, or the table given) the
//! checks choose, after the run ([`after_run`], setting
//! [`crate::LayoutSettings::thickness_by_checks`]):
//!
//! 1. the written file is solved with its load cases and the joint checks'
//!    rows worked out (the structure's code plugin, as in the results);
//! 2. a plate whose **plate buckling row** or **bend row** fails, or whose
//!    bend passes only *at yield* (decision 21's row: the lap's
//!    eccentricity above the plate's yield), is weighed at each thicker
//!    thickness of the practice's stock list
//!    ([`crate::LayoutSettings::stock`]) — the same file with only that
//!    thickness changed, the same forces, the rows worked out again;
//! 3. it takes **the thinnest listed thickness whose rows pass**,
//!    preferably one whose bend stays below yield with the whole
//!    eccentricity; a plate *at yield* only where no listed thickness keeps
//!    the bend below it, said (open question 37, taken as recommended
//!    2026-11-29);
//! 4. **a bent plate no listed thickness makes pass is not planned**: its
//!    end is left for a hand detail with the reason; a flat plate whose
//!    buckling row no listed thickness makes pass is said and left as it
//!    is;
//! 5. the joints concerned — and only they — are laid out again on the
//!    written file with what was asked (an input of the planner:
//!    [`crate::joint_layout::PlanCtx`]'s `thick` and `no_bend`), and the
//!    written file is checked again — at most [`ROUNDS`] times; what
//!    still fails then is said. Only joints this run wrote are asked
//!    anything: a plate an earlier run or a person made at a joint the
//!    run leaves is not the layout's to change.
//!
//! A thicker plate puts its members farther out of the flange: marked NOT
//! ON THE SAFE SIDE in the plate's note as every plate thicker than its
//! legs ([`crate::practice::THICKER_MARK`]). The check rows themselves are
//! the code plugin's, unchanged; a plugin without a plate buckling or a
//! bend row gives nothing to choose by here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ohl_structures::{LibraryItem as _, StructureType};
use toml_edit::{DocumentMut, Item};

use crate::layout_run::{LayoutRun, RunAsk};
use crate::plate_checks::{EndForces, PlateCase, PlatePart, PlateUsage};

/// The most times the joints concerned are laid out again by
/// [`after_run`]: the program's bound on the extra work, not a standard's
/// (each round only raises what was asked; a plate still failing after
/// them is said).
pub const ROUNDS: usize = 4;

/// How a plate buckling check's name begins in the bundled code plugins'
/// rows (ASCE 10-97 and SIA 263: the plate as a strut over its free
/// length).
pub const BUCKLING_ROW: &str = "plate buckling as a strut";

/// How a bend row ends where the bend passes only at yield (decision 21,
/// the bundled code plugins' words).
pub const AT_YIELD: &str = "(at yield)";

/// What the checks asked of one joint's plan.
#[derive(Debug, Clone, Default, PartialEq)]
struct JointAsks {
    /// Member → (thickness, m; why).
    thick: BTreeMap<String, (f64, String)>,
    /// Member → why no bent plate.
    no_bend: BTreeMap<String, String>,
}

/// What the checks asked so far, by joint
/// ([`crate::LayoutSettings::by_checks`]): carried by the settings from
/// [`after_run`]'s rounds to the run, which hands each joint its own part
/// as [`crate::joint_layout::PlanCtx`]'s `thick` and `no_bend` — the
/// planner's inputs, in a plan's key. The planner cannot read this value
/// (its content is private to this module and the run), so it is **left
/// out of the settings' text and comparison**: a joint nothing was asked
/// of keeps its plan from one round to the next.
#[derive(Clone, Default)]
pub struct Asks(Arc<BTreeMap<String, JointAsks>>);

impl std::fmt::Debug for Asks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Asks")
    }
}

impl PartialEq for Asks {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Asks {
    /// Whether anything was asked of joint `j`.
    pub(crate) fn asks_at(&self, j: &str) -> bool {
        self.0.contains_key(j)
    }

    /// The thicknesses asked at joint `j` (member → thickness, why).
    pub(crate) fn thick_at(&self, j: &str) -> BTreeMap<String, (f64, String)> {
        self.0.get(j).map(|a| a.thick.clone()).unwrap_or_default()
    }

    /// The bent plates refused at joint `j` (member → why).
    pub(crate) fn no_bend_at(&self, j: &str) -> BTreeMap<String, String> {
        self.0.get(j).map(|a| a.no_bend.clone()).unwrap_or_default()
    }

    /// For the tests: `member`'s plate at `joint` at least `thickness`.
    #[cfg(test)]
    pub(crate) fn thicker(joint: &str, member: &str, thickness: f64) -> Self {
        let mut a = JointAsks::default();
        a.thick
            .insert(member.to_owned(), (thickness, "a test".to_owned()));
        Self(Arc::new(BTreeMap::from([(joint.to_owned(), a)])))
    }
}

/// One load case solved: its name, strength factor, the members' axial
/// forces and end forces.
struct Case {
    name: String,
    strength: f64,
    axial: BTreeMap<String, f64>,
    ends: EndForces,
}

/// The file's load cases solved (the table given, else its own); none: no
/// load case.
fn solve(
    text: &str,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
) -> Result<Option<Vec<Case>>, String> {
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let own;
    let (table, recipes) = match loads {
        Some(l) => (l.table, l.recipes),
        None => {
            let recipes = ohl_structure_loads::StructureLoadCases::from_structure(&t)?;
            let areas = crate::SectionAreas::new(&t, text, None, ask.library);
            let table = ohl_structure_loads::evaluate_with_areas(
                &recipes,
                &t,
                &ohl_structure_loads::LineValues::default(),
                &areas,
            );
            own = (table, recipes);
            (&own.0, own.1.as_slice())
        }
    };
    let cases = crate::cases_to_run(table, recipes, None);
    if cases.is_empty() {
        return Ok(None);
    }
    let fe = crate::analyse_structure(
        &crate::RunInput {
            structure: &t,
            text,
            dir: None,
            sections: ask.library,
            table,
            recipes,
            cases: &cases,
            extension: None,
            bolts: Some(ask.bolts),
            feet: None,
        },
        &ohl_structures_fe::default_budget(),
    )?;
    let mut out = Vec::new();
    for (c, k) in fe.cases.iter().zip(&cases) {
        let Some(Ok(r)) = &c.fe else { continue };
        out.push(Case {
            name: k.name.clone(),
            strength: k.strength,
            axial: r.members.iter().map(|m| (m.id.clone(), m.axial)).collect(),
            ends: r
                .members
                .iter()
                .map(|m| (m.id.clone(), m.end_forces))
                .collect(),
        });
    }
    Ok((!out.is_empty()).then_some(out))
}

/// The joint checks' rows of `text` in every case of `cases`, flat.
fn rows(text: &str, ask: &RunAsk<'_>, cases: &[Case]) -> Result<Vec<PlateUsage>, String> {
    let plans = crate::plate_checks::plate_plans(text, ask.library, ask.bolts)?;
    let list: Vec<PlateCase> = cases
        .iter()
        .map(|c| (c.name.as_str(), c.strength, &c.axial))
        .collect();
    let ends: Vec<&EndForces> = cases.iter().map(|c| &c.ends).collect();
    Ok(
        crate::plate_checks::plate_usage_cases_with(&plans, &list, &ends)
            .into_iter()
            .flatten()
            .collect(),
    )
}

/// A plate (joint, id).
type Pid = (String, String);

/// How a plate stands in the rows: its worst plate buckling usage, its
/// worst bend usage, and whether a bend passes only at yield.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Stand {
    buckling: f64,
    bend: f64,
    at_yield: bool,
}

impl Stand {
    fn fails(&self) -> bool {
        self.buckling > 1.0 + 1e-9 || self.bend > 1.0 + 1e-9
    }

    fn clean(&self) -> bool {
        !self.fails() && !self.at_yield
    }

    fn words(&self) -> String {
        let mut w = Vec::new();
        if self.buckling > 1.0 + 1e-9 {
            w.push(format!("plate buckling {:.0} %", self.buckling * 100.0));
        }
        if self.bend > 1.0 + 1e-9 {
            w.push(format!("the bend {:.0} %", self.bend * 100.0));
        } else if self.at_yield {
            w.push("the bend at yield".to_owned());
        }
        w.join(", ")
    }
}

/// Each plate's stand in `rows`; a bent plate's two flats ("P1/P2") stand
/// together. Also the flats that belong together.
fn stands(rows: &[PlateUsage]) -> (BTreeMap<Pid, Stand>, BTreeMap<Pid, Pid>) {
    let mut out: BTreeMap<Pid, Stand> = BTreeMap::new();
    let mut partner: BTreeMap<Pid, Pid> = BTreeMap::new();
    for r in rows {
        match &r.part {
            PlatePart::Member(_) => {
                let u = r
                    .checks
                    .iter()
                    .filter(|c| c.0.starts_with(BUCKLING_ROW))
                    .map(|c| c.1)
                    .fold(0.0, f64::max);
                if u > 0.0 {
                    let s = out.entry((r.joint.clone(), r.plate.clone())).or_default();
                    s.buckling = s.buckling.max(u);
                }
            }
            PlatePart::Bend => {
                let Some(u) = r.usage else { continue };
                let Some((a, b)) = r.plate.split_once('/') else {
                    continue;
                };
                let (a, b) = (
                    (r.joint.clone(), a.to_owned()),
                    (r.joint.clone(), b.to_owned()),
                );
                partner.insert(a.clone(), b.clone());
                partner.insert(b.clone(), a.clone());
                let yields = r.governs.trim_end().ends_with(AT_YIELD);
                for k in [a, b] {
                    let s = out.entry(k).or_default();
                    s.bend = s.bend.max(u);
                    s.at_yield |= yields;
                }
            }
            _ => {}
        }
    }
    // A bent plate's flats are one plate: one stand.
    for (a, b) in &partner {
        if let (Some(x), Some(y)) = (out.get(a).copied(), out.get(b).copied()) {
            let s = Stand {
                buckling: x.buckling.max(y.buckling),
                bend: x.bend.max(y.bend),
                at_yield: x.at_yield || y.at_yield,
            };
            out.insert(a.clone(), s);
            out.insert(b.clone(), s);
        }
    }
    (out, partner)
}

/// `text` with the plates of `set` at their thickness there.
fn with_thickness(text: &str, set: &BTreeMap<Pid, f64>) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    if let Some(arr) = doc.get_mut("plate").and_then(Item::as_array_of_tables_mut) {
        for p in arr.iter_mut() {
            let key = (
                p.get("joint")
                    .and_then(Item::as_str)
                    .unwrap_or("")
                    .to_owned(),
                p.get("id").and_then(Item::as_str).unwrap_or("").to_owned(),
            );
            if let Some(t) = set.get(&key) {
                p.insert("thickness", toml_edit::value(crate::mm_text(*t)));
            }
        }
    }
    Ok(doc.to_string())
}

/// What the rows say of one plate (a bent plate: its two flats).
struct Found {
    joint: String,
    /// Its flats' ids.
    ids: Vec<String>,
    /// The members whose ends lie on it.
    members: Vec<String>,
    /// Its thickness now, m.
    now: f64,
    /// Its stand now.
    stand: Stand,
    /// The thickness to take (none: none passes), and its stand there.
    take: Option<(f64, Stand)>,
    /// Its stand at the thickest listed thickness.
    last: Stand,
}

/// The plates of the joints asked whose rows fail or whose bend is at
/// yield, each weighed at every thicker listed thickness.
fn weigh(
    text: &str,
    ask: &RunAsk<'_>,
    cases: &[Case],
    stock: &[f64],
    written: &BTreeSet<String>,
) -> Result<(Vec<Found>, usize), String> {
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let asked = |j: &str| written.contains(j);
    let (now, partner) = stands(&rows(text, ask, cases)?);
    let weighed = now.len();
    let thickness: BTreeMap<Pid, f64> = t
        .plates
        .iter()
        .map(|p| ((p.joint.clone(), p.id.clone()), p.thickness.si()))
        .collect();
    let mut seen: BTreeSet<Pid> = BTreeSet::new();
    let mut found: Vec<Found> = Vec::new();
    for (k, s) in &now {
        if !asked(&k.0) || s.clean() || seen.contains(k) {
            continue;
        }
        let mut ids = vec![k.1.clone()];
        if let Some(p) = partner.get(k) {
            ids.push(p.1.clone());
        }
        ids.sort();
        for id in &ids {
            seen.insert((k.0.clone(), id.clone()));
        }
        let t_now = ids
            .iter()
            .filter_map(|id| thickness.get(&(k.0.clone(), id.clone())))
            .copied()
            .fold(0.0, f64::max);
        if t_now <= 0.0 {
            continue;
        }
        let mut members: Vec<String> = t
            .connections
            .iter()
            .filter(|c| c.joint == k.0 && c.onto.as_ref().is_some_and(|o| ids.contains(o)))
            .map(|c| c.member.clone())
            .collect();
        members.sort();
        members.dedup();
        found.push(Found {
            joint: k.0.clone(),
            ids,
            members,
            now: t_now,
            stand: *s,
            // (At yield and not failing: it stays where no thicker one is
            // clean.)
            take: (!s.fails()).then_some((t_now, *s)),
            last: *s,
        });
    }
    // Each thicker listed thickness in turn, the plates not yet clean at it.
    for &tk in stock {
        let set: BTreeMap<Pid, f64> = found
            .iter()
            .filter(|f| tk > f.now + 1e-9 && !f.take.is_some_and(|x| x.1.clean()))
            .flat_map(|f| {
                f.ids
                    .iter()
                    .map(|id| ((f.joint.clone(), id.clone()), tk))
                    .collect::<Vec<_>>()
            })
            .collect();
        if set.is_empty() {
            continue;
        }
        let (at, _) = stands(&rows(&with_thickness(text, &set)?, ask, cases)?);
        for f in &mut found {
            let key = (f.joint.clone(), f.ids[0].clone());
            if !set.contains_key(&key) {
                continue;
            }
            // (A plate without a row at this thickness: not weighed there.)
            let Some(s) = f
                .ids
                .iter()
                .filter_map(|id| at.get(&(f.joint.clone(), id.clone())))
                .copied()
                .next()
            else {
                continue;
            };
            f.last = s;
            if s.clean() || (!s.fails() && f.take.is_none()) {
                f.take = Some((tk, s));
            }
        }
    }
    Ok((found, weighed))
}

/// Lay out joints' step after a run that lets the checks choose the
/// plates' thickness ([module docs](self)): `run` the run, `again` a run
/// of a file as asked (the written file, the joints concerned, what the
/// checks asked in the settings). `loads`: the table given, else the
/// file's own load cases (none: the checks do not choose, said).
pub(crate) fn after_run(
    run: LayoutRun,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
    again: &dyn Fn(&str, &RunAsk<'_>) -> Result<LayoutRun, String>,
) -> Result<LayoutRun, String> {
    if !ask.settings.thickness_by_checks || !run.text.contains("[[plate]]") {
        return Ok(run);
    }
    let start = std::time::Instant::now();
    let stock = ask.settings.stock().to_vec();
    let mut run = run;
    let mut asks: BTreeMap<String, JointAsks> = BTreeMap::new();
    let mut rounds = 0;
    let list = stock
        .iter()
        .map(|x| format!("{:.0}", x * 1000.0))
        .collect::<Vec<_>>()
        .join(", ");
    loop {
        let Some(cases) = solve(&run.text, ask, loads)? else {
            run.notes.push(
                "the plates' thickness not chosen by the checks (decision 23): no load case (the \
                 file has none of its own; the command line takes a table with --loads) — the \
                 detailing practice's least thickness and the bound of a plate's free length \
                 chose it"
                    .into(),
            );
            return Ok(run);
        };
        let written: BTreeSet<String> = run.laid_out().map(|o| o.joint.clone()).collect();
        let (found, weighed) = weigh(&run.text, ask, &cases, &stock, &written)?;
        let mut new = false;
        let mut changed: BTreeSet<String> = BTreeSet::new();
        for f in &found {
            let a = asks.entry(f.joint.clone()).or_default();
            match f.take {
                Some((tk, s)) if tk > f.now + 1e-9 => {
                    let why = format!(
                        "{} at {}; {} at {}",
                        f.stand.words(),
                        crate::mm_text(f.now),
                        if s.at_yield {
                            "the bend at yield — no listed thickness keeps it below yield with \
                             the whole eccentricity"
                        } else {
                            "its rows pass"
                        },
                        crate::mm_text(tk)
                    );
                    for m in &f.members {
                        if a.thick.get(m).is_none_or(|x| x.0 + 1e-9 < tk) {
                            a.thick.insert(m.clone(), (tk, why.clone()));
                            new = true;
                            changed.insert(f.joint.clone());
                        }
                    }
                }
                Some(_) => {}
                None if f.last.bend > 1.0 + 1e-9 => {
                    let why = format!(
                        "{}: the bend {:.0} % at {}, {:.0} % at the thickest listed, {} \
                         (decision 23; lay it out by hand)",
                        crate::joint_layout::BEND_BY_CHECKS,
                        f.stand.bend * 100.0,
                        crate::mm_text(f.now),
                        f.last.bend * 100.0,
                        stock.last().map_or(String::new(), |x| crate::mm_text(*x))
                    );
                    for m in &f.members {
                        if !a.no_bend.contains_key(m) {
                            a.no_bend.insert(m.clone(), why.clone());
                            new = true;
                            changed.insert(f.joint.clone());
                        }
                    }
                }
                None => {}
            }
        }
        asks.retain(|_, a| !a.thick.is_empty() || !a.no_bend.is_empty());
        if new && rounds < ROUNDS {
            rounds += 1;
            let settings = crate::LayoutSettings {
                by_checks: Asks(Arc::new(asks.clone())),
                ..ask.settings.clone()
            };
            // Only the joints something new was asked of, on the file as
            // written; one no longer written at all loses what the round
            // before wrote there (the plate the checks refused).
            let r = again(
                &run.text,
                &RunAsk {
                    settings: &settings,
                    joints: Some(changed.clone()),
                    ..ask.clone()
                },
            )?;
            let gone: BTreeSet<String> = r
                .joints
                .iter()
                .filter(|o| !o.written)
                .map(|o| o.joint.clone())
                .collect();
            run.text = if gone.is_empty() {
                r.text
            } else {
                crate::layout_run::take_out_joints(&r.text, &gone)?
            };
            run.clashes.1 = (run.clashes.1 + r.clashes.1).saturating_sub(r.clashes.0);
            for o in r.joints {
                if let Some(x) = run.joints.iter_mut().find(|x| x.joint == o.joint) {
                    *x = o;
                }
            }
            continue;
        }
        // What was asked, and what the written file's rows still say.
        let thicker: usize = asks.values().map(|a| a.thick.len()).sum();
        let refused: usize = asks.values().map(|a| a.no_bend.len()).sum();
        let still: Vec<String> = found
            .iter()
            .filter(|f| f.stand.fails())
            .map(|f| {
                format!(
                    "{} at {} ({}, {}{})",
                    f.ids.join("/"),
                    f.joint,
                    crate::mm_text(f.now),
                    f.stand.words(),
                    match f.take {
                        Some((tk, _)) if tk > f.now + 1e-9 => format!(
                            "; {} would pass — its thickness is not the layout's to choose here",
                            crate::mm_text(tk)
                        ),
                        _ if f.last == f.stand
                            && stock.last().is_some_and(|x| *x > f.now + 1e-9) =>
                            "; its rows do not change with its thickness".to_owned(),
                        _ if f.last.fails() =>
                            format!("; {} at the thickest listed", f.last.words()),
                        _ => String::new(),
                    }
                )
            })
            .collect();
        let yields = found
            .iter()
            .filter(|f| !f.stand.fails() && f.stand.at_yield)
            .count();
        run.notes.push(format!(
            "the plates' thickness by the checks (decision 23; the listed thicknesses {list} \
             mm): {} load case(s), {weighed} plate(s) with a plate buckling or a bend row; {} \
             end(s) on a plate made thicker by the checks, {} end(s) refused a bent plate (no \
             listed thickness makes the bend pass), the joints concerned laid out again {} \
             time(s); as written: {} plate(s) still failing a plate buckling or bend row{}, {} \
             with a bend at yield (no listed thickness keeps it below yield with the whole \
             eccentricity: NOT ON THE SAFE SIDE as its row says). Worked out in {:.1} s \
             (measured)",
            cases.len(),
            thicker,
            refused,
            rounds,
            still.len(),
            if still.is_empty() {
                String::new()
            } else {
                format!(
                    " — {}{}",
                    still
                        .iter()
                        .take(12)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; "),
                    if still.len() > 12 { "; …" } else { "" }
                )
            },
            yields,
            start.elapsed().as_secs_f64()
        ));
        return Ok(run);
    }
}
