// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A whole run of the structure application's results: the cases of a
//! load table solved on the structure standing on an extension (or as
//! written), with the finite-element model and, for a structure with a
//! pole, the pole check — the same model and the same pole check the line
//! uses for a placed structure (`ohl_loads::analysis`).
//!
//! - **The model on the extension**: a structure with its own members is
//!   solved on [`Model::from_structure_type_extended`] (the extension's
//!   piece added, the joints it reaches unsupported, legs lowered); a
//!   `model = "….ohlfe"` has no extensions and is solved as written (a
//!   note says so), as in the line.
//! - **Surface loads on the extension's piece**: a pressure on `members =
//!   "all"` of a case acts on the extension's own members too (the load
//!   table lists the body as written): pressure × the member's projected
//!   area × the load's factor, half to each joint — the rule of the
//!   table's surface rows. The piece's members are what the wind blows on
//!   below the feet; the body above stands `dz` higher, which changes no
//!   force (the pressure does not depend on the height).
//! - **The case's loads on the structure itself on the piece**
//!   (`[load_case.structure]`, 2026-10-25): its wind on the body acts on
//!   the piece's members as on the body (the member wind with the section
//!   library's wind factors on the model on the extension, iced members
//!   wider), its ice and weight per metre on the piece's members it picks
//!   (every member, or those named); a note per load. The point loads and
//!   line forces are rows at points, as the body's.
//! - **The pole check** ([`ohl_loads::pole::PoleCase`], the line's
//!   `pole` check): the case's point rows at the structure's points as
//!   written above the feet (the pole and its loads rise together on an
//!   extension: the moments about the pole's own ground line are the
//!   same, those at the real ground larger: marked not on the safe side),
//!   the horizontal pressures of the case's surface loads on
//!   `members = "all"` and of its wind on the body (pressure × factor,
//!   from its direction) as the wind pressure on the pole (times the
//!   pole's drag), the case's strength factor, P-Delta when the pole gives
//!   its modulus. The case's ice on **every member** is on the shaft too
//!   (since 2026-12-21; before, left out): its weight on the pole's axis
//!   and the shaft wider for the wind, by the line's own function
//!   ([`ohl_loads::pole::PoleCase`]), so the same case gives the same usage
//!   in both applications; an ice on members named is on those only
//!   ([`ice_on_shaft`]).
//! - **The placed structure's measured foot movements** (line-values
//!   version 11, decided 2026-11-16; [`RunInput::feet`]): put on the
//!   model's supports by the line's rule ([`ohl_structures_fe::feet`]) —
//!   each member's larger usage of with and without them, said; a pole's
//!   tilted base leans it (the larger usage of leaning and upright).

use std::path::Path;

use ohl_core::budget::Budget;
use ohl_structures_fe::check::usage_order;

use crate::state::{Check, State, check_state};
use ohl_loads::IceOn;
use ohl_loads::equipment;
use ohl_loads::pole::{CaseCheck, CaseDemand, PoleCase, ShaftIce, check_demands};
use ohl_sections::SectionLibrary;
use ohl_structure_loads::{At, LoadCaseRecipe, LoadTable, Pick};
use ohl_structures::StructureType;
use ohl_structures::bolts::BoltLibrary;
use ohl_structures_fe::{Model, NodalLoad, Pole, PoleLoad};

use crate::giving::{Giving, GivingGround, Settled, foot_twist, ground_leaning, settle_pole};
use crate::support_solves::{ground_bending_stiffness, ground_forces};
use crate::{CaseResult, CaseToRun, GroundForces, analyse_one};

/// What a run solves.
pub struct RunInput<'a> {
    /// The structure.
    pub structure: &'a StructureType,
    /// Its file's text.
    pub text: &'a str,
    /// Its folder (a `model = "….ohlfe"` or a pole file it names).
    pub dir: Option<&'a Path>,
    /// The section library (members' sections looked up here first).
    pub sections: &'a SectionLibrary,
    /// The load table.
    pub table: &'a LoadTable,
    /// The recipes of the cases (their surface loads; may be empty).
    pub recipes: &'a [LoadCaseRecipe],
    /// The cases to solve.
    pub cases: &'a [CaseToRun],
    /// The extension the structure stands on (none: as written).
    pub extension: Option<&'a str>,
    /// The bolt library its connections' bolts are looked up in (none:
    /// the libraries in `Bolts/` beside it, in `dir`; no `dir`: none).
    pub bolts: Option<&'a BoltLibrary>,
    /// The placed structure's measured foot movements (from the line;
    /// none: as designed).
    pub feet: Option<&'a ohl_structure_loads::PlacedFeet>,
    /// The placed structure's legs chosen one by one (from the line;
    /// decided 2026-12-13; none or empty: the legs as the extension makes
    /// them): each chosen leg's support lower along its leg member
    /// ([`ohl_structures::StructureType::extended_legs`]), the attachment
    /// points where they were.
    pub legs: Option<&'a ohl_structures::LegChoice>,
}

/// The foot movements of `input` as the engine takes them (empty: none).
fn foot_moves(input: &RunInput) -> Vec<ohl_structures_fe::feet::FootMove> {
    input
        .feet
        .map(|f| {
            f.feet
                .iter()
                .map(|x| ohl_structures_fe::feet::FootMove {
                    joint: x.joint.clone(),
                    displacement: x.displacement(),
                })
                .filter(|x| x.displacement != [0.0; 6])
                .collect()
        })
        .unwrap_or_default()
}

/// A section the model uses.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionUse {
    /// Id.
    pub id: String,
    /// Its material in the section library (none: the structure's own
    /// `[[section]]` table).
    pub material: Option<String>,
    /// Area, m².
    pub area: f64,
    /// Young's modulus, Pa.
    pub elasticity: f64,
    /// Yield strength, Pa.
    pub yield_strength: Option<f64>,
    /// Weight per metre, N/m.
    pub weight: f64,
    /// Members with it.
    pub members: usize,
    /// Their length, m.
    pub length: f64,
}

/// The pole the check reads.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleInfo {
    /// Id.
    pub id: String,
    /// Material (wood, steel, …).
    pub material: String,
    /// Height above the ground line, m.
    pub height: f64,
    /// Diameter at the ground line, m.
    pub ground_diameter: f64,
    /// At the top, m.
    pub top_diameter: f64,
    /// Drag factor on the wind pressure the check takes (the pole's, else
    /// [`ohl_structures_fe::pole::Pole::drag_factor`]).
    pub drag: f64,
    /// The moment capacity at the ground line, N·m.
    pub ground_capacity: f64,
    /// Its bending stiffness E·I at the ground line, N·m² (none: no
    /// elasticity given), for its foundation.
    pub ground_bending_stiffness: Option<f64>,
}

/// One case's pole check.
#[derive(Debug, Clone, PartialEq)]
pub struct PoleResult {
    /// Share of the capacity used (1 = 100 %; infinite: the pole buckles).
    pub usage: f64,
    /// Height of the governing section above the ground line, m.
    pub height: f64,
    /// Bending moment there, with P-Delta where computed, N·m.
    pub moment: f64,
    /// Capacity there (before the strength factor), N·m.
    pub capacity: f64,
    /// Ground-line moment, first order, N·m.
    pub ground_moment: f64,
    /// Of which the wind on the pole, N·m.
    pub wind_moment: f64,
    /// What the moment at the governing height is times its first-order one,
    /// by P-Delta (1: nothing added, or not computed).
    pub amplification: f64,
    /// Whether P-Delta was computed.
    pub p_delta: bool,
    /// The wind pressure on the pole, Pa, structure axes (x, y).
    pub wind: [f64; 2],
    /// What governs, in words.
    pub governs: String,
    /// What was left out.
    pub notes: Vec<String>,
    /// The force and moment at the ground line as vectors, for a
    /// foundation (none: the pole buckles, or its base is tilted by the
    /// line's foot movements, or leans on giving ground: then
    /// [`PoleResult::tilted`]).
    pub ground: Option<GroundForces>,
    /// On a base that leans, the force and moment at the ground line leaning
    /// and upright, each with its own P-Delta (none: it does not lean, or it
    /// buckles in one of the two).
    pub tilted: Option<[GroundForces; 2]>,
    /// How it came to rest on giving ground (none: none was given).
    pub settled: Option<Settled>,
    /// Beside [`PoleResult::ground`] and [`PoleResult::tilted`], where the
    /// loads of the pole's equipment act as the case has them: the forces at
    /// the ground line in the other ways they can act (2026-12-27; empty: no
    /// equipment).
    pub others: Vec<WayGround>,
}

/// What a pole puts on its ground line in one more way the loads of its
/// equipment can act ([`ohl_loads::equipment::ways`]).
#[derive(Debug, Clone, PartialEq)]
pub struct WayGround {
    /// Which, in words.
    pub way: String,
    /// As [`PoleResult::ground`].
    pub ground: Option<GroundForces>,
    /// As [`PoleResult::tilted`].
    pub tilted: Option<[GroundForces; 2]>,
}

/// One case of a run: the finite-element results (none: the structure has
/// no members) and the pole check (none: no pole).
#[derive(Debug, Clone, PartialEq)]
pub struct StructureCase {
    /// The case.
    pub name: String,
    /// Finite-element results, or why the case did not solve.
    pub fe: Option<Result<CaseResult, String>>,
    /// The pole check, or why it could not run.
    pub pole: Option<Result<PoleResult, String>>,
}

impl StructureCase {
    /// The largest usage of the case over its checks (an error: infinite).
    pub fn usage(&self) -> Option<f64> {
        let fe = match &self.fe {
            Some(Ok(r)) => {
                let m = r.governing().and_then(|g| g.usage);
                let p = r.governing_plate().and_then(|g| g.usage);
                match (m, p) {
                    (Some(a), Some(b)) => {
                        Some(if ohl_structures_fe::check::usage_order(b, a).is_gt() {
                            b
                        } else {
                            a
                        })
                    }
                    (a, b) => a.or(b),
                }
            }
            Some(Err(_)) => Some(f64::INFINITY),
            None => None,
        };
        let pole = match &self.pole {
            Some(Ok(p)) => Some(p.usage),
            Some(Err(_)) => Some(f64::INFINITY),
            None => None,
        };
        match (fe, pole) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }
}

/// A check over every case: its largest usage and the case governing.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckSummary {
    /// The check: `members` (finite elements), `plates` (the plates and
    /// welds at the joints) or `pole`.
    pub check: &'static str,
    /// The largest usage (none: no case gives one).
    pub usage: Option<f64>,
    /// The case governing.
    pub case: String,
    /// What governs there, in words.
    pub governs: String,
    /// Cases where the check did not run, with why.
    pub failed: Vec<(String, String)>,
    /// `plates`: the rows at ends left for a hand detail, counted apart
    /// (O44 L34, question 72; [`crate::hand_rows`]); empty otherwise.
    pub hand: crate::hand_rows::HandCount,
    /// What the check comes to over every part of it in every case
    /// ([`crate::state`]): the usage above is the most used part's alone.
    pub state: State,
}

/// A run's answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StructureRun {
    /// The extension stood on (none: as written).
    pub extension: Option<String>,
    /// The extension's `dz`, m (0: none).
    pub dz: f64,
    /// What applies to every case (the model as written on an extension,
    /// …).
    pub notes: Vec<String>,
    /// The sections the model uses, in the model's order.
    pub sections: Vec<SectionUse>,
    /// The pole (none: no pole).
    pub pole: Option<Result<PoleInfo, String>>,
    /// The cases.
    pub cases: Vec<StructureCase>,
    /// The structure's counted mass entered the self-weight (every joint
    /// defined, joint details stage 4.6; where it governs the envelope, or
    /// alone when asked for); which and why is in [`Self::notes`].
    pub counted_self_weight: bool,
    /// The members' self-weight is off (`[analysis] self_weight = false`):
    /// no case has it, whatever its factor.
    pub no_self_weight: bool,
    /// The structure's weight and quantities: counted by the run where
    /// every joint is defined; filled by a report where it has joint
    /// details (none: not counted).
    pub quantities: Option<ohl_bom::structure::StructureBom>,
    /// The estimated eccentricities used (O45 A2; none: the option is off
    /// or not applied — the notes say why).
    pub estimates: Option<crate::eccentricities::EstimateUse>,
}

impl StructureRun {
    /// Per check (members, pole) the largest usage over the cases and the
    /// case governing.
    pub fn checks(&self) -> Vec<CheckSummary> {
        let mut out = Vec::new();
        let any_fe = self.cases.iter().any(|c| c.fe.is_some());
        let any_pole = self.cases.iter().any(|c| c.pole.is_some());
        if any_fe {
            let mut s = CheckSummary {
                check: "members",
                usage: None,
                case: String::new(),
                governs: String::new(),
                failed: Vec::new(),
                hand: Default::default(),
                state: check_state(&self.cases, Check::Members),
            };
            for c in &self.cases {
                match &c.fe {
                    Some(Ok(r)) => {
                        if let Some(g) = r.governing()
                            && let Some(u) = g.usage
                            && s.usage.is_none_or(|w| usage_order(u, w).is_gt())
                        {
                            s.usage = Some(u);
                            s.case = c.name.clone();
                            s.governs = format!("member {} ({})", g.id, g.governs);
                        }
                    }
                    Some(Err(e)) => s.failed.push((c.name.clone(), e.clone())),
                    None => {}
                }
            }
            out.push(s);
        }
        // The plates and welds (2026-11-04): with the finite-element
        // results.
        if self
            .cases
            .iter()
            .any(|c| matches!(&c.fe, Some(Ok(r)) if !r.plates.is_empty()))
        {
            let mut s = CheckSummary {
                check: "plates",
                usage: None,
                case: String::new(),
                governs: String::new(),
                failed: Vec::new(),
                hand: Default::default(),
                state: check_state(&self.cases, Check::Plates),
            };
            for c in &self.cases {
                // Parts a plugin did not check: the check did not run
                // for them — never a pass.
                if let Some(Ok(r)) = &c.fe {
                    let bare: Vec<&crate::PlateUsage> = r
                        .plates
                        .iter()
                        .filter(|p| p.usage.is_none() && p.governs.starts_with("NOT CHECKED by"))
                        .collect();
                    if let Some(first) = bare.first() {
                        s.failed.push((
                            c.name.clone(),
                            format!("{} part(s) {}", bare.len(), first.governs),
                        ));
                    }
                }
                if let Some(Ok(r)) = &c.fe
                    && let Some(g) = r.governing_plate()
                    && let Some(u) = g.usage
                    && s.usage.is_none_or(|w| usage_order(u, w).is_gt())
                {
                    s.usage = Some(u);
                    s.case = c.name.clone();
                    s.governs = format!("joint {}, {} ({})", g.joint, g.what(), g.governs);
                    // (Question 72) Said where it is at an end left for
                    // a hand detail: the usage kept.
                    if !g.hand.is_empty() {
                        s.governs.push_str(&format!(
                            " — {} ({})",
                            crate::hand_rows::LEFT_FOR_HAND,
                            g.hand.join(", ")
                        ));
                    }
                }
            }
            s.hand = crate::hand_rows::hand_count(self.cases.iter().filter_map(|c| match &c.fe {
                Some(Ok(r)) => Some((c.name.as_str(), r.plates.as_slice())),
                _ => None,
            }));
            out.push(s);
        }
        if any_pole {
            let mut s = CheckSummary {
                check: "pole",
                usage: None,
                case: String::new(),
                governs: String::new(),
                failed: Vec::new(),
                hand: Default::default(),
                state: check_state(&self.cases, Check::Pole),
            };
            for c in &self.cases {
                match &c.pole {
                    Some(Ok(p)) if s.usage.is_none_or(|w| usage_order(p.usage, w).is_gt()) => {
                        s.usage = Some(p.usage);
                        s.case = c.name.clone();
                        s.governs = p.governs.clone();
                    }
                    Some(Err(e)) => s.failed.push((c.name.clone(), e.clone())),
                    _ => {}
                }
            }
            out.push(s);
        }
        out
    }
}

/// The cases of `table` to solve (`only`: that one; none: every case),
/// each with the strength and self-weight factors of its recipe in
/// `recipes` (1 when it has none: `model` and typed cases).
pub fn cases_to_run(
    table: &LoadTable,
    recipes: &[LoadCaseRecipe],
    only: Option<&str>,
) -> Vec<CaseToRun> {
    table
        .cases()
        .into_iter()
        .filter(|c| only.is_none_or(|o| o == *c))
        .map(|c| {
            let recipe = recipes.iter().find(|r| r.name == c);
            CaseToRun {
                name: c.to_owned(),
                strength: recipe.map_or(1.0, |r| r.strength),
                self_weight: recipe.map_or(1.0, |r| r.self_weight_factor()),
            }
        })
        .collect()
}

/// The structure has a finite-element model: its own members or a
/// `model = "….ohlfe"`.
pub fn has_model(structure: &StructureType) -> bool {
    structure.model.is_some() || !structure.members.is_empty()
}

/// The legs `input`'s placed structure chooses one by one (none: none).
fn legs_chosen<'a>(input: &RunInput<'a>) -> Option<&'a ohl_structures::LegChoice> {
    input.legs.filter(|l| !l.is_empty())
}

/// The legs `legs` in words ("leg A +1.5, leg C +0.5").
fn legs_words(legs: &ohl_structures::LegChoice) -> String {
    legs.iter()
        .map(|(l, n)| format!("leg {l} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The note of a run of a type whose model is a separate file `file`
/// while the placed structure chooses its legs `legs` one by one: they are
/// left out, NOT ON THE SAFE SIDE (what is left out, why it can be unsafe,
/// what makes it safe — as the line's structure check says it).
fn legs_left_out_note(file: &str, legs: &ohl_structures::LegChoice) -> String {
    format!(
        "NOT ON THE SAFE SIDE: the legs chosen one by one ({}) are not in the model file {file} \
         (a separate model file has no leg extensions): solved with its legs as written. Left \
         out: the longer legs' members and the lower supports. Why it can be unsafe: a longer \
         leg is a longer, more slender member in compression and moves the support reactions; \
         its buckling and the footing forces may be larger than shown. What makes it safe: a \
         model with its members in the type's own file (the legs are then modelled), or \
         checking the longest leg by hand.",
        legs_words(legs)
    )
}

/// The model of `input`'s structure on its extension (with its placed
/// legs, [`RunInput::legs`]), with what applies to every case.
pub(crate) fn model_on(input: &RunInput) -> (Result<Model, String>, Vec<String>) {
    let s = input.structure;
    let mut notes = Vec::new();
    let legs = legs_chosen(input);
    let model = match &s.model {
        Some(file) => {
            if let Some(e) = input.extension {
                notes.push(format!(
                    "extension {e}: the model file {file} has no extensions — solved as written \
                     (as in the line)"
                ));
            }
            if let Some(legs) = legs {
                notes.push(legs_left_out_note(file, legs));
            }
            crate::model_beside(input.dir, file, input.sections)
        }
        None => {
            if let Some(e) = input.extension.and_then(|e| s.extension(e))
                && !e.changes_model()
            {
                notes.push(format!(
                    "extension {}: no piece and no legs — the model as written, standing {} m \
                     higher (no force changes)",
                    e.name,
                    e.dz.si()
                ));
            }
            let beside;
            let bolts = match (input.bolts, input.dir) {
                (Some(b), _) => b,
                (None, Some(dir)) => {
                    beside = BoltLibrary::beside(dir).0;
                    &beside
                }
                (None, None) => {
                    beside = BoltLibrary::default();
                    &beside
                }
            };
            if let Some(legs) = legs {
                notes.push(format!(
                    "legs chosen one by one in the line: {} — modelled: each chosen leg's \
                     support lower along its leg member, the attachment points where they were",
                    legs_words(legs)
                ));
            }
            Model::from_structure_type_placed(
                input.text,
                input.sections,
                bolts,
                input.extension,
                legs.unwrap_or(&ohl_structures::LegChoice::new()),
            )
            .map(|mut m| {
                // Ends seated on a splice's outer cover (level 4,
                // 2026-11-25): its thickness an offset in their checks.
                notes.extend(crate::eccentricities::cover_offsets(
                    &mut m,
                    input.text,
                    input.sections,
                    bolts,
                ));
                m
            })
        }
    };
    // A plugin's member check: found now, or the run refused.
    let model = model.and_then(|m| crate::plugin_check::find(m, input.dir));
    (model, notes)
}

/// The bolt libraries of `input`: its own, else those beside its folder.
fn bolts_of<'a>(input: &RunInput<'a>) -> std::borrow::Cow<'a, BoltLibrary> {
    match (input.bolts, input.dir) {
        (Some(b), _) => std::borrow::Cow::Borrowed(b),
        (None, Some(dir)) => std::borrow::Cow::Owned(BoltLibrary::beside(dir).0),
        (None, None) => std::borrow::Cow::Owned(BoltLibrary::default()),
    }
}

/// `cases` with the self-weight factor of those below 1 (the weight
/// favourable) × `light_ratio` (the light count over the heavy count,
/// stage 4.6).
pub(crate) fn favourable_light(cases: &[CaseToRun], light_ratio: f64) -> Vec<CaseToRun> {
    cases
        .iter()
        .map(|c| CaseToRun {
            self_weight: if c.self_weight < 1.0 {
                c.self_weight * light_ratio
            } else {
                c.self_weight
            },
            ..c.clone()
        })
        .collect()
}

/// The sections `model` uses, with their members' count and length.
fn sections_of(model: &Model) -> Vec<SectionUse> {
    model
        .sections
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let members: Vec<_> = model.members.iter().filter(|m| m.section == k).collect();
            SectionUse {
                id: s.id.clone(),
                material: s.profile.as_ref().and_then(|p| p.material.clone()),
                area: s.area,
                elasticity: s.e,
                yield_strength: s.yield_strength,
                weight: s.weight(),
                members: members.len(),
                length: members.iter().map(|m| model.length(m)).sum(),
            }
        })
        .collect()
}

/// The surface loads of case `name` on every member: (pressure × factor,
/// unit vector in structure axes, the load's number).
pub(crate) fn pressures_on_all(
    recipes: &[LoadCaseRecipe],
    name: &str,
) -> Vec<(f64, [f64; 3], usize)> {
    recipes
        .iter()
        .filter(|r| r.name == name)
        .flat_map(|r| r.loads.iter().enumerate())
        .filter(|(_, l)| matches!(l.members, Some(Pick::All)))
        .filter_map(|(k, l)| {
            let p = l.pressure? * l.scale();
            let d = l.direction?.table_vector();
            Some((p, [d[0], d[1], -d[2]], k + 1))
        })
        .collect()
}

/// The loads of case `name` on the extension's own members of `model`
/// (`ids`, none: no loads): the surface loads on members `"all"`
/// ([`piece_loads`]) and the case's own loads on the structure
/// ([`piece_part_loads`]), as on the body — the run on an extension's and
/// the member sizer's on it (`crate::sizing::forces`) alike.
pub(crate) fn piece_extra(
    model: &Model,
    ids: &[String],
    recipes: &[LoadCaseRecipe],
    name: &str,
    sections: &SectionLibrary,
    extension: &str,
    notes: &mut Vec<String>,
) -> ohl_structures_fe::Loads {
    if ids.is_empty() {
        return Default::default();
    }
    let mut l = piece_loads(model, ids, recipes, name, extension, notes);
    let more = piece_part_loads(
        model,
        ids,
        recipes.iter().find(|r| r.name == name),
        sections,
        extension,
        notes,
    );
    l.nodal.extend(more.nodal);
    l.member.extend(more.member);
    l
}

/// The surface loads of case `name` on members `"all"` put on the
/// extension's own members of `model` (`ids`): half to each joint, with a
/// note per load.
fn piece_loads(
    model: &Model,
    ids: &[String],
    recipes: &[LoadCaseRecipe],
    name: &str,
    extension: &str,
    notes: &mut Vec<String>,
) -> ohl_structures_fe::Loads {
    let mut out = ohl_structures_fe::Loads::default();
    for (p, d, number) in pressures_on_all(recipes, name) {
        let (mut total, mut on, mut no_area) = ([0.0; 3], 0, 0);
        for id in ids {
            let Some(k) = model.members.iter().position(|m| &m.id == id) else {
                continue;
            };
            let Some(a) = model.projected_area(k, d) else {
                no_area += 1;
                continue;
            };
            let f = d.map(|x| x * p * a);
            for node in [model.members[k].i, model.members[k].j] {
                out.nodal.push(NodalLoad {
                    node,
                    force: f.map(|x| 0.5 * x),
                    moment: [0.0; 3],
                });
            }
            out.member.push((k, f));
            for (t, x) in total.iter_mut().zip(f) {
                *t += x;
            }
            on += 1;
        }
        let size = total.iter().map(|x| x * x).sum::<f64>().sqrt();
        notes.push(format!(
            "extension {extension}: the pressure of load {number} also on its {on} member(s), \
             {:.2} kN{}",
            size / 1000.0,
            if no_area > 0 {
                format!(
                    "; NOT ALL CHECKED: {no_area} of its members without an area (not in the \
                     cross-section library) left out, the load too low by them"
                )
            } else {
                String::new()
            }
        ));
    }
    out
}

/// The case's own loads on the structure (`[load_case.structure]`) on the
/// extension's own members of `model` (`ids`), as on the body: its wind
/// (the member wind with the section library's wind factors, pressure ×
/// factor, iced members wider) and its ice and weight per metre (on the
/// piece's members it picks: every member, or those named), half to each
/// joint, with a note per load. A wind whose pressure the line does not
/// give (a `pressure_of` not resolved) is said and left out.
fn piece_part_loads(
    model: &Model,
    ids: &[String],
    recipe: Option<&LoadCaseRecipe>,
    sections: &SectionLibrary,
    extension: &str,
    notes: &mut Vec<String>,
) -> ohl_structures_fe::Loads {
    let mut out = ohl_structures_fe::Loads::default();
    let Some(own) = recipe.and_then(|r| r.structure.as_ref()) else {
        return out;
    };
    let piece: Vec<usize> = ids
        .iter()
        .filter_map(|id| model.members.iter().position(|m| &m.id == id))
        .collect();
    let mut half = |k: usize, f: [f64; 3]| {
        for node in [model.members[k].i, model.members[k].j] {
            out.nodal.push(NodalLoad {
                node,
                force: f.map(|x| 0.5 * x),
                moment: [0.0; 3],
            });
        }
        out.member.push((k, f));
    };
    if !own.wind.is_empty() {
        let setup = ohl_structures_fe::wind::MemberWindSetup::new(
            model,
            sections.wind.as_ref(),
            ohl_member_check::load_values::wind(),
        );
        let extra: Vec<f64> = model.members.iter().map(|m| own.widening(&m.id)).collect();
        // How much higher over the ground than drawn: the feet of the piece
        // are below the body's.
        let raised = model.nodes.iter().map(|n| -n.point[2]).fold(0.0, f64::max);
        for (k, w) in own.wind.iter().enumerate() {
            let Some(p) = w.pressure else {
                notes.push(format!(
                    "NOT ALL CHECKED: extension {extension}: wind {} takes the pressure of {} — \
                     the line gives none: not on its members, the load too low by it",
                    k + 1,
                    w.pressure_of.as_deref().unwrap_or("—")
                ));
                continue;
            };
            let t = w.from.towards();
            let mut total = [0.0; 3];
            let mut on = |k: usize, f: [f64; 3]| {
                if piece.contains(&k) {
                    for (s, x) in total.iter_mut().zip(f) {
                        *s += x;
                    }
                    half(k, f);
                }
            };
            if w.includes_shape {
                let faces = if w.lee < 1.0 {
                    ohl_structures_fe::wind::faces(model)
                } else {
                    Vec::new()
                };
                let body = crate::shape_wind::on_body(
                    model,
                    &faces,
                    &[],
                    &ohl_structure_loads::ShapeWind::of(w, p),
                    &extra,
                    raised,
                );
                for (k, f) in body.members.into_iter().enumerate() {
                    if let Some(f) = f {
                        on(k, f);
                    }
                }
            } else {
                let wind = setup.wind_iced(p * w.factor, [t[0], t[1], -t[2]], &extra);
                for (row, r) in wind.members.iter().enumerate() {
                    on(r.member, wind.member_force(row));
                }
            }
            notes.push(format!(
                "extension {extension}: wind {} ({}) also on its {} member(s), {:.2} kN \
                 (NOT ON THE SAFE SIDE: the piece's gusset plates not in it, so its wind is too \
                 low; not taken yet: keep a margin)",
                k + 1,
                ohl_structure_loads::wind_text(w),
                piece.len(),
                total.iter().map(|x| x * x).sum::<f64>().sqrt() / 1000.0
            ));
        }
    }
    for (k, snow) in own.snow.iter().enumerate() {
        let (mut total, mut on) = (0.0, 0);
        for &m in &piece {
            let member = &model.members[m];
            if !snow.on(&member.id) {
                continue;
            }
            // On its plan: its width seen from above × its length on the
            // ground (a vertical member none).
            if let Some((_, sin, width)) = model.across(member, [0.0, 0.0, -1.0]) {
                let f = snow.load * width * model.length(member) * sin * snow.factor;
                half(m, [0.0, 0.0, -f]);
                total += f;
                on += 1;
            }
        }
        if on > 0 {
            notes.push(format!(
                "extension {extension}: snow {} ({}) also on its {on} member(s), {:.2} kN",
                k + 1,
                ohl_structure_loads::snow_text(snow),
                total / 1000.0
            ));
        }
    }
    for (k, ice) in own.ice.iter().enumerate() {
        let (mut total, mut on, mut without) = (0.0, 0, 0);
        for &m in &piece {
            if !ice.on(&model.members[m].id) {
                continue;
            }
            let perimeter = model.sections[model.members[m].section]
                .profile
                .as_ref()
                .map(crate::outline_perimeter);
            match ice.weight_per_metre(perimeter) {
                Ok(w) => {
                    let f = w * model.length(&model.members[m]) * ice.factor;
                    // Down: −z in structure axes.
                    half(m, [0.0, 0.0, -f]);
                    total += f;
                    on += 1;
                }
                Err(_) => without += 1,
            }
        }
        if on + without > 0 {
            notes.push(format!(
                "extension {extension}: ice {} ({}) also on its {on} member(s), {:.2} kN{}",
                k + 1,
                ohl_structure_loads::ice_text(ice),
                total / 1000.0,
                if without > 0 {
                    format!(
                        "; NOT ALL CHECKED: {without} of its members without an outline (not in \
                         the cross-section library) left out, the load too low by them"
                    )
                } else {
                    String::new()
                }
            ));
        }
    }
    out
}

/// Whether an ice of a case is on the pole's shaft too (2026-12-21), with
/// what to say of it: "every member" is the whole structure, the pole with
/// it; members named are those only, where each is a member of the
/// structure (`members`); a name that is none (the pole has no name of its
/// own to give) is taken for the pole: on the safe side.
pub(crate) fn ice_on_shaft(on: &Pick, members: &[String]) -> (bool, String) {
    match on {
        Pick::All => (true, "on the shaft too".into()),
        Pick::These(ids) => match ids.iter().find(|id| !members.contains(id)) {
            None => (
                false,
                "not on the shaft: the case puts it on the members named only (every member: \
                 the pole too)"
                    .into(),
            ),
            Some(id) => (
                true,
                format!(
                    "on the shaft too: \"{id}\" is no member of the structure, so taken for the \
                     pole (on the safe side)"
                ),
            ),
        },
    }
}

/// A pole without an elasticity: what every case's check leaves out, why it
/// can be unsafe and what makes it safe (none: it has one). Each case's
/// `governs` carries the check's own short mark besides.
fn first_order_note(pole: &Pole) -> Option<String> {
    pole.elasticity.is_none().then(|| {
        format!(
            "NOT ON THE SAFE SIDE: pole {} has no elasticity, so the bending from its lean is left \
             out (P-Delta): loaded, a pole leans and its vertical loads and own weight then stand \
             off its foot and bend it more. The moments are first order and the usage too low, the \
             more the slenderer the pole and the heavier its loads. To make it safe, type the \
             elasticity (Design › Pole design, or the pole file), or choose a cross-section whose \
             material gives it",
            pole.id
        )
    })
}

/// What the pole check of a case takes in one way its equipment's loads can
/// act, before its check.
struct PoleCaseIn {
    /// Which way, in words (empty: all of them as the case has them).
    way: String,
    /// The forces at the ground line leaning and upright, where it leans.
    tilted: Option<[GroundForces; 2]>,
    /// What twists its foot upright, the pole bent (none: it leans, or has
    /// no elasticity).
    twist: Option<Result<f64, String>>,
    /// How it came to rest on giving ground.
    settled: Option<Settled>,
    /// What the case asks of the pole (or why it cannot).
    demand: Result<CaseDemand, String>,
    /// The case, for the forces at the ground line.
    on_pole: PoleCase,
    wind: [f64; 2],
    notes: Vec<String>,
}

/// What case `case` asks of the pole with the rows of `table`, as the
/// line's own pole check ([`ohl_loads::pole::PoleCase`]), in every way its
/// equipment's loads can act ([`equipment::ways`]). `members`: the ids of the
/// structure's members (an ice on some of them only).
fn pole_case(
    input: &RunInput,
    pole: &Pole,
    case: &CaseToRun,
    members: &[String],
    ground: Option<&dyn GivingGround>,
    budget: &Budget,
) -> Vec<PoleCaseIn> {
    let t = input.structure;
    let mut notes = Vec::new();
    // The pole's own weight in the P-Delta model times the case's
    // self-weight factor, as the members' (physics review 2026-10-26).
    let mut on_pole = PoleCase::new(case.strength, case.self_weight);
    // On an extension its real ground is lower (2026-12-21).
    on_pole.raised = input
        .extension
        .and_then(|e| t.extension(e))
        .map_or(0.0, |e| e.dz.si());
    let mut elsewhere = 0;
    // A fixed post's moment at a point (2026-11-14): taken there, bending
    // and twisting the pole below it (2026-11-25; before, left out and
    // said NOT ON THE SAFE SIDE).
    let moments: Vec<&str> = input
        .table
        .case(&case.name)
        .filter(|r| {
            r.missing.is_none()
                && r.moment != [0.0; 3]
                && matches!(r.at, At::Point)
                && t.load_local(&r.label, None).is_some()
        })
        .map(|r| r.label.as_str())
        .collect();
    if !moments.is_empty() {
        notes.push(format!(
            "the moment of a post insulator at {} taken at its point (it bends and twists the \
             pole below it)",
            moments.join(", ")
        ));
    }
    for r in input.table.case(&case.name).filter(|r| r.missing.is_none()) {
        match r.at {
            // (A wire clamped on the pole too: its load comes under its own
            // label, 2026-12-22.)
            At::Point => match t.load_local(&r.label, None) {
                Some(point) => on_pole.loads.push(PoleLoad {
                    point,
                    force: [r.force[0], r.force[1], -r.force[2]],
                    moment: r.moment,
                }),
                None => notes.push(format!(
                    "NOT ALL CHECKED: point {}: not a point of the structure: its load is left \
                     out, so the pole can carry more than computed",
                    r.label
                )),
            },
            // The pole's own wind or ice, below ("on the pole's shaft").
            At::Member if r.label.is_empty() && r.force == [0.0; 3] => {}
            At::Joint | At::Member => elsewhere += 1,
        }
    }
    if elsewhere > 0 {
        notes.push(format!(
            "{}{elsewhere} row(s) on joints or members: not on the pole{}",
            if has_model(t) {
                ""
            } else {
                "NOT ALL CHECKED: "
            },
            if has_model(t) {
                " (in the finite-element model)"
            } else {
                ", left out: it can carry more than computed; put them at points"
            }
        ));
    }
    let missing = input
        .table
        .case(&case.name)
        .filter(|r| r.at == At::Point && r.missing.is_some())
        .count();
    if missing > 0 {
        notes.push(format!(
            "NOT ALL CHECKED: {missing} row(s) at points{} without a value left out: the pole can \
             carry more than computed; give them (the load table says what each lacks)",
            crate::state::of_case(&case.name)
        ));
    }
    let mut wind = [0.0; 2];
    for (p, d, _) in pressures_on_all(input.recipes, &case.name) {
        wind[0] += p * d[0];
        wind[1] += p * d[1];
    }
    if wind != [0.0; 2] {
        notes.push(format!(
            "wind on the pole: {:.0} Pa from the case's pressure on all members, × drag {}",
            wind[0].hypot(wind[1]),
            pole.drag_text()
        ));
    }
    // The case's wind on the body: on the pole too, pressure × factor
    // from its direction (× the pole's drag).
    let own = input
        .recipes
        .iter()
        .find(|r| r.name == case.name)
        .and_then(|r| r.structure.as_ref());
    if let Some(own) = own {
        for (k, w) in own.wind.iter().enumerate() {
            if w.includes_shape && w.pressure.is_some() {
                match crate::shape_wind::on_a_pole(w, pole) {
                    Some(Ok((p, said))) => {
                        let t = w.from.towards();
                        wind[0] += p * w.factor * t[0];
                        wind[1] += p * w.factor * t[1];
                        notes.push(format!(
                            "wind on the pole: wind {} ({}): {said}",
                            k + 1,
                            ohl_structure_loads::wind_text(w)
                        ));
                    }
                    Some(Err(why)) => notes.push(format!("wind {}: {why}", k + 1)),
                    None => {}
                }
                continue;
            }
            match w.pressure {
                Some(p) => {
                    let t = w.from.towards();
                    wind[0] += p * w.factor * t[0];
                    wind[1] += p * w.factor * t[1];
                    notes.push(format!(
                        "wind on the pole: wind {} ({}), × drag {}",
                        k + 1,
                        ohl_structure_loads::wind_text(w),
                        pole.drag_text()
                    ));
                }
                None => notes.push(format!(
                    "NOT ALL CHECKED: wind {}: the pressure of {} — the line gives none: not on \
                     the pole, so it can carry more than computed",
                    k + 1,
                    w.pressure_of.as_deref().unwrap_or("—")
                )),
            }
        }
        for (k, ice) in own.ice.iter().enumerate() {
            let (on, why) = ice_on_shaft(&ice.members, members);
            let what = format!("ice {} ({})", k + 1, ohl_structure_loads::ice_text(ice));
            let shaft = match (ice.thickness, ice.density, ice.load) {
                (_, _, Some(w)) => ShaftIce::PerMetre(w),
                (Some(thickness), Some(density), None) => {
                    ShaftIce::Layer(IceOn { thickness, density })
                }
                _ => continue, // (Refused when the case is read.)
            };
            if !on {
                notes.push(format!("{what}: {why}"));
                continue;
            }
            let before = on_pole.iced(pole);
            let weight = on_pole.put_ice(pole, shaft, ice.factor);
            let iced = on_pole.iced(pole);
            notes.push(format!(
                "{what}: {why}, {:.2} kN{}",
                weight / 1000.0,
                if iced > before {
                    format!(
                        "; the wind on the pole times {iced:.3} ((D + 2t)/D at the top, \
                         conservative)"
                    )
                } else {
                    String::new()
                }
            ));
        }
        if !own.snow.is_empty() {
            notes.push(ohl_loads::pole::no_snow_note(t).into());
        }
    }
    on_pole.wind = wind;
    notes.extend(ohl_loads::pole::bands_note(t, wind).map(str::to_owned));
    let (on, said) = crate::equipment::on_equipment(input, case, members);
    notes.extend(said);
    notes.extend(equipment::said_on_pole(
        t,
        &on,
        equipment::raised(t, input.extension),
    ));
    // Its base tilted (the line's measured foot movements): the larger
    // usage of leaning and upright.
    let base = match ground {
        // (What is measured is in the ground given.)
        Some(_) => Ok(None),
        None => ohl_structures_fe::feet::pole_base(&foot_moves(input)),
    };
    match base {
        Ok(base) => on_pole.lean = base.map_or([0.0; 2], ohl_structures_fe::feet::pole_lean),
        Err(e) => notes.push(format!(
            "NOT ON THE SAFE SIDE: the measured foot movements not taken — {e}; a lean adds \
             moment in the pole, so its usage can be too low; fix this to take them"
        )),
    }
    (equipment::ways(&on_pole, t, &on).into_iter())
        .map(|way| {
            let mut on_pole = way.case;
            let settled = match ground {
                Some(g) => settle_pole(&on_pole, pole, g, budget).map(|(lean, s)| {
                    on_pole.lean = lean;
                    Some(s)
                }),
                None => Ok(None),
            };
            let demand = match &settled {
                Ok(_) => on_pole.demand(&case.name, pole, budget),
                Err(e) => Err(e.clone()),
            };
            let tilted = (on_pole.lean != [0.0; 2] && demand.is_ok())
                .then(|| {
                    let of = |lean| ground_leaning(&on_pole, pole, lean, budget).ok();
                    Some([of(on_pole.lean)?, of([0.0; 2])?])
                })
                .flatten();
            let twist = (on_pole.lean == [0.0; 2] && demand.is_ok())
                .then(|| foot_twist(&on_pole, pole, budget))
                .flatten();
            PoleCaseIn {
                way: way.words,
                tilted,
                twist,
                settled: settled.unwrap_or_default(),
                demand,
                on_pole,
                wind,
                notes: notes.clone(),
            }
        })
        .collect()
}

/// The result of a case's pole check from those of every way its
/// equipment's loads can act (`taken` and `checked`, in their order): the
/// largest usage ([`equipment::worst`]), with the forces at the ground line
/// of all of them.
fn worst_pole_result(
    pole: &Pole,
    taken: Vec<PoleCaseIn>,
    checked: Vec<CaseCheck>,
) -> Result<PoleResult, String> {
    let ways: Vec<String> = taken.iter().map(|t| t.way.clone()).collect();
    let words: Vec<&str> = ways.iter().map(String::as_str).collect();
    let (k, governing) = equipment::worst(&words, checked.clone())?;
    let mut all = (taken.into_iter().zip(checked))
        .enumerate()
        .map(|(n, (t, c))| {
            let c = if n == k { Ok(governing.clone()) } else { c };
            pole_result(pole, t, c)
        })
        .collect::<Result<Vec<_>, String>>()?;
    // As the case has them: the first; of the others what they put on the
    // ground.
    let (ground, tilted, settled) = (all[0].ground, all[0].tilted, all[0].settled.clone());
    let others = (all.iter().zip(ways).skip(1))
        .map(|(r, way)| WayGround {
            way,
            ground: r.ground,
            tilted: r.tilted,
        })
        .collect();
    let notes: Vec<String> = all.iter().flat_map(|r| r.notes.clone()).collect();
    let mut out = all.swap_remove(k);
    // (What one way alone says, a twist not found, bears on the ground too.)
    for n in notes {
        if ohl_document::is_warning(&n) && !out.notes.contains(&n) {
            out.notes.push(n);
        }
    }
    Ok(PoleResult {
        ground,
        tilted,
        settled,
        others,
        ..out
    })
}

/// The result of a case's pole check `checked`, with what it took.
fn pole_result(pole: &Pole, taken: PoleCaseIn, checked: CaseCheck) -> Result<PoleResult, String> {
    let PoleCaseIn {
        tilted,
        twist,
        settled,
        on_pole,
        wind,
        mut notes,
        ..
    } = taken;
    let on_pole = &on_pole;
    let (c, both) = checked?;
    let lean = on_pole.lean;
    let ground = (lean == [0.0; 2] && c.moment.is_finite()).then(|| {
        let twist = twist.and_then(|t| {
            t.map_err(|e| {
                notes.push(format!(
                    "NOT ON THE SAFE SIDE: the twist at the pole's foot is that of the straight \
                     pole; bent, it has pulls beside its axis that twist the foundation more, how \
                     much is not known ({e}); safe once the foundation is checked with it"
                ));
            })
            .ok()
        });
        ground_forces(on_pole, pole, c.ground_second_order, twist)
    });
    if let Some([leaning, upright]) = both {
        notes.push(format!(
            "its base tilted by {} ({:.3}° to the right, {:.3}° ahead): the larger usage of \
             leaning ({leaning:.3}) and upright ({upright:.3})",
            if settled.is_some() {
                "the ground that gives"
            } else {
                "the measured foot movements"
            },
            lean[0].to_degrees(),
            lean[1].to_degrees()
        ));
    }
    Ok(PoleResult {
        usage: c.usage,
        height: c.height,
        moment: c.moment,
        capacity: c.capacity,
        ground_moment: c.ground_moment,
        wind_moment: c.wind_moment,
        amplification: c.amplification,
        p_delta: c.p_delta,
        wind,
        governs: format!("pole {}: {}", pole.id, c.governs),
        notes,
        ground,
        tilted,
        settled,
        others: Vec::new(),
    })
}

/// Solves the cases of `input`: the finite-element model on the
/// extension (when the structure has members or a model file) and the
/// pole check (when it has a pole). Err: the model does not read, or the
/// structure has neither a model nor a pole.
///
/// Expected cost: that of [`crate::analyse_cases`] per case (a few
/// milliseconds for a few hundred members) plus a pole check (a 12
/// element frame, P-Delta: well under a millisecond); `budget` bounds
/// each case.
pub fn analyse_structure(input: &RunInput, budget: &Budget) -> Result<StructureRun, String> {
    analyse_structure_with(input, budget, JointOptions::default())
}

/// The end releases and the bolt slip of a run (stage 4.4 of the joint
/// details, 2026-11-23): options of the analysis, off by default, stored
/// in no file ([`ohl_structures_fe::joint_stiffness`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JointOptions {
    /// End releases from the joints' bolts.
    pub end_releases: bool,
    /// Bolt slip at the joints.
    pub bolt_slip: bool,
}

impl JointOptions {
    /// Either option on.
    pub fn any(self) -> bool {
        self.end_releases || self.bolt_slip
    }
}

/// [`analyse_structure`] standing on `giving` ground: the structure and the
/// ground under each load case that has one settled together
/// ([`crate::giving`]). A structure with a pole: the pole alone.
pub fn analyse_structure_on(
    input: &RunInput,
    giving: &Giving,
    budget: &Budget,
    options: JointOptions,
) -> Result<StructureRun, String> {
    if giving.under.len() != input.cases.len() {
        return Err(format!(
            "{} load cases and {} grounds under them",
            input.cases.len(),
            giving.under.len()
        ));
    }
    analyse(input, Some(giving), budget, options)
}

/// The effect of the joint options on one case: its results with them
/// against without them ([`ohl_structures_fe::joint_stiffness::Effect`]).
pub fn joint_option_effect(with: &CaseResult, without: &CaseResult) -> String {
    let largest = |r: &CaseResult| {
        r.joints
            .iter()
            .map(|j| {
                let d = j.displacement;
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .fold(0.0, f64::max)
    };
    let members = |r: &CaseResult| -> Vec<ohl_structures_fe::joint_stiffness::EffectMember> {
        r.members
            .iter()
            .map(|m| (m.id.clone(), m.axial, m.usage))
            .collect()
    };
    ohl_structures_fe::joint_stiffness::Effect::of(
        &members(with),
        &members(without),
        [largest(with), largest(without)],
        [with.took.as_secs_f64(), without.took.as_secs_f64()],
    )
    .words()
}

/// [`analyse_structure`] with the joint options `options`: the model with
/// them, and — the "settings explain their effect" rule — the cases solved
/// without them too, each case's effect in its notes.
pub fn analyse_structure_with(
    input: &RunInput,
    budget: &Budget,
    options: JointOptions,
) -> Result<StructureRun, String> {
    analyse(input, None, budget, options)
}

fn analyse(
    input: &RunInput,
    giving: Option<&Giving>,
    budget: &Budget,
    options: JointOptions,
) -> Result<StructureRun, String> {
    // Joint details asked for on a tower whose joint layout left
    // provisional bolts (decided 2026-11-18): the core gives such a tower
    // level 3 (`StructureType::detail`, third round), so the model leaves
    // the joint details out and says why (`JointUse::NotApplied`).
    let t = input.structure;
    let dz = match input.extension {
        Some(e) => t
            .extension(e)
            .ok_or_else(|| format!("no extension \"{e}\""))?
            .dz
            .si(),
        None => 0.0,
    };
    let mut run = StructureRun {
        extension: input.extension.map(str::to_owned),
        dz,
        ..StructureRun::default()
    };
    let dir = input.dir.unwrap_or(Path::new("."));
    let pole = ohl_structures_fe::pole::structure_pole(
        t,
        dir,
        input.sections,
        ohl_member_check::load_values::wind(),
    );
    let mut light_ratio = 1.0;
    // The model without the joint options, for their effect and the
    // larger usage of with and without them; with the estimated
    // eccentricities, also that model without them.
    let mut plain: Option<Model> = None;
    let mut plain_estimated: Option<Model> = None;
    let model = if has_model(t) {
        let (m, notes) = model_on(input);
        run.notes.extend(notes);
        match m {
            Ok(mut m) => {
                // Which form the member ends were taken in (2026-11-11).
                run.notes.extend(m.joint_use.note());
                // The bolt grades set on members' bolts (version 21):
                // which, set by whom, from where (decided 2026-11-19).
                run.notes.extend(m.bolt_grade_notes.iter().cloned());
                // A bolt's strength that is not its grade's (2026-12-25).
                run.notes
                    .extend(crate::bolt_strengths::notes(t, &m, &bolts_of(input)));
                // The self-weight: the counted mass where every joint is
                // defined, else the dead-load factor (stage 4.6).
                if t.model.is_none() {
                    let sw = crate::counted_self_weight_placed(
                        t,
                        input.text,
                        input.sections,
                        &bolts_of(input),
                        input.extension,
                        input.legs,
                        &m,
                    );
                    if let Some(f) = sw.factor {
                        crate::apply_counted(&mut m, f);
                    }
                    if sw.quantities.is_some() {
                        light_ratio = sw.light_ratio;
                    }
                    run.counted_self_weight = sw.counted;
                    run.notes.extend(sw.note);
                    run.quantities = sw.quantities;
                }
                if options.any() {
                    plain = Some(m.clone());
                    m.analysis.end_releases = options.end_releases;
                    m.analysis.bolt_slip = options.bolt_slip;
                    ohl_structures_fe::joint_stiffness::apply(&mut m);
                    run.notes
                        .extend(ohl_structures_fe::joint_stiffness_note(&m));
                }
                Some(m)
            }
            // A pole with members not designed: the pole check alone.
            Err(e) if pole.is_some() => {
                run.notes.push(format!(
                    "members: the model does not build ({e}) — the pole check alone"
                ));
                None
            }
            Err(e) => return Err(e),
        }
    } else {
        None
    };
    if let Some(m) = &model {
        run.sections = sections_of(m);
        run.notes.extend(ohl_member_check::cut::cut_members_note(m));
        run.notes.extend(ohl_member_check::angle_frames_note(m));
        run.notes.extend(ohl_member_check::no_self_weight_note(m));
        run.no_self_weight = !m.analysis.self_weight;
    }
    // The placed structure's measured foot movements on the model's
    // supports (the line's rule).
    let moves = foot_moves(input);
    let feet: Vec<ohl_structures_fe::Prescribed> = match (&model, moves.is_empty()) {
        (Some(m), false) => match ohl_structures_fe::feet::on_supports(m, &moves) {
            Ok(on) => {
                if let Some(f) = input.feet {
                    run.notes.push(format!(
                        "measured foot movements, {}: imposed on the model's supports — \
                         each member's larger usage of with and without them (a settlement's \
                         forces on the safe side)",
                        f.summary()
                    ));
                }
                run.notes.extend(on.notes);
                on.prescribed
            }
            Err(e) => {
                run.notes.push(format!(
                    "NOT ON THE SAFE SIDE: the measured foot movements not taken — {e}; a \
                     settlement adds forces in the members, so their usage can be too low; fix \
                     this to take them"
                ));
                Vec::new()
            }
        },
        _ => Vec::new(),
    };
    if model.is_none() && pole.is_none() {
        return Err("the structure has no members, no model file and no pole".into());
    }
    run.pole = pole.as_ref().map(|p| {
        p.as_ref().map_err(Clone::clone).map(|p| PoleInfo {
            id: p.id.clone(),
            material: format!("{:?}", p.material).to_lowercase(),
            height: p.height(),
            ground_diameter: p.ground_diameter,
            top_diameter: p.top_diameter,
            drag: p.drag_factor(),
            ground_capacity: p.capacity_at(0.0),
            ground_bending_stiffness: ground_bending_stiffness(p),
        })
    });
    if let Some(Ok(p)) = &pole {
        run.notes.extend(first_order_note(p));
    }
    // The extension's own members (their surface loads).
    let piece: Vec<String> = match (input.extension.and_then(|e| t.extension(e)), &t.model) {
        (Some(e), None) => e.members.iter().map(|m| m.id.clone()).collect(),
        _ => Vec::new(),
    };
    // The plates' and welds' checks (2026-11-04): planned once, checked
    // per case with its member forces (a structure of its own members).
    let plans = match (&model, &t.model) {
        (Some(_), None) if !t.plates.is_empty() || crate::plate_checks::joint_checks_apply(t) => {
            let beside;
            let bolts = match (input.bolts, input.dir) {
                (Some(b), _) => b,
                (None, Some(dir)) => {
                    beside = BoltLibrary::beside(dir).0;
                    &beside
                }
                (None, None) => {
                    beside = BoltLibrary::default();
                    &beside
                }
            };
            // On a height extension: the joints of the structure standing
            // on it, the piece's with the body's (2026-12-24; before, the
            // body's alone, as if it stood on its own feet).
            let planned =
                crate::plate_checks::text_on_extension(t, input.text, input.extension, input.legs)
                    .and_then(|text| {
                        crate::plate_plans_in(&text, input.sections, bolts, input.dir)
                    });
            match planned {
                Ok(p) => {
                    run.notes.extend(p.notes.iter().cloned());
                    Some(p)
                }
                Err(e) => {
                    run.notes.push(format!(
                        "NOT ALL CHECKED: the joints' plates, welds and bolts: {e}"
                    ));
                    None
                }
            }
        }
        _ => None,
    };
    // The cases on the cores, in their order (2026-10-26: each case on
    // its own, the same results whichever thread solves it).
    // With the counted self-weight, the cases whose self-weight factor is
    // below 1 (the weight holding the structure: uplift, overturning) take
    // the light count (stage 4.6).
    let lighter: Vec<CaseToRun>;
    let cases = if light_ratio < 1.0 {
        lighter = favourable_light(input.cases, light_ratio);
        &lighter[..]
    } else {
        input.cases
    };
    // The estimated eccentricities (O45 A2, an option at level 3): the
    // model with them (the offsets of unknown sign in their members' own
    // checks, 2026-11-19).
    let estimated = match &model {
        Some(m) => estimated_models(input, m, &mut run),
        None => None,
    };
    // (L20 item 2) Ends the layout laid out on a plate in their own plane
    // putting their axis more than a plate's thickness out: that offset is
    // in the analysis only with the estimated eccentricities.
    if model.is_some() && estimated.is_none() {
        let record = crate::layout_run::LayoutRecord::of(input.structure);
        let outs: Vec<f64> = record
            .made
            .keys()
            .filter_map(|id| record.own_out(id))
            .collect();
        if !outs.is_empty() {
            run.notes.push(format!(
                "NOT ON THE SAFE SIDE: {} plate(s) in their member's own plane (welded, or bent \
                 once) laid out with the member's axis more than the plate's thickness out of \
                 (or nearer) the flange (up to {:.0} mm) — that offset is not in this analysis, \
                 so its moment is missing and a usage can be too low (the estimated \
                 eccentricities carry it, an option at level 3)",
                outs.len(),
                outs.iter().fold(0.0f64, |a, b| a.max(*b)) * 1000.0
            ));
        }
    }
    // An ice density far below any ice's (help review question 36: a case
    // added before 2026-12-08 started at 1 kg/m³): said, naming the case,
    // never changed.
    for c in cases {
        let Some(own) = input
            .recipes
            .iter()
            .find(|r| r.name == c.name)
            .and_then(|r| r.structure.as_ref())
        else {
            continue;
        };
        for (k, ice) in own.ice.iter().enumerate() {
            if let Some(why) = ice.density_warning() {
                run.notes
                    .push(format!("case \"{}\", ice {}: {why}", c.name, k + 1));
            }
        }
    }
    let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    // The structure's members, an extension's too (an ice on some only).
    let member_ids: Vec<String> = model
        .iter()
        .flat_map(|m| m.members.iter().map(|x| x.id.clone()))
        .chain(t.members.iter().map(|m| m.id.clone()))
        .chain(piece.iter().cloned())
        .collect();
    let poles: Vec<Option<Result<PoleResult, String>>> = match &pole {
        None => cases.iter().map(|_| None).collect(),
        Some(Err(e)) => cases.iter().map(|_| Some(Err(e.clone()))).collect(),
        Some(Ok(p)) => {
            // The forces of each case on the cores, then the shaft's design
            // code asked once with every case (2026-12-22).
            let taken = crate::in_case_order(cases.len(), crate::threads(cases.len()), |k| {
                let ground = giving.and_then(|g| g.under[k]);
                pole_case(input, p, &cases[k], &member_ids, ground, budget)
            });
            let code = ohl_member_check::pole::find(p, input.dir);
            let demands = taken.iter().flatten().map(|t| t.demand.clone()).collect();
            let mut checked = check_demands(p, demands, &code).into_iter();
            taken
                .into_iter()
                .map(|t| {
                    let of_case = checked.by_ref().take(t.len()).collect();
                    Some(worst_pole_result(p, t, of_case))
                })
                .collect()
        }
    };
    let fe_in = FeIn {
        input,
        cases,
        piece: &piece,
        feet: &feet,
        giving: giving.filter(|_| pole.is_none()),
        plans: plans.as_ref(),
        budget,
    };
    // The cases on `m` — with the estimated eccentricities' model `with`
    // too when they apply, each member the larger of the two solves.
    let solve_on = |m: &Model,
                    with: Option<&Model>,
                    used: Option<&crate::eccentricities::EstimateUse>,
                    notes: &mut Vec<String>|
     -> Vec<Result<CaseResult, String>> {
        let base = fe_results(&fe_in, m, notes);
        match (with, used) {
            (Some(with), Some(used)) => {
                let with_r = fe_results(&fe_in, with, notes);
                base.into_iter()
                    .zip(with_r)
                    .map(|(without, with)| {
                        crate::eccentricities::envelope(with, without, &used.estimates)
                    })
                    .collect()
            }
            _ => base,
        }
    };
    let fes: Vec<Option<Result<CaseResult, String>>> = match &model {
        Some(m) => {
            let started = std::time::Instant::now();
            let out = match estimated {
                None => solve_on(m, None, None, &mut run.notes),
                Some((with, mut used)) => {
                    let out = solve_on(m, Some(&with), Some(&used), &mut run.notes);
                    used.solve_seconds = started.elapsed().as_secs_f64();
                    // The joint options' second solve without them takes
                    // the estimates too.
                    if plain.is_some() {
                        plain_estimated = Some(without_joint_options(with));
                    }
                    run.estimates = Some(used);
                    out
                }
            };
            out.into_iter().map(Some).collect()
        }
        None => names.iter().map(|_| None).collect(),
    };
    // The joint options (stage 4.4): every case solved without them too —
    // their effect said, and each member's and joint check's usage the
    // larger of with and without them (2026-11-24, the decision on question 2
    // of 2026-11-23): neither option can lower a usage.
    let fes = match &plain {
        Some(p) => {
            let without = solve_on(
                p,
                plain_estimated.as_ref(),
                run.estimates.as_ref(),
                &mut Vec::new(),
            );
            fes.into_iter()
                .zip(without)
                .map(|(with, without)| match (with, without) {
                    (Some(Ok(w)), Ok(o)) => {
                        let effect = joint_option_effect(&w, &o);
                        let (mut w, _) = crate::joint_envelope::envelope(w, &o);
                        w.notes.push(effect);
                        Some(Ok(w))
                    }
                    // Without the options the case does not solve: it
                    // fails (the larger of the two is not known) — as it
                    // fails without the options.
                    (Some(Ok(_)), Err(e)) => Some(Err(format!(
                        "{} (each member's usage is the larger of with and without the joint \
                         options): {e}",
                        crate::joint_envelope::WITHOUT
                    ))),
                    (other, _) => other,
                })
                .collect()
        }
        None => fes,
    };
    run.cases.extend(
        names
            .into_iter()
            .zip(fes)
            .zip(poles)
            .map(|((name, fe), pole)| {
                // On the members alone: a pole takes no snow.
                let fe = fe.map(|r| {
                    r.map(|mut r| {
                        r.notes.extend(snow_not_safe(input.recipes, &name));
                        r.notes.extend(own_pull_missing(input.recipes, &name));
                        r
                    })
                });
                let pole = pole.map(|p| {
                    p.map(|mut p| {
                        p.notes.extend(own_pull_missing(input.recipes, &name));
                        p
                    })
                });
                StructureCase { name, fe, pole }
            }),
    );
    Ok(run)
}

/// What a case of the line says of its snow on this structure: left out, or
/// perhaps too low ([`ohl_loads::SNOW_NOT_SAFE`]). It came with the case, in
/// its description; a result of the case is no plain pass (2026-12-26). Not
/// that none is given where the case has got a snow load since.
fn snow_not_safe<'a>(
    recipes: &'a [LoadCaseRecipe],
    name: &str,
) -> impl Iterator<Item = String> + use<'a> {
    let of = recipes.iter().find(|r| r.name == name);
    let snowed = (of.and_then(|r| r.structure.as_ref())).is_some_and(|own| !own.snow.is_empty());
    of.into_iter()
        .flat_map(|r| r.description.lines())
        .filter(|l| l.starts_with(ohl_loads::SNOW_NOT_SAFE))
        .filter(move |l| !(snowed && l.starts_with(ohl_loads::SNOW_NOT_GIVEN)))
        .map(str::to_owned)
}

/// What a case of the line says of jumpers whose own pull its loads lack
/// ([`ohl_loads::own_pull::note`]); it came with the case, in its description.
fn own_pull_missing(recipes: &[LoadCaseRecipe], name: &str) -> Vec<String> {
    let of = recipes.iter().find(|r| r.name == name);
    of.map_or_else(Vec::new, |r| {
        crate::own_pull_missing(std::slice::from_ref(r))
    })
}

/// `m` with the joint options turned off: their releases and slip taken
/// off the members (`joint_stiffness::apply` with both off), all else —
/// the estimated eccentricities' offsets — kept.
fn without_joint_options(mut m: Model) -> Model {
    m.analysis.end_releases = false;
    m.analysis.bolt_slip = false;
    ohl_structures_fe::joint_stiffness::apply(&mut m);
    m
}

/// What every solve of a run shares (the model aside).
struct FeIn<'a> {
    input: &'a RunInput<'a>,
    cases: &'a [CaseToRun],
    /// The extension's own members.
    piece: &'a [String],
    /// The line's foot movements on the supports.
    feet: &'a [ohl_structures_fe::Prescribed],
    /// The ground that gives under the cases.
    giving: Option<&'a Giving<'a>>,
    /// The plates' and welds' checks, planned once.
    plans: Option<&'a crate::PlatePlans>,
    budget: &'a Budget,
}

/// The words of a joint check's result taken from the solve without the
/// foot movements.
const WITHOUT_FEET: &str = "without the foot movements";

/// Each joint check of `r`, on its moved feet, or its row of `without` them
/// where its usage is larger — as each member's
/// ([`ohl_structures_fe::feet::larger_usage`]); how many, in the notes.
fn larger_plates(r: &mut CaseResult, without: &[crate::PlateUsage]) {
    let (_, taken) = crate::joint_envelope::larger_rows(&mut r.plates, without, WITHOUT_FEET);
    r.notes.push(format!(
        "on its moved feet: the joints' checks likewise the larger of with and without them \
         ({taken} row(s) from the solve without them)"
    ));
}

/// The finite-element results of the cases of `x` on `m`
/// ([`fe_results_with`]); a structure with equipment solved with it and
/// without it, each member and each joint check the larger of the two.
fn fe_results(x: &FeIn, m: &Model, notes: &mut Vec<String>) -> Vec<Result<CaseResult, String>> {
    let bare = fe_results_with(x, m, false, notes);
    if x.input.structure.equipment.is_empty() {
        return bare;
    }
    let with = fe_results_with(x, m, true, notes);
    (with.into_iter().zip(bare))
        .map(|(with, bare)| match (with, bare) {
            (Ok(w), Ok(b)) => Ok(crate::equipment::larger(w, b)),
            (Err(e), _) => Err(e),
            (_, Err(e)) => Err(format!("{}: {e}", equipment::WITHOUT)),
        })
        .collect()
}

/// The finite-element results of the cases of `x` on `m`, with the
/// structure's equipment (`equipped`) or without it: each case
/// solved (the extension's surface loads, the foot movements, the plates'
/// checks), the members checked by a plugin in one call, the joints a
/// plugin checks in one call; a note for the run once in `notes`.
fn fe_results_with(
    x: &FeIn,
    m: &Model,
    equipped: bool,
    notes: &mut Vec<String>,
) -> Vec<Result<CaseResult, String>> {
    let (input, cases, budget) = (x.input, x.cases, x.budget);
    let solved = crate::in_case_order(cases.len(), crate::threads(cases.len()), |k| {
        let c = &cases[k];
        let mut notes = Vec::new();
        let extra = match input.extension {
            Some(e) => piece_extra(
                m,
                x.piece,
                input.recipes,
                &c.name,
                input.sections,
                e,
                &mut notes,
            ),
            None => Default::default(),
        };
        let mut extra = extra;
        if equipped {
            let (loads, said) = crate::equipment::on_model(input, c, m);
            extra.nodal.extend(loads);
            notes.extend(said);
        }
        let on = (x.giving).and_then(|g| Some((g.feet, g.under[k]?)));
        let extra = ohl_structures_fe::Loads {
            // (What is measured is in the ground given.)
            prescribed: if on.is_some() {
                Vec::new()
            } else {
                x.feet.to_vec()
            },
            ..extra
        };
        analyse_one(m, input.table, c, &extra, on, budget).map(|(mut r, solution, plain)| {
            r.notes.extend(notes);
            // A plugin's joint check: one call with every case, once
            // they are all solved (below).
            if let Some(p) = x.plans.filter(|p| !p.is_empty() && p.plugin.is_none()) {
                let axial = r.members.iter().map(|m| (m.id.clone(), m.axial)).collect();
                r.plates = crate::plate_usage(p, &axial, c.strength);
                if let Some(plain) = &plain {
                    let other = crate::plate_usage(p, &plain.0, c.strength);
                    larger_plates(&mut r, &other);
                }
            }
            (r, solution, plain)
        })
    });
    // The members' forces without the foot movements, for the joints.
    let plain: Vec<Option<crate::PlainForces>> = solved
        .iter()
        .map(|r| r.as_ref().ok().and_then(|(_, _, p)| p.clone()))
        .collect();
    // The members checked by a plugin: one call with every solved case.
    let mut fes = crate::plugin_checked(m, cases, solved);
    // The joints of a structure a plugin checks: its joint check, one
    // call with every solved case — or every part NOT CHECKED, said.
    if let Some(p) = x.plans.filter(|p| !p.is_empty() && p.plugin.is_some()) {
        #[allow(clippy::type_complexity)]
        let solved: Vec<(
            usize,
            std::collections::BTreeMap<String, f64>,
            crate::plate_checks::EndForces,
        )> = fes
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                let r = r.as_ref().ok()?;
                Some((
                    k,
                    r.members.iter().map(|m| (m.id.clone(), m.axial)).collect(),
                    r.members
                        .iter()
                        .map(|m| (m.id.clone(), m.end_forces))
                        .collect(),
                ))
            })
            .collect();
        // A case on moved feet: solved without the movements too, both in
        // the one call (2026-12-24; before, the joints with them only).
        let without: Vec<(usize, String, &crate::PlainForces)> = solved
            .iter()
            .filter_map(|(k, _, _)| {
                let f = plain.get(*k)?.as_ref()?;
                Some((*k, format!("{} ({WITHOUT_FEET})", cases[*k].name), f))
            })
            .collect();
        let list: Vec<crate::plate_checks::PlateCase> = solved
            .iter()
            .map(|(k, axial, _)| (cases[*k].name.as_str(), cases[*k].strength, axial))
            .chain(
                without
                    .iter()
                    .map(|(k, name, f)| (name.as_str(), cases[*k].strength, &f.0)),
            )
            .collect();
        let ends: Vec<&crate::plate_checks::EndForces> = solved
            .iter()
            .map(|x| &x.2)
            .chain(without.iter().map(|(_, _, f)| &f.1))
            .collect();
        // With each frame member's end shear and moments (2026-11-18).
        let mut rows = crate::plate_checks::plate_usage_cases_with(p, &list, &ends);
        let others = rows.split_off(solved.len().min(rows.len()));
        if let Some(bare) = rows
            .iter()
            .flatten()
            .find(|r| r.usage.is_none() && r.governs.starts_with("NOT CHECKED by"))
        {
            let n = format!("plates: {}", bare.governs);
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
        for ((k, _, _), rows) in solved.iter().zip(rows) {
            if let Some(Ok(r)) = fes.get_mut(*k) {
                r.plates = rows;
            }
        }
        for ((k, _, _), rows) in without.iter().zip(others) {
            if let Some(Ok(r)) = fes.get_mut(*k) {
                larger_plates(r, &rows);
            }
        }
    }
    // (O44 L34, question 72) The rows at ends the joint layout left for a
    // hand detail said so, counted apart; their results kept.
    if x.plans.is_some() {
        let left = crate::hand_rows::hand_members(input.structure);
        for r in fes.iter_mut().flatten() {
            crate::hand_rows::mark(&mut r.plates, &left);
        }
    }
    fes
}

/// The model with the estimated eccentricities (O45 A2) when the
/// structure asks for them and they apply — the offsets of unknown sign
/// (upper bounds, plates' offsets) its members' own (2026-11-19) — and what
/// was used. What applies and what was left out goes into `run`'s notes.
/// None: the option is off, or not applied (said).
fn estimated_models(
    input: &RunInput,
    m: &Model,
    run: &mut StructureRun,
) -> Option<(Model, crate::eccentricities::EstimateUse)> {
    use crate::eccentricities as ecc;
    let t = input.structure;
    if !ecc::option_on(t) {
        return None;
    }
    if t.model.is_some() {
        run.notes.push(
            "estimated eccentricities: not used — the structure is a model file (no joints to \
             lay out)"
                .into(),
        );
        return None;
    }
    if m.joint_use.taken() {
        run.notes.push(
            "estimated eccentricities: not used — the joint details are taken (level 4): the \
             connections' own shifts"
                .into(),
        );
        return None;
    }
    let bolts = bolts_of(input);
    let presets = input.dir.map(ecc::presets_beside).unwrap_or_default();
    let estimates = match ecc::estimate(
        input.text,
        &ecc::EstimateAsk {
            library: input.sections,
            bolts: &bolts,
            presets: &presets,
        },
    ) {
        Ok(e) => e,
        Err(e) => {
            run.notes.push(format!(
                "NOT ON THE SAFE SIDE: the estimated eccentricities asked for but not made ({e}) \
                 — the members checked without them, so their usage can be too low; fix this to \
                 take them"
            ));
            return None;
        }
    };
    let (plus, mut left) = ecc::offsets(m, &estimates);
    let mut with = m.clone();
    ecc::apply(&mut with, &plus);
    let solves = 2;
    let sign_free = plus.iter().filter(|o| !o.free.is_empty()).count();
    let ub = estimates.count(ecc::Source::UpperBound);
    let plates = estimates.plate_bounds();
    run.notes.push(format!(
        "estimated eccentricities (an option at level 3): {} member end(s) with an offset of \
         {} the layout's planner takes — {} laid out, {} given, {} estimated from its plan (not \
         laid out), upper bound at {ub} end(s) (the {:.0} mm shift limit{}); each member's and \
         plate's usage the larger of {solves} solves (without them, with them){}; estimated in \
         {:.1} s",
        plus.len(),
        estimates.ends.len(),
        estimates.count(ecc::Source::LaidOut),
        estimates.count(ecc::Source::Given),
        estimates.count(ecc::Source::Estimated),
        estimates.shift_limit * 1e3,
        if plates > 0 {
            format!(
                ", at {plates} of them with a welded plate's offset out of the face at its limit, \
                 the leg's thickness"
            )
        } else {
            String::new()
        },
        if sign_free > 0 {
            format!(
                "; at {sign_free} end(s) the offset's sign is not known (an upper bound, a \
                 plate's side): never in the solve, its moment N·e taken whole and sign-free in \
                 the member's own check, at frame joints too (on the safe side for the member; \
                 the joint's other members relieved of nothing)"
            )
        } else {
            String::new()
        },
        estimates.seconds
    ));
    if let (Some(e), false) = (input.extension, piece_empty(input)) {
        run.notes.push(format!(
            "extension {e}: its own members have no estimated eccentricities (the layout plans \
             the body's joints) — their ends at the work points, as without the option"
        ));
    }
    left.sort();
    left.dedup();
    if !left.is_empty() {
        run.notes.push(format!(
            "NOT ON THE SAFE SIDE: estimated eccentricities of {} end(s) left out — their \
             moments are missing, so those members' usage can be too low (each says why; a \
             hand-written eccentricity takes its place): {}{}",
            left.len(),
            left.iter().take(6).cloned().collect::<Vec<_>>().join("; "),
            if left.len() > 6 { "; …" } else { "" }
        ));
    }
    Some((
        with,
        ecc::EstimateUse {
            estimates,
            offsets: plus.len(),
            sign_free,
            solves,
            solve_seconds: 0.0,
        },
    ))
}

/// The extension `input` stands on has no members of its own.
fn piece_empty(input: &RunInput) -> bool {
    match (
        input.extension.and_then(|e| input.structure.extension(e)),
        &input.structure.model,
    ) {
        (Some(e), None) => e.members.is_empty(),
        _ => true,
    }
}
