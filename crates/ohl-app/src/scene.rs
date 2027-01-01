// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The 3D layers of a model, as renderer scenes.

use ohl_loads::route_types::TypeVersions;
use ohl_render::Scene;

use crate::model::Model;
use crate::own_types::DrawnWith;
use crate::selection::Selection;
use crate::worked_part::Why;

/// The layers of the 3D view, in drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    /// Ground surface (the active terrain surface).
    Ground,
    /// Other terrain surfaces shown, each in its colour.
    Surfaces,
    /// LiDAR points (other than ground).
    Points,
    /// Route alignments.
    Alignment,
    /// Structures: stick drawings, insulator strings.
    Structures,
    /// Wires of the selected weather case.
    Wires,
    /// Wires of the other weather cases (faded).
    OtherCases,
    /// Saved project lines shown for comparison (Versions menu), each in its
    /// colour.
    OtherLines,
    /// On a network (phase 6): the context around the working set, grey —
    /// the network's tiles, read-only, a drawing ([`crate::context_tiles`]).
    Context,
    /// Clearance violations: wire to target, red
    /// ([`View3d::marks`](crate::view3d::View3d::marks)).
    Clearances,
    /// A wire being strung (String wire tool).
    Draft,
    /// The selection, highlighted.
    Selection,
    /// Orthophotos (Project › Terrain › Backgrounds), under the plan view.
    Orthophotos,
    /// The aerial photos of the network's server joined, under the plan view
    /// ([`crate::server_tiles`]).
    ServerPhotos,
    /// The same over the ground of the 3D view ([`crate::server_ground`]).
    ServerGround,
    /// DXF drawings (Project › Terrain › Backgrounds), in the plan and 3D views.
    Drawings,
    /// The height model (File › Import › Height model…): shaded in the 3D
    /// view, a relief under the plan view ([`crate::height_model`]).
    HeightModel,
    /// Vegetation growing into the wires (Checks › Vegetation): a cyan dot
    /// joined to the wire.
    GrowIn,
    /// Danger trees (Checks › Vegetation): an orange trunk, a dashed line
    /// to the wire point it falls to.
    FallIn,
    /// Isoclearance lines on the ground (Checks › Vegetation).
    Isoclearance,
    /// Lines on the ground a distance beside the line (View › Lines on
    /// the ground beside the line, [`crate::ground_lines`]).
    GroundLines,
    /// The magnetic field (Checks › Electrical › Magnetic field): isolines
    /// from above, the cross-section panels' cuts, isosurfaces
    /// (translucent), each level in its colour ([`crate::field_overlay`]).
    MagneticField,
    /// The electric field (Checks › Electrical › Electric field): the
    /// cross-section panels' cuts, isosurfaces (translucent), each level in
    /// its colour ([`crate::field_overlay`]).
    ElectricField,
    /// The lightning shielding check (Checks › Electrical › Lightning
    /// shielding, 2026-10-31): the phases' exposed parts (red), the
    /// covered zone's boundary (translucent).
    Lightning,
    /// The ice shedding check (Checks › Ice shedding, 2026-11-02): the
    /// jumped spans, red where a clearance is short.
    IceShedding,
    /// Safety volumes around the wires (Checks › Safety volumes),
    /// translucent: drawn last.
    SafetyVolume,
    /// The rigid links of the attachment points at an offset from their
    /// joints (2026-10-21, [`crate::link_tool`]): magenta rods.
    RigidLinks,
    /// Contour lines of the ground (Project › Terrain › Contour lines, O37
    /// part 2), in the plan only; hidden until asked for.
    Contours,
    /// The questionable trees of Checks › Vegetation (2026-12-25): points
    /// without a tree base whose fall-in was not checked, violet crosses.
    Questionable,
}

impl Layer {
    /// All layers.
    pub const ALL: [Layer; 29] = [
        Layer::Ground,
        Layer::Surfaces,
        Layer::Points,
        Layer::Alignment,
        Layer::Structures,
        Layer::RigidLinks,
        Layer::Wires,
        Layer::OtherCases,
        Layer::OtherLines,
        Layer::Context,
        Layer::Clearances,
        Layer::Draft,
        Layer::Selection,
        Layer::Orthophotos,
        Layer::ServerPhotos,
        Layer::ServerGround,
        Layer::Drawings,
        Layer::HeightModel,
        Layer::GrowIn,
        Layer::FallIn,
        Layer::Questionable,
        Layer::Isoclearance,
        Layer::GroundLines,
        Layer::Contours,
        Layer::MagneticField,
        Layer::ElectricField,
        Layer::Lightning,
        Layer::IceShedding,
        Layer::SafetyVolume,
    ];

    /// Name in the layer panel.
    pub fn name(self) -> &'static str {
        match self {
            Layer::Ground => "Ground",
            Layer::Surfaces => "Other surfaces",
            Layer::Points => "LiDAR points",
            Layer::Alignment => "Alignments",
            Layer::Structures => "Structures",
            Layer::Wires => "Wires (selected case)",
            Layer::OtherCases => "Wires (other cases)",
            Layer::OtherLines => "Other branches",
            Layer::Context => "Context (network, a drawing)",
            Layer::Clearances => "Clearance violations",
            Layer::Draft => "Wire being strung",
            Layer::Selection => "Selection",
            Layer::Orthophotos => "Orthophotos (plan)",
            Layer::ServerPhotos => "Server's aerial photos (plan)",
            Layer::ServerGround => "Server's photos on the ground (3D)",
            Layer::Drawings => "Drawings (DXF)",
            Layer::HeightModel => "Height model",
            Layer::GrowIn => "Vegetation: grow-in",
            Layer::FallIn => "Vegetation: danger trees",
            Layer::Questionable => "Vegetation: questionable trees",
            Layer::Isoclearance => "Isoclearance lines",
            Layer::GroundLines => "Ground lines (beside the line)",
            Layer::MagneticField => "Magnetic field (isolines, surfaces)",
            Layer::ElectricField => "Electric field (isolines, surfaces)",
            Layer::Lightning => "Lightning shielding",
            Layer::IceShedding => "Ice shedding (jumped wires)",
            Layer::SafetyVolume => "Safety volumes",
            Layer::RigidLinks => "Rigid links (attachment points)",
            Layer::Contours => "Contour lines (plan)",
        }
    }
}

/// The groups of the Layers list (OHL-Design UI review,
/// 2026-10-26): each foldable, the folded ones kept between runs.
pub const LAYER_GROUPS: [(&str, &[Layer]); 4] = [
    (
        "Ground & survey",
        &[
            Layer::Ground,
            Layer::Surfaces,
            Layer::Points,
            Layer::GroundLines,
            Layer::Contours,
        ],
    ),
    (
        "Line",
        &[
            Layer::Alignment,
            Layer::Structures,
            Layer::RigidLinks,
            Layer::Wires,
            Layer::OtherCases,
            Layer::OtherLines,
            Layer::Context,
            Layer::Draft,
            Layer::Selection,
        ],
    ),
    (
        "Results",
        &[
            Layer::Clearances,
            Layer::GrowIn,
            Layer::FallIn,
            Layer::Questionable,
            Layer::Isoclearance,
            Layer::MagneticField,
            Layer::ElectricField,
            Layer::Lightning,
            Layer::IceShedding,
            Layer::SafetyVolume,
        ],
    ),
    (
        "Backgrounds",
        &[
            Layer::HeightModel,
            Layer::ServerPhotos,
            Layer::ServerGround,
            Layer::Orthophotos,
            Layer::Drawings,
        ],
    ),
];

/// The groups of the Layers list folded (by name), kept between runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerGroups {
    /// The names of the groups folded.
    pub folded: std::collections::BTreeSet<String>,
}

impl LayerGroups {
    const KEY: &str = "layer-groups-folded";

    /// As kept (none: every group open).
    pub fn load(storage: &dyn eframe::Storage) -> Self {
        let folded = storage
            .get_string(Self::KEY)
            .map(|s| {
                s.split(',')
                    .filter(|g| !g.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Self { folded }
    }

    /// Kept between runs.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let list: Vec<&str> = self.folded.iter().map(String::as_str).collect();
        storage.set_string(Self::KEY, list.join(","));
    }

    /// The layers' ticks in their groups, each group a folding header
    /// with how many of its layers show; `visible` changed by a tick.
    pub fn ui(
        &mut self,
        ui: &mut eframe::egui::Ui,
        visible: &mut std::collections::HashSet<Layer>,
    ) {
        use eframe::egui;
        for (name, layers) in LAYER_GROUPS {
            let on = layers.iter().filter(|l| visible.contains(l)).count();
            let open = !self.folded.contains(name);
            let r = egui::CollapsingHeader::new(format!("{name} ({on}/{})", layers.len()))
                .id_salt(("layer-group", name))
                .open(Some(open))
                .show(ui, |ui| {
                    for layer in layers {
                        let mut on = visible.contains(layer);
                        if ui.checkbox(&mut on, layer.name()).changed() {
                            if on {
                                visible.insert(*layer);
                            } else {
                                visible.remove(layer);
                            }
                        }
                    }
                });
            if r.header_response.clicked() {
                if open {
                    self.folded.insert(name.to_owned());
                } else {
                    self.folded.remove(name);
                }
            }
        }
    }
}

/// What a line of a structure drawing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The mast drawn when there is no stick drawing.
    Mast,
    /// A member: of the stick drawing, or an arm to an insulator.
    Member,
    /// An insulator string (or a V-string leg).
    Insulator,
}

/// Where a structure's type is placed: its position raised by its height
/// adjustment (the line's one rule, `ohl_line::links::feet`).
pub fn type_origin(st: &ohl_line::Structure) -> [f64; 3] {
    ohl_line::links::feet(st)
}

/// The body a structure is drawn with: its type's at level 2 or 3 on its
/// extension ([`ohl_structures_fe::drawn`]); none at level 1 or without a
/// type. What is known of it at once (its members' count and box, its
/// reach, its solids' triangles, its pole); the body itself made when first
/// asked for ([`BodyRef::made`]: the types' bodies are kept lean,
/// [`crate::model::drawn_bodies`]).
///
/// [`BodyRef::made`]: ohl_structures_fe::drawn::BodyRef::made
pub fn drawn_body<'a>(
    bodies: &'a ohl_structures_fe::drawn::Bodies,
    versions: &TypeVersions,
    st: &ohl_line::Structure,
) -> Option<ohl_structures_fe::drawn::BodyRef<'a>> {
    // Its own when drawn deflected (the line's reference state in use).
    if let Some(b) = bodies.placed_ref(&st.id) {
        return Some(b);
    }
    type_body(bodies, versions, st)
}

/// [`drawn_body`] of the type, whatever structure of that name is drawn
/// deflected (a branch shown beside).
pub fn type_body<'a>(
    bodies: &'a ohl_structures_fe::drawn::Bodies,
    versions: &TypeVersions,
    st: &ohl_line::Structure,
) -> Option<ohl_structures_fe::drawn::BodyRef<'a>> {
    bodies.get_placed_ref(versions.type_of(st)?, st.extension.as_deref(), &st.legs)
}

/// The versions of their types the structures of `line` read: the model's
/// line's kept, another project line's its own.
pub fn versions_of(model: &Model, line: &ohl_line::Line) -> std::sync::Arc<TypeVersions> {
    if std::ptr::eq(line, &*model.line) {
        model.type_versions()
    } else {
        std::sync::Arc::new(TypeVersions::of(line))
    }
}

/// The members of a structure as placed (levels 2 and 3), each with its
/// id (none: a body polyline); empty at level 1.
pub fn placed_members(
    bodies: &ohl_structures_fe::drawn::Bodies,
    versions: &TypeVersions,
    st: &ohl_line::Structure,
) -> Vec<(Option<String>, Vec<[f64; 3]>)> {
    members_of(drawn_body(bodies, versions, st), st)
}

/// [`placed_members`] of `body`.
fn members_of(
    body: Option<ohl_structures_fe::drawn::BodyRef<'_>>,
    st: &ohl_line::Structure,
) -> Vec<(Option<String>, Vec<[f64; 3]>)> {
    // (A body without members not made for none.)
    let Some(b) = body.filter(|b| b.members() > 0).map(|b| b.made()) else {
        return Vec::new();
    };
    b.members
        .iter()
        .map(|m| m.id.clone())
        .zip(b.placed_lines(type_origin(st), st.orientation_deg))
        .collect()
}

/// Gives the structures of drawing `d` (of `line`) their members and
/// poles' outlines at levels 2 and 3 (`bodies`): drawn on their own layer
/// instead of the symbol.
pub fn set_drawn_members(
    d: &mut ohl_drawing::RouteDrawing,
    line: &ohl_line::Line,
    bodies: &ohl_structures_fe::drawn::Bodies,
) {
    // The structures looked up here (the line's lookups are this
    // thread's), their members placed and projected side by side.
    let by_id: std::collections::HashMap<String, &ohl_line::Structure> = d
        .structures
        .iter()
        .filter_map(|m| Some((m.id.clone(), line.structure(&m.id)?)))
        .collect();
    let versions = &TypeVersions::of(line);
    d.set_members(|id| {
        let st = *by_id.get(id)?;
        drawn_body(bodies, versions, st)
            .filter(|b| b.members() > 0)
            .map(|b| b.made().placed_lines(type_origin(st), st.orientation_deg))
            .filter(|l| !l.is_empty())
    });
    d.set_poles(|id| {
        let st = *by_id.get(id)?;
        drawn_body(bodies, versions, st)
            .map(|b| {
                b.outline()
                    .placed_pole_rings(type_origin(st), st.orientation_deg)
            })
            .filter(|r| !r.is_empty())
    });
}

/// The alignments draped on the ground drawn, and every alignment point
/// (those on no alignment too) on it: kept by the line's version and the
/// ground drawn (2026-12-19: 70 ms at every change of the line's views on
/// a country network, the ground's height asked every 5 m of 154
/// routes).
pub type Draped = (Vec<Vec<[f64; 3]>>, Vec<[f64; 3]>);

fn alignments_draped(model: &Model) -> std::sync::Arc<Draped> {
    model
        .kept
        .alignments_draped
        .get((model.line_version, model.ground_drawn_key()), || {
            std::sync::Arc::new(alignments_draped_made(model))
        })
}

/// The alignments' layer of `draped` ([`alignments_draped`]): their runs
/// and points.
pub(crate) fn alignment_scene(origin: [f64; 3], draped: &Draped) -> Scene {
    let mut s = Scene::new(origin);
    let (runs, points) = draped;
    for pts in runs {
        s.polyline(pts, [90, 200, 220, 200], 1.5);
    }
    for p in points {
        s.point(*p, [90, 200, 220, 255], 8.0);
    }
    s
}

/// [`alignments_draped`] made.
pub(crate) fn alignments_draped_made(model: &Model) -> Draped {
    let line = &model.line;
    // (On the ground drawn: no piece is made for it.)
    let ground = model.ground_drawn();
    // Each alignment draped on its own, side by side on every core
    // (2026-12-19: 90 ms on one for the 154 routes of a country network,
    // at each piece of the ground drawn).
    let views = model.alignment_views();
    let centrelines: Vec<Vec<[f64; 3]>> = views.iter().map(|r| r.centreline(line)).collect();
    let threads = ohl_core::parallel::count();
    let runs = if centrelines.len() < 4 || threads < 2 {
        centrelines
            .iter()
            .map(|c| drape_alignment(c, ground.as_deref()))
            .collect()
    } else {
        draped_by_parts(
            &centrelines,
            ground.as_deref(),
            centrelines.len().div_ceil(threads),
        )
    };
    let points = line
        .alignment_points
        .iter()
        .map(|p| crate::selection::draped_on(ground.as_deref(), p.position))
        .collect();
    (runs, points)
}

/// Each of `centrelines` draped on `ground` ([`drape_alignment`]), in
/// their order, by parts of `per` on threads.
pub(crate) fn draped_by_parts(
    centrelines: &[Vec<[f64; 3]>],
    ground: Option<&ohl_terrain::Terrain>,
    per: usize,
) -> Vec<Vec<[f64; 3]>> {
    ohl_core::parallel::map_by_parts(centrelines, per, |c| drape_alignment(c, ground))
}

/// The longest piece of an alignment drawn where there is no ground, in
/// samples of 5 m (250 m).
const UNDRAPED: usize = 50;

/// Centreline `c` draped on `ground` (none: as it is), 0.3 m above it,
/// sampled every 5 m; where there is no ground it is straight, and only
/// every [`UNDRAPED`]th sample kept (2026-12-21: 850 000 pieces for a
/// country's routes, drawn at every height of the camera, the ground there
/// near the routes worked on only) ([`alignments_draped_made`]).
pub(crate) fn drape_alignment(
    c: &[[f64; 3]],
    ground: Option<&ohl_terrain::Terrain>,
) -> Vec<[f64; 3]> {
    // Draped on the ground, sampled every 5 m (a straight line
    // where there is none).
    let mut pts: Vec<[f64; 3]> = Vec::new();
    if ground.is_none() {
        pts.extend(c.iter().map(|p| [p[0], p[1], p[2] + 0.3]));
        return pts;
    }
    for w in c.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let n = ((len / 5.0).ceil() as usize).max(1);
        // The last sample without ground passed over, and how many since
        // the last kept.
        let mut passed: Option<[f64; 3]> = None;
        let mut since = 0;
        // (The one kept last had none either.)
        let mut bare = false;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let (x, y) = (
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            );
            let on = ground.as_ref().and_then(|g| g.height(x, y));
            let z = on.unwrap_or(w[0][2] + (w[1][2] - w[0][2]) * t);
            let p = [x, y, z + 0.3];
            since += 1;
            if on.is_none() && bare && i < n && since < UNDRAPED {
                passed = Some(p);
                continue;
            }
            // (The straight piece up to where the ground begins.)
            if on.is_some() {
                pts.extend(passed);
            }
            pts.push(p);
            passed = None;
            since = 0;
            bare = on.is_none();
        }
    }
    pts
}

/// Where a wire item lies, for placing it in the tiles: shared among
/// threads ([`WireMaker::placer`]).
#[derive(Clone, Copy)]
pub struct Placer<'a> {
    cases: &'a [crate::off_thread::Shared<crate::model::Solved>],
    own: &'a crate::model::Solved,
    faded: &'a [std::sync::Arc<crate::worked_part::NotCalculated>],
}

impl<'a> Placer<'a> {
    fn solved(&self, k: usize) -> Option<&'a crate::model::Solved> {
        if k == crate::own_case::OWN_CASE {
            Some(self.own)
        } else {
            self.cases.get(k).map(|c| &**c)
        }
    }

    /// Where `item` is in plan (its chunk) and what it is drawn with lies
    /// within; none: it is not drawn.
    pub fn place(&self, item: &WireItem) -> Option<([f64; 2], ohl_render::Bounds)> {
        let mut b = None;
        let at = match item {
            WireItem::Made(p) => {
                p.points.iter().for_each(|q| grow(&mut b, *q));
                p.anchor
            }
            WireItem::Yoke { case, yoke } => {
                let y = self.solved(*case)?.bundles.yokes.get(*yoke as usize)?;
                y.iter().for_each(|q| grow(&mut b, *q));
                let a = y.first()?;
                [a[0], a[1]]
            }
            _ => {
                let points = self.points(item).filter(|p| p.len() > 1)?;
                points.iter().for_each(|q| grow(&mut b, *q));
                if let WireItem::Jumper { case, jumper, .. } = item {
                    let j = self.solved(*case)?.jumpers.get(*jumper as usize)?;
                    j.point_positions.iter().for_each(|p| grow(&mut b, p.1));
                    j.supports.iter().for_each(|s| grow(&mut b, s.clamp));
                }
                // (Subconductors, bodies and clamps reach beyond the
                // wire.)
                if let Some(b) = &mut b {
                    for k in 0..3 {
                        b.min[k] -= 0.5;
                        b.max[k] += 0.5;
                    }
                }
                let m = middle(points);
                [m[0], m[1]]
            }
        };
        Some((at, b?))
    }

    /// The points of a wire (its bundle's centre).
    fn points(&self, item: &WireItem) -> Option<&'a [[f64; 3]]> {
        match item {
            WireItem::Span {
                case, shape, span, ..
            } => Some(
                &self
                    .solved(*case)?
                    .shapes
                    .get(*shape as usize)?
                    .spans
                    .get(*span as usize)?
                    .points,
            ),
            WireItem::Jumper { case, jumper, .. } => {
                Some(&self.solved(*case)?.jumpers.get(*jumper as usize)?.points)
            }
            WireItem::Faded { section, span } => Some(
                self.faded
                    .get(*section as usize)?
                    .spans
                    .get(*span as usize)?,
            ),
            WireItem::Yoke { .. } | WireItem::Made(_) => None,
        }
    }
}

/// [`Placer::place`] of each of `items`, in their order, found on every
/// core (each as found on one).
pub fn placed_on_every_core(
    placer: Placer<'_>,
    items: &[WireItem],
) -> Vec<Option<([f64; 2], ohl_render::Bounds)>> {
    /// Fewer items than this: placed on one core.
    const FEW: usize = 20_000;
    let threads = ohl_core::parallel::count();
    if items.len() < FEW || threads < 2 {
        return items.iter().map(|w| placer.place(w)).collect();
    }
    placed_by_parts(placer, items, items.len().div_ceil(threads))
}

/// [`placed_on_every_core`] by parts of `per` items, each on a thread.
pub(crate) fn placed_by_parts(
    placer: Placer<'_>,
    items: &[WireItem],
    per: usize,
) -> Vec<Option<([f64; 2], ohl_render::Bounds)>> {
    ohl_core::parallel::map_by_parts(items, per, |w| placer.place(w))
}

/// The pole of a structure at level 2 or 3 as placed: its outer outline
/// at each height (closed), bottom to top; empty without one.
pub fn placed_pole(
    bodies: &ohl_structures_fe::drawn::Bodies,
    versions: &TypeVersions,
    st: &ohl_line::Structure,
) -> Vec<Vec<[f64; 3]>> {
    drawn_body(bodies, versions, st).map_or_else(Vec::new, |b| {
        b.outline()
            .placed_pole_rings(type_origin(st), st.orientation_deg)
    })
}

/// The lines a structure is drawn with (and picked by): its members
/// (levels 2 and 3, `bodies`), else its stick drawing, else a mast up to
/// the highest point and arms out to its points; then its strings as given
/// (from their tops to their wire points).
pub fn structure_lines(
    bodies: &ohl_structures_fe::drawn::Bodies,
    versions: &TypeVersions,
    st: &ohl_line::Structure,
) -> Vec<(Part, Vec<[f64; 3]>)> {
    lines_of(drawn_body(bodies, versions, st), st)
}

/// [`structure_lines`] with `body`.
fn lines_of(
    body: Option<ohl_structures_fe::drawn::BodyRef<'_>>,
    st: &ohl_line::Structure,
) -> Vec<(Part, Vec<[f64; 3]>)> {
    let mut out = Vec::new();
    let members = members_of(body, st);
    if !members.is_empty() {
        for (_, m) in members {
            out.push((Part::Member, m));
        }
    } else if st.members.is_empty() {
        let top = st
            .points
            .iter()
            .map(|p| p.position[2])
            .fold(st.position[2], f64::max);
        let mast = |z: f64| [st.position[0], st.position[1], z];
        out.push((Part::Mast, vec![st.position, mast(top)]));
        for p in &st.points {
            out.push((Part::Member, vec![mast(p.position[2]), p.position]));
        }
    } else {
        for m in &st.members {
            out.push((Part::Member, m.to_vec()));
        }
    }
    for x in &st.strings {
        if let (Some(top), Some(wire)) = (st.node(&x.top), st.wire(&x.wire)) {
            out.push((Part::Insulator, vec![top.position(), wire.position]));
        }
    }
    out
}

/// A solved jumper's colour (its own, else its section's) and its
/// subconductor polylines, ending on the yokes at its ends
/// ([`ohl_line::bundles`]).
pub fn jumper_lines(
    line: &ohl_line::Line,
    j: &ohl_line::jumper::JumperShape,
    bundles: &ohl_line::bundles::BundleLines,
) -> ([u8; 3], Vec<Vec<[f64; 3]>>) {
    let def = line.jumper_by_id(&j.jumper);
    let col = def
        .and_then(|d| d.color.clone())
        .or_else(|| {
            def.and_then(|d| line.jumper_section(d))
                .map(|s| line.section_color(s))
        })
        .map_or([200, 200, 200], |c| rgb(&c));
    (col, jumper_wires(line, j, def, bundles))
}

/// The subconductors of solved jumper `j` (the line's `def`).
fn jumper_wires(
    line: &ohl_line::Line,
    j: &ohl_line::jumper::JumperShape,
    def: Option<&ohl_line::Jumper>,
    bundles: &ohl_line::bundles::BundleLines,
) -> Vec<Vec<[f64; 3]>> {
    match (bundles.jumpers.get(&j.jumper), def) {
        (Some(l), _) => l.clone(),
        (None, Some(d)) => line.jumper_bundle(d).polylines(&j.points),
        (None, None) => vec![j.points.clone()],
    }
}

/// `#rrggbb` → sRGB bytes (grey if not a colour).
pub fn rgb(hex: &str) -> [u8; 3] {
    ohl_core::text::parse_rgb(hex).unwrap_or([176, 184, 192])
}

/// Display colour of a LiDAR class, by its roles (noise magenta: shown
/// unless hidden in Project › Terrain › LiDAR classes shown).
pub fn class_color(scheme: &ohl_lidar::ClassScheme, code: u8) -> Option<[u8; 3]> {
    // The scheme's own colour, else one from the roles.
    if let Some(c) = scheme
        .class(code)
        .and_then(ohl_lidar::classes::ClassDef::rgb)
    {
        return Some(c);
    }
    role_color(scheme, code)
}

/// The colour of a class from its roles.
pub fn role_color(scheme: &ohl_lidar::ClassScheme, code: u8) -> Option<[u8; 3]> {
    let roles: Vec<&str> = scheme
        .class(code)
        .map(|c| c.roles.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let has = |r: &str| roles.iter().any(|x| x.contains(r));
    Some(if has("noise") {
        [200, 60, 200]
    } else if has("vegetation") {
        [70, 150, 70]
    } else if has("building") || has("substation") || has("tank") {
        [205, 95, 80]
    } else if has("water") {
        [70, 130, 210]
    } else if has("conductor") || has("wire") || has("jumper") {
        [235, 205, 70]
    } else if has("railway") || has("ropeway") {
        [180, 120, 200]
    } else if has("road") || has("bridge") {
        [150, 150, 150]
    } else if has("structure") || has("pole") || has("insulator") {
        [230, 230, 230]
    } else if has("ground") {
        [150, 125, 95]
    } else {
        [120, 160, 170]
    })
}

/// Off the routes worked on (Versions › Working on…): grey and faint (or not
/// drawn: Versions › Working on… › Hide the other routes).
pub(crate) const FADED: [u8; 4] = [130, 134, 140, 70];

/// How much is seen of a wire not solved yet, in its own colour
/// ([`crate::view_solves`]).
pub(crate) const NOT_YET_ALPHA: u8 = 110;

fn rgba(c: [u8; 3], a: u8) -> [u8; 4] {
    [c[0], c[1], c[2], a]
}

/// A polyline to draw, with the levels of detail it is drawn at: the
/// layers' common output, drawn whole ([`layer`]) or by chunk
/// ([`crate::chunks`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Prim {
    /// Where it belongs in plan (its chunk): a structure's position, a
    /// span's middle.
    pub anchor: [f64; 2],
    /// Points.
    pub points: Vec<[f64; 3]>,
    /// Colour.
    pub color: [u8; 4],
    /// Width, pixels.
    pub width: f32,
    /// Lowest and highest level of detail it is drawn at.
    pub levels: (usize, usize),
    /// Thinned to the layer's points per span at levels 1 and 2 (wires).
    pub thinned: bool,
    /// The points are triangles (three by three), drawn filled and lit,
    /// not a polyline: solid bodies (marker balls).
    pub filled: bool,
    /// A dot `width` px round at its first point, not a polyline (a body
    /// seen from afar).
    pub dot: bool,
    /// Drawn only within the solids distance
    /// ([`crate::lod::LodSettings::solids`]), whatever its level: the
    /// solids of members with a library profile and of poles.
    pub near: bool,
}

impl Prim {
    pub(crate) fn new(anchor: [f64; 3], points: Vec<[f64; 3]>, color: [u8; 4], width: f32) -> Self {
        Self {
            anchor: [anchor[0], anchor[1]],
            points,
            color,
            width,
            levels: (0, 0),
            thinned: false,
            filled: false,
            dot: false,
            near: false,
        }
    }

    pub(crate) fn at(mut self, lo: usize, hi: usize) -> Self {
        self.levels = (lo, hi);
        self
    }
}

/// What of an object is made of it: everything it is ever drawn with, what
/// one level of detail draws, or its solids within the solids distance
/// ([`Prim::near`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// Everything.
    All,
    /// A level of detail.
    Level(usize),
    /// The solids.
    Near,
}

impl Detail {
    /// Whether it holds what levels `lo` to `hi` draw.
    fn at(self, lo: usize, hi: usize) -> bool {
        match self {
            Detail::All => true,
            Detail::Level(l) => (lo..=hi).contains(&l),
            Detail::Near => false,
        }
    }

    /// Whether it holds the solids.
    fn near(self) -> bool {
        !matches!(self, Detail::Level(_))
    }
}

/// Grows `b` by `p`.
pub(crate) fn grow(b: &mut Option<ohl_render::Bounds>, p: [f64; 3]) {
    match b {
        Some(b) => {
            for (k, v) in p.into_iter().enumerate() {
                b.min[k] = b.min[k].min(v);
                b.max[k] = b.max[k].max(v);
            }
        }
        None => *b = Some(ohl_render::Bounds { min: p, max: p }),
    }
}

/// A string as solved, by where its solution is: the wire point `at` of
/// solved shape `of` of weather case `case`, or (`support`) the support
/// clamp `at` of solved jumper `of`.
#[derive(Debug, Clone, Copy)]
struct StringsAt {
    case: usize,
    of: u32,
    at: u32,
    support: bool,
}

/// A structure drawn: by its place in the line, its strings' places in
/// [`Structures::strings`], whether it has solids, and where it is.
#[derive(Debug, Clone)]
pub struct StructureItem {
    pub(crate) index: u32,
    strings: std::ops::Range<u32>,
    /// What its solids ([`Prim::near`]) lie within, when it has some: its
    /// body where it stands, not its points, which a line file may have
    /// elsewhere.
    pub near: Option<ohl_render::Bounds>,
    /// Where it stands in plan (its chunk).
    pub anchor: [f64; 2],
    /// What it is drawn with lies within.
    pub bounds: ohl_render::Bounds,
}

/// The structures of a line drawn, **by reference** (2026-12-17): what is
/// looked up and worked out for all of them once; the lines and solids of
/// one are made when its chunk is built ([`StructureMaker::make`]).
#[derive(Debug, Default)]
pub struct Structures {
    /// The structures drawn, in line order.
    pub items: Vec<StructureItem>,
    strings: Vec<StringsAt>,
    /// The volumes on the strings (a display option), by structure.
    volumes: std::collections::HashMap<u32, Vec<Prim>>,
    /// The foundations (a display option).
    pub(crate) foundations: crate::foundations_under::Drawn,
}

impl Structures {
    /// Those of `line` (solved in `cases`).
    ///
    /// Expected cost: one pass over the sections, the jumpers and the
    /// structures; nothing drawn is made but the volumes on the strings.
    pub fn new(
        model: &Model,
        line: &ohl_line::Line,
        cases: &[crate::off_thread::Shared<crate::model::Solved>],
        case: usize,
        tint: Option<[u8; 3]>,
    ) -> Self {
        Self::with(DrawnWith::worked_on(model), line, cases, case, tint)
    }

    /// [`Self::new`], its bodies, equipment and solutions those of `with`.
    fn with(
        with: DrawnWith<'_>,
        line: &ohl_line::Line,
        cases: &[crate::off_thread::Shared<crate::model::Solved>],
        case: usize,
        tint: Option<[u8; 3]>,
    ) -> Self {
        let model = with.model;
        let scope = model.scope_kept();
        let place: std::collections::HashMap<&str, u32> = line
            .structures
            .iter()
            .enumerate()
            .rev()
            .map(|(k, s)| (s.id.as_str(), k as u32))
            .collect();
        // The volumes on the strings (a display option): placed on each
        // string as solved, by structure.
        let fits: Vec<ohl_clearance::internal::StringFit> =
            if model.section_display.string_volumes && tint.is_none() {
                let empty = ohl_structures::InsulatorLibrary::default();
                ohl_clearance::internal::string_fits(
                    line,
                    model.types.as_ref().map_or(&empty, |(_, i)| i),
                )
            } else {
                Vec::new()
            };
        let fit_of: ohl_clearance::internal::FitIndex = fits
            .iter()
            .map(|f| ((f.structure.as_str(), f.label.as_str()), f))
            .collect();
        let mut placed: std::collections::HashMap<u32, Vec<ohl_clearance::volumes::Placed>> =
            std::collections::HashMap::new();
        // Each case's shapes by section, made when first wanted (the first
        // shape of a section, as a search finds it).
        let mut by_case: std::collections::HashMap<
            usize,
            std::collections::HashMap<&str, (u32, &ohl_line::solve::SectionShape)>,
        > = Default::default();
        // The strings as solved, by structure.
        let strung = crate::perf::span("structures: strings found");
        let mut found: Vec<(u32, StringsAt)> = Vec::new();
        for sec in &line.sections {
            // The strings to their clamps in each case drawn.
            for k in with.section_cases(&sec.id, case) {
                let Some(c) = with.solved(cases, k) else {
                    continue;
                };
                let index = by_case.entry(k).or_insert_with(|| {
                    let mut m = std::collections::HashMap::with_capacity(c.shapes.len());
                    for (n, s) in c.shapes.iter().enumerate() {
                        m.entry(s.section.as_str()).or_insert((n as u32, s));
                    }
                    m
                });
                let Some((n, shape)) = index.get(sec.id.as_str()) else {
                    continue;
                };
                for (at, (p, strings)) in sec.points.iter().zip(&shape.strings).enumerate() {
                    let Some(&s) = place.get(p.structure.as_str()) else {
                        continue;
                    };
                    if strings.is_empty() {
                        continue;
                    }
                    found.push((
                        s,
                        StringsAt {
                            case: k,
                            of: *n,
                            at: at as u32,
                            support: false,
                        },
                    ));
                    if fits.is_empty() {
                        continue;
                    }
                    for x in strings {
                        if let Some(fit) = fit_of.get(&(p.structure.as_str(), x.label.as_str())) {
                            placed
                                .entry(s)
                                .or_default()
                                .extend(ohl_clearance::internal::placed_shapes(fit, x, shape, at));
                        }
                    }
                }
            }
        }
        // Strings holding jumpers' support clamps: to the solved clamps, in
        // the cases the jumpers are drawn in.
        for (k, c) in model
            .shown(case)
            .into_iter()
            .filter_map(|k| Some((k, cases.get(k)?)))
        {
            for (n, j) in c.jumpers.iter().enumerate() {
                for (at, s) in j.supports.iter().enumerate() {
                    if let Some(&st) = place.get(s.structure.as_str()) {
                        found.push((
                            st,
                            StringsAt {
                                case: k,
                                of: n as u32,
                                at: at as u32,
                                support: true,
                            },
                        ));
                    }
                }
            }
        }
        found.sort_by_key(|f| f.0);
        drop(strung);
        let mut out = Structures {
            items: Vec::with_capacity(line.structures.len()),
            strings: found.iter().map(|f| f.1).collect(),
            volumes: Default::default(),
            foundations: Default::default(),
        };
        let maker = StructureMaker {
            with,
            model,
            line,
            cases,
            tint,
            scope: scope.clone(),
            of: &out,
            known_only: false,
            versions: versions_of(model, line),
        };
        // How far a type's body reaches: once each, kept while the bodies
        // drawn are the same.
        let reach = model
            .kept
            .body_reach
            .get(crate::kept::Same::of(&model.bodies), Default::default);
        let mut reach = reach
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let volumes: std::collections::HashMap<u32, Vec<Prim>> = placed
            .into_iter()
            .map(|(k, placed)| {
                let faded = maker.faded(&line.structures[k as usize]);
                (
                    k,
                    volumes_drawn(&line.structures[k as usize], &placed, faded),
                )
            })
            .collect();
        // (Of the routes worked on only.)
        let foundations = if model.foundations_shown() && tint.is_none() {
            crate::foundations_under::Drawn::of(model, line, |st| !maker.faded(st))
        } else {
            Default::default()
        };
        // (Of a branch's own types: not kept.)
        let mut own_reach = BodyReach::default();
        // What each reaches but its strings as solved: kept for the
        // model's line.
        let _given = crate::perf::span("structures: reach given");
        let given = std::ptr::eq(line, &*model.line).then(|| {
            model.kept.structure_reach.get(model.line_version, || {
                line.structures
                    .iter()
                    .map(|st| {
                        let mut b = None;
                        StructureMaker::reach_given(st, &mut b);
                        b.expect("its position")
                    })
                    .collect()
            })
        });
        drop(_given);
        let _items = crate::perf::span("structures: items");
        let equipped = with.has_equipment();
        let mut items = Vec::with_capacity(line.structures.len());
        let mut first = 0;
        for (k, st) in line.structures.iter().enumerate() {
            let k = k as u32;
            let mut next = first;
            while found.get(next).is_some_and(|f| f.0 == k) {
                next += 1;
            }
            let strings = first as u32..next as u32;
            first = next;
            // Off the route worked on, and those hidden.
            if model.hide_other_routes
                && scope
                    .as_ref()
                    .is_some_and(|s| !s.structures.contains(&st.id))
            {
                continue;
            }
            let (body, own) = with.body(&maker.versions, st);
            let mut bounds = match &given {
                Some(given) => Some(given[k as usize]),
                None => {
                    let mut b = None;
                    StructureMaker::reach_given(st, &mut b);
                    b
                }
            };
            maker.reach_solved(&strings, &mut bounds);
            let mut near = None;
            if equipped && let Some(e) = with.equipment(&maker.versions, st) {
                let [all, solid] = e.reach();
                all.for_each(|p| grow(&mut bounds, p));
                solid.for_each(|p| grow(&mut near, p));
            }
            if let Some(body) = body {
                let known = if own { &mut own_reach } else { &mut *reach };
                let of = body_box(st, body, known);
                for p in [of.min, of.max] {
                    grow(&mut bounds, p);
                    if body.triangles() > 0 {
                        grow(&mut near, p);
                    }
                }
            }
            for p in volumes
                .get(&k)
                .into_iter()
                .flatten()
                .flat_map(|v| &v.points)
            {
                grow(&mut near, *p);
            }
            foundations.reach(k, st, &mut near);
            items.push(StructureItem {
                index: k,
                strings,
                near,
                anchor: [st.position[0], st.position[1]],
                bounds: bounds.expect("its position"),
            });
        }
        out.items = items;
        out.volumes = volumes;
        out.foundations = foundations;
        out
    }
}

/// How far a body reaches from its type's origin: in plan whichever way it
/// is turned, and its lowest and highest point.
#[derive(Debug, Clone, Copy)]
pub struct Reach {
    radius: f64,
    z: [f64; 2],
}

/// What `body` lies within where `st` stands, whichever way it is turned;
/// how far each body reaches kept in `known`.
/// How far each body of the model's bodies reaches ([`Reach`]), by its
/// place in them (they are shared and never changed in place).
pub type BodyReach = std::collections::HashMap<usize, Reach>;

fn body_box(
    st: &ohl_line::Structure,
    body: ohl_structures_fe::drawn::BodyRef<'_>,
    known: &mut BodyReach,
) -> ohl_render::Bounds {
    // (Its reach as its lines, its pole and its solids give it, known
    // without the body: a lean body is not made for it.)
    let r = *known.entry(body.id()).or_insert_with(|| {
        body.reach().map_or(
            Reach {
                radius: 0.0,
                z: [0.0; 2],
            },
            |b| Reach {
                radius: b.radius,
                z: b.z,
            },
        )
    });
    let at = type_origin(st);
    ohl_render::Bounds {
        min: [at[0] - r.radius, at[1] - r.radius, at[2] + r.z[0]],
        max: [at[0] + r.radius, at[1] + r.radius, at[2] + r.z[1]],
    }
}

/// The volumes `placed` on the strings of `st`: filled, within the solids
/// distance, by their electrical state.
fn volumes_drawn(
    st: &ohl_line::Structure,
    placed: &[ohl_clearance::volumes::Placed],
    faded: bool,
) -> Vec<Prim> {
    use ohl_structures::ElectricalState;
    let mut out = Vec::new();
    for (state, color) in [
        (ElectricalState::Grounded, [150, 150, 155, 255]),
        (ElectricalState::Electrified, [240, 150, 60, 255]),
        (ElectricalState::Insulated, [225, 220, 180, 255]),
    ] {
        let points: Vec<[f64; 3]> = placed
            .iter()
            .filter(|p| p.state == state)
            .flat_map(|p| p.convex.mesh(12))
            .flatten()
            .collect();
        if points.is_empty() {
            continue;
        }
        let color = if faded { FADED } else { color };
        let mut s = Prim::new(st.position, points, color, 0.0).at(0, 0);
        s.filled = true;
        s.near = true;
        out.push(s);
    }
    out
}

/// The equipment `e` of a structure at `at`, as OHL-Structure draws it: each
/// piece the edges of its box and a rod to what holds it, within the solids
/// distance its faces.
fn equipment_drawn(
    out: &mut Vec<Prim>,
    e: crate::type_index::Placed<'_>,
    at: [f64; 3],
    colour: [u8; 4],
    detail: Detail,
) {
    let [r, g, b, a] = colour;
    for piece in e.pieces() {
        let edge = if piece.sized {
            [r / 2, g / 2, b / 2, a]
        } else {
            colour
        };
        if detail.at(0, 1) {
            out.push(Prim::new(at, piece.edges, edge, 1.5).at(0, 1));
            if let Some(rod) = piece.rod {
                out.push(Prim::new(at, rod.to_vec(), colour, 3.0).at(0, 1));
            }
        }
        if detail.near() && piece.sized {
            let mut faces = Prim::new(at, piece.faces, colour, 0.0).at(0, 0);
            faces.filled = true;
            faces.near = true;
            out.push(faces);
        }
    }
}

/// Every line a structure of the model's line is measured from: those it is
/// drawn with ([`structure_lines`]) and its equipment's.
pub fn structure_and_equipment(model: &Model, st: &ohl_line::Structure) -> Vec<Vec<[f64; 3]>> {
    let versions = model.type_versions();
    let equipment = model.type_index.placed(&versions, st);
    (structure_lines(&model.bodies, &versions, st).into_iter())
        .map(|(_, l)| l)
        .chain(equipment.into_iter().flat_map(|e| e.lines()))
        .collect()
}

/// Makes what structures are drawn with ([`Structures`]).
pub struct StructureMaker<'a> {
    /// What their bodies, equipment and solutions are taken from.
    with: DrawnWith<'a>,
    model: &'a Model,
    line: &'a ohl_line::Line,
    cases: &'a [crate::off_thread::Shared<crate::model::Solved>],
    /// One colour for everything (a project line).
    tint: Option<[u8; 3]>,
    scope: Option<std::sync::Arc<crate::model::Scope>>,
    of: &'a Structures,
    /// For their bounds only ([`structures_bounds`]): a body not made yet
    /// stood in for by its outline at its heights.
    known_only: bool,
    /// The versions of their types the line's structures are drawn as.
    versions: std::sync::Arc<TypeVersions>,
}

impl<'a> StructureMaker<'a> {
    /// For the structures `of` of `line`.
    pub fn new(
        model: &'a Model,
        line: &'a ohl_line::Line,
        cases: &'a [crate::off_thread::Shared<crate::model::Solved>],
        tint: Option<[u8; 3]>,
        of: &'a Structures,
    ) -> Self {
        Self {
            with: DrawnWith::worked_on(model),
            model,
            line,
            cases,
            tint,
            scope: model.scope_kept(),
            of,
            known_only: false,
            versions: versions_of(model, line),
        }
    }

    /// The corners of `outline` (a body's,
    /// [`ohl_structures_fe::drawn::BodyRef::members_outline`])
    /// at its lowest and highest z, as structure `st` places them.
    fn outline_placed(
        st: &ohl_line::Structure,
        (plan, z): (&[[f64; 2]], Option<[f64; 2]>),
    ) -> Vec<[f64; 3]> {
        let Some(z) = z else {
            return Vec::new();
        };
        let at = type_origin(st);
        z.iter()
            .flat_map(|z| {
                plan.iter().map(move |c| {
                    ohl_structures::structures::to_global(at, st.orientation_deg, [c[0], c[1], *z])
                })
            })
            .collect()
    }

    /// Off the route worked on: faded.
    fn faded(&self, st: &ohl_line::Structure) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|s| !s.structures.contains(&st.id))
    }

    /// The strings at `at` as solved: label, top, bottom, beyond their
    /// compression.
    fn solved(
        &self,
        at: &std::ops::Range<u32>,
        mut f: impl FnMut(&'a str, [f64; 3], [f64; 3], bool),
    ) {
        let all = &self.of.strings;
        let (a, b) = (at.start as usize, at.end as usize);
        for x in all.get(a..b).unwrap_or_default() {
            if x.support {
                let support = self
                    .cases
                    .get(x.case)
                    .and_then(|c| c.jumpers.get(x.of as usize))
                    .and_then(|j| j.supports.get(x.at as usize));
                if let Some(s) = support {
                    for l in &s.strings {
                        f(&l.label, l.top, s.clamp, false);
                    }
                }
            } else {
                let strings = self
                    .with
                    .solved(self.cases, x.case)
                    .and_then(|c| c.shapes.get(x.of as usize))
                    .and_then(|s| s.strings.get(x.at as usize));
                for l in strings.into_iter().flatten() {
                    f(&l.label, l.top, l.bottom, l.over);
                }
            }
        }
    }

    /// Grows `bounds` by what `st` is drawn with besides its body
    /// ([`body_box`]) and its strings as solved ([`Self::reach_solved`]):
    /// its points, members and strings as given (the same whatever the
    /// cases and routes).
    fn reach_given(st: &ohl_line::Structure, bounds: &mut Option<ohl_render::Bounds>) {
        grow(bounds, st.position);
        for p in &st.points {
            grow(bounds, p.position);
        }
        for p in st.members.iter().flatten() {
            grow(bounds, *p);
        }
        for x in &st.strings {
            if let (Some(top), Some(wire)) = (st.node(&x.top), st.wire(&x.wire)) {
                grow(bounds, top.position());
                grow(bounds, wire.position);
            }
        }
    }

    /// [`Self::reach_given`] grown by `strings` as solved.
    fn reach_solved(
        &self,
        strings: &std::ops::Range<u32>,
        bounds: &mut Option<ohl_render::Bounds>,
    ) {
        self.solved(strings, |_, top, bottom, _| {
            grow(bounds, top);
            grow(bounds, bottom);
        });
    }

    /// What structure `item` is drawn with.
    ///
    /// Levels of detail: 0 everything; 1 mast and arms (a lattice: a mast
    /// line up to its top attachment) and strings; 2 the mast line. The
    /// solids of members with a library profile and of poles at levels 2
    /// and 3 are `near`: drawn within the solids distance only.
    pub fn make(&self, out: &mut Vec<Prim>, item: &StructureItem, detail: Detail) {
        let Some(st) = self.line.structures.get(item.index as usize) else {
            return;
        };
        let (model, tint) = (self.model, self.tint);
        let faded = self.faded(st);
        let pick = |c: [u8; 4]| if faded { FADED } else { c };
        // Coloured by usage (Checks › Structure loads › Usage): the steel.
        let by_usage = tint
            .is_none()
            .then(|| model.usage_marks.get(&st.id))
            .flatten()
            .map(|m| rgba(m.color(), 255));
        let steel =
            pick(by_usage.unwrap_or_else(|| tint.map_or([215, 215, 220, 255], |c| rgba(c, 230))));
        let blue = pick(tint.map_or([120, 180, 255, 255], |c| rgba(c, 230)));
        let at = st.position;
        let (body, _) = self.with.body(&self.versions, st);
        let lattice = !st.members.is_empty() || body.is_some_and(|b| b.members() > 0);
        // Members with a profile (level 3) and poles at levels 2 and 3:
        // their solids within the solids distance (`near`), over the lines
        // they are drawn with from afar. The type's geometry is shared,
        // only moved here.
        // (For the bounds only, a body not made: its outline.)
        let outline = body.filter(|b| self.known_only && !b.is_made());
        if detail.near()
            && let Some(b) = body.filter(|b| b.triangles() > 0)
        {
            // (A body made when first drawn near.)
            let mut s = match outline {
                Some(b) => Prim::new(at, Self::outline_placed(st, b.solids_outline()), steel, 0.0),
                None => {
                    let mut s = Prim::new(
                        at,
                        b.made()
                            .placed_triangles(type_origin(st), st.orientation_deg),
                        steel,
                        0.0,
                    );
                    s.filled = true;
                    s
                }
            }
            .at(0, 0);
            s.near = true;
            out.push(s);
        }
        // (A lattice's members at level 0 only: not made for the others.)
        if detail.at(0, if lattice { 0 } else { 2 }) {
            let lines = match outline.filter(|b| b.members() > 0) {
                Some(b) => vec![(Part::Member, Self::outline_placed(st, b.members_outline()))],
                None => lines_of(body, st),
            };
            for (part, pts) in lines {
                let prim = match part {
                    // Stick drawings: the mast at every level, arms down
                    // to 1.
                    Part::Mast => Prim::new(at, pts, steel, 2.5).at(0, 2),
                    Part::Member if lattice => Prim::new(at, pts, steel, 1.5).at(0, 0),
                    Part::Member => Prim::new(at, pts, steel, 1.5).at(0, 1),
                    Part::Insulator => continue,
                };
                out.push(prim);
            }
        }
        if lattice && detail.at(1, 2) {
            // Levels 1 and 2 of a lattice: a mast line to its top.
            out.push(Prim::new(at, self.mast(st), steel, 2.5).at(1, 2));
        }
        // Unlinked attachment points (their joint gone from the type, or
        // unlinked): red, their loads left out of the structure check.
        if detail.at(0, 1) && st.structure_type.is_some() && tint.is_none() {
            for p in st.points.iter().filter(|p| p.unlinked) {
                let mut dot =
                    Prim::new(at, vec![p.position], crate::link_tool::UNLINKED, 13.0).at(0, 1);
                dot.dot = true;
                out.push(dot);
            }
        }
        if (detail.at(0, 1) || detail.near())
            && let Some(e) = self.with.equipment(&self.versions, st)
        {
            let own = ohl_structure_edit::geometry::EquipmentDrawn::COLOUR;
            equipment_drawn(out, e, at, pick(tint.map_or(own, |c| rgba(c, 230))), detail);
        }
        if detail.near()
            && let Some(v) = self.of.volumes.get(&item.index)
        {
            out.extend(v.iter().cloned());
        }
        // (The view is fitted on what stands above the ground.)
        if detail.near() && !self.known_only {
            let (crs, terrain) = (crate::stands_on::crs_of(self.line), model.ground.as_deref());
            (self.of.foundations).make(item.index, st, crs, terrain, out);
        }
        if !detail.at(0, 1) {
            return;
        }
        // The strings, as solved in the cases shown (else as given);
        // flagged ones (beyond the compression they may take) in red.
        let red = pick(tint.map_or([235, 60, 50, 255], |c| rgba(c, 230)));
        let mut solved = Vec::new();
        self.solved(&item.strings, |label, top, bottom, over| {
            solved.push((label, top, bottom, over));
        });
        for x in &st.strings {
            let before = out.len();
            for (_, top, bottom, over) in solved.iter().filter(|s| s.0 == x.label) {
                let col = if *over { red } else { blue };
                out.push(Prim::new(at, vec![*top, *bottom], col, 2.0).at(0, 1));
            }
            if out.len() == before
                && let (Some(top), Some(wire)) = (st.node(&x.top), st.wire(&x.wire))
            {
                out.push(Prim::new(at, vec![top.position(), wire.position], blue, 2.0).at(0, 1));
            }
        }
    }

    /// A lattice's mast line: up to its highest point.
    fn mast(&self, st: &ohl_line::Structure) -> Vec<[f64; 3]> {
        let at = st.position;
        let top = st
            .points
            .iter()
            .map(|p| p.position[2])
            .chain(st.members.iter().flatten().map(|p| p[2]))
            .fold(at[2], f64::max);
        vec![at, [at[0], at[1], top]]
    }
}

/// Structures of `line` (solved in `cases`), their strings drawn to the
/// solved clamps in every weather case their section is shown in (strings
/// swing with the wind, move with temperature); strings without a section
/// hang as given. `tint`: one colour for everything (a project line).
/// Their levels of detail: [`StructureMaker::make`].
pub fn structures(
    out: &mut Vec<Prim>,
    with: DrawnWith<'_>,
    line: &ohl_line::Line,
    cases: &[crate::off_thread::Shared<crate::model::Solved>],
    case: usize,
    tint: Option<[u8; 3]>,
) {
    let all = Structures::with(with, line, cases, case, tint);
    let mut maker = StructureMaker::new(with.model, line, cases, tint, &all);
    maker.with = with;
    for item in &all.items {
        maker.make(out, item, Detail::All);
    }
}

/// The bounds of the structures' layer ([`layer`], [`Layer::Structures`])
/// without making the bodies not made yet: each stood in for by the
/// corners of its plan's outline at its lowest and highest points
/// ([`ohl_structures_fe::drawn::BodyRef::members_outline`]), where its
/// turned members' extremes are (2026-12-20: the camera fitted at the opening made every body of a
/// country network).
///
/// Expected cost: the structures' layer without their members, a pass over
/// the line's structures.
pub fn structures_bounds(model: &Model, case: usize) -> Option<ohl_render::Bounds> {
    let line = &model.line;
    let all = Structures::new(model, line, &model.cases, case, None);
    let mut maker = StructureMaker::new(model, line, &model.cases, None, &all);
    maker.known_only = true;
    let mut out = Vec::new();
    for item in &all.items {
        maker.make(&mut out, item, Detail::All);
    }
    let mut s = Scene::new(model.origin);
    draw_prims(&mut s, &out, 0, usize::MAX);
    s.bounds()
}

/// The middle of a polyline's plan extent (its chunk).
fn middle(points: &[[f64; 3]]) -> [f64; 3] {
    let (a, b) = (points[0], points[points.len() - 1]);
    [
        0.5 * (a[0] + b[0]),
        0.5 * (a[1] + b[1]),
        0.5 * (a[2] + b[2]),
    ]
}

/// A wire or a thing on one, drawn: by where its solution is.
#[derive(Debug, Clone)]
pub enum WireItem {
    /// Span `span` of solved shape `shape` of weather case `case`
    /// (`arrow`: with its direction's arrow).
    Span {
        /// Weather case ([`crate::own_case::OWN_CASE`]: each section's own).
        case: usize,
        /// Its place among the case's shapes.
        shape: u32,
        /// Span.
        span: u32,
        /// With its direction, where the directions are shown.
        arrow: bool,
    },
    /// Solved jumper `jumper` of weather case `case`, the line's jumper
    /// `def`, and what is on it.
    Jumper {
        /// Weather case.
        case: usize,
        /// Its place among the case's jumpers.
        jumper: u32,
        /// Its place in the line.
        def: Option<u32>,
    },
    /// Span `span` of section `section` of those not calculated
    /// ([`Model::not_calculated_shown`]): grey, its routes not worked on;
    /// thin in its own colour, not solved yet ([`crate::view_solves`]).
    Faded {
        /// Its place among them.
        section: u32,
        /// Span.
        span: u32,
    },
    /// Yoke `yoke` of weather case `case`.
    Yoke {
        /// Weather case.
        case: usize,
        /// Its place among the case's yokes.
        yoke: u32,
    },
    /// Made already (what is on the spans, the sections not solved).
    Made(Prim),
}

/// Makes what wires are drawn with ([`WireItem`]).
pub struct WireMaker<'a> {
    model: &'a Model,
    line: &'a ohl_line::Line,
    cases: &'a [crate::off_thread::Shared<crate::model::Solved>],
    /// One colour for everything (a project line).
    tint: Option<[u8; 3]>,
    alpha: u8,
    styles: std::sync::Arc<crate::wire_style::Styles>,
    arrows: bool,
    scope: Option<std::sync::Arc<crate::model::Scope>>,
    faded: std::sync::Arc<Vec<std::sync::Arc<crate::worked_part::NotCalculated>>>,
}

/// Wires of `line` solved in `cases`: each section in the cases it is
/// drawn in ([`Model::section_cases`]: in the per-section view its own
/// display cases, and for the working line the case "Each section's own
/// case"), bundles as subconductors ending on the yokes, jumpers in the
/// cases shown for the line. `shown`: the cases shown (else the others,
/// faint). `tint`: one colour for everything (a project line).
///
/// Levels of detail: 0 every subconductor and the yokes; 1 and 2 one line
/// per bundle (the solved wire), thinned to the layer's points per span.
pub fn wires(
    out: &mut Vec<Prim>,
    model: &Model,
    line: &ohl_line::Line,
    cases: &[crate::off_thread::Shared<crate::model::Solved>],
    case: usize,
    shown: bool,
    tint: Option<[u8; 3]>,
) {
    let maker = WireMaker::new(model, line, cases, case, shown, tint);
    for item in maker.items(case, shown) {
        maker.make(out, &item, Detail::All);
    }
}

impl<'a> WireMaker<'a> {
    /// See [`wires`].
    pub fn new(
        model: &'a Model,
        line: &'a ohl_line::Line,
        cases: &'a [crate::off_thread::Shared<crate::model::Solved>],
        case: usize,
        shown: bool,
        tint: Option<[u8; 3]>,
    ) -> Self {
        // Colours and line codes (Project › Sections › Display options), the
        // directions as arrows in the case shown.
        let display = &model.section_display;
        Self {
            model,
            line,
            cases,
            tint,
            alpha: match (shown, tint) {
                (false, _) => 90,
                (true, Some(_)) => 230,
                (true, None) => 255,
            },
            styles: model.wire_styles(line, display.coloring),
            arrows: tint.is_none() && display.direction[crate::annotations::View::ThreeD as usize],
            scope: model.scope_kept(),
            // The sections not calculated because their routes are not
            // worked on: faded, thin, from their stringing data (display
            // only); on a large line, those no view has shown yet.
            faded: if shown && tint.is_none() && (!model.hide_other_routes || model.by_view()) {
                model.not_calculated_shown(case)
            } else {
                Default::default()
            },
        }
    }

    /// Weather case `k` as solved.
    fn solved(&self, k: usize) -> Option<&'a crate::model::Solved> {
        if k == crate::own_case::OWN_CASE {
            Some(&self.model.own.solved)
        } else {
            self.cases.get(k).map(|c| &**c)
        }
    }

    /// What is drawn, in the order it is drawn in.
    pub fn items(&self, case: usize, shown: bool) -> Vec<WireItem> {
        // With the line's lookups open (O17 phase W's question 27, decided
        // 2026-12-10): a section or jumper found by its id, a jumper's
        // section and bundle, looked up rather than searched through the
        // whole line for every wire drawn — the same objects, so the same
        // wires.
        if std::ptr::eq(self.line, &*self.model.line) {
            self.model.line_indexed(|| self.items_in(case, shown))
        } else {
            ohl_line::lookups::indexed(self.line, None, || self.items_in(case, shown))
        }
    }

    /// [`WireMaker::items`] within the line's lookups.
    fn items_in(&self, case: usize, shown: bool) -> Vec<WireItem> {
        let (model, line, tint) = (self.model, self.line, self.tint);
        let mut out = Vec::new();
        let faded_span = crate::perf::span("wire items: not calculated");
        for (n, drawn) in self.faded.iter().enumerate() {
            if model.hide_other_routes && drawn.why == Why::NotWorkedOn {
                continue;
            }
            for (k, points) in drawn.spans.iter().enumerate() {
                if points.len() > 1 {
                    out.push(WireItem::Faded {
                        section: n as u32,
                        span: k as u32,
                    });
                }
            }
        }
        // The case "Each section's own case (Sections table)" of the working
        // line: its sections drawn from its one solve, which is not among the
        // weather cases (2026-12-08: in 3D they were left out, nothing drawn
        // for them; [`Model::solved`]).
        let own =
            (shown && tint.is_none()).then_some((crate::own_case::OWN_CASE, &model.own.solved));
        let defs: std::collections::HashMap<&str, u32> = line
            .jumpers
            .iter()
            .enumerate()
            .rev()
            .map(|(k, j)| (j.id.as_str(), k as u32))
            .collect();
        // Each shape's section by the line's index kept by its version (the
        // working line; 2026-12-19: looked up by the lookups opened for
        // these items, all the sections' ids gathered again at each route
        // ticked, 65-150 ms on a country network): the same section, the
        // first of its id.
        let index = std::ptr::eq(line, &*model.line).then(|| model.line_index());
        let section = |id: &str| match &index {
            Some(i) => i
                .position(ohl_line::index::Of::Section, id)
                .and_then(|k| line.sections.get(k)),
            None => line.section_by_id(id),
        };
        drop(faded_span);
        let _cases_span = crate::perf::span("wire items: cases");
        let hidden = self.scope.as_ref().filter(|_| model.hide_other_routes);
        let cases_shown = model.shown(case);
        // (A line shown beside is not solved in each section's own case.)
        let section_cases = |id: &str| match tint {
            Some(_) => model.section_cases_beside(id, case),
            None => model.section_cases(id, case),
        };
        // Each case drawn as it is given (2026-12-15).
        for (k, solved) in self.cases.iter().enumerate().chain(own) {
            let this_case = shown == cases_shown.contains(&k);
            // Sections not solved in this case (the working line): dashed red
            // where they were last solved (else another case's shape, else
            // their chords).
            let _unsolved = crate::perf::span("wire items: not solved");
            if tint.is_none() {
                for (id, _) in &solved.unsolved {
                    if shown == section_cases(id).contains(&k) {
                        let mut made = Vec::new();
                        self.unsolved(&mut made, id, k);
                        out.extend(made.into_iter().map(WireItem::Made));
                    }
                }
            }
            drop(_unsolved);
            let _shapes = crate::perf::span("wire items: shapes");
            for (n, shape) in solved.shapes.iter().enumerate() {
                if shown != section_cases(&shape.section).contains(&k) {
                    continue;
                }
                // Only the sections of `line` (a project line shown: what
                // differs from the line worked on).
                if tint.is_some() && line.section_by_id(&shape.section).is_none() {
                    continue;
                }
                if hidden.is_some_and(|s| !s.sections.contains(&shape.section)) {
                    continue;
                }
                for span in 0..shape.spans.len() {
                    out.push(WireItem::Span {
                        case: k,
                        shape: n as u32,
                        span: span as u32,
                        arrow: this_case,
                    });
                }
                let mut made = Vec::new();
                self.on_section(&mut made, shape, section(&shape.section));
                out.extend(made.into_iter().map(WireItem::Made));
            }
            drop(_shapes);
            let _jumpers = crate::perf::span("wire items: jumpers, yokes");
            if this_case {
                for (n, j) in solved.jumpers.iter().enumerate() {
                    let def = defs.get(j.jumper.as_str()).copied();
                    if tint.is_some() && def.is_none() {
                        continue;
                    }
                    if hidden.is_some_and(|s| !s.jumpers.contains(&j.jumper)) {
                        continue;
                    }
                    out.push(WireItem::Jumper {
                        case: k,
                        jumper: n as u32,
                        def,
                    });
                }
            }
            // Yokes at the clamps (a bar, a triangle, a polygon), with their
            // section, in its cases.
            for (n, sec) in solved.bundles.yoke_sections.iter().enumerate() {
                if shown == section_cases(sec).contains(&k)
                    && (tint.is_none() || line.section_by_id(sec).is_some())
                {
                    out.push(WireItem::Yoke {
                        case: k,
                        yoke: n as u32,
                    });
                }
            }
        }
        out
    }

    /// The colour of a wire off the route worked on: faded.
    fn fade(&self, faded: bool, c: [u8; 3]) -> [u8; 4] {
        if faded { FADED } else { rgba(c, self.alpha) }
    }

    /// How section `n` of those not calculated is drawn: grey, its routes
    /// not worked on; in its own colour, not solved yet — thin and seen
    /// through where the wires are drawn as wires, from afar (`overview`)
    /// as when it is solved: only its spans' ends are seen there.
    fn faded_look(&self, n: u32, overview: bool) -> ([u8; 4], f32) {
        match self.faded.get(n as usize) {
            Some(d) if d.why == Why::NotYet => {
                let c = self.styles.section(&d.section).color;
                if overview {
                    (rgba(c, self.alpha), 2.0)
                } else {
                    (rgba(c, NOT_YET_ALPHA), 1.0)
                }
            }
            _ => (FADED, 1.0),
        }
    }

    /// The colour of span `shape`'s section.
    fn section_color(&self, section: &str, color: [u8; 3]) -> [u8; 4] {
        let faded = self
            .scope
            .as_ref()
            .is_some_and(|s| !s.sections.contains(section));
        self.fade(faded, self.tint.unwrap_or(color))
    }

    /// Where `item` is in plan (its chunk) and what it is drawn with lies
    /// within; none: it is not drawn (the tests: the index places them by
    /// [`placed_on_every_core`]).
    #[cfg(test)]
    pub fn place(&self, item: &WireItem) -> Option<([f64; 2], ohl_render::Bounds)> {
        self.placer().place(item)
    }

    /// What `WireMaker::place` needs, to be shared among threads (the
    /// model is not).
    pub fn placer(&self) -> Placer<'_> {
        Placer {
            cases: self.cases,
            own: &self.model.own.solved,
            faded: &self.faded,
        }
    }

    /// The points of a wire (its bundle's centre).
    fn points(&self, item: &WireItem) -> Option<&[[f64; 3]]> {
        self.placer().points(item)
    }

    /// `item` as the overview draws it (level 3): a span as one straight
    /// line in its colour, what is seen of it from tens of kilometres; a
    /// jumper, a yoke and what is on the wires not at all.
    pub fn overview(&self, item: &WireItem) -> Option<([[f64; 3]; 2], [u8; 4], f32)> {
        let ends = |p: &[[f64; 3]]| Some([*p.first()?, *p.last().filter(|_| p.len() > 1)?]);
        match item {
            WireItem::Span { case, shape, .. } => {
                let section = &self.solved(*case)?.shapes.get(*shape as usize)?.section;
                let color = self.section_color(section, self.styles.section(section).color);
                Some((ends(self.points(item)?)?, color, 2.0))
            }
            WireItem::Faded { section, .. } => {
                let (color, width) = self.faded_look(*section, true);
                Some((ends(self.points(item)?)?, color, width))
            }
            WireItem::Made(p) if p.levels.1 >= 2 && !p.filled && !p.dot => {
                Some((ends(&p.points)?, p.color, p.width))
            }
            _ => None,
        }
    }

    /// What `item` is drawn with.
    pub fn make(&self, out: &mut Vec<Prim>, item: &WireItem, detail: Detail) {
        self.made(out, item, detail);
    }

    /// [`WireMaker::make`]; none: its solution is not there.
    fn made(&self, out: &mut Vec<Prim>, item: &WireItem, detail: Detail) -> Option<()> {
        match item {
            WireItem::Made(p) => {
                if p.near && detail.near() || !p.near && detail.at(p.levels.0, p.levels.1) {
                    out.push(p.clone());
                }
            }
            WireItem::Faded { section, .. } => {
                if detail.at(0, 2) {
                    let points = self.points(item)?;
                    let (color, width) = self.faded_look(*section, false);
                    let mut p = Prim::new(middle(points), points.to_vec(), color, width).at(0, 2);
                    p.thinned = true;
                    out.push(p);
                }
            }
            WireItem::Yoke { case, yoke } => {
                if detail.at(0, 0) {
                    let y = self.solved(*case)?.bundles.yokes.get(*yoke as usize)?;
                    let steel = self.tint.unwrap_or([205, 205, 210]);
                    let mut ring = y.clone();
                    if y.len() > 2 {
                        ring.push(y[0]);
                    }
                    out.push(Prim::new(y[0], ring, rgba(steel, self.alpha), 2.0).at(0, 0));
                }
            }
            WireItem::Span {
                case,
                shape,
                span,
                arrow,
            } => {
                let solved = self.solved(*case)?;
                let shape = solved.shapes.get(*shape as usize)?;
                let points = &shape.spans.get(*span as usize)?.points;
                let style = self.styles.section(&shape.section);
                let color = self.section_color(&shape.section, style.color);
                wire(
                    out,
                    points,
                    || {
                        // Bundles: each subconductor (one section, solved
                        // and selected as one), ending on the yokes.
                        match solved
                            .bundles
                            .spans
                            .get(&(shape.section.clone(), *span as usize))
                        {
                            Some(l) => l.clone(),
                            None => vec![points.clone()],
                        }
                    },
                    color,
                    &style.pattern,
                    [1.5, 2.0],
                    detail,
                );
                if self.arrows
                    && *arrow
                    && let Some(f) = self
                        .styles
                        .directions(self.line)
                        .sections
                        .get(&shape.section)
                {
                    chevron(out, points, *f, 6.0, color, detail);
                }
            }
            WireItem::Jumper { case, jumper, def } => {
                let solved = self.solved(*case)?;
                let j = solved.jumpers.get(*jumper as usize)?;
                let def = def.and_then(|k| self.line.jumpers.get(k as usize));
                self.jumper(out, j, def, solved, detail);
            }
        }
        Some(())
    }

    /// Jumper `j` (the line's `def`) and what is on it.
    fn jumper(
        &self,
        out: &mut Vec<Prim>,
        j: &ohl_line::jumper::JumperShape,
        def: Option<&ohl_line::Jumper>,
        solved: &crate::model::Solved,
        detail: Detail,
    ) {
        let (tint, alpha) = (self.tint, self.alpha);
        let style = self.styles.jumper(&j.jumper);
        let faded = self
            .scope
            .as_ref()
            .is_some_and(|s| !s.jumpers.contains(&j.jumper));
        let color = self.fade(faded, tint.unwrap_or(style.color));
        let lines = || jumper_wires(self.line, j, def, &solved.bundles);
        wire(
            out,
            &j.points,
            lines,
            color,
            &style.pattern,
            [1.2, 1.5],
            detail,
        );
        if self.arrows
            && let Some(f) = self.styles.directions(self.line).jumpers.get(&j.jumper)
        {
            chevron(out, &j.points, *f, 1.5, color, detail);
        }
        if !detail.at(0, 1) {
            return;
        }
        // Its support clamps: a short bar along it.
        let steel = tint.unwrap_or([205, 205, 210]);
        // Its points and their objects (on a bundle, each subconductor's
        // place there).
        let subs_of = if j.point_positions.is_empty() {
            Vec::new()
        } else {
            lines()
        };
        for (label, at) in &j.point_positions {
            let object = def
                .and_then(|d| d.points.iter().find(|p| &p.label == label))
                .and_then(|p| p.object.as_ref());
            let subs = if subs_of.len() >= 2 {
                subs_of
                    .iter()
                    .map(|l| nearest_on_polyline(l, *at))
                    .collect()
            } else {
                Vec::new()
            };
            draw_point(
                out,
                *at,
                chord_direction(&j.points),
                object,
                &subs,
                [
                    tint.unwrap_or(SPAN_POINT_COLOR),
                    steel,
                    tint.unwrap_or(BALL_COLOR),
                ],
                alpha,
            );
        }
        for (s, c) in j
            .supports
            .iter()
            .zip(def.into_iter().flat_map(|d| d.supports()))
        {
            let h = c.clamp_length / 2.0;
            let (m, d) = (s.clamp, s.direction);
            let ends = vec![
                [0, 1, 2].map(|k| m[k] - d[k] * h),
                [0, 1, 2].map(|k| m[k] + d[k] * h),
            ];
            // Some decimetres long: close only (level 0).
            out.push(Prim::new(m, ends, rgba(steel, alpha), 4.0).at(0, 0));
        }
    }

    /// Section `id`, not solved in case `k`: dashed red where it was.
    fn unsolved(&self, out: &mut Vec<Prim>, id: &str, k: usize) {
        let Some(drawn) = self.model.unsolved_drawn(id, k) else {
            return;
        };
        let col = rgba(UNSOLVED_COLOR, self.alpha);
        for points in drawn.spans.iter().filter(|p| p.len() > 1) {
            let at = middle(points);
            // Its dashes longer farther ([`crate::lod::DASH_SCALE`]).
            for level in 0..=2 {
                let unit = DASH_UNIT * crate::lod::DASH_SCALE[level];
                for d in crate::wire_style::dashes(points, &UNSOLVED_DASHES, unit) {
                    let mut dash = Prim::new(at, d, col, 2.0).at(level, level);
                    dash.thinned = level > 0;
                    out.push(dash);
                }
            }
        }
    }

    /// What is on the wires of section `shape`: its spread objects, span
    /// points, bodies and spacers.
    /// (`section`: the shape's section of the line.)
    fn on_section(
        &self,
        out: &mut Vec<Prim>,
        shape: &ohl_line::solve::SectionShape,
        section: Option<&ohl_line::Section>,
    ) {
        let (line, tint, alpha) = (self.line, self.tint, self.alpha);
        // Marker balls and other bodies with a size, on the wire
        // (the bundle's centre) where they hang.
        // (Places by station as fractions, by distance from the
        // span's plan length.)
        let ball = tint.unwrap_or(BALL_COLOR);
        let def = section.map(|sec| line.section_with_fractions(sec));
        let place = |span: usize, at: ohl_line::SpanPlace| {
            let points = &shape.spans.get(span)?.points;
            at_fraction(points, at.fraction_of(plan_length(points)))
        };
        // Spread objects: the stretch of wire they lie on.
        let spread = tint.unwrap_or(BALL_COLOR);
        for (_, stretch) in def.iter().flat_map(|sec| spreads_drawn(sec, shape)) {
            out.push(Prim::new(stretch[0], stretch, rgba(spread, alpha), 5.0).at(0, 1));
        }
        // Span points (as solved, else where they are given): their
        // bodies to size (a ball as big as the body), clamps in
        // steel, bare points as dots.
        let dot = tint.unwrap_or(SPAN_POINT_COLOR);
        let steel = tint.unwrap_or([205, 205, 210]);
        for p in def.iter().flat_map(|sec| &sec.span_points) {
            let at = shape
                .span_points
                .iter()
                .find(|(l, _)| *l == p.label)
                .map(|(_, q)| *q)
                .or_else(|| place(p.span, p.at));
            let Some(at) = at else {
                continue;
            };
            let points = shape.spans.get(p.span).map(|sp| sp.points.as_slice());
            let along = points.map_or([1.0, 0.0], chord_direction);
            // Its subconductors there (a clamp across a bundle joins
            // them).
            let subs = match (def.as_ref(), points) {
                (Some(sec), Some(points)) => subconductors_at(sec, points, at),
                _ => Vec::new(),
            };
            draw_point(
                out,
                at,
                along,
                p.object.as_ref(),
                &subs,
                [dot, steel, ball],
                alpha,
            );
        }
        // The spacers it holds, red beyond their compression limit.
        for x in &shape.spacers {
            let col = match tint {
                Some(c) => c,
                None if x.over => [230, 40, 40],
                None => SPACER_COLOR,
            };
            out.push(Prim::new(x.ends[0], x.ends.to_vec(), rgba(col, alpha), 4.0).at(0, 1));
        }
    }
}

/// A wire along `points`, its subconductors `lines` (made when they are
/// drawn), in `color` and the line code `code`; widths `w` of a
/// subconductor and of a single wire.
fn wire(
    out: &mut Vec<Prim>,
    points: &[[f64; 3]],
    lines: impl Fn() -> Vec<Vec<[f64; 3]>>,
    color: [u8; 4],
    code: &[f64],
    w: [f32; 2],
    detail: Detail,
) {
    if points.len() < 2 {
        return;
    }
    let at = middle(points);
    if detail.at(0, 0) {
        let lines = lines();
        let bundle = lines.len() > 1;
        for l in lines {
            for d in crate::wire_style::dashes(&l, code, DASH_UNIT) {
                out.push(Prim::new(at, d, color, if bundle { w[0] } else { w[1] }).at(0, 0));
            }
        }
    }
    // Farther, one line per bundle, its line code's dashes longer
    // ([`crate::lod::DASH_SCALE`]: dashes of a metre and a half are not
    // seen kilometres away, thousands of them per span are drawn).
    if code.is_empty() {
        if detail.at(1, 2) {
            let mut centre = Prim::new(at, points.to_vec(), color, w[1]).at(1, 2);
            centre.thinned = true;
            out.push(centre);
        }
        return;
    }
    for level in 1..=2 {
        if !detail.at(level, level) {
            continue;
        }
        let unit = DASH_UNIT * crate::lod::DASH_SCALE[level];
        for d in crate::wire_style::dashes(points, code, unit) {
            let mut centre = Prim::new(at, d, color, w[1]).at(level, level);
            centre.thinned = true;
            out.push(centre);
        }
    }
}

/// The arrow of a wire's direction at its middle.
fn chevron(
    out: &mut Vec<Prim>,
    points: &[[f64; 3]],
    forward: bool,
    size: f64,
    color: [u8; 4],
    detail: Detail,
) {
    if !detail.at(0, 1) {
        return;
    }
    if let Some(legs) = crate::wire_style::chevron(points, forward, size, crate::wire_style::across)
    {
        for l in legs {
            out.push(Prim::new(l[1], l.to_vec(), color, 2.0).at(0, 1));
        }
    }
}

/// Length of a unit of the phases' line codes in 3D, m.
const DASH_UNIT: f64 = 1.5;

/// Colour of a section not solved in a weather case, drawn in its place
/// ([`Model::unsolved_drawn`]): red, dashed ([`UNSOLVED_DASHES`]).
pub const UNSOLVED_COLOR: [u8; 3] = [235, 50, 50];

/// The dashes of a section not solved (units on, off).
pub const UNSOLVED_DASHES: [f64; 2] = [3.0, 2.0];

/// Colour of marker balls and other bodies on the wires (aviation
/// orange).
const BALL_COLOR: [u8; 3] = [240, 110, 30];

/// Every solved copy of section `section` drawn (its weather cases), with
/// its case.
fn drawn_copies<'a>(
    model: &'a Model,
    section: &str,
    case: usize,
) -> Vec<(usize, &'a crate::model::Solved)> {
    model
        .section_cases(section, case)
        .into_iter()
        .filter_map(|k| model.solved(k).map(|c| (k, c)))
        .collect()
}

/// The spread objects of section `sec` (its places resolved,
/// [`ohl_line::Line::section_with_fractions`]) on its solved `shape`: each
/// one's index and the stretch of wire it lies on.
pub fn spreads_drawn(
    sec: &ohl_line::Section,
    shape: &ohl_line::solve::SectionShape,
) -> Vec<(usize, Vec<[f64; 3]>)> {
    sec.spread_loads()
        .into_iter()
        .filter_map(|l| {
            let points = &shape.spans.get(l.span)?.points;
            let h = plan_length(points);
            let stretch = between(points, l.start.fraction_of(h), l.end.fraction_of(h));
            (stretch.len() > 1).then_some((l.index, stretch))
        })
        .collect()
}

/// Where the subconductors of section `sec`'s bundle are at the point
/// `at` of a span's centre line `points` (none for a single wire or a
/// bundle without a spacing): around it in the plane across the wire
/// there ([`ohl_line::Section::bundle_offsets`]).
pub fn subconductors_at(
    sec: &ohl_line::Section,
    points: &[[f64; 3]],
    at: [f64; 3],
) -> Vec<[f64; 3]> {
    let offsets = sec.bundle_offsets();
    if offsets.len() < 2 {
        return Vec::new();
    }
    // The wire's direction there: the piece nearest to it.
    let near = points.windows(2).min_by(|a, b| {
        let d = |w: &[[f64; 3]]| {
            let m = [0, 1, 2].map(|k| 0.5 * (w[0][k] + w[1][k]) - at[k]);
            m[0] * m[0] + m[1] * m[1] + m[2] * m[2]
        };
        d(a).total_cmp(&d(b))
    });
    let Some(w) = near else {
        return Vec::new();
    };
    offsets
        .into_iter()
        .map(|o| ohl_line::bundle_point(at, w[0], w[1], o))
        .collect()
}

/// The point of polyline `line` nearest to `at` (`at` for an empty one).
pub fn nearest_on_polyline(line: &[[f64; 3]], at: [f64; 3]) -> [f64; 3] {
    let mut best = (f64::INFINITY, at);
    for w in line.windows(2) {
        let d = [0, 1, 2].map(|k| w[1][k] - w[0][k]);
        let len2: f64 = d.iter().map(|x| x * x).sum();
        let u = if len2 > 0.0 {
            ((0..3).map(|k| (at[k] - w[0][k]) * d[k]).sum::<f64>() / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [0, 1, 2].map(|k| w[0][k] + u * d[k]);
        let dist: f64 = (0..3).map(|k| (q[k] - at[k]).powi(2)).sum();
        if dist < best.0 {
            best = (dist, q);
        }
    }
    match line {
        [only] => *only,
        _ => best.1,
    }
}

/// A rod of diameter `d` from `a` to `b` (12 sides, its ends closed) as
/// triangles facing out.
pub fn rod_mesh(a: [f64; 3], b: [f64; 3], d: f64) -> Vec<[f64; 3]> {
    use std::f64::consts::PI;
    let v = [0, 1, 2].map(|k| b[k] - a[k]);
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len <= 0.0 || d <= 0.0 {
        return Vec::new();
    }
    let u = v.map(|x| x / len);
    let cross = |x: [f64; 3], y: [f64; 3]| {
        [
            x[1] * y[2] - x[2] * y[1],
            x[2] * y[0] - x[0] * y[2],
            x[0] * y[1] - x[1] * y[0],
        ]
    };
    // p, q across it, p × q = u: the rings wound to face out.
    let p = {
        let c = cross(u, [0.0, 0.0, 1.0]);
        let n = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        if n > 1e-9 {
            c.map(|x| x / n)
        } else {
            [1.0, 0.0, 0.0]
        }
    };
    let q = cross(u, p);
    let r = d / 2.0;
    let n = 12;
    let ring = |c: [f64; 3], i: usize| {
        let t = 2.0 * PI * i as f64 / n as f64;
        [0, 1, 2].map(|k| c[k] + r * (t.cos() * p[k] + t.sin() * q[k]))
    };
    let mut t = Vec::new();
    for i in 0..n {
        let (a0, a1, b0, b1) = (ring(a, i), ring(a, i + 1), ring(b, i), ring(b, i + 1));
        t.extend([a0, a1, b1, a0, b1, b0]);
        t.extend([a, a1, a0]);
        t.extend([b, b0, b1]);
    }
    t
}

/// A clamp's solid: its own shape when given; a cylinder across the line
/// on a bundle (`subs`: its subconductors there) bars joining the
/// subconductors, as it holds them all (a ring of them for three or more);
/// else a short cylinder along the wire, its clamp length. Drawn only: its
/// forces take its shape as given ([`ohl_line::LineObject::forces`]).
fn clamp_mesh(
    o: &ohl_line::LineObject,
    at: [f64; 3],
    along: [f64; 2],
    subs: &[[f64; 3]],
) -> Vec<[f64; 3]> {
    if let ohl_line::Shape::Cylinder {
        diameter,
        axis: ohl_line::Axis::Across,
        ..
    } = o.shape
        && subs.len() >= 2
        && diameter > 0.0
    {
        let edges = if subs.len() == 2 { 1 } else { subs.len() };
        return (0..edges)
            .flat_map(|k| rod_mesh(subs[k], subs[(k + 1) % subs.len()], diameter))
            .collect();
    }
    let own = body_mesh(&o.shape, at, along);
    if !own.is_empty() {
        return own;
    }
    body_mesh(
        &ohl_line::Shape::Cylinder {
            diameter: 0.12,
            length: o.clamp_length.unwrap_or(0.2).max(0.1),
            axis: ohl_line::Axis::Along,
        },
        at,
        along,
    )
}

/// A point on a wire at `at`, by its object: a body to its shape and size
/// (none without a size), a clamp in steel ([`clamp_mesh`]; `subs`: the
/// subconductors there, on a bundle), a bare point a small cross marker —
/// a mark, not a body (`colors`: bare, clamp, body).
///
/// Levels of detail: clamps and marks close only (level 0, decimetres:
/// not seen farther); a body to its shape at level 0, a dot at level 1
/// ([`crate::lod::BODY_DOT_PX`]: marker balls stay seen from afar).
fn draw_point(
    out: &mut Vec<Prim>,
    at: [f64; 3],
    along: [f64; 2],
    object: Option<&ohl_line::LineObject>,
    subs: &[[f64; 3]],
    colors: [[u8; 3]; 3],
    alpha: u8,
) {
    let mut body = false;
    let (triangles, color) = match object {
        // A bare point: three short strokes (vertical, along, across the
        // wire), drawn as lines.
        None => {
            let l = 0.4;
            let n = (along[0].hypot(along[1])).max(1e-9);
            let (ax, ay) = (along[0] / n, along[1] / n);
            for (dx, dy, dz) in [(0.0, 0.0, l), (ax * l, ay * l, 0.0), (-ay * l, ax * l, 0.0)] {
                out.push(
                    Prim::new(
                        at,
                        vec![
                            [at[0] - dx, at[1] - dy, at[2] - dz],
                            [at[0] + dx, at[1] + dy, at[2] + dz],
                        ],
                        rgba(colors[0], alpha),
                        3.0,
                    )
                    .at(0, 0),
                );
            }
            return;
        }
        // A clamp: steel, its own shape or a short cylinder along the
        // wire — on a bundle on each subconductor (decided 2026-11-14: as
        // fitted; one across the bundle joins them instead).
        Some(o) if o.kind == ohl_line::ObjectKind::Clamp => {
            let across = matches!(
                o.shape,
                ohl_line::Shape::Cylinder {
                    axis: ohl_line::Axis::Across,
                    ..
                }
            );
            let tris = if subs.len() >= 2 && !across {
                subs.iter()
                    .flat_map(|q| clamp_mesh(o, *q, along, &[]))
                    .collect()
            } else {
                clamp_mesh(o, at, along, subs)
            };
            (tris, colors[1])
        }
        // A body: one on each subconductor when ticked so.
        Some(o) => {
            body = true;
            let tris = if o.per_subconductor && subs.len() >= 2 {
                subs.iter()
                    .flat_map(|q| body_mesh(&o.shape, *q, along))
                    .collect()
            } else {
                body_mesh(&o.shape, at, along)
            };
            (tris, colors[2])
        }
    };
    if triangles.is_empty() {
        return;
    }
    let mut s = Prim::new(at, triangles, rgba(color, alpha), 0.0).at(0, 0);
    s.filled = true;
    out.push(s);
    if body {
        let mut d = Prim::new(at, vec![at], rgba(color, alpha), crate::lod::BODY_DOT_PX).at(1, 1);
        d.dot = true;
        out.push(d);
    }
}

/// The horizontal direction of a polyline's chord (along x without one).
pub fn chord_direction(points: &[[f64; 3]]) -> [f64; 2] {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => {
            let d = [b[0] - a[0], b[1] - a[1]];
            let n = d[0].hypot(d[1]);
            if n > 0.0 {
                [d[0] / n, d[1] / n]
            } else {
                [1.0, 0.0]
            }
        }
        _ => [1.0, 0.0],
    }
}

/// A body's solid as triangles facing out, at `at`, its axes along the
/// wire (`along`, horizontal), across the line and up: a sphere, a
/// cylinder (12 sides) along its axis, a box; given areas a sphere of the
/// wind area; a point nothing.
pub fn body_mesh(shape: &ohl_line::Shape, at: [f64; 3], along: [f64; 2]) -> Vec<[f64; 3]> {
    use std::f64::consts::PI;
    let e1 = [along[0], along[1], 0.0];
    let e2 = [-along[1], along[0], 0.0];
    let e3 = [0.0, 0.0, 1.0];
    let local =
        |x: f64, y: f64, z: f64| [0, 1, 2].map(|k| at[k] + x * e1[k] + y * e2[k] + z * e3[k]);
    let mut tris: Vec<[f64; 3]> = match *shape {
        ohl_line::Shape::Point => return Vec::new(),
        ohl_line::Shape::Sphere { diameter } if diameter > 0.0 => {
            return sphere(at, diameter / 2.0);
        }
        ohl_line::Shape::Areas { wind_area, .. } if wind_area > 0.0 => {
            return sphere(at, (wind_area / PI).sqrt());
        }
        ohl_line::Shape::Cylinder {
            diameter,
            length,
            axis,
        } if diameter > 0.0 && length > 0.0 => {
            let r = diameter / 2.0;
            let h = length / 2.0;
            // (along its axis, the two across it)
            let place = |s: f64, u: f64, v: f64| match axis {
                ohl_line::Axis::Along => local(s, u, v),
                ohl_line::Axis::Across => local(u, s, v),
                ohl_line::Axis::Vertical => local(u, v, s),
            };
            let n = 12;
            let ring = |s: f64, i: usize| {
                let a = 2.0 * PI * i as f64 / n as f64;
                place(s, r * a.cos(), r * a.sin())
            };
            let mut t = Vec::new();
            for i in 0..n {
                let (a0, a1, b0, b1) = (ring(-h, i), ring(-h, i + 1), ring(h, i), ring(h, i + 1));
                t.extend([a0, a1, b1, a0, b1, b0]);
                t.extend([place(-h, 0.0, 0.0), a1, a0]);
                t.extend([place(h, 0.0, 0.0), b0, b1]);
            }
            t
        }
        ohl_line::Shape::Box {
            along,
            across,
            height,
        } if along > 0.0 && across > 0.0 && height > 0.0 => {
            let (x, y, z) = (along / 2.0, across / 2.0, height / 2.0);
            let c = |i: usize| {
                local(
                    if i & 1 == 0 { -x } else { x },
                    if i & 2 == 0 { -y } else { y },
                    if i & 4 == 0 { -z } else { z },
                )
            };
            let faces = [
                [0, 1, 3, 2],
                [4, 6, 7, 5],
                [0, 4, 5, 1],
                [2, 3, 7, 6],
                [0, 2, 6, 4],
                [1, 5, 7, 3],
            ];
            faces
                .iter()
                .flat_map(|f| [c(f[0]), c(f[1]), c(f[2]), c(f[0]), c(f[2]), c(f[3])])
                .collect()
        }
        _ => return Vec::new(),
    };
    // Every triangle facing out (away from the centre).
    for t in tris.as_chunks_mut::<3>().0 {
        let u = [0, 1, 2].map(|k| t[1][k] - t[0][k]);
        let v = [0, 1, 2].map(|k| t[2][k] - t[0][k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let m = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0 - at[k]);
        if n[0] * m[0] + n[1] * m[1] + n[2] * m[2] < 0.0 {
            t.swap(1, 2);
        }
    }
    tris
}

/// Colour of span points.
const SPAN_POINT_COLOR: [u8; 3] = [90, 200, 230];

/// Colour of interphase spacers.
const SPACER_COLOR: [u8; 3] = [150, 210, 110];

/// Horizontal length of a span's polyline (its plan chord), m.
pub fn plan_length(points: &[[f64; 3]]) -> f64 {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]),
        _ => 0.0,
    }
}

/// The part of a span's polyline between two horizontal fractions.
pub fn between(points: &[[f64; 3]], from: f64, to: f64) -> Vec<[f64; 3]> {
    let (from, to) = (from.min(to).clamp(0.0, 1.0), from.max(to).clamp(0.0, 1.0));
    let (Some(a), Some(b)) = (points.first(), points.last()) else {
        return Vec::new();
    };
    let chord = [b[0] - a[0], b[1] - a[1]];
    let len2 = chord[0] * chord[0] + chord[1] * chord[1];
    if len2 <= 0.0 {
        return Vec::new();
    }
    let t = |p: &[f64; 3]| ((p[0] - a[0]) * chord[0] + (p[1] - a[1]) * chord[1]) / len2;
    let mut out: Vec<[f64; 3]> = at_fraction(points, from).into_iter().collect();
    out.extend(
        points
            .iter()
            .filter(|p| (from..=to).contains(&t(p)))
            .copied(),
    );
    out.extend(at_fraction(points, to));
    out
}

/// The point of a span's polyline at a horizontal fraction of the way
/// between its ends (measured along their plan chord).
pub fn at_fraction(points: &[[f64; 3]], fraction: f64) -> Option<[f64; 3]> {
    let (a, b) = (points.first()?, points.last()?);
    let chord = [b[0] - a[0], b[1] - a[1]];
    let len2 = chord[0] * chord[0] + chord[1] * chord[1];
    if len2 <= 0.0 {
        return None;
    }
    let t = |p: &[f64; 3]| ((p[0] - a[0]) * chord[0] + (p[1] - a[1]) * chord[1]) / len2;
    points.windows(2).find_map(|w| {
        let (t0, t1) = (t(&w[0]), t(&w[1]));
        ((t0 - fraction) * (t1 - fraction) <= 0.0 && t1 != t0).then(|| {
            let u = (fraction - t0) / (t1 - t0);
            [0, 1, 2].map(|k| w[0][k] + u * (w[1][k] - w[0][k]))
        })
    })
}

/// A sphere of radius `r` around `c` as triangles (12 around, 8 from
/// pole to pole), counter-clockwise seen from outside.
pub fn sphere(c: [f64; 3], r: f64) -> Vec<[f64; 3]> {
    use std::f64::consts::PI;
    let (around, down) = (12, 8);
    let at = |i: usize, j: usize| {
        let (phi, theta) = (
            PI * j as f64 / down as f64,
            2.0 * PI * i as f64 / around as f64,
        );
        [
            c[0] + r * phi.sin() * theta.cos(),
            c[1] + r * phi.sin() * theta.sin(),
            c[2] + r * phi.cos(),
        ]
    };
    let mut out = Vec::with_capacity(around * down * 6);
    for j in 0..down {
        for i in 0..around {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
            if j > 0 {
                out.extend([a, c, b]);
            }
            if j + 1 < down {
                out.extend([b, c, d]);
            }
        }
    }
    out
}

#[cfg(test)]
#[test]
fn spheres_face_out_and_are_lit_from_above() {
    let ball = sphere([0.0; 3], 1.0);
    for t in ball.as_chunks::<3>().0 {
        // Outward: the normal points away from the centre.
        let u = [0, 1, 2].map(|k| t[1][k] - t[0][k]);
        let v = [0, 1, 2].map(|k| t[2][k] - t[0][k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let c = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
        assert!((0..3).map(|k| n[k] * c[k]).sum::<f64>() > 0.0);
    }
    let top = ball
        .as_chunks::<3>()
        .0
        .iter()
        .find(|t| t.iter().all(|p| p[2] > 0.9))
        .unwrap();
    let bottom = ball
        .as_chunks::<3>()
        .0
        .iter()
        .find(|t| t.iter().all(|p| p[2] < -0.9))
        .unwrap();
    let c = [200, 100, 50, 255];
    assert!(lit(top, c)[0] > lit(bottom, c)[0]);
}

/// A clamp as drawn: without a shape a short cylinder along the wire; its
/// own cylinder across the line alone as given, on a bundle joining the
/// subconductors (a ring of bars on three); a rod's triangles face out.
#[cfg(test)]
#[test]
fn clamps_are_drawn_to_their_shape_and_across_a_bundle() {
    let extent = |t: &[[f64; 3]], k: usize| {
        let (lo, hi) = t.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p[k]), hi.max(p[k]))
        });
        hi - lo
    };
    let at = [0.0, 0.0, 10.0];
    let along = [1.0, 0.0];
    // No shape: along (x here), its clamp length.
    let mut clamp = ohl_line::LineObject::clamp(20.0);
    clamp.clamp_length = Some(0.25);
    let plain = clamp_mesh(&clamp, at, along, &[]);
    assert!((extent(&plain, 0) - 0.25).abs() < 1e-9);
    // Its own cylinder across (y): its length.
    clamp.shape = ohl_line::Shape::Cylinder {
        diameter: 0.06,
        length: 0.3,
        axis: ohl_line::Axis::Across,
    };
    let own = clamp_mesh(&clamp, at, along, &[]);
    assert!((extent(&own, 1) - 0.3).abs() < 1e-9 && extent(&own, 0) < 0.07);
    // A 2-bundle 0.4 m apart: one bar between its subconductors.
    let line = ohl_line::Line::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
    )
    .unwrap();
    let mut sec = line.sections[0].clone();
    (sec.bundle, sec.bundle_spacing, sec.bundle_rotation_deg) = (2, Some(0.4), None);
    let wire = [[-50.0, 0.0, 10.0], [50.0, 0.0, 10.0]];
    let subs = subconductors_at(&sec, &wire, at);
    assert_eq!(subs.len(), 2);
    let d = [0, 1, 2].map(|k| subs[1][k] - subs[0][k]);
    assert!(((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() - 0.4).abs() < 1e-9);
    let bar = clamp_mesh(&clamp, at, along, &subs);
    assert!(
        (extent(&bar, 1) - 0.4).abs() < 1e-6 && extent(&bar, 0) < 0.07,
        "{}",
        extent(&bar, 1)
    );
    // A 3-bundle: three bars, a ring through its subconductors.
    sec.bundle = 3;
    let subs = subconductors_at(&sec, &wire, at);
    assert_eq!(clamp_mesh(&clamp, at, along, &subs).len(), 3 * bar.len());
    // A single wire: no subconductors, the cylinder as given.
    (sec.bundle, sec.bundle_spacing) = (1, None);
    assert!(subconductors_at(&sec, &wire, at).is_empty());
    // A rod's triangles face away from its axis.
    for t in rod_mesh([0.0; 3], [0.0, 0.0, 1.0], 0.2).as_chunks::<3>().0 {
        let u = [0, 1, 2].map(|k| t[1][k] - t[0][k]);
        let v = [0, 1, 2].map(|k| t[2][k] - t[0][k]);
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let c = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0 - [0.0, 0.0, 0.5][k]);
        assert!((0..3).map(|k| n[k] * c[k]).sum::<f64>() > 0.0);
    }
}

/// A filled triangle's shade: its colour lit from the north-west, above,
/// on its outer side (counter-clockwise seen from outside); its shadow
/// side darker.
fn lit(t: &[[f64; 3]], color: [u8; 4]) -> [u8; 4] {
    let u = [0, 1, 2].map(|k| t[1][k] - t[0][k]);
    let v = [0, 1, 2].map(|k| t[2][k] - t[0][k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    let light = [-0.5, 0.5, 0.75];
    let l = (0.5f64 * 0.5 + 0.5 * 0.5 + 0.75 * 0.75).sqrt();
    let cos = (0..3).map(|k| n[k] * light[k]).sum::<f64>() / (len * l);
    let f = 0.35 + 0.65 * cos.max(0.0);
    let [r, g, b, a] = color;
    let shade = |x: u8| (f64::from(x) * f).min(255.0) as u8;
    [shade(r), shade(g), shade(b), a]
}

/// The primitives of a layer drawn as primitives (structures, wires,
/// other cases, project lines).
pub fn prims(model: &Model, layer: Layer, case: usize) -> Vec<Prim> {
    let mut out = Vec::new();
    let line = &model.line;
    match layer {
        Layer::Structures => {
            let with = DrawnWith::worked_on(model);
            structures(&mut out, with, line, &model.cases, case, None);
        }
        Layer::Wires | Layer::OtherCases => {
            wires(
                &mut out,
                model,
                line,
                &model.cases,
                case,
                layer == Layer::Wires,
                None,
            );
        }
        Layer::OtherLines => {
            // Each project line shown drawn as the working line is (strings
            // to their solved clamps, bundles, yokes, jumpers), in the same
            // weather cases, in its colour.
            // Only what differs from the line worked on, unless the
            // whole lines are asked for.
            for other in &model.other_lines {
                let tint = Some(other.color);
                let part;
                let line = if model.other_lines_whole {
                    &other.line
                } else {
                    part = other.differs.of_line(&other.line);
                    &part
                };
                let with = DrawnWith::branch(model, other.own_types.as_ref());
                structures(&mut out, with, line, &other.cases, case, tint);
                wires(&mut out, model, line, &other.cases, case, true, tint);
            }
        }
        _ => {}
    }
    out
}

/// Draws primitives at `level`, wires thinned to `per_span` points.
pub fn draw_prims<'a>(
    s: &mut Scene,
    prims: impl IntoIterator<Item = &'a Prim>,
    level: usize,
    per_span: usize,
) {
    for p in prims {
        if level < p.levels.0 || level > p.levels.1 {
            continue;
        }
        if p.filled {
            for t in p.points.as_chunks::<3>().0 {
                s.triangle(*t, [lit(t, p.color); 3]);
            }
        } else if p.dot {
            if let Some(at) = p.points.first() {
                s.point(*at, p.color, p.width);
            }
        } else if p.thinned && level > 0 {
            s.polyline(&thin(&p.points, per_span), p.color, p.width);
        } else {
            s.polyline(&p.points, p.color, p.width);
        }
    }
}

/// `n` (≥ 2) points of a polyline, evenly by index, both ends kept.
pub fn thin(points: &[[f64; 3]], n: usize) -> Vec<[f64; 3]> {
    let n = n.max(2);
    if points.len() <= n {
        return points.to_vec();
    }
    let last = points.len() - 1;
    (0..n)
        .map(|i| points[(i * last + (n - 1) / 2) / (n - 1)])
        .collect()
}

/// Shade of a triangle of another surface: its colour, lit like the
/// ground.
pub fn tinted_color(a: [f64; 3], b: [f64; 3], c: [f64; 3], tint: [u8; 3]) -> [u8; 4] {
    let g = ground_color(a, b, c);
    // The ground's light, as a factor of its base colour.
    let lit = f64::from(g[0]) / (120.0 * 1.3);
    rgba(tint.map(|x| (f64::from(x) * lit).min(255.0) as u8), 255)
}

/// Shade of a ground triangle (light from the north-west, above).
pub fn ground_color(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [u8; 4] {
    let light = {
        let l = [-0.5f64, 0.5, 0.75];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        l.map(|v| v / n)
    };
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let mut n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
    n = n.map(|x| x / len);
    if n[2] < 0.0 {
        n = n.map(|x| -x);
    }
    let lit = 0.4 + 0.6 * (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
    let col = [120.0, 108.0, 88.0].map(|x: f64| (x * lit * 1.3).min(255.0) as u8);
    rgba(col, 255)
}

/// Builds one layer of `model` for weather case `case`.
pub fn layer(model: &Model, layer: Layer, case: usize, selection: &Selection) -> Scene {
    let line = &model.line;
    let mut s = Scene::new(model.origin);
    match layer {
        Layer::Ground => {
            if let Some(g) = &model.ground_drawn() {
                g.each_triangle(|_, [a, b, c]| {
                    s.triangle([a, b, c], [ground_color(a, b, c); 3]);
                });
            }
        }
        Layer::Surfaces => {
            for o in &model.other_surfaces {
                let pts = o.terrain.points();
                for t in o.terrain.triangles() {
                    let [a, b, c] = t.map(|i| pts[i as usize]);
                    s.triangle([a, b, c], [tinted_color(a, b, c, o.color); 3]);
                }
            }
        }
        Layer::Points => {
            for (q, c) in &model.points {
                if model.hidden_classes.contains(c) {
                    continue;
                }
                if let Some(col) = class_color(&model.scheme, *c) {
                    let p = [0, 1, 2].map(|k| model.origin[k] + f64::from(q[k]) / 1000.0);
                    s.point(p, rgba(col, 255), 2.0);
                }
            }
        }
        Layer::Alignment => s = alignment_scene(model.origin, &alignments_draped(model)),
        // The rigid links: solid rods from the joints to the points.
        Layer::RigidLinks => {
            for (_, _, a, b) in crate::link_tool::drawn_links(model).iter() {
                s.polyline(&[*a, *b], crate::link_tool::RIGID, 4.0);
            }
        }
        // Full detail (the chunks draw these by level: crate::chunks).
        Layer::Structures | Layer::Wires | Layer::OtherCases | Layer::OtherLines => {
            draw_prims(&mut s, &prims(model, layer, case), 0, usize::MAX);
        }
        // Drawn from the clearance report ([`marks`]); orthophotos in plan
        // only.
        Layer::Clearances
        | Layer::Context
        | Layer::Draft
        | Layer::Orthophotos
        | Layer::ServerPhotos
        | Layer::ServerGround
        | Layer::HeightModel
        | Layer::GrowIn
        | Layer::FallIn
        | Layer::Questionable
        | Layer::Isoclearance
        | Layer::GroundLines
        | Layer::Contours
        | Layer::MagneticField
        | Layer::ElectricField
        | Layer::Lightning
        | Layer::IceShedding
        | Layer::SafetyVolume => {}
        Layer::Drawings => crate::backgrounds::scene(model, &mut s),
        Layer::Selection => {
            let hi = [255, 255, 255, 255];
            // The selection and the others selected (Shift or Cmd/Ctrl+click).
            for selection in crate::selection::all_selected(selection, model) {
                match selection {
                    Selection::Structure(id) => {
                        if let Some(st) = line.structure(id) {
                            // Its wire points where the strings hold them in
                            // the case shown (as solved), else as given.
                            let pieces = crate::selection::string_pieces(model, case);
                            for w in &st.wires {
                                for p in wire_drawn(st, w, &pieces) {
                                    s.point(p, hi, 9.0);
                                }
                            }
                            s.point(st.position, hi, 12.0);
                        }
                    }
                    Selection::Span { section, span } => {
                        // In every case it is drawn in, the
                        // copy clicked (else the first case's) the strongest.
                        let cases = model.section_cases(section, case);
                        let strong = model
                            .selection_case
                            .filter(|k| cases.contains(k))
                            .unwrap_or(cases[0]);
                        for k in cases {
                            let Some(solved) = model.solved(k) else {
                                continue;
                            };
                            let Some(sp) = solved
                                .shapes
                                .iter()
                                .find(|x| x.section == *section)
                                .and_then(|x| x.spans.get(*span))
                            else {
                                // Not solved in this case: its copy drawn
                                // dashed in its place, highlighted too.
                                if let Some(points) = model
                                    .unsolved_drawn(section, k)
                                    .and_then(|d| d.spans.get(*span).cloned())
                                    .filter(|p| p.len() > 1)
                                {
                                    let main = k == strong;
                                    s.polyline(&points, hi, if main { 5.0 } else { 2.5 });
                                } else if k == strong
                                    && let Some(points) =
                                        model.not_calculated_span(section, *span, case)
                                {
                                    // Not worked on, or not solved yet:
                                    // where it is drawn.
                                    s.polyline(&points, hi, 2.5);
                                }
                                continue;
                            };
                            let lines = match solved.bundles.spans.get(&(section.clone(), *span)) {
                                Some(l) => l.clone(),
                                None => vec![sp.points.clone()],
                            };
                            let main = k == strong;
                            let width = match (main, lines.len() > 1) {
                                (true, true) => 3.0,
                                (true, false) => 5.0,
                                (false, true) => 1.5,
                                (false, false) => 2.5,
                            };
                            for l in &lines {
                                s.polyline(l, hi, width);
                            }
                        }
                    }
                    Selection::Jumper(id) => {
                        let cases = model.shown(case);
                        let strong = model
                            .selection_case
                            .filter(|k| cases.contains(k))
                            .unwrap_or(case);
                        for k in cases {
                            let Some(solved) = model.solved(k) else {
                                continue;
                            };
                            if let Some(j) = solved.jumpers.iter().find(|x| &x.jumper == id) {
                                let (_, lines) = jumper_lines(line, j, &solved.bundles);
                                let width = if k == strong { 3.0 } else { 1.5 };
                                for l in &lines {
                                    s.polyline(l, hi, width);
                                }
                            }
                        }
                    }
                    Selection::Attachment { structure, set } => {
                        // The strings holding it where they are drawn in every
                        // case drawn (as solved), else as given; the copy
                        // clicked (else the case shown) the strongest.
                        let strong = model.selection_case.unwrap_or(case);
                        if let Some(st) = line.structure(structure)
                            && let Some(w) = st.wire_at_set(*set)
                        {
                            for k in crate::selection::drawn_cases(model, case) {
                                if k == strong {
                                    continue;
                                }
                                let pieces = crate::selection::string_pieces(model, k);
                                for &i in &st.component(&w.label).strings {
                                    let x = &st.strings[i];
                                    for (top, bottom) in pieces
                                        .get(&(st.id.clone(), x.label.clone()))
                                        .into_iter()
                                        .flatten()
                                    {
                                        s.polyline(&[*top, *bottom], hi, 1.5);
                                    }
                                }
                                for p in wire_drawn(st, w, &pieces) {
                                    s.point(p, hi, 7.0);
                                }
                            }
                            let pieces = crate::selection::string_pieces(model, strong);
                            for &i in &st.component(&w.label).strings {
                                let x = &st.strings[i];
                                match pieces.get(&(st.id.clone(), x.label.clone())) {
                                    Some(drawn) => {
                                        for (top, bottom) in drawn {
                                            s.polyline(&[*top, *bottom], hi, 3.0);
                                            s.point(*top, hi, 9.0);
                                        }
                                    }
                                    None => {
                                        if let (Some(top), Some(bottom)) =
                                            (st.node(&x.top), st.wire(&x.wire))
                                        {
                                            s.polyline(&[top.position(), bottom.position], hi, 3.0);
                                            s.point(top.position(), hi, 9.0);
                                        }
                                    }
                                }
                            }
                            for p in wire_drawn(st, w, &pieces) {
                                s.point(p, hi, 11.0);
                            }
                        }
                    }
                    Selection::String { structure, label } => {
                        // Where it is drawn in every case drawn (both wind
                        // sides), else as given; the copies in the case clicked
                        // (else the one shown) the strongest.
                        let strong = model.selection_case.unwrap_or(case);
                        for k in crate::selection::drawn_cases(model, case) {
                            if k == strong {
                                continue;
                            }
                            for (a, b) in crate::selection::string_pieces(model, k)
                                .get(&(structure.clone(), label.clone()))
                                .into_iter()
                                .flatten()
                            {
                                s.polyline(&[*a, *b], hi, 2.0);
                            }
                        }
                        let mut drawn = crate::selection::string_pieces(model, strong)
                            .get(&(structure.clone(), label.clone()))
                            .cloned()
                            .unwrap_or_default();
                        if drawn.is_empty()
                            && let Some(st) = line.structure(structure)
                            && let Some(x) = st.string(label)
                            && let (Some(top), Some(w)) = (st.node(&x.top), st.wire(&x.wire))
                        {
                            drawn.push((top.position(), w.position));
                        }
                        for (a, b) in drawn {
                            s.polyline(&[a, b], hi, 4.0);
                            s.point(a, hi, 9.0);
                            s.point(b, hi, 9.0);
                        }
                    }
                    Selection::Point { structure, label } => {
                        // Its rigid link (an attachment point at an offset).
                        for (_, _, a, b) in crate::link_tool::drawn_links(model)
                            .iter()
                            .filter(|l| &l.0 == structure && &l.1 == label)
                        {
                            s.polyline(&[*a, *b], hi, 5.0);
                            s.point(*a, hi, 9.0);
                        }
                        // A wire point: where it hangs in every case drawn.
                        let strong = model.selection_case.unwrap_or(case);
                        if let Some(st) = line.structure(structure)
                            && let Some(w) = st.wire(label)
                        {
                            for k in crate::selection::drawn_cases(model, case) {
                                let pieces = crate::selection::string_pieces(model, k);
                                for p in wire_drawn(st, w, &pieces) {
                                    s.point(p, hi, if k == strong { 12.0 } else { 8.0 });
                                }
                            }
                        } else if let Some(p) = selection.focus(model, case) {
                            s.point(p, hi, 12.0);
                        }
                    }
                    Selection::SpanPoint { section, label } => {
                        // Every case its section is drawn in.
                        let strong = model.selection_case.unwrap_or(case);
                        for (k, solved) in drawn_copies(model, section, case) {
                            let Some(p) = solved
                                .shapes
                                .iter()
                                .find(|x| x.section == *section)
                                .and_then(|x| x.span_points.iter().find(|(l, _)| l == label))
                                .map(|(_, p)| *p)
                            else {
                                continue;
                            };
                            s.point(p, hi, if k == strong { 12.0 } else { 8.0 });
                        }
                    }
                    Selection::Spread { section, index } => {
                        // Its stretch in every case its section is drawn in,
                        // the copy clicked the strongest.
                        let strong = model.selection_case.unwrap_or(case);
                        let def = line
                            .sections
                            .iter()
                            .find(|x| x.id == *section)
                            .map(|x| line.section_with_fractions(x));
                        for (k, solved) in drawn_copies(model, section, case) {
                            let Some(stretch) = def.as_ref().and_then(|def| {
                                let shape = solved.shapes.iter().find(|x| x.section == *section)?;
                                spreads_drawn(def, shape)
                                    .into_iter()
                                    .find(|(i, _)| i == index)
                                    .map(|(_, s)| s)
                            }) else {
                                continue;
                            };
                            let main = k == strong;
                            s.polyline(&stretch, hi, if main { 6.0 } else { 3.0 });
                            for p in [stretch[0], stretch[stretch.len() - 1]] {
                                s.point(p, hi, if main { 9.0 } else { 6.0 });
                            }
                        }
                    }
                    Selection::JumperPoint { jumper, label } => {
                        // Every case drawn.
                        let strong = model.selection_case.unwrap_or(case);
                        for k in crate::selection::drawn_cases(model, case) {
                            let Some(solved) = model.solved(k) else {
                                continue;
                            };
                            if let Some(p) = solved
                                .jumpers
                                .iter()
                                .find(|j| &j.jumper == jumper)
                                .and_then(|j| j.point_positions.iter().find(|(l, _)| l == label))
                                .map(|(_, p)| *p)
                            {
                                s.point(p, hi, if k == strong { 12.0 } else { 8.0 });
                            }
                        }
                    }
                    Selection::Spacer(id) => {
                        let strong = model.selection_case.unwrap_or(case);
                        let held = line
                            .spacers
                            .iter()
                            .find(|x| &x.id == id)
                            .map(|x| x.a.section.clone());
                        for (k, solved) in held
                            .iter()
                            .flat_map(|section| drawn_copies(model, section, case))
                        {
                            let Some(x) = solved
                                .shapes
                                .iter()
                                .flat_map(|x| &x.spacers)
                                .find(|x| &x.id == id)
                            else {
                                continue;
                            };
                            let [a, b] = x.ends;
                            let main = k == strong;
                            s.polyline(&[a, b], hi, if main { 5.0 } else { 2.5 });
                            s.point(a, hi, if main { 9.0 } else { 6.0 });
                            s.point(b, hi, if main { 9.0 } else { 6.0 });
                        }
                    }
                    Selection::AlignmentPoint { id } => {
                        if let Some(p) = crate::selection::alignment_point(model, id) {
                            s.point(p, hi, 12.0);
                            s.polyline(&[p, [p[0], p[1], p[2] + 30.0]], hi, 1.5);
                        }
                    }
                    Selection::LidarPoint(_) | Selection::SurveyPoint(_) => {
                        if let Some(p) = crate::selection::position(model, selection) {
                            s.point(p, hi, 10.0);
                        }
                    }
                    Selection::None => {}
                }
            }
        }
    }
    s
}

/// Clearance violations as drawn: a red line from the wire to the target,
/// a dot on the wire.
/// Dimmed while the check that found them is out of date (`stale`).
pub fn marks(origin: [f64; 3], marks: &[([f64; 3], [f64; 3])], stale: bool) -> Scene {
    let mut s = Scene::new(origin);
    let c = |rgba| crate::revision::dimmed(rgba, stale);
    for (at, target) in marks {
        s.polyline(&[*at, *target], c([255, 60, 50, 255]), 2.5);
        s.point(*at, c([255, 60, 50, 255]), 9.0);
        s.point(*target, c([255, 160, 60, 255]), 6.0);
    }
    s
}

/// Cyan of grow-in points, orange of danger trees (also in the plan and
/// the profile).
pub const GROW_IN: [u8; 3] = [60, 220, 230];
/// See [`GROW_IN`].
pub const FALL_IN: [u8; 3] = [255, 150, 40];
/// Violet of the questionable trees (points without a tree base, their
/// fall-in not checked): a colour of the program, crosses in every view.
pub const QUESTIONABLE: [u8; 3] = [215, 130, 255];

/// What Checks › Vegetation found, on layer `layer`: every grow-in point
/// (a dot) and every danger tree (its trunk from base to top), in the
/// user's two colours; the questionable trees (a cross standing in the
/// air, [`QUESTIONABLE`]); isoclearance lines in their colours; dimmed
/// while the report is out of date.
pub fn vegetation(origin: [f64; 3], overlay: &crate::vegetation::Overlay, layer: Layer) -> Scene {
    let mut s = Scene::new(origin);
    let c = |rgb: [u8; 3]| crate::revision::dimmed([rgb[0], rgb[1], rgb[2], 255], overlay.stale);
    match layer {
        // Every point found, one batch each (no line to the wire).
        Layer::GrowIn => {
            let col = c(overlay.colors[0]);
            for p in overlay.grow.points() {
                s.point(p, col, 6.0);
            }
        }
        Layer::FallIn => {
            let col = c(overlay.colors[1]);
            for (top, base) in overlay.fall.trees() {
                s.polyline(&[base, top], col, 2.0);
                s.point(top, col, 6.0);
            }
        }
        Layer::Questionable => {
            let col = c(QUESTIONABLE);
            // Half the size of a cross, m: two upright crosses at right
            // angles, a cross from every side; the dot is seen from afar.
            const H: f64 = 0.8;
            for p in overlay.questionable.iter() {
                for (x, y) in [(H, 0.0), (-H, 0.0), (0.0, H), (0.0, -H)] {
                    let end = |k: f64| [p[0] + k * x, p[1] + k * y, p[2] + k * H];
                    s.polyline(&[end(-1.0), end(1.0)], col, 2.0);
                }
                s.point(*p, col, 5.0);
            }
        }
        Layer::Isoclearance => {
            for (_, rgb, points) in &overlay.lines {
                // Lifted a little off the ground.
                let pts: Vec<[f64; 3]> = points.iter().map(|p| [p[0], p[1], p[2] + 0.2]).collect();
                s.polyline(&pts, c(*rgb), 1.5);
            }
        }
        _ => {}
    }
    s
}

/// A wire being strung: its points joined, yellow; and what a replacement
/// would remove, red.
pub fn draft(
    origin: [f64; 3],
    points: &[[f64; 3]],
    removed: &[Vec<[f64; 3]>],
    ghost: &crate::span_tool::Ghost,
) -> Scene {
    let mut s = Scene::new(origin);
    // What a replacement would remove (Replace structure), red.
    for l in removed {
        s.polyline(l, [255, 60, 60, 255], 4.0);
    }
    // What the On span window would add (light blue): its places on the
    // wire as solved, a thin line down to the ground under each, a
    // spread's stretch.
    if ghost.stretch.len() > 1 {
        s.polyline(&ghost.stretch, GHOST_COLOR, 6.0);
    }
    // What Place by station would place: outlines and the lines across.
    for l in ghost.lines.iter().filter(|l| l.len() > 1) {
        s.polyline(l, GHOST_COLOR, 2.0);
    }
    for d in &ghost.drops {
        s.polyline(d, GHOST_COLOR, 1.5);
    }
    for p in &ghost.points {
        s.point(*p, GHOST_COLOR, 16.0);
    }
    if points.len() > 1 {
        s.polyline(points, [255, 220, 60, 255], 3.0);
    }
    for p in points {
        s.point(*p, [255, 220, 60, 255], 11.0);
    }
    s
}

/// What a tool's window would add, drawn before it is added (light blue:
/// the On span window's places, in every view).
pub const GHOST_COLOR: [u8; 4] = [120, 210, 255, 255];

/// Where wire point `w` of `st` is drawn: the ends of the strings to it as
/// solved (`pieces`: the case shown), else where it is
/// given (a wire point without a string, or a case not solved yet).
pub(crate) fn wire_drawn(
    st: &ohl_line::Structure,
    w: &ohl_line::WirePoint,
    pieces: &crate::selection::StringPieces,
) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = st
        .strings
        .iter()
        .filter(|x| x.wire == w.label)
        .filter_map(|x| pieces.get(&(st.id.clone(), x.label.clone())))
        .flatten()
        .map(|(_, bottom)| *bottom)
        .collect();
    out.dedup();
    if out.is_empty() {
        out.push(w.position);
    }
    out
}
