// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Structure heights (roadmap O34): each structure's highest point and
//! its height above the ground, and (part 2) each span's wire at its
//! highest above the ground under it in one weather case (spans over
//! valleys), flagged above a limit (aviation marking). The limit is
//! optional data: typed, given with `--height-limit`, or a rule file's
//! `[aviation]` table ([`ohl_clearance::rules::Aviation`], written by the
//! user or a design code's preset), never assumed; none given, nothing is
//! checked, and the report says so.

use ohl_document::limit::shown;
use ohl_document::{Column, Document, Flag, Judgement, Table};
use ohl_line::solve::SectionShape;
use ohl_line::{Line, Point, Structure};
use ohl_structures::{StructureLibrary, StructureType};

use crate::summary::CaseShapes;
use crate::{Ground, fmt, opt};

/// A structure's height.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightRow {
    /// Its id, type, extension.
    pub id: String,
    /// See `id`.
    pub structure_type: String,
    /// See `id`.
    pub extension: String,
    /// Its position (the base), line coordinates.
    pub position: Point,
    /// The ground under its centre (none: no ground there).
    pub ground: Option<f64>,
    /// Its highest point modelled: its points, members and wire points
    /// (none modelled: its base), or that of its pole or its equipment
    /// ([`add_types`]).
    pub top: f64,
    /// The piece of equipment that is its highest point (none: a part of the
    /// structure itself).
    pub highest: Option<String>,
    /// Its height: the top above the lower of its base and the ground
    /// under its centre.
    pub height: f64,
    /// Above the limit (none: no limit given).
    pub above: Option<bool>,
}

/// The structure heights.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    /// The line's coordinate system.
    pub crs: String,
    /// Where the ground comes from (none: no ground).
    pub ground: Option<String>,
    /// The limit, m (none: not checked).
    pub limit: Option<f64>,
    /// Where the limit comes from, in words (`given in the window`).
    pub limit_source: String,
    /// The rule files looked into for a limit that do not read, each with
    /// why: the limit one of them gives is not known, and could be lower
    /// than [`Self::limit`] ([`not_safe`]).
    pub limits_not_read: Vec<String>,
    /// The structures, in the line's order.
    pub rows: Vec<HeightRow>,
    /// The wires' highest above the ground, per span ([`add_wires`];
    /// empty: not made).
    pub wires: Vec<WireRow>,
    /// The weather case of the wires (none: the wires not made).
    pub wire_case: Option<String>,
    /// Spans whose wire has no ground under it (left out, counted).
    pub wires_without_ground: usize,
    /// Sections whose wires are not in it because they did not solve in
    /// that case: id, why.
    pub wires_not_solved: Vec<(String, String)>,
    /// What the solve of the wires leaves out
    /// ([`ohl_clearance::solve_notes`]) and what the sections solved say of
    /// themselves; empty without the wires.
    pub solve_notes: Vec<String>,
    /// How many of the structures have equipment, counted in their highest
    /// points ([`add_types`]).
    pub equipped: usize,
    /// What is not known of that equipment, and of the poles.
    pub equipment_notes: Vec<String>,
}

/// A span's wire at its highest above the ground under it.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    /// Its section and span (from 0).
    pub section: String,
    /// See `section`.
    pub span: usize,
    /// The structures at its ends.
    pub from: String,
    /// See `from`.
    pub to: String,
    /// Its circuit and phase.
    pub circuit: String,
    /// See `circuit`.
    pub phase: String,
    /// The wire's point there.
    pub point: Point,
    /// The ground under it, m.
    pub ground: f64,
    /// The wire's height above the ground there, m.
    pub height: f64,
    /// Above the limit (none: no limit given).
    pub above: Option<bool>,
}

impl Heights {
    /// The structures above the limit.
    pub fn above(&self) -> usize {
        self.rows.iter().filter(|r| r.above == Some(true)).count()
    }

    /// The spans whose wire is above the limit.
    pub fn wires_above(&self) -> usize {
        self.wires.iter().filter(|r| r.above == Some(true)).count()
    }
}

/// The weather case in which the wires hang highest, by its index in
/// `cases`: the coldest without wind and without ice (the least sag of a
/// wire in a given state); none without such a case.
pub fn highest_wire_case(cases: &[ohl_weather::WeatherCase]) -> Option<usize> {
    cases
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            c.wind_pressure.si() == 0.0 && c.ice_thickness.si() == 0.0 && c.ice_load.is_none()
        })
        .min_by(|a, b| {
            a.1.temperature
                .kelvin()
                .total_cmp(&b.1.temperature.kelvin())
        })
        .map(|(k, _)| k)
}

/// The lowest aviation limit of `files` (each a file's name and its
/// `[aviation]` table), with where it comes from in words: none when no
/// file gives one.
pub fn aviation_limit(files: &[(String, ohl_clearance::rules::Aviation)]) -> Option<(f64, String)> {
    files
        .iter()
        .filter_map(|(name, a)| a.height_limit.map(|h| (h, name, &a.source)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(h, name, source)| {
            let more = files
                .iter()
                .filter(|(_, a)| a.height_limit.is_some())
                .count();
            (
                h,
                format!(
                    "the rule file {name}, [aviation]{}{}",
                    if source.is_empty() {
                        String::new()
                    } else {
                        format!(": {source}")
                    },
                    if more > 1 {
                        format!(" — the lowest of {more} rule files' limits")
                    } else {
                        String::new()
                    }
                ),
            )
        })
}

/// Adds to `h` each span's wire at its highest above the ground (of the
/// sections in `sections`; none: every one), as `solved` in a weather case,
/// flagged above `h`'s limit; a section without a shape there is named with
/// why ([`Heights::wires_not_solved`]), and what the solve leaves out is said
/// ([`Heights::solve_notes`]).
///
/// Sampled as the ground clearances are: along every piece of the wire's
/// polyline at each crossing of the ground's triangles
/// ([`ohl_terrain::Terrain::profile`]), where the ground and the piece are
/// both straight, so the highest of their difference is at one of those
/// points. The polyline lies on or above the wire (its points on the
/// catenary, the wire sagging between them): the height is never less
/// than the wire's.
///
/// The sections side by side on `threads`. Expected cost: one ground
/// profile per wire piece (measured on the synthetic country:
/// docs/development/performance.md).
pub fn add_wires(
    h: &mut Heights,
    line: &Line,
    solved: CaseShapes<'_>,
    sections: Option<&[String]>,
    ground: Ground<'_>,
    threads: usize,
) {
    let wanted: Option<std::collections::HashSet<&str>> =
        sections.map(|v| v.iter().map(String::as_str).collect());
    let wanted = |id: &str| wanted.as_ref().is_none_or(|w| w.contains(id));
    let taken: Vec<&SectionShape> = solved
        .shapes
        .iter()
        .filter(|s| wanted(&s.section))
        .collect();
    let asked = line.sections.iter().map(|s| s.id.as_str());
    h.wires_not_solved = solved.not_solved(asked.filter(|id| wanted(id)));
    h.solve_notes = if sections.is_none() {
        solve_notes(line, solved, &taken)
    } else {
        solve_notes(&crate::only(line, &wanted), solved, &taken)
    };
    let limit = h.limit;
    let made = ohl_construction::parallel(
        &taken,
        threads,
        &|f| ohl_line::lookups::indexed(line, None, f),
        &|shape: &&SectionShape| wire_rows(line, shape, limit, ground),
        &|_| {},
    );
    let mut rows = Vec::new();
    let mut without = 0;
    for (r, n) in made {
        rows.extend(r);
        without += n;
    }
    h.wires = rows;
    h.wire_case = Some(solved.case.name.clone());
    h.wires_without_ground = without;
}

/// What the wires' solve leaves out for their heights: of `line` as solved,
/// and of its sections `shapes` in the case of `solved`. A higher pull is the
/// worse one here: the wire hangs higher.
fn solve_notes(line: &Line, solved: CaseShapes<'_>, shapes: &[&SectionShape]) -> Vec<String> {
    use ohl_clearance::solve_notes::{Check, Own, add, of};
    let mut lifted = ohl_line::solve::LiftedStrings::default();
    for s in shapes {
        lifted.add(&solved.case.name, s);
    }
    let check = Check {
        forces: true,
        ..Check::own(Own::WireHeight)
    };
    // (No wire library: the note on the bimetallic model is on the largest
    // sag; the one on the lowest pull comes with the sections.)
    let mut out = of(line, None, shapes.iter().copied(), check);
    add(&mut out, lifted.notes());
    out
}

/// One section's spans' wires at their highest above the ground, and how
/// many spans have no ground under them.
fn wire_rows(
    line: &Line,
    shape: &SectionShape,
    limit: Option<f64>,
    ground: Ground<'_>,
) -> (Vec<WireRow>, usize) {
    let (circuit, phase) = line
        .section_by_id(&shape.section)
        .map_or_else(Default::default, |s| {
            (s.circuit_name.clone(), s.phase_label.clone())
        });
    let mut rows = Vec::new();
    let mut without = 0;
    for (k, span) in shape.spans.iter().enumerate() {
        let mut best: Option<(f64, Point, f64)> = None;
        for w in span.points.windows(2) {
            let (p, q) = (w[0], w[1]);
            for piece in ground.terrain.profile([p[0], p[1]], [q[0], q[1]]) {
                for g in piece {
                    let z = p[2] + g.t * (q[2] - p[2]);
                    let above = z - g.point[2];
                    if best.is_none_or(|b| above > b.0) {
                        best = Some((above, [g.point[0], g.point[1], z], g.point[2]));
                    }
                }
            }
        }
        let Some((height, point, g)) = best else {
            without += 1;
            continue;
        };
        let [from, to] = line.span_structures(&shape.section, k);
        rows.push(WireRow {
            section: shape.section.clone(),
            span: k,
            from,
            to,
            circuit: circuit.clone(),
            phase: phase.clone(),
            point,
            ground: g,
            height,
            above: limit.map(|l| height > l),
        });
    }
    (rows, without)
}

/// The highest point modelled of `s`: its points, members and wire
/// points; none: its base.
pub fn top_of(s: &Structure) -> f64 {
    s.points
        .iter()
        .map(|p| p.position[2])
        .chain(s.members.iter().flatten().map(|p| p[2]))
        .chain(s.wires.iter().map(|w| w.position[2]))
        .fold(s.position[2], f64::max)
}

/// What a height is taken from: the lower of the base and the ground under
/// the centre.
fn foot(base: Point, ground: Option<f64>) -> f64 {
    ground.map_or(base[2], |g| g.min(base[2]))
}

/// The equipment of one kind on the structures, for a note.
#[derive(Default)]
struct Pieces {
    structures: usize,
    shown: Vec<String>,
}

impl Pieces {
    fn add(&mut self, structure: &str, names: &[String]) {
        if names.is_empty() {
            return;
        }
        self.structures += 1;
        if self.shown.len() < 10 {
            (self.shown).push(format!("{structure} ({})", names.join(", ")));
        }
    }

    /// "3 structure(s): T1 (Antenna), T2 (Antenna), T4 (Switch)".
    fn words(&self) -> Option<String> {
        let more = self.structures - self.shown.len();
        (self.structures > 0).then(|| {
            format!(
                "{} structure(s): {}{}",
                self.structures,
                self.shown.join(", "),
                match more {
                    0 => String::new(),
                    n => format!(" and {n} more"),
                }
            )
        })
    }
}

/// The highest points of structures with what their types add to what the line
/// holds of them: the equipment fixed to them and the outline of a pole. The
/// one place they are found, for the report ([`add_types`]), the table of
/// heights on the plan sheets and the heights written on the sheets
/// ([`Tops::give`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tops {
    /// By structure, where it is above the structure's own ([`top_of`]): the
    /// top, and the equipment it is of (none: the pole itself).
    of: std::collections::HashMap<String, (f64, Option<String>)>,
    /// The structures with equipment.
    equipped: Vec<String>,
    /// The pieces whose place is not known, by structure.
    no_place: Vec<(String, Vec<String>)>,
    /// The pieces without a size, by structure.
    no_size: Vec<(String, Vec<String>)>,
    /// The structures whose pole's own file is not read, with their type.
    no_pole: Vec<(String, Vec<String>)>,
}

/// How high the pole of a type stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PoleTop {
    /// Its outline's top, local z, m.
    At(f64),
    /// It is in a file of its own that is not there or does not read.
    NotRead,
}

/// The top of the pole of `t`, whose file is in `dir` (none: no pole, or one
/// without an outline). Of a pole in a file of its own only the heights are
/// read, no cross-section.
fn pole_top(t: &StructureType, dir: Option<&std::path::Path>) -> Option<PoleTop> {
    use ohl_structures_fe::drawn::PoleOutline;
    let highest = |z: &mut dyn Iterator<Item = f64>| z.reduce(f64::max).map(PoleTop::At);
    match t.pole.as_ref()?.inline() {
        Some(p) => highest(&mut p.outline.iter().map(|r| r.z.si())),
        None => Some(
            PoleOutline::of(t, dir, &Default::default())
                .and_then(|o| highest(&mut o.rings.iter().map(|r| r.0)))
                .unwrap_or(PoleTop::NotRead),
        ),
    }
}

impl Tops {
    /// Those of `structures`, each under the id its type is read by
    /// (`ohl_loads::route_types::reading_types`), their types in `types`: the
    /// top of a piece's box, of a piece without a size its middle, a piece at
    /// a joint that is not one of its type's own not at all, nor a pole whose
    /// own file does not read (said: [`Self::notes`]). Without equipment or a pole nothing is above what
    /// the line holds.
    ///
    /// Expected cost: linear in the structures; each type used looked at
    /// once, the file of a pole that has its own read for it.
    pub fn of<'a>(
        structures: impl IntoIterator<Item = &'a Structure>,
        types: &StructureLibrary,
    ) -> Self {
        let mut out = Self::default();
        // Each type used looked at once (none: it adds nothing).
        type Adds<'t> = Option<(&'t StructureType, Option<PoleTop>)>;
        let mut adding: std::collections::HashMap<&str, Adds<'_>> = Default::default();
        for s in structures {
            let Some(id) = s.structure_type.as_deref() else {
                continue;
            };
            let Some((t, pole)) = adding.entry(id).or_insert_with(|| {
                let t = types.get(id)?;
                let pole = pole_top(t, types.path(id).and_then(|p| p.parent()));
                (pole.is_some() || !t.equipment.is_empty()).then_some((t, pole))
            }) else {
                continue;
            };
            // (An extension its type does not have: said where it is read.)
            let lift = (t.lift(s.extension.as_deref())).unwrap_or(-t.foot_level());
            let feet = ohl_line::links::feet(s)[2] + lift;
            let own = top_of(s);
            let mut highest = (own, None);
            match pole {
                Some(PoleTop::At(z)) => highest.0 = highest.0.max(feet + *z),
                Some(PoleTop::NotRead) => out.no_pole.push((s.id.clone(), vec![t.id.clone()])),
                None => {}
            }
            let (mut no_place, mut no_size) = (Vec::new(), Vec::new());
            for (k, e) in t.equipment.iter().enumerate() {
                let Some(at) = t.equipment_place(e) else {
                    no_place.push(e.name(k));
                    continue;
                };
                let half = match e.box_size() {
                    Some(size) => size[2] / 2.0,
                    None => {
                        no_size.push(e.name(k));
                        0.0
                    }
                };
                let top = feet + at[2] + half;
                if top > highest.0 {
                    highest = (top, Some(e.called(k)));
                }
            }
            if highest.0 > own {
                out.of.insert(s.id.clone(), highest);
            }
            if !t.equipment.is_empty() {
                out.equipped.push(s.id.clone());
            }
            for (list, names) in [(&mut out.no_place, no_place), (&mut out.no_size, no_size)] {
                if !names.is_empty() {
                    list.push((s.id.clone(), names));
                }
            }
        }
        out
    }

    /// Those of every structure of `line`.
    pub fn of_line(line: &Line, types: &StructureLibrary) -> Self {
        Self::of(
            &ohl_loads::route_types::reading_types(line).structures,
            types,
        )
    }

    /// The highest point of structure `id` where that is above its own
    /// ([`top_of`]), and the equipment it is of (none: its pole).
    pub fn above(&self, id: &str) -> Option<(f64, Option<&str>)> {
        (self.of.get(id)).map(|(top, piece)| (*top, piece.as_deref()))
    }

    /// What is not known of the structures `on` asks for, and what to do `again` once it is given ("make the report again").
    pub fn notes(&self, on: impl Fn(&str) -> bool, again: &str) -> Vec<String> {
        let words = |list: &[(String, Vec<String>)]| {
            let mut pieces = Pieces::default();
            for (id, names) in list.iter().filter(|(id, _)| on(id)) {
                pieces.add(id, names);
            }
            pieces.words()
        };
        [
            words(&self.no_place).map(|on| {
                format!(
                    "{}: equipment whose place is not known, on {on}. It is fixed to a joint that \
                     is not one of its structure type's own, so it is not in the heights. Why it \
                     can be unsafe: it can stand above the highest point listed, and above the \
                     limit. To make it safe: type its middle in OHL-Structure (Loads › \
                     Equipment…), then {again}",
                    ohl_clearance::not_checked::MARK
                )
            }),
            words(&self.no_size).map(|on| {
                format!(
                    "NOT ON THE SAFE SIDE: equipment without a size, on {on}. It counts to its \
                     middle only. Left out: what of it stands above its middle. Why it can be \
                     unsafe: the structure can be higher than listed, and above the limit. To make \
                     it safe: give its size in OHL-Structure (Loads › Equipment…), then {again}"
                )
            }),
            words(&self.no_pole).map(|on| {
                format!(
                    "{}: poles whose own file is not there or does not read, on {on}. Left out: \
                     the pole itself, so the height is that of the highest point of the structure \
                     type. Why it can be unsafe: a pole can stand above that point, and above the \
                     limit. To make it safe: put the pole's file (.ohlp) beside the structure \
                     type's, or correct it, then {again}",
                    ohl_clearance::not_checked::MARK
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What a sheet with heights on it says of itself, where a structure of
    /// them can be higher than written (none: every one is known).
    pub fn on_sheets(&self) -> Option<String> {
        let unknown = !(self.no_place.is_empty() && self.no_size.is_empty());
        let what = match (unknown, self.no_pole.is_empty()) {
            (false, true) => return None,
            (true, true) => "equipment not known in full",
            (false, false) => "poles not read",
            (true, false) => "equipment not known in full, poles not read",
        };
        Some(format!(
            "NOT ON THE SAFE SIDE: structures can be higher than written ({what})"
        ))
    }

    /// Gives drawing `d` the tops of its own structures (`version`: of
    /// those of the other version so named), for the heights written on its
    /// sheets, and what is not known of their equipment, warned about
    /// where a height is written.
    pub fn give(&self, d: &mut ohl_drawing::RouteDrawing, version: Option<&str>) {
        let drawn = d.set_tops(version, |id| self.above(id).map(|(top, _)| top));
        let said = self.notes(|id| drawn.contains(id), AGAIN_ON_SHEETS);
        d.height_notes.extend(match version {
            None => said,
            Some(v) => said
                .into_iter()
                .map(|n| format!("{n} (version {v})"))
                .collect(),
        });
    }
}

/// What to do once the equipment of a sheet's structures is given in full.
pub(crate) const AGAIN_ON_SHEETS: &str = "draw the sheets again";

/// Counts in the heights `h` of structures of `line` what their types in
/// `types` add to their highest points ([`Tops`]): their equipment, said
/// where a piece is not known in full, and a pole's outline. `line`: each
/// structure under the id its type is read by
/// (`ohl_loads::route_types::reading_types`). Without either nothing changes.
///
/// Expected cost: linear in the structures; two look-ups each.
pub fn add_types(h: &mut Heights, line: &Line, types: &StructureLibrary) {
    let listed: std::collections::HashSet<&str> = h.rows.iter().map(|r| r.id.as_str()).collect();
    let tops = Tops::of(
        (line.structures.iter()).filter(|s| listed.contains(s.id.as_str())),
        types,
    );
    add_tops(h, &tops);
    h.equipment_notes = tops.notes(|_| true, "make the report again");
}

/// Counts `tops` in the heights `h`.
pub(crate) fn add_tops(h: &mut Heights, tops: &Tops) {
    for row in &mut h.rows {
        if let Some((top, piece)) = tops.above(&row.id) {
            row.top = top;
            row.height = top - foot(row.position, row.ground);
            row.highest = piece.map(str::to_owned);
            row.above = h.limit.map(|l| row.height > l);
        }
    }
    h.equipped = tops.equipped.len();
}

/// The heights of the structures of `line` whose ids are in `ids` (none:
/// every structure), flagged above `limit` (m; none: not checked).
///
/// Expected cost: linear in the structures' points and members, and one
/// ground lookup per structure.
pub fn heights(
    line: &Line,
    ids: Option<&[String]>,
    ground: Option<Ground<'_>>,
    limit: Option<f64>,
    limit_source: &str,
) -> Heights {
    let wanted: Option<std::collections::HashSet<&str>> =
        ids.map(|v| v.iter().map(String::as_str).collect());
    let rows = line
        .structures
        .iter()
        .filter(|s| wanted.as_ref().is_none_or(|w| w.contains(s.id.as_str())))
        .map(|s| {
            let g = ground.and_then(|g| g.at(s.position));
            let top = top_of(s);
            let height = top - foot(s.position, g);
            HeightRow {
                id: s.id.clone(),
                structure_type: s.structure_type.clone().unwrap_or_default(),
                extension: s.extension.clone().unwrap_or_default(),
                position: s.position,
                ground: g,
                top,
                highest: None,
                height,
                above: limit.map(|l| height > l),
            }
        })
        .collect();
    Heights {
        crs: line.crs.clone(),
        ground: ground.map(|g| g.words.to_owned()),
        limit,
        limit_source: limit_source.to_owned(),
        limits_not_read: Vec::new(),
        rows,
        wires: Vec::new(),
        wire_case: None,
        wires_without_ground: 0,
        wires_not_solved: Vec::new(),
        solve_notes: Vec::new(),
        equipped: 0,
        equipment_notes: Vec::new(),
    }
}

/// How the heights are defined (said in every report).
pub fn definitions(h: &Heights) -> Vec<String> {
    vec![
        format!(
            "Top: the highest point modelled of the structure — its points, the points of its \
             members or its pole and its wire points, as drawn (no deflection).{}",
            match h.equipped {
                0 => String::new(),
                n => format!(
                    " The boxes of the equipment fixed to {n} of the structures count too; where \
                     one is the highest, it is named."
                ),
            }
        ),
        match &h.ground {
            Some(g) => format!(
                "Height: the top above the lower of the structure's base and the ground under \
                 its centre ({g}; empty: no ground there, the base taken)."
            ),
            None => "Height: the top above the structure's base (no ground loaded).".into(),
        },
        match h.limit {
            Some(l) => format!(
                "Limit: {} m above the ground ({}); a structure{} higher is flagged.",
                fmt(l, 2),
                h.limit_source,
                if h.wire_case.is_some() {
                    " or a wire"
                } else {
                    ""
                }
            ),
            None if !h.limits_not_read.is_empty() => "Limit: NOT CHECKED — none known: rule files \
                                                       that could give one do not read."
                .into(),
            None => "Limit: none given — the heights are not checked against any limit (an \
                     aviation height limit is typed, given with --height-limit or in a rule \
                     file's [aviation] table by the user or a design code's preset, never \
                     assumed)."
                .into(),
        },
    ]
    .into_iter()
    .chain(h.wire_case.as_ref().map(|case| {
        format!(
            "Wires: each span's wire at its highest above the ground under it, in the weather \
             case {case} (each section in its own state), sampled at every crossing of the \
             ground's triangles along the wire's polyline (on or above the wire: never less \
             than its height){}.",
            if h.wires_without_ground > 0 {
                format!(
                    "; {} span(s) without ground under them left out",
                    h.wires_without_ground
                )
            } else {
                String::new()
            }
        )
    }))
    .chain(h.solve_notes.iter().filter(|n| !crate::warns(n)).cloned())
    .collect()
}

/// What is not on the safe side in the heights.
pub fn not_safe(h: &Heights) -> Vec<String> {
    let wires = match &h.wire_case {
        Some(case) => format!(
            "NOT ON THE SAFE SIDE — the wires in one weather case. Left out: the other weather \
             cases and states. Why it can be unsafe: in a colder case, or with a section in an \
             earlier state (initial rather than after creep), a wire over a valley hangs \
             higher than in {case}. What makes it safe: take the coldest case without wind and \
             ice (the default) and, for the highest wires, the sections in their initial \
             state."
        ),
        None => "NOT ON THE SAFE SIDE — the wires are not in it. Left out: the spans' wires \
                 (no weather case or no ground given). Why it can be unsafe: a span over a \
                 valley can stand higher above the ground than the structures at its ends, \
                 and a marking limit may concern the wires too. What makes it safe: make the \
                 report with a weather case and the ground (the wires' height above the \
                 ground is then in it), or read it in the profile (Plans & sheets › Profile \
                 sheets) where the ground falls away under a span."
            .into(),
    };
    let not_read = (!h.limits_not_read.is_empty()).then(|| {
        format!(
            "NOT CHECKED — the aviation limit of rule files that do not read: {}. Left out: the \
             limit such a file gives. Why it can be unsafe: {}. What makes it safe: correct the \
             file, or type the limit.",
            h.limits_not_read.join("; "),
            match h.limit {
                Some(l) => format!(
                    "it can be lower than the {} m checked here, and what stands between the two \
                     is not flagged",
                    fmt(l, 2)
                ),
                None => "nothing is checked, and nothing flagged".to_owned(),
            }
        )
    });
    let mut out: Vec<String> = not_read.into_iter().collect();
    out.extend(crate::summary::not_solved_words(
        &h.wires_not_solved,
        h.wire_case.as_deref().unwrap_or_default(),
        "a wire higher than every one listed, or above the limit, can be among them",
    ));
    out.push(wires);
    out.extend(h.equipment_notes.iter().cloned());
    out.extend(h.solve_notes.iter().filter(|n| crate::warns(n)).cloned());
    out.push(
        "NOT ON THE SAFE SIDE — what is not modelled. Left out: fittings, lightning rods, \
         antennas and lights not modelled as points, members or equipment. Why it can be \
         unsafe: they stand above the highest point modelled. What makes it safe: add the \
         highest fitting's height to a structure close to the limit, or model it (OHL-Structure, \
         Loads › Equipment…)."
            .into(),
    );
    if h.ground.is_some() {
        out.push(
            "NOT ON THE SAFE SIDE — the ground under the centre only. Left out: the ground \
             under the structure's feet and around it. Why it can be unsafe: on a slope the \
             ground beside the structure lies lower than under its centre, and a height taken \
             from there is larger. What makes it safe: for a structure close to the limit on \
             sloping ground, take the height from the lowest ground at its feet."
                .into(),
        );
    }
    out
}

/// The heights as one printable document.
pub fn document(h: &Heights, title: &str, date: &str) -> Document {
    let mut d = Document::new("Structure heights", title, date);
    d.h2("What it holds");
    crate::head(&mut d, judged(h), verdict(h), &not_safe(h));
    d.list(definitions(h));
    d.h2("Structures");
    d.table(table(h));
    if h.wire_case.is_some() {
        d.h2("Wires");
        d.table(wires_table(h));
    }
    d
}

/// What it holds, in one line, with how many notes below are not on the
/// safe side.
pub fn verdict(h: &Heights) -> String {
    crate::head_line(&in_words(h), &not_safe(h))
}

/// What it holds, without its notes.
fn in_words(h: &Heights) -> String {
    let wires = |l: Option<f64>| {
        if h.wire_case.is_none() {
            return String::new();
        }
        match l {
            Some(_) => format!("; {} of {} spans' wires", h.wires_above(), h.wires.len()),
            None => format!("; {} spans' wires", h.wires.len()),
        }
    };
    let not_read = match h.limits_not_read.len() {
        0 => String::new(),
        n => format!(" NOT CHECKED: the limits of {n} rule file(s) that do not read."),
    };
    let not_solved = match h.wires_not_solved.len() {
        0 => String::new(),
        n => format!(" NOT CHECKED: the wires of {n} section(s) that did not solve."),
    };
    match h.limit {
        Some(l) => format!(
            "{} of {} structures{} above {} m.{not_read}{not_solved}",
            h.above(),
            h.rows.len(),
            wires(Some(l)),
            fmt(l, 2)
        ),
        None if !not_read.is_empty() => {
            format!(
                "{} structures{}.{not_read}{not_solved}",
                h.rows.len(),
                wires(None)
            )
        }
        None => format!(
            "{} structures{}; no limit given: not checked.{not_solved}",
            h.rows.len(),
            wires(None)
        ),
    }
}

/// How it is judged: it holds only with a limit against which every
/// structure and every span's wire was compared.
pub fn judged(h: &Heights) -> Judgement {
    let all = h.limit.is_some()
        && h.limits_not_read.is_empty()
        && h.rows.iter().all(|r| r.above.is_some())
        && h.wire_case.is_some()
        && h.wires_without_ground == 0
        && h.wires_not_solved.is_empty()
        && !(h.solve_notes.iter().chain(&h.equipment_notes)).any(|n| ohl_document::is_open(n));
    match (h.above() + h.wires_above() > 0, all) {
        (true, _) => Judgement::Over,
        (false, true) => Judgement::Holds,
        (false, false) => Judgement::NotAllChecked,
    }
}

/// The wires' table (those above the limit flagged).
pub fn wires_table(h: &Heights) -> Table {
    let mut t = Table::new(vec![
        Column::text("Section"),
        Column::num("Span"),
        Column::text("From"),
        Column::text("To"),
        Column::text("Circuit"),
        Column::text("Phase"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Wire z (m)"),
        Column::num("Ground (m)"),
        Column::num("Height (m)"),
        Column::text("Above the limit"),
    ])
    .saying();
    for r in &h.wires {
        t.row_flagged(
            vec![
                r.section.clone(),
                (r.span + 1).to_string(),
                r.from.clone(),
                r.to.clone(),
                r.circuit.clone(),
                r.phase.clone(),
                fmt(r.point[0], 3),
                fmt(r.point[1], 3),
                fmt(r.point[2], 2),
                fmt(r.ground, 2),
                shown(r.height, h.limit, 2),
                flag_words(r.above).into(),
            ],
            // (Without a limit there is nothing to check.)
            Flag::of(
                r.above == Some(true),
                h.limit.is_some() && r.above.is_none(),
            ),
        );
    }
    t
}

/// Whether a piece of equipment is a structure's highest point: then the
/// tables have a column with its name.
pub fn names_the_highest(h: &Heights) -> bool {
    h.rows.iter().any(|r| r.highest.is_some())
}

/// The heights' table (rows above the limit flagged).
pub fn table(h: &Heights) -> Table {
    let named = names_the_highest(h);
    let mut columns = vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::text("Extension"),
        Column::num("X (m)"),
        Column::num("Y (m)"),
        Column::num("Base z (m)"),
        Column::num("Ground (m)"),
        Column::num("Top z (m)"),
        Column::num("Height (m)"),
        Column::text("Above the limit"),
    ];
    if named {
        columns.insert(8, Column::text("Highest part"));
    }
    let mut t = Table::new(columns).saying();
    for r in &h.rows {
        let mut cells = vec![
            r.id.clone(),
            r.structure_type.clone(),
            r.extension.clone(),
            fmt(r.position[0], 3),
            fmt(r.position[1], 3),
            fmt(r.position[2], 2),
            opt(r.ground, 2),
            fmt(r.top, 2),
            shown(r.height, h.limit, 2),
            flag_words(r.above).into(),
        ];
        if named {
            let part = r.highest.clone().unwrap_or_else(|| "structure".into());
            cells.insert(8, part);
        }
        t.row_flagged(
            cells,
            // (Without a limit there is nothing to check.)
            Flag::of(
                r.above == Some(true),
                h.limit.is_some() && r.above.is_none(),
            ),
        );
    }
    t
}

/// A row's flag in words.
pub fn flag_words(above: Option<bool>) -> &'static str {
    match above {
        Some(true) => "above",
        Some(false) => "no",
        None => "unchecked",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, survey};
    use ohl_structures::LibraryItem as _;

    /// Equipment on a structure, by hand: its base at 505 m, the type raised
    /// by 3 m; a box 2 m high about 60 m (its top at 505 + 3 + 61 = 569 m)
    /// is the highest point, one at 5 m is not.
    #[test]
    fn equipment_counts_in_the_highest_point() {
        let types = |pieces: &str| {
            let text = format!(
                "format = \"ohl-structure\"\nversion = 44\nid = \"T\"\nname = \"t\"\n\
                 kind = \"lattice\"\n[[node]]\nid = \"J\"\npoint = [\"0 m\", \"0 m\", \"15 m\"]\n\
                 [[extension]]\nname = \"+3\"\ndz = \"3 m\"\n{pieces}"
            );
            let path = std::path::PathBuf::from("t.ohls");
            let mut types = StructureLibrary::default();
            let t = ohl_structures::StructureType::parse(&path, &text).unwrap();
            types.insert(&path, t).unwrap();
            types
        };
        let (mut line, _, _) = example();
        let s = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        assert_eq!(s.position[2], 505.0);
        s.structure_type = Some("T".into());
        s.extension = Some("+3".into());
        let made = |pieces: &str, limit: f64| {
            let mut h = heights(&line, None, None, Some(limit), "given");
            let before = h.clone();
            add_types(&mut h, &line, &types(pieces));
            (before, h)
        };
        let row = |h: &Heights| h.rows.iter().find(|r| r.id == "T2").unwrap().clone();
        let box_at = |z: f64| {
            format!(
                "[[equipment]]\nlabel = \"Antenna\"\nat = [\"0 m\", \"0 m\", \"{z} m\"]\n\
                 size = [\"1 m\", \"1 m\", \"2 m\"]\n"
            )
        };
        // None: nothing changes, not a word.
        let (before, h) = made("", 63.0);
        assert_eq!(before, h);
        // The highest: flagged, named; the others as before.
        let (before, h) = made(&box_at(60.0), 63.0);
        let r = row(&h);
        assert!(
            (r.top - 569.0).abs() < 1e-9 && (r.height - 64.0).abs() < 1e-9,
            "{r:?}"
        );
        assert_eq!((row(&before).above, r.above), (Some(false), Some(true)));
        assert_eq!(r.highest.as_deref(), Some("equipment Antenna"));
        assert_eq!((h.above(), judged(&h)), (1, Judgement::Over));
        assert!(h.equipment_notes.is_empty() && definitions(&h)[0].contains("fixed to 1 of"));
        let t = table(&h);
        assert_eq!(t.columns.len(), table(&before).columns.len() + 1);
        let parts: Vec<&str> = t.rows.iter().map(|r| r.0[8].as_str()).collect();
        assert_eq!(
            parts.iter().filter(|p| **p == "structure").count(),
            parts.len() - 1
        );
        let layer = &crate::gis::heights_layers(&h)[0].layer;
        assert_eq!(layer.columns.last().unwrap().0, "highest");
        // Lower than the structure: its own top stays, no column.
        let (before, h) = made(&box_at(5.0), 63.0);
        assert_eq!(row(&before), row(&h));
        assert_eq!(table(&before), table(&h));
        // Without a size: to its middle, said.
        let bare = "[[equipment]]\nlabel = \"Rod\"\nat = [\"0 m\", \"0 m\", \"60 m\"]\n";
        let (_, h) = made(bare, 1000.0);
        assert!((row(&h).top - 568.0).abs() < 1e-9);
        let said = not_safe(&h).join("\n");
        assert!(
            said.contains("without a size, on 1 structure(s): T2 (Rod)."),
            "{said}"
        );
        // At a joint of a separate model: not in it, never a pass.
        let lost = "[[equipment]]\njoint = \"K\"\nsize = [\"1 m\", \"1 m\", \"2 m\"]\n";
        let (before, h) = made(lost, 1000.0);
        assert_eq!(row(&before), row(&h));
        assert!(h.equipment_notes[0].starts_with("NOT CHECKED, NOT ON THE SAFE SIDE: equipment"));
        assert!(h.equipment_notes[0].contains("T2 (equipment 1)"));
        assert_eq!(judged(&h), Judgement::NotAllChecked);
    }

    #[test]
    fn the_heights_are_flagged_above_a_given_limit_only() {
        let (line, _, _) = example();
        let terrain = survey();
        let ground = Ground {
            terrain: &terrain,
            words: "survey",
        };
        let none = heights(&line, None, Some(ground), None, "");
        assert_eq!(none.rows.len(), line.structures.len());
        assert!(none.rows.iter().all(|r| r.above.is_none()));
        assert_eq!(
            table(&none)
                .rows
                .iter()
                .filter(|r| r.1 == Flag::Beyond)
                .count(),
            0
        );
        let words = definitions(&none).join(" ");
        assert!(words.contains("none given"), "{words}");
        // Each top the highest point modelled, the height above the lower
        // of base and ground.
        for (r, s) in none.rows.iter().zip(&line.structures) {
            let g = terrain.height(s.position[0], s.position[1]);
            let foot = g.map_or(s.position[2], |g| g.min(s.position[2]));
            assert_eq!(r.height, r.top - foot);
            assert!(r.top >= s.position[2]);
            assert!(s.points.iter().all(|p| p.position[2] <= r.top));
        }
        // A limit between the lowest and the highest: some flagged.
        let mut hs: Vec<f64> = none.rows.iter().map(|r| r.height).collect();
        hs.sort_by(f64::total_cmp);
        let limit = (hs[0] + hs[hs.len() - 1]) / 2.0;
        let some = heights(&line, None, Some(ground), Some(limit), "given");
        let above = some.above();
        assert!(above > 0 && above < some.rows.len());
        assert_eq!(
            table(&some)
                .rows
                .iter()
                .filter(|r| r.1 == Flag::Beyond)
                .count(),
            above
        );
        // A limit 0.4 mm under the highest: its row shows that it is above;
        // one at it has no row above.
        let highest = hs[hs.len() - 1];
        for (less, above) in [(0.0004, 1), (0.0, 0)] {
            let limit = highest - less;
            let h = heights(&line, None, Some(ground), Some(limit), "given");
            let t = table(&h);
            let read = |r: &(Vec<String>, Flag)| r.0[8].parse::<f64>().unwrap() > limit;
            let over: Vec<_> = t.rows.iter().filter(|r| r.1 == Flag::Beyond).collect();
            assert!(over.len() >= above && over.iter().all(|r| read(r)), "{t:?}");
            assert_eq!(over.is_empty(), above == 0);
            let held = t
                .rows
                .iter()
                .zip(&h.rows)
                .filter(|(r, _)| r.1 != Flag::Beyond);
            for (r, h) in held {
                assert_eq!(r.0[8], fmt(h.height, 2));
            }
        }
        let html = document(&some, "Example", "2026-12-12").html();
        assert!(html.contains("tr class=\"flag\""));
        assert!(html.contains("NOT ON THE SAFE SIDE — the wires are not in it"));
        // Only the structures asked.
        let one = heights(&line, Some(&["T1".to_owned()]), None, None, "");
        assert_eq!(one.rows.len(), 1);
    }

    /// A rule file that does not read may hold a lower limit than the one
    /// found, or the only one: said, never taken for none.
    #[test]
    fn a_limit_that_could_not_be_read_is_said() {
        let (line, ..) = example();
        for limit in [None, Some(1000.0)] {
            let mut h = heights(&line, None, None, limit, "given");
            assert!(!verdict(&h).contains("NOT CHECKED"));
            h.limits_not_read = vec!["Clearance rules (x.ohlr): not TOML".into()];
            assert!(verdict(&h).contains("NOT CHECKED"), "{}", verdict(&h));
            assert!(not_safe(&h)[0].contains("x.ohlr"));
            let html = document(&h, "Example", "2026-12-24").html();
            assert!(html.contains("NOT CHECKED"));
            assert!(!html.contains("none given"));
            assert_eq!(html.contains("lower than the 1000"), limit.is_some());
        }
    }

    /// A section not solved is not in the wires' table: named with why,
    /// never "nothing above the limit".
    #[test]
    fn a_section_not_solved_is_never_below_the_limit() {
        let (line, library, cases) = example();
        let terrain = survey();
        let ground = Ground {
            terrain: &terrain,
            words: "survey",
        };
        let case = &cases[highest_wire_case(&cases).unwrap()];
        let mut shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, case)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        shapes.retain(|s| s.section != "S1");
        let failed = [("S1".to_owned(), "no balance".to_owned())];
        let solved = CaseShapes {
            case,
            shapes: &shapes,
            failed: &failed,
        };
        let made = |only: Option<&[String]>| {
            let mut h = heights(&line, None, Some(ground), Some(1000.0), "given");
            add_wires(&mut h, &line, solved, only, ground, 2);
            h.wires_without_ground = 0;
            h
        };
        let h = made(None);
        assert_eq!(h.above() + h.wires_above(), 0);
        assert_eq!(judged(&h), Judgement::NotAllChecked);
        assert!(verdict(&h).contains("NOT CHECKED: the wires of 1 section(s)"));
        let words = &not_safe(&h)[0];
        assert!(
            words.starts_with("NOT CHECKED, NOT ON THE SAFE SIDE")
                && words.contains("S1: no balance"),
            "{words}"
        );
        // Not asked for: not missed.
        let other = made(Some(&["S2".to_owned()]));
        assert!(other.wires_not_solved.is_empty());
        assert_eq!(judged(&other), Judgement::Holds);
    }

    /// The wires' highest above the ground (part 2, question c): every
    /// span with ground under it, each at least the height of the wire's
    /// low point above the ground there and of every polyline point above
    /// the ground under it; the case where the wires hang highest the
    /// coldest still one; the NOT ON THE SAFE SIDE note of the wires
    /// narrowed to the one weather case.
    #[test]
    fn the_wires_height_above_the_ground() {
        let (line, library, cases) = example();
        let terrain = survey();
        let ground = Ground {
            terrain: &terrain,
            words: "survey",
        };
        let k = highest_wire_case(&cases).unwrap();
        let coldest = cases
            .iter()
            .filter(|c| c.wind_pressure.si() == 0.0 && c.ice_thickness.si() == 0.0)
            .map(|c| c.temperature.kelvin())
            .fold(f64::INFINITY, f64::min);
        assert_eq!(cases[k].temperature.kelvin(), coldest);
        let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &cases[k])
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let mut h = heights(&line, None, Some(ground), Some(20.0), "given");
        let solved = |shapes| CaseShapes {
            case: &cases[k],
            shapes,
            failed: &[],
        };
        add_wires(&mut h, &line, solved(&shapes), None, ground, 2);
        assert!(h.wires_not_solved.is_empty());
        let spans: usize = shapes.iter().map(|s| s.spans.len()).sum();
        assert_eq!(h.wires.len() + h.wires_without_ground, spans);
        assert!(!h.wires.is_empty());
        for r in &h.wires {
            let s = shapes.iter().find(|s| s.section == r.section).unwrap();
            for p in &s.spans[r.span].points {
                if let Some(g) = terrain.height(p[0], p[1]) {
                    assert!(r.height >= p[2] - g - 1e-9, "{} {}", r.section, r.span);
                }
            }
            assert!((r.point[2] - r.ground - r.height).abs() < 1e-9);
            assert_eq!(r.above, Some(r.height > 20.0));
        }
        let words = not_safe(&h).join(" ");
        assert!(words.contains("the wires in one weather case"), "{words}");
        // What the solve leaves out, in the words of a wire that hangs
        // higher: under the head line; of the sections asked only.
        assert!(words.contains("a margin on the limit"), "{words}");
        assert!(words.contains("STRINGS WITHOUT A WIND AREA"), "{words}");
        assert!(!words.contains("clearance below"), "{words}");
        let mut one = heights(&line, None, Some(ground), None, "");
        let only = ["S2".to_owned()];
        add_wires(&mut one, &line, solved(&shapes), Some(&only), ground, 2);
        let strings = |h: &Heights| {
            (h.solve_notes.iter())
                .find(|n| n.starts_with("STRINGS WITHOUT A WIND AREA"))
                .cloned()
                .unwrap()
        };
        assert!(strings(&h).contains("T7 S1") || strings(&h).contains("more"));
        assert!(!strings(&one).contains("T6 ") && !strings(&one).contains("T7 "));
        assert!(!words.contains("the wires are not in it"));
        let html = document(&h, "Example", "2026-12-12").html();
        assert!(html.contains("<h2>Wires</h2>"));
        assert!(verdict(&h).contains("spans' wires"));
        // The aviation limit of rule files: the lowest, said where from.
        use ohl_clearance::rules::Aviation;
        let files = vec![
            ("a.ohlr".to_owned(), Aviation::default()),
            (
                "b.ohlr".to_owned(),
                Aviation {
                    height_limit: Some(60.0),
                    source: "rule 1".into(),
                },
            ),
            (
                "c.ohlr".to_owned(),
                Aviation {
                    height_limit: Some(45.0),
                    source: String::new(),
                },
            ),
        ];
        let (l, words) = aviation_limit(&files).unwrap();
        assert_eq!(l, 45.0);
        assert!(
            words.contains("c.ohlr") && words.contains("lowest of 2"),
            "{words}"
        );
        assert_eq!(aviation_limit(&files[..1]), None);
    }
}
