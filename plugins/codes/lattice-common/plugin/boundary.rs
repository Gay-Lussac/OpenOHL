// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The plugin interface of a lattice structure code, the same for asce10
//! and sia263: the records of `member-check-full`, `joint-check` and
//! `pole-check` and their later interfaces read into the check's types and
//! its results back (WebAssembly only; the checks themselves are plain
//! Rust, tested natively).
//!
//! **One source, compiled in each plugin** (2026-12-25): the interface's
//! types are generated per plugin (each its own world), so this cannot be a
//! library's function; each plugin's `wasm.rs` takes this file in with
//! `#[path]` as its module `boundary` and gives, in its module `code`, what
//! is the code's own: `NAME`, `DESCRIPTION`, `NEEDS_FULL`, `SLENDERNESS`,
//! `LENGTHS_ASSUMED`, its `Capacity`, `parameters`,
//! `parameters_of_pulled_groups`, `parameters_template`,
//! `method_note`, `capacity`, `lengths`, `all_lengths`, `lengths_in_words`
//! and `pole_methods`. What a code exports besides (the bolts' distances, a
//! code's wind and snow values) is in its `wasm.rs`.

use std::collections::HashMap;

use super::code::{self, Capacity};
use super::{Plugin, exports};
use crate::bracing::{Bracing, Piece, Point, Restraint};
use crate::lengths::{self, Lengths};
use crate::model::{
    Analysis, Bolts, Condition, ConnectedLeg, DefaultBolt, EndBolts, EndConditions, EndDesign,
    Grade, Member, MemberClass, MemberDesign, MemberForces, MemberKind, Onto, OntoLeg, Section,
    Source, Supported,
};
use crate::{bends, check, groups, joints, memo, pole, poles};
use exports::ohl::plugin::joint_check::{CaseUsage as PartUsage, JointInput, Part, PartResult};
use exports::ohl::plugin::joint_check_bends as jbe;
use exports::ohl::plugin::joint_check_bends_eccentric as jbx;
use exports::ohl::plugin::joint_check_full as jfull;
use exports::ohl::plugin::joint_check_groups as jgr;
use exports::ohl::plugin::joint_check_groups_packing as jgk;
use exports::ohl::plugin::joint_check_groups_prying as jgp;
use exports::ohl::plugin::joint_check_groups_tension as jgt;
use exports::ohl::plugin::joint_check_moments as jmom;
use exports::ohl::plugin::joint_check_welds as jwe;
use exports::ohl::plugin::member_check_bracing as mb;
use exports::ohl::plugin::member_check_default_bolts as md;
use exports::ohl::plugin::member_check_full as full;
use exports::ohl::plugin::member_check_whole_lengths as mw;
use exports::ohl::plugin::member_limits as ml;
use exports::ohl::plugin::pole_check as pc;
use ohl_lattice_common::joints::cases_together;

/// Err unless `method` is this plugin's.
pub fn ours(method: &str) -> Result<(), String> {
    if method == code::NAME {
        Ok(())
    } else {
        Err(format!(
            "no method \"{method}\" (this plugin gives {})",
            code::NAME
        ))
    }
}

impl exports::ohl::plugin::member_check::Guest for Plugin {
    fn methods() -> Vec<exports::ohl::plugin::member_check::MethodInfo> {
        vec![exports::ohl::plugin::member_check::MethodInfo {
            name: code::NAME.into(),
            description: code::DESCRIPTION.into(),
        }]
    }

    fn check_members(
        method: String,
        _input: exports::ohl::plugin::member_check::CheckInput,
    ) -> Result<Vec<exports::ohl::plugin::member_check::MemberResult>, String> {
        ours(&method)?;
        Err(code::NEEDS_FULL.into())
    }
}

/// A profile's shape from its name and dimensions (none: not a library
/// profile, or a shape not known).
fn shape(name: &str, dims: &[(String, f64)]) -> Option<ohl_sections::Shape> {
    use ohl_sections::Shape as S;
    let d = |k: &str| dims.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
    Some(match name {
        "equal_angle" => S::EqualAngle {
            h: d("h")?,
            t: d("t")?,
            r: d("r")?,
        },
        "unequal_angle" => S::UnequalAngle {
            h: d("h")?,
            b: d("b")?,
            t: d("t")?,
            r: d("r")?,
        },
        "channel" => S::Channel {
            h: d("h")?,
            b: d("b")?,
            tw: d("tw")?,
            tf: d("tf")?,
            r: d("r")?,
        },
        "i_section" => S::ISection {
            h: d("h")?,
            b: d("b")?,
            tw: d("tw")?,
            tf: d("tf")?,
            r: d("r")?,
        },
        "rectangular_hollow" => S::RectangularHollow {
            h: d("h")?,
            b: d("b")?,
            t: d("t")?,
        },
        "circular_hollow" => S::CircularHollow {
            d: d("d")?,
            t: d("t")?,
        },
        "round_bar" => S::RoundBar { d: d("d")? },
        "polygonal_hollow" => S::PolygonalHollow {
            sides: d("sides")? as u32,
            d: d("d")?,
            t: d("t")?,
        },
        "general" => S::General {
            h: d("h")?,
            b: d("b")?,
        },
        "double_angle" => S::DoubleAngle {
            h: d("h")?,
            b: d("b")?,
            t: d("t")?,
            r: d("r")?,
            gap: d("gap")?,
        },
        "star_angle" => S::StarAngle {
            h: d("h")?,
            b: d("b")?,
            t: d("t")?,
            r: d("r")?,
            gap: d("gap")?,
        },
        "cross_angle" => S::CrossAngle {
            h: d("h")?,
            t: d("t")?,
            r: d("r")?,
            gap: d("gap")?,
        },
        "double_channel" => S::DoubleChannel {
            h: d("h")?,
            b: d("b")?,
            tw: d("tw")?,
            tf: d("tf")?,
            r: d("r")?,
            gap: d("gap")?,
        },
        _ => return None,
    })
}

/// The library's given values by name.
fn given(values: &[(String, f64)]) -> ohl_sections::Given {
    let mut g = ohl_sections::Given::default();
    for (k, v) in values {
        let v = Some(*v);
        match k.as_str() {
            "area" => g.area = v,
            "iy" => g.iy = v,
            "iz" => g.iz = v,
            "iu" => g.iu = v,
            "iv" => g.iv = v,
            "it" => g.it = v,
            "wel_y" => g.wel_y = v,
            "wel_z" => g.wel_z = v,
            "wpl_y" => g.wpl_y = v,
            "wpl_z" => g.wpl_z = v,
            "gyration_y" => g.gyration_y = v,
            "gyration_z" => g.gyration_z = v,
            "gyration_u" => g.gyration_u = v,
            "gyration_v" => g.gyration_v = v,
            "shear_area_y" => g.shear_area_y = v,
            "shear_area_z" => g.shear_area_z = v,
            _ => {}
        }
    }
    g
}

/// The properties as OpenOHL sent them (the values the check does not
/// read left at zero).
fn properties(p: &full::ProfileProperties) -> ohl_sections::Properties {
    ohl_sections::Properties {
        area: p.area,
        centroid: [p.centroid.0, p.centroid.1],
        width: 0.0,
        depth: 0.0,
        iy: p.iy,
        iz: p.iz,
        iyz: p.iyz,
        iu: p.iu,
        iv: p.iv,
        principal_angle: p.principal_angle,
        it: p.it,
        shear_centre: p.shear_centre.map(|c| [c.0, c.1]),
        warping: p.warping,
        wel_y: p.wel_y,
        wel_z: p.wel_z,
        wel_u: p.wel_u,
        wel_v: p.wel_v,
        wpl_y: p.wpl_y,
        wpl_z: p.wpl_z,
        gyration_y: 0.0,
        gyration_z: 0.0,
        gyration_u: 0.0,
        gyration_v: 0.0,
        shear_area_y: None,
        shear_area_z: None,
    }
}

fn section(s: &full::Section) -> Section {
    let profile = shape(&s.shape, &s.dimensions).map(|shape| ohl_sections::Section {
        id: s.id.clone(),
        name: String::new(),
        description: String::new(),
        shape,
        material: None,
        given: given(&s.given),
    });
    Section {
        area: s.area,
        iy: s.iy,
        iz: s.iz,
        j: s.j,
        i_min: s.iv,
        wy: s.wy,
        wz: s.wz,
        e: s.e,
        g: s.g,
        yield_strength: s.fy,
        ultimate: s.fu,
        tension: s.tension,
        compression: s.compression,
        moment_y: s.moment_y,
        moment_z: s.moment_z,
        properties: profile.as_ref().and(s.properties.as_ref().map(properties)),
        profile,
    }
}

fn condition(c: &full::Condition) -> Condition {
    Condition {
        value: c.value,
        source: Source::parse(&c.source),
        why: (!c.why.is_empty()).then(|| c.why.clone()),
    }
}

fn end_design(c: &full::EndConnection) -> EndDesign {
    EndDesign {
        kind: (!c.kind.is_empty()).then(|| c.kind.clone()),
        onto: match c.onto.as_str() {
            "member" => Some(Onto::Member),
            "plate" => Some(Onto::Plate),
            "splice" => Some(Onto::Splice),
            "other" => Some(Onto::Other),
            _ => None,
        },
        onto_thickness: c.onto_thickness,
        leg: ConnectedLeg::parse(&c.leg),
        bolts: c.bolts.as_ref().map(|b| EndBolts {
            count: b.count,
            diameter: b.diameter,
            hole: b.hole,
            shear_planes: b.shear_planes,
            shear_capacity: b.shear_capacity,
            shear_capacity_shank: b.shear_capacity_shank,
            ultimate: b.ultimate,
            threads_in_shear: b.threads_in_shear,
            grade: Grade::parse(&b.grade),
        }),
        holes: c.holes,
        gauges: c.gauges.clone(),
        edge_distance: c.edge_distance,
        end_distance: c.end_distance,
        pitch: c.pitch,
        planes: c.planes.map(|p| (p, c.planes_why.clone())),
        continuous: c.continuous,
        bolt: c
            .bolts
            .as_ref()
            .map(|b| b.bolt.clone())
            .filter(|b| !b.is_empty()),
        notes: c.notes.clone(),
    }
}

/// A member of the interface as the check reads it.
pub fn member(m: &full::Member) -> Member {
    let end = |k: usize| m.ends.get(k);
    let cond = |k: usize, f: fn(&full::MemberEnd) -> &full::Condition| {
        end(k).map_or(
            Condition {
                value: None,
                source: Source::Assumed,
                why: None,
            },
            |e| condition(f(e)),
        )
    };
    let ratios = <[f64; 3]>::try_from(m.length_ratios.as_slice()).ok();
    Member {
        id: m.id.clone(),
        kind: match m.kind.as_str() {
            "frame" => MemberKind::Frame,
            "cable" => MemberKind::Cable,
            "tension" => MemberKind::Tension,
            _ => MemberKind::Truss,
        },
        frame: m.frame,
        design: MemberDesign {
            class: MemberClass::parse(&m.class),
            length_ratios: ratios,
            width_thickness: m.width_thickness,
            thickness: m.thickness,
            plies: m.plies,
            connected_leg: ConnectedLeg::parse(&m.connected_leg),
            bolts: m.bolts.as_ref().map(|b| Bolts {
                diameter: b.diameter,
                hole: b.hole,
                count: b.count,
                shear_planes: b.shear_planes,
                shear_capacity: b.shear_capacity,
                ultimate: b.ultimate,
                holes: b.holes,
                grade: Grade::parse(&b.grade),
            }),
            edge_distance: m.edge_distance,
            end_distance: m.end_distance,
            spacing: m.spacing,
            ends: [0, 1].map(|k| end(k).and_then(|e| e.connection.as_ref()).map(end_design)),
            default_bolt: None,
        },
        section: section(&m.section),
        length: m.length,
        k: m.k,
        lk: m.lk,
        lk_from_cut: false,
        capacity_tension: m.capacity_tension,
        capacity_compression: m.capacity_compression,
        joints: [0, 1].map(|k| end(k).map_or(String::new(), |e| e.joint.clone())),
        conditions: EndConditions {
            eccentric: [cond(0, |e| &e.eccentric), cond(1, |e| &e.eccentric)],
            restrained: [cond(0, |e| &e.restrained), cond(1, |e| &e.restrained)],
            connected: [0, 1].map(|k| end(k).is_some_and(|e| e.connection.is_some())),
        },
        onto: [0, 1].map(|k| {
            end(k)
                .and_then(|e| e.connection.as_ref())
                .and_then(|c| c.onto_leg.as_ref())
                .map(|o| OntoLeg {
                    id: o.member.clone(),
                    thickness: o.thickness,
                    fu: o.fu,
                })
        }),
    }
}

/// A member's forces in one case.
fn forces(f: &full::CaseForces) -> MemberForces {
    let three = |v: &[f64]| <[f64; 3]>::try_from(v).unwrap_or([0.0; 3]);
    MemberForces {
        axial: f.axial,
        end_forces: <[f64; 12]>::try_from(f.end_forces.as_slice()).unwrap_or([0.0; 12]),
        slack: f.slack,
        bowed: f.bowed,
        length: f.length,
        span_load: three(&f.span_load),
        lumped_load: three(&f.lumped_load),
    }
}

/// The member's capacities by name (those that are positive numbers).
fn capacities(c: &Capacity) -> Vec<full::Capacity> {
    let slenderness = c.kl_r.map(|l| (l, code::SLENDERNESS.to_owned()));
    [
        ("tension", &c.tension),
        ("compression", &c.compression),
        ("slenderness", &slenderness),
    ]
    .into_iter()
    .filter_map(|(name, v)| {
        let (value, governs) = v.as_ref()?;
        (value.is_finite() && *value >= 0.0).then(|| full::Capacity {
            name: name.into(),
            value: *value,
            governs: governs.clone(),
        })
    })
    .collect()
}

/// What braces a member, as the check reads it.
fn bracing_of(b: &mb::MemberBracing) -> Bracing {
    Bracing {
        run: b
            .run
            .iter()
            .map(|p| Piece {
                member: p.member.clone(),
                start: p.start,
                end: p.end,
                forward: p.forward,
            })
            .collect(),
        length: b.length,
        points: b
            .points
            .iter()
            .map(|p| Point {
                at: p.at,
                joint: p.joint.clone(),
                support: p.support,
                restraints: p
                    .restraints
                    .iter()
                    .map(|r| Restraint {
                        member: r.member.clone(),
                        direction: [r.direction.0, r.direction.1],
                        through: r.through,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The check of every member of `input` (the parameters already set),
/// with what braces each (`bracing`, `member-check-bracing`; none: the
/// members' own lengths or assumed, as before). `whole`: the members whose
/// `lk` is that of the member they were cut from, not one given
/// (`member-check-whole-lengths`).
pub fn check_all(
    input: &full::FullInput,
    bracing: Option<&[mb::MemberBracing]>,
    defaults: &[md::DefaultBolt],
    whole: &[String],
) -> Vec<full::MemberResult> {
    let analysis = Analysis {
        single_angle_moments: input.single_angle_moments,
        no_compression: input.tension_compression == "none",
        redundant_force: input.redundant_share,
    };
    // OpenOHL's default bolt of each member without bolts in its data
    // (`member-check-default-bolts`, 2026-11-26), by member.
    let defaults: HashMap<&str, &md::DefaultBolt> =
        defaults.iter().map(|d| (d.member.as_str(), d)).collect();
    let members: Vec<Member> = input
        .members
        .iter()
        .map(|w| {
            let mut m = member(w);
            m.lk_from_cut = whole.contains(&w.id);
            m.design.default_bolt = defaults.get(w.id.as_str()).map(|d| DefaultBolt {
                diameter: d.diameter.filter(|x| x.is_finite() && *x > 0.0),
                hole: d.hole.filter(|x| x.is_finite() && *x > 0.0),
                why: d.why.clone(),
            });
            m
        })
        .collect();
    let braced: Option<HashMap<String, Bracing>> = bracing.map(|b| {
        b.iter()
            .map(|x| (x.member.clone(), bracing_of(x)))
            .collect()
    });
    let lengths = braced.as_ref().map(|b| Lengths::new(&members, b));
    // Each case's axial forces by member (a crossing's other diagonal).
    let axial: Vec<HashMap<String, f64>> = match &lengths {
        Some(_) => (0..input.cases.len())
            .map(|n| {
                input
                    .members
                    .iter()
                    .filter_map(|w| {
                        w.forces
                            .iter()
                            .find(|f| f.load_case as usize == n)
                            .map(|f| (w.id.clone(), f.axial))
                    })
                    .collect()
            })
            .collect(),
        None => Vec::new(),
    };
    input
        .members
        .iter()
        .zip(&members)
        .map(|(w, m)| {
            let m = m.clone();
            // Its capacities as the solve's cap took them (its crossing
            // partner not taken as bracing it).
            let partner = (!w.crossing.is_empty()).then_some(false);
            let plain = lengths
                .as_ref()
                .and_then(|l| code::lengths(l, &m, None, 1.0));
            let c = code::capacity(&m, partner, plain.as_ref());
            let mut notes = Vec::new();
            let all = lengths.as_ref().and_then(|l| code::all_lengths(l, &m));
            match (&lengths, &plain, &all) {
                (_, Some(x), _) => notes.push(format!(
                    "buckling lengths worked out from the bracing: {}",
                    code::lengths_in_words(x, &m)
                )),
                (_, None, Some(x)) => notes.push(format!(
                    "buckling lengths worked out from the bracing: its own length between its \
                     joints about every axis, as before ({})",
                    code::lengths_in_words(x, &m)
                )),
                (Some(_), None, None) if lengths::given(&m) => {
                    notes.push("buckling lengths given (not worked out from the bracing)".into())
                }
                (Some(_), None, None) => notes.push(format!(
                    "buckling lengths assumed: no bracing found ({})",
                    code::LENGTHS_ASSUMED
                )),
                (None, _, _) => {}
            }
            notes.extend(c.compression_assumed.iter().cloned());
            for a in &c.tension_assumed {
                if !notes.contains(a) {
                    notes.push(a.clone());
                }
            }
            notes.extend(c.joints.iter().map(|j| format!("joints: {j}")));
            notes.extend(c.limit.iter().map(|l| format!("limit: {l}")));
            let cases: Vec<full::CaseResult> = w
                .forces
                .iter()
                .filter_map(|f| {
                    let strength = input.cases.get(f.load_case as usize)?.strength;
                    let supported = match (&f.braced, f.braced_why.is_empty()) {
                        (Some(b), _) => Some(Ok(Supported {
                            member: b.member.clone(),
                            joint: b.joint.clone(),
                            force: b.force,
                            via_redundant: b.via_redundant,
                        })),
                        (None, false) => Some(Err(f.braced_why.clone())),
                        (None, true) => None,
                    };
                    let worked = lengths.as_ref().and_then(|l| {
                        code::lengths(l, &m, axial.get(f.load_case as usize), strength)
                    });
                    let u = check::member_usage(
                        &analysis,
                        &m,
                        &forces(f),
                        f.partner_axial,
                        f.kept_active,
                        strength,
                        supported,
                        worked.as_ref(),
                    );
                    Some(full::CaseResult {
                        load_case: f.load_case,
                        usage: u.usage,
                        check: u.governs,
                    })
                })
                .collect();
            let worst = cases
                .iter()
                .filter(|c| c.usage.is_some())
                .max_by(|a, b| check::usage_order(a.usage.unwrap_or(0.0), b.usage.unwrap_or(0.0)))
                .map(|c| c.check.clone());
            let governs = worst.unwrap_or_else(|| {
                c.compression
                    .as_ref()
                    .map(|x| format!("compression {}", x.1))
                    .unwrap_or_default()
            });
            full::MemberResult {
                id: w.id.clone(),
                capacities: capacities(&c),
                cases,
                governs,
                notes,
                not_safe: None,
            }
        })
        .collect()
}

/// `f`'s results with the parameters of `input` set, what is worked out
/// once kept while it runs.
fn with_parameters<T>(
    method: &str,
    input: &full::FullInput,
    f: impl FnOnce() -> T,
) -> Result<T, String> {
    ours(method)?;
    code::parameters(&input.parameters)?;
    memo::start();
    let results = f();
    memo::stop();
    Ok(results)
}

/// Every member of `input` checked by [`check_all`].
fn members_checked(
    method: &str,
    input: &full::FullInput,
    bracing: Option<&[mb::MemberBracing]>,
    defaults: &[md::DefaultBolt],
    whole: &[String],
) -> Result<full::FullOutput, String> {
    let results = with_parameters(method, input, || check_all(input, bracing, defaults, whole))?;
    Ok(full::FullOutput {
        method_note: code::method_note(),
        results,
    })
}

impl full::Guest for Plugin {
    fn parameters_template(method: String) -> Option<String> {
        ours(&method)
            .ok()
            .and_then(|()| code::parameters_template())
    }

    fn check_members_full(
        method: String,
        input: full::FullInput,
    ) -> Result<full::FullOutput, String> {
        members_checked(&method, &input, None, &[], &[])
    }
}

impl mb::Guest for Plugin {
    fn check_members_bracing(
        method: String,
        input: full::FullInput,
        bracing: Vec<mb::MemberBracing>,
    ) -> Result<full::FullOutput, String> {
        members_checked(&method, &input, Some(&bracing), &[], &[])
    }
}

impl md::Guest for Plugin {
    fn check_members_default_bolts(
        method: String,
        input: full::FullInput,
        bracing: Vec<mb::MemberBracing>,
        defaults: Vec<md::DefaultBolt>,
    ) -> Result<full::FullOutput, String> {
        members_checked(&method, &input, Some(&bracing), &defaults, &[])
    }
}

/// The limits of `member-limits`; `whole`: as [`check_all`].
fn limits_all(
    method: String,
    input: full::FullInput,
    bracing: Vec<mb::MemberBracing>,
    whole: &[String],
) -> Result<Vec<ml::MemberLimit>, String> {
    with_parameters(&method, &input, || {
        let members: Vec<Member> = input
            .members
            .iter()
            .map(|w| Member {
                lk_from_cut: whole.contains(&w.id),
                ..member(w)
            })
            .collect();
        let braced: HashMap<String, Bracing> = bracing
            .iter()
            .map(|x| (x.member.clone(), bracing_of(x)))
            .collect();
        let lengths = Lengths::new(&members, &braced);
        let mut out = Vec::new();
        for (w, m) in input.members.iter().zip(&members) {
            // Its crossing partner not bracing it: the longer length.
            let partner = (!w.crossing.is_empty()).then_some(false);
            let plain = code::lengths(&lengths, m, None, 1.0);
            let c = code::capacity(m, partner, plain.as_ref());
            out.extend(
                crate::limits::member_limits(m, &c)
                    .into_iter()
                    .map(|l| ml::MemberLimit {
                        member: w.id.clone(),
                        name: l.name,
                        value: l.value,
                        maximum: l.maximum,
                        minimum: l.minimum,
                        compression: l.compression,
                        clause: l.clause,
                    }),
            );
        }
        out
    })
}

impl ml::Guest for Plugin {
    fn member_limits(
        method: String,
        input: full::FullInput,
        bracing: Vec<mb::MemberBracing>,
    ) -> Result<Vec<ml::MemberLimit>, String> {
        limits_all(method, input, bracing, &[])
    }
}

impl mw::Guest for Plugin {
    fn check_members_whole_lengths(
        method: String,
        input: full::FullInput,
        bracing: Vec<mb::MemberBracing>,
        defaults: Vec<md::DefaultBolt>,
        whole: Vec<String>,
    ) -> Result<full::FullOutput, String> {
        members_checked(&method, &input, Some(&bracing), &defaults, &whole)
    }

    fn member_limits_whole_lengths(
        method: String,
        input: full::FullInput,
        bracing: Vec<mb::MemberBracing>,
        whole: Vec<String>,
    ) -> Result<Vec<ml::MemberLimit>, String> {
        limits_all(method, input, bracing, &whole)
    }
}

/// A weld of an interface's records as the check takes it (the same record,
/// each interface with its own type).
macro_rules! weld_of {
    ($w:expr) => {{
        let w = $w;
        joints::WeldInput {
            kind: if w.kind == "full_penetration" {
                joints::WeldKind::FullPenetration
            } else {
                joints::WeldKind::Fillet
            },
            size: w.throat,
            length: w.length,
            length_given: w.length_given,
            angle: w.angle,
            fy: w.fy,
            thickness: [
                w.thicknesses.first().copied().unwrap_or(0.0),
                w.thicknesses.get(1).copied().unwrap_or(0.0),
            ],
        }
    }};
}

/// One joint part's checks under force `n` with what else acts on it
/// (`x`) and its plate's free length in compression (`free`).
fn part_checked(p: &Part, n: f64, x: &joints::Extra, free: Option<f64>) -> Option<joints::Checked> {
    match p.kind.as_str() {
        "bolts" => {
            let (b, s) = (p.bolts.as_ref()?, p.steel.as_ref()?);
            let g = joints::BoltGroup {
                count: b.count,
                diameter: b.diameter,
                hole: b.hole,
                bolt_ultimate: b.bolt_ultimate,
                lines: b.lines,
                per_line: b.per_line,
                pitch: b.pitch,
                span: b.span,
                end: [b.end_tension, b.end_compression],
                edge: b.edge,
                width: b.width,
                width_words: b.width_note.clone(),
            };
            let steel = joints::PlateSteel {
                thickness: s.thickness,
                fy: s.fy,
                fu: s.fu,
            };
            Some(joints::bolted_with(&g, &steel, n, x, free))
        }
        "weld" => {
            let w = p.weld.as_ref()?;
            let input = weld_of!(w);
            Some(joints::weld_with(&input, n, x))
        }
        _ => None,
    }
}

/// Every part of `input` checked (the parameters already set): one
/// result per part it checks.
fn joint_results(input: &JointInput) -> Vec<PartResult> {
    joint_results_with(input, &[])
}

/// What acts on one part beside its force, per load case, and its
/// plate's free length in compression (`joint-check-moments`).
type PartExtra = (Vec<joints::Extra>, Option<f64>);

/// [`joint_results`] with what acts on each part beside its force
/// (`extra`, by the part's place in `input`; none: nothing).
fn joint_results_with(input: &JointInput, extra: &[PartExtra]) -> Vec<PartResult> {
    input
        .parts
        .iter()
        .enumerate()
        .filter_map(|(k, p)| {
            let none = (Vec::new(), None);
            let (xs, free) = extra.get(k).unwrap_or(&none);
            let checked = (0..input.cases.len())
                .map(|n| {
                    let force = p.forces.get(n).copied().unwrap_or(0.0);
                    let x = xs.get(n).copied().unwrap_or_default();
                    part_checked(p, force, &x, *free)
                })
                .collect::<Option<Vec<_>>>()?;
            let r = cases_together(&checked, input.cases.iter().map(|c| c.strength));
            Some(PartResult {
                id: p.id,
                usages: r
                    .usages
                    .into_iter()
                    .enumerate()
                    .filter_map(|(n, u)| {
                        u.map(|(usage, check)| PartUsage {
                            load_case: n as u32,
                            usage,
                            check,
                        })
                    })
                    .collect(),
                governs: r.governs,
                notes: r.notes,
                not_safe: (!r.not_safe.is_empty()).then(|| r.not_safe.join("; ")),
            })
        })
        .collect()
}

impl exports::ohl::plugin::joint_check::Guest for Plugin {
    fn check_joints(method: String, input: JointInput) -> Result<Vec<PartResult>, String> {
        ours(&method)?;
        // The structure's parameter file comes with `joint-check-full`
        // (OpenOHL calls that one): here, an OpenOHL without it, the
        // standard's values.
        code::parameters("")?;
        Ok(joint_results(&input))
    }
}

/// The joints' input of a later interface as `joint-check`'s (the same
/// records, each interface with its own types).
macro_rules! plain_input {
    ($i:expr) => {{
        use super::exports::ohl::plugin::joint_check as j;
        let i = $i;
        JointInput {
            structure: i.structure.clone(),
            cases: i
                .cases
                .iter()
                .map(|c| j::LoadCase {
                    name: c.name.clone(),
                    strength: c.strength,
                })
                .collect(),
            parts: i
                .parts
                .iter()
                .map(|p| Part {
                    id: p.id,
                    joint: p.joint.clone(),
                    plate: p.plate.clone(),
                    kind: p.kind.clone(),
                    other: p.other.clone(),
                    bolts: p.bolts.as_ref().map(|b| j::BoltGroup {
                        count: b.count,
                        diameter: b.diameter,
                        hole: b.hole,
                        bolt_ultimate: b.bolt_ultimate,
                        lines: b.lines,
                        per_line: b.per_line,
                        pitch: b.pitch,
                        span: b.span,
                        end_tension: b.end_tension,
                        end_compression: b.end_compression,
                        edge: b.edge,
                        width: b.width,
                        width_note: b.width_note.clone(),
                    }),
                    steel: p.steel.map(|s| j::PlateSteel {
                        thickness: s.thickness,
                        fy: s.fy,
                        fu: s.fu,
                    }),
                    weld: p.weld.as_ref().map(|w| j::Weld {
                        kind: w.kind.clone(),
                        throat: w.throat,
                        length: w.length,
                        length_given: w.length_given,
                        angle: w.angle,
                        fy: w.fy,
                        thicknesses: w.thicknesses.clone(),
                    }),
                    forces: p.forces.clone(),
                    notes: p.notes.clone(),
                })
                .collect(),
        }
    }};
}

/// The parts' results in the types of a later interface (`$to`).
macro_rules! part_results {
    ($to:ident, $results:expr) => {
        $results
            .into_iter()
            .map(|r| $to::PartResult {
                id: r.id,
                usages: r
                    .usages
                    .into_iter()
                    .map(|u| $to::CaseUsage {
                        load_case: u.load_case,
                        usage: u.usage,
                        check: u.check,
                    })
                    .collect(),
                governs: r.governs,
                notes: r.notes,
                not_safe: r.not_safe,
            })
            .collect()
    };
}

impl jfull::Guest for Plugin {
    fn check_joints_full(
        method: String,
        input: jfull::JointInput,
    ) -> Result<Vec<jfull::PartResult>, String> {
        ours(&method)?;
        code::parameters(&input.parameters)?;
        Ok(part_results!(jfull, joint_results(&plain_input!(&input))))
    }
}

/// What else acts on each part of a `joint-check-moments` input, and its
/// plate's free length.
fn moments_of(i: &jmom::JointInput) -> Vec<PartExtra> {
    i.parts
        .iter()
        .map(|p| {
            (
                p.moments
                    .iter()
                    .map(|m| joints::Extra {
                        shear: m.shear.abs(),
                        in_plane: m.in_plane.abs(),
                        out_of_plane: m.out_of_plane.abs(),
                        normal: m.normal.abs(),
                    })
                    .collect(),
                p.free_length,
            )
        })
        .collect()
}

impl jmom::Guest for Plugin {
    fn check_joints_moments(
        method: String,
        input: jmom::JointInput,
    ) -> Result<Vec<jmom::PartResult>, String> {
        ours(&method)?;
        code::parameters(&input.parameters)?;
        Ok(part_results!(
            jmom,
            joint_results_with(&plain_input!(&input), &moments_of(&input))
        ))
    }
}

/// A `joint-check-groups` group as [`groups::Group`] takes it.
fn group_of(g: &jgr::Group) -> groups::Group {
    groups::Group {
        plies: g
            .plies
            .iter()
            .map(|p| groups::Ply {
                part: p.part.clone(),
                member: p.kind == "member",
                thickness: p.thickness,
                fy: p.fy,
                fu: p.fu,
                redundant: p.redundant,
                known: p.known,
            })
            .collect(),
        bolts: g
            .bolts
            .iter()
            .map(|b| groups::Bolt {
                diameter: b.diameter,
                hole: b.hole,
                ultimate: b.bolt_ultimate,
                shear_capacity: b.shear_capacity,
                shank: b.shear_capacity_shank,
                threads_in: b.threads_in_shear,
                grade: b.grade.clone(),
                planes: b.planes,
                carries: b.carries.clone(),
                at: [b.at.0, b.at.1],
            })
            .collect(),
        loads: g
            .loads
            .iter()
            .map(|c| {
                c.iter()
                    .map(|l| groups::Load {
                        force: l.force,
                        ends: l.ends.clone(),
                        sides: l.sides.clone(),
                        ahead: l.ahead.clone(),
                    })
                    .collect()
            })
            .collect(),
        packings: None,
    }
}

/// Every group of `input` checked, with the pull on its bolts (`tension`,
/// by group; none: none) and the packings in their grips (`packings`; none:
/// not sent), the parameters already read.
fn groups_checked(
    input: &jgr::GroupInput,
    tension: impl Fn(u32) -> Option<groups::GroupTension>,
    packings: Option<&[jgk::GroupPacking]>,
) -> Vec<jgr::GroupResult> {
    let strengths: Vec<f64> = input.cases.iter().map(|c| c.strength).collect();
    input
        .groups
        .iter()
        .map(|g| {
            let mut x = group_of(g);
            // A group left out: its packings not known; an empty list: none
            // known for its bolts.
            x.packings = packings.map(|p| match p.iter().find(|k| k.id == g.id) {
                Some(k) if !k.packings.is_empty() => k.packings.clone(),
                _ => vec![None; g.bolts.len()],
            });
            let r = groups::check_group(&x, &strengths, tension(g.id).as_ref());
            result_of(g.id, r)
        })
        .collect()
}

impl jgr::Guest for Plugin {
    fn check_joint_groups(
        method: String,
        input: jgr::GroupInput,
    ) -> Result<Vec<jgr::GroupResult>, String> {
        ours(&method)?;
        code::parameters(&input.parameters)?;
        Ok(groups_checked(&input, |_| None, None))
    }
}

impl jgt::Guest for Plugin {
    fn check_joint_groups_tension(
        method: String,
        input: jgr::GroupInput,
        tension: Vec<jgt::GroupTension>,
    ) -> Result<Vec<jgr::GroupResult>, String> {
        ours(&method)?;
        code::parameters_of_pulled_groups(&input.parameters)?;
        let of = |id| tension.iter().find(|t| t.id == id).map(tension_of);
        Ok(groups_checked(&input, of, None))
    }
}

impl jgp::Guest for Plugin {
    fn check_joint_groups_prying(
        method: String,
        input: jgr::GroupInput,
        tension: Vec<jgp::GroupPrying>,
    ) -> Result<Vec<jgr::GroupResult>, String> {
        ours(&method)?;
        code::parameters_of_pulled_groups(&input.parameters)?;
        let of = |id| tension.iter().find(|t| t.id == id).map(prying_of);
        Ok(groups_checked(&input, of, None))
    }
}

impl jgk::Guest for Plugin {
    /// As `check-joint-groups-prying`, each bolt with the packings in its
    /// grip (O49 stage 1c, 2026-11-27).
    fn check_joint_groups_packing(
        method: String,
        input: jgr::GroupInput,
        tension: Vec<jgp::GroupPrying>,
        packings: Vec<jgk::GroupPacking>,
    ) -> Result<Vec<jgr::GroupResult>, String> {
        ours(&method)?;
        code::parameters(&input.parameters)?;
        let of = |id| tension.iter().find(|t| t.id == id).map(prying_of);
        Ok(groups_checked(&input, of, Some(&packings)))
    }
}

/// A flange or plate of the interface as [`groups::Tee`].
fn tee_of(x: &jgt::Tee) -> groups::Tee {
    groups::Tee {
        part: x.part.clone(),
        thickness: x.thickness,
        fy: x.fy,
        edge: x.edge,
        web: x.web,
        width: x.width,
    }
}

/// A `joint-check-groups-prying` group's tensions as
/// [`groups::GroupTension`] takes them: the plates too (2026-11-19).
fn prying_of(t: &jgp::GroupPrying) -> groups::GroupTension {
    groups::GroupTension {
        bolts: t
            .bolts
            .iter()
            .map(|b| groups::BoltTension {
                capacity: b.tension_capacity,
                tees: b.tees.iter().map(tee_of).collect(),
                plates: b.plates.iter().map(tee_of).collect(),
                unknown: b.unknown.clone(),
            })
            .collect(),
        loads: t.loads.clone(),
    }
}

/// A `joint-check-groups-tension` group's tensions as
/// [`groups::GroupTension`] takes them.
fn tension_of(t: &jgt::GroupTension) -> groups::GroupTension {
    groups::GroupTension {
        bolts: t
            .bolts
            .iter()
            .map(|b| groups::BoltTension {
                capacity: b.tension_capacity,
                tees: b.tees.iter().map(tee_of).collect(),
                plates: Vec::new(),
                unknown: b.unknown.clone(),
            })
            .collect(),
        loads: t.loads.clone(),
    }
}

/// A group's, bend's or weld's result as the interface gives it: per case
/// its usage and check (none: nothing checked in it).
fn result_of(id: u32, r: groups::GroupResult) -> jgr::GroupResult {
    jgr::GroupResult {
        id,
        usages: r
            .usages
            .into_iter()
            .enumerate()
            .filter_map(|(n, u)| {
                u.map(|(usage, check)| jgr::CaseUsage {
                    load_case: n as u32,
                    usage,
                    check,
                })
            })
            .collect(),
        governs: r.governs,
        notes: r.notes,
        not_safe: (!r.not_safe.is_empty()).then(|| r.not_safe.join("; ")),
    }
}

impl jbe::Guest for Plugin {
    fn check_bends(method: String, input: jbe::BendInput) -> Result<Vec<jgr::GroupResult>, String> {
        bends_checked(&method, &input, &[])
    }
}

impl jbx::Guest for Plugin {
    fn check_bends_eccentric(
        method: String,
        input: jbe::BendInput,
        eccentric: Vec<jbx::BendEccentric>,
    ) -> Result<Vec<jgr::GroupResult>, String> {
        bends_checked(&method, &input, &eccentric)
    }
}

/// The bends of `input`, the lap's eccentricity of each from `eccentric`
/// (a bend left out: none of its moment).
fn bends_checked(
    method: &str,
    input: &jbe::BendInput,
    eccentric: &[jbx::BendEccentric],
) -> Result<Vec<jgr::GroupResult>, String> {
    ours(method)?;
    code::parameters(&input.parameters)?;
    let strengths: Vec<f64> = input.cases.iter().map(|c| c.strength).collect();
    Ok(input
        .bends
        .iter()
        .map(|b| {
            let none = Vec::new();
            let ecc = eccentric
                .iter()
                .find(|e| e.id == b.id)
                .map_or(&none, |e| &e.moments);
            let r = bends::check_bend_eccentric(
                &bends::Bend {
                    part: b.part.clone(),
                    thickness: b.thickness,
                    fy: b.fy,
                    width: b.width,
                    inner_radius: b.inner_radius,
                    welded: b.welded,
                },
                &b.loads
                    .iter()
                    .map(|l| bends::BendLoad {
                        axial: l.axial,
                        shear: l.shear,
                        moment: l.moment,
                        moment_in_plane: l.moment_in_plane,
                    })
                    .collect::<Vec<_>>(),
                ecc,
                &strengths,
            );
            result_of(b.id, r)
        })
        .collect())
}

impl jwe::Guest for Plugin {
    fn check_welds(method: String, input: jwe::WeldInput) -> Result<Vec<jgr::GroupResult>, String> {
        ours(&method)?;
        code::parameters(&input.parameters)?;
        Ok(input
            .welds
            .iter()
            .map(|w| {
                let weld = weld_of!(w);
                let checked: Vec<joints::Checked> = (0..input.cases.len())
                    .map(|n| {
                        let l = w.loads.get(n).copied().unwrap_or(jwe::WeldLoad {
                            force: 0.0,
                            in_plane: 0.0,
                            out_of_plane: 0.0,
                        });
                        let x = joints::Extra {
                            in_plane: l.in_plane.abs(),
                            out_of_plane: l.out_of_plane.abs(),
                            ..joints::Extra::default()
                        };
                        joints::weld_sides(&weld, w.sides, l.force, &x)
                    })
                    .collect();
                let r = cases_together(&checked, input.cases.iter().map(|c| c.strength));
                result_of(w.id, r)
            })
            .collect())
    }
}

/// A pole as OpenOHL sends it.
fn pole_of(p: &pc::Pole) -> pole::Pole {
    pole::Pole {
        id: p.id.clone(),
        height: p.height,
        mid_diameter: p.mid_diameter,
        sides: p.sides,
        bend_radius: p.bend_radius,
        yield_strength: p.yield_strength,
        strength_class: p.strength_class.clone(),
        moisture_class: p.moisture_class,
        sections: p
            .sections
            .iter()
            .map(|s| pole::Section {
                height: s.height,
                diameter: s.diameter,
                wall: s.wall,
            })
            .collect(),
    }
}

/// A pole's load case as OpenOHL sends it.
fn pole_case(c: &pc::PoleCase) -> pole::Case {
    pole::Case {
        name: c.name.clone(),
        strength: c.strength,
        forces: c
            .forces
            .iter()
            .map(|f| pole::Forces {
                axial: f.axial,
                moment: f.moment,
                shear: f.shear,
                torsion: f.torsion,
            })
            .collect(),
    }
}

impl exports::ohl::plugin::layout_practice::Guest for Plugin {
    fn layout_practice(_method: String, _parameters: String) -> Result<Option<String>, String> {
        // None of its own: OpenOHL's default practice (as before the world
        // with this export, 2026-12-22).
        Ok(None)
    }
}

impl pc::Guest for Plugin {
    fn pole_methods() -> Vec<pc::PoleMethod> {
        code::pole_methods()
    }

    fn check_pole(method: String, input: pc::PoleInput) -> Result<Vec<pc::PoleResult>, String> {
        let cases: Vec<pole::Case> = input.cases.iter().map(pole_case).collect();
        let results = poles::check_pole(&method, &pole_of(&input.pole), &cases, &input.parameters)?;
        Ok(results
            .into_iter()
            .map(|r| pc::PoleResult {
                section: r.section as u32,
                usage: r.usage,
                capacity: r.capacity,
                check: r.check,
                basis: r.basis,
                not_safe: r.not_safe,
            })
            .collect())
    }
}
