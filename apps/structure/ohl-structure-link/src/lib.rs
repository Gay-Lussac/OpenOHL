// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where the structure application meets the core: the one crate that
//! depends on both. The application's crates (`ohl-structure-loads`, …)
//! take and give plain data; this crate turns the core's results into
//! that data and back.
//!
//! - [`line_values`]: the loads the line puts on a placed structure
//!   (`ohl_loads::structure_loads`) as [`LineValues`].
//! - [`fe_loads`]: one case of a [`LoadTable`] as the loads of the
//!   structure's finite-element model (`ohl_structures_fe`).
//! - [`structure_cases`]: the cases the line sends to the placed
//!   structures — its load case library, of which each placed structure
//!   takes the cases of its structure groups (decided 2026-11-15: the
//!   library cases only; the weather cases once sent unfactored are gone);
//!   [`structure_case_loads`] computes their loads.
//! - [`placed_values`], [`placed_values_with`]: the same with the placed structure's line, its
//!   type and the other places of the type, as the line-values file the
//!   line application hands to the structure application, each case
//!   marked with its source ([`CaseSource`]) and, per case, the wires at
//!   the structure that did not solve ([`missing_wires`]).
//! - [`analyse_cases`]: cases of a [`LoadTable`] solved on the
//!   structure's model, the results as plain data ([`CaseResult`]);
//!   [`analyse_structure`]: the same on an extension, with the pole
//!   check ([`StructureRun`]: what the results panel and the structure
//!   report show).
//! - [`SectionAreas`]: the members' areas from the section library, for
//!   the surface loads of the recipes
//!   ([`ohl_structure_loads::evaluate_with_areas`]); [`section_library`]
//!   reads it.
//! - [`string_volumes`]: the volumes on a structure's strings (their
//!   insulator assemblies' shapes) placed on its strings in still air, as
//!   triangles for OHL-Structure's view (the line's placement,
//!   `ohl_clearance::volumes`).
//! - [`export_structure`]: a level 3 structure with its section library
//!   and load table as plain data for the exports
//!   (`ohl-structure-export`: IFC, SAF, CSV).

#[cfg(test)]
mod apply_detail_tests;
mod bends;
#[cfg(test)]
mod bent_built_up_tests;
#[cfg(test)]
mod bent_plate_tests;
#[cfg(test)]
mod between_plate_tests;
pub mod bigger_members;
#[cfg(test)]
mod bigger_members_tests;
pub mod bolt_sizes;
pub use ohl_member_check::bolt_strengths;
#[cfg(test)]
mod bolt_strengths_tests;
mod both_faces;
#[cfg(test)]
mod both_faces_tests;
pub mod bring_along;
#[cfg(test)]
mod bring_along_tests;
#[cfg(test)]
mod built_up_holds_tests;
#[cfg(test)]
mod built_up_seat_tests;
mod clash;
#[cfg(test)]
mod clash_tests;
pub mod clip_joint;
#[cfg(test)]
mod clip_joint_tests;
pub mod crossing_bolt;
#[cfg(test)]
mod crossing_bolt_tests;
pub mod earlier_layout;
#[cfg(test)]
mod earlier_layout_tests;
pub mod eccentricities;
#[cfg(test)]
mod eccentricities_tests;
pub mod equipment;
mod export;
pub mod flange_turns;
#[cfg(test)]
mod flange_turns_tests;
pub mod foot_legs;
pub mod giving;
pub mod hand_rows;
#[cfg(test)]
mod hand_rows_tests;
pub mod in_line;
#[cfg(test)]
mod in_line_tests;
pub mod joint_classes;
#[cfg(test)]
mod joint_classes_tests;
pub mod joint_envelope;
#[cfg(test)]
mod joint_envelope_tests;
pub mod joint_fit;
pub mod joint_fixes;
mod joint_groups;
#[cfg(test)]
mod joint_groups_tests;
pub mod joint_kinds;
pub mod joint_kinds_near;
#[cfg(test)]
mod joint_kinds_tests;
mod joint_layout;
#[cfg(test)]
mod joint_layout_tests;
pub mod joint_order;
#[cfg(test)]
mod joint_order_tests;
pub mod joint_planes;
#[cfg(test)]
mod joint_planes_tests;
pub mod joint_review;
#[cfg(test)]
mod joint_review_tests;
mod joint_sheet;
pub mod joint_state;
#[cfg(test)]
mod joint_state_tests;
mod joints;
#[cfg(test)]
mod joints_tests;
#[cfg(test)]
mod kept_examples_tests;
#[cfg(test)]
mod lap_first_tests;
mod layout_run;
#[cfg(test)]
mod layout_run_tests;
pub mod left_reasons;
#[cfg(test)]
mod left_reasons_tests;
pub mod leg_roll;
#[cfg(test)]
mod leg_roll_tests;
pub mod leg_splices;
#[cfg(test)]
mod leg_splices_tests;
mod lent_bolts;
pub mod level_four;
#[cfg(test)]
mod level_near_tests;
#[cfg(test)]
mod level_plate_tests;
mod level_weighed;
pub mod line_cases;
pub mod line_file;
pub mod line_inputs;
pub mod line_kinds;
pub mod line_report;
pub mod line_run;
pub mod made_cases;
pub mod make_room;
pub mod many_placed;
mod memo;
#[cfg(test)]
mod memo_tests;
pub mod mirror_roll;
pub mod not_covered;
pub mod paste_arm;
pub mod paste_fit;
#[cfg(test)]
mod paste_fit_tests;
pub mod paste_part;
#[cfg(test)]
mod paste_part_tests;
#[cfg(test)]
mod pull_flat_tests;
pub use memo::set_threads as set_layout_threads;
pub use mirror_roll::make_symmetric;

/// The density a new ice load starts with in the structure application's
/// load case editor, kg/m³: the weather cases' glaze ice when none is
/// given ([`ohl_weather::GLAZE_ICE_DENSITY`]; help review question 36 —
/// before 2026-12-08, 1, so a case left at it carried almost no ice).
pub const ICE_START_DENSITY: f64 = ohl_weather::GLAZE_ICE_DENSITY;
pub mod loads_on;
mod member_solids;
#[cfg(test)]
mod member_solids_tests;
mod member_view;
pub mod not_whole;
mod notch;
pub mod nut_room;
mod orient;
#[cfg(test)]
mod orient_tests;
mod other_face;
#[cfg(test)]
mod other_face_tests;
pub mod outline_members;
#[cfg(test)]
mod outline_members_tests;
pub mod own_turns;
#[cfg(test)]
mod own_turns_tests;
pub mod placed_loads;
pub mod placed_run;
#[cfg(test)]
mod plane_hosts_tests;
pub mod plane_rolls;
#[cfg(test)]
mod plane_rolls_tests;
pub mod plate_by_checks;
#[cfg(test)]
mod plate_by_checks_tests;
mod plate_checks;
#[cfg(test)]
mod plate_checks_tests;
mod plate_frame;
pub mod practice;
#[cfg(test)]
mod practice_tests;
pub mod progress;
mod reduce;
/// The member check by a plugin: the core crate `ohl-member-check`
/// (shared with `ohl structures fe` and the line's structure check).
pub use ohl_member_check as plugin_check;
pub(crate) mod astride;
#[cfg(test)]
mod astride_face_tests;
#[cfg(test)]
mod astride_tests;
#[cfg(test)]
mod grown_clear_tests;
mod quantities;
mod run;
mod shape_wind;
pub mod shared_bolt;
#[cfg(test)]
mod shared_bolt_tests;
pub mod shared_hold;
#[cfg(test)]
mod shared_hold_tests;
pub mod sizing;
pub mod sizing_bolts;
#[cfg(test)]
mod sizing_tests;
pub mod solve;
pub mod solve_pass;
#[cfg(test)]
mod solve_pass_tests;
#[cfg(test)]
mod solve_tests;
#[cfg(test)]
mod stack_tests;
pub mod stands;
pub mod state;
pub mod strings_alone;
pub mod support_solves;
#[cfg(test)]
mod tilted_built_up_tests;
pub mod two_plates;
pub mod use_detail;
#[cfg(test)]
mod use_detail_tests;
mod volumes;
pub mod weighed_turns;
#[cfg(test)]
mod weighed_turns_tests;
mod welds;
pub mod whole_roll;
#[cfg(test)]
mod whole_roll_tests;
pub mod wire_ends;

/// A usage in percent; without limit (a member beyond a limit of the code,
/// a pole that buckles): `∞`; none: `–`. One over 100 % never reads 100 %.
pub fn percent(u: Option<f64>) -> String {
    match u {
        Some(u) if u.is_finite() => format!("{} %", ohl_document::limit::percent(u, 0)),
        Some(_) => "∞".into(),
        None => "–".into(),
    }
}

/// [`percent`] of a usage beside the sizer's `target`: one above it never reads
/// as the target either.
pub fn percent_beside(u: Option<f64>, target: f64) -> String {
    match u {
        Some(x) if x <= 1.0 && x > target * (1.0 + 1e-12) => {
            let t = Some(100.0 * target);
            format!("{} %", ohl_document::limit::shown(100.0 * x, t, 0))
        }
        _ => percent(u),
    }
}

/// The strength and moisture classes a wood pole may be of, as the timber
/// code's plugin gives them (asked once per run of the program); Err: it
/// gives none, and why.
pub fn wood_classes() -> Result<&'static plugin_check::pole::WoodClasses, &'static str> {
    static CLASSES: std::sync::OnceLock<Result<plugin_check::pole::WoodClasses, String>> =
        std::sync::OnceLock::new();
    CLASSES
        .get_or_init(plugin_check::pole::wood_classes)
        .as_ref()
        .map_err(String::as_str)
}

pub use clash::{BoltPiece, CLASH_TOLERANCE, Clash, ClashPart, clashes, convex_parts};
pub use export::{
    ExportBolt, ExportKind, ExportLoad, ExportLoadCase, ExportMaterial, ExportMember, ExportNode,
    ExportPlate, ExportSection, ExportStructure, LoadPlace, export_joints, export_structure,
    member_axes,
};
pub use in_line::{InLine, in_line_pieces};
pub use joint_groups::{DOES_NOT_FIT, DOES_NOT_FIT_ASSUMED};
pub use joint_layout::{
    BEND_BY_CHECKS, BEND_RADIUS_RATIO, BEND_SMALL_MAX, BENT_BACK_STEP, BendPlan, BoltArea,
    CUT_TRIES, END_IN_LINE, END_IN_LINE_BEFORE, EdgeRule, EndPlan, GAP_START, HoldPlan, Join,
    JoinKind, JointPlan, LAP_BOLTS_MAX, LAPPED, LEVEL_NEAR_OFF, LEVEL_PLATE_FROM, LEVEL_SIDE_MAX,
    LayoutSettings, NODE_LIMIT, NOT_HELD_PLAN, NOT_PULLED_LINE, NOT_PULLED_WHY, Onto, OwnPlane,
    PLATE_BACK, PLATE_FREE_RATIO, PLATE_LEAST_START, PLATE_LEVEL_OFF, PLATE_STOCK_START,
    PULL_BACK_START, PULL_FLAT_BOLTS, PULL_FLAT_LINE, PULL_FLAT_START, PULLED_FLAT, PlateBack,
    PlatePlan, RAISED_BY_BOUND, RAISED_BY_CHECKS, RANGE_PRECISION, RangeSearch, Reach, SHARED,
    SHARED_NOT, SHIFT_LIMIT_START, SPLICE_UNKNOWN, STACKED, STACKED_NOT, TILT_MAX, bend_radius,
    flat_turns, hand_cut_floor, hosts_to_name, hosts_to_name_by, joins_of, mm_text, plan_joint,
    plan_joint_except, plan_joint_with, splice_unknown, weld_throat,
};
pub use joint_order::{JointOrder, Zone, joint_order};
pub use joint_sheet::{
    FaceView, LineKind, Mark, face_axes, face_pdf, face_sheet, face_svg, face_view, faces_of, reach,
};
pub use joints::{
    Angle, Arrival, BOLT_DRAWN, BendDetail, BoltPart, BoltSet, Completeness, CoverDetail, FLAT_OFF,
    JointDetail, JointDetails, NESTED_ANGLE_DEG, NO_OUTLINE, PartChain, PlateDetail, Problem,
    Profile, Similar, Source, SpliceDetail, Valued, bolt_faces, bolted_cover_leg, bolted_onto,
    joint_details, joint_details_at, part_chains, similar_joints,
};
pub use layout_run::{
    END_FIELDS, Followed, JointOutcome, LayoutRecord, LayoutRun, ONTO_HAND, PlaneTurnRow,
    RECORD_ID, RECORD_KIND, RecordSettings, RunAsk, follow, follow_read, follow_whole, lay_out,
    lay_out_loads, lay_out_whole, plan_relaxed, preset_area, presets_by_class, provisional_bolts,
    touched,
};
pub use leg_roll::{LegRoll, RollEstimate, leg_rolls, piece_rolls};
pub use leg_splices::{LegSplice, leg_splices};
pub use member_solids::{
    BoltSolid, MemberSolid, PlateSolid, SolidFace, bolt_solids, ear_clip, member_solids,
    outline_at, plate_solids, prism_faces, prism_faces_capped, section_at, steel_start,
};
pub use member_view::{
    Elevation, FlatLeg, Hole, MemberCapacity, MemberEnds, RESISTANCE_FROM_PLUGIN, bolt_rules,
    bolt_rules_in, elevation, flat_leg, member_capacity, member_capacity_in, member_ends,
    no_bolt_rules, parameter_file, parameter_stamp,
};
pub use ohl_loads::equipment::way_under_weight;
pub use ohl_structures::connections::{
    BoltedLeg, ConnectionKind, CoverFace, CoverLeg, Face, WeldKind,
};
pub use ohl_structures_fe::bolt_rules::{BoltRules, Breach, Snap, breaches, snap};
pub use orient::{
    CORNER_DEG, IN_LINE_DEG, OrientAsk, OrientKind, OrientMethod, OrientRun, OrientedMember,
    PARALLEL_DEG, orient_angles, orient_new, without_turn,
};
pub use plate_checks::{
    EndForces, NotFitting, PlateCase, PlatePart, PlatePlans, PlateUsage, joints_not_fitting,
    joints_not_fitting_with, plate_plans, plate_plans_in, plate_usage, plate_usage_cases,
    plate_usage_cases_with,
};
pub use plate_frame::{PlateFrame, insert_corner, offset_outline, plane_normal};
pub use practice::{
    ClassPractice, DetailingPractice, Fabrication, FacePattern, PluginAnswer, PracticeSource,
    RecordedPractice, in_force, plugin_practice, with_practice,
};
pub use quantities::{
    SelfWeight, apply_counted, counted_self_weight, counted_self_weight_placed,
    structure_quantities, undefined_joints,
};
pub use run::{
    CheckSummary, JointOptions, PoleInfo, PoleResult, RunInput, SectionUse, StructureCase,
    StructureRun, WayGround, analyse_structure, analyse_structure_on, analyse_structure_with,
    cases_to_run, has_model, joint_option_effect,
};
pub use solve::{
    Candidate, Counts, Effect, EffectKind, LegTurn, Solution, SolveAsk, SolveOptions, TurnReach,
    TurnSource, solve_joint, solve_joint_with,
};
pub use state::{Finding, Standing, State, case_state, joint_states, part_state, run_state};
pub use support_solves::{GroundForces, SolveReactions};
pub use volumes::{VolumeMesh, string_volumes};
pub use welds::{Flat, PlannedPlate, Weld, check_legs, flat_roll, joint_legs, seam, welded_plan};

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use ohl_core::budget::Budget;
use ohl_line::Line;
use ohl_loads::{CaseLoads, LoadCase};
pub use ohl_sections::SectionLibrary;
use ohl_structure_loads::{
    At, CaseSource, CaseWind, Direction, LinePoint, LineQuantity, LineValue, LineValues, LoadTable,
    MemberAreas, MissingWire, OtherPlace, PlacedValues, PointMoments,
};
use ohl_structures::StructureType;
/// The one usage classification (over / near / pass, a usage that is not
/// a number over) of the line's checks, for the structure application's
/// colours and reports.
pub use ohl_structures_fe::check::{NEAR_FULL, NOT_SAFE, UsageClass, classify_usage, usage_order};
use ohl_structures_fe::{Loads, Model, NodalLoad};
#[cfg(test)]
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The values the line gives at placed structure `structure`: per point,
/// its sets and phases (the phase labels of the sections hanging there)
/// and, per load case, the wires' force unfactored and factored
/// (transverse, longitudinal, vertical down), and the wind on the
/// structure's own body (`ohl_loads::CaseLoads::structure_wind`: pressure,
/// factor, side — the case's `[case.structure]` values or its weather
/// case's pressure and transverse factor), and (2026-11-10) the
/// horizontal pull of the point's back spans and of its ahead spans,
/// along each span, in the structure's axes (transverse, longitudinal),
/// unfactored (`ohl_loads::AttachmentLoad::pull_back`, `pull_ahead`:
/// "back" is the span before the point in its section's order of points,
/// "ahead" the span after it; a side without a span 0) — what a structure
/// load case's `back` and `ahead` shares scale; the line only transmits
/// them. At a point holding more than one wire set (2026-11-11), also
/// each set's part of those pulls (`ohl_loads::AttachmentLoad::
/// pulls_by_set`): values with the point and the set, which make the
/// line-values file version 7. The wind bands' loads (no
/// point) are left out: the structure application puts the body wind on
/// the members; tensions per span, wind on the wires and ice on their own
/// are not given by the line's structure loads yet (the recipes using
/// them get "no line value").
pub fn line_values(loads: &[CaseLoads], line: &Line, structure: &str) -> LineValues {
    let mut out = LineValues::default();
    let jumpers = JumpersHere::of(line, structure);
    for case in loads {
        // This structure's: with use_local, times its wind_static (the one
        // rule, ohl_loads::CaseLoads::structure_wind_at).
        let placed = line.structure(structure);
        let mut w = case.structure_wind_at(placed);
        // A wind relative to the line, in a turned structure's axes.
        if let Some(s) = placed {
            w = w.on_structure(line, s);
        }
        out.structure_wind.push(CaseWind {
            case: case.case.name.clone(),
            pressure: w.pressure,
            factor: w.factor,
            towards: if w.towards < 0.0 {
                Direction::Left
            } else {
                Direction::Right
            },
            origin: w.origin().to_owned(),
            // OHL-Structure's convention: 0° from the right, 90° from
            // ahead (an old angle as read, bit for bit).
            from_deg: w.has_longitudinal().then(|| w.direction.old_degrees()),
        });
        // Per point, its loads summed (2026-11-14): a post's base has a
        // load of its own for what acts at the post's top and one for its
        // own weight and wind at its middle — before, each was sent and
        // only the first was read (forces missing, not on the safe side).
        let mut at_points: Vec<ohl_loads::AttachmentLoad> = Vec::new();
        let mut moments: Vec<PointMoments> = Vec::new();
        for l in case
            .loads
            .iter()
            .filter(|l| l.structure == structure && !l.point.is_empty())
        {
            add_moment(&mut moments, &case.case.name, l);
            match at_points.iter_mut().find(|a| a.point == l.point) {
                Some(a) => {
                    for k in 0..3 {
                        a.local[k] += l.local[k];
                        a.factored[k] += l.factored[k];
                    }
                    for k in 0..2 {
                        a.pull_back[k] += l.pull_back[k];
                        a.pull_ahead[k] += l.pull_ahead[k];
                    }
                    for p in &l.pulls_by_set {
                        match a.pulls_by_set.iter_mut().find(|q| q.set == p.set) {
                            Some(q) => {
                                for k in 0..2 {
                                    q.back[k] += p.back[k];
                                    q.ahead[k] += p.ahead[k];
                                }
                            }
                            None => a.pulls_by_set.push(*p),
                        }
                    }
                    for set in &l.sets {
                        if !a.sets.contains(set) {
                            a.sets.push(*set);
                        }
                    }
                    for x in &l.sections {
                        if !a.sections.contains(x) {
                            a.sections.push(x.clone());
                        }
                    }
                }
                None => at_points.push(l.clone()),
            }
        }
        out.moments.extend(moments);
        for l in &at_points {
            // From the first case with a wire there: one whose conductor is
            // removed has the strings' own weight only (2026-12-27).
            let known = out.points.iter().position(|p| p.label == l.point);
            if known.is_none_or(|k| out.points[k].sets.is_empty() && !l.sets.is_empty()) {
                let mut phases: Vec<String> = Vec::new();
                for s in &l.sections {
                    if let Some(sec) = line.sections.iter().find(|x| &x.id == s)
                        && !sec.phase_label.is_empty()
                        && !phases.contains(&sec.phase_label)
                    {
                        phases.push(sec.phase_label.clone());
                    }
                }
                let point = LinePoint {
                    label: l.point.clone(),
                    sets: l.sets.clone(),
                    phases,
                    jumpers: known.map_or(Vec::new(), |k| out.points[k].jumpers.clone()),
                    jumper_ends: Vec::new(),
                };
                match known {
                    Some(k) => out.points[k] = point,
                    None => out.points.push(point),
                }
            }
            if let Some(p) = out.points.iter_mut().find(|p| p.label == l.point) {
                jumpers.say(p, l);
            }
            let quantities = [
                (LineQuantity::Transverse, l.local[0]),
                (LineQuantity::Longitudinal, l.local[1]),
                (LineQuantity::Vertical, l.local[2]),
                (LineQuantity::TransverseFactored, l.factored[0]),
                (LineQuantity::LongitudinalFactored, l.factored[1]),
                (LineQuantity::VerticalFactored, l.factored[2]),
                // The spans' horizontal pulls (line-values file 6): a
                // side without a span sends 0, so that "not sent" is an
                // older file only.
                (LineQuantity::PullBackTransverse, l.pull_back[0]),
                (LineQuantity::PullBackLongitudinal, l.pull_back[1]),
                (LineQuantity::PullAheadTransverse, l.pull_ahead[0]),
                (LineQuantity::PullAheadLongitudinal, l.pull_ahead[1]),
            ];
            for (quantity, value) in quantities {
                out.values.push(LineValue {
                    case: case.case.name.clone(),
                    point: Some(l.point.clone()),
                    set: None,
                    quantity,
                    value,
                });
            }
            // A point holding several sets (line-values file 7): each
            // set's part of the pulls, 0 for a set whose spans pull
            // nothing — so that "not sent" is an older file only.
            if l.sets.len() > 1 {
                for &set in &l.sets {
                    let (back, ahead) = l
                        .pulls_by_set
                        .iter()
                        .find(|p| p.set == set)
                        .map_or(([0.0; 2], [0.0; 2]), |p| (p.back, p.ahead));
                    for (quantity, value) in [
                        (LineQuantity::PullBackTransverse, back[0]),
                        (LineQuantity::PullBackLongitudinal, back[1]),
                        (LineQuantity::PullAheadTransverse, ahead[0]),
                        (LineQuantity::PullAheadLongitudinal, ahead[1]),
                    ] {
                        out.values.push(LineValue {
                            case: case.case.name.clone(),
                            point: Some(l.point.clone()),
                            set: Some(set),
                            quantity,
                            value,
                        });
                    }
                }
            }
        }
    }
    out
}

/// The jumpers with an end or a support clamp at one structure.
struct JumpersHere<'l> {
    /// Each with the sets of the wires it joins there and those it ends on.
    all: Vec<(&'l ohl_line::Jumper, Vec<u32>, Vec<u32>)>,
    /// The sets there with a section's wire.
    wires: std::collections::BTreeSet<u32>,
}

impl<'l> JumpersHere<'l> {
    /// Expected cost: one walk through the line's jumpers, and through its
    /// section points where there are some at `structure`.
    fn of(line: &'l Line, structure: &str) -> Self {
        let ends = |j: &ohl_line::Jumper| -> Vec<u32> {
            [&j.from, &j.to]
                .into_iter()
                .filter_map(|e| e.point())
                .filter(|p| p.structure == structure)
                .map(|p| p.set)
                .collect()
        };
        let held = |j: &ohl_line::Jumper| {
            j.supports().iter().any(|c| {
                (c.structure.as_deref())
                    .or_else(|| j.from.point().map(|p| p.structure.as_str()))
                    .is_some_and(|s| s == structure)
            })
        };
        let mut all: Vec<_> = (line.jumpers.iter())
            .map(|j| (j, Vec::new(), ends(j)))
            .filter(|(j, _, ends)| !ends.is_empty() || held(j))
            .collect();
        let points = line.sections.iter().flat_map(|s| &s.points);
        let wires: std::collections::BTreeSet<u32> = points
            .filter(|p| !all.is_empty() && p.structure == structure)
            .map(|p| p.set)
            .collect();
        for (_, joins, ends) in &mut all {
            *joins = (ends.iter().copied())
                .filter(|s| wires.contains(s))
                .collect();
            joins.sort_unstable();
            joins.dedup();
        }
        Self { all, wires }
    }

    /// Says in `point`, where load `l` acts, which jumpers have a part in it:
    /// those held or ending there, and those at the clamp of a wire there
    /// ([`LinePoint::jumpers`], [`LinePoint::jumper_ends`]).
    fn say(&self, point: &mut LinePoint, l: &ohl_loads::AttachmentLoad) {
        for (j, joins, ends) in &self.all {
            let loads = || (l.sections.iter()).any(|x| x.split(", ").any(|x| x == j.id));
            if (ends.iter().any(|s| l.sets.contains(s)) || loads())
                && !point.jumpers.contains(joins)
            {
                point.jumpers.push(joins.clone());
            }
        }
        if !point.jumpers.is_empty() {
            point.jumper_ends = (point.sets.iter().copied())
                .filter(|s| !self.wires.contains(s))
                .collect();
        }
    }
}

/// Adds the moment of load `l` at its point in line case `case`, if any.
fn add_moment(moments: &mut Vec<PointMoments>, case: &str, l: &ohl_loads::AttachmentLoad) {
    let by = l.moments_by_component();
    if by.iter().flatten().chain(&l.couple).all(|m| *m == 0.0) {
        return;
    }
    let m = match moments.iter_mut().find(|m| m.point == l.point) {
        Some(m) => m,
        None => {
            moments.push(PointMoments {
                case: case.to_owned(),
                point: l.point.clone(),
                ..PointMoments::default()
            });
            moments.last_mut().expect("pushed")
        }
    };
    let parts = [
        &mut m.from_transverse,
        &mut m.from_longitudinal,
        &mut m.from_vertical,
    ];
    for (sum, part) in parts.into_iter().zip(by) {
        for (s, x) in sum.iter_mut().zip(part) {
            *s += x;
        }
    }
    for (s, x) in m.couple.iter_mut().zip(l.couple) {
        *s += x;
    }
}

/// The cases the line sends to the placed structures (decided 2026-11-15:
/// "the library's cases" only): its load case library, of which each
/// placed structure takes the cases of its structure groups
/// ([`placed_values_with`]), their unfactored values per quantity and
/// their factors. An extra load case in OHL-Structure takes the
/// unfactored line forces of any of them, broken-wire ones included. The
/// weather cases once sent unfactored on their own (Project › Criteria ›
/// Loads for structures, 2026-10-25 to 2026-11-15) are no longer sent.
#[derive(Debug, Clone, Default)]
pub struct StructureCases {
    /// The line's load case library (its cases as they are, factors
    /// kept): each placed structure takes those of its groups.
    pub library: Vec<LoadCase>,
    /// The line's weather cases (those the library's cases name).
    pub library_weather: Vec<ohl_weather::WeatherCase>,
    /// Every case takes the structures' local conditions (the line's
    /// check's **Use local conditions**, [`StructureCases::with_local`]).
    pub local: bool,
    /// Solved at calculation level 3 or 4 (the line's setting, or the
    /// line's Structure loads window's; plan of 2026-11-15, phases 5 and
    /// 6): the level, the structure types and the structure models'
    /// sections the structures are set up from ([`StructureCases::at_level`]).
    /// None: rigid (level 2).
    pub level3: Option<
        Box<(
            ohl_line::solve::flexible::CalculationLevel,
            ohl_structures::StructureLibrary,
            ohl_sections::SectionLibrary,
        )>,
    >,
}

impl StructureCases {
    /// These cases solved at calculation level `level`: 3 as
    /// [`StructureCases::at_level_three`]; 4 with each structure's full
    /// model besides (OHL-Structure gets the rigid and the level-4 solve
    /// of each case); 2: rigid, as without.
    pub fn at_level(
        mut self,
        level: ohl_line::solve::flexible::CalculationLevel,
        types: ohl_structures::StructureLibrary,
        sections: ohl_sections::SectionLibrary,
    ) -> Self {
        self.level3 = level.flexible().then(|| Box::new((level, types, sections)));
        self
    }

    /// These cases solved at calculation level 3: each structure with a
    /// model a linear stiffness at its attachment points, set up from
    /// `types` and `sections` ([`structure_case_loads`]); OHL-Structure
    /// gets the rigid and the level-3 solve of each case, each a case
    /// with its level (the line-values file's `levels`).
    pub fn at_level_three(
        self,
        types: ohl_structures::StructureLibrary,
        sections: ohl_sections::SectionLibrary,
    ) -> Self {
        self.at_level(
            ohl_line::solve::flexible::CalculationLevel::Linear,
            types,
            sections,
        )
    }

    /// No case to send.
    pub fn is_empty(&self) -> bool {
        self.library.is_empty()
    }

    /// These cases as the line's check takes them with **Use local
    /// conditions** ticked (`on`; decision 3 of 2026-11-14): every
    /// library case as if it said `use_local = true`
    /// (`ohl_loads::with_local`: the wires on the localized line, the body
    /// wind × each structure's `wind_static` once, the structures' local
    /// ice) — so OHL-Structure checks with the loads of the line's check.
    /// Unticked: as they are (a case's own `use_local` kept).
    pub fn with_local(mut self, on: bool) -> Self {
        if on {
            self.library = ohl_loads::with_local(self.library, true);
            self.local = true;
        }
        self
    }
}

/// How OHL-Structure is told that the line's cases take the local
/// conditions (the note of the line-values file).
pub const WITH_LOCAL: &str = "With the local conditions";

/// How OHL-Structure is told which structure groups the placed structure
/// is in (the note of the line-values file).
pub const GROUPS: &str = "Groups";

/// How a library case that does not compute is said in the note of the
/// line-values file of the structures taking it (2026-11-14).
pub const NOT_SENT: &str = "NOT SENT";

/// The cases the line sends to its placed structures ([`StructureCases`]):
/// its load case library `load_cases`, with the line's weather cases
/// `weather` (in their order).
pub fn structure_cases(
    weather: &[ohl_weather::WeatherCase],
    load_cases: &[LoadCase],
) -> StructureCases {
    StructureCases {
        library: load_cases.to_vec(),
        library_weather: weather.to_vec(),
        local: false,
        level3: None,
    }
}

/// The loads of the cases sent to the placed structures.
#[derive(Debug, Clone, Default)]
pub struct StructureCaseLoads {
    /// Every case takes the structures' local conditions
    /// ([`StructureCases::with_local`]).
    pub local: bool,
    /// The loads of the line's load case library's cases, factored as
    /// the library says ([`StructureCases::library`]); a structure not
    /// taking a case has no loads in it.
    pub library: Vec<CaseLoads>,
    /// The line's weather cases (for the ice on the structures).
    pub library_weather: Vec<ohl_weather::WeatherCase>,
    /// The library's cases that do not compute (a case naming a weather
    /// case that is not there…), each with why: each fails only itself
    /// (2026-11-14), the others are sent.
    pub library_failed: Vec<(String, String)>,
    /// The names of every case of the library (the groups' cases are
    /// checked against them).
    pub library_names: Vec<String>,
    /// On a line whose routes carry parameters of their own, per structure
    /// where a section may be under several of them: the library's cases
    /// again under each other one, and with each section under one of its own
    /// (`ohl_loads::each_set`), each a case named with them (2026-12-25;
    /// before, every section under its first route's, unsaid).
    pub under_sets: Vec<(String, CaseLoads)>,
    /// The structures standing as another version of their type than the
    /// model's file, which is the one opened
    /// ([`ohl_loads::route_types::not_the_models`]).
    pub other_versions: std::collections::BTreeSet<String>,
    /// What hangs on the structures without the wires
    /// ([`strings_alone::Strings`], 2026-12-28).
    pub strings: strings_alone::Strings,
}

/// The structure loads of the line's load case library
/// ([`StructureCases::library`]) on `line` with its cables `library`, each
/// case on its own (`ohl_loads::structure_loads_each`: a faulty one fails
/// only itself, 2026-11-14). Expected cost: that of the structure loads,
/// about one solve of every section per case (seconds for a long line),
/// bounded by `budget` per section; once more per set of parameters its
/// routes carry.
pub fn structure_case_loads(
    line: &Line,
    library: &ohl_cables::Library,
    cases: StructureCases,
    budget: &Budget,
) -> Result<StructureCaseLoads, String> {
    let library_names: Vec<String> = cases.library.iter().map(|c| c.name.clone()).collect();
    let (mut lib, mut library_failed) = (Vec::new(), Vec::new());
    let mut under_sets = Vec::new();
    let mut strings = strings_alone::Strings::default();
    if !cases.library.is_empty() {
        // A set of wind directions: one case per direction; some
        // subconductors of a bundle broken: one case per reading
        // (OHL-Structure gets one case each).
        let expanded = ohl_loads::expand_cases(&cases.library, line);
        // At calculation level 3 or 4 the structures set up once for
        // every case (their stiffness, their own wind and ice per case;
        // level 4 their full models).
        let compute = |line: &Line| {
            let level = cases.level3.as_ref().map(|l| {
                ohl_loads::prepare_structure_loads_at(
                    line,
                    library,
                    &l.1,
                    &l.2,
                    &cases.library_weather,
                    &expanded,
                    l.0,
                    budget,
                    None,
                    None,
                )
            });
            ohl_loads::structure_loads_at(
                line,
                library,
                &cases.library_weather,
                &expanded,
                &library_names,
                budget,
                level.as_ref(),
            )
        };
        strings.add(line, library, &cases.library_weather, &expanded, None);
        for (c, r) in expanded.iter().zip(compute(line)) {
            match r {
                Ok(l) => lib.push(l),
                Err(e) => library_failed.push((c.set_name().to_owned(), e)),
            }
        }
        // The other sets of its routes' parameters.
        let mut others = Vec::new();
        for (words, variant, at) in ohl_loads::parameter_sets::load_variants(line) {
            let mut loads = Vec::new();
            let under = Some((words.as_str(), &at));
            strings.add(&variant, library, &cases.library_weather, &expanded, under);
            for (c, r) in expanded.iter().zip(compute(&variant)) {
                match r {
                    Ok(l) => loads.push(l),
                    Err(e) => library_failed
                        .push((c.set_name().to_owned(), format!("under {words}: {e}"))),
                }
            }
            others.push((words, at, loads));
        }
        under_sets = each_under_sets(line, &lib, &others);
        for c in &mut lib {
            c.parts = Vec::new();
        }
    }
    Ok(StructureCaseLoads {
        local: cases.local,
        library: lib,
        library_weather: cases.library_weather,
        library_failed,
        library_names,
        under_sets,
        strings,
        other_versions: ohl_loads::route_types::not_the_models(line),
    })
}

/// [`StructureCaseLoads::under_sets`] of the cases `own` and those computed
/// again under each other set `others` (in words, the structures).
fn each_under_sets(
    line: &Line,
    own: &[CaseLoads],
    others: &[(String, std::collections::BTreeSet<String>, Vec<CaseLoads>)],
) -> Vec<(String, CaseLoads)> {
    let mut out = Vec::new();
    for (words, at, loads) in others {
        for c in loads {
            for s in at {
                let mut one = c.clone();
                one.loads.retain(|l| l.structure == *s);
                if one.loads.is_empty() && c.missing_at(s).next().is_none() {
                    continue;
                }
                one.missing.retain(|m| m.structure == *s);
                let each = one.broken_each.iter_mut();
                let level = one.level.iter_mut().flat_map(|l| {
                    l.rigid.retain(|l| l.structure == *s);
                    l.flexible.retain(|l| l.structure == *s);
                    l.rigid_each.iter_mut().chain(&mut l.flexible_each)
                });
                for b in each.chain(level) {
                    b.loads.retain(|l| l.structure == *s);
                }
                one.parts = Vec::new();
                one.failed = Vec::new();
                one.case.of_set = Some(c.case.set_name().to_owned());
                one.case.name = format!("{}, under {words}", c.case.name);
                out.push((s.clone(), one));
            }
        }
    }
    let runs: Vec<ohl_loads::each_set::Run> = (others.iter())
        .map(|(words, at, loads)| ohl_loads::each_set::Run {
            words,
            at,
            loads: loads.iter().collect(),
        })
        .collect();
    let states = ohl_loads::each_set::states(line, &own.iter().collect::<Vec<_>>(), &runs);
    out.extend((states.cases().into_iter()).map(|(s, c)| (s.to_owned(), c)));
    // (By case, in the library's order.)
    let place = |c: &CaseLoads| {
        let of = |o: &CaseLoads| c.case.name.strip_prefix(o.case.name.as_str());
        own.iter()
            .position(|o| of(o).is_some_and(|r| r.starts_with(", under ")))
    };
    out.sort_by_key(|(_, c)| place(c));
    out
}

/// [`placed_values`] of the loads the line sends (`sent`): placed
/// structure `structure`'s cases of the line's load case library — those
/// of its structure groups (`ohl_line::Line::case_sets`, 2026-11-15: the
/// union of its groups'; in no group, every case) — their values as load
/// cases, and as its load cases in OHL-Structure
/// ([`PlacedValues::library_cases`], [`library_recipes`]). The file's note
/// says its groups; a structure that takes no load case (its groups tick
/// none) gets none, and the note says so.
pub fn placed_values_with(
    sent: &StructureCaseLoads,
    line: &Line,
    structure: &str,
    line_name: &str,
) -> PlacedValues {
    values_with(sent, line, structure, line_name, true)
}

/// [`placed_values_with`]; not `others`: without the other places of its type.
fn values_with(
    sent: &StructureCaseLoads,
    line: &Line,
    structure: &str,
    line_name: &str,
    others: bool,
) -> PlacedValues {
    let sets = line.case_sets();
    let here = |s: &String| s == structure;
    let under_sets = (sent.under_sets.iter())
        .filter(|(s, _)| here(s))
        .map(|(_, c)| c);
    let own: Vec<CaseLoads> = sent
        .library
        .iter()
        .chain(under_sets)
        .filter(|c| sets.takes(structure, c.case.set_name()))
        .cloned()
        .collect();
    let mut out = values_of(
        &own,
        line,
        structure,
        line_name,
        others,
        Some(&sent.strings),
    );
    out.library_cases = library_recipes(&own, &sent.library_weather, line, structure);
    // Never silently absent (2026-11-14): a case of its groups that did
    // not compute, and the cases of its groups not in the library, said
    // first in the note (OHL-Structure's header).
    let mut said: Vec<String> = sent
        .library_failed
        .iter()
        .filter(|(name, _)| sets.takes(structure, name))
        .map(|(name, why)| format!("{NOT_SENT}: library case \"{name}\" does not compute ({why})"))
        .collect();
    said.extend(ohl_loads::route_types::models_file_note(
        sent.other_versions.get(structure),
    ));
    if sent.local {
        said.push(format!(
            "{WITH_LOCAL} (Checks › Structure loads › Use local conditions in the line): every \
             case takes the structures' local wind and ice, as the line's check"
        ));
    }
    if sent.under_sets.iter().any(|(s, _)| here(s)) {
        said.push(
            "Parameters per route: sections on it are on routes of different parameters, so each \
             case is sent under their first route's and again, named with them, under each other \
             one"
            .to_owned(),
        );
        let level = sent.library.iter().any(|c| c.level.is_some());
        said.extend(ohl_loads::each_set::notes(line, &|s| s == structure, level));
    }
    if let Some(u) = ohl_loads::unknown_case_sets(line, &sent.library_names)
        .into_iter()
        .find(|u| u.structure == structure)
    {
        said.push(format!(
            "NOT CHECKED: load case(s) {} of {structure}'s groups not in the line's load case \
             library{}",
            u.names.join(", "),
            if u.none_known {
                " — no library case is sent for it"
            } else {
                ""
            }
        ));
    }
    // Its groups, live (2026-11-15): which it is in and what that gives;
    // the load cases' own lists picking or excluding it.
    let groups = sets.groups_of(structure);
    let mut own = Vec::new();
    if !sets.picked_for(structure).is_empty() {
        own.push(format!(
            "picked for {}",
            sets.picked_for(structure).join(", ")
        ));
    }
    if !sets.excluded_from(structure).is_empty() {
        own.push(format!(
            "excluded from {}",
            sets.excluded_from(structure).join(", ")
        ));
    }
    if !sets.ruled_out_of(structure).is_empty() {
        own.push(format!(
            "not {}: its own list's rules do not hold here",
            sets.ruled_out_of(structure).join(", ")
        ));
    }
    if !sets.ruled_into(structure).is_empty() {
        own.push(format!(
            "{} by its own list's rules",
            sets.ruled_into(structure).join(", ")
        ));
    }
    let own = if own.is_empty() {
        String::new()
    } else {
        format!(" ({} in the load cases' own lists)", own.join("; "))
    };
    said.push(if groups.is_empty() {
        format!(
            "{GROUPS}: {structure} is in no structure group of the line{own} — it takes {} of \
             the load case library",
            match sets.of(structure) {
                ohl_line::CaseSet::EveryBut(c) => format!("every case but {}", c.join(", ")),
                _ => "every case".to_owned(),
            }
        )
    } else {
        format!(
            "{GROUPS}: {structure} is in {}{own} — it takes {} (Structures › Load cases per group \
             in OHL-Design)",
            groups.join(", "),
            match sets.of(structure) {
                ohl_line::CaseSet::These(c) => format!("their load cases: {}", c.join(", ")),
                _ => "no load case (its groups tick none)".to_owned(),
            }
        )
    });
    let said = said.join(" · ");
    out.note = Some(match out.note.take() {
        Some(n) => format!("{said} · {n}"),
        None => said,
    });
    // A structure taking no load case (2026-11-10): none of the library's,
    // said first.
    if sets.takes_none(structure) {
        let said = format!(
            "{structure} {} in the line (its structure groups tick no case): no load case of \
             the line's library is sent for it, and the line makes no structure check of it",
            ohl_loads::TAKES_NO_LOAD_CASE
        );
        out.note = Some(match out.note.take() {
            Some(n) => format!("{said} · {n}"),
            None => said,
        });
    }
    out
}

/// The line's load cases `loads` (library cases, factored) as load cases
/// of placed structure `structure` in OHL-Structure (decided 2026-11-03:
/// "The library's cases"), one per case (a broken wire in every span: one
/// per break, [`CaseLoads::each_break`]), named as the line's case:
///
/// - **line forces**: the case's own values at the attachment points,
///   unfactored, × its vertical, transverse and longitudinal factors;
/// - **self weight** × its vertical factor;
/// - **wind on the body** from the case's direction (any angle,
///   [`ohl_structure_loads::WindFrom::from_degrees`]), its pressure on the structure
///   (with `use_local` × the structure's `wind_static`,
///   [`CaseLoads::structure_wind_at`]) × its factor;
/// - **ice** on every member (`ohl_loads::LoadCase::structure_ice_at`:
///   the thickness, or the structure's local ice — also when the case
///   takes the local conditions, gives no ice of its own and its weather
///   case has ice —, and its density) and
///   **snow** on every member's plan (q = μ·C_e·C_T·s_k,
///   `ohl_loads::LoadCase::structure_snow_at`), × the vertical factor;
/// - its strength factor.
///
/// The rule of the line's own structure checks (`ohl_loads::capacity`),
/// so both applications give the same loads.
pub fn library_recipes(
    loads: &[CaseLoads],
    weather: &[ohl_weather::WeatherCase],
    line: &Line,
    structure: &str,
) -> Vec<ohl_structure_loads::LoadCaseRecipe> {
    use ohl_structure_loads::{
        BodyWindLoad, IceLoad, LineForces, LoadCaseRecipe, OwnLoads, Pick, SnowLoad, WindFrom,
    };
    let placed = line.structure(structure);
    // The jumpers whose own pull is missing in its loads: its own, with the
    // largest over the cases sent, the same in each.
    let mut own_pull = ohl_loads::own_pull::OwnPull::default();
    loads.iter().for_each(|c| own_pull.merge(&c.own_pull));
    let of = ohl_loads::own_pull::Of::Loads;
    let own_pull = ohl_loads::own_pull::notes(line, &own_pull, of, &|s| s == structure);
    loads
        .iter()
        .flat_map(CaseLoads::each_break)
        .map(|c| {
            let lc = &c.case;
            let mut r = LoadCaseRecipe::new(&lc.name);
            let mut about = vec![format!(
                "from the line's load case library: weather {}, wires {}",
                lc.weather,
                lc.condition.words()
            )];
            if !lc.description.is_empty() {
                about.insert(0, lc.description.clone());
            }
            // (The line's lists of the structures whose snow is left out, of
            // the jumpers whose own pull is and of the slack sections with a
            // broken wire name others too: this one's own are said below.)
            let of_every = |n: &&String| !n.starts_with(ohl_loads::SNOW_NOT_SAFE) && !of_loads(n);
            about.extend(c.notes.iter().filter(of_every).cloned());
            about.extend(own_pull.clone());
            about.extend(c.broken_slack.at(structure).note());
            r.description = about.join("\n");
            r.strength = lc.strength;
            r.line.push(LineForces {
                vertical: lc.vertical,
                transverse: lc.transverse,
                longitudinal: lc.longitudinal,
                ..LineForces::new(&lc.name)
            });
            let mut own = OwnLoads {
                self_weight: Some(lc.vertical),
                ..OwnLoads::default()
            };
            let mut body = c.structure_wind_at(placed);
            if let Some(s) = placed {
                body = body.on_structure(line, s);
            }
            if body.factored() > 0.0 {
                own.wind.push(BodyWindLoad {
                    // OHL-Structure's convention (0° from the right, 90°
                    // from ahead; an old angle as read, bit for bit).
                    from: WindFrom::from_degrees(body.direction.old_degrees()),
                    pressure: Some(body.pressure),
                    pressure_of: None,
                    factor: body.factor,
                    ..BodyWindLoad::new(WindFrom::Left)
                });
            }
            if let Some(w) = weather.iter().find(|w| w.name == lc.weather)
                && let Ok(Some(ice)) = lc.structure_ice_at(w, placed)
            {
                if lc.takes_local_ice(w) {
                    about.push(format!(
                        "the structure's local ice, {:.0} mm (the case takes the local \
                         conditions and weather case \"{}\" has ice)",
                        ice.thickness * 1000.0,
                        w.name
                    ));
                    r.description = about.join("\n");
                }
                own.ice.push(IceLoad {
                    thickness: Some(ice.thickness),
                    density: Some(ice.density),
                    load: None,
                    members: Pick::All,
                    factor: lc.vertical,
                });
            }
            let not_given = placed.and_then(|s| lc.structure_snow_not_given(Some(s)));
            for said in (lc.structure_snow_beyond(placed).into_iter()).chain(not_given) {
                about.push(said);
                r.description = about.join("\n");
            }
            match lc.structure_snow_at(placed) {
                Ok(Some(snow)) if snow.load() > 0.0 => own.snow.push(SnowLoad {
                    load: snow.load(),
                    members: Pick::All,
                    factor: lc.vertical,
                }),
                Ok(_) => {}
                // Said with the case (its notes say it too where the line's
                // own loads were worked out).
                Err(e) => {
                    if !about.contains(&e) {
                        about.push(e);
                        r.description = about.join("\n");
                    }
                }
            }
            r.self_weight = 1.0;
            r.structure = Some(own);
            r
        })
        .collect()
}

/// Whether `note`, of a load case of the line, says that the loads themselves
/// are not on the safe side: jumpers whose own pull is missing in them
/// ([`ohl_loads::own_pull`]), a slack section with a broken wire
/// ([`ohl_loads::broken_slack`]).
fn of_loads(note: &str) -> bool {
    ohl_loads::own_pull::is_note(note) || ohl_loads::broken_slack::is_note(note)
}

/// What the line's load cases `cases` say of their loads on this structure that
/// are not on the safe side (jumpers whose own pull is missing, a slack section
/// with a broken wire), each once.
pub fn loads_not_safe(cases: &[ohl_structure_loads::LoadCaseRecipe]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in cases.iter().flat_map(|c| c.description.lines()) {
        if of_loads(l) && !out.iter().any(|o| o == l) {
            out.push(l.to_owned());
        }
    }
    out
}

/// The line-values file of placed structure `structure` in line
/// `line_name`: its values ([`line_values`]) in the load cases `loads`
/// (sources marked), its structure type and the other placed structures
/// of that type with their values; the note names the sections a case did
/// not solve, and per case the sections and jumpers at the structure that
/// did not solve are listed ([`PlacedValues::missing`],
/// [`missing_wires`]): those cases' values are incomplete.
pub fn placed_values(
    loads: &[CaseLoads],
    line: &Line,
    structure: &str,
    line_name: &str,
) -> PlacedValues {
    values_of(loads, line, structure, line_name, true, None)
}

/// The other structures of `line` of the type of `structure` whose files
/// beside the structure file had one name with its own before 2026-12-24
/// ([`ohl_structure_loads::named_alike`]).
pub fn named_alike(line: &Line, structure: &str) -> Vec<String> {
    let of = |id: &str| (line.structure(id)).and_then(|s| s.structure_type.as_deref());
    let Some(t) = of(structure) else {
        return Vec::new();
    };
    let same = (line.structures.iter()).filter(|s| s.structure_type.as_deref() == Some(t));
    ohl_structure_loads::named_alike(structure, same.map(|s| s.id.as_str()))
}

/// [`placed_values`]; not `others`: without the other places of its type;
/// `strings`: with what hangs there without the wires.
fn values_of(
    loads: &[CaseLoads],
    line: &Line,
    structure: &str,
    line_name: &str,
    others: bool,
    strings: Option<&strings_alone::Strings>,
) -> PlacedValues {
    // A broken wire in every span: a case per break, as the structure's
    // own checks combine the components (the line's envelope is no
    // bound for them; physics review 2026-10-26); at
    // calculation level 3 the rigid and the flexible solve, each a case
    // with its level (2026-11-16).
    let levels: Vec<u8> = loads.iter().flat_map(CaseLoads::each_level).collect();
    let loads: Vec<CaseLoads> = loads.iter().flat_map(CaseLoads::each_break).collect();
    let sources: Vec<CaseSource> = std::iter::repeat_n(CaseSource::LoadCase, loads.len()).collect();
    let loads = loads.as_slice();
    let values_at = |id: &str| {
        let mut v = line_values(loads, line, id);
        if let Some(strings) = strings {
            strings.put(&mut v, loads, id);
        }
        v
    };
    let structure_type = line
        .structures
        .iter()
        .find(|s| s.id == structure)
        .and_then(|s| s.structure_type.clone())
        .unwrap_or_default();
    let others = line
        .structures
        .iter()
        .filter(|s| {
            others
                && s.id != structure
                && !structure_type.is_empty()
                && s.structure_type.as_deref() == Some(structure_type.as_str())
        })
        .map(|s| OtherPlace {
            structure: s.id.clone(),
            values: values_at(&s.id),
            missing: missing_wires(loads, &s.id),
        })
        .collect();
    // Sections a case did not solve: their loads are missing.
    let failed: Vec<String> = loads
        .iter()
        .filter(|c| !c.failed.is_empty())
        .map(not_solved_words)
        .collect();
    PlacedValues {
        cases: loads.iter().map(|c| c.case.name.clone()).collect(),
        sources,
        values: values_at(structure),
        others,
        note: (!failed.is_empty()).then(|| format!("values missing — {}", failed.join(" · "))),
        missing: missing_wires(loads, structure),
        levels: if levels.iter().all(|l| *l == 2) {
            Vec::new()
        } else {
            levels
        },
        feet: placed_feet(line, structure),
        legs: line
            .structure(structure)
            .map(|s| s.legs.clone())
            .unwrap_or_default(),
        wire_ends: wire_ends::wire_ends(loads, line, structure),
        string_areas: wire_ends::string_areas(line, structure),
        local_wind: line
            .structure(structure)
            .and_then(|s| s.local.wind_static)
            .filter(|f| *f != 1.0),
        extension: line.structure(structure).and_then(|s| s.extension.clone()),
        named_alike: named_alike(line, structure),
        ..PlacedValues::pending(structure, line_name, &structure_type, "")
    }
    // Version 7 only with a set's part of a point's pulls among them.
    .at_needed_version()
}

/// The sections of the whole line that case `c` did not solve, in words.
fn not_solved_words(c: &CaseLoads) -> String {
    format!(
        "{}: {} section(s) not solved ({})",
        c.case.name,
        c.failed.len(),
        c.failed.join("; ")
    )
}

/// Placed structure `structure`'s measured foot movements as the
/// line-values file carries them (version 11; none: none measured).
pub fn placed_feet(line: &Line, structure: &str) -> Option<ohl_structure_loads::PlacedFeet> {
    let f = line
        .structure(structure)?
        .foot_movements
        .as_ref()
        .filter(|f| !f.is_empty())?;
    Some(ohl_structure_loads::PlacedFeet {
        source: f.source.clone(),
        date: f.date.clone(),
        feet: f
            .feet
            .iter()
            .filter(|x| !x.is_zero())
            .map(|x| ohl_structure_loads::PlacedFoot {
                joint: x.joint.clone(),
                translation: x.translation,
                tilt_deg: x.tilt_deg,
            })
            .collect(),
    })
}

/// Per case of `loads`, the sections and jumpers at placed structure
/// `structure` that did not solve (`ohl_loads::CaseLoads::missing`): that
/// case's values at it lack their forces.
pub fn missing_wires(loads: &[CaseLoads], structure: &str) -> Vec<MissingWire> {
    loads
        .iter()
        .flat_map(|c| {
            c.missing_at(structure).map(|m| MissingWire {
                case: c.case.name.clone(),
                kind: m.kind.as_str().to_owned(),
                id: m.id.clone(),
                reason: m.reason.clone(),
            })
        })
        .collect()
}

/// The section library at `path` (a `.ohlsec` file, or every one of a
/// folder); a folder that is not there is an empty library.
pub fn section_library(path: &Path) -> Result<SectionLibrary, String> {
    if !path.exists() {
        return Ok(SectionLibrary::default());
    }
    SectionLibrary::load(path)
}

/// A pole file's (`.ohlp`) id, read and checked as the pole check reads
/// it — a strength or moisture class its code does not know refused too;
/// or why it does not read (the application's Libraries panel).
pub fn pole_file_id(text: &str) -> Result<String, String> {
    let p = ohl_structures_fe::Pole::parse(text)?;
    // Asked only of a pole with a class: the others need no plugin.
    if (p.strength_class.is_some() || p.moisture_class.is_some())
        && let Ok(classes) = wood_classes()
        && let Some(e) = classes.unknown(p.strength_class.as_deref(), p.moisture_class)
    {
        return Err(format!("pole {}: {e}", p.id));
    }
    Ok(p.id)
}

/// A structure model file's (`.ohlfe`) name, read with the section library
/// `sections` as the finite-element check reads it; or why it does not
/// read (the application's Libraries panel).
pub fn model_file_name(text: &str, sections: &SectionLibrary) -> Result<String, String> {
    Model::parse_with(text, sections).map(|m| m.name)
}

/// The members' areas from the section library: the structure's
/// finite-element model built with it, a member's area for a pressure in
/// a direction its silhouette seen along it
/// ([`Model::projected_area`]: the profile's width for that direction ×
/// the member's length × sin θ). A member whose section is not in the
/// library, or a structure whose model does not build, has no area (the
/// row says why).
///
/// The wind on the body of a case's loads on the structure itself is the
/// member wind of the line's own structure checks
/// ([`ohl_structures_fe::wind::MemberWindSetup`] with the library's
/// `[wind]` factors: faces, solidity, shielding; the faces found once);
/// a member's ice takes its profile's outline
/// ([`ohl_structures_fe::drawn::outline`]: its full perimeter) and its
/// length.
pub struct SectionAreas {
    model: Result<Model, String>,
    wind: Option<ohl_sections::StructureWind>,
    faces: std::cell::OnceCell<Vec<ohl_structures_fe::wind::Face>>,
    /// The faces for the wall in the lee ([`shape_wind`]), found when a
    /// case asks for it.
    lee_faces: std::cell::OnceCell<Vec<ohl_structures_fe::wind::Face>>,
    /// How much higher than drawn it can stand, m.
    raised: f64,
    /// The structure file's text, its folder and its sections, for the
    /// joints' gusset plates (worked out once, when the wind needs them).
    text: String,
    dir: Option<std::path::PathBuf>,
    sections: SectionLibrary,
    plates: std::cell::OnceCell<(Vec<ohl_structures_fe::wind::WindPlate>, Vec<String>)>,
}

impl SectionAreas {
    /// The areas of `structure` (`text`: its file's text, `dir`: its
    /// folder, for a `model = "….ohlfe"` it names) with `sections` (and
    /// its wind factors).
    pub fn new(
        structure: &StructureType,
        text: &str,
        dir: Option<&Path>,
        sections: &SectionLibrary,
    ) -> Self {
        Self {
            model: model_of(structure, text, dir, sections),
            wind: sections.wind.clone(),
            faces: std::cell::OnceCell::new(),
            lee_faces: std::cell::OnceCell::new(),
            raised: shape_wind::tallest_extension(structure),
            text: text.to_owned(),
            dir: dir.map(Path::to_path_buf),
            sections: sections.clone(),
            plates: std::cell::OnceCell::new(),
        }
    }

    /// The gusset plates and splice covers of the structure's joints for
    /// the wind ([`wind_plates`]), with what could not be used.
    fn plates(&self, model: &Model) -> &(Vec<ohl_structures_fe::wind::WindPlate>, Vec<String>) {
        self.plates.get_or_init(|| {
            let bolts = match &self.dir {
                Some(d) => ohl_structures::bolts::BoltLibrary::beside(d).0,
                None => ohl_structures::bolts::BoltLibrary::default(),
            };
            match joint_details(&self.text, &self.sections, &bolts) {
                Ok(d) => wind_plates(model, &d),
                Err(e) => (
                    Vec::new(),
                    vec![format!(
                        "NOT ON THE SAFE SIDE: gusset plates' own wind area not included (the \
                         joints do not read: {e}), so the wind load is too low; fix the joints \
                         to take them"
                    )],
                ),
            }
        })
    }

    fn model(&self, what: &str) -> Result<&Model, String> {
        self.model
            .as_ref()
            .map_err(|e| format!("{what}: the model does not build ({e})"))
    }

    fn member(&self, id: &str, what: &str) -> Result<(&Model, usize), String> {
        let model = self.model(what)?;
        let k = model
            .members
            .iter()
            .position(|m| m.id == id)
            .ok_or_else(|| format!("{what}: no member \"{id}\" in the model"))?;
        Ok((model, k))
    }
}

/// The joints' gusset plates and splice covers of `details` as plates in
/// the wind of `model`: at the model's joint of the same id (and place,
/// within a centimetre), the area of the outline's face, the members
/// bolted onto them. With what could not be used: plates without an
/// outline (no bolts onto them to draw it round) and joints not in the
/// model, said not on the safe side.
pub fn wind_plates(
    model: &Model,
    details: &JointDetails,
) -> (Vec<ohl_structures_fe::wind::WindPlate>, Vec<String>) {
    let mut out = Vec::new();
    let (mut no_outline, mut no_joint) = (Vec::new(), Vec::new());
    let member_of = |id: &str| model.members.iter().position(|m| m.id == id);
    for j in &details.joints {
        let pieces = j
            .plates
            .iter()
            .map(|p| (&p.id, &p.outline, &p.members))
            .chain(j.splices.iter().flat_map(|s| {
                s.covers
                    .iter()
                    .map(move |c| (&s.id, &c.outline, &s.members))
            }));
        let node = model.nodes.iter().position(|n| {
            n.id == j.id && (0..3).all(|k| (n.point[k] - j.position[k]).abs() <= 0.01)
        });
        for (id, outline, members) in pieces {
            let Some(node) = node else {
                no_joint.push(format!("{}/{id}", j.id));
                continue;
            };
            let (Some(normal), area) = (
                plane_normal(outline),
                ohl_bom::structure::polygon_area(outline),
            ) else {
                no_outline.push(format!("{}/{id}", j.id));
                continue;
            };
            out.push(ohl_structures_fe::wind::WindPlate {
                id: format!("{}/{id}", j.id),
                node,
                area,
                normal,
                members: members.iter().filter_map(|m| member_of(m)).collect(),
            });
        }
    }
    let mut notes = Vec::new();
    for (what, list) in [
        ("without an outline (no bolts onto them)", no_outline),
        ("at joints not in the model", no_joint),
    ] {
        if !list.is_empty() {
            notes.push(format!(
                "NOT ON THE SAFE SIDE: {} gusset plate(s) {what} not in the wind, so the wind \
                 load is too low; give each an outline, at a joint of the model: {}",
                list.len(),
                first_ten(&list)
            ));
        }
    }
    (out, notes)
}

/// The first ten of a list, joined, "…" after them.
fn first_ten(list: &[String]) -> String {
    let mut s = list.iter().take(10).cloned().collect::<Vec<_>>().join(", ");
    if list.len() > 10 {
        s.push_str(", …");
    }
    s
}

/// The perimeter of a profile's outline (its outer edge, an angle's
/// inside faces too: [`ohl_structures_fe::drawn::outline`]), m.
pub fn outline_perimeter(profile: &ohl_sections::Section) -> f64 {
    let o = ohl_structures_fe::drawn::outline(&profile.shape);
    (0..o.len())
        .map(|k| {
            let (a, b) = (o[k], o[(k + 1) % o.len()]);
            (b[0] - a[0]).hypot(b[1] - a[1])
        })
        .sum()
}

impl MemberAreas for SectionAreas {
    fn area(&self, id: &str) -> Option<f64> {
        self.area_along(id, Direction::Right).ok()
    }

    fn member_ids(&self) -> Option<Vec<String>> {
        let model = self.model.as_ref().ok()?;
        Some(model.members.iter().map(|m| m.id.clone()).collect())
    }

    fn member_wind(
        &self,
        pressure: f64,
        towards: [f64; 3],
        widened: &dyn Fn(&str) -> f64,
    ) -> Result<ohl_structure_loads::BodyWind, String> {
        let model = self.model("no member wind")?;
        let faces = self.faces.get_or_init(|| {
            if ohl_structures_fe::wind::needs_faces(self.wind.as_ref()) {
                ohl_structures_fe::wind::faces(model)
            } else {
                Vec::new()
            }
        });
        let (plates, plate_notes) = self.plates(model);
        let setup = ohl_structures_fe::wind::MemberWindSetup::with_faces(
            model,
            self.wind.as_ref(),
            ohl_member_check::load_values::wind(),
            faces.clone(),
        )
        .with_plates(plates.clone());
        let extra: Vec<f64> = model.members.iter().map(|m| widened(&m.id)).collect();
        // Table axes (vertical down) → structure axes (z up), and back.
        let w = setup.wind_iced(pressure, [towards[0], towards[1], -towards[2]], &extra);
        let mut row_of = vec![None; model.members.len()];
        for (row, r) in w.members.iter().enumerate() {
            row_of[r.member] = Some(row);
        }
        let members = model
            .members
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let section = &model.sections[m.section];
                let force = if section.profile.is_none() {
                    Err(format!(
                        "no area: cross-section \"{}\" is not in the cross-section library",
                        section.id
                    ))
                } else {
                    // A member along the wind has no row there: no force.
                    Ok(row_of[k].map_or([0.0; 3], |row| {
                        let f = w.member_force(row);
                        [f[0], f[1], -f[2]]
                    }))
                };
                (m.id.clone(), force)
            })
            .collect();
        // The plates' loads come after the members' (two per row).
        let joints = w
            .plates
            .iter()
            .zip(w.loads.iter().skip(2 * w.members.len()))
            .map(|(r, l)| {
                let node = plates[r.plate].node;
                let f = l.force;
                (model.nodes[node].id.clone(), [f[0], f[1], -f[2]])
            })
            .collect();
        let mut notes = w.notes;
        notes.extend(plate_notes.iter().cloned());
        Ok(ohl_structure_loads::BodyWind {
            members,
            joints,
            notes,
        })
    }

    fn shape_wind(
        &self,
        wind: &ohl_structure_loads::ShapeWind,
        widened: &dyn Fn(&str) -> f64,
    ) -> Result<ohl_structure_loads::BodyWind, String> {
        let model = self.model("no member wind")?;
        let faces = if wind.lee < 1.0 {
            self.lee_faces
                .get_or_init(|| ohl_structures_fe::wind::faces(model))
                .as_slice()
        } else {
            &[]
        };
        let (plates, plate_notes) = self.plates(model);
        let extra: Vec<f64> = model.members.iter().map(|m| widened(&m.id)).collect();
        let on = shape_wind::on_body(model, faces, plates, wind, &extra, self.raised);
        let down = |f: [f64; 3]| [f[0], f[1], -f[2]];
        let members = model
            .members
            .iter()
            .zip(on.members)
            .map(|(m, f)| {
                let f = f.map(down).ok_or_else(|| {
                    format!(
                        "no area: cross-section \"{}\" is not in the cross-section library",
                        model.sections[m.section].id
                    )
                });
                (m.id.clone(), f)
            })
            .collect();
        let joints = plates
            .iter()
            .zip(on.plates)
            .filter(|(_, f)| *f != [0.0; 3])
            .map(|(p, f)| (model.nodes[p.node].id.clone(), down(f)))
            .collect();
        let mut notes = vec!["no shape factor on it: on the area each member shows".to_owned()];
        if wind.lee < 1.0 {
            notes.push(format!(
                "{} member(s) in the lee of another face",
                on.sheltered
            ));
        }
        if wind.above.is_some() && self.raised > 0.0 {
            notes.push(format!(
                "heights with the tallest extension, {} m",
                self.raised
            ));
        }
        notes.extend(plate_notes.iter().cloned());
        Ok(ohl_structure_loads::BodyWind {
            members,
            joints,
            notes,
        })
    }

    fn perimeter(&self, id: &str) -> Result<f64, String> {
        let (model, k) = self.member(id, "no outline")?;
        let section = &model.sections[model.members[k].section];
        section
            .profile
            .as_ref()
            .map(outline_perimeter)
            .ok_or_else(|| {
                format!(
                    "no outline: cross-section \"{}\" is not in the cross-section library",
                    section.id
                )
            })
    }

    fn length(&self, id: &str) -> Result<f64, String> {
        let (model, k) = self.member(id, "no length")?;
        Ok(model.length(&model.members[k]))
    }

    fn plan_area(&self, id: &str) -> Result<f64, String> {
        let (model, k) = self.member(id, "no plan")?;
        let m = &model.members[k];
        let section = &model.sections[m.section];
        if section.profile.is_none() {
            return Err(format!(
                "no plan: cross-section \"{}\" is not in the cross-section library",
                section.id
            ));
        }
        // Its width seen from above × its length on the ground (the rule
        // of ohl_loads' snow on the members); vertical: none.
        Ok(model
            .across(m, [0.0, 0.0, -1.0])
            .map_or(0.0, |(_, sin, width)| width * model.length(m) * sin))
    }

    fn area_along(&self, id: &str, direction: Direction) -> Result<f64, String> {
        let model = self
            .model
            .as_ref()
            .map_err(|e| format!("no area: the model does not build ({e})"))?;
        let k = model
            .members
            .iter()
            .position(|m| m.id == id)
            .ok_or_else(|| format!("no area: no member \"{id}\" in the model"))?;
        // Table axes (vertical down) → structure axes (z up).
        let d = direction.table_vector();
        model.projected_area(k, [d[0], d[1], -d[2]]).ok_or_else(|| {
            let s = &model.sections[model.members[k].section].id;
            format!("no area: cross-section \"{s}\" is not in the cross-section library")
        })
    }
}

/// Whether what `governs` a part says its usage is not all there is: a
/// check not on the safe side, or a limit of the code exceeded
/// ([`ohl_member_check::marked`]).
pub fn not_safe(governs: &str) -> bool {
    ohl_member_check::marked(governs)
}

/// The class of usage `u` of what `governs` says: the core's
/// ([`ohl_structures_fe::check::classify`]), a limit of the code exceeded
/// never a pass either.
pub fn classify(u: f64, governs: &str) -> UsageClass {
    match classify_usage(u) {
        UsageClass::Over => UsageClass::Over,
        _ if not_safe(governs) => UsageClass::NotSafe,
        c => c,
    }
}

/// Case `case` of `table` as the loads of `model` (structure axes, z up):
/// a point's load at the joint carrying it (or shared to the ends of the
/// member it sits on), a joint's at that joint, a
/// member's shared half to each of its joints; rows without a value left
/// out. `self_weight`: the case's factor on the members' weight.
pub fn fe_loads(
    model: &Model,
    table: &LoadTable,
    case: &str,
    self_weight: f64,
) -> Result<Loads, String> {
    let mut nodal = Vec::new();
    // A member's load, put half on each joint, kept whole for the bending
    // it puts on the member between them (2026-11-08).
    let mut spread: Vec<(usize, [f64; 3])> = Vec::new();
    let at = |node: usize, f: [f64; 3], share: f64| NodalLoad {
        node,
        force: [f[0] * share, f[1] * share, -f[2] * share],
        moment: [0.0; 3],
    };
    // Joints and members by id (the first of an id, as a search finds
    // it): a search per row was slow on a large lattice (2026-10-26).
    let mut node_of: HashMap<&str, usize> = HashMap::with_capacity(model.nodes.len());
    for (k, n) in model.nodes.iter().enumerate() {
        node_of.entry(n.id.as_str()).or_insert(k);
    }
    let mut member_of: HashMap<&str, usize> = HashMap::with_capacity(model.members.len());
    for (k, m) in model.members.iter().enumerate() {
        member_of.entry(m.id.as_str()).or_insert(k);
    }
    for r in table.case(case).filter(|r| r.missing.is_none()) {
        match r.at {
            // An attachment point linked to no joint (decided 2026-11-15):
            // its load reaches no member, left out and said with the case
            // (not on the safe side).
            At::Point if model.unlinked_points.contains(&r.label) => {}
            At::Point => {
                // At its joint, or shared to the ends of its member.
                // With a fixed post's moment (2026-11-14): at a frame
                // joint, else left out (said with the case).
                let loads = model
                    .point_load_with(&r.label, [r.force[0], r.force[1], -r.force[2]], r.moment)
                    .ok_or_else(|| {
                        format!("point {}: no joint of the model carries it", r.label)
                    })?;
                nodal.extend(loads.loads);
            }
            At::Joint => {
                let n = node_of
                    .get(r.label.as_str())
                    .copied()
                    .ok_or_else(|| format!("no joint \"{}\" in the model", r.label))?;
                nodal.push(at(n, r.force, 1.0));
            }
            At::Member => {
                let k = member_of
                    .get(r.label.as_str())
                    .copied()
                    .ok_or_else(|| format!("no member \"{}\" in the model", r.label))?;
                let m = &model.members[k];
                nodal.push(at(m.i, r.force, 0.5));
                nodal.push(at(m.j, r.force, 0.5));
                spread.push((k, [r.force[0], r.force[1], -r.force[2]]));
            }
        }
    }
    Ok(Loads {
        nodal,
        self_weight,
        member: spread,
        prescribed: Vec::new(),
    })
}

/// A case of the load table to solve: its name, the strength factor of
/// the checks and the factor on the structure's own weight.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseToRun {
    /// The case's name in the table.
    pub name: String,
    /// Strength factor (1: none).
    pub strength: f64,
    /// Factor on the members' weight (0: none).
    pub self_weight: f64,
}

/// A joint of the solved model.
#[derive(Debug, Clone, PartialEq)]
pub struct JointResult {
    /// Id.
    pub id: String,
    /// Where it is, structure axes (z up), m.
    pub point: [f64; 3],
    /// How far it moved, m.
    pub displacement: [f64; 3],
    /// It has a support or a spring.
    pub support: bool,
}

/// A member of the solved model.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberResult {
    /// Id.
    pub id: String,
    /// Its joints (places in [`CaseResult::joints`]).
    pub ends: [usize; 2],
    /// Axial force, N (tension positive).
    pub axial: f64,
    /// Share of its capacity used (1 = 100 %); none: no capacity known.
    pub usage: Option<f64>,
    /// What governs, in words.
    pub governs: String,
    /// A cable or a tension-only member gone slack.
    pub slack: bool,
    /// A tension-only member bowed: shortened beyond its own buckling
    /// load, it carries that load (`axial`) and no more.
    pub bowed: bool,
    /// Its eccentric ends (connection shifts) in words: e, and where the
    /// moment went or that it was left out
    /// ([`ohl_structures_fe::offsets::eccentricity_words`]); none: its
    /// ends at its joints.
    pub eccentric: Option<String>,
    /// Its end forces on it at its first and second end, structure axes:
    /// `[F_x, F_y, F_z, M_x, M_y, M_z]`, N and N·m (2026-11-18: a frame
    /// member's end shear and moments in the plate checks).
    pub end_forces: [[f64; 6]; 2],
}

/// A support's reaction: the force and moment on the structure.
#[derive(Debug, Clone, PartialEq)]
pub struct ReactionResult {
    /// The joint.
    pub joint: String,
    /// Force, N, structure axes (z up).
    pub force: [f64; 3],
    /// Moment, N·m.
    pub moment: [f64; 3],
}

/// One case solved: plain data for the application.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseResult {
    /// The case.
    pub case: String,
    /// The joints, with their displacements.
    pub joints: Vec<JointResult>,
    /// The members, with their forces and usage.
    pub members: Vec<MemberResult>,
    /// The reactions.
    pub reactions: Vec<ReactionResult>,
    /// Solved in several ways: the reactions of each solve
    /// ([`CaseResult::reaction_solves`]); empty: one solve.
    pub solves: Vec<SolveReactions>,
    /// The sum of the loads (the table's and the self-weight), N,
    /// structure axes (z up).
    pub load_sum: [f64; 3],
    /// The sum of the reactions, N (in equilibrium: minus the loads).
    pub reaction_sum: [f64; 3],
    /// How it came to rest on giving ground ([`giving`]; none: none was
    /// given).
    pub settled: Option<giving::Settled>,
    /// Iterations of the solver.
    pub iterations: u64,
    /// Out-of-balance forces at the end, share of the loads.
    pub residual: f64,
    /// P-Delta included.
    pub nonlinear: bool,
    /// How long it took.
    pub took: Duration,
    /// What was left out (rows without a value, moments).
    pub notes: Vec<String>,
    /// The moment of each attachment point's offset (a rigid link from its
    /// joint, 2026-10-21): the points at an offset only, in the order of
    /// the load table.
    pub points: Vec<PointMoment>,
    /// The plates' and welds' checks (2026-11-04, [`plate_usage`]): per
    /// plate, each member's bolts in it and each weld; empty without
    /// plates (or a model of its own file).
    pub plates: Vec<PlateUsage>,
    /// The optional climbing check (`[analysis] climbing_load`, decided
    /// 2026-11-15): every member under the climbing load alone — not this
    /// case's, the same in every case, apart from the members' usage;
    /// empty when the check is off.
    pub climbing: Vec<ClimbingResult>,
}

/// One member's climbing check ([`ohl_structures_fe::check::climbing_check`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ClimbingResult {
    /// The member's id.
    pub member: String,
    /// Share of its first-yield stress used (none: not checked).
    pub usage: Option<f64>,
    /// In words.
    pub words: String,
}

/// The moment of an attachment point's offset in one case: r × F at its
/// joint ([`ohl_structures_fe::PointLoad`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PointMoment {
    /// The attachment point's label.
    pub label: String,
    /// The moment, N·m, structure axes (z up): the sum over the point's
    /// rows of the load table.
    pub moment: [f64; 3],
    /// Applied at its joint (a frame member carries it); false: left out,
    /// only trusses meet the joint ([`PointMoment::note`]).
    pub applied: bool,
    /// What was left out, in words (none: applied).
    pub note: Option<String>,
}

impl PointMoment {
    /// Its size, N·m.
    pub fn size(&self) -> f64 {
        let m = self.moment;
        (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt()
    }
}

impl CaseResult {
    /// The joint that moved most, and how far, m.
    pub fn largest_displacement(&self) -> Option<(&str, f64)> {
        self.joints
            .iter()
            .map(|j| {
                let d = j.displacement;
                (
                    j.id.as_str(),
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
                )
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The member using most of its capacity (a usage that is not a
    /// number first, never hidden).
    pub fn governing(&self) -> Option<&MemberResult> {
        self.members
            .iter()
            .filter(|m| m.usage.is_some())
            .max_by(|a, b| {
                ohl_structures_fe::check::usage_order(
                    a.usage.unwrap_or(0.0),
                    b.usage.unwrap_or(0.0),
                )
            })
    }

    /// The plate check using most (a usage that is not a number first).
    pub fn governing_plate(&self) -> Option<&PlateUsage> {
        self.plates
            .iter()
            .filter(|p| p.usage.is_some())
            .max_by(|a, b| {
                ohl_structures_fe::check::usage_order(
                    a.usage.unwrap_or(0.0),
                    b.usage.unwrap_or(0.0),
                )
            })
    }

    /// The largest out-of-balance of Σ loads + Σ reactions over the three
    /// axes, N.
    pub fn imbalance(&self) -> f64 {
        (0..3)
            .map(|k| (self.load_sum[k] + self.reaction_sum[k]).abs())
            .fold(0.0, f64::max)
    }
}

/// A case's name and its result, or why it did not solve.
pub type CaseRun = (String, Result<CaseResult, String>);

/// The finite-element model of `structure`: its own members, or the
/// `model = "….ohlfe"` it names (beside the file, in `dir`); `text` is the
/// structure file's text. A member's section is looked up in `sections`
/// first, the bolts its connections name in the bolt libraries beside it
/// (`Bolts/` in `dir`).
pub(crate) fn model_of(
    structure: &StructureType,
    text: &str,
    dir: Option<&Path>,
    sections: &SectionLibrary,
) -> Result<Model, String> {
    model_on_extension(structure, text, dir, sections, None)
}

/// The model file `file` a structure names, beside the structure's (in
/// `dir`; [`ohl_structures::file_beside`]).
pub(crate) fn model_beside(
    dir: Option<&Path>,
    file: &str,
    sections: &SectionLibrary,
) -> Result<Model, String> {
    let path = ohl_structures::file_beside(dir.unwrap_or(Path::new(".")), file)
        .map_err(|e| format!("model {e}"))?;
    Model::load_with(&path, sections)
}

/// [`model_of`] standing on height extension `extension` (none: as
/// written): its piece's joints and members with the body's, the body's
/// joints it reaches no longer supported, its legs lowered
/// ([`ohl_structures::StructureType::extended`]) — as a run on that
/// extension models it. A separate model file has no extensions (as
/// written).
pub(crate) fn model_on_extension(
    structure: &StructureType,
    text: &str,
    dir: Option<&Path>,
    sections: &SectionLibrary,
    extension: Option<&str>,
) -> Result<Model, String> {
    match &structure.model {
        Some(file) => model_beside(dir, file, sections),
        None => {
            let bolts = dir
                .map(|d| ohl_structures::bolts::BoltLibrary::beside(d).0)
                .unwrap_or_default();
            Model::from_structure_type_with_bolts(text, sections, &bolts, extension).map(|mut m| {
                // Ends seated on a splice's outer cover (level 4,
                // 2026-11-25): its thickness an offset in their checks.
                eccentricities::cover_offsets(&mut m, text, sections, &bolts);
                m
            })
        }
    }
    // A plugin's member check: found now, or the run refused.
    .and_then(|m| plugin_check::find(m, dir))
}

/// Solves `cases` of `table` on the finite-element model of `structure`
/// (`text`: its file's text, `dir`: its folder; members' sections looked
/// up in `sections` first): per case its result, or why it did not solve.
/// Err: the model does not read.
///
/// Expected cost: a few milliseconds per case for a lattice tower of a
/// few hundred members (one or two iterations first order, a few tens
/// with P-Delta). `budget` bounds each case (iterations, time, cancel).
pub fn analyse_cases(
    structure: &StructureType,
    text: &str,
    dir: Option<&Path>,
    sections: &SectionLibrary,
    table: &LoadTable,
    cases: &[CaseToRun],
    budget: &Budget,
) -> Result<Vec<CaseRun>, String> {
    let mut model = model_of(structure, text, dir, sections)?;
    // The counted self-weight where every joint is defined (stage 4.6;
    // [`analyse_structure`] says which in its notes).
    let lighter: Vec<CaseToRun>;
    let mut cases = cases;
    if structure.model.is_none() {
        let bolts = dir
            .map(|d| ohl_structures::bolts::BoltLibrary::beside(d).0)
            .unwrap_or_default();
        let sw = counted_self_weight(structure, text, sections, &bolts, None, &model);
        if let Some(f) = sw.factor {
            apply_counted(&mut model, f);
        }
        if sw.light_ratio < 1.0 {
            lighter = run::favourable_light(cases, sw.light_ratio);
            cases = &lighter[..];
        }
    }
    let solved = in_case_order(cases.len(), threads(cases.len()), |k| {
        // (No recipes here: the wind and ice on the equipment are not known.)
        let mut solved = analyse_one(&model, table, &cases[k], &Default::default(), None, budget);
        if let (Ok((r, _, _)), false) = (&mut solved, structure.equipment.is_empty()) {
            r.notes.push(
                "NOT ON THE SAFE SIDE: the structure's equipment is not in these cases (solved \
                 without their recipes, its wind and ice are not known), so the members can \
                 carry more than computed; run the structure with its load cases"
                    .into(),
            );
        }
        solved
    });
    Ok(cases
        .iter()
        .map(|c| c.name.clone())
        .zip(plugin_checked(&model, cases, solved))
        .collect())
}

/// One case solved, with its solution kept when a plugin checks the
/// members (for the one call with every case, [`plugin_checked`]), and the
/// members' forces without the foot movements when it has some.
pub(crate) type SolvedCase = Result<
    (
        CaseResult,
        Option<(
            ohl_structures_fe::Solution,
            Option<ohl_structures_fe::Solution>,
        )>,
        Option<PlainForces>,
    ),
    String,
>;

/// The members' axial forces and end forces of a solve, by member id (what
/// the joints' checks read).
pub(crate) type PlainForces = (
    std::collections::BTreeMap<String, f64>,
    plate_checks::EndForces,
);

/// The cases' results with the members checked by the plugin the model's
/// file names: **one call** for all the solved cases
/// ([`ohl_member_check::check`]); each case's members take the plugin's
/// usage and what governs, its capacity note the plugin's. A plugin that
/// fails fails every case it was to check, with its message — no other
/// method in its place. A model without a plugin: the results as solved.
pub(crate) fn plugin_checked(
    model: &Model,
    cases: &[CaseToRun],
    solved: Vec<SolvedCase>,
) -> Vec<Result<CaseResult, String>> {
    let kept: Vec<(usize, ohl_member_check::Solved)> = solved
        .iter()
        .enumerate()
        .filter_map(|(k, r)| {
            let (_, solution, _) = r.as_ref().ok()?;
            let c = cases.get(k)?;
            Some((
                k,
                ohl_member_check::Solved {
                    name: &c.name,
                    strength: c.strength,
                    self_weight: if model.analysis.self_weight {
                        c.self_weight
                    } else {
                        0.0
                    },
                    solution: &solution.as_ref()?.0,
                    moved: solution.as_ref()?.1.as_ref(),
                },
            ))
        })
        .collect();
    let checked = if kept.is_empty() {
        None
    } else {
        let list: Vec<ohl_member_check::Solved> = kept.iter().map(|(_, s)| *s).collect();
        ohl_member_check::check(model, &list)
    };
    let places: Vec<usize> = kept.iter().map(|(k, _)| *k).collect();
    drop(kept);
    let mut out: Vec<Result<CaseResult, String>> = Vec::with_capacity(solved.len());
    let mut checked = checked;
    for (k, r) in solved.into_iter().enumerate() {
        let n = places.iter().position(|p| *p == k);
        out.push(match (r, n, &mut checked) {
            (Ok((mut result, _, _)), Some(n), Some(Ok(c))) => {
                for u in c.usage.get(n).map_or(&[][..], |u| &u[..]) {
                    if let Some(m) = result.members.get_mut(u.member) {
                        m.usage = u.usage;
                        m.governs.clone_from(&u.governs);
                    }
                }
                result
                    .notes
                    .retain(|n| !n.starts_with("member capacities:"));
                result
                    .notes
                    .push(c.notes.get(n).cloned().unwrap_or_else(|| c.note.clone()));
                Ok(result)
            }
            (Ok(_), Some(_), Some(Err(e))) => Err(e.clone()),
            (r, _, _) => r.map(|(result, _, _)| result),
        });
    }
    out
}

/// Threads for `n` cases: the cores, at most one per case.
pub(crate) fn threads(n: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, |c| c.get())
        .min(n)
        .max(1)
}

/// `f` of 0..n on `threads` threads (each takes the next case when done),
/// the results in case order (2026-10-26: the cases are independent, each
/// solve the same whichever thread does it).
pub(crate) fn in_case_order<T: Send>(
    n: usize,
    threads: usize,
    f: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    if threads <= 1 || n <= 1 {
        return (0..n).map(f).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: std::sync::Mutex<Vec<(usize, T)>> = std::sync::Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= n {
                        return;
                    }
                    let r = f(k);
                    done.lock().expect("not poisoned").push((k, r));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("not poisoned");
    done.sort_by_key(|(k, _)| *k);
    done.into_iter().map(|(_, r)| r).collect()
}

/// One case solved; `extra`: loads added to the table's (the surface
/// loads on an extension's piece); `on`: the ground that gives under its
/// feet, named.
fn analyse_one(
    model: &Model,
    table: &LoadTable,
    case: &CaseToRun,
    extra: &ohl_structures_fe::Loads,
    on: Option<(&[String], &dyn giving::GivingGround)>,
    budget: &Budget,
) -> SolvedCase {
    let self_weight = if model.analysis.self_weight {
        case.self_weight
    } else {
        0.0
    };
    let mut loads = fe_loads(model, table, &case.name, self_weight)?;
    loads.nodal.extend_from_slice(&extra.nodal);
    loads.member.extend_from_slice(&extra.member);
    // The placed structure's foot movements (run::RunInput::feet): solved
    // with and without them, each member's larger usage kept.
    let moved = (!extra.prescribed.is_empty()).then(|| ohl_structures_fe::Loads {
        prescribed: extra.prescribed.clone(),
        ..loads.clone()
    });
    let mut notes = Vec::new();
    let left_out = table
        .case(&case.name)
        .filter(|r| r.missing.is_some())
        .count();
    if left_out > 0 {
        notes.push(format!(
            "NOT ALL CHECKED: {left_out} row(s){} without a value left out (no line value, no \
             area, …): the loads are too low by them, so a usage can be too; give them (the load \
             table says what each lacks)",
            state::of_case(&case.name)
        ));
    }
    // Loads at attachment points linked to no joint: left out, said.
    let unlinked: Vec<&str> = model
        .unlinked_points
        .iter()
        .filter(|l| {
            table
                .case(&case.name)
                .any(|r| r.missing.is_none() && r.at == At::Point && &r.label == *l)
        })
        .map(String::as_str)
        .collect();
    if !unlinked.is_empty() {
        notes.push(ohl_structures::unlinked_words(&unlinked));
    }
    // The moment of each attachment point's offset (a rigid link to its
    // joint), applied or left out (2026-10-21).
    let mut points: Vec<PointMoment> = Vec::new();
    for r in table
        .case(&case.name)
        .filter(|r| r.missing.is_none() && r.at == At::Point)
    {
        let Some(at) =
            model.point_load_with(&r.label, [r.force[0], r.force[1], -r.force[2]], r.moment)
        else {
            continue;
        };
        if at.moment != [0.0; 3] {
            match points.iter_mut().find(|p| p.label == r.label) {
                Some(p) => {
                    for (s, m) in p.moment.iter_mut().zip(at.moment) {
                        *s += m;
                    }
                    p.applied &= at.moment_applied;
                    if p.note.is_none() {
                        p.note.clone_from(&at.note);
                    }
                }
                None => points.push(PointMoment {
                    label: r.label.clone(),
                    moment: at.moment,
                    applied: at.moment_applied,
                    note: at.note.clone(),
                }),
            }
        }
        match at.note {
            Some(n) => notes.push(n),
            None if at.moment_applied => {
                let m = at.moment;
                notes.push(format!(
                    "attachment point {}: {} ({:.2}, {:.2}, {:.2}) kN m applied at its joint",
                    r.label,
                    if r.moment == [0.0; 3] {
                        "the moment of its offset"
                    } else {
                        "its moment (a post insulator's, with its offset's)"
                    },
                    m[0] / 1000.0,
                    m[1] / 1000.0,
                    m[2] / 1000.0
                ));
            }
            None => {}
        }
    }
    // Line forces taking a share of the spans' pull: a load assumption
    // (2026-11-10), said with the case.
    if table
        .case(&case.name)
        .any(|r| r.note.contains(ohl_structure_loads::SPAN_SHARE_ASSUMPTION))
    {
        notes.push(format!(
            "NOT ON THE SAFE SIDE: {}",
            ohl_structure_loads::SPAN_SHARE_ASSUMPTION
        ));
    }
    notes.extend(ohl_structure_loads::bare_notes(table, &case.name));
    if table.case(&case.name).any(|r| r.note.contains("moment")) {
        notes.push("moments of [[load]] are not in the table: left out".into());
    }
    let mut load_sum = [0.0, 0.0, -model.weight() * self_weight];
    for l in &loads.nodal {
        for (s, f) in load_sum.iter_mut().zip(l.force) {
            *s += f;
        }
    }
    let started = Instant::now();
    // On giving ground: the same model on springs, settled with it.
    let stood;
    let (model, settled) = match on {
        None => (model, None),
        Some((feet, ground)) => {
            let (m, ends, settled) = giving::settle(model, &loads, feet, ground, budget)?;
            loads.prescribed = ends;
            stood = m;
            (&stood, Some(settled))
        }
    };
    let (solution, usage) = ohl_structures_fe::analyse(model, &loads, case.strength, budget)
        .map_err(|e| {
            format!(
                "did not solve: {}",
                ohl_structures_fe::refusal_text(model, &e)
            )
        })?;
    // The reactions on the structure, structure axes.
    let reactions_of = |s: &ohl_structures_fe::Solution| -> Vec<ReactionResult> {
        s.reactions
            .iter()
            .map(|r| ReactionResult {
                joint: model.nodes[r.node].id.clone(),
                force: r.force,
                moment: r.moment,
            })
            .collect()
    };
    let mut plain = None;
    let (solution, usage) = match &moved {
        None => (solution, usage),
        Some(moved) => {
            let (s, with) = ohl_structures_fe::analyse(model, moved, case.strength, budget)
                .map_err(|e| {
                    format!(
                        "did not solve on its moved feet: {}",
                        ohl_structures_fe::refusal_text(model, &e)
                    )
                })?;
            notes.push(
                "on its moved feet (the measured foot movements): the members' forces with them, \
                 each member's usage the larger of with and without them"
                    .to_owned(),
            );
            plain = Some(solution);
            (s, ohl_structures_fe::feet::larger_usage(&usage, with))
        }
    };
    let took = started.elapsed();
    if let Some(note) = ohl_member_check::no_density_note(model) {
        notes.push(note);
    }
    if let Some(note) = ohl_structures_fe::dead_load_note(model) {
        notes.push(note);
    }
    if let Some(note) = ohl_structures_fe::stabilisation_note(model, &solution) {
        notes.push(note);
    }
    if let Some(note) = ohl_structures_fe::tension_only_note(model, &solution) {
        notes.push(note);
    }
    // Tension-only members kept active (their set did not settle): the
    // results are approximate; their members' `governs` say so too.
    if let Some(note) = ohl_structures_fe::kept_active_note(model, &solution) {
        notes.push(note);
    }
    if let Some(note) = ohl_structures_fe::convergence_note(&solution) {
        notes.push(note);
    }
    // Joints moved far relative to their own members (a local
    // near-mechanism; decided 2026-11-15): a warning.
    if let Some(note) = ohl_structures_fe::local_displacement_note(model, &solution) {
        notes.push(note);
    }
    // The climbing check (optional, alone: not a load case; decided
    // 2026-11-15): its own list and a note.
    let climbing_check = ohl_structures_fe::check::climbing_check(model);
    if let Some(note) = ohl_structures_fe::check::climbing_note(model, &climbing_check) {
        notes.push(note);
    } else if model.analysis.climbing_load.is_none() {
        notes.push(ohl_member_check::NO_CLIMBING_LOAD.to_owned());
    }
    let climbing = climbing_check
        .into_iter()
        .map(|c| ClimbingResult {
            member: model.members[c.member].id.clone(),
            usage: c.usage,
            words: c.words,
        })
        .collect();
    // Eccentric member ends (connection shifts, rigid end offsets): how
    // many, and those left out where only bars meet the joint.
    if let Some(note) = ohl_structures_fe::eccentricity_note(model, &solution) {
        notes.push(note);
    }
    // With a plugin's member check the note is the plugin's, put in its
    // place once every case is solved ([`plugin_checked`]).
    let method = ohl_structures_fe::check::capacity_note(model, &usage);
    notes.push(
        if model.analysis.capacity == ohl_structures_fe::CapacityMethod::Simple {
            // No design code: never a pass (2026-12-21).
            format!("{}: {method}", crate::state::NOT_SAFE_NOTE)
        } else {
            method
        },
    );
    let joints = model
        .nodes
        .iter()
        .zip(&solution.displacements)
        .map(|(n, d)| JointResult {
            id: n.id.clone(),
            point: n.point,
            displacement: [d[0], d[1], d[2]],
            support: n.is_support(),
        })
        .collect();
    // Each member's usage (the first given for it), by member: a search
    // per member was O(members²) (2026-10-26).
    let mut usage_of: Vec<Option<&_>> = vec![None; model.members.len()];
    for u in &usage {
        if let Some(slot) = usage_of.get_mut(u.member)
            && slot.is_none()
        {
            *slot = Some(u);
        }
    }
    let members = model
        .members
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let u = usage_of[k];
            MemberResult {
                id: m.id.clone(),
                ends: [m.i, m.j],
                axial: solution.members[k].axial,
                usage: u.and_then(|u| u.usage),
                governs: u.map(|u| u.governs.clone()).unwrap_or_default(),
                slack: solution.members[k].slack,
                bowed: solution.members[k].bowed,
                eccentric: ohl_structures_fe::offsets::eccentricity_words(
                    model,
                    k,
                    solution.members[k].axial,
                ),
                end_forces: ohl_structures_fe::offsets::global_end_forces(
                    model,
                    k,
                    &solution.members[k],
                ),
            }
        })
        .collect();
    let mut reaction_sum = [0.0; 3];
    let reactions = reactions_of(&solution);
    for r in &reactions {
        for (s, f) in reaction_sum.iter_mut().zip(r.force) {
            *s += f;
        }
    }
    let solves = match &plain {
        None => Vec::new(),
        Some(p) => vec![
            SolveReactions {
                solve: "on its moved feet".into(),
                reactions: reactions.clone(),
            },
            SolveReactions {
                solve: "without the foot movements".into(),
                reactions: reactions_of(p),
            },
        ],
    };
    // Kept for the plugin's one call with every case.
    let keep = model
        .capacity_plugin
        .as_ref()
        .is_some_and(|p| p.dir.is_some());
    let result = CaseResult {
        case: case.name.clone(),
        joints,
        members,
        reactions,
        solves,
        load_sum,
        reaction_sum,
        settled,
        iterations: solution.iterations,
        residual: solution.residual,
        nonlinear: solution.nonlinear,
        took,
        notes,
        points,
        plates: Vec::new(),
        climbing,
    };
    let plain_forces = plain.as_ref().map(|s| {
        let mut out = PlainForces::default();
        for (k, m) in model.members.iter().enumerate() {
            out.0.insert(m.id.clone(), s.members[k].axial);
            out.1.insert(
                m.id.clone(),
                ohl_structures_fe::offsets::global_end_forces(model, k, &s.members[k]),
            );
        }
        out
    });
    // Both solves with foot movements (the plugin takes each member's
    // larger usage of the two, as the core's methods do): (without, with).
    Ok((
        result,
        keep.then_some(match plain {
            Some(p) => (p, Some(solution)),
            None => (solution, None),
        }),
        plain_forces,
    ))
}

/// The members of `t` that look cut at an attachment point by an earlier
/// version of this program, each as its pieces
/// ([`ohl_structure_edit::links::cut_earlier`]), in line as the bracing's
/// runs take it.
pub fn members_cut_earlier(t: &ohl_structures::StructureType) -> Vec<Vec<String>> {
    let in_line = ohl_structures_fe::bracing::IN_LINE_DEG.to_radians();
    ohl_structure_edit::links::cut_earlier(t, in_line)
}

#[cfg(test)]
mod order_tests {
    /// The cases solved side by side come back in their order, each the
    /// result of its own index, whatever the threads.
    #[test]
    fn cases_come_back_in_their_order() {
        let f = |k: usize| (k, (k as f64).sqrt().to_bits());
        let one: Vec<_> = super::in_case_order(97, 1, f);
        for threads in [2, 4, 16] {
            assert_eq!(super::in_case_order(97, threads, f), one);
        }
        assert!(super::in_case_order(0, 4, f).is_empty());
    }
}
