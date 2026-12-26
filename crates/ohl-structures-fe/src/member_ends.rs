// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The conditions of a member's ends at its joints (decided 2026-11-02,
//! stage 4.1 of the [joint details]; built, in active development, not
//! approved yet): whether each end is **eccentric** and **restrained**
//! against turning, and where that comes from, in this order:
//!
//! 1. **given** at the end (`[[connection]] eccentric`, `restrained`);
//! 2. **the member's** design data (`end_eccentricity`, `end_restraint`:
//!    none or both ends; one end, which one not said, is the end the
//!    other end's given value leaves);
//! 3. **worked out** at an end with a `[[connection]]`, from what it (or
//!    the member) gives: one leg bolted → eccentric, both legs → not; two
//!    bolts or more onto a member whose stiffness I/L is at least the sum
//!    of those it restrains at the joint ([`restrains`], ASCE 10-97
//!    C3.7.4 (b)) → restrained; one bolt, or bolts onto a gusset plate only
//!    (3.7.4.5, C3.7.4 (c)) → not;
//! 4. **assumed** as the check assumes without data: eccentric, not
//!    restrained (on the safe side).
//!
//! An end without a `[[connection]]` is never worked out: a tower without
//! connection data keeps its members' flags and the assumptions (decided
//! 2026-11-02: "yes and yes"). The two ends together give the [`Ends`]
//! a capacity method's curves read. The rules live here only: the
//! structure application shows what this module says
//! (`ohl_structure_link::joints`), so what is shown is what is checked.
//!
//! [joint details]: https://github.com/Gay-Lussac/OpenOHL/blob/main/docs/development/joint-details.md

use ohl_structures::bolts::BoltLibrary;
use ohl_structures::connections::{
    BoltedLeg, CONTINUOUS_ANGLE_DEG, ConnectionKind, CoverLeg, Face, TypeConnection, TypePlate,
    TypeSplice,
};

use crate::design::{
    Bolts, ConnectedLeg, EndBolts, EndDesign, Ends, Grade, MemberClass, MemberDesign, Onto, Paired,
};
use crate::model::{Model, Section};

/// Where an end's condition comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Given at the member end (`[[connection]]`).
    Given,
    /// The member's design data (`[member.design]`).
    Member,
    /// Worked out from the end's connection.
    WorkedOut,
    /// Assumed on the safe side.
    Assumed,
}

impl Source {
    /// In words, for the results.
    pub fn words(self) -> &'static str {
        match self {
            Source::Given => "given",
            Source::Member => "design data",
            Source::WorkedOut => "worked out",
            Source::Assumed => "assumed",
        }
    }
}

/// One condition at one end.
#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    /// Its value (none: the member's "one end", which one not said).
    pub value: Option<bool>,
    /// Where it comes from.
    pub source: Source,
    /// Why, when worked out ("one leg bolted", "2 bolts onto L1").
    pub why: Option<String>,
}

/// The conditions of both ends of a member.
#[derive(Debug, Clone, PartialEq)]
pub struct EndConditions {
    /// Eccentric, at the first joint and at the second.
    pub eccentric: [Condition; 2],
    /// Held against turning, at each end.
    pub restrained: [Condition; 2],
    /// The two ends together, for the curves.
    pub eccentricity: Ends,
    /// The two ends together, for the curves.
    pub restraint: Ends,
    /// Each end has a `[[connection]]`.
    pub connected: [bool; 2],
}

/// Eccentric from the leg bolted: one leg yes, both no; none: no rule.
pub fn eccentric_from_leg(leg: ConnectedLeg) -> Option<bool> {
    match leg {
        ConnectedLeg::Long | ConnectedLeg::Short => Some(true),
        ConnectedLeg::Both => Some(false),
        ConnectedLeg::None => None,
    }
}

/// Restrained from the bolts: two or more onto something stiff enough
/// ([`restrains`]) yes, one (or none) no; none: no rule (two or more onto
/// nothing stiff enough). Bolts onto a gusset plate only never restrain
/// (ASCE 10-97 3.7.4.5): pass `false`.
pub fn restrained_from_bolts(count: u32, onto_stiffer: bool) -> Option<bool> {
    if count <= 1 {
        Some(false)
    } else if onto_stiffer {
        Some(true)
    } else {
        None
    }
}

/// A member arriving at a joint, for [`joint_leg`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arriving {
    /// From the joint along it, unit vector.
    pub direction: [f64; 3],
    /// Its class.
    pub class: Option<MemberClass>,
    /// Its section's area, m² (0: not known).
    pub area: f64,
}

/// The member that is the joint's leg for `all[own]` (what it bolts onto
/// when not given): the others of class leg, else those within 30° of
/// vertical; for a leg itself the one most nearly in line (a splice), for
/// any other the largest section (the last of equals).
pub fn joint_leg(own: usize, all: &[Arriving]) -> Option<usize> {
    let vertical = |b: &Arriving| b.direction[2].abs() > 30f64.to_radians().cos();
    let others: Vec<usize> = (0..all.len()).filter(|&k| k != own).collect();
    let mut legs: Vec<usize> = others
        .iter()
        .copied()
        .filter(|&k| all[k].class == Some(MemberClass::Leg))
        .collect();
    if legs.is_empty() {
        legs = others.into_iter().filter(|&k| vertical(&all[k])).collect();
    }
    let a = &all[own];
    let a_is_leg = a.class == Some(MemberClass::Leg) || (a.class.is_none() && vertical(a));
    if a_is_leg {
        let dot = |b: &Arriving| -(0..3).map(|i| a.direction[i] * b.direction[i]).sum::<f64>();
        return legs
            .into_iter()
            .max_by(|&x, &y| dot(&all[x]).total_cmp(&dot(&all[y])));
    }
    legs.into_iter()
        .max_by(|&x, &y| all[x].area.total_cmp(&all[y].area))
}

/// The members of `model` meeting at node `node`, in order, as
/// [`Arriving`]s.
pub(crate) fn arriving(model: &Model, node: usize) -> Vec<(usize, Arriving)> {
    let at = model.nodes[node].point;
    model
        .members
        .iter()
        .enumerate()
        .filter_map(|(k, m)| {
            let other = if m.i == node {
                m.j
            } else if m.j == node {
                m.i
            } else {
                return None;
            };
            let p = model.nodes[other].point;
            let d = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            (l > 0.0).then(|| {
                (
                    k,
                    Arriving {
                        direction: d.map(|v| v / l),
                        class: m.design.class,
                        area: model.sections[m.section].area,
                    },
                )
            })
        })
        .collect()
}

/// Whether member `k` restrains the members bolted onto it at node `node`
/// (ASCE 10-97 C3.7.4 (b)): its stiffness I/L at least the sum of theirs —
/// every member at the joint whose end bolts onto `k` (given, else
/// worked out: [`onto`]), but not `k`'s continuation in line (a leg's
/// splice). I is each member's minor principal second moment: the
/// restraining member's least, on the safe side; L its length. With the
/// stiffness ratio, for the words.
pub fn restrains(model: &Model, k: usize, node: usize) -> (bool, f64) {
    let stiffness = |j: usize| {
        let m = &model.members[j];
        let l = model.length(m);
        if l > 0.0 {
            model.sections[m.section].i_min / l
        } else {
            0.0
        }
    };
    let all = arriving(model, node);
    let Some(dk) = all.iter().find(|(j, _)| *j == k).map(|(_, a)| a.direction) else {
        return (false, 0.0);
    };
    let restrained: f64 = all
        .iter()
        .filter(|(j, a)| {
            let in_line =
                (0..3).map(|i| a.direction[i] * dk[i]).sum::<f64>() < -30f64.to_radians().cos();
            let m = &model.members[*j];
            let end = if m.i == node { 0 } else { 1 };
            *j != k
                && !in_line
                && matches!(onto(model, *j, end), Some((Onto::Member(o), _)) if o == k)
        })
        .map(|(j, _)| stiffness(*j))
        .sum();
    if restrained <= 0.0 {
        return (false, 0.0);
    }
    let ratio = stiffness(k) / restrained;
    (ratio >= 1.0, ratio)
}

/// What end `end` (0 at its first joint, 1 at its second) of member
/// `idx` bolts onto: given, else the joint's leg ([`joint_leg`]), worked
/// out (true: given).
pub fn onto(model: &Model, idx: usize, end: usize) -> Option<(Onto, bool)> {
    if let Some(o) = model.members[idx]
        .design
        .ends
        .get(end)
        .and_then(Option::as_ref)
        .and_then(|e| e.onto.clone())
    {
        return Some((o, true));
    }
    let m = &model.members[idx];
    let node = if end == 0 { m.i } else { m.j };
    let all = arriving(model, node);
    let own = all.iter().position(|(k, _)| *k == idx)?;
    let list: Vec<Arriving> = all.iter().map(|(_, a)| *a).collect();
    joint_leg(own, &list).map(|k| (Onto::Member(all[k].0), false))
}

/// The conditions of both ends of member `idx`.
pub fn end_conditions(model: &Model, idx: usize) -> EndConditions {
    let m = &model.members[idx];
    let d = &m.design;
    let mut given_ecc = [None, None];
    let mut given_res = [None, None];
    let mut worked_ecc: [Option<(bool, String)>; 2] = [None, None];
    let mut worked_res: [Option<(bool, String)>; 2] = [None, None];
    for end in 0..2 {
        let Some(c) = &d.ends[end] else {
            continue;
        };
        given_ecc[end] = c.eccentric;
        given_res[end] = c.restrained;
        // One part through the joint: the force passes straight on
        // (concentric). Held against turning is not worked out from it:
        // the panel beyond can buckle with this one (ASCE 10-97 C3.7.4),
        // so the restraint stays given, the member's or assumed (on the
        // safe side).
        if let Some(k) = c.continuous {
            worked_ecc[end] = Some((false, format!("continuous into {}", model.members[k].id)));
            continue;
        }
        if let Some(leg) = c.leg.or(d.connected_leg) {
            worked_ecc[end] = eccentric_from_leg(leg).map(|v| {
                let why = if v {
                    "one leg bolted"
                } else {
                    "both legs bolted"
                };
                (v, why.to_owned())
            });
        }
        let count = c.bolts.map(|b| b.count).or(d.bolts.map(|b| b.count));
        if let Some(n) = count {
            let onto = onto(model, idx, end).map(|o| o.0);
            let node = if end == 0 { m.i } else { m.j };
            let (stiffer, what) = match &onto {
                // A gusset plate alone never restrains (3.7.4.5).
                Some(Onto::Plate { id, .. }) => (false, format!("plate {id} only")),
                Some(Onto::Member(k)) => {
                    let (yes, ratio) = restrains(model, *k, node);
                    (
                        yes,
                        format!(
                            "{} (I/L {ratio:.2} of those it holds)",
                            model.members[*k].id
                        ),
                    )
                }
                // Covers alone are taken as a plate is (on the safe side).
                Some(Onto::Splice { id, .. }) => (false, format!("splice {id} only")),
                Some(Onto::Other(o)) => (false, o.clone()),
                None => (false, String::new()),
            };
            worked_res[end] = if n >= 2
                && matches!(
                    onto,
                    Some(Onto::Plate { .. } | Onto::Splice { .. } | Onto::Member(_))
                ) {
                Some((stiffer, format!("{n} bolts onto {what}")))
            } else {
                restrained_from_bolts(n, stiffer).map(|v| {
                    let why = match (n, v) {
                        (0, _) => "no bolts".to_owned(),
                        (1, _) => "one bolt".to_owned(),
                        _ => format!("{n} bolts onto {what}"),
                    };
                    (v, why)
                })
            };
        }
    }
    let (eccentric, eccentricity) = resolve(given_ecc, d.end_eccentricity, worked_ecc, true);
    let (restrained, restraint) = resolve(given_res, d.end_restraint, worked_res, false);
    EndConditions {
        eccentric,
        restrained,
        eccentricity,
        restraint,
        connected: [d.ends[0].is_some(), d.ends[1].is_some()],
    }
}

/// One condition at both ends from what is given at each, the member's
/// flag and what is worked out; `assumed` when nothing says.
fn resolve(
    given: [Option<bool>; 2],
    member: Option<Ends>,
    worked: [Option<(bool, String)>; 2],
    assumed: bool,
) -> ([Condition; 2], Ends) {
    let one =
        |value: Option<bool>, source: Source, why: Option<String>| Condition { value, source, why };
    let mut out: [Condition; 2] = [0, 1].map(|end| match (given[end], member) {
        (Some(v), _) => one(Some(v), Source::Given, None),
        (None, Some(Ends::None)) => one(Some(false), Source::Member, None),
        (None, Some(Ends::BothEnds)) => one(Some(true), Source::Member, None),
        // Which end: below.
        (None, Some(Ends::OneEnd)) => one(None, Source::Member, None),
        (None, None) => match &worked[end] {
            Some((v, why)) => one(Some(*v), Source::WorkedOut, Some(why.clone())),
            None => one(Some(assumed), Source::Assumed, None),
        },
    });
    // The member's "one end": the end the other end's value leaves.
    for end in 0..2 {
        if out[end].value.is_none()
            && let Some(v) = out[1 - end].value
        {
            out[end].value = Some(!v);
        }
    }
    let ends = match out.iter().map(|c| c.value).collect::<Vec<_>>()[..] {
        [None, _] | [_, None] => Ends::OneEnd,
        [Some(a), Some(b)] => match (a, b) {
            (true, true) => Ends::BothEnds,
            (false, false) => Ends::None,
            _ => Ends::OneEnd,
        },
        _ => unreachable!("two ends"),
    };
    (out, ends)
}

/// The leg bolted as the design data name it.
pub fn connected_leg(l: BoltedLeg) -> ConnectedLeg {
    match l {
        BoltedLeg::Both => ConnectedLeg::Both,
        BoltedLeg::Long => ConnectedLeg::Long,
        BoltedLeg::Short => ConnectedLeg::Short,
        BoltedLeg::None => ConnectedLeg::None,
    }
}

/// Holes in one cross-section from a connection's layout: its gauge lines
/// (all in one section: staggering not counted, on the safe side; both
/// legs bolted: on each leg, 2026-11-05), else the bolt points across
/// each leg; never more than its bolts (none: no layout).
fn holes_of(c: &TypeConnection) -> Option<u32> {
    let count = c.bolts.as_ref().map(|b| b.count);
    let both = c.leg == Some(BoltedLeg::Both);
    // Across a leg, to 0.1 mm.
    let across = |points: &[[ohl_core::units::Length; 2]]| {
        let mut x: Vec<i64> = points
            .iter()
            .map(|p| (p[1].si() * 1e4).round() as i64)
            .collect();
        x.sort_unstable();
        x.dedup();
        x.len() as u32
    };
    let lines = match c.gauge_lines {
        Some(n) if both => Some(2 * n),
        Some(n) => Some(n),
        None if !c.bolt_points.is_empty() || (both && !c.other_leg_points.is_empty()) => {
            Some(across(&c.bolt_points) + if both { across(&c.other_leg_points) } else { 0 })
        }
        None => None,
    }?;
    Some(match count {
        Some(n) if n > 0 => lines.min(n),
        _ => lines,
    })
}

/// The model's members and joints, and a file's plates and splices, by
/// their names (O44 L35, 2026-12-06): built once for [`read_connections`],
/// each answer the first in the lists' order — the one going through the
/// lists finds — without going through them for every connection.
struct Names<'a> {
    /// A member's name → its members in the model's order.
    members: std::collections::HashMap<String, Vec<usize>>,
    /// A joint's name → the first joint of that name.
    nodes: std::collections::HashMap<String, usize>,
    /// (name, joint) → the first plate of that name at the joint.
    plates: std::collections::HashMap<(&'a str, &'a str), usize>,
    /// (name, joint) → the first splice of that name at the joint.
    splices: std::collections::HashMap<(&'a str, &'a str), usize>,
    /// (joint, member, plate) → the first plate at the joint paired with
    /// that plate on that member (`[plate.paired]`).
    paired: std::collections::HashMap<(&'a str, &'a str, &'a str), usize>,
}

impl<'a> Names<'a> {
    fn new(model: &Model, plates: &'a [TypePlate], splices: &'a [TypeSplice]) -> Self {
        let mut members: std::collections::HashMap<String, Vec<usize>> =
            std::collections::HashMap::with_capacity(model.members.len());
        for (k, m) in model.members.iter().enumerate() {
            members.entry(m.id.clone()).or_default().push(k);
        }
        let mut nodes = std::collections::HashMap::with_capacity(model.nodes.len());
        for (k, n) in model.nodes.iter().enumerate() {
            nodes.entry(n.id.clone()).or_insert(k);
        }
        let mut by_joint = std::collections::HashMap::with_capacity(plates.len());
        let mut paired = std::collections::HashMap::new();
        for (k, p) in plates.iter().enumerate() {
            by_joint
                .entry((p.id.as_str(), p.joint.as_str()))
                .or_insert(k);
            if let Some(q) = &p.paired {
                paired
                    .entry((p.joint.as_str(), q.member.as_str(), q.plate.as_str()))
                    .or_insert(k);
            }
        }
        let mut at = std::collections::HashMap::with_capacity(splices.len());
        for (k, x) in splices.iter().enumerate() {
            at.entry((x.id.as_str(), x.joint.as_str())).or_insert(k);
        }
        Self {
            members,
            nodes,
            plates: by_joint,
            splices: at,
            paired,
        }
    }

    /// The first member named `id`.
    fn member(&self, id: &str) -> Option<usize> {
        self.members.get(id).and_then(|v| v.first().copied())
    }

    /// The first member named `id` with an end at the joint named `joint`.
    fn member_at(&self, model: &Model, id: &str, joint: &str) -> Option<usize> {
        self.members.get(id)?.iter().copied().find(|&k| {
            let x = &model.members[k];
            model.nodes[x.i].id == joint || model.nodes[x.j].id == joint
        })
    }
}

/// The `[[connection]]`s and `[[plate]]`s of a structure file's tables
/// into the members' [`EndDesign`]s of `model`, the bolts a connection
/// names from `bolts`. A connection leading nowhere is left out (the
/// structure file says so: `StructureType::connection_notes`). The names
/// are looked up by an index (`Names`, O44 L35, 2026-12-06), each answer
/// the one going through the lists gives
/// (`read_connections_tests::the_index_reads_as_the_lists_do`).
pub(crate) fn read_connections(
    model: &mut Model,
    file: &toml::Table,
    bolts: &BoltLibrary,
) -> Result<(), String> {
    let list = |key: &str| {
        file.get(key)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let plates: Vec<TypePlate> = list("plate")
        .into_iter()
        .map(|v| {
            v.try_into()
                .map_err(|e: toml::de::Error| format!("plate: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let splices: Vec<TypeSplice> = list("splice")
        .into_iter()
        .map(|v| {
            v.try_into()
                .map_err(|e: toml::de::Error| format!("splice: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let names = Names::new(model, &plates, &splices);
    for v in list("connection") {
        let c: TypeConnection = v
            .try_into()
            .map_err(|e: toml::de::Error| format!("connection: {e}"))?;
        let Some(idx) = names.member(&c.member) else {
            continue;
        };
        let Some(&node) = names.nodes.get(c.joint.as_str()) else {
            continue;
        };
        let m = &model.members[idx];
        let end = if m.i == node {
            0
        } else if m.j == node {
            1
        } else {
            continue;
        };
        let mut e = EndDesign {
            kind: c.kind,
            leg: c.leg.map(connected_leg),
            holes: holes_of(&c),
            gauges: c.gauges.iter().map(|g| g.si()).collect(),
            edge_distance: c.edge_distance.map(|l| l.si()),
            rolled_edge: c.rolled_edge,
            end_distance: c.end_distance.map(|l| l.si()),
            pitch: c.pitch.map(|l| l.si()),
            eccentric: c.eccentric,
            restrained: c.restrained,
            shift: c.shift.map(|l| l.si()).filter(|s| *s != 0.0),
            face: c.face,
            ..EndDesign::default()
        };
        e.onto = c.onto.as_ref().map(|o| {
            let key = (o.as_str(), c.joint.as_str());
            match names.member_at(model, o, &c.joint) {
                Some(k) => Onto::Member(k),
                None => match names.plates.get(&key).map(|&k| &plates[k]) {
                    Some(p) => Onto::Plate {
                        id: p.id.clone(),
                        thickness: p.thickness.si(),
                    },
                    None => match names.splices.get(&key).map(|&k| &splices[k]) {
                        Some(s) => splice_onto(s, c.leg),
                        None => Onto::Other(o.clone()),
                    },
                },
            }
        });
        // L33: the second plate on the other face of its bolted leg.
        if let Some(Onto::Plate { id, .. }) = &e.onto {
            e.paired = names
                .paired
                .get(&(c.joint.as_str(), c.member.as_str(), id.as_str()))
                .map(|&k| &plates[k])
                .filter(|_| c.leg != Some(BoltedLeg::Both))
                .map(|p| Paired {
                    id: p.id.clone(),
                    thickness: p.thickness.si(),
                    held: p.paired.as_ref().is_some_and(|q| q.held()),
                });
        }
        let gap = match model.members[idx].section {
            k if k < model.sections.len() => match model.sections[k].profile.as_ref() {
                Some(p) => match p.shape {
                    ohl_sections::Shape::DoubleAngle { gap, .. } => Some(gap),
                    _ => None,
                },
                None => None,
            },
            _ => None,
        };
        e.planes = worked_planes(
            e.onto.as_ref(),
            c.face,
            Through {
                paired: e.paired.as_ref(),
                gap,
                both_legs: c.leg == Some(BoltedLeg::Both),
            },
        );
        if let Some(b) = &c.bolts {
            let lib = b.bolt.as_deref().and_then(|id| bolts.get(id));
            if let (Some(id), None) = (&b.bolt, lib) {
                e.notes.push(format!("bolt {id}: in no bolt library"));
            }
            let (grade, said) = end_grade(
                b.grade.as_deref(),
                lib,
                model.members[idx].design.bolts.as_ref(),
            );
            e.notes.extend(said);
            e.bolt = b.bolt.clone();
            e.bolts = Some(EndBolts {
                count: b.count,
                diameter: b.diameter.or(lib.map(|l| l.diameter)).map(|l| l.si()),
                hole: b.hole.or(lib.and_then(|l| l.hole)).map(|l| l.si()),
                shear_planes: b.shear_planes,
                shear_capacity: lib.and_then(|l| l.shear_capacity).map(|f| f.si()),
                shear_capacity_shank: lib.and_then(|l| l.shear_capacity_shank).map(|f| f.si()),
                ultimate: lib.and_then(|l| l.ultimate).map(|s| s.si()),
                threads_in_shear: b.threads_in_shear,
                grade,
                tension_capacity: lib.and_then(|l| l.tension_capacity).map(|f| f.si()),
            });
        }
        model.members[idx].design.ends[end] = Some(e);
    }
    link_continuous(model);
    crate::offsets::from_shifts(model);
    Ok(())
}

/// The grade of an end's bolts and what is said of it: the library bolt's
/// (`lib`), else the one typed at the end (2026-12-26; before, a typed one
/// was never read). Both given and different: the library's kept, said.
///
/// A typed grade is not used, and that is said, where the strength would be
/// the `member`'s and the member's bolts name no grade: a code's factor for
/// a grade (0.6 or 0.5, SIA 263 Table 16) belongs to that grade's strength.
fn end_grade(
    typed: Option<&str>,
    lib: Option<&ohl_structures::bolts::BoltType>,
    member: Option<&Bolts>,
) -> (Option<Grade>, Option<String>) {
    if let Some(l) = lib.and_then(|l| l.grade.as_deref()) {
        let said = typed.filter(|t| t.trim() != l.trim()).map(|t| {
            format!(
                "bolts: grade {} typed, the library's {} kept",
                t.trim(),
                l.trim()
            )
        });
        return (Grade::parse(l), said);
    }
    let Some(t) = typed.map(str::trim) else {
        return (None, None);
    };
    let Some(grade) = Grade::parse(t) else {
        return (
            None,
            Some(format!(
                "bolts: grade {t} typed, not two numbers as 8.8: not used by the checks"
            )),
        );
    };
    let own = lib.is_some_and(|l| l.ultimate.is_some() || l.shear_capacity.is_some());
    if !own && member.is_some_and(|b| b.ultimate.is_some() && b.grade.is_none()) {
        return (
            None,
            Some(format!(
                "bolts: grade {t} typed without a strength, and the member's bolts, whose strength \
                 is taken, name no grade: the typed grade not used"
            )),
        );
    }
    (Some(grade), None)
}

/// The bolt grades of a structure file's tables (`[[bolt_grade]]` and a
/// member's `bolt_grade`, structure file version 21; decided 2026-11-19: "add
/// a command to set it") on `model`'s members: each member naming one gets
/// it ([`MemberDesign::bolt_grade`]) and its bolts — its own
/// (`[member.design] bolts`) and its ends' — take its ultimate strength
/// and name. A capacity given for another grade (the bolts' own ultimate
/// strength or grade differing) is dropped — the grade's worked out by the
/// code instead — and said. Returns the lines for the results: per grade
/// its words and how many members' bolts take it. Err: a grade a member
/// names that the file does not give, a grade given twice or not valid.
pub fn apply_bolt_grades(model: &mut Model, file: &toml::Table) -> Result<Vec<String>, String> {
    let grades: Vec<ohl_structures::bolts::BoltGrade> = file
        .get("bolt_grade")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|v| {
            v.try_into()
                .map_err(|e: toml::de::Error| format!("bolt_grade: {e}"))
        })
        .collect::<Result<_, _>>()?;
    for (k, g) in grades.iter().enumerate() {
        g.validate()?;
        if grades[..k].iter().any(|x| x.grade.trim() == g.grade.trim()) {
            return Err(format!("bolt_grade {}: given twice", g.grade));
        }
    }
    let named: Vec<(String, String)> = file
        .get("member")
        .and_then(toml::Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let t = m.as_table()?;
                    Some((
                        t.get("id")?.as_str()?.to_owned(),
                        t.get("bolt_grade")?.as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut counts = vec![(0usize, 0usize); grades.len()];
    for (id, name) in &named {
        let Some(gi) = grades.iter().position(|g| g.grade.trim() == name.trim()) else {
            return Err(format!(
                "member {id}: bolt_grade \"{name}\" is no [[bolt_grade]] of the file"
            ));
        };
        let Some(m) = model.members.iter_mut().find(|m| &m.id == id) else {
            continue;
        };
        let dropped = set_grade(&mut m.design, &grades[gi]);
        counts[gi].0 += 1;
        counts[gi].1 += usize::from(dropped);
    }
    Ok(grades
        .iter()
        .zip(counts)
        .filter(|(_, (n, _))| *n > 0)
        .map(|(g, (n, dropped))| {
            let mut s = format!("{} — on the bolts of {n} member(s)", g.words());
            if dropped > 0 {
                s.push_str(&format!(
                    "; {dropped} of them had capacities given for another grade: dropped, the \
                     grade's worked out by the code"
                ));
            }
            s
        })
        .collect())
}

/// Grade `g` on design `d` and its ends' bolts; true when a capacity
/// given for another grade was dropped.
fn set_grade(d: &mut MemberDesign, g: &ohl_structures::bolts::BoltGrade) -> bool {
    let fu = g.ultimate.si();
    let grade = Grade::parse(&g.grade);
    let other = |u: Option<f64>, gr: Option<Grade>| {
        u.is_some_and(|u| (u - fu).abs() > 1e-6 * fu) || gr.is_some_and(|x| Some(x) != grade)
    };
    let mut dropped = false;
    d.bolt_grade = Some(g.clone());
    if let Some(b) = d.bolts.as_mut() {
        if other(b.ultimate, b.grade) && b.shear_capacity.is_some() {
            b.shear_capacity = None;
            dropped = true;
        }
        b.ultimate = Some(fu);
        b.grade = grade;
    }
    for e in d.ends.iter_mut().flatten() {
        let Some(b) = e.bolts.as_mut() else {
            continue;
        };
        if other(b.ultimate, b.grade) {
            let had = [b.shear_capacity, b.shear_capacity_shank, b.tension_capacity];
            if had.iter().any(Option::is_some) {
                b.shear_capacity = None;
                b.shear_capacity_shank = None;
                b.tension_capacity = None;
                dropped = true;
                e.notes.push(format!(
                    "bolts: the library's capacities were given for another grade — dropped \
                     ({}; the grade's worked out by the code)",
                    g.words()
                ));
            }
        }
        b.ultimate = Some(fu);
        b.grade = grade;
        e.notes.push(format!("bolts: {}", g.words()));
    }
    dropped
}

/// The ends that run on through their joint as one part: an end of kind
/// continuous onto a member that may be one part with it (in line within
/// [`CONTINUOUS_ANGLE_DEG`], the same section, roll and reference) and
/// whose own end there does not say otherwise gets
/// [`EndDesign::continuous`], and so does that member's end (made when
/// it has none). Otherwise the kind is dropped and the end computes as
/// bolted (a splice, as before), said.
pub fn link_continuous(model: &mut Model) {
    let n = model.members.len();
    for idx in 0..n {
        for end in 0..2 {
            let Some(e) = model.members[idx].design.ends[end].as_ref() else {
                continue;
            };
            if e.kind != Some(ConnectionKind::Continuous) || e.continuous.is_some() {
                continue;
            }
            let node = node_of(model, idx, end);
            let partner = match &e.onto {
                Some(Onto::Member(k)) => Some(*k),
                _ => None,
            };
            let why = match partner {
                None => Some("into no member (onto)".to_owned()),
                Some(k) => continuous_problem(model, idx, k, node).or_else(|| {
                    let kend = usize::from(model.members[k].j == node);
                    model.members[k].design.ends[kend].as_ref().and_then(|o| {
                        let agrees = o.kind.is_none()
                            || (o.kind == Some(ConnectionKind::Continuous)
                                && o.onto == Some(Onto::Member(idx)));
                        (!agrees).then(|| {
                            format!("the end of {} there says otherwise", model.members[k].id)
                        })
                    })
                }),
            };
            match (partner, why) {
                (Some(k), None) => {
                    let kend = usize::from(model.members[k].j == node);
                    if let Some(e) = model.members[idx].design.ends[end].as_mut() {
                        e.continuous = Some(k);
                    }
                    let o =
                        model.members[k].design.ends[kend].get_or_insert_with(EndDesign::default);
                    o.kind = Some(ConnectionKind::Continuous);
                    o.onto = Some(Onto::Member(idx));
                    o.continuous = Some(idx);
                }
                (_, Some(why)) => {
                    if let Some(e) = model.members[idx].design.ends[end].as_mut() {
                        e.kind = None;
                        e.notes.push(format!(
                            "continuous: not one part ({why}): computed as a splice"
                        ));
                    }
                }
                (None, None) => {}
            }
        }
    }
}

/// The joint (node index) at member `idx`'s `end`.
fn node_of(model: &Model, idx: usize, end: usize) -> usize {
    let m = &model.members[idx];
    if end == 0 { m.i } else { m.j }
}

/// Why members `a` and `b` cannot be one part through node `node` (none:
/// they can): in line within [`CONTINUOUS_ANGLE_DEG`], the same section,
/// roll and reference — as `StructureType::continuous_problem`, on the
/// model.
pub fn continuous_problem(model: &Model, a: usize, b: usize, node: usize) -> Option<String> {
    let (ma, mb) = (&model.members[a], &model.members[b]);
    if a == b || !(mb.i == node || mb.j == node) {
        return Some(format!("{} does not meet {} there", mb.id, ma.id));
    }
    let away = |m: &crate::model::Member| {
        let far = if m.i == node { m.j } else { m.i };
        let (p, q) = (model.nodes[node].point, model.nodes[far].point);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d.map(|v| v / l)
    };
    let (u, v) = (away(ma), away(mb));
    let angle = (-(u[0] * v[0] + u[1] * v[1] + u[2] * v[2]))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees();
    if angle.is_nan() || angle > CONTINUOUS_ANGLE_DEG {
        return Some(format!("{} and {} turn {angle:.1}°", ma.id, mb.id));
    }
    if ma.section != mb.section {
        return Some(format!(
            "{} and {} are not of the same section",
            ma.id, mb.id
        ));
    }
    if (ma.roll - mb.roll).abs() > 1e-9 || ma.reference != mb.reference {
        return Some(format!("{} and {} are not turned alike", ma.id, mb.id));
    }
    None
}

/// What a member end bolting onto splice `s` by `leg` bolts onto: the
/// covers on that leg (both legs: the leg with fewer planes, on the safe
/// side; no leg given: the long one).
fn splice_onto(s: &TypeSplice, leg: Option<BoltedLeg>) -> Onto {
    let on = |l: Option<CoverLeg>| {
        let covers: f64 = s.covers_on(l).iter().map(|c| c.thickness.si()).sum();
        (s.shear_planes(l), covers)
    };
    let (planes, covers) = match leg {
        Some(BoltedLeg::Short) => on(Some(CoverLeg::Short)),
        Some(BoltedLeg::Both) => {
            let (a, b) = (on(Some(CoverLeg::Long)), on(Some(CoverLeg::Short)));
            if (b.0, b.1) < (a.0, a.1) { b } else { a }
        }
        _ => on(Some(CoverLeg::Long)),
    };
    Onto::Splice {
        id: s.id.clone(),
        planes,
        covers,
    }
}

/// What else a member end's bolts pass through, for [`worked_planes`]
/// (2026-11-27, O49 stage 1b: the shear planes from the geometry).
#[derive(Debug, Clone, Copy, Default)]
pub struct Through<'a> {
    /// A second plate on the other face of its bolted leg (L33).
    pub paired: Option<&'a Paired>,
    /// Its section is two angles back to back with this gap, m.
    pub gap: Option<f64>,
    /// Bolted by both legs.
    pub both_legs: bool,
}

/// How much thinner than a built-up member's gap a plate in it may be and
/// still be taken as filling it (SIA 263 7.4.1.2: gaps of more than 2 mm
/// are filled with packings, which [`worked_planes`] does not count), m.
pub const GAP_FILLED: f64 = 0.002;

/// A plate an end of two angles back to back is bolted onto fills their
/// gap `gap` (m) when its thickness `t` is no more than [`GAP_FILLED`]
/// less than the gap — **or thicker than the gap** (O44 L34, question 55,
/// decided 2026-12-05: "Ok with recommendations"): the end is astride the
/// plate, its two angles at the joint as far apart as the plate is thick
/// (the joint details' rule, the layout's gusset at the practice's
/// thickness), so the bolts pass angle, plate, angle. Until then a plate
/// thicker than the gap (by more than 0.1 mm) was not taken as filling
/// it. A plate thinner than the gap by more than [`GAP_FILLED`] still
/// does not fill it (packings, not counted).
pub fn fills_gap(t: f64, gap: f64) -> bool {
    t >= gap - GAP_FILLED
}

/// The shear planes of a bolt through a plate lying between two angles
/// (L15's plate between a built-up member's angles, its own bolts through
/// the angle on each face; a built-up member's end whose angles lie on
/// both faces of a plate filling their gap): two where an angle lies on
/// each face (`across`: the other angle's leg lies straight across the
/// plate, so the bolt passes through both), else one — with the words.
/// One function for the joints' checks and the member check (O49 stage
/// 1b): never more planes than the plies prove.
pub fn planes_between_angles(across: bool) -> (u32, &'static str) {
    if across {
        (2, "an angle on each face of the plate: angle, plate, angle")
    } else {
        (1, "an angle on one face of the plate only")
    }
}

/// The shear planes per bolt worked out from what the end bolts onto,
/// where it sits and what else its bolts pass through (`through`; O49
/// stage 1b, 2026-11-27): one per cover of a splice; one bolted directly
/// onto a member (lapped, nested or not); onto a plate one — two where a
/// second plate held by bolts of its own lies on the other face of its
/// leg (L33), or where its section's two angles back to back lie on both
/// faces of a plate filling their gap or thicker than it ([`fills_gap`],
/// bolted by one leg: astride it).
/// Never more planes than the plies prove: a second plate not held carries
/// no force of its own (one, said).
pub fn worked_planes(
    onto: Option<&Onto>,
    face: Option<Face>,
    through: Through,
) -> Option<(u32, String)> {
    match onto? {
        Onto::Splice { planes, .. } => Some((
            *planes,
            if *planes >= 2 {
                format!("{planes} covers on the leg")
            } else {
                "one cover on the leg".into()
            },
        )),
        Onto::Member(_) => Some((
            1,
            match face {
                Some(Face::Nested) => "nested in what it bolts onto".into(),
                _ => "lapped onto the member".into(),
            },
        )),
        Onto::Plate { id, thickness } => Some(match (through.paired, through.gap) {
            (Some(p), _) if p.held => (
                2,
                format!(
                    "between plates {id} and {} (one on each face of its leg, {} held by its \
                     own bolts into {id})",
                    p.id, p.id
                ),
            ),
            (Some(p), _) => (
                1,
                format!(
                    "lapped onto the plate ({} on its other face has no bolts of its own into \
                     {id}: it carries no force)",
                    p.id
                ),
            ),
            (None, Some(gap)) if !through.both_legs && fills_gap(*thickness, gap) => {
                let (n, why) = planes_between_angles(true);
                (
                    n,
                    if *thickness > gap + 1e-4 {
                        format!(
                            "its two angles astride plate {id} ({:.0} mm, thicker than their \
                             {:.0} mm gap: at the joint the angles are as far apart as the \
                             plate): {why}",
                            thickness * 1e3,
                            gap * 1e3
                        )
                    } else {
                        format!(
                            "its two angles on both faces of plate {id} ({:.0} mm in their \
                             {:.0} mm gap): {why}",
                            thickness * 1e3,
                            gap * 1e3
                        )
                    },
                )
            }
            _ => (1, "lapped onto the plate".into()),
        }),
        Onto::Other(_) => None,
    }
}

/// Whether `planes` worked out for an end onto `onto` are proved by its
/// plies and so count over the member's design data: a splice's covers,
/// or two planes or more (O49 stage 1b; the plugins' `end_bolts` take the
/// same rule).
pub fn proved_planes(onto: Option<&Onto>, planes: u32) -> bool {
    matches!(onto, Some(Onto::Splice { .. })) || planes >= 2
}

/// Bolt shear stress over the bolt's ultimate strength, on the root area
/// with the threads in the shear plane (ASCE 10-97 4.3.2): the force basis
/// of the bolt tools' minimum distances without an analysis for a plugin
/// that works out none ([`bolt_shear_per_bolt`]).
const BOLT_SHEAR: f64 = 0.62;

/// The root area over the gross area when the bolt gives no shear
/// capacity: 0.6, the root of a 60° thread (d₃ = d − 1.2269 P) of pitch up
/// to d/5.4 — on the safe side for usual bolts; a bolt's own shear
/// capacity gives the real value.
const ROOT_AREA: f64 = 0.6;

/// The leg geometry of a section's profile: (largest leg, thickness, root
/// radius), m — angles only.
fn angle_legs(s: &Section) -> Option<(f64, f64, f64)> {
    match s.profile.as_ref()?.shape {
        ohl_sections::Shape::EqualAngle { h, t, r } => Some((h, t, r)),
        ohl_sections::Shape::UnequalAngle { h, b, t, r } => Some((h.max(b), t, r)),
        _ => None,
    }
}

/// The leg of the member an end bolts onto directly (lapped, on either
/// face or nested; 2026-11-05): the bolts bear on it too.
#[derive(Debug, Clone, PartialEq)]
pub struct OntoLeg {
    /// The member's id.
    pub id: String,
    /// Its leg's thickness, m.
    pub thickness: f64,
    /// Its steel's ultimate strength, Pa.
    pub fu: Option<f64>,
}

/// The leg member `idx`'s `end` bolts onto, when it bolts onto a member
/// (given or worked out) whose thickness is known (its design data's,
/// else its angle's); only at an end with a connection, none for a
/// continuous end.
pub fn onto_leg(model: &Model, idx: usize, end: usize) -> Option<OntoLeg> {
    // Only at an end with a connection: a member without stays as before.
    let e = model.members[idx].design.ends[end].as_ref()?;
    if e.continuous.is_some() || e.kind.is_some_and(|k| k != ConnectionKind::Bolted) {
        return None;
    }
    let (Onto::Member(k), _) = onto(model, idx, end)? else {
        return None;
    };
    let o = &model.members[k];
    let s = &model.sections[o.section];
    let thickness = o.design.thickness.or(angle_legs(s).map(|l| l.1))?;
    Some(OntoLeg {
        id: o.id.clone(),
        thickness,
        fu: s.ultimate,
    })
}

/// The grades of the end's bolts and of the member's where both are known
/// and differ: the member's strengths are not the end's (2026-12-26).
fn other_grade(own: &EndBolts, member: Option<&Bolts>) -> Option<(Grade, Grade)> {
    let (a, b) = (own.grade?, member?.grade?);
    (a != b).then_some((a, b))
}

/// What is said of the strength of the end's bolts `own`, merged with the
/// `member`'s to `b`: not given and the member's for another grade (not
/// checked), or the member's taken for a bolt that may be another.
fn strength_note(own: &EndBolts, member: Option<&Bolts>, b: &Bolts) -> Option<String> {
    let m = member?;
    let shank = own.shear_capacity_shank.is_some() && own.threads_in_shear == Some(false);
    if let Some((end, theirs)) = other_grade(own, member) {
        let (end, theirs) = (end.name(), theirs.name());
        if (m.ultimate.is_some() || m.shear_capacity.is_some())
            && !shank
            && b.shear_capacity.is_none()
            && b.ultimate.is_none()
        {
            return Some(format!(
                "bolt shear not checked: the end's {end} bolts give no strength, and the member's \
                 is for {theirs} bolts — a weaker bolt carries less; name a library bolt that gives \
                 its strength, or set the member's bolt grade"
            ));
        }
        return (m.shear_capacity.is_some() && own.shear_capacity.is_none() && !shank).then(|| {
            format!(
                "the member's shear capacity is for {theirs} bolts: not taken for the end's {end}"
            )
        });
    }
    if own.ultimate.is_some() || own.shear_capacity.is_some() || shank || b.ultimate.is_none() {
        return None;
    }
    let size = (b.diameter - m.diameter).abs() >= 1e-9;
    let (end, theirs) = (b.diameter * 1e3, m.diameter * 1e3);
    match (own.grade, m.grade) {
        (None, _) if size => Some(format!(
            "strength and grade of the end's {end:.0} mm bolts not given: the strength of the \
             member's {theirs:.0} mm bolts taken (a weaker bolt carries less)"
        )),
        (Some(g), None) => Some(format!(
            "strength of the end's {} bolts not given: the member's taken, whose grade is not \
             given (a weaker bolt carries less)",
            g.name()
        )),
        _ => None,
    }
}

/// The end's bolts `own` without a diameter (a bolt in no library): the
/// `member`'s with the smaller number of bolts and of shear planes of the
/// two (2026-12-26; before, with the member's numbers), without their
/// strengths where they are for another grade. A code's plugin checks the
/// end with the member's own numbers too, the weaker counts (fewer bolts
/// can carry more where the pattern is shorter); here every use of the
/// numbers is on the safe side with the smaller, but for a force per bolt
/// worked out from its shear planes ([`crate::bolt_rules::basis`]).
fn bolts_without_size(e: &EndDesign, own: &EndBolts, member: Option<Bolts>) -> Option<Bolts> {
    let mut b = member?;
    if own.count > 0 {
        b.count = b.count.min(own.count);
    }
    if let Some(planes) = own.shear_planes {
        b.shear_planes = b.shear_planes.min(planes);
    }
    if other_grade(own, member.as_ref()).is_some() {
        b.shear_capacity = None;
        b.ultimate = None;
        b.grade = own.grade;
    }
    if e.holes.is_some() {
        b.holes = e.holes;
    }
    Some(b)
}

/// What is said, not on the safe side, of an end at `joint` whose bolts
/// have no diameter (a bolt in no library): the bolt, the joint, what is
/// taken (2026-12-26, the words of the bundled codes' plugins). None: an
/// end that gives a diameter or no bolts, or is no bolted one.
pub fn missing_bolt(d: &MemberDesign, end: Option<&EndDesign>, joint: &str) -> Option<String> {
    let e = end.filter(|e| e.continuous.is_none())?;
    let own = e.bolts.filter(|b| b.diameter.is_none())?;
    let which = match &e.bolt {
        Some(b) => format!("bolt {b} at {joint} is in no bolt library"),
        None => format!("the bolts at {joint} have no diameter"),
    };
    let give = "add it to a bolt library, or give the end's `diameter`";
    Some(match d.bolts {
        Some(b) => format!(
            "{which}: its size and strength not checked, the member's {:.0} mm bolts taken for \
             it{} — a smaller or weaker bolt carries less; {give}",
            b.diameter * 1e3,
            if own.count > 0 && own.count != b.count {
                format!(
                    " with the smaller number of the two ({} at this end, {} in the member's data)",
                    own.count, b.count
                )
            } else {
                String::new()
            }
        ),
        None => format!(
            "{which} and the member's data gives no bolts: this connection not checked; {give}"
        ),
    })
}

/// The bolts at one end (moved from the core's ASCE 10-97 code,
/// 2026-11-18: the joints' data merged, read by the plate checks and the
/// bolt tools whatever the code): what the end's connection gives over the
/// member's (a hole, shear capacity of the member's only for bolts of the
/// same diameter; its strengths not where both grades are known and
/// differ, 2026-12-26); with the library's shear capacity with the threads
/// out of the shear plane and whether the threads are in it.
pub fn end_bolts(
    d: &MemberDesign,
    end: Option<&EndDesign>,
    notes: &mut Vec<String>,
) -> Option<(Bolts, Option<f64>, Option<bool>)> {
    let layout = end.and_then(|e| e.holes);
    let member = d.bolts.map(|mut b| {
        if layout.is_some() {
            b.holes = layout;
        }
        (b, None, None)
    });
    let Some(e) = end else {
        return member;
    };
    if e.continuous.is_some() {
        notes.push("continuous through the joint: no connection to check".into());
        return None;
    }
    let Some(own) = e.bolts else {
        if let Some(k) = e.kind
            && k != ConnectionKind::Bolted
        {
            notes.push(format!(
                "{}: no bolts, the connection not checked",
                k.as_str()
            ));
            return None;
        }
        return member;
    };
    let Some(diameter) = own.diameter else {
        // The joint is not known here: [`missing_bolt`] names it.
        notes.extend(missing_bolt(d, end, "this end"));
        let b = bolts_without_size(e, &own, d.bolts)?;
        notes.extend(strength_note(&own, d.bolts.as_ref(), &b));
        return Some((b, None, None));
    };
    // The member's strengths, but not for bolts of another grade.
    let lent = d
        .bolts
        .filter(|_| other_grade(&own, d.bolts.as_ref()).is_none());
    let same = d.bolts.filter(|b| (b.diameter - diameter).abs() < 1e-9);
    let b = Bolts {
        diameter,
        hole: own.hole.or(same.and_then(|b| b.hole)),
        count: own.count,
        shear_planes: {
            let worked = e.planes.as_ref();
            if let (Some(g), Some((w, why))) = (own.shear_planes, worked)
                && g != *w
            {
                notes.push(format!("shear planes: {g} given ({w} worked out: {why})"));
            }
            // A splice's covers, and two planes the plies prove (two
            // plates, a plate in a built-up member's gap: O49 stage 1b),
            // count over the member's design data (they are the end's
            // own); a lap's one plane only where nothing else says (as
            // before: the member's, else 1). The member's differing from
            // the plies' proof: said.
            let proved = worked.filter(|w| proved_planes(e.onto.as_ref(), w.0));
            if let (None, Some((w, why)), Some(m)) = (own.shear_planes, proved, d.bolts)
                && m.shear_planes != *w
            {
                notes.push(format!(
                    "shear planes: {} in the member's design data, {w} worked out ({why}): the \
                     worked out taken",
                    m.shear_planes
                ));
            }
            own.shear_planes
                .or(proved.map(|w| w.0))
                .or(d.bolts.map(|b| b.shear_planes))
                .or(worked.map(|w| w.0))
                .unwrap_or(1)
        },
        shear_capacity: own.shear_capacity.or(lent
            .filter(|b| (b.diameter - diameter).abs() < 1e-9)
            .and_then(|b| b.shear_capacity)),
        ultimate: own.ultimate.or(lent.and_then(|b| b.ultimate)),
        holes: layout.or(d.bolts.and_then(|b| b.holes)),
        grade: own.grade.or(same.and_then(|b| b.grade)),
    };
    notes.extend(strength_note(&own, d.bolts.as_ref(), &b));
    Some((b, own.shear_capacity_shank, own.threads_in_shear))
}

/// The design shear capacity of one bolt at a member end, N (all its
/// shear planes: the end's bolts over the member's, a given capacity,
/// else ASCE 10-97 4.3.2's 0.62 f_ub on the root area), and the bolts'
/// diameter and count; none without bolts or a capacity. Since the third
/// round (2026-11-18) a design code's plugin works out its own bolt
/// capacity for the bolt tools' force basis (`bolt-distances-full`); this
/// one is left only for a plugin built without that export
/// (`bolt_rules::shear_without_plugin`), so that it answers as before.
pub fn bolt_shear_per_bolt(d: &MemberDesign, end: Option<&EndDesign>) -> Option<(f64, f64, u32)> {
    let (b, shank, threads_in) = end_bolts(d, end, &mut Vec::new())?;
    let gross = std::f64::consts::PI * b.diameter.powi(2) / 4.0;
    let out_given = threads_in == Some(false);
    let per_plane = match (shank.filter(|_| out_given), b.shear_capacity, b.ultimate) {
        (Some(v), _, _) => v,
        (None, Some(v), _) => v,
        (None, None, Some(fub)) => BOLT_SHEAR * fub * ROOT_AREA * gross,
        _ => return None,
    };
    Some((per_plane * f64::from(b.shear_planes), b.diameter, b.count))
}

#[cfg(test)]
#[path = "read_connections_tests.rs"]
mod read_connections_tests;
