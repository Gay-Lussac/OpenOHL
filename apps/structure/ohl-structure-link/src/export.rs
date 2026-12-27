// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A level 3 structure as plain data for the exports
//! (`ohl-structure-export`: IFC, SAF, CSV): joints with their supports,
//! members with their local axes, sections with their profile (from the
//! section library) or only their values (the file's `[[section]]`
//! tables), materials, and load cases with their loads from a
//! [`LoadTable`].
//!
//! Everything is SI (m, N, Pa, kg/m³) in the structure's axes (x right,
//! y ahead, z up).

use std::collections::BTreeMap;

use ohl_core::geometry::cross;
use ohl_core::geometry::vec3::{dot as dot3, sub};
use ohl_sections::{SectionLibrary, Shape};
use ohl_structure_loads::{At, LoadCaseRecipe, LoadRow, LoadTable};
use ohl_structures::{LibraryItem, StructureType};
use ohl_structures_fe::{MemberKind, Model};

/// A joint.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportNode {
    /// Id.
    pub id: String,
    /// Position, m.
    pub point: [f64; 3],
    /// Held degrees of freedom: x, y, z, rx, ry, rz.
    pub fixed: [bool; 6],
    /// Springs, N/m and N·m/rad (0: none).
    pub spring: [f64; 6],
}

impl ExportNode {
    /// Whether the joint is held or on springs.
    pub fn is_support(&self) -> bool {
        self.fixed.iter().any(|f| *f) || self.spring.iter().any(|k| *k != 0.0)
    }
}

/// A material.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportMaterial {
    /// Id.
    pub id: String,
    /// Display name (the id when the file gives none).
    pub name: String,
    /// Young's modulus, Pa.
    pub elasticity: f64,
    /// Shear modulus, Pa.
    pub shear_modulus: f64,
    /// Density, kg/m³.
    pub density: f64,
    /// Yield strength, Pa.
    pub yield_strength: Option<f64>,
}

impl ExportMaterial {
    /// Poisson's ratio E / 2G − 1.
    pub fn poisson(&self) -> f64 {
        self.elasticity / (2.0 * self.shear_modulus) - 1.0
    }
}

/// A section.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportSection {
    /// Id members refer to.
    pub id: String,
    /// Display name (the id when none).
    pub name: String,
    /// Material (index into [`ExportStructure::materials`]).
    pub material: usize,
    /// The profile of the section library; none for a `[[section]]` table
    /// (only its values).
    pub shape: Option<Shape>,
    /// Area, m².
    pub area: f64,
    /// Second moment about the local y axis, m⁴.
    pub iy: f64,
    /// Second moment about the local z axis, m⁴.
    pub iz: f64,
    /// Torsion constant, m⁴.
    pub it: f64,
    /// Plastic moduli about y and z, m³.
    pub wpl: [Option<f64>; 2],
    /// Width (along y) and depth (along z) of the outline box, m (0: none).
    pub size: [f64; 2],
    /// The centroid from the centre of the outline box (y, z), m: where
    /// the member's axis runs through the profile.
    pub centroid: [f64; 2],
}

/// Kind of member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// Axial force only.
    Truss,
    /// Beam: axial, bending, torsion.
    Frame,
    /// Tension only (guys, with a pretension).
    Cable,
    /// A truss in tension only (compression up to its own buckling load).
    Tension,
}

impl ExportKind {
    /// Name in files.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Truss => "truss",
            Self::Frame => "frame",
            Self::Cable => "cable",
            Self::Tension => "tension",
        }
    }
}

/// A member.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportMember {
    /// Id.
    pub id: String,
    /// First and second joint (indices into [`ExportStructure::nodes`]).
    pub nodes: [usize; 2],
    /// Section (index into [`ExportStructure::sections`]).
    pub section: usize,
    /// Kind.
    pub kind: ExportKind,
    /// Local axes x (first to second joint), y (the section's width) and
    /// z (its height), unit vectors in the structure's axes; the member's
    /// reference and roll applied as in the finite-element model.
    pub axes: [[f64; 3]; 3],
    /// Length, m.
    pub length: f64,
    /// Effective length factor (buckling), on [`Self::length`]: the file's
    /// `k`, or the buckling length the member has (`lk`; a member cut at an
    /// attachment point: the whole one's) over its length.
    pub k: f64,
    /// Pretension of a cable, N.
    pub pretension: f64,
    /// A tension-only member ([`ExportKind::Tension`]) that also bends
    /// and twists, as a frame, while it is in the model (the model's
    /// `bending`); false for every other kind.
    pub bending: bool,
    /// Design-checked; false: a modelling member (the model's
    /// `check = false`), exported like any other.
    pub check: bool,
}

impl ExportMember {
    /// Whether it bends at its joints (a frame, or a tension-only member
    /// with [`Self::bending`]): exported with rigid ends and a beam's
    /// behaviour.
    pub fn is_frame(&self) -> bool {
        self.kind == ExportKind::Frame || (self.kind == ExportKind::Tension && self.bending)
    }
}

/// Where a load acts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadPlace {
    /// At a joint (index).
    Node(usize),
    /// At a point of a member (index), a fraction `at` of its length from
    /// its first joint.
    OnMember {
        /// Member index.
        member: usize,
        /// Fraction of the length, 0–1.
        at: f64,
    },
    /// Spread evenly along a member (index): the force is per metre.
    AlongMember(usize),
}

/// A load of a case.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportLoad {
    /// The point's label, the joint's or member's id.
    pub label: String,
    /// Where.
    pub place: LoadPlace,
    /// Force in the structure's axes (z up), N (N/m along a member).
    pub force: [f64; 3],
    /// Moment on the joint, structure axes (z up), right-handed about
    /// each, N·m: an attachment point's offset from its joint (r × F) and
    /// a fixed post insulator's, as the run puts it there. Zero: none, or
    /// one the run leaves out too (only bars meet the joint; the notes say
    /// it); always along a member.
    pub moment: [f64; 3],
}

/// A load case.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportLoadCase {
    /// Name.
    pub name: String,
    /// What it stands for.
    pub description: String,
    /// Factor on the members' self-weight (0: none): the case's × the
    /// structure's dead-load factor (bolts, plates), as the run takes it.
    pub self_weight: f64,
    /// The loads.
    pub loads: Vec<ExportLoad>,
}

/// A structure as the exports take it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportStructure {
    /// The structure's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its description.
    pub description: String,
    /// Joints.
    pub nodes: Vec<ExportNode>,
    /// Materials.
    pub materials: Vec<ExportMaterial>,
    /// Sections.
    pub sections: Vec<ExportSection>,
    /// Members.
    pub members: Vec<ExportMember>,
    /// Load cases, in table order.
    pub load_cases: Vec<ExportLoadCase>,
    /// What was left out on the way (rows without a value, loads at
    /// points no joint or member carries…).
    pub notes: Vec<String>,
    /// The members' connections at the joints as the file gives them
    /// (version 9; what a connection does not give is not filled in).
    pub connections: Vec<ohl_structures::connections::TypeConnection>,
    /// The gusset plates as the file gives them.
    pub plates: Vec<ohl_structures::connections::TypePlate>,
    /// The splices (covers) as the file gives them (2026-11-05).
    pub splices: Vec<ohl_structures::connections::TypeSplice>,
    /// The parts of members joined by continuous ends, one piece each
    /// (2026-11-05, [`crate::part_chains`]; [`export_joints`]).
    pub parts: Vec<crate::PartChain>,
    /// The bolts where the joint details put them ([`export_joints`]);
    /// empty when the file has no connection or plate.
    pub bolts: Vec<ExportBolt>,
    /// The gusset plates where the joint details put them
    /// ([`export_joints`]).
    pub joint_plates: Vec<ExportPlate>,
    /// Per member, the shift of its physical solid from its axis
    /// (structure's axes, m): its leg seated on the leg it bolts onto, as
    /// the joint view draws it ([`export_joints`]); empty or zero: on the
    /// axis. The analysis model always keeps the axes.
    pub body_offsets: Vec<[f64; 3]>,
    /// The structure's weight and quantities (joint details stage 4.6;
    /// `crate::structure_quantities`), for the bill of materials of the
    /// CSV and XLSX exports; none: not counted.
    pub quantities: Option<ohl_bom::structure::StructureBom>,
}

/// A bolt as the exports place it, consistent with its member's solid
/// (shifted by [`ExportStructure::body_offsets`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ExportBolt {
    /// The joint's id.
    pub joint: String,
    /// The member's id.
    pub member: String,
    /// Its end at the joint (0: the first joint, 1: the second).
    pub end: usize,
    /// Where it is (structure's axes, m): on the face between the leg
    /// bolted and what it bolts onto.
    pub point: [f64; 3],
    /// Its axis (unit), from that face towards the head.
    pub axis: [f64; 3],
    /// Diameter, m.
    pub diameter: f64,
    /// Hole, m (none: not given).
    pub hole: Option<f64>,
    /// Grade (none: not given).
    pub grade: Option<String>,
    /// The library bolt it is (none: typed only).
    pub bolt: Option<String>,
    /// What it clamps, m: the leg bolted (head side) and what it bolts
    /// onto (nut side).
    pub grip: [f64; 2],
    /// Across the flats of head and nut, the head's height, the nut's, m:
    /// the library bolt's, else the drawing proportions
    /// ([`crate::BOLT_DRAWN`]).
    pub sizes: [f64; 3],
    /// The shank beyond the nut, m (drawing proportion).
    pub beyond: f64,
}

impl ExportBolt {
    /// The length under the head, m: both grips, the nut and the shank
    /// beyond it.
    pub fn length(&self) -> f64 {
        self.grip[0] + self.grip[1] + self.sizes[2] + self.beyond
    }
}

/// A gusset plate as the exports place it.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportPlate {
    /// Id.
    pub id: String,
    /// The joint's id.
    pub joint: String,
    /// Thickness, m.
    pub thickness: f64,
    /// Material (as the file names it).
    pub material: Option<String>,
    /// Its outline (structure's axes, m): one face of the plate; given,
    /// or around the bolts onto it and laid in their face.
    pub outline: Vec<[f64; 3]>,
    /// From the outline's face through the thickness (unit): away from
    /// the members bolted onto it.
    pub normal: [f64; 3],
    /// The outline given in the file.
    pub outline_given: bool,
    /// The members bolted onto it.
    pub members: Vec<String>,
    /// The plates welded together with it into one welded plate, itself
    /// among them (alone: itself only; 2026-11-04).
    pub assembly: Vec<String>,
    /// Its welds to the plates of its assembly listed after it (each seam
    /// once), with their size and length (2026-11-04).
    pub welds: Vec<crate::welds::Weld>,
    /// A splice's cover (2026-11-05): the splice's id, its face and leg in
    /// words ("outer, long leg"); none: a gusset plate.
    pub cover: Option<(String, String)>,
    /// Bent from another plate of the joint (a bent plate's flat, J2b,
    /// 2026-11-19): that flat, the bend's angle and inside radius.
    pub bend: Option<crate::joints::BendDetail>,
    /// The other flat of its bent plate (J2b; either way), not welded to
    /// it; none: no bend.
    pub bent_with: Option<String>,
}

fn add3(a: [f64; 3], b: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

/// The unit normal of a polygon (Newell's method); none when degenerate.
fn polygon_normal(pts: &[[f64; 3]]) -> Option<[f64; 3]> {
    let mut n = [0.0; 3];
    for (k, a) in pts.iter().enumerate() {
        let b = pts[(k + 1) % pts.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let l = dot3(n, n).sqrt();
    (pts.len() >= 3 && l > 1e-12).then(|| n.map(|v| v / l))
}

/// Adds the bolts and gusset plates of the joint details to `s` (made by
/// [`export_structure`] from the same `text` and `library`), the bolts'
/// sizes from `bolts`; nothing when the file has no `[[connection]]` and
/// no `[[plate]]` (the export then stays as before).
///
/// Each bolt is where the joint view draws it ([`crate::joint_details`]),
/// so on the face of the leg it bolts onto, the member seated there by
/// its end's shift ([`crate::Arrival::offset`]). A member's physical
/// solid is shifted the same way ([`ExportStructure::body_offsets`]) when
/// the ends with bolts agree on the shift; when they differ (or none has
/// one) the solid stays on the axis and the bolts move back with it, so
/// they always go through their member's leg. A plate whose outline is
/// not given lies in the face of the bolts onto it.
pub fn export_joints(
    s: &mut ExportStructure,
    text: &str,
    library: &SectionLibrary,
    bolts: &ohl_structures::bolts::BoltLibrary,
) -> Result<(), String> {
    if s.connections.is_empty() && s.plates.is_empty() && s.splices.is_empty() {
        return Ok(());
    }
    let d = crate::joint_details(text, library, bolts)?;
    if !d.level3 {
        return Ok(());
    }
    s.parts = crate::part_chains(&d);
    // The shift of each end with bolts, per member.
    let mut shifts: BTreeMap<&str, Vec<[f64; 3]>> = BTreeMap::new();
    for j in &d.joints {
        for a in &j.arrivals {
            if !a.bolt_points.is_empty() || !a.other_points.is_empty() {
                shifts.entry(a.member.as_str()).or_default().push(a.offset);
            }
        }
    }
    let mut apart = Vec::new();
    let body: BTreeMap<&str, [f64; 3]> = shifts
        .iter()
        .map(|(m, v)| {
            let same = v
                .iter()
                .all(|o| (0..3).all(|k| (o[k] - v[0][k]).abs() <= 1e-6));
            if !same {
                apart.push(*m);
            }
            (*m, if same { v[0] } else { [0.0; 3] })
        })
        .collect();
    if !apart.is_empty() {
        s.notes.push(format!(
            "member(s) {} seated differently at their two ends: their solids \
             kept on their axes, their bolts with them",
            apart.join(", ")
        ));
    }
    s.body_offsets = s
        .members
        .iter()
        .map(|m| body.get(m.id.as_str()).copied().unwrap_or([0.0; 3]))
        .collect();
    let [flats, head, nut, beyond] = crate::BOLT_DRAWN;
    for j in &d.joints {
        for a in &j.arrivals {
            let Some(b) = a.bolts.value.as_ref() else {
                continue;
            };
            let shift = body.get(a.member.as_str()).copied().unwrap_or([0.0; 3]);
            let dia = b.diameter;
            for (p, axis, grip) in a.bolts_with_axes() {
                s.bolts.push(ExportBolt {
                    joint: j.id.clone(),
                    member: a.member.clone(),
                    end: a.end,
                    point: add3(add3(p, a.offset, -1.0), shift, 1.0),
                    axis,
                    diameter: dia,
                    hole: b.hole,
                    grade: b.grade.clone(),
                    bolt: b.bolt.clone(),
                    grip,
                    sizes: [
                        b.drawn[0].unwrap_or(flats * dia),
                        b.drawn[1].unwrap_or(head * dia),
                        b.drawn[2].unwrap_or(nut * dia),
                    ],
                    beyond: beyond * dia,
                });
            }
        }
        for p in &j.plates {
            let onto: Vec<&crate::Arrival> = j
                .arrivals
                .iter()
                .filter(|a| a.onto.value.as_deref() == Some(p.id.as_str()))
                .collect();
            // The bolts onto it as exported.
            let placed = |a: &crate::Arrival| -> Vec<[f64; 3]> {
                let shift = body.get(a.member.as_str()).copied().unwrap_or([0.0; 3]);
                a.bolt_points
                    .iter()
                    .map(|q| add3(add3(*q, a.offset, -1.0), shift, 1.0))
                    .collect()
            };
            // The first member bolted onto it: its bolts' face and side.
            let face = onto
                .iter()
                .find_map(|a| placed(a).first().map(|q| (*q, a.bolt_axis)));
            // Where the Joint view draws it (around its members' bolts and
            // on the corner), the same outline.
            let outline = p.outline.clone();
            let Some(mut normal) = polygon_normal(&outline) else {
                s.notes.push(format!(
                    "plate {} at {}: no outline to draw, left out of IFC",
                    p.id, j.id
                ));
                continue;
            };
            // Through the thickness away from the members on it: against
            // their bolts' axis (the heads are on the members' side).
            if let Some((_, axis)) = face
                && dot3(normal, axis) > 0.0
            {
                normal = normal.map(|v| -v);
            }
            s.joint_plates.push(ExportPlate {
                id: p.id.clone(),
                joint: j.id.clone(),
                thickness: p.thickness,
                material: p.material.clone(),
                outline,
                normal,
                outline_given: p.outline_given,
                members: p.members.clone(),
                assembly: p.assembly.clone(),
                welds: p.welds.clone(),
                cover: None,
                bend: p.bend.clone(),
                bent_with: p.bend.as_ref().map(|b| b.to.clone()).or_else(|| {
                    j.plates
                        .iter()
                        .find(|q| q.bend.as_ref().is_some_and(|b| b.to == p.id))
                        .map(|q| q.id.clone())
                }),
            });
        }
        // The splices' covers (2026-11-05), each as a plate on its face of
        // the leg, through its thickness away from the leg.
        for sp in &j.splices {
            for c in &sp.covers {
                let (Some(normal), true) = (c.through, c.outline.len() >= 3) else {
                    s.notes.push(format!(
                        "splice {} at {}: its {} cover has no outline, left out of IFC",
                        sp.id,
                        j.id,
                        c.words()
                    ));
                    continue;
                };
                let id = format!(
                    "{}-{}{}",
                    sp.id,
                    c.face.as_str(),
                    c.leg
                        .map(|l| format!("-{}", l.as_str()))
                        .unwrap_or_default()
                );
                s.joint_plates.push(ExportPlate {
                    id: id.clone(),
                    joint: j.id.clone(),
                    thickness: c.thickness,
                    material: c.material.clone(),
                    outline: c.outline.clone(),
                    normal,
                    outline_given: c.outline_given,
                    members: sp.bolted.clone(),
                    assembly: vec![id],
                    welds: Vec::new(),
                    cover: Some((sp.id.clone(), c.words())),
                    bend: None,
                    bent_with: None,
                });
            }
        }
    }
    Ok(())
}

/// `a` of length 1; none for a vector of no length (or not finite).
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    (n > 0.0 && n.is_finite()).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// Whether the member from `from` to `to` has an axis and its
/// `reference` (when given) does not lie along it: else
/// [`member_axes`] takes the global axes or the default reference.
fn axes_given(from: [f64; 3], to: [f64; 3], reference: Option<[f64; 3]>) -> (bool, bool) {
    match unit(sub(to, from)) {
        None => (false, false),
        Some(x) => (true, reference.is_none_or(|r| unit(cross(x, r)).is_some())),
    }
}

/// A member's local axes as the finite-element model takes them
/// (`ohl_structures_fe`'s element axes): x along the member, y in the
/// plane of x and the reference (global z, or global x for a vertical
/// member), z = x × y; then turned by the roll about x. Never NaN: a
/// member of no length has the global axes, and a reference along the
/// member's axis is taken as none (the default reference); the export
/// refuses the first and says the second.
pub fn member_axes(
    from: [f64; 3],
    to: [f64; 3],
    reference: Option<[f64; 3]>,
    roll: f64,
) -> [[f64; 3]; 3] {
    let Some(x) = unit(sub(to, from)) else {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    };
    let default = if x[2].abs() > 0.999 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let r = reference.unwrap_or(default);
    // The default reference is never along x (|x × default| ≥ 0.04).
    let z = unit(cross(x, r))
        .or_else(|| unit(cross(x, default)))
        .unwrap_or([0.0, 0.0, 1.0]);
    let y = cross(z, x);
    let (s, c) = roll.sin_cos();
    let y2 = [0, 1, 2].map(|k| c * y[k] + s * z[k]);
    let z2 = [0, 1, 2].map(|k| -s * y[k] + c * z[k]);
    [x, y2, z2]
}

/// The structure file `text` (level 3: every member a section, a supported
/// joint) as plain data, its sections looked up in `library` first; the
/// load cases from `table` (none: no load cases), each with the
/// self-weight factor of its recipe in `recipes` (a case without a recipe:
/// 1), none at all where the file's `[analysis] self_weight` is off. Rows
/// without a value, and loads at points no joint or member carries, are
/// left out and listed in [`ExportStructure::notes`].
pub fn export_structure(
    text: &str,
    library: &SectionLibrary,
    table: Option<&LoadTable>,
    recipes: &[LoadCaseRecipe],
) -> Result<ExportStructure, String> {
    let structure = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let model = Model::from_structure_type_with_joint_details(
        text,
        library,
        &ohl_structures::bolts::BoltLibrary::default(),
        None,
    )?;
    export_of(&structure, &model, library, table, recipes)
}

/// The size of the outline box of `p` with the properties `q` (along y, along
/// z), and its centroid from the middle of that box, m.
pub(crate) fn outline_box(
    p: &ohl_sections::Section,
    q: &ohl_sections::Properties,
) -> ([f64; 2], [f64; 2]) {
    let centroid = if matches!(p.shape, Shape::General { .. }) {
        [0.0, 0.0]
    } else {
        [q.centroid[0] - q.width / 2.0, q.centroid[1] - q.depth / 2.0]
    };
    ([q.width, q.depth], centroid)
}

/// A library section's properties, each worked out once per thread (the
/// plastic moduli are slow to integrate and the joint layout exports the
/// same sections many times over); keyed by the whole section as read.
fn properties_of(p: &ohl_sections::Section) -> ohl_sections::Properties {
    thread_local! {
        static DONE: std::cell::RefCell<std::collections::HashMap<String, ohl_sections::Properties>> =
            Default::default();
    }
    let key = format!("{p:?}");
    DONE.with(|d| {
        if let Some(q) = d.borrow().get(&key) {
            return q.clone();
        }
        let q = p.properties();
        let mut d = d.borrow_mut();
        // Bounded: a long session editing sections starts again.
        if d.len() > 10_000 {
            d.clear();
        }
        d.insert(key, q.clone());
        q
    })
}

/// The largest moment at each attachment point (by label) over the cases.
type PointMoments<'a> = BTreeMap<&'a str, (f64, &'a str)>;

/// The moments at the attachment points of `table`, each point's largest
/// over the cases with its case: those the joints carry (`at_point`: a
/// row's load at its joint), and those left out.
fn point_moments<'a>(
    table: &'a LoadTable,
    at_point: impl Fn(&LoadRow) -> Option<ohl_structures_fe::PointLoad>,
) -> (PointMoments<'a>, PointMoments<'a>) {
    let mut out = (BTreeMap::new(), BTreeMap::new());
    for case in table.cases() {
        // Several rows at a point: their sum. Whether its joint carries a
        // moment is the joint's, the same for all of them.
        let mut here: BTreeMap<&str, ([f64; 3], bool)> = BTreeMap::new();
        for r in table.case(case) {
            if r.missing.is_none()
                && r.at == At::Point
                && let Some(l) = at_point(r).filter(|l| l.moment != [0.0; 3])
            {
                let (sum, carried) = here.entry(r.label.as_str()).or_default();
                *sum = add3(*sum, l.moment, 1.0);
                *carried = l.moment_applied;
            }
        }
        for (label, (m, carried)) in here {
            let size = dot3(m, m).sqrt();
            let list = if carried { &mut out.0 } else { &mut out.1 };
            let most = list.entry(label).or_insert((0.0, case));
            if size > most.0 {
                *most = (size, case);
            }
        }
    }
    out
}

/// How many points have a moment, and the largest in words; none: no point.
fn largest_moment(moments: &PointMoments<'_>) -> Option<(usize, String)> {
    let (label, (size, case)) = (moments.iter()).max_by(|a, b| a.1.0.total_cmp(&b.1.0))?;
    (*size > 0.0).then(|| {
        (
            moments.values().filter(|m| m.0 > 0.0).count(),
            format!(
                "the largest is {:.2} kN m at {label} in case {case}",
                size / 1000.0
            ),
        )
    })
}

/// [`export_structure`] of the structure read already: `structure` and its
/// model with the joint details (`model`; the bolt library it was built
/// with changes no member's axes or section).
pub(crate) fn export_of(
    structure: &StructureType,
    model: &Model,
    library: &SectionLibrary,
    table: Option<&LoadTable>,
    recipes: &[LoadCaseRecipe],
) -> Result<ExportStructure, String> {
    if model.members.is_empty() {
        return Err(format!(
            "structure {}: no members (exports need level 3: joints, members with \
             cross-sections, supports)",
            structure.id
        ));
    }
    let mut out = ExportStructure {
        id: structure.id.clone(),
        name: if structure.name.is_empty() {
            structure.id.clone()
        } else {
            structure.name.clone()
        },
        description: structure.description.clone(),
        connections: structure.connections.clone(),
        plates: structure.plates.clone(),
        splices: structure.splices.clone(),
        ..Default::default()
    };
    out.nodes = model
        .nodes
        .iter()
        .map(|n| ExportNode {
            id: n.id.clone(),
            point: n.point,
            fixed: n.fixed,
            spring: n.spring,
        })
        .collect();
    // Materials: the library's by id, the file's [[material]] by id.
    let file_material = |section: &str| -> Option<String> {
        structure
            .sections
            .iter()
            .find(|t| t.get("id").and_then(toml::Value::as_str) == Some(section))
            .and_then(|t| t.get("material").and_then(toml::Value::as_str))
            .map(str::to_owned)
    };
    let mut material_index: BTreeMap<String, usize> = BTreeMap::new();
    for s in &model.sections {
        let (material, profile) = match &s.profile {
            Some(p) => {
                let m = library
                    .material_of(p)
                    .ok_or_else(|| format!("cross-section {}: no material", s.id))?;
                let material = ExportMaterial {
                    id: m.id.clone(),
                    name: if m.name.is_empty() {
                        m.id.clone()
                    } else {
                        m.name.clone()
                    },
                    elasticity: m.elasticity,
                    shear_modulus: m.shear_modulus,
                    density: m.density,
                    yield_strength: m.yield_strength,
                };
                (material, Some(p))
            }
            None => {
                let id = file_material(&s.id).unwrap_or_else(|| format!("{}-material", s.id));
                let material = ExportMaterial {
                    id: id.clone(),
                    name: id,
                    elasticity: s.e,
                    shear_modulus: s.g,
                    density: s.density,
                    yield_strength: s.yield_strength,
                };
                (material, None)
            }
        };
        let m = match material_index.get(&material.id) {
            Some(&k) => k,
            None => {
                material_index.insert(material.id.clone(), out.materials.len());
                out.materials.push(material);
                out.materials.len() - 1
            }
        };
        let (shape, wpl, size, centroid, name) = match profile {
            Some(p) => {
                let q = properties_of(p);
                let (size, centroid) = outline_box(p, &q);
                (
                    Some(p.shape.clone()),
                    [q.wpl_y, q.wpl_z],
                    size,
                    centroid,
                    if p.name.is_empty() {
                        p.id.clone()
                    } else {
                        p.name.clone()
                    },
                )
            }
            None => (None, [None, None], [0.0, 0.0], [0.0, 0.0], s.id.clone()),
        };
        out.sections.push(ExportSection {
            id: s.id.clone(),
            name,
            material: m,
            shape,
            area: s.area,
            iy: s.iy,
            iz: s.iz,
            it: s.j,
            wpl,
            size,
            centroid,
        });
    }
    // A member of no length has no axes: refused (never NaN in a file);
    // a reference along the member's axis: the default reference, said.
    for m in &model.members {
        let (a, b) = (model.nodes[m.i].point, model.nodes[m.j].point);
        match axes_given(a, b, m.reference) {
            (false, _) => return Err(format!("member {}: zero length (no axes)", m.id)),
            (true, false) => out.notes.push(format!(
                "member {}: its reference lies along its axis; its axes are taken \
                 with the default reference",
                m.id
            )),
            (true, true) => {}
        }
    }
    out.members = model
        .members
        .iter()
        .map(|m| {
            let (a, b) = (model.nodes[m.i].point, model.nodes[m.j].point);
            ExportMember {
                id: m.id.clone(),
                nodes: [m.i, m.j],
                section: m.section,
                kind: match m.kind {
                    MemberKind::Truss => ExportKind::Truss,
                    MemberKind::Frame => ExportKind::Frame,
                    MemberKind::Cable => ExportKind::Cable,
                    MemberKind::Tension => ExportKind::Tension,
                },
                axes: member_axes(a, b, m.reference, m.roll),
                length: model.length(m),
                k: m.lk.map_or(m.k, |lk| lk / model.length(m)),
                pretension: m.pretension,
                bending: m.bending,
                check: m.check,
            }
        })
        .collect();
    if let Some(table) = table {
        // The dead-load factor (bolts, plates) is in no exported section or
        // load: taken into every case's factor on the self-weight.
        let steel = model.steel_weight();
        let dead = if steel > 0.0 {
            model.weight() / steel
        } else {
            1.0
        };
        // (Exactly the one factor, where all members have it.)
        let one = model.analysis.dead_load_factor;
        let dead = if (dead / one - 1.0).abs() < 1e-9 {
            one
        } else {
            dead
        };
        if dead != 1.0 && model.analysis.self_weight {
            out.notes.push(format!(
                "each load case's factor on the self-weight has the structure's dead-load \
                 factor in it, \u{d7} {dead:.4} (bolts, plates){}",
                if dead == one {
                    ""
                } else {
                    ": the mean of the members' own, right for the structure's whole weight, \
                     not member by member"
                }
            ));
        }
        let missing = table.missing().count();
        if missing > 0 {
            out.notes.push(format!(
                "{missing} load row(s) without a value left out (no line value, no area…)"
            ));
        }
        // The moments at the points (their offsets from their joints, a post
        // insulator's): on the joints as the run puts them; where only bars
        // meet a joint the run leaves them out, and so does the export.
        let at_point = |r: &LoadRow| {
            let force = [r.force[0], r.force[1], -r.force[2]];
            model.point_load_with(&r.label, force, r.moment)
        };
        let (carried, left_out) = point_moments(table, at_point);
        if let Some((points, what)) = largest_moment(&carried) {
            out.notes.push(format!(
                "the moments at {points} attachment point(s) (a point beside its joint, a fixed \
                 post insulator) are on their joints in the IFC4 analysis model, SAF and the CSV \
                 tables: {what}. See that the other program has read them: without them some \
                 of the members there bend less than they do"
            ));
        }
        if let Some((points, what)) = largest_moment(&left_out) {
            out.notes.push(format!(
                "NOT ON THE SAFE SIDE: the moments at {points} attachment point(s) are not in the \
                 export, only their forces, moved to the joints: only bars (trusses, tension-only \
                 members) meet these joints, and a bar takes no moment, so the members there can \
                 carry more than the other program finds; {what}. The structure's own run leaves \
                 them out as well. Safe with a member that is a frame at these joints"
            ));
        }
        // A moment typed in [[load]]: the load table has forces only.
        let typed = (table.rows.iter())
            .filter(|r| r.note.contains(ohl_structure_loads::MOMENT_NOT_IN_TABLE))
            .count();
        if typed > 0 {
            out.notes.push(format!(
                "NOT ON THE SAFE SIDE: the moments of {typed} [[load]] table(s) are not in the \
                 export, only their forces (the load table has no moments typed at a joint): the \
                 members there bend more than the other program finds. Safe with these moments \
                 added there"
            ));
        }
        if !structure.equipment.is_empty() {
            out.notes.push(crate::equipment::IN_THE_EXPORT.into());
        }
        for case in table.cases() {
            let recipe = recipes.iter().find(|r| r.name == case);
            // As the run (`analyse_one`): the structure's own setting off,
            // no case has a self-weight, whatever its recipe says
            // (2026-12-25; before, only the case `model` had none).
            let self_weight = if model.analysis.self_weight {
                recipe.map_or(1.0, LoadCaseRecipe::self_weight_factor)
            } else {
                0.0
            };
            // Line forces taking a share of the spans' pull (2026-11-10):
            // said with the export.
            if table
                .case(case)
                .any(|r| r.note.contains(ohl_structure_loads::SPAN_SHARE_ASSUMPTION))
            {
                out.notes.push(format!(
                    "NOT ON THE SAFE SIDE: case {case}: {}",
                    ohl_structure_loads::SPAN_SHARE_ASSUMPTION
                ));
            }
            let bare = ohl_structure_loads::bare_notes(table, case);
            out.notes
                .extend(bare.iter().map(|n| format!("case {case}: {n}")));
            let self_weight = self_weight * dead;
            let mut loads = Vec::new();
            for r in table.case(case).filter(|r| r.missing.is_none()) {
                // Table: right, ahead, down; structure axes: z up.
                let f = [r.force[0], r.force[1], -r.force[2]];
                let moment = (r.at == At::Point)
                    .then(|| at_point(r))
                    .flatten()
                    .filter(|l| l.moment_applied)
                    .map_or([0.0; 3], |l| l.moment);
                if f == [0.0; 3] && moment == [0.0; 3] {
                    continue;
                }
                let place = match r.at {
                    At::Point => model.attachment_node(&r.label).map(LoadPlace::Node),
                    At::Joint => model
                        .nodes
                        .iter()
                        .position(|n| n.id == r.label)
                        .map(LoadPlace::Node),
                    At::Member => model
                        .members
                        .iter()
                        .position(|m| m.id == r.label)
                        .map(LoadPlace::AlongMember),
                };
                let Some(place) = place else {
                    out.notes.push(format!(
                        "case {case}: {} {} carried by no joint or member, left out",
                        r.at.as_str(),
                        r.label
                    ));
                    continue;
                };
                let force = match place {
                    LoadPlace::AlongMember(m) => f.map(|x| x / out.members[m].length),
                    _ => f,
                };
                loads.push(ExportLoad {
                    label: r.label.clone(),
                    place,
                    force,
                    moment,
                });
            }
            // Its equipment (2026-12-27): each piece's load at its joint.
            if !structure.equipment.is_empty() {
                let run = crate::CaseToRun {
                    name: case.to_owned(),
                    strength: 1.0,
                    self_weight: recipe.map_or(1.0, LoadCaseRecipe::self_weight_factor),
                };
                let (nodal, said) =
                    crate::equipment::on_model_of(structure, recipe, &run, model, None);
                loads.extend(nodal.into_iter().map(|l| ExportLoad {
                    label: "equipment".into(),
                    place: LoadPlace::Node(l.node),
                    force: l.force,
                    moment: l.moment,
                }));
                for n in said.into_iter().filter(|n| ohl_document::is_warning(n)) {
                    let n = format!("case {case}: {n}");
                    if !out.notes.contains(&n) {
                        out.notes.push(n);
                    }
                }
            }
            out.load_cases.push(ExportLoadCase {
                name: case.to_owned(),
                description: recipe.map(|r| r.description.clone()).unwrap_or_default(),
                self_weight,
                loads,
            });
        }
    }
    Ok(out)
}
