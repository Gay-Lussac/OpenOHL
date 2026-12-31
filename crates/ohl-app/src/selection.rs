// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What is selected, shared by all views; what can be clicked (snaps);
//! picking.

use std::collections::BTreeSet;

use crate::model::Model;

/// The selected object.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selection {
    /// Nothing.
    #[default]
    None,
    /// A structure, by id.
    Structure(String),
    /// A jumper, by id.
    Jumper(String),
    /// A span: section id and span index.
    Span {
        /// Section id.
        section: String,
        /// Span index in the section.
        span: usize,
    },
    /// A wire point of a structure where wires end (with the strings
    /// holding it), by its set.
    Attachment {
        /// Structure id.
        structure: String,
        /// Set.
        set: u32,
    },
    /// A string of a structure (one of a section's, or a helping string
    /// of a jumper), by its label.
    String {
        /// Structure id.
        structure: String,
        /// The string's label.
        label: String,
    },
    /// A point of a structure strings hang from: a structure point or a
    /// wire point, by its label (picked while Add string is held).
    Point {
        /// Structure id.
        structure: String,
        /// The point's label.
        label: String,
    },
    /// An alignment point (on any number of alignments).
    AlignmentPoint {
        /// Its id.
        id: String,
    },
    /// A point on a span where spacers are clamped, by its section and
    /// label.
    SpanPoint {
        /// Section id.
        section: String,
        /// The span point's label.
        label: String,
    },
    /// A spread object on a span, by its section and its index among
    /// the section's spreads (their labels may be empty).
    Spread {
        /// Section id.
        section: String,
        /// Index in the section's spreads.
        index: usize,
    },
    /// An interphase spacer, by id.
    Spacer(String),
    /// A point along a jumper, by its jumper and label.
    JumperPoint {
        /// Jumper id.
        jumper: String,
        /// The point's label.
        label: String,
    },
    /// A LiDAR point drawn: millimetres from the model's origin and its
    /// class, as drawn ([`lidar_xyz`]); the editor finds the stored point
    /// behind it ([`crate::lidar_edit`]).
    LidarPoint(crate::model::LidarPoint),
    /// A point of the ground surface (survey), by where it is.
    SurveyPoint(Place),
}

/// Exactly where a point is, m: two are the same when they are to the bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place([u64; 3]);

impl From<[f64; 3]> for Place {
    fn from(p: [f64; 3]) -> Self {
        Self(p.map(f64::to_bits))
    }
}

impl Place {
    /// Its coordinates.
    pub fn at(self) -> [f64; 3] {
        self.0.map(f64::from_bits)
    }
}

/// The selection and the others selected with Shift or Cmd/Ctrl+click
/// ([`Model::selected_also`]): each highlighted in every view, on every
/// copy drawn.
pub fn all_selected<'a>(
    selection: &'a Selection,
    model: &'a Model,
) -> impl Iterator<Item = &'a Selection> {
    std::iter::once(selection)
        .chain(&model.selected_also)
        .filter(|s| **s != Selection::None)
}

/// Every span of `section`, in order.
pub fn spans_of(section: &ohl_line::Section) -> impl Iterator<Item = Selection> + '_ {
    (0..section.points.len().saturating_sub(1)).map(|span| Selection::Span {
        section: section.id.clone(),
        span,
    })
}

/// The box around `targets` as drawn in weather case `case`: the ends
/// and middles of spans (each section's shape found once), the focus of
/// the others ([`Selection::focus`]); none when none is drawn.
pub fn extent<'a>(
    model: &Model,
    case: usize,
    targets: impl IntoIterator<Item = &'a Selection>,
) -> Option<[[f64; 3]; 2]> {
    let mut shapes: std::collections::HashMap<&str, Option<&ohl_line::solve::SectionShape>> =
        std::collections::HashMap::new();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut add = |p: [f64; 3]| {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    };
    for t in targets {
        if let Selection::Span { section, span } = t {
            let shape = *shapes
                .entry(section.as_str())
                .or_insert_with(|| model.shape(section, case));
            if let Some(s) = shape.and_then(|s| s.spans.get(*span)) {
                s.points
                    .first()
                    .into_iter()
                    .chain(s.points.last())
                    .for_each(|p| add(*p));
                add(s.mid_point);
            } else if let Some(points) = model.not_calculated_span(section, *span, case) {
                // (Not worked on: where it is drawn.)
                points.into_iter().for_each(&mut add);
            }
        } else if let Some(p) = t.focus(model, case) {
            add(p);
        }
    }
    lo[0].is_finite().then_some([lo, hi])
}

/// Whether `x` is selected: the selection or one of the others.
pub fn is_selected(selection: &Selection, model: &Model, x: &Selection) -> bool {
    *x != Selection::None && (selection == x || model.selected_also.contains(x))
}

fn click_id() -> eframe::egui::Id {
    eframe::egui::Id::new("ohl-selection-click")
}

/// A click in a view picked `picked` (`Selection::None`: nothing there):
/// kept for the application, which adds it to the selection or takes it
/// out when Shift or Cmd/Ctrl was held, and else makes it the only one
/// ([`take_click`]).
pub fn clicked(ctx: &eframe::egui::Context, picked: &Selection) {
    ctx.data_mut(|d| d.insert_temp(click_id(), picked.clone()));
}

/// The click of this frame ([`clicked`]), taken.
pub fn take_click(ctx: &eframe::egui::Context) -> Option<Selection> {
    ctx.data_mut(|d| d.remove_temp::<Selection>(click_id()))
}

/// The selection after Shift+click (`toggle` false: added) or
/// Cmd/Ctrl+click (`toggle`: added, or taken out when selected) on
/// `picked`: the one clicked last is the selection (shown in
/// Properties), the one before joins `also`. A click on nothing changes
/// nothing; the selection taken out is followed by the last of `also`.
pub fn multi_click(
    selection: &mut Selection,
    also: &mut Vec<Selection>,
    picked: Selection,
    toggle: bool,
) {
    if picked == Selection::None {
        return;
    }
    if toggle && (*selection == picked || also.contains(&picked)) {
        if *selection == picked {
            *selection = also.pop().unwrap_or_default();
        } else {
            also.retain(|x| *x != picked);
        }
        return;
    }
    if *selection == picked {
        return;
    }
    also.retain(|x| *x != picked);
    let before = std::mem::replace(selection, picked);
    if before != Selection::None {
        also.push(before);
    }
}

/// A click in a view: what is there, and the point on the ground
/// under it (when the view knows one).
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    /// The object clicked (or nothing).
    pub target: Selection,
    /// The ground under the pointer (the crosshair in first person).
    pub at: Option<[f64; 3]>,
    /// On a span: the point of its wire clicked ([`on_span`]).
    pub on: Option<[f64; 3]>,
}

/// The point of span `target` (as drawn in weather case `case`) nearest to
/// `at` on screen: on its wire, between the drawn points.
pub fn on_span(
    model: &Model,
    case: usize,
    target: &Selection,
    at: [f64; 2],
    project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Option<[f64; 3]> {
    let points = match target {
        Selection::Span { section, span } => &model.shape(section, case)?.spans.get(*span)?.points,
        Selection::Jumper(id) => &model.jumper_shape(id, case)?.points,
        // A spread: on the span it lies on (the tools other than Delete
        // act on that span).
        Selection::Spread { section, index } => {
            let span = crate::app::spread_span(&model.line, section, *index)?;
            &model.shape(section, case)?.spans.get(span)?.points
        }
        _ => return None,
    };
    let mut best: Option<(f64, [f64; 3])> = None;
    for w in points.windows(2) {
        let (Some(a), Some(b)) = (project(w[0]), project(w[1])) else {
            continue;
        };
        let (q, u) = ohl_core::geometry::closest_on_segment_2d(at, a, b);
        let e = (q[0] - at[0]).hypot(q[1] - at[1]);
        if best.is_none_or(|b| e < b.0) {
            best = Some((e, [0, 1, 2].map(|k| w[0][k] + u * (w[1][k] - w[0][k]))));
        }
    }
    best.map(|b| b.1)
}

/// What can be clicked (snapped to), switched on and off in the Snap menu (Edit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Snap {
    /// Structures (anywhere along their drawing).
    Structure,
    /// Spans (anywhere along the wire).
    Span,
    /// Jumpers (anywhere along them).
    Jumper,
    /// Attachment points: insulator top and wire clamp.
    Attachment,
    /// Alignment points of the routes.
    AlignmentPoint,
    /// LiDAR points shown.
    LidarPoint,
    /// Points of the ground surface (survey) shown.
    SurveyPoint,
    /// Structure points and wire points, by label (only while a tool
    /// that hangs strings from them is held; not in the Snap menu).
    Point,
    /// The rigid links drawn (their layer shown; not in the Snap menu):
    /// a click on one picks its attachment point.
    RigidLink,
}

impl Snap {
    /// Every kind, in the order of the Snap menu.
    pub const ALL: [Snap; 7] = [
        Snap::Structure,
        Snap::Span,
        Snap::Jumper,
        Snap::Attachment,
        Snap::AlignmentPoint,
        Snap::LidarPoint,
        Snap::SurveyPoint,
    ];

    /// Name in the Snap menu (Edit).
    pub fn name(self) -> &'static str {
        match self {
            Snap::Structure => "Structures",
            Snap::Span => "Spans (wires)",
            Snap::Jumper => "Jumpers",
            Snap::Attachment => "Strings and attachment points",
            Snap::AlignmentPoint => "Alignment points",
            Snap::LidarPoint => "LiDAR points",
            Snap::SurveyPoint => "Survey points (terrain surface)",
            Snap::Point => "Structure and wire points",
            Snap::RigidLink => "Rigid links",
        }
    }

    /// Key for saving.
    pub fn key(self) -> &'static str {
        match self {
            Snap::Structure => "structure",
            Snap::Span => "span",
            Snap::Jumper => "jumper",
            Snap::Attachment => "attachment",
            Snap::AlignmentPoint => "alignment_point",
            Snap::LidarPoint => "lidar_point",
            Snap::SurveyPoint => "survey_point",
            Snap::Point => "point",
            Snap::RigidLink => "rigid_link",
        }
    }

    /// Picked before others at about the same distance (higher first):
    /// points over the lines they sit on, structures over wires.
    fn priority(self) -> f64 {
        match self {
            Snap::Point | Snap::RigidLink => 7.0,
            Snap::Attachment | Snap::AlignmentPoint => 6.0,
            Snap::LidarPoint | Snap::SurveyPoint => 4.0,
            Snap::Structure => 3.0,
            Snap::Jumper => 1.0,
            Snap::Span => 0.0,
        }
    }
}

/// The kinds that can be clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snaps(pub BTreeSet<Snap>);

impl Default for Snaps {
    fn default() -> Self {
        Self(
            [Snap::Structure, Snap::Span, Snap::Jumper]
                .into_iter()
                .collect(),
        )
    }
}

impl Snaps {
    /// Whether `kind` can be clicked.
    pub fn on(&self, kind: Snap) -> bool {
        self.0.contains(&kind)
    }

    /// Saved as a comma-separated list of keys.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let keys: Vec<&str> = self.0.iter().map(|k| k.key()).collect();
        storage.set_string("snaps", keys.join(","));
    }

    /// As saved by [`Snaps::save`], if saved.
    pub fn load(storage: &dyn eframe::Storage) -> Option<Snaps> {
        let text = storage.get_string("snaps")?;
        Some(Snaps(
            Snap::ALL
                .into_iter()
                .filter(|k| text.split(',').any(|x| x == k.key()))
                .collect(),
        ))
    }
}

impl Selection {
    /// The kind of object.
    pub fn kind(&self) -> Option<Snap> {
        Some(match self {
            Selection::None => return None,
            Selection::Structure(_) => Snap::Structure,
            Selection::Jumper(_) => Snap::Jumper,
            Selection::Span { .. } => Snap::Span,
            Selection::Attachment { .. } | Selection::String { .. } => Snap::Attachment,
            Selection::Point { .. } => Snap::Point,
            Selection::SpanPoint { .. } | Selection::Spread { .. } | Selection::Spacer(_) => {
                Snap::Span
            }
            Selection::JumperPoint { .. } => Snap::Jumper,
            Selection::AlignmentPoint { .. } => Snap::AlignmentPoint,
            Selection::LidarPoint(_) => Snap::LidarPoint,
            Selection::SurveyPoint(_) => Snap::SurveyPoint,
        })
    }

    /// Text for the status bar.
    pub fn describe(&self) -> String {
        match self {
            Selection::None => "nothing selected".into(),
            Selection::Structure(id) => format!("structure {id}"),
            Selection::Span { section, span } => format!("{section} span {}", span + 1),
            Selection::Jumper(id) => format!("jumper {id}"),
            Selection::Attachment { structure, set } => format!("{structure} set {set}"),
            Selection::String { structure, label } => format!("{structure} string {label}"),
            Selection::Point { structure, label } => format!("{structure} point {label}"),
            Selection::SpanPoint { section, label } => format!("{section} span point {label}"),
            Selection::Spread { section, index } => format!("{section} spread {}", index + 1),
            Selection::Spacer(id) => format!("spacer {id}"),
            Selection::JumperPoint { jumper, label } => format!("jumper {jumper} point {label}"),
            Selection::AlignmentPoint { id } => {
                format!("alignment point {id}")
            }
            Selection::LidarPoint((_, c)) => format!("LiDAR point (class {c})"),
            Selection::SurveyPoint(_) => "survey point".into(),
        }
    }

    /// A point to look at.
    pub fn focus(&self, model: &Model, case: usize) -> Option<[f64; 3]> {
        match self {
            Selection::None => None,
            Selection::Structure(id) => model.line.structure(id).map(|s| {
                let top = s
                    .wires
                    .iter()
                    .map(|w| w.position[2])
                    .fold(s.position[2], f64::max);
                [s.position[0], s.position[1], 0.5 * (s.position[2] + top)]
            }),
            Selection::Jumper(id) => model
                .cases
                .get(case)?
                .jumpers
                .iter()
                .find(|j| &j.jumper == id)
                .map(|j| j.points[j.points.len() / 2]),
            Selection::JumperPoint { jumper, label } => model
                .jumper_shape(jumper, case)?
                .point_positions
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, p)| *p),
            Selection::Span { section, span } => match model.shape(section, case) {
                Some(s) => s.spans.get(*span).map(|s| s.mid_point),
                // Not worked on: the middle of it as drawn.
                None => model
                    .not_calculated_span(section, *span, case)
                    .map(|p| p[p.len() / 2]),
            },
            Selection::Attachment { structure, set } => model
                .line
                .wire_point(&ohl_line::SectionPoint::new(structure.clone(), *set))
                .map(|w| w.position),
            Selection::String { structure, label } => {
                let (a, b) = string_pieces(model, case)
                    .get(&(structure.clone(), label.clone()))
                    .and_then(|v| v.first().copied())
                    .or_else(|| {
                        let s = model.line.structure(structure)?;
                        let x = s.string(label)?;
                        Some((s.node(&x.top)?.position(), s.wire(&x.wire)?.position))
                    })?;
                Some([0, 1, 2].map(|k| 0.5 * (a[k] + b[k])))
            }
            Selection::Point { structure, label } => model
                .line
                .structure(structure)?
                .node(label)
                .map(|n| n.position()),
            Selection::SpanPoint { section, label } => model
                .shape(section, case)?
                .span_points
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, p)| *p),
            Selection::Spread { section, index } => {
                let stretch = spread_stretch(model, case, section, *index)?;
                Some(stretch[stretch.len() / 2])
            }
            Selection::Spacer(id) => {
                spacer_ends(model, case, id).map(|[a, b]| [0, 1, 2].map(|k| 0.5 * (a[k] + b[k])))
            }
            Selection::AlignmentPoint { id } => alignment_point(model, id),
            Selection::LidarPoint(_) | Selection::SurveyPoint(_) => position(model, self),
        }
    }
}

/// The stretch of wire spread `index` of section `section` lies on, as
/// solved in weather case `case`.
pub fn spread_stretch(
    model: &Model,
    case: usize,
    section: &str,
    index: usize,
) -> Option<Vec<[f64; 3]>> {
    let shape = model.shape(section, case)?;
    let sec = model.line.sections.iter().find(|s| s.id == section)?;
    crate::scene::spreads_drawn(&model.line.section_with_fractions(sec), shape)
        .into_iter()
        .find(|(k, _)| *k == index)
        .map(|(_, s)| s)
}

/// A spacer's ends as solved in weather case `case` (reported by the
/// section at its end `a`).
pub fn spacer_ends(model: &Model, case: usize, id: &str) -> Option<[[f64; 3]; 2]> {
    spacer_state(model, case, id).map(|x| x.ends)
}

/// A spacer as solved in weather case `case`.
pub fn spacer_state<'a>(
    model: &'a Model,
    case: usize,
    id: &str,
) -> Option<&'a ohl_line::solve::SpacerState> {
    let s = model.line.spacers.iter().find(|s| s.id == id)?;
    model
        .shape(&s.a.section, case)?
        .spacers
        .iter()
        .find(|x| x.id == id)
}

/// The exact coordinates of a LiDAR or survey point.
pub fn position(model: &Model, s: &Selection) -> Option<[f64; 3]> {
    match s {
        Selection::LidarPoint((q, _)) => Some(lidar_xyz(model, q)),
        Selection::SurveyPoint(p) => Some(p.at()),
        _ => None,
    }
}

/// An alignment point's position as drawn (on the ground).
pub fn alignment_point(model: &Model, id: &str) -> Option<[f64; 3]> {
    model
        .line
        .alignment_point(id)
        .map(|p| draped(model, p.position))
}

/// An alignment point as drawn: on the ground where there is ground.
///
/// Draped on the ground drawn ([`Model::ground_drawn`]): of a ground made
/// in pieces those there, so that nothing drawn or clicked makes a piece
/// (before: every piece under the network's alignments was made on the
/// first frame that drew them, minutes for a country with LiDAR,
/// 2026-12-18).
pub fn draped(model: &Model, p: [f64; 3]) -> [f64; 3] {
    draped_on(model.ground_drawn().as_deref(), p)
}

/// [`draped`] on the ground `g` (from [`Model::ground_drawn`]).
pub fn draped_on(g: Option<&ohl_terrain::Terrain>, p: [f64; 3]) -> [f64; 3] {
    let z = g.and_then(|g| g.height(p[0], p[1])).unwrap_or(p[2]);
    [p[0], p[1], z + 0.3]
}

/// A LiDAR point's project coordinates.
pub fn lidar_xyz(model: &Model, q: &[i32; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| model.origin[k] + f64::from(q[k]) / 1000.0)
}

/// A piece that selects something when clicked: a segment (`a` = `b` for
/// a point).
pub type Candidate = (Selection, [f64; 3], [f64; 3]);

/// Strings as drawn: (top, bottom) pieces by (structure, label).
pub type StringPieces = std::collections::HashMap<(String, String), Vec<([f64; 3], [f64; 3])>>;

/// A segment: its two ends.
type Seg = ([f64; 3], [f64; 3]);

/// Where each string is drawn in weather case `case` (as it is given:
/// the case shown): (top, bottom) by (structure, label) — a
/// section's strings as solved, a jumper's helping strings to their
/// clamps. Made once per line version and solution of the case and
/// shared ([`KeptPieces`]; decided 2026-11-10: the labels, the picking and
/// the selection's highlight made the whole line's map again on every
/// frame, some of them for every selected object).
pub fn string_pieces(model: &Model, case: usize) -> std::sync::Arc<StringPieces> {
    let key = (model.line_version, model.drawn_serials(case));
    model
        .kept
        .string_pieces
        .get(case, key, || string_pieces_made(model, case))
}

/// [`string_pieces`], worked out.
fn string_pieces_made(model: &Model, case: usize) -> StringPieces {
    #[cfg(test)]
    PIECES_MADE.with(|n| n.set(n.get() + 1));
    // (The sections by id, found once: the first of an id, as a search
    // from the front finds it.)
    let mut sections = std::collections::HashMap::new();
    for s in &model.line.sections {
        sections.entry(s.id.as_str()).or_insert(s);
    }
    let mut out = StringPieces::new();
    for solved in model.cases.get(case).into_iter() {
        for shape in &solved.shapes {
            let Some(sec) = sections.get(shape.section.as_str()) else {
                continue;
            };
            for (p, strings) in sec.points.iter().zip(&shape.strings) {
                for x in strings {
                    out.entry((p.structure.clone(), x.label.clone()))
                        .or_default()
                        .push((x.top, x.bottom));
                }
            }
        }
        for j in &solved.jumpers {
            for s in &j.supports {
                for x in &s.strings {
                    out.entry((s.structure.clone(), x.label.clone()))
                        .or_default()
                        .push((x.top, s.clamp));
                }
            }
        }
    }
    out
}

#[cfg(test)]
thread_local! {
    /// How often this thread worked out a case's string pieces.
    pub(crate) static PIECES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What a case's string pieces are made from: the line's version and the
/// serial of the case's solution ([`Model::drawn_serials`]).
type PiecesKey = (u64, u64);

/// The string pieces of the weather cases asked for, each with what it
/// was made from ([`string_pieces`]); those of another version of the
/// line are dropped when one is made.
#[derive(Debug, Default)]
pub struct KeptPieces(
    std::sync::Mutex<std::collections::HashMap<usize, (PiecesKey, std::sync::Arc<StringPieces>)>>,
);

impl KeptPieces {
    /// The pieces of `case` for `key`: those kept, or made now.
    fn get(
        &self,
        case: usize,
        key: PiecesKey,
        make: impl FnOnce() -> StringPieces,
    ) -> std::sync::Arc<StringPieces> {
        let lock = || {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some((k, p)) = lock().get(&case)
            && *k == key
        {
            return p.clone();
        }
        let p = std::sync::Arc::new(make());
        let mut kept = lock();
        kept.retain(|_, (k, _)| k.0 == key.0);
        kept.insert(case, (key, p.clone()));
        p
    }
}

/// The wire points where the strings hold them in `pieces` (as given
/// when not drawn): as attachments (with `tops`, the tops of the strings
/// holding a set) and as labelled points, of the kinds switched on.
fn wire_point_candidates(
    model: &Model,
    pieces: &StringPieces,
    snaps: &Snaps,
    tops: bool,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    for s in &model.line.structures {
        if snaps.on(Snap::Attachment) {
            // Every wire point and string top, for the set(s) it holds
            // (the first one of a TAK's); a clamp where it is drawn.
            for w in &s.wires {
                let c = s.component(&w.label);
                let Some(set) = w
                    .set
                    .or_else(|| c.wires.iter().find_map(|&i| s.wires[i].set))
                else {
                    continue;
                };
                let sel = Selection::Attachment {
                    structure: s.id.clone(),
                    set,
                };
                let mut drawn = false;
                for x in s.strings_to(&w.label) {
                    for (_, bottom) in pieces
                        .get(&(s.id.clone(), x.label.clone()))
                        .into_iter()
                        .flatten()
                    {
                        out.push((sel.clone(), *bottom, *bottom));
                        drawn = true;
                    }
                }
                if !drawn && tops {
                    out.push((sel.clone(), w.position, w.position));
                }
                if tops && w.set.is_some() {
                    for x in s.strings_to(&w.label) {
                        if let Some(top) = s.node(&x.top) {
                            out.push((sel.clone(), top.position(), top.position()));
                        }
                    }
                }
            }
        }
        if snaps.on(Snap::Point) {
            // Every structure point, and every wire point where it is
            // drawn.
            let sel = |label: &str| Selection::Point {
                structure: s.id.clone(),
                label: label.to_owned(),
            };
            if tops {
                for p in &s.points {
                    out.push((sel(&p.label), p.position, p.position));
                }
            }
            for w in &s.wires {
                let at = s.strings_to(&w.label).find_map(|x| {
                    pieces
                        .get(&(s.id.clone(), x.label.clone()))
                        .and_then(|v| v.last().map(|(_, b)| *b))
                });
                match at {
                    Some(at) => out.push((sel(&w.label), at, at)),
                    None if tops => out.push((sel(&w.label), w.position, w.position)),
                    None => {}
                }
            }
        }
    }
    out
}

/// A solved jumper (its pieces) and its points.
fn jumper_candidates(j: &ohl_line::jumper::JumperShape) -> Vec<Candidate> {
    let sel = Selection::Jumper(j.jumper.clone());
    let mut out: Vec<Candidate> = j
        .points
        .windows(2)
        .map(|w| (sel.clone(), w[0], w[1]))
        .collect();
    for (label, p) in &j.point_positions {
        out.push((
            Selection::JumperPoint {
                jumper: j.jumper.clone(),
                label: label.clone(),
            },
            *p,
            *p,
        ));
    }
    out
}

/// The line's sections by their ids (the first of an id, as a search from
/// the front finds it).
type SectionsById<'a> = std::collections::HashMap<&'a str, &'a ohl_line::Section>;

fn sections_by_id(model: &Model) -> SectionsById<'_> {
    let mut out = SectionsById::new();
    for s in &model.line.sections {
        out.entry(s.id.as_str()).or_insert(s);
    }
    out
}

/// The places of solved sections by their ids (the first of an id).
fn shape_places(
    shapes: &[ohl_line::solve::SectionShape],
) -> std::collections::HashMap<&str, usize> {
    let mut out = std::collections::HashMap::new();
    for (n, s) in shapes.iter().enumerate() {
        out.entry(s.section.as_str()).or_insert(n);
    }
    out
}

/// The span points, spread objects (all along their stretch) and spacers
/// of `shape` (as solved in one case).
fn span_object_candidates(
    model: &Model,
    sections: &SectionsById<'_>,
    shape: &ohl_line::solve::SectionShape,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    if let Some(&sec) = sections.get(shape.section.as_str()) {
        let sec = model.line.section_with_fractions(sec);
        for (index, stretch) in crate::scene::spreads_drawn(&sec, shape) {
            let sel = Selection::Spread {
                section: shape.section.clone(),
                index,
            };
            for w in stretch.windows(2) {
                out.push((sel.clone(), w[0], w[1]));
            }
        }
    }
    for (label, p) in &shape.span_points {
        out.push((
            Selection::SpanPoint {
                section: shape.section.clone(),
                label: label.clone(),
            },
            *p,
            *p,
        ));
    }
    for s in &shape.spacers {
        out.push((Selection::Spacer(s.id.clone()), s.ends[0], s.ends[1]));
    }
    out
}

/// What can be clicked, of the kinds switched on: structures (every line
/// they are drawn with but their strings), spans and jumpers (every
/// piece), strings (all along them, where they are drawn: as solved in
/// the case shown) and attachment points (string tops and
/// clamps, where drawn), alignment points. LiDAR points are picked
/// separately ([`pick_shown_at`]). (What [`pick_set`] holds, with the
/// segments of structures and spans made only where looked at.)
#[cfg(test)]
pub fn candidates(model: &Model, case: usize, snaps: &Snaps) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut segs = Vec::new();
    for p in pieces(model, case, snaps) {
        match p {
            Piece::Seg(c) => out.push(c),
            Piece::Structure(n) => {
                let s = &model.line.structures[n];
                let sel = Selection::Structure(s.id.clone());
                segs.clear();
                structure_segments(model, s, &mut segs);
                out.extend(segs.iter().map(|&(a, b)| (sel.clone(), a, b)));
            }
            Piece::Span(at) => {
                let (shape, points) = span_of(model, at);
                let sel = Selection::Span {
                    section: shape.section.clone(),
                    span: at.span as usize,
                };
                for w in points.windows(2) {
                    out.push((sel.clone(), w[0], w[1]));
                }
            }
            Piece::Faded(n, span) => {
                let faded = model.not_calculated_shown(case);
                let (section, points) = faded_of(&faded, n, span);
                let sel = Selection::Span {
                    section: section.to_owned(),
                    span: span as usize,
                };
                for w in points.windows(2) {
                    out.push((sel.clone(), w[0], w[1]));
                }
            }
        }
    }
    out
}

/// One thing that can be clicked ([`pieces`]): a segment, or every segment of a structure
/// (the `n`-th of the line: [`structure_segments`]), made when the
/// pointer comes near it ([`PickSet`]).
enum Piece {
    Seg(Candidate),
    Structure(usize),
    /// A span's pieces ([`span_of`]).
    Span(SpanAt),
    /// Span `span` of the `n`-th section drawn as not calculated
    /// ([`Model::not_calculated_shown`]).
    Faded(u32, u32),
}

/// The sections drawn as not calculated, as a [`PickSet`] was made with.
type FadedDrawn = std::sync::Arc<Vec<std::sync::Arc<crate::worked_part::NotCalculated>>>;

/// The points of span `span` of the `n`-th of `faded`.
fn faded_of(faded: &FadedDrawn, n: u32, span: u32) -> (&str, &[[f64; 3]]) {
    let d = &faded[n as usize];
    (d.section.as_str(), &d.spans[span as usize])
}

/// A span as solved: the case it is drawn in, its section's place among
/// that case's shapes, its number.
#[derive(Debug, Clone, Copy)]
pub struct SpanAt {
    case: usize,
    shape: u32,
    span: u32,
}

/// The shape and the points of span `at`.
fn span_of(model: &Model, at: SpanAt) -> (&ohl_line::solve::SectionShape, &[[f64; 3]]) {
    let shape = &model
        .solved(at.case)
        .expect("a case kept with what can be clicked")
        .shapes[at.shape as usize];
    (shape, &shape.spans[at.span as usize].points)
}

/// What a [`PickRun`] makes when looked at, with no segments (nor
/// selection) of its own.
#[derive(Debug, Clone, Copy)]
enum Lazy {
    /// The line's `n`-th structure ([`structure_segments`]).
    Structure(u32),
    /// A span ([`span_of`]).
    Span(SpanAt),
    /// A span not calculated ([`faded_of`]; 2026-12-18: each of its
    /// segments listed apart, 0.3 s on a country network the first time
    /// the pointer came over the 3D view).
    Faded(u32, u32),
}

impl Lazy {
    /// What its segments select (`faded`: the set's sections not
    /// calculated).
    fn selection(self, model: &Model, faded: &FadedDrawn) -> Selection {
        match self {
            Self::Faded(n, span) => Selection::Span {
                section: faded_of(faded, n, span).0.to_owned(),
                span: span as usize,
            },
            Self::Structure(n) => {
                Selection::Structure(model.line.structures[n as usize].id.clone())
            }
            Self::Span(at) => Selection::Span {
                section: span_of(model, at).0.section.clone(),
                span: at.span as usize,
            },
        }
    }

    /// Its kind's [`bonus`].
    fn bonus(self) -> f64 {
        bonus(&match self {
            Self::Structure(_) => Selection::Structure(String::new()),
            Self::Span(_) | Self::Faded(..) => Selection::Span {
                section: String::new(),
                span: 0,
            },
        })
    }
}

impl PickRun {
    /// What its segments select.
    fn selection(&self, model: &Model, faded: &FadedDrawn) -> Selection {
        self.lazy
            .map_or_else(|| self.sel.clone(), |l| l.selection(model, faded))
    }
}

/// The segments structure `s` is clicked by, in [`pieces`]' order:
/// its place, its equipment, then every line it is drawn with but its strings
/// ([`crate::scene::structure_lines`], the same points).
fn structure_segments(model: &Model, s: &ohl_line::Structure, out: &mut Vec<Seg>) {
    out.push((s.position, s.position));
    if let Some(e) = model.type_index.placed(&model.type_versions(), s) {
        // (The middle of a box too: a click on a wide face.)
        out.extend(e.pieces().map(|p| (p.at, p.at)));
        for l in e.lines() {
            out.extend(l.windows(2).map(|w| (w[0], w[1])));
        }
    }
    // (As `structure_lines` places them, without a list per member.)
    if let Some(b) = crate::scene::drawn_body(&model.bodies, &model.type_versions(), s)
        .filter(|b| b.members() > 0)
        .map(|b| b.made())
    {
        let at = crate::scene::type_origin(s);
        let place = |p: [f64; 3]| ohl_structures::structures::to_global(at, s.orientation_deg, p);
        for m in &b.members {
            for w in m.points.windows(2) {
                out.push((place(w[0]), place(w[1])));
            }
        }
        return;
    }
    use crate::scene::Part;
    for (part, pts) in crate::scene::structure_lines(&model.bodies, &model.type_versions(), s) {
        if part == Part::Insulator {
            continue;
        }
        for w in pts.windows(2) {
            out.push((w[0], w[1]));
        }
    }
}

/// The members' box of each body of the model's bodies in its structure's
/// axes, by its place in them ([`structure_box`]).
pub type BodyBoxes = std::collections::HashMap<usize, Option<([f64; 3], [f64; 3])>>;

/// A box holding every segment of [`structure_segments`] of `s`, without
/// making them: the members' box in the structure's axes (kept by body in
/// `bodies`) turned and moved as they are, a millimetre wider (rounding).
fn structure_box(
    model: &Model,
    versions: &ohl_loads::route_types::TypeVersions,
    s: &ohl_line::Structure,
    bodies: &mut BodyBoxes,
) -> Seg {
    let (mut lo, mut hi) = (s.position, s.position);
    let mut add = |p: [f64; 3]| widen(&mut lo, &mut hi, p, p);
    if let Some(e) = model.type_index.placed(versions, s) {
        e.lines().flatten().for_each(&mut add);
    }
    match crate::scene::drawn_body(&model.bodies, versions, s).filter(|b| b.members() > 0) {
        Some(b) => {
            // (Known without the body: a lean body is not made for it.)
            let local = *bodies.entry(b.id()).or_insert_with(|| b.members_box());
            if let Some((l, h)) = local {
                let at = crate::scene::type_origin(s);
                for k in 0..8 {
                    let c = [
                        if k & 1 == 0 { l[0] } else { h[0] },
                        if k & 2 == 0 { l[1] } else { h[1] },
                        if k & 4 == 0 { l[2] } else { h[2] },
                    ];
                    add(ohl_structures::structures::to_global(
                        at,
                        s.orientation_deg,
                        c,
                    ));
                }
            }
        }
        None if s.members.is_empty() => {
            // The stick drawing: a mast up to the highest point, arms out
            // to the points.
            let top = s
                .points
                .iter()
                .map(|p| p.position[2])
                .fold(s.position[2], f64::max);
            add([s.position[0], s.position[1], top]);
            for p in &s.points {
                add(p.position);
            }
        }
        None => {
            for p in s.members.iter().flatten() {
                add(*p);
            }
        }
    }
    let m = 1e-3;
    (lo.map(|v| v - m), hi.map(|v| v + m))
}

/// What can be clicked (the segments the tests' `candidates` lists), a
/// structure's segments and a span's as one [`Piece`].
fn pieces(model: &Model, case: usize, snaps: &Snaps) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    // Strings are clicked with the structures or the attachment points.
    let strings = snaps.on(Snap::Attachment) || snaps.on(Snap::Structure) || snaps.on(Snap::Point);
    let t = crate::perf::span("candidates: strings drawn");
    let pieces = if strings {
        string_pieces(model, case)
    } else {
        Default::default()
    };
    drop(t);
    let t = crate::perf::span("candidates: structures and strings");
    for (n, s) in model.line.structures.iter().enumerate() {
        if snaps.on(Snap::Structure) {
            out.push(Piece::Structure(n));
        }
        if strings {
            // Every string all along it, where drawn (as given when not
            // solved).
            for x in &s.strings {
                let sel = Selection::String {
                    structure: s.id.clone(),
                    label: x.label.clone(),
                };
                match pieces.get(&(s.id.clone(), x.label.clone())) {
                    Some(drawn) => {
                        for (a, b) in drawn {
                            out.push(Piece::Seg((sel.clone(), *a, *b)));
                        }
                    }
                    None => {
                        if let (Some(top), Some(w)) = (s.node(&x.top), s.wire(&x.wire)) {
                            out.push(Piece::Seg((sel.clone(), top.position(), w.position)));
                        }
                    }
                }
            }
        }
    }
    drop(t);
    let t = crate::perf::span("candidates: wire points");
    out.extend(
        wire_point_candidates(model, &pieces, snaps, true)
            .into_iter()
            .map(Piece::Seg),
    );
    // A rigid link: its attachment point (drawn once per structure, not
    // per weather case).
    if snaps.on(Snap::RigidLink) {
        for (structure, label, a, b) in crate::link_tool::drawn_links(model).iter() {
            out.push(Piece::Seg((
                Selection::Point {
                    structure: structure.clone(),
                    label: label.clone(),
                },
                *a,
                *b,
            )));
        }
    }
    drop(t);
    let t = crate::perf::span("candidates: spans");
    if let Some(c) = model.cases.get(case) {
        if snaps.on(Snap::Span) {
            // (Each section's shape found by its id, once for all of them:
            // [`Model::shape`] of each is a search through every shape,
            // seconds on a country network.)
            let sections = sections_by_id(model);
            let drawn = model.sections_drawn(case);
            let shapes: std::collections::BTreeMap<usize, _> = drawn
                .first
                .iter()
                .copied()
                .collect::<BTreeSet<usize>>()
                .into_iter()
                .filter_map(|k| Some((k, shape_places(&model.solved(k)?.shapes))))
                .collect();
            for (k, n) in model
                .line
                .sections
                .iter()
                .zip(&drawn.first)
                .filter_map(|(s, k)| Some((*k, *shapes.get(k)?.get(s.id.as_str())?)))
            {
                let shape = &model.solved(k).expect("listed above").shapes[n];
                for span in 0..shape.spans.len() {
                    out.push(Piece::Span(SpanAt {
                        case: k,
                        shape: n as u32,
                        span: span as u32,
                    }));
                }
                // Its span points and the spacers it holds.
                out.extend(
                    span_object_candidates(model, &sections, shape)
                        .into_iter()
                        .map(Piece::Seg),
                );
            }
            // Those not calculated (not worked on), where they are drawn:
            // their properties say so.
            for (n, drawn) in model.not_calculated_shown(case).iter().enumerate() {
                for (k, points) in drawn.spans.iter().enumerate() {
                    if points.len() > 1 {
                        out.push(Piece::Faded(n as u32, k as u32));
                    }
                }
            }
        }
        let _j = crate::perf::span("candidates: jumpers");
        if snaps.on(Snap::Jumper) {
            for j in &c.jumpers {
                out.extend(jumper_candidates(j).into_iter().map(Piece::Seg));
            }
        }
    }
    drop(t);
    if snaps.on(Snap::AlignmentPoint) {
        let g = model.ground_drawn();
        for a in &model.line.alignment_points {
            let p = draped_on(g.as_deref(), a.position);
            out.push(Piece::Seg((
                Selection::AlignmentPoint { id: a.id.clone() },
                p,
                p,
            )));
        }
    }
    out
}

/// The member of structure `id` (levels 2 and 3) nearest to `at` on the
/// screen within `radius` pixels: its id (none: no member there, or a
/// structure at level 1). Structures are drawn once, not per weather case:
/// every member drawn is this one.
pub fn picked_member(
    model: &Model,
    id: &str,
    at: [f64; 2],
    radius: f64,
    project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Option<String> {
    let st = model.line.structure(id)?;
    crate::scene::placed_members(&model.bodies, &model.type_versions(), st)
        .into_iter()
        .filter_map(|(m, pts)| {
            let m = m?;
            let d = pts
                .windows(2)
                .filter_map(|w| {
                    let (a, b) = (project(w[0])?, project(w[1])?);
                    Some(ohl_core::geometry::distance_to_segment(at, a, b))
                })
                .fold(f64::INFINITY, f64::min);
            (d <= radius).then_some((d, m))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, m)| m)
}

/// The weather cases drawn: those shown for the line, and every
/// section's display cases.
pub fn drawn_cases(model: &Model, case: usize) -> std::collections::BTreeSet<usize> {
    let mut out: std::collections::BTreeSet<usize> = model.shown(case).into_iter().collect();
    for s in &model.line.sections {
        out.extend(model.section_cases(&s.id, case));
    }
    out.retain(|k| *k < model.cases.len() || *k == crate::own_case::OWN_CASE);
    out
}

/// The copies of spans, jumpers and strings drawn in the other weather
/// cases (and their wind's other side) than [`pieces`] has, each with
/// its case: a click on any of them picks the object.
fn other_case_candidates(model: &Model, case: usize, snaps: &Snaps) -> Vec<(Candidate, usize)> {
    let mut out = Vec::new();
    let strings = snaps.on(Snap::Attachment) || snaps.on(Snap::Structure) || snaps.on(Snap::Point);
    let sections = sections_by_id(model);
    for k in drawn_cases(model, case) {
        let Some(solved) = model.solved(k) else {
            continue;
        };
        if snaps.on(Snap::Span) {
            for shape in &solved.shapes {
                let cases = model.section_cases(&shape.section, case);
                // Drawn in this case; the first case's is among the
                // candidates already.
                if !cases.contains(&k) || k == cases[0] {
                    continue;
                }
                for (n, span) in shape.spans.iter().enumerate() {
                    let sel = Selection::Span {
                        section: shape.section.clone(),
                        span: n,
                    };
                    for w in span.points.windows(2) {
                        out.push(((sel.clone(), w[0], w[1]), k));
                    }
                }
                out.extend(
                    span_object_candidates(model, &sections, shape)
                        .into_iter()
                        .map(|c| (c, k)),
                );
            }
            // Sections not solved in this case, drawn dashed in their
            // place: every copy picks the span (its properties say why).
            for (id, _) in &solved.unsolved {
                if !model.section_cases(id, case).contains(&k) {
                    continue;
                }
                let Some(drawn) = model.unsolved_drawn(id, k) else {
                    continue;
                };
                for (n, points) in drawn.spans.iter().enumerate() {
                    let sel = Selection::Span {
                        section: id.clone(),
                        span: n,
                    };
                    for w in points.windows(2) {
                        out.push(((sel.clone(), w[0], w[1]), k));
                    }
                }
            }
        }
        if snaps.on(Snap::Jumper) && k != case && model.shown(case).contains(&k) {
            for j in &solved.jumpers {
                out.extend(jumper_candidates(j).into_iter().map(|c| (c, k)));
            }
        }
        if k != case && (strings || snaps.on(Snap::Attachment)) {
            let pieces = string_pieces(model, k);
            // The wire points where they hang in this case.
            out.extend(
                wire_point_candidates(model, &pieces, snaps, false)
                    .into_iter()
                    .map(|c| (c, k)),
            );
            if strings {
                for ((structure, label), pieces) in pieces.iter() {
                    let sel = Selection::String {
                        structure: structure.clone(),
                        label: label.clone(),
                    };
                    for &(a, b) in pieces {
                        out.push(((sel.clone(), a, b), k));
                    }
                }
            }
        }
    }
    out
}

/// The LiDAR points a view draws, for picking: every point drawn can be
/// clicked, no other (not those a level of detail thins out, beyond the
/// render distance, of hidden classes or without a colour).
#[derive(Debug)]
pub enum LidarShown<'a> {
    /// None (a view without LiDAR points, or their layer hidden).
    Nothing,
    /// The model's points loaded (classes hidden and those without a
    /// colour left out): a view drawing all of them (tests).
    #[cfg(test)]
    Loaded,
    /// Groups of points drawn, each with its bounds (groups whose bounds
    /// lie away from the click on the screen are skipped).
    Groups(Vec<LidarGroup<'a>>),
}

/// Points drawn together (a node of a streamed cloud, a chunk).
#[derive(Debug)]
pub struct LidarGroup<'a> {
    /// Lowest and highest corner of its points, project coordinates.
    pub bounds: Option<[[f64; 3]; 2]>,
    /// Its points.
    pub points: LidarPoints<'a>,
    /// The same of each run of [`LIDAR_CELL`] of its points in their
    /// order (columns only; empty: not known).
    pub cells: &'a [[[f64; 3]; 2]],
}

/// Points per run whose bounds a click looks at before its points
/// ([`LidarGroup::cells`]).
pub const LIDAR_CELL: usize = 4096;

/// The points of a [`LidarGroup`].
#[derive(Debug)]
pub enum LidarPoints<'a> {
    /// Coordinates (mm from the model's origin) and classes.
    Columns(&'a [[i32; 3]], &'a [u8]),
    /// The model's points of these indices, those divisible by the step.
    Indices(&'a [u32], usize),
}

/// The LiDAR point drawn nearest to `at` on the screen within `radius`
/// pixels: its distance there, px, and the point. Of points within a
/// pixel of each other, the one nearest the eye (`project` gives the
/// screen position and the depth). Groups whose bounds project away from
/// `at` are skipped (their eight corners all in front of the eye: the
/// rectangle around them on the screen).
///
/// Cost: projecting the points of the groups near the click (a few
/// nodes of 10⁵ points: a few ms; the loaded points of the tests: every
/// loaded point, ~10 ns each).
pub fn pick_lidar(
    model: &Model,
    shown: &LidarShown<'_>,
    at: [f64; 2],
    radius: f64,
    project: &dyn Fn([f64; 3]) -> Option<([f64; 2], f64)>,
) -> Option<(f64, crate::model::LidarPoint)> {
    // (distance px, depth, point)
    let mut best: Option<(f64, f64, crate::model::LidarPoint)> = None;
    let mut consider = |q: &[i32; 3], c: u8| {
        let Some((s, depth)) = project(lidar_xyz(model, q)) else {
            return;
        };
        let d = (s[0] - at[0]).hypot(s[1] - at[1]);
        if d > radius {
            return;
        }
        let better = match &best {
            None => true,
            // A pixel apart or less: the one nearer the eye.
            Some((bd, bz, _)) if (d - bd).abs() <= 1.0 => depth < *bz,
            Some((bd, _, _)) => d < *bd,
        };
        if better {
            best = Some((d, depth, (*q, c)));
        }
    };
    let near = |b: &[[f64; 3]; 2]| {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for k in 0..8 {
            let p = [0, 1, 2].map(|i| b[(k >> i) & 1][i]);
            // A corner behind the eye: the rectangle is not known.
            let Some((s, _)) = project(p) else {
                return true;
            };
            for i in 0..2 {
                lo[i] = lo[i].min(s[i]);
                hi[i] = hi[i].max(s[i]);
            }
        }
        (0..2).all(|i| at[i] >= lo[i] - radius && at[i] <= hi[i] + radius)
    };
    match shown {
        LidarShown::Nothing => {}
        #[cfg(test)]
        LidarShown::Loaded => {
            let drawn = |c: u8| {
                !model.hidden_classes.contains(&c)
                    && crate::scene::class_color(&model.scheme, c).is_some()
            };
            for (q, c) in &model.points {
                if drawn(*c) {
                    consider(q, *c);
                }
            }
        }
        LidarShown::Groups(groups) => {
            for g in groups {
                if g.bounds.as_ref().is_some_and(|b| !near(b)) {
                    continue;
                }
                match &g.points {
                    LidarPoints::Columns(xyz, class) => {
                        let runs = if g.cells.len() == xyz.len().div_ceil(LIDAR_CELL) {
                            g.cells.len()
                        } else {
                            1
                        };
                        for k in 0..runs {
                            if runs > 1 && !near(&g.cells[k]) {
                                continue;
                            }
                            let (a, b) = if runs > 1 {
                                (k * LIDAR_CELL, ((k + 1) * LIDAR_CELL).min(xyz.len()))
                            } else {
                                (0, xyz.len())
                            };
                            for (q, c) in xyz[a..b].iter().zip(&class[a..b]) {
                                consider(q, *c);
                            }
                        }
                    }
                    LidarPoints::Indices(indices, step) => {
                        for &k in indices.iter() {
                            if (k as usize).is_multiple_of(*step)
                                && let Some((q, c)) = model.points.get(k as usize)
                            {
                                consider(q, *c);
                            }
                        }
                    }
                }
            }
        }
    }
    best.map(|(d, _, p)| (d, p))
}

/// The LiDAR points drawn inside `area` on the screen (`project` gives
/// the screen position and depth; points behind the eye are left out):
/// the rule of a click — those drawn, no other ([`pick_lidar`]) —, of the
/// classes `only` when given. At most `limit` are kept; the second value
/// counts them all.
///
/// Cost: projecting the points of the groups whose bounds meet the area
/// (~10 ns a point; a lasso tests each point inside its bounds against
/// its edges).
pub fn lidar_in_area(
    model: &Model,
    shown: &LidarShown<'_>,
    area: &crate::area::Area,
    project: &dyn Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    only: Option<&std::collections::BTreeSet<u8>>,
    limit: usize,
) -> (Vec<crate::model::LidarPoint>, usize) {
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut consider = |q: &[i32; 3], c: u8| {
        if only.is_some_and(|o| !o.contains(&c)) {
            return;
        }
        let Some((s, _)) = project(lidar_xyz(model, q)) else {
            return;
        };
        if area.contains(s) {
            total += 1;
            if out.len() < limit {
                out.push((*q, c));
            }
        }
    };
    // Whether a group's bounds may hold points inside (a corner behind
    // the eye: not known, looked at).
    let meets = |b: &[[f64; 3]; 2]| {
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for k in 0..8 {
            let p = [0, 1, 2].map(|i| b[(k >> i) & 1][i]);
            let Some((s, _)) = project(p) else {
                return true;
            };
            for i in 0..2 {
                lo[i] = lo[i].min(s[i]);
                hi[i] = hi[i].max(s[i]);
            }
        }
        area.meets(lo, hi)
    };
    match shown {
        LidarShown::Nothing => {}
        #[cfg(test)]
        LidarShown::Loaded => {
            for (q, c) in &model.points {
                if !model.hidden_classes.contains(c)
                    && crate::scene::class_color(&model.scheme, *c).is_some()
                {
                    consider(q, *c);
                }
            }
        }
        LidarShown::Groups(groups) => {
            for g in groups {
                if g.bounds.as_ref().is_some_and(|b| !meets(b)) {
                    continue;
                }
                match &g.points {
                    LidarPoints::Columns(xyz, class) => {
                        let runs = if g.cells.len() == xyz.len().div_ceil(LIDAR_CELL) {
                            g.cells.len()
                        } else {
                            1
                        };
                        for k in 0..runs {
                            if runs > 1 && !meets(&g.cells[k]) {
                                continue;
                            }
                            let (a, b) = if runs > 1 {
                                (k * LIDAR_CELL, ((k + 1) * LIDAR_CELL).min(xyz.len()))
                            } else {
                                (0, xyz.len())
                            };
                            for (q, c) in xyz[a..b].iter().zip(&class[a..b]) {
                                consider(q, *c);
                            }
                        }
                    }
                    LidarPoints::Indices(indices, step) => {
                        for &k in indices.iter() {
                            if (k as usize).is_multiple_of(*step)
                                && let Some((q, c)) = model.points.get(k as usize)
                            {
                                consider(q, *c);
                            }
                        }
                    }
                }
            }
        }
    }
    (out, total)
}

/// Picks among everything switched on in `snaps`: the [`pieces`], and
/// the LiDAR points straight from the model (millions of them: not made
/// into candidates), all loaded (tests; the views pick what they draw:
/// [`pick_shown`]).
#[cfg(test)]
pub fn pick_in_model(
    model: &Model,
    case: usize,
    snaps: &Snaps,
    at: [f64; 2],
    radius: f64,
    project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Selection {
    pick_in_model_case(model, case, snaps, at, radius, project).0
}

/// The structure whose pole (levels 2 and 3) covers `at` on the screen:
/// between two of its outline's heights, inside the convex hull of both
/// outlines as projected.
fn pole_among(
    model: &Model,
    poles: &[(usize, [f64; 3], [f64; 3])],
    at: [f64; 2],
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Option<String> {
    poles.iter().find_map(|(n, lo, hi)| {
        if box_far(*lo, *hi, at, 1e-3, project) {
            return None;
        }
        let s = &model.line.structures[*n];
        let rings = crate::scene::placed_pole(&model.bodies, &model.type_versions(), s);
        rings
            .windows(2)
            .any(|w| {
                let pts: Option<Vec<[f64; 2]>> = w.iter().flatten().map(|p| project(*p)).collect();
                pts.is_some_and(|p| inside_hull(at, &p))
            })
            .then(|| s.id.clone())
    })
}

/// [`pole_among`] every pole of the line (tests).
#[cfg(test)]
pub fn pole_at(
    model: &Model,
    at: [f64; 2],
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Option<String> {
    pole_among(model, &poles(model), at, project)
}

/// Whether `at` lies inside the convex hull of `points` (monotone chain).
fn inside_hull(at: [f64; 2], points: &[[f64; 2]]) -> bool {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup();
    if p.len() < 3 {
        return false;
    }
    let turn = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut hull: Vec<[f64; 2]> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 {
            Box::new(p.iter())
        } else {
            Box::new(p.iter().rev())
        };
        for q in iter {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], *q) <= 0.0
            {
                hull.pop();
            }
            hull.push(*q);
        }
        hull.pop();
    }
    hull.len() >= 3 && (0..hull.len()).all(|k| turn(hull[k], hull[(k + 1) % hull.len()], at) >= 0.0)
}

/// [`pick_in_model`], also in every other weather case drawn: what was
/// picked, and the case of the copy clicked where it is not the one shown
/// (`None`: the case shown, or nothing case-bound).
#[cfg(test)]
pub fn pick_in_model_case(
    model: &Model,
    case: usize,
    snaps: &Snaps,
    at: [f64; 2],
    radius: f64,
    project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> (Selection, Option<usize>) {
    pick_shown(
        model,
        case,
        snaps,
        at,
        radius,
        &|p| project(p).map(|q| (q, 0.0)),
        &LidarShown::Loaded,
    )
}

/// What a click at `at` picks among everything switched on in `snaps`:
/// the [`pieces`] (in the case shown), the copies in every other
/// weather case drawn ([`other_case_candidates`]; the case of the copy
/// clicked where it is not the one shown, else `None`), poles by their
/// outline, and the LiDAR points the view draws, `lidar`: those and no
/// other ([`pick_lidar`]). `project3` gives the screen
/// position and the depth (0 in plan and profile).
#[cfg(test)]
pub fn pick_shown(
    model: &Model,
    case: usize,
    snaps: &Snaps,
    at: [f64; 2],
    radius: f64,
    project3: &dyn Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    lidar: &LidarShown<'_>,
) -> (Selection, Option<usize>) {
    let (s, c, _) = pick_shown_at(model, case, snaps, at, radius, project3, lidar, &[]);
    (s, c)
}

/// What is picked at a point of the view, with the point on the screen it
/// snapped to (the snap marker's place, decided 2026-11-12): a point
/// candidate's own place, the
/// nearest point of a line candidate as projected, the pointer itself
/// inside a pole's outline; none when nothing was picked. One search for
/// the click and the marker, so the two never disagree. `survey`: the
/// survey points the view draws ([`crate::survey_shown`]), those and no
/// other.
#[allow(clippy::too_many_arguments)]
pub fn pick_shown_at(
    model: &Model,
    case: usize,
    snaps: &Snaps,
    at: [f64; 2],
    radius: f64,
    project3: &dyn Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    lidar: &LidarShown<'_>,
    survey: &[[f64; 3]],
) -> (Selection, Option<usize>, Option<[f64; 2]>) {
    pick_seen_at(
        model,
        case,
        snaps,
        at,
        radius,
        project3,
        &|_, _| true,
        None,
        lidar,
        survey,
    )
}

/// A structure whose body the pointer is on and nothing hides: the foundation
/// under it ([`crate::foundations_under::Drawn::hit`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Front {
    /// The structure.
    pub structure: String,
    /// How deep in the view it is hit, as `project3` measures it.
    pub depth: f64,
}

/// [`pick_shown_at`] told what can be seen at all: `sees` says whether
/// anything in the box between two corners can project (the 3D view: not
/// what lies wholly behind the camera, half a network when one looks at a
/// pylon of it). The same pick. `front` is the body under the pointer: its
/// structure is picked where no line is near, before a survey or LiDAR point
/// behind it.
#[allow(clippy::too_many_arguments)]
pub fn pick_seen_at(
    model: &Model,
    case: usize,
    snaps: &Snaps,
    at: [f64; 2],
    radius: f64,
    project3: &dyn Fn([f64; 3]) -> Option<([f64; 2], f64)>,
    sees: &dyn Fn([f64; 3], [f64; 3]) -> bool,
    front: Option<&Front>,
    lidar: &LidarShown<'_>,
    survey: &[[f64; 3]],
) -> (Selection, Option<usize>, Option<[f64; 2]>) {
    let project = |p: [f64; 3]| project3(p).map(|q| q.0);
    // What can be clicked, kept while the line, the cases drawn and the
    // snaps stay the same (decided 2026-11-14: made again at every pointer
    // move, the snap marker made the 3D view of a long line lag).
    let set = pick_set(model, case, snaps);
    let _searching = crate::perf::span("pick search");
    let structure = |l: Lazy, out: &mut Vec<Seg>| match l {
        Lazy::Structure(n) => structure_segments(model, &model.line.structures[n as usize], out),
        Lazy::Span(at) => {
            out.extend(span_of(model, at).1.windows(2).map(|w| (w[0], w[1])));
        }
        Lazy::Faded(n, span) => {
            let points = faded_of(&set.faded, n, span).1;
            out.extend(points.windows(2).map(|w| (w[0], w[1])));
        }
    };
    let mut best = set
        .best(false, at, radius, &project, sees, &structure)
        .map(|(score, r, on)| (score, r.selection(model, &set.faded), on));
    let mut picked_case = None;
    if let Some((score, r, on)) = set.best(true, at, radius, &project, sees, &structure)
        && best.as_ref().is_none_or(|b| score < b.0)
    {
        best = Some((score, r.selection(model, &set.faded), on));
        picked_case = Some(r.case);
    }
    // Inside a pole's outline on the screen (a pole at level 2 or 3 drawn
    // as a solid): its structure, when no line is near.
    if best.is_none()
        && snaps.on(Snap::Structure)
        && let Some(id) = pole_among(model, &set.poles, at, &project)
    {
        best = Some((-Snap::Structure.priority(), Selection::Structure(id), at));
    }
    // On a foundation, when no line is near.
    let front = front.filter(|_| best.is_none() && snaps.on(Snap::Structure));
    if let Some(f) = front {
        let sel = Selection::Structure(f.structure.clone());
        best = Some((-Snap::Structure.priority(), sel, at));
    }
    // (A point behind it is not seen there.)
    let project3 = &|p: [f64; 3]| project3(p).filter(|(_, d)| front.is_none_or(|f| *d <= f.depth));
    let project = |p: [f64; 3]| project3(p).map(|q| q.0);
    let found = best.as_ref().map(|b| b.1.clone());
    if snaps.on(Snap::SurveyPoint) {
        let bonus = Snap::SurveyPoint.priority();
        for p in survey {
            let Some(s) = project(*p) else {
                continue;
            };
            let d = (s[0] - at[0]).hypot(s[1] - at[1]);
            if d <= radius && best.as_ref().is_none_or(|b| d - bonus < b.0) {
                best = Some((d - bonus, Selection::SurveyPoint((*p).into()), s));
            }
        }
    }
    if snaps.on(Snap::LidarPoint)
        && let Some((d, p)) = pick_lidar(model, lidar, at, radius, project3)
    {
        let bonus = Snap::LidarPoint.priority();
        if best.as_ref().is_none_or(|b| d - bonus < b.0)
            && let Some((s, _)) = project3(lidar_xyz(model, &p.0))
        {
            best = Some((d - bonus, Selection::LidarPoint(p), s));
        }
    }
    let on = best.as_ref().map(|b| b.2);
    let chosen = best.map_or(Selection::None, |b| b.1);
    // The case only for the copy chosen (a point may have won after).
    let case_of = (found.as_ref() == Some(&chosen))
        .then_some(picked_case)
        .flatten();
    (chosen, case_of, on)
}

/// The point of the segment `a`–`b` nearest to `at` (all on the screen).
pub fn nearest_on_segment(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    ohl_core::geometry::closest_on_segment_2d(at, a, b).0
}

/// How much a candidate of `s` is preferred, px taken off its distance:
/// points over the lines they sit on, structures over wires ([`Snap`]
/// priorities).
fn bonus(s: &Selection) -> f64 {
    match s {
        // A string's body under the structure it hangs on (where it
        // crosses the mast or an arm) and the points at its ends, over
        // the wires.
        Selection::String { .. } => 2.5,
        // Points on the wire over the wire; a spacer over both wires it
        // joins.
        Selection::SpanPoint { .. } | Selection::JumperPoint { .. } => 7.0,
        // A spread over the wire it lies on, under its points.
        Selection::Spread { .. } => 2.0,
        Selection::Spacer(_) => 1.0,
        _ => s.kind().map_or(0.0, Snap::priority),
    }
}

/// At most this many segments in one [`PickRun`]: boxes small enough to
/// leave most of a long line out of a pick.
const RUN_LEN: usize = 32;

/// Consecutive segments of one object (in one weather case) and their
/// box: the pick looks at them only when the box, as projected, comes
/// within the pick radius of the pointer.
#[derive(Debug)]
pub struct PickRun {
    sel: Selection,
    case: usize,
    lo: [f64; 3],
    hi: [f64; 3],
    segs: std::ops::Range<usize>,
    /// Its segments made when looked at (`segs` empty): a lattice of a
    /// thousand bars, the points of a span, are not held for every mast
    /// and wire of a country.
    lazy: Option<Lazy>,
}

/// What can be clicked of a model ([`pieces`], and the copies drawn in
/// other cases), in runs with their boxes ([`pick_set`]).
#[derive(Debug, Default)]
pub struct PickSet {
    segs: Vec<([f64; 3], [f64; 3])>,
    /// The case picked in ([`pieces`]).
    here: Vec<PickRun>,
    /// The copies drawn in the other cases ([`other_case_candidates`]).
    others: Vec<PickRun>,
    /// Where the runs of `here` and of `others` are: the pick looks at
    /// the runs of the places near the pointer only.
    places: [Vec<PickPlace>; 2],
    /// The structures drawn as a pole (their place in the line) and the
    /// box of its outlines.
    poles: Vec<(usize, [f64; 3], [f64; 3])>,
    /// The sections drawn as not calculated: their spans' segments made
    /// when looked at ([`Lazy::Faded`]).
    faded: FadedDrawn,
}

/// The sides of the squares of the plan the runs of a [`PickSet`] are
/// grouped in, m: the inner ones within the outer ones.
const PLACES: [f64; 2] = [1_000.0, 16_000.0];

/// The runs of an outer square of the plan ([`PLACES`]), by its inner
/// squares, each with the box of what it holds (a run belongs to the
/// square of its middle).
#[derive(Debug)]
struct PickPlace {
    lo: [f64; 3],
    hi: [f64; 3],
    /// The inner squares: box, places of the runs in their list.
    inner: Vec<PickSquare>,
}

/// An inner square's box (lowest, highest) and the places of its runs.
type PickSquare = ([f64; 3], [f64; 3], Vec<u32>);

/// `runs` by where they are.
fn places(runs: &[PickRun]) -> Vec<PickPlace> {
    let mut by: std::collections::BTreeMap<[i64; 4], PickSquare> =
        std::collections::BTreeMap::new();
    for (n, r) in runs.iter().enumerate() {
        let square = |side: f64, i: usize| (0.5 * (r.lo[i] + r.hi[i]) / side).floor() as i64;
        let [inner, outer] = PLACES;
        let at = [
            square(outer, 0),
            square(outer, 1),
            square(inner, 0),
            square(inner, 1),
        ];
        let e = by
            .entry(at)
            .or_insert(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], Vec::new()));
        widen(&mut e.0, &mut e.1, r.lo, r.hi);
        e.2.push(n as u32);
    }
    let mut out: Vec<([i64; 2], PickPlace)> = Vec::new();
    for (at, (lo, hi, runs)) in by {
        let outer = [at[0], at[1]];
        if out.last().is_none_or(|o| o.0 != outer) {
            out.push((
                outer,
                PickPlace {
                    lo: [f64::INFINITY; 3],
                    hi: [f64::NEG_INFINITY; 3],
                    inner: Vec::new(),
                },
            ));
        }
        let place = &mut out.last_mut().expect("just added").1;
        widen(&mut place.lo, &mut place.hi, lo, hi);
        place.inner.push((lo, hi, runs));
    }
    out.into_iter().map(|o| o.1).collect()
}

/// Box `lo`–`hi` widened to hold box `a`–`b` (a corner that is not a
/// number widens it without end: looked at always).
fn widen(lo: &mut [f64; 3], hi: &mut [f64; 3], a: [f64; 3], b: [f64; 3]) {
    for i in 0..3 {
        if a[i].is_finite() && b[i].is_finite() {
            lo[i] = lo[i].min(a[i]);
            hi[i] = hi[i].max(b[i]);
        } else {
            (lo[i], hi[i]) = (f64::NEG_INFINITY, f64::INFINITY);
        }
    }
}

/// The structures drawn as a pole, with the box of its outlines.
fn poles(model: &Model) -> Vec<(usize, [f64; 3], [f64; 3])> {
    let mut out = Vec::new();
    let versions = model.type_versions();
    for (n, s) in model.line.structures.iter().enumerate() {
        let rings = crate::scene::placed_pole(&model.bodies, &versions, s);
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        let mut any = false;
        for p in rings.iter().flatten() {
            widen(&mut lo, &mut hi, *p, *p);
            any = true;
        }
        if any {
            out.push((n, lo, hi));
        }
    }
    out
}

/// What [`PickSet`] is made from besides the line's objects: the line's
/// version, the case, the snaps, the cases drawn (with their solutions'
/// serials), each section's case, the structure bodies and the ground.
#[derive(Debug, PartialEq)]
pub struct PickKey {
    line: u64,
    case: usize,
    snaps: BTreeSet<Snap>,
    drawn: Vec<(usize, u64)>,
    sections: std::sync::Arc<crate::model::SectionsDrawn>,
    bodies: usize,
    ground: usize,
    /// The routes worked on when the others are hidden (View › Working
    /// on): what is not drawn is not clicked.
    hidden: Option<BTreeSet<String>>,
    /// The routes worked on: the others' wires are drawn, and clicked, as
    /// not calculated.
    worked: BTreeSet<String>,
}

/// What [`pick_set`] of `case` with `snaps` is made from now.
pub fn pick_key(model: &Model, case: usize, snaps: &Snaps) -> PickKey {
    // (The sections' cases kept: asked at every move of the pointer or
    // the camera, 2026-12-17.)
    let sections = model.sections_drawn(case);
    let mut drawn: BTreeSet<usize> = model.shown(case).into_iter().collect();
    drawn.extend(&sections.cases);
    drawn.retain(|k| *k < model.cases.len());
    PickKey {
        line: model.line_version,
        case,
        snaps: snaps.0.clone(),
        drawn: drawn
            .into_iter()
            .map(|k| (k, model.drawn_serials(k)))
            .collect(),
        sections,
        bodies: std::sync::Arc::as_ptr(&model.bodies) as usize,
        // (What is drawn of it: the alignment points are draped on it.)
        ground: model.ground_drawn_key(),
        hidden: model
            .hide_other_routes
            .then(|| model.work_routes.clone())
            .filter(|w| !w.is_empty()),
        worked: model.work_routes.clone(),
    }
}

/// What can be clicked in `case` with `snaps`, made again only when
/// what it is made from changed ([`PickKey`]).
pub fn pick_set(model: &Model, case: usize, snaps: &Snaps) -> std::sync::Arc<PickSet> {
    model.kept.pick_set.get(pick_key(model, case, snaps), || {
        pick_set_made(model, case, snaps)
    })
}

/// [`pick_set`] made.
pub(crate) fn pick_set_made(model: &Model, case: usize, snaps: &Snaps) -> std::sync::Arc<PickSet> {
    let _made = crate::perf::span("pick set made");
    #[cfg(test)]
    PICK_SETS_MADE.with(|n| n.set(n.get() + 1));
    let mut set = PickSet {
        faded: model.not_calculated_shown(case),
        ..PickSet::default()
    };
    // The other routes hidden: not clicked either.
    let scope = model.hide_other_routes.then(|| model.scope()).flatten();
    let holds = |sel: &Selection| scope.as_ref().is_none_or(|s| s.holds(&model.line, sel));
    let shown = |c: &Candidate| holds(&c.0);
    let t = crate::perf::span("pick set: candidates");
    let here = pieces(model, case, snaps);
    drop(t);
    let t = crate::perf::span("pick set: runs");
    set.here = set.runs_of(
        model,
        here,
        case,
        &shown,
        scope
            .is_some()
            .then_some(&holds as &dyn Fn(&Selection) -> bool),
    );
    drop(t);
    let t = crate::perf::span("pick set: other cases");
    let others = other_case_candidates(model, case, snaps);
    drop(t);
    set.others = set.runs(others.into_iter().filter(|(c, _)| shown(c)));
    let t = crate::perf::span("pick set: places, poles");
    set.places = [places(&set.here), places(&set.others)];
    set.poles = poles(model);
    drop(t);

    std::sync::Arc::new(set)
}

#[cfg(test)]
thread_local! {
    /// How often this thread made a [`PickSet`].
    pub(crate) static PICK_SETS_MADE: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

impl PickSet {
    /// [`Self::runs`] of [`pieces`] in `case`, those `shown` says;
    /// each structure one run, its segments made when looked at.
    fn runs_of(
        &mut self,
        model: &Model,
        list: Vec<Piece>,
        case: usize,
        shown: &dyn Fn(&Candidate) -> bool,
        holds: Option<&dyn Fn(&Selection) -> bool>,
    ) -> Vec<PickRun> {
        let mut out = Vec::new();
        // The members' box of each body: kept while the bodies drawn are
        // the same.
        let bodies = model
            .kept
            .body_boxes
            .get(crate::kept::Same::of(&model.bodies), Default::default);
        let mut bodies = bodies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let versions = model.type_versions();
        let mut segs: Vec<(Candidate, usize)> = Vec::new();
        let mut list = list.into_iter().peekable();
        while list.peek().is_some() {
            // The segments up to the next structure, as before.
            while let Some(Piece::Seg(_)) = list.peek() {
                if let Some(Piece::Seg(c)) = list.next()
                    && shown(&c)
                {
                    segs.push((c, case));
                }
            }
            out.extend(self.runs(segs.drain(..)));
            if let Some(&Piece::Span(at)) = list.peek() {
                list.next();
                let (_, points) = span_of(model, at);
                let lazy = Lazy::Span(at);
                if points.len() < 2
                    || holds.is_some_and(|h| !h(&lazy.selection(model, &self.faded)))
                {
                    continue;
                }
                let (mut lo, mut hi) = (points[0], points[0]);
                for p in points {
                    widen(&mut lo, &mut hi, *p, *p);
                }
                let k = self.segs.len();
                out.push(PickRun {
                    sel: Selection::None,
                    case,
                    lo,
                    hi,
                    segs: k..k,
                    lazy: Some(lazy),
                });
                continue;
            }
            if let Some(&Piece::Faded(n, span)) = list.peek() {
                list.next();
                let lazy = Lazy::Faded(n, span);
                let points = faded_of(&self.faded, n, span).1;
                let sel = lazy.selection(model, &self.faded);
                // (As its segments were: those `shown` says.)
                if points.len() < 2
                    || !shown(&(sel.clone(), points[0], points[1]))
                    || holds.is_some_and(|h| !h(&sel))
                {
                    continue;
                }
                let (mut lo, mut hi) = (points[0], points[0]);
                for p in points {
                    widen(&mut lo, &mut hi, *p, *p);
                }
                let k = self.segs.len();
                out.push(PickRun {
                    sel: Selection::None,
                    case,
                    lo,
                    hi,
                    segs: k..k,
                    lazy: Some(lazy),
                });
                continue;
            }
            if let Some(Piece::Structure(n)) = list.next() {
                let st = &model.line.structures[n];
                let lazy = Lazy::Structure(n as u32);
                if holds.is_some_and(|h| !h(&lazy.selection(model, &self.faded))) {
                    continue;
                }
                let (lo, hi) = structure_box(model, &versions, st, &mut bodies);
                let k = self.segs.len();
                out.push(PickRun {
                    sel: Selection::None,
                    case,
                    lo,
                    hi,
                    segs: k..k,
                    lazy: Some(lazy),
                });
            }
        }
        out
    }

    /// Its segments, runs (of the case picked in, of the others) and
    /// poles (the benchmarks).
    #[cfg(test)]
    pub fn counts(&self) -> [usize; 4] {
        [
            self.segs.len(),
            self.here.len(),
            self.others.len(),
            self.poles.len(),
        ]
    }

    /// `list` in runs (its segments added to the set's).
    fn runs(&mut self, list: impl Iterator<Item = (Candidate, usize)>) -> Vec<PickRun> {
        let mut out: Vec<PickRun> = Vec::new();
        for ((sel, a, b), case) in list {
            let k = self.segs.len();
            self.segs.push((a, b));
            if let Some(r) = out.last_mut()
                && r.lazy.is_none()
                && r.case == case
                && r.segs.len() < RUN_LEN
                && r.sel == sel
            {
                r.segs.end = k + 1;
                for i in 0..3 {
                    r.lo[i] = r.lo[i].min(a[i]).min(b[i]);
                    r.hi[i] = r.hi[i].max(a[i]).max(b[i]);
                }
                continue;
            }
            out.push(PickRun {
                sel,
                case,
                lo: [0, 1, 2].map(|i| a[i].min(b[i])),
                hi: [0, 1, 2].map(|i| a[i].max(b[i])),
                segs: k..k + 1,
                lazy: None,
            });
        }
        out
    }

    /// The candidate of `runs` nearest to `at` within `radius` (distance
    /// less [`bonus`]; the first of equals): its score, its run, the
    /// point it snapped to. A run whose box, all in front of the camera,
    /// projects farther than `radius` from `at` is left out: its segments
    /// project inside that box's outline.
    ///
    /// The places the pointer is not near are left out whole, as a run
    /// is, and those `sees` says nothing of can be seen of (behind the
    /// camera); the runs left are looked at in their order, so what is
    /// found is the same.
    fn best(
        &self,
        others: bool,
        at: [f64; 2],
        radius: f64,
        project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
        sees: &dyn Fn([f64; 3], [f64; 3]) -> bool,
        lazy: &dyn Fn(Lazy, &mut Vec<Seg>),
    ) -> Option<(f64, &PickRun, [f64; 2])> {
        let runs = if others { &self.others } else { &self.here };
        let mut made = Vec::new();
        // (A little wider than a run is looked at with: the same segment
        // is never lost to rounding.)
        let away = |lo: [f64; 3], hi: [f64; 3]| {
            !sees(lo, hi) || box_far(lo, hi, at, radius + 1e-3, project)
        };
        // (Tests: every run looked at, as before the places.)
        let mut near: Vec<u32> = if crate::kept::searched() {
            (0..runs.len() as u32).collect()
        } else {
            Vec::new()
        };
        for place in &self.places[usize::from(others)] {
            if crate::kept::searched() {
                break;
            }
            if away(place.lo, place.hi) {
                continue;
            }
            for (lo, hi, runs) in &place.inner {
                if !away(*lo, *hi) {
                    near.extend(runs);
                }
            }
        }
        near.sort_unstable();
        let mut best: Option<(f64, &PickRun, [f64; 2])> = None;
        for r in near.into_iter().map(|n| &runs[n as usize]) {
            let rect = box_rect(r.lo, r.hi, project);
            if rect.is_some_and(|(a, b)| {
                (0..2).any(|i| at[i] < a[i] - radius || at[i] > b[i] + radius)
            }) {
                continue;
            }
            let bonus = r.lazy.map_or_else(|| bonus(&r.sel), Lazy::bonus);
            // None of its segments nearer than its box: not better than
            // the best so far (the first of equals is kept).
            if let (Some((a, b)), Some(x)) = (rect, &best) {
                let gap = (0..2)
                    .map(|i| (a[i] - at[i]).max(at[i] - b[i]).max(0.0))
                    .fold(0.0, f64::hypot);
                if gap - bonus >= x.0 {
                    continue;
                }
            }
            let segs = match r.lazy {
                Some(l) => {
                    made.clear();
                    lazy(l, &mut made);
                    &made[..]
                }
                None => &self.segs[r.segs.clone()],
            };
            for &(a, b) in segs {
                let (Some(pa), Some(pb)) = (project(a), project(b)) else {
                    continue;
                };
                let d = ohl_core::geometry::distance_to_segment(at, pa, pb);
                if d <= radius && best.as_ref().is_none_or(|x| d - bonus < x.0) {
                    best = Some((d - bonus, r, nearest_on_segment(at, pa, pb)));
                }
            }
        }
        best
    }
}

/// Whether the box `lo`–`hi`, projected, lies farther than `radius` from
/// `at` on every side (false when a corner does not project: looked at).
fn box_far(
    lo: [f64; 3],
    hi: [f64; 3],
    at: [f64; 2],
    radius: f64,
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> bool {
    box_rect(lo, hi, project)
        .is_some_and(|(a, b)| (0..2).any(|i| at[i] < a[i] - radius || at[i] > b[i] + radius))
}

/// The rectangle on the screen the box `lo`–`hi` projects within (its
/// corners'); none when a corner does not project.
fn box_rect(
    lo: [f64; 3],
    hi: [f64; 3],
    project: &impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Option<([f64; 2], [f64; 2])> {
    let (mut a, mut b) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for k in 0..8 {
        let p = [
            if k & 1 == 0 { lo[0] } else { hi[0] },
            if k & 2 == 0 { lo[1] } else { hi[1] },
            if k & 4 == 0 { lo[2] } else { hi[2] },
        ];
        let q = project(p)?;
        for i in 0..2 {
            a[i] = a[i].min(q[i]);
            b[i] = b[i].max(q[i]);
        }
    }
    Some((a, b))
}

/// The candidate nearest to `at` on screen within `radius` pixels, given a
/// projection to screen coordinates (`None`: not visible). At about the
/// same distance, points win over the lines they sit on, structures over
/// wires ([`Snap`] priorities).
#[cfg(test)]
pub fn pick(
    candidates: &[Candidate],
    at: [f64; 2],
    radius: f64,
    project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Selection {
    held(candidates).pick(at, radius, project)
}

/// The pick among `candidates` looked at one after the other, nothing
/// left out: the first nearest within `radius`, less its kind's
/// [`bonus`] (tests: the reference of [`PickSet`]'s pick).
#[cfg(test)]
pub fn pick_among_all(
    candidates: &[Candidate],
    at: [f64; 2],
    radius: f64,
    project: &dyn Fn([f64; 3]) -> Option<[f64; 2]>,
) -> Selection {
    let mut best: Option<(f64, &Selection)> = None;
    for (sel, a, b) in candidates {
        let (Some(pa), Some(pb)) = (project(*a), project(*b)) else {
            continue;
        };
        let d = ohl_core::geometry::distance_to_segment(at, pa, pb);
        if d <= radius && best.is_none_or(|x| d - bonus(sel) < x.0) {
            best = Some((d - bonus(sel), sel));
        }
    }
    best.map_or(Selection::None, |b| b.1.clone())
}

/// Every segment of `candidates` held, as before 2026-12-18 (tests).
#[cfg(test)]
pub fn held(candidates: &[Candidate]) -> PickSet {
    let mut set = PickSet::default();
    set.here = set.runs(candidates.iter().map(|c| (c.clone(), 0)));
    set.places = [places(&set.here), places(&[])];
    set
}

#[cfg(test)]
impl PickSet {
    /// [`pick`] among its runs of the case picked in.
    pub fn pick(
        &self,
        at: [f64; 2],
        radius: f64,
        project: impl Fn([f64; 3]) -> Option<[f64; 2]>,
    ) -> Selection {
        self.best(false, at, radius, &project, &|_, _| true, &|_, _| {})
            .map_or(Selection::None, |(_, r, _)| r.sel.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_are_picked_along_their_length() {
        let c = vec![
            (
                Selection::Structure("T1".into()),
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 30.0],
            ),
            (
                Selection::Span {
                    section: "S1".into(),
                    span: 0,
                },
                [0.0, 0.0, 25.0],
                [100.0, 0.0, 25.0],
            ),
        ];
        // Screen: x → x, z → −y (a side view, 1 px per m).
        let project = |p: [f64; 3]| Some([p[0], -p[2]]);
        // Halfway up the mast: the structure.
        assert_eq!(
            pick(&c, [1.0, -15.0], 5.0, project),
            Selection::Structure("T1".into())
        );
        // On the wire far from the structure: the span.
        assert!(matches!(
            pick(&c, [60.0, -24.0], 5.0, project),
            Selection::Span { .. }
        ));
        // Near both (where the wire meets the mast): the structure.
        assert_eq!(
            pick(&c, [1.0, -25.0], 5.0, project),
            Selection::Structure("T1".into())
        );
        assert_eq!(pick(&c, [50.0, -60.0], 5.0, project), Selection::None);
    }
}
