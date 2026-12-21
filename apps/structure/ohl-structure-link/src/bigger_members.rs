// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A bigger member where a joint needs room** (roadmap O49 stage 3, part
//! B of "level 2 to level 4 automatically"; the decision of 2026-12-09;
//! built, in active development, not approved yet). Off by default
//! (the layout setting `bigger_members`, `--bigger-members`).
//!
//! Lay out joints leaves some member ends for a hand detail where the
//! flange they bolt onto is too narrow for them (their bolts off it, a
//! plate running into the next end, no room to pull back): the roadmap's
//! L5f measured that a wider flange lets some of those ends bolt directly.
//! This step, right after the run's own layout and before every later
//! step (the plates' thickness by the checks, Solve the clashes, the
//! second plates), takes **the member each such joint's ends bolt onto**
//! (its host: the member at the joint with the widest leg, the ends left
//! not among it) and asks **the member sizer** ([`crate::sizing`],
//! [`crate::sizing::Settings::room`]) for its group's lightest section of its family whose
//! legs are wider than now and that **passes the member checks at the
//! load cases' forces** (the code's check, its limits and the joint-fit
//! limits; the forces solved again with the new section; the other groups
//! kept as they are). The joints of the members of every group so changed
//! are laid out again; a group is **kept only where at least one of its
//! joints lays out better** (more ends, or whole) **and none worse** (fewer
//! ends, more clashes, or no longer whole) — (question 18's decision of
//! 2026-12-09, `honest`) each joint weighed with the counts after
//! writing (the look at the joint as written, [`crate::not_whole`]: its
//! clashes left and plates that nothing holds) over **every joint a
//! changed member reaches** (the joints of its members and of the members
//! one part with them), those not laid out again included — weighed against what the
//! layout's own forms (plates, bends, offsets within the shift limit) did
//! at those joints, never silent: every group kept is said in the run's
//! notes (its section before and after, its mass, its usage, the joints it
//! helps) and in the notes of each joint it helps; every group tried and
//! not kept is said with why. Rounds: the groups not kept are taken out
//! and the rest sized and laid out again, at most [`ROUNDS`] times; else
//! nothing changes.
//!
//! **Bolts**: a member's bolts are not changed by this step (one bolt size
//! per joint kept: the joint fit checks the new section with the bolts the
//! member has, or the program's default bolt for it where it has none).
//!
//! **Cost**: one member-sizer run per round (one solve of every case per
//! sizer round) and the joints of the changed groups laid out again — a
//! leg's group reaches many joints, so a round can lay out a good part of
//! the tower again. The groups tried are bounded ([`MOST_GROUPS`]).

use std::collections::{BTreeMap, BTreeSet};

use ohl_structures::{LibraryItem as _, StructureType};

use crate::layout_run::{LayoutRun, RunAsk, part_floor_of};

/// The most groups one run tries to make bigger (those hosting the most
/// ends left first). The program's bound on the work, not a standard's.
pub const MOST_GROUPS: usize = 24;

/// The most rounds (each: the groups sized, their joints laid out again,
/// those not kept taken out). The program's bound.
pub const ROUNDS: usize = 3;

/// The words that mark a joint's note of this step.
pub const BIGGER_MARK: &str = "bigger member (O49 stage 3)";

/// One group made bigger, kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Bigger {
    /// The sizer's group name.
    pub group: String,
    /// Its members.
    pub members: Vec<String>,
    /// Its section before and after.
    pub from: String,
    /// After.
    pub to: String,
    /// Its mass before and after, kg.
    pub mass: [f64; 2],
    /// Its largest usage after (none: not checked).
    pub usage: Option<f64>,
    /// The joints it lays out better.
    pub better: Vec<String>,
}

impl Bigger {
    /// In words, for the run's notes.
    pub fn words(&self) -> String {
        format!(
            "{BIGGER_MARK}: group {} ({} member(s)) {} → {} ({:+.0} kg, usage {}): its joints {} \
             lay out better, none worse — weighed against the layout's own plates, bends and \
             offsets there; a change of the level 3 design (its stiffness, its forces, every \
             joint of its members), proposed with the layout",
            self.group,
            self.members.len(),
            self.from,
            self.to,
            self.mass[1] - self.mass[0],
            self.usage.map_or_else(
                || "not checked".to_owned(),
                |u| format!("{:.0} %", u * 100.0)
            ),
            self.better.join(", ")
        )
    }
}

/// The host of each joint left not whole in `run` (the member at it with
/// the widest leg, not one of the ends left there), and how many ends it
/// hosts; by member id.
pub(crate) fn hosts(
    run: &LayoutRun,
    t: &StructureType,
    lib: &ohl_sections::SectionLibrary,
) -> BTreeMap<String, usize> {
    let leg = |id: &str| -> Option<f64> {
        let m = t.members.iter().find(|m| m.id == id)?;
        crate::sizing::leg_width(&lib.section(m.section.as_deref()?)?.shape)
    };
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    for j in crate::left_reasons::joints_left_of_run(run) {
        if let Some(h) = host_of(&j, t, &leg) {
            *out.entry(h).or_default() += j.ends.len().max(1);
        }
    }
    out
}

/// The host of the joint left `j`: the member at it with the widest legs,
/// not one of its ends left (`leg`: a member's leg width).
fn host_of(
    j: &crate::left_reasons::LeftJoint,
    t: &StructureType,
    leg: &dyn Fn(&str) -> Option<f64>,
) -> Option<String> {
    let left: BTreeSet<&str> = j.ends.iter().map(|e| e.member.as_str()).collect();
    t.members
        .iter()
        .filter(|m| m.nodes.iter().any(|n| n == &j.joint) && !left.contains(m.id.as_str()))
        .filter_map(|m| Some((m.id.as_str(), leg(&m.id)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(a.0)))
        .map(|(h, _)| h.to_owned())
}

/// (O49 question 22) As [`hosts`], for the joints left that `ask` takes
/// only: per host member the joints whose ends bolt onto it.
pub(crate) fn hosts_asking(
    run: &LayoutRun,
    t: &StructureType,
    lib: &ohl_sections::SectionLibrary,
    ask: &dyn Fn(&crate::left_reasons::LeftJoint) -> bool,
) -> BTreeMap<String, Vec<String>> {
    let leg = |id: &str| -> Option<f64> {
        let m = t.members.iter().find(|m| m.id == id)?;
        crate::sizing::leg_width(&lib.section(m.section.as_deref()?)?.shape)
    };
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for j in crate::left_reasons::joints_left_of_run(run) {
        if !ask(&j) {
            continue;
        }
        if let Some(h) = host_of(&j, t, &leg) {
            out.entry(h).or_default().push(j.joint.clone());
        }
    }
    out
}

/// The joints of `t` that the members `ids` reach: their own joints and
/// those of the members one part with them (`kind = "continuous"` onto
/// each other, through a joint).
fn reached(t: &StructureType, ids: &BTreeSet<&str>) -> BTreeSet<String> {
    let mut part: BTreeSet<&str> = ids.clone();
    loop {
        let before = part.len();
        for c in &t.connections {
            let Some(o) = c.onto.as_deref() else { continue };
            if c.kind != Some(ohl_structures::connections::ConnectionKind::Continuous) {
                continue;
            }
            if part.contains(c.member.as_str()) || part.contains(o) {
                part.insert(c.member.as_str());
                part.insert(o);
            }
        }
        if part.len() == before {
            break;
        }
    }
    t.members
        .iter()
        .filter(|m| part.contains(m.id.as_str()))
        .flat_map(|m| m.nodes.iter().cloned())
        .collect()
}

/// A joint's counts for the weighing: the ends laid out (none where not
/// written), the clashes left and whether it is whole — its own plan's
/// (`o`) with the look at it as written (`found`, its reasons from
/// [`crate::not_whole::found_in`]) where weighed honestly.
fn honest(
    o: Option<&crate::layout_run::JointOutcome>,
    found: Option<&Vec<String>>,
) -> (usize, usize, bool) {
    let (ends, clashes, whole) = o.map_or((0, 0, false), part_floor_of);
    let Some(f) = found else {
        return (ends, clashes, whole);
    };
    let more = f
        .iter()
        .filter(|w| w.starts_with(crate::not_whole::CLASH_LEFT))
        .count();
    (ends, clashes.max(more), whole && f.is_empty())
}

/// The step (see the module) on the run `run` of `ask`, its forces from
/// `loads` (none: the file's own load cases); `again` lays out the joints
/// asked again (the run's own layout). `on`: the layout's setting
/// (`LayoutSettings::bigger_members`); off: `run` as it is.
pub fn after_run(
    run: LayoutRun,
    ask: &RunAsk<'_>,
    loads: Option<&crate::two_plates::Loads<'_>>,
    again: &dyn Fn(&str, &RunAsk<'_>) -> Result<LayoutRun, String>,
    on: bool,
) -> Result<LayoutRun, String> {
    if !on {
        return Ok(run);
    }
    let started = std::time::Instant::now();
    let mut run = run;
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), &run.text)
        .map_err(|e| e.message)?;
    let by_host = hosts(&run, &t, ask.library);
    if by_host.is_empty() {
        run.notes.push(format!(
            "{BIGGER_MARK}: no joint left not whole with a member its ends bolt onto — nothing \
             to try"
        ));
        return Ok(run);
    }
    // The forces: the table given, else the file's own load cases.
    let own;
    let given;
    let (table, recipes) = match loads {
        // (With the wind on the members and plates as they are now.)
        Some(l) => {
            given = crate::loads_on::table_on(l.table, l.recipes, &t, &run.text, None, ask.library);
            (&*given, l.recipes)
        }
        None => {
            let recipes = ohl_structure_loads::StructureLoadCases::from_structure(&t)?;
            let areas = crate::SectionAreas::new(&t, &run.text, None, ask.library);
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
        run.notes.push(format!(
            "{BIGGER_MARK} not tried: no load case (the file has none of its own; the command \
             line takes a table with --loads) — a bigger member must pass the member checks at \
             the cases' forces"
        ));
        return Ok(run);
    }
    // The hosts by the ends they host, most first; one per group (the
    // file's `group`, else the member alone), at most MOST_GROUPS.
    let group_of = |id: &str| -> String {
        t.members
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.group.clone())
            .unwrap_or_else(|| format!("member {id}"))
    };
    let mut order: Vec<(&String, &usize)> = by_host.iter().collect();
    order.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut floors: BTreeMap<String, f64> = BTreeMap::new();
    for (id, _) in order {
        if seen.len() >= MOST_GROUPS {
            break;
        }
        let g = group_of(id);
        if !seen.insert(g) {
            continue;
        }
        let m = t.members.iter().find(|m| &m.id == id).expect("a host");
        if let Some(leg) = m
            .section
            .as_deref()
            .and_then(|s| ask.library.section(s))
            .and_then(|s| crate::sizing::leg_width(&s.shape))
        {
            // Wider than now by at least a millimetre: the next leg width.
            floors.insert(id.clone(), leg + 1e-3);
        }
    }
    let floor_at: BTreeMap<String, (usize, usize, bool)> = run
        .joints
        .iter()
        .map(|o| (o.joint.clone(), part_floor_of(o)))
        .collect();
    let mut said: Vec<String> = Vec::new();
    let mut kept: Vec<Bigger> = Vec::new();
    let mut taken: Option<LayoutRun> = None;
    let mut rounds = 0;
    while !floors.is_empty() && rounds < ROUNDS {
        rounds += 1;
        let sizing_settings = crate::sizing::Settings {
            room: floors.clone(),
            ..crate::sizing::Settings::default()
        };
        let sized = crate::sizing::size(
            &crate::sizing::SizingInput {
                structure: &t,
                text: &run.text,
                dir: None,
                sections: ask.library,
                bolts: Some(ask.bolts),
                table,
                recipes,
                cases: &cases,
                extension: None,
                settings: &sizing_settings,
            },
            &ohl_structures_fe::default_budget(),
        );
        let sized = match sized {
            Ok(s) => s,
            Err(e) => {
                said.push(format!("the member sizer refused: {e}"));
                break;
            }
        };
        // The groups the sizer made bigger (passing: none above the
        // target); the others asked said.
        let mut changed: Vec<&crate::sizing::GroupChange> = Vec::new();
        for g in &sized.groups {
            if !g.group.members.iter().any(|m| floors.contains_key(m)) {
                continue;
            }
            if g.from == g.to || g.over_target || g.not_sized || !g.bolts.is_empty() {
                said.push(format!(
                    "group {} ({}): {}",
                    g.group.name,
                    g.from,
                    if g.not_sized || g.from == g.to {
                        "no section of its family with wider legs passes the member checks and \
                         the joint fit"
                            .to_owned()
                    } else if g.over_target {
                        format!("{} would be above the target", g.to)
                    } else {
                        format!(
                            "{} would need other bolts ({}) — not this step's: a member's bolts \
                             stay as they are",
                            g.to,
                            g.bolts_words()
                        )
                    }
                ));
                for m in &g.group.members {
                    floors.remove(m);
                }
                continue;
            }
            changed.push(g);
        }
        if changed.is_empty() {
            break;
        }
        let mut doc: toml_edit::DocumentMut =
            run.text.parse().map_err(|e| format!("not TOML: {e}"))?;
        let mut joints: BTreeSet<String> = BTreeSet::new();
        for g in &changed {
            for m in &g.group.members {
                crate::sizing::set_section(&mut doc, m, &g.to, None);
                if let Some(mm) = t.members.iter().find(|x| &x.id == m) {
                    joints.extend(mm.nodes.iter().cloned());
                }
            }
        }
        let r = again(
            &doc.to_string(),
            &RunAsk {
                joints: Some(joints.clone()),
                ..ask.clone()
            },
        )?;
        let mut now: BTreeMap<String, (usize, usize, bool)> = r
            .joints
            .iter()
            .map(|o| (o.joint.clone(), part_floor_of(o)))
            .collect();
        // (Question 18) The counts after writing over every joint a
        // changed member reaches, before (the run as it is) and after (the
        // file with the changed groups and their joints laid out again).
        let mut before = floor_at.clone();
        let mut at_of: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
        {
            for g in &changed {
                let ids: BTreeSet<&str> = g.group.members.iter().map(String::as_str).collect();
                at_of.insert(g.group.name.as_str(), reached(&t, &ids));
            }
            let all: BTreeSet<String> = at_of.values().flatten().cloned().collect();
            let found0 = crate::not_whole::found_in(&run.text, ask.library, ask.bolts, Some(&all))?;
            let found1 = crate::not_whole::found_in(&r.text, ask.library, ask.bolts, Some(&all))?;
            for j in &all {
                let o0 = run.joints.iter().find(|o| &o.joint == j);
                let o1 = r.joints.iter().find(|o| &o.joint == j).or(o0);
                if o0.is_none() && o1.is_none() {
                    continue;
                }
                before.insert(j.clone(), honest(o0, found0.get(j)));
                now.insert(j.clone(), honest(o1, found1.get(j)));
            }
        }
        let worse = |j: &str| {
            let (Some(a), Some(b)) = (before.get(j), now.get(j)) else {
                return false;
            };
            b.0 < a.0 || b.1 > a.1 || (a.2 && !b.2)
        };
        let better = |j: &str| {
            let (Some(a), Some(b)) = (before.get(j), now.get(j)) else {
                return false;
            };
            !worse(j) && (b.0 > a.0 || b.1 < a.1 || (!a.2 && b.2))
        };
        let mut out: Vec<String> = Vec::new();
        let mut round_kept: Vec<Bigger> = Vec::new();
        for g in &changed {
            let at: BTreeSet<&str> = match at_of.get(g.group.name.as_str()) {
                Some(a) => a.iter().map(String::as_str).collect(),
                None => g
                    .group
                    .members
                    .iter()
                    .filter_map(|m| t.members.iter().find(|x| &x.id == m))
                    .flat_map(|m| m.nodes.iter().map(String::as_str))
                    .collect(),
            };
            let lost: Vec<&str> = at.iter().copied().filter(|j| worse(j)).collect();
            let won: Vec<&str> = at.iter().copied().filter(|j| better(j)).collect();
            if !lost.is_empty() || won.is_empty() {
                said.push(format!(
                    "group {} {} → {}: {}",
                    g.group.name,
                    g.from,
                    g.to,
                    if lost.is_empty() {
                        "none of its joints lays out better — not kept (the layout's own forms do \
                         as well)"
                            .to_owned()
                    } else {
                        format!("its joints {} lay out worse — not kept", lost.join(", "))
                    }
                ));
                out.extend(g.group.members.iter().cloned());
            } else {
                round_kept.push(Bigger {
                    group: g.group.name.clone(),
                    members: g.group.members.clone(),
                    from: g.from.clone(),
                    to: g.to.clone(),
                    mass: g.mass,
                    usage: g.usage[1],
                    better: won.iter().map(|j| (*j).to_owned()).collect(),
                });
            }
        }
        if out.is_empty() {
            kept = round_kept;
            taken = Some(r);
            break;
        }
        // Those not kept taken out; the rest sized and laid out again (the
        // forces change with the groups taken out).
        for m in out {
            floors.remove(&m);
        }
    }
    if let Some(r) = taken {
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
        for mut o in r.joints {
            for b in kept.iter().filter(|b| b.better.contains(&o.joint)) {
                o.plan.notes.push(format!(
                    "{BIGGER_MARK}: group {} {} → {} for room at this joint (the joint lays out \
                     better with it; usage {})",
                    b.group,
                    b.from,
                    b.to,
                    b.usage.map_or_else(
                        || "not checked".to_owned(),
                        |u| format!("{:.0} %", u * 100.0)
                    )
                ));
            }
            if let Some(x) = run.joints.iter_mut().find(|x| x.joint == o.joint) {
                *x = o;
            }
        }
    }
    for b in &kept {
        run.notes.push(b.words());
    }
    run.notes.push(format!(
        "{BIGGER_MARK}: {} group(s) tried for {} host member(s) of the joints left not whole, {} \
         kept in {rounds} round(s){}; {:.1} s (measured)",
        seen.len(),
        by_host.len(),
        kept.len(),
        if said.is_empty() {
            String::new()
        } else {
            format!(" — {}", said.join("; "))
        },
        started.elapsed().as_secs_f64()
    ));
    Ok(run)
}
