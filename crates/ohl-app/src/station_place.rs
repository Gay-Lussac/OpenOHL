// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Place by station (roadmap O27.1; decided 2026-12-08: "first the station
//! window with the 3D view snapping to the alignment"): a structure placed
//! by station and offset on an alignment. The tool held, the 3D view
//! snaps the cursor to the alignment and says the station and offset under
//! it; a click opens the window there. What the window would place is
//! drawn where it goes before it is placed ([`StationWindow::ghost`]).
//!
//! Stations are typed as shown along the alignment (its start station and
//! station equations, [`crate::stations`]); what is computed is the
//! distance from its first point, in plan, as the line keeps it
//! ([`ohl_line::route::project`]). The offset is horizontal, positive to
//! the right looking ahead.

use eframe::egui;
use ohl_line::route::{self, AlignmentView, NEAR_ALIGNMENT};
use ohl_line::{Line, Structure};
use ohl_session::{Command, Kind};

use crate::model::Model;
use crate::span_join;
use crate::tools::Tool;

/// A station within this of an alignment point's, with no offset, is the
/// point itself: the structure stands on it, tied to it when it is free,
/// m.
pub const ON_POINT: f64 = 0.05;
/// An offset smaller than this is none (on the alignment), m.
const NO_OFFSET: f64 = 0.005;
/// A place this close in plan to a structure standing there is taken, m:
/// nothing is placed on it.
pub const SAME_PLACE: f64 = 1.0;
/// The cursor goes to an alignment point within this of it along the
/// alignment, m.
pub const CURSOR_TO_POINT: f64 = 2.0;
/// The cursor snaps to the stations every so many metres by default.
pub const DEFAULT_STEP: f64 = 1.0;
/// Outlines drawn before Place: at most so many points in all (the places
/// past them drawn as points).
const GHOST_POINTS: usize = 100_000;
/// More copies than this at once are asked first (a tick in the window).
pub const ASK_ABOVE: usize = 200;
/// At most so many copies at once (more: in parts).
pub const MOST: usize = 5_000;
/// The spacing of copies by default, m.
pub const DEFAULT_EVERY: f64 = 300.0;

/// What the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A new structure at the station.
    New,
    /// The structure chosen moved to the station.
    Move,
    /// Copies of the structure chosen: at a station, or every so many
    /// metres from one station to another.
    Copy,
}

/// Where the copies go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copies {
    /// One copy at the station and offset.
    One,
    /// Copies every so many metres from one station to another.
    Every,
}

/// Where the window places: the places, in station order, and the
/// stations left out (a structure standing there).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// The places.
    pub places: Vec<Place>,
    /// Stations left out (distance along the alignment) and the structure
    /// standing there.
    pub left_out: Vec<(f64, String)>,
}

/// How the structure is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Ahead along the alignment; at an alignment point its cross-arms on
    /// the bisector of the line angle.
    Along,
    /// Its right (the cross-arms) at the angle typed, counter-clockwise
    /// from east.
    Given,
    /// As the structure chosen stands (Move, Copy).
    Kept,
}

/// The Place by station window.
#[derive(Debug, Clone, PartialEq)]
pub struct StationWindow {
    /// What it does.
    pub mode: Mode,
    /// The structure moved or copied (chosen by a click on it).
    pub structure: Option<String>,
    /// The alignment the station is on.
    pub alignment: String,
    /// The station, as the distance from the alignment's first point
    /// (what is kept; shown with its stationing), m.
    pub station: f64,
    /// Why the station typed was refused (a gap of the equations).
    pub station_error: Option<String>,
    /// Horizontal, right of the alignment looking ahead positive, m.
    pub offset: f64,
    /// How it is turned.
    pub turn: Turn,
    /// [`Turn::Given`]: the direction of its right, degrees
    /// counter-clockwise from east.
    pub angle_deg: f64,
    /// A new structure's id.
    pub id: String,
    /// A new structure's type (none: without a type).
    pub structure_type: Option<String>,
    /// A new structure's extension of its type.
    pub extension: Option<String>,
    /// The cursor snaps to the stations every so many metres.
    pub step: f64,
    /// Why the last Place was refused (the window stays open).
    pub refused: Option<String>,
    /// Copy: at a station, or every so many metres.
    pub copies: Copies,
    /// Copies every: the first station (distance along), m.
    pub from: f64,
    /// Why the first station typed was refused.
    pub from_error: Option<String>,
    /// Copies every: the last station (distance along), m.
    pub to: f64,
    /// Why the last station typed was refused.
    pub to_error: Option<String>,
    /// Copies every so many metres along the alignment.
    pub every: f64,
    /// More than [`ASK_ABOVE`] copies placed all the same (ticked).
    pub many: bool,
    /// Join the wires of a strung span it is put into (O27.2; on by
    /// default).
    pub join: bool,
    /// The weather case shown (a clipped section joined goes back to the
    /// blocks at its tension solved there, as String wire does).
    pub case: usize,
}

/// What Place would join (O27.2): where each place falls, the structure
/// put there, the commands and words of the joins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Joining {
    /// Per place: the id of the structure put there and where it falls.
    pub falls: Vec<(String, span_join::Fall)>,
    /// The joins (none with Join the wires off).
    pub joins: span_join::Joins,
    /// Why the joins cannot be made (Place refused while Join the wires
    /// is on).
    pub error: Option<String>,
    /// Moving a structure strung already: its sections (it stays in them).
    pub strung: Vec<String>,
}

impl Joining {
    /// Whether a place falls in a strung span.
    pub fn in_span(&self) -> bool {
        self.falls.iter().any(|(_, f)| f.inside)
    }
}

/// One place a structure goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The distance along the alignment from its first point, m.
    pub station: f64,
    /// Right of the alignment, m.
    pub offset: f64,
    /// Its base: on the ground where there is ground, else at the
    /// alignment's height there.
    pub position: [f64; 3],
    /// Whether the base is on the ground.
    pub on_ground: bool,
    /// Its orientation (local x), degrees counter-clockwise from east.
    pub orientation_deg: f64,
    /// On an alignment point: its id, its index on the alignment and the
    /// structure tied to it.
    pub point: Option<(String, usize, Option<String>)>,
    /// At an angle point of the alignment (its cross-arms on the
    /// bisector when turned along it).
    pub angle_point: bool,
}

/// The station and offset under the cursor, snapped to the alignment.
#[derive(Debug, Clone, PartialEq)]
pub struct Hover {
    /// The alignment.
    pub alignment: String,
    /// The distance along it, m.
    pub station: f64,
    /// Right of it, m.
    pub offset: f64,
    /// The point snapped to (its base: on the ground where known).
    pub at: [f64; 3],
    /// Station and offset in words, shown under the cursor.
    pub text: String,
}

/// The stations of an alignment's points along it (distance from its
/// first point, plan).
fn point_stations(view: &AlignmentView) -> Vec<f64> {
    let mut out = Vec::with_capacity(view.alignment.len());
    let mut s = 0.0;
    for (k, p) in view.alignment.iter().enumerate() {
        if k > 0 {
            let q = view.alignment[k - 1].position;
            s += (p.position[0] - q[0]).hypot(p.position[1] - q[1]);
        }
        out.push(s);
    }
    out
}

/// The alignment's height at `station` (between its points' heights).
fn alignment_z(view: &AlignmentView, station: f64) -> f64 {
    let at = point_stations(view);
    let z = |k: usize| view.alignment[k].position[2];
    match at.iter().position(|s| *s >= station) {
        Some(0) => z(0),
        Some(k) => {
            let (a, b) = (at[k - 1], at[k]);
            let t = if b > a { (station - a) / (b - a) } else { 1.0 };
            z(k - 1) + t * (z(k) - z(k - 1))
        }
        None => view.alignment.last().map_or(0.0, |p| p.position[2]),
    }
}

/// The orientation (local x: right of ahead) of a structure turned along
/// the alignment at `station`, and whether it is at an angle point.
fn along(view: &AlignmentView, station: f64) -> Option<(f64, bool)> {
    let (ahead, angle) = route::direction_at(&route::positions(&view.alignment), station)?;
    let right = [ahead[1], -ahead[0]];
    Some((right[1].atan2(right[0]).to_degrees(), angle))
}

/// Where a structure goes at `station` and `offset` on `view`, turned by
/// `turn` (`angle`: the angle typed, or kept): the station kept within the
/// alignment; at an alignment point (within [`ON_POINT`], no offset) on
/// the point itself.
pub fn place_at(
    model: &Model,
    view: &AlignmentView,
    station: f64,
    offset: f64,
    turn: Turn,
    angle: f64,
) -> Place {
    let ground = |x: f64, y: f64| model.ground_at(x, y);
    place_on(&ground, view, station, offset, turn, angle)
}

/// [`place_at`] on the ground of height `ground_at`.
fn place_on(
    ground_at: &dyn Fn(f64, f64) -> Option<f64>,
    view: &AlignmentView,
    station: f64,
    offset: f64,
    turn: Turn,
    angle: f64,
) -> Place {
    let centre = route::positions(&view.alignment);
    let length = route::plan_length(&centre);
    let mut station = station.clamp(0.0, length.max(0.0));
    let at = point_stations(view);
    let point = (offset.abs() < NO_OFFSET)
        .then(|| {
            at.iter()
                .enumerate()
                .map(|(k, s)| ((s - station).abs(), k))
                .filter(|(d, _)| *d <= ON_POINT)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, k)| k)
        })
        .flatten();
    let (xy, point) = match point {
        Some(k) => {
            station = at[k];
            let p = &view.alignment[k];
            (
                [p.position[0], p.position[1]],
                Some((p.id.clone(), k, p.structure.clone())),
            )
        }
        None => (route::point_at(&centre, station, offset), None),
    };
    let ground = ground_at(xy[0], xy[1]);
    let z = ground.unwrap_or_else(|| alignment_z(view, station));
    let (along_deg, angle_point) = along(view, station).unwrap_or((0.0, false));
    Place {
        station,
        offset: if point.is_some() { 0.0 } else { offset },
        position: [xy[0], xy[1], z],
        on_ground: ground.is_some(),
        orientation_deg: match turn {
            Turn::Along => along_deg,
            Turn::Given | Turn::Kept => angle,
        },
        point,
        angle_point,
    }
}

/// The station and offset of plan point `at` on `view`, snapped: the
/// station to every `step` m as shown (to an alignment point within
/// [`CURSOR_TO_POINT`]); within [`NEAR_ALIGNMENT`] of the alignment onto
/// it, farther the offset to every `step` m too.
pub fn snap(model: &Model, view: &AlignmentView, at: [f64; 3], step: f64) -> Hover {
    snap_on(&|x, y| model.ground_at(x, y), view, at, step)
}

/// [`snap`] for what follows the pointer: on the ground there, no piece of
/// it made (not there: at the alignment's height, for drawing only).
pub fn snap_there(model: &Model, view: &AlignmentView, at: [f64; 3], step: f64) -> Hover {
    let ground = |x: f64, y: f64| model.ground.as_ref().and_then(|g| g.height_there(x, y).0);
    snap_on(&ground, view, at, step)
}

fn snap_on(
    ground_at: &dyn Fn(f64, f64) -> Option<f64>,
    view: &AlignmentView,
    at: [f64; 3],
    step: f64,
) -> Hover {
    let centre = route::positions(&view.alignment);
    let length = route::plan_length(&centre);
    let st = &view.stationing;
    let (s, o) = route::project(&centre, at);
    let step = step.max(0.01);
    let offset = if o.abs() <= NEAR_ALIGNMENT {
        0.0
    } else {
        (o / step).round() * step
    };
    let mut station = crate::stations::dragged(st, (st.shown(s) / step).round() * step, length);
    if offset == 0.0
        && let Some(p) = point_stations(view)
            .into_iter()
            .filter(|p| (p - s).abs() <= CURSOR_TO_POINT)
            .min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs()))
    {
        station = p;
    }
    let place = place_on(ground_at, view, station, offset, Turn::Along, 0.0);
    let mut text = format!(
        "{} st. {} · {}",
        view.id,
        crate::stations::text(st, place.station),
        offset_text(place.offset)
    );
    if let Some((id, _, _)) = &place.point {
        text.push_str(&format!(" · point {id}"));
    }
    Hover {
        alignment: view.id.clone(),
        station: place.station,
        offset: place.offset,
        at: place.position,
        text,
    }
}

/// An offset in words: on the alignment, or how far right or left.
pub fn offset_text(offset: f64) -> String {
    if offset.abs() < NO_OFFSET {
        "on the alignment".into()
    } else if offset > 0.0 {
        format!("{:.2} m right", offset)
    } else {
        format!("{:.2} m left", -offset)
    }
}

/// The alignment nearest to plan point `at` (its whole length, not
/// beyond its ends), of those with a length.
pub fn nearest(views: &[AlignmentView], at: [f64; 3]) -> Option<&AlignmentView> {
    views
        .iter()
        .filter(|v| v.alignment.len() > 1)
        .map(|v| {
            let centre = route::positions(&v.alignment);
            let (s, _) = route::project(&centre, at);
            let q = route::point_at(&centre, s, 0.0);
            ((at[0] - q[0]).hypot(at[1] - q[1]), v)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, v)| v)
}

/// The line's structures by cells of [`SAME_PLACE`] in plan: the one
/// standing at a place found without going through all of them (a place
/// per copy on a whole country).
struct Near<'l> {
    line: &'l Line,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl<'l> Near<'l> {
    fn cell(p: [f64; 3]) -> (i64, i64) {
        (
            (p[0] / SAME_PLACE).floor() as i64,
            (p[1] / SAME_PLACE).floor() as i64,
        )
    }

    fn new(line: &'l Line) -> Self {
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for (k, s) in line.structures.iter().enumerate() {
            cells.entry(Self::cell(s.position)).or_default().push(k);
        }
        Self { line, cells }
    }

    /// The structure standing within [`SAME_PLACE`] of plan point `at`,
    /// other than `but`.
    fn standing_at(&self, at: [f64; 3], but: Option<&str>) -> Option<&'l str> {
        let (i, j) = Self::cell(at);
        (i - 1..=i + 1)
            .flat_map(|a| (j - 1..=j + 1).map(move |b| (a, b)))
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .map(|&k| &self.line.structures[k])
            .filter(|s| Some(s.id.as_str()) != but)
            .find(|s| (s.position[0] - at[0]).hypot(s.position[1] - at[1]) < SAME_PLACE)
            .map(|s| s.id.as_str())
    }
}

/// A copy of `original` (as stored) as `id` at `place`: moved there,
/// its own points, strings and wire points turned with it about its base;
/// what was measured or set at its own place left out (soil resistivity,
/// earthing resistance, foot movements, local conditions, the ground it
/// stands on).
pub fn copy_of(original: &Structure, id: &str, place: &Place, routes: Vec<String>) -> Structure {
    let mut c = original.moved_to(place.position);
    let (at, from, to) = (
        place.position,
        original.orientation_deg,
        place.orientation_deg,
    );
    if to != from {
        for p in c.points_mut() {
            *p = ohl_structures::structures::to_global(
                at,
                to,
                ohl_structures::structures::to_local(at, from, *p),
            );
        }
    }
    c.id = id.to_owned();
    c.orientation_deg = to;
    c.routes = routes;
    c.soil_resistivity_ohm_m = None;
    c.earthing_resistance_ohm = None;
    c.foot_movements = None;
    c.foundation = (c.foundation)
        .filter(|f| f.foundation_type.is_some())
        .map(|f| {
            Box::new(crate::stands_on::with_ids(
                &f,
                f.foundation_type.clone(),
                None,
            ))
        });
    c.local = Default::default();
    c
}

/// The routes a structure at `offset` gives itself: none within
/// [`NEAR_ALIGNMENT`] (those of the alignment it stands on), else the
/// alignment's route (it stands beside it).
fn routes_at(view: &AlignmentView, offset: f64) -> Vec<String> {
    if offset.abs() > NEAR_ALIGNMENT {
        vec![view.route.clone()]
    } else {
        Vec::new()
    }
}

/// The command tying alignment point `index` of `alignment` to structure
/// `id` at plan point `at`: the point under it, following it.
fn tie(
    stored: &Line,
    alignment: &str,
    index: usize,
    id: &str,
    at: [f64; 3],
) -> Result<Command, String> {
    let mut p = crate::editors::stored_alignment(stored, alignment)
        .and_then(|a| a.get(index).cloned())
        .ok_or_else(|| format!("alignment {alignment} has no point {}", index + 1))?;
    if let Some(other) = p.structure.as_ref().filter(|o| *o != id) {
        return Err(format!("alignment point {} is under {other} already", p.id));
    }
    p.structure = Some(id.to_owned());
    p.position = [at[0], at[1], p.position[2]];
    Ok(Command::Put {
        kind: Kind::AlignmentPoint,
        id: p.id.clone(),
        value: serde_json::to_value(&p).map_err(|e| e.to_string())?,
        ord: None,
    })
}

/// The ids of `n` copies: the next free after the line's last, in
/// order.
pub fn copy_ids(stored: &Line, n: usize) -> Vec<String> {
    let taken: std::collections::HashSet<&str> =
        stored.structures.iter().map(|s| s.id.as_str()).collect();
    let mut like = stored
        .structures
        .last()
        .map_or("T0".to_owned(), |s| s.id.clone());
    (0..n)
        .map(|_| {
            let mut new = crate::editors::next_id(std::iter::empty(), &like);
            while taken.contains(new.as_str()) {
                new = crate::editors::next_id(std::iter::empty(), &new);
            }
            like.clone_from(&new);
            new
        })
        .collect()
}

/// The rule section `id` goes back to the blocks with when clipped in
/// and its spans change, as String wire does (its condition before
/// clipping, else its tension solved in case `case`).
fn unclipped(model: &Model, case: usize, id: &str) -> ohl_line::Stringing {
    crate::editors::SectionForm::of(model, id).map_or_else(
        || {
            model
                .line
                .sections
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.stringing.clone())
                .unwrap_or(ohl_line::Stringing::Tension {
                    condition: ohl_line::StrungAt::Initial,
                    horizontal_tension: 20_000.0,
                    temperature: ohl_line::DEFAULT_STRINGING_TEMPERATURE,
                })
        },
        |f| f.unclipped(model, case),
    )
}

/// A list of commands as one: a batch when there are more than one.
fn one(mut commands: Vec<Command>) -> Command {
    if commands.len() == 1 {
        commands.remove(0)
    } else {
        Command::Batch { commands }
    }
}

/// Structure `s` as stored, put as a command.
fn put(s: &Structure) -> Result<Command, String> {
    Ok(Command::Put {
        kind: Kind::Structure,
        id: s.id.clone(),
        value: serde_json::to_value(s).map_err(|e| e.to_string())?,
        ord: None,
    })
}

impl StationWindow {
    /// A new structure at `hover` (else at the start of the first
    /// alignment): the type and id as Add structure gives them (the
    /// nearest structure's type, the id after the last one's).
    pub fn new(model: &Model, hover: Option<&Hover>) -> Self {
        let views = model.alignment_views();
        let alignment = hover
            .map(|h| h.alignment.clone())
            .or_else(|| {
                views
                    .iter()
                    .find(|v| v.alignment.len() > 1)
                    .map(|v| v.id.clone())
            })
            .unwrap_or_default();
        let (station, offset) = hover.map_or((0.0, 0.0), |h| (h.station, h.offset));
        let at = hover.map_or([0.0; 3], |h| h.at);
        let form = crate::editors::StructureForm::new_at(model, at);
        Self {
            mode: Mode::New,
            structure: None,
            alignment,
            station,
            station_error: None,
            offset,
            turn: Turn::Along,
            angle_deg: 0.0,
            id: form.id,
            structure_type: form.structure_type,
            extension: None,
            step: DEFAULT_STEP,
            refused: None,
            copies: Copies::One,
            from: 0.0,
            from_error: None,
            to: 0.0,
            to_error: None,
            every: DEFAULT_EVERY,
            many: false,
            join: true,
            case: 0,
        }
    }

    /// Structure `id` moved by station: on the alignment it stands on
    /// (else the nearest), at its own station and offset, turned along
    /// the alignment.
    pub fn of_structure(model: &Model, id: &str) -> Option<Self> {
        let mut w = Self::new(model, None);
        w.pick(model, id)?;
        w.mode = Mode::Move;
        Some(w)
    }

    /// Takes structure `id` (a click on it): the one moved; moving, from
    /// where it stands (its alignment, station and offset, not snapped).
    pub fn pick(&mut self, model: &Model, id: &str) -> Option<()> {
        let s = model.line.structure(id)?;
        self.structure = Some(id.to_owned());
        if self.mode == Mode::New {
            self.mode = Mode::Move;
        }
        if self.mode == Mode::Copy {
            self.copies_after(model);
        }
        if self.mode == Mode::Move {
            let views = model.alignment_views();
            let view = views
                .iter()
                .filter(|v| v.alignment.len() > 1)
                .find(|v| v.structures.iter().any(|x| x == id) && !v.is_away(id))
                .or_else(|| nearest(&views, s.position))?;
            let (station, offset) = route::project(&route::positions(&view.alignment), s.position);
            self.alignment.clone_from(&view.id);
            self.station = station;
            self.offset = offset;
            self.station_error = None;
        }
        Some(())
    }

    /// Copies every: from the station after the structure chosen (one
    /// spacing on) to three spacings farther, within the alignment.
    pub fn copies_after(&mut self, model: &Model) {
        let Some(s) = self
            .structure
            .as_deref()
            .and_then(|id| model.line.structure(id))
        else {
            return;
        };
        let views = model.alignment_views();
        let Some(view) = views
            .iter()
            .filter(|v| v.alignment.len() > 1)
            .find(|v| v.structures.iter().any(|x| x == &s.id) && !v.is_away(&s.id))
            .or_else(|| nearest(&views, s.position))
        else {
            return;
        };
        let centre = route::positions(&view.alignment);
        let length = route::plan_length(&centre);
        let (at, offset) = route::project(&centre, s.position);
        self.alignment.clone_from(&view.id);
        self.offset = if offset.abs() < NO_OFFSET {
            0.0
        } else {
            offset
        };
        let every = self.every.max(1.0);
        self.from = (at + every).min(length);
        self.to = (self.from + 3.0 * every).min(length);
        self.station = self.from;
        self.from_error = None;
        self.to_error = None;
        self.station_error = None;
    }

    /// Takes the station and offset of `hover` (a click in the 3D view);
    /// copies every so many metres: as the last station.
    pub fn take(&mut self, hover: &Hover) {
        self.alignment.clone_from(&hover.alignment);
        self.offset = hover.offset;
        if self.mode == Mode::Copy && self.copies == Copies::Every {
            self.to = hover.station;
            self.to_error = None;
        } else {
            self.station = hover.station;
            self.station_error = None;
        }
    }

    /// Its title.
    pub fn title(&self) -> String {
        match (self.mode, &self.structure) {
            (Mode::Move, Some(id)) => format!("Move {id} by station"),
            (Mode::Copy, Some(id)) => format!("Copies of {id}"),
            _ => "Place by station".into(),
        }
    }

    /// The alignment it is on, from `views`.
    fn view<'v>(&self, views: &'v [AlignmentView]) -> Result<&'v AlignmentView, String> {
        let v = views
            .iter()
            .find(|v| v.id == self.alignment)
            .ok_or_else(|| "choose an alignment".to_owned())?;
        if v.alignment.len() < 2 {
            return Err(format!("alignment {} has no length", v.id));
        }
        Ok(v)
    }

    /// The stations of copies every so many metres (distances along),
    /// from the first to the last typed (either way round).
    pub fn stations(&self) -> Result<Vec<f64>, String> {
        if let Some(e) = self.from_error.as_ref().or(self.to_error.as_ref()) {
            return Err(e.clone());
        }
        if self.every.is_nan() || self.every < 1.0 {
            return Err("copies every 1 m or more".into());
        }
        let (a, b) = (self.from.min(self.to), self.from.max(self.to));
        let n = ((b - a) / self.every + 1e-9).floor();
        if n + 1.0 > MOST as f64 {
            return Err(format!(
                "{} copies: at most {MOST} at once — place them in parts",
                n + 1.0
            ));
        }
        Ok((0..=n as usize)
            .map(|k| a + k as f64 * self.every)
            .collect())
    }

    /// Where it places ([`Plan`]): refused (why) when nothing can be
    /// placed.
    pub fn plan(&self, model: &Model) -> Result<Plan, String> {
        let views = model.alignment_views();
        let view = self.view(&views)?;
        let moved = self.moved(model)?;
        let (turn, angle) = match (self.turn, moved) {
            (Turn::Kept, Some(s)) => (Turn::Given, s.orientation_deg),
            (Turn::Kept, None) => (Turn::Along, 0.0),
            (t, _) => (t, self.angle_deg),
        };
        let stations = if self.mode == Mode::Copy && self.copies == Copies::Every {
            self.stations()?
        } else {
            if let Some(e) = &self.station_error {
                return Err(e.clone());
            }
            vec![self.station]
        };
        // Moving: not in its own way.
        let but = moved
            .filter(|_| self.mode == Mode::Move)
            .map(|s| s.id.as_str());
        let mut plan = Plan::default();
        let near = Near::new(&model.line);
        for at in stations {
            let place = place_at(model, view, at, self.offset, turn, angle);
            match near.standing_at(place.position, but) {
                Some(other) => plan.left_out.push((place.station, other.to_owned())),
                None => plan.places.push(place),
            }
        }
        if plan.places.is_empty() {
            return Err(match plan.left_out.first() {
                Some((_, other)) if plan.left_out.len() == 1 => {
                    format!("{other} stands there (within {SAME_PLACE} m)")
                }
                Some(_) => format!(
                    "a structure stands at each of the {} stations (within {SAME_PLACE} m)",
                    plan.left_out.len()
                ),
                None => "no station between the first and the last".into(),
            });
        }
        Ok(plan)
    }

    /// Whether `plan` can be placed as the window stands (an id, the
    /// copies asked for): why not.
    pub fn ready(&self, model: &Model, plan: &Plan) -> Result<(), String> {
        match self.mode {
            Mode::New => {
                let id = self.id.trim();
                if id.is_empty() {
                    return Err("the structure needs an id".into());
                }
                if model.line.structure(id).is_some() {
                    return Err(format!("structure {id} exists already"));
                }
            }
            Mode::Move => {}
            Mode::Copy => {
                let n = plan.places.len();
                if n > ASK_ABOVE && !self.many {
                    return Err(format!(
                        "{n} copies: tick “Place all {n}” to place more than {ASK_ABOVE} at once"
                    ));
                }
            }
        }
        Ok(())
    }

    /// The structure moved (Move): none for a new one; refused when it is
    /// not chosen or no longer there.
    fn moved<'m>(&self, model: &'m Model) -> Result<Option<&'m Structure>, String> {
        if self.mode == Mode::New {
            return Ok(None);
        }
        let id = self
            .structure
            .as_deref()
            .ok_or("click the structure in the 3D view")?;
        model
            .line
            .structure(id)
            .map(Some)
            .ok_or_else(|| format!("no structure {id}"))
    }

    /// The alignment point the structure moved is tied to: (alignment,
    /// index there, point id).
    fn tied(&self, model: &Model) -> Option<(String, usize, String)> {
        let id = self.structure.as_deref()?;
        crate::editors::alignment_points(&model.line)
            .into_iter()
            .find(|p| p.3.as_deref() == Some(id))
            .map(|p| (p.0, p.1, p.4))
    }

    /// Whether the move unties the structure from its alignment point
    /// (moved off it): that point's id.
    pub fn untied(&self, model: &Model) -> Option<String> {
        if self.mode != Mode::Move {
            return None;
        }
        let (_, _, point) = self.tied(model)?;
        let plan = self.plan(model).ok()?;
        let place = plan.places.first()?;
        (place.point.as_ref().map(|p| &p.0) != Some(&point)).then_some(point)
    }

    /// The structures `plan` puts at its places, resolved (with their
    /// types' wire points and strings), each with its id: a new one, the
    /// copies (with the ids they take) or the structure moved.
    fn newcomers(&self, model: &Model, plan: &Plan) -> Result<Vec<Structure>, String> {
        let stored = model
            .stored_line()
            .ok_or("read-only: open a project to edit")?;
        let views = model.alignment_views();
        let view = self.view(&views)?;
        let resolved = |s: Structure| -> Structure {
            match (&s.structure_type, &model.types) {
                (Some(_), Some((types, insulators))) => ohl_line::library::resolve_structure_in(
                    &model.line,
                    &s,
                    types,
                    insulators,
                    Some(&model.resolve_cache),
                )
                .unwrap_or(s),
                _ => s,
            }
        };
        match self.mode {
            Mode::New => Ok(plan
                .places
                .iter()
                .map(|place| {
                    resolved(Structure {
                        orientation_deg: place.orientation_deg,
                        structure_type: self.structure_type.clone(),
                        extension: self.extension.clone(),
                        routes: routes_at(view, place.offset),
                        ..Structure::new(self.id.trim(), place.position)
                    })
                })
                .collect()),
            Mode::Copy | Mode::Move => {
                let id = self
                    .structure
                    .as_deref()
                    .ok_or("click the structure in the 3D view")?;
                let original = model
                    .line
                    .structure(id)
                    .ok_or_else(|| format!("no structure {id}"))?;
                let ids = if self.mode == Mode::Copy {
                    copy_ids(stored, plan.places.len())
                } else {
                    vec![id.to_owned(); plan.places.len()]
                };
                Ok(plan
                    .places
                    .iter()
                    .zip(ids)
                    .map(|(place, new)| copy_of(original, &new, place, Vec::new()))
                    .collect())
            }
        }
    }

    /// What Place would join (O27.2): where each place of `plan` falls
    /// (a strung span, the sections joined there and how, or why not)
    /// and, with Join the wires on, the commands joining them. A
    /// structure moved that is strung already stays in its sections
    /// (nothing joined).
    pub fn joining(&self, model: &Model, plan: &Plan) -> Joining {
        let mut out = Joining::default();
        let views = model.alignment_views();
        let Ok(view) = self.view(&views) else {
            return out;
        };
        let moved = self
            .structure
            .as_deref()
            .filter(|_| self.mode == Mode::Move);
        if let Some(id) = moved {
            out.strung = model
                .line
                .sections
                .iter()
                .filter(|s| s.points.iter().any(|p| p.structure == id))
                .map(|s| s.id.clone())
                .collect();
            if !out.strung.is_empty() {
                return out;
            }
        }
        let newcomers = match self.newcomers(model, plan) {
            Ok(n) => n,
            Err(e) => {
                out.error = Some(e);
                return out;
            }
        };
        let spans = span_join::Spans::new(&model.line, view);
        out.falls = plan
            .places
            .iter()
            .zip(&newcomers)
            .map(|(p, n)| {
                (
                    n.id.clone(),
                    span_join::fall(&model.line, &spans, p.station, n, moved),
                )
            })
            .collect();
        if !self.join {
            return out;
        }
        let joints: Vec<&span_join::Joint> =
            out.falls.iter().flat_map(|(_, f)| &f.joints).collect();
        if joints.is_empty() {
            return out;
        }
        let Some(stored) = model.stored_line() else {
            return out;
        };
        match span_join::commands(stored, &joints, &|id| unclipped(model, self.case, id)) {
            Ok(j) => out.joins = j,
            Err(e) => {
                out.error = Some(format!(
                    "{e} — untick “Join the wires” to place it without joining"
                ));
            }
        }
        out
    }

    /// `command` (what it does in words and its command) with the joins
    /// of Join the wires after it, one step.
    fn with_joins(
        &self,
        model: &Model,
        plan: &Plan,
        (mut what, command): (String, Command),
    ) -> Result<(String, Command), String> {
        if !self.join {
            return Ok((what, command));
        }
        let j = self.joining(model, plan);
        if let Some(e) = j.error {
            return Err(e);
        }
        if j.joins.commands.is_empty() {
            return Ok((what, command));
        }
        let words: Vec<String> = j
            .joins
            .sections
            .iter()
            .map(|(id, w)| format!("{id}: {w}"))
            .collect();
        what.push_str(&format!("; wires joined — {}", words.join("; ")));
        let mut commands = match command {
            Command::Batch { commands } => commands,
            c => vec![c],
        };
        commands.extend(j.joins.commands);
        Ok((what, one(commands)))
    }

    /// Its command: what it does in words and the command (one step).
    pub fn command(&self, model: &Model) -> Result<(String, Command), String> {
        let stored = model
            .stored_line()
            .ok_or("read-only: open a project to edit")?;
        let views = model.alignment_views();
        let view = self.view(&views)?;
        let plan = self.plan(model)?;
        self.ready(model, &plan)?;
        let place = plan.places.first().ok_or("nothing to place")?;
        let made = match self.mode {
            Mode::Move => self.move_command(model, stored, view, place)?,
            Mode::Copy => self.copy_command(stored, view, &plan)?,
            Mode::New => self.new_command(stored, view, place)?,
        };
        self.with_joins(model, &plan, made)
    }

    /// New: the structure at `place` (tied to a free alignment point it
    /// stands on).
    fn new_command(
        &self,
        stored: &Line,
        view: &AlignmentView,
        place: &Place,
    ) -> Result<(String, Command), String> {
        let id = self.id.trim().to_owned();
        if id.is_empty() {
            return Err("the structure needs an id".into());
        }
        if stored.structure(&id).is_some() {
            return Err(format!("structure {id} exists already"));
        }
        let s = Structure {
            orientation_deg: place.orientation_deg,
            structure_type: self.structure_type.clone(),
            extension: self.extension.clone(),
            routes: routes_at(view, place.offset),
            ..Structure::new(id.clone(), place.position)
        };
        let st = &view.stationing;
        let what = format!(
            "added structure {id} at station {} of {}, {}",
            crate::stations::text(st, place.station),
            view.id,
            offset_text(place.offset)
        );
        let mut commands = vec![put(&s)?];
        if let Some((point, index, None)) = &place.point {
            commands.push(tie(stored, &view.id, *index, &id, place.position)?);
            return Ok((
                format!("{what} on alignment point {point}"),
                Command::Batch { commands },
            ));
        }
        Ok((what, commands.remove(0)))
    }

    /// Copies: the structure chosen as stored, at each place of `plan`
    /// (one command): its type, extension, height adjustment, own points,
    /// strings and wire points (turned with it), description and columns;
    /// what was measured or set at its own place (soil resistivity,
    /// earthing resistance, foot movements, local conditions) left out.
    /// Ids after the line's last, in station order; on a free alignment
    /// point tied to it.
    fn copy_command(
        &self,
        stored: &Line,
        view: &AlignmentView,
        plan: &Plan,
    ) -> Result<(String, Command), String> {
        let id = self
            .structure
            .clone()
            .ok_or("click the structure in the 3D view")?;
        let original = stored
            .structure(&id)
            .ok_or_else(|| format!("no structure {id}"))?;
        let ids = copy_ids(stored, plan.places.len());
        let mut commands = Vec::with_capacity(plan.places.len());
        for (place, new) in plan.places.iter().zip(&ids) {
            let copy = copy_of(original, new, place, routes_at(view, place.offset));
            commands.push(put(&copy)?);
            if let Some((_, index, None)) = &place.point {
                commands.push(tie(stored, &view.id, *index, new, place.position)?);
            }
        }
        let st = &view.stationing;
        let names = match ids.as_slice() {
            [one] => one.clone(),
            [first, .., last] => format!("{first} … {last}"),
            [] => String::new(),
        };
        let mut what = match (self.copies, plan.places.as_slice()) {
            (Copies::Every, [a, .., b]) => format!(
                "added {} copies of {id} ({names}) every {} m from station {} to {} of {}, {}",
                ids.len(),
                self.every,
                crate::stations::text(st, a.station),
                crate::stations::text(st, b.station),
                view.id,
                offset_text(self.offset)
            ),
            (_, [p, ..]) => format!(
                "added a copy of {id} ({names}) at station {} of {}, {}",
                crate::stations::text(st, p.station),
                view.id,
                offset_text(p.offset)
            ),
            _ => String::new(),
        };
        if !plan.left_out.is_empty() {
            what.push_str(&format!(
                "; {} station(s) left out, a structure standing there",
                plan.left_out.len()
            ));
        }
        let command = if commands.len() == 1 {
            commands.remove(0)
        } else {
            Command::Batch { commands }
        };
        Ok((what, command))
    }

    /// Move: the structure to `place` as one command — its own points,
    /// strings and wire points with it (the wires on them follow), turned
    /// about its base when its orientation changes; tied to the alignment
    /// point it lands on (when free), untied from the one it leaves (that
    /// point stays where it is: the alignment does not move with it).
    fn move_command(
        &self,
        model: &Model,
        stored: &Line,
        view: &AlignmentView,
        place: &Place,
    ) -> Result<(String, Command), String> {
        let id = self
            .structure
            .clone()
            .ok_or("click the structure in the 3D view")?;
        let mut f = crate::editors::StructureForm::of(model, &id)
            .ok_or_else(|| format!("no structure {id}"))?;
        f.position = place.position;
        f.orientation_deg = place.orientation_deg;
        f.on_alignment = match &place.point {
            Some((_, k, under)) if under.as_deref().is_none_or(|u| u == id) => {
                Some((view.id.clone(), *k))
            }
            _ => None,
        };
        if f.routes.is_empty() {
            f.routes = routes_at(view, place.offset);
        }
        let (_, put) = f.command(Some(stored))?;
        let mut commands = Vec::new();
        let untied = self.untied(model);
        if let (Some(_), Some((alignment, index, _))) = (&untied, self.tied(model)) {
            commands.push(Command::DetachAlignmentPoint {
                route: alignment,
                index,
            });
        }
        match put {
            Command::Batch { commands: c } => commands.extend(c),
            c => commands.push(c),
        }
        let mut what = format!(
            "moved {id} to station {} of {}, {}",
            crate::stations::text(&view.stationing, place.station),
            view.id,
            offset_text(place.offset)
        );
        if let Some(p) = &place.point
            && f.on_alignment.is_some()
        {
            what.push_str(&format!(", on alignment point {}", p.0));
        }
        if let Some(p) = untied {
            what.push_str(&format!(" (untied from alignment point {p}, which stays)"));
        }
        let command = if commands.len() == 1 {
            commands.remove(0)
        } else {
            Command::Batch { commands }
        };
        Ok((what, command))
    }

    /// What it would place, drawn where it goes (display only): each
    /// place's base, a line on the ground across it (its right, the
    /// cross-arms) and the structure's outline.
    pub fn ghost(&self, model: &Model) -> crate::span_tool::Ghost {
        let mut g = crate::span_tool::Ghost::default();
        let Ok(plan) = self.plan(model) else {
            return g;
        };
        let places = plan.places;
        let outline = self.outline(model);
        let mut drawn = 0;
        for p in &places {
            g.points.push(p.position);
            let r = p.orientation_deg.to_radians();
            let (c, s) = (r.cos(), r.sin());
            let across = |d: f64| [p.position[0] + d * c, p.position[1] + d * s, p.position[2]];
            g.lines.push(vec![across(-4.0), across(4.0)]);
            if drawn > GHOST_POINTS {
                continue;
            }
            for l in &outline {
                drawn += l.len();
                g.lines.push(
                    l.iter()
                        .map(|q| {
                            ohl_structures::structures::to_global(p.position, p.orientation_deg, *q)
                        })
                        .collect(),
                );
            }
        }
        g
    }

    /// The structure's outline in its own axes (base at 0): its type's
    /// stick drawing as placed.
    fn outline(&self, model: &Model) -> Vec<Vec<[f64; 3]>> {
        // The structure moved: its drawing as it stands, in its axes.
        if let Ok(Some(s)) = self.moved(model) {
            let local = |p: &[f64; 3]| {
                ohl_structures::structures::to_local(s.position, s.orientation_deg, *p)
            };
            return s
                .members
                .iter()
                .map(|l| l.iter().map(local).collect())
                .collect();
        }
        let Some((types, insulators)) = &model.types else {
            return Vec::new();
        };
        if self.structure_type.is_none() {
            return Vec::new();
        }
        let s = Structure {
            structure_type: self.structure_type.clone(),
            extension: self.extension.clone(),
            ..Structure::new("outline", [0.0; 3])
        };
        ohl_line::library::resolve_structure(&s, types, insulators, Some(&model.resolve_cache))
            .map(|s| s.members.to_vecs())
            .unwrap_or_default()
    }
}

/// What the window asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Nothing yet.
    None,
    /// Place (the command was made).
    Apply,
    /// Closed, nothing changed.
    Cancel,
}

/// The window's inside: its fields, where it places, what it joins
/// (`joining`, made for the window as it stands), the buttons, always in
/// sight.
pub fn ui(ui: &mut egui::Ui, w: &mut StationWindow, model: &Model, joining: &Joining) -> Out {
    use ohl_ui::tool_window::{body, foot, room};
    const KEY: &str = "station";
    let most = room(ui.ctx());
    let (made, n) = body(ui, KEY, most, |ui| fields(ui, w, model, joining));
    foot(ui, KEY, |ui| buttons(ui, w, &made, n))
}

/// The window above what is said last and its buttons: whether it can place
/// (else why not) and how many.
fn fields(
    ui: &mut egui::Ui,
    w: &mut StationWindow,
    model: &Model,
    joining: &Joining,
) -> (Result<(), String>, usize) {
    let views = model.alignment_views();
    crate::tool_ui::intro_of(
        ui,
        "Type a station and an offset on an alignment, or click in the 3D view: the cursor \
         snaps to the alignment. What is placed is drawn where it goes before Place.",
        "The station is as shown along the alignment (its start station and station \
         equations, Alignments table); the offset is horizontal, positive to the right looking \
         ahead along the alignment, negative to the left. Within 5 m of the alignment the \
         structure is on it; farther it stands beside it, on its route. At an alignment point \
         (no offset) it stands on the point, tied to it. Place is one change of the project: \
         Edit › Undo takes it back.",
        Tool::Station,
    );
    mode_row(ui, w, model);
    egui::Grid::new("station-place-grid")
        .num_columns(2)
        .show(ui, |ui| {
            crate::tool_ui::label(
                ui,
                "Alignment",
                "The stations are along it; ahead is from its first point to its last",
            );
            let shown = views
                .iter()
                .find(|v| v.id == w.alignment)
                .map_or_else(|| w.alignment.clone(), crate::object_list::view_label);
            let rows = model.object_rows(crate::object_list::Kind::LongAlignments);
            let how = crate::object_list::Choose {
                current: Some(&w.alignment),
                ..Default::default()
            };
            let (picked, _) =
                crate::object_list::combo(ui, "station-place-alignment", &rows, shown, None, how);
            if let Some(a) = picked {
                w.alignment = a;
            }
            ui.end_row();
            let view = views.iter().find(|v| v.id == w.alignment);
            let length = view.map_or(0.0, |v| route::plan_length(&route::positions(&v.alignment)));
            let st = view.map(|v| v.stationing.clone()).unwrap_or_default();
            let range = |ui: &mut egui::Ui, at: f64| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} (from {} to {})",
                        crate::stations::text(&st, at),
                        crate::stations::text(&st, 0.0),
                        crate::stations::text(&st, length)
                    ))
                    .weak(),
                );
            };
            if w.mode == Mode::Copy {
                crate::tool_ui::label(
                    ui,
                    "Copies",
                    "One copy at a station, or copies every so many metres from one station to \
                     another (both ends included when the spacing reaches them)",
                );
                ui.horizontal(|ui| {
                    ui.radio_value(&mut w.copies, Copies::One, "one, at a station");
                    ui.radio_value(&mut w.copies, Copies::Every, "every … m from … to …");
                });
                ui.end_row();
            }
            if w.mode == Mode::Copy && w.copies == Copies::Every {
                crate::tool_ui::label(
                    ui,
                    "From station",
                    "The first copy's station, as shown along the alignment",
                );
                ui.horizontal(|ui| {
                    crate::stations::field(ui, &mut w.from, &st, length, &mut w.from_error);
                    range(ui, w.from);
                });
                ui.end_row();
                crate::tool_ui::label(
                    ui,
                    "To station",
                    "The last station a copy may stand at, as shown along the alignment (a \
                     click in the 3D view takes it)",
                );
                ui.horizontal(|ui| {
                    crate::stations::field(ui, &mut w.to, &st, length, &mut w.to_error);
                    range(ui, w.to);
                });
                ui.end_row();
                crate::tool_ui::label(
                    ui,
                    "Every (m)",
                    "The distance between the copies, along the alignment in plan (the station \
                     equations do not change it)",
                );
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut w.every)
                        .range(1.0..=100_000.0)
                        .speed(1.0)
                        .max_decimals(2)
                        .suffix(" m"),
                );
                ui.end_row();
            } else {
                crate::tool_ui::label(
                    ui,
                    "Station",
                    "As shown along the alignment (its start station and station equations); a \
                     station in a gap of the equations is refused",
                );
                ui.horizontal(|ui| {
                    crate::stations::field(ui, &mut w.station, &st, length, &mut w.station_error);
                    range(ui, w.station);
                });
                ui.end_row();
            }
            crate::tool_ui::label(
                ui,
                "Offset (m)",
                "Horizontal, square to the alignment: positive to the right looking ahead, \
                 negative to the left; 0 on the alignment",
            );
            ui.horizontal(|ui| {
                crate::style::field(
                    ui,
                    egui::DragValue::new(&mut w.offset)
                        .speed(0.1)
                        .max_decimals(3)
                        .range(-10_000.0..=10_000.0)
                        .suffix(" m"),
                );
                ui.label(egui::RichText::new("+ right, − left").weak());
            });
            ui.end_row();
            if w.mode == Mode::New {
                ui.label("Id");
                ui.add(egui::TextEdit::singleline(&mut w.id).desired_width(140.0));
                ui.end_row();
                crate::tool_ui::label(
                    ui,
                    "Type",
                    "A structure type of the library: its points, strings and wire points \
                     come with it (none: a structure without a type, its points given later)",
                );
                type_choice(ui, w, model);
                ui.end_row();
            }
            crate::tool_ui::label(
                ui,
                "Orientation",
                "Along the alignment: ahead along it, its right (the cross-arms) square to it; \
                 at an angle point on the bisector of the line angle. Given: the direction of \
                 its right (local x), counter-clockwise from east",
            );
            ui.horizontal(|ui| {
                ui.radio_value(&mut w.turn, Turn::Along, "along the alignment");
                if w.mode != Mode::New {
                    ui.radio_value(&mut w.turn, Turn::Kept, "as it stands");
                } else if w.turn == Turn::Kept {
                    w.turn = Turn::Along;
                }
                ui.radio_value(&mut w.turn, Turn::Given, "given");
                ui.add_enabled(
                    w.turn == Turn::Given,
                    egui::DragValue::new(&mut w.angle_deg)
                        .speed(0.5)
                        .max_decimals(2)
                        .suffix("°"),
                );
            });
            ui.end_row();
            crate::tool_ui::label(
                ui,
                "Cursor snaps every",
                "In the 3D view the cursor goes to the alignment (within 5 m of it) and to \
                 the stations every so many metres as shown (an alignment point within 2 m: \
                 onto it); farther off, the offset too. Only where a click takes the station; \
                 nothing is computed differently",
            );
            crate::style::field(
                ui,
                egui::DragValue::new(&mut w.step)
                    .range(0.01..=1000.0)
                    .speed(0.1)
                    .max_decimals(2)
                    .suffix(" m"),
            );
            ui.end_row();
        });
    // Where it goes, and why it cannot (said beside the buttons).
    let plan = w.plan(model);
    let made = plan
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|p| w.ready(model, p))
        .and_then(|()| match (&joining.error, w.join) {
            (Some(e), true) => Err(e.clone()),
            _ => Ok(()),
        });
    if let Ok(plan) = &plan {
        copies_text(ui, w, model, plan);
        if let [p] = plan.places.as_slice() {
            ui.label(where_text(p));
        }
        joins_text(ui, w, model, plan, joining);
    }
    if let Some(point) = w.untied(model) {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "It stands on alignment point {point} (tied): moved off it, it is untied — the \
                 point stays, the alignment does not move."
            ),
        );
    }
    (made, plan.as_ref().map_or(0, |p| p.places.len()))
}

/// Why it cannot place, and its buttons.
fn buttons(ui: &mut egui::Ui, w: &StationWindow, made: &Result<(), String>, n: usize) -> Out {
    if let Err(e) = made {
        ui.colored_label(ui.visuals().error_fg_color, e);
    } else if let Some(e) = &w.refused {
        ui.colored_label(ui.visuals().error_fg_color, format!("Not placed: {e}"));
    }
    let why = made.as_ref().err().map(String::as_str);
    let action = match (w.mode, n) {
        (Mode::New, _) => "Place".to_owned(),
        (Mode::Move, _) => "Move".to_owned(),
        (Mode::Copy, 1) => "Place the copy".to_owned(),
        (Mode::Copy, n) => format!("Place {n} copies"),
    };
    match crate::tool_ui::buttons(ui, &action, made.is_ok(), why, crate::tool_ui::Keys::Both) {
        Some(crate::tool_ui::Pressed::Action) => Out::Apply,
        Some(crate::tool_ui::Pressed::Cancel) => Out::Cancel,
        None => Out::None,
    }
}

/// What the window does: a new structure, or the structure chosen
/// moved (greyed until one is clicked).
fn mode_row(ui: &mut egui::Ui, w: &mut StationWindow, model: &Model) {
    let picked = w
        .structure
        .clone()
        .filter(|id| model.line.structure(id).is_some());
    ui.horizontal(|ui| {
        let before = w.mode;
        ui.radio_value(&mut w.mode, Mode::New, "New structure");
        let none = "Click a structure in the 3D view with this tool, or right-click it: Move \
                    by station…";
        let name = picked.as_deref().unwrap_or("a structure");
        ui.add_enabled_ui(picked.is_some(), |ui| {
            ui.radio_value(&mut w.mode, Mode::Move, format!("Move {name}"))
                .on_disabled_hover_text(none);
            ui.radio_value(&mut w.mode, Mode::Copy, format!("Copies of {name}"))
                .on_disabled_hover_text(none);
        });
        // Moving: from where it stands; copying: the stations after it.
        if w.mode != before
            && w.mode != Mode::New
            && let Some(id) = &picked
        {
            w.pick(model, id);
        }
    });
}

/// Copies: how many where, the stations left out, the limit asked
/// before more than [`ASK_ABOVE`], and what is not done here.
fn copies_text(ui: &mut egui::Ui, w: &mut StationWindow, model: &Model, plan: &Plan) {
    if w.mode != Mode::Copy {
        return;
    }
    let st = model
        .alignment_views()
        .iter()
        .find(|v| v.id == w.alignment)
        .map(|v| v.stationing.clone())
        .unwrap_or_default();
    let n = plan.places.len();
    if let (Copies::Every, [a, .., b]) = (w.copies, plan.places.as_slice()) {
        ui.label(format!(
            "{n} copies, every {} m from {} to {}",
            w.every,
            crate::stations::text(&st, a.station),
            crate::stations::text(&st, b.station)
        ));
    }
    if !plan.left_out.is_empty() {
        let list: Vec<String> = plan
            .left_out
            .iter()
            .take(5)
            .map(|(at, s)| format!("{} ({s})", crate::stations::text(&st, *at)))
            .collect();
        let more = plan.left_out.len().saturating_sub(5);
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "Left out, a structure standing there: {}{}",
                list.join(", "),
                if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                }
            ),
        );
    }
    if n > ASK_ABOVE {
        ui.checkbox(
            &mut w.many,
            format!("Place all {n} (more than {ASK_ABOVE})"),
        );
    }
}

/// Copies where no wire passes, in words.
const NOT_STRUNG: &str =
    "Where no wire passes, the copies are not strung here: String wire strings them.";

/// The most places listed one by one under Join the wires (the rest
/// counted).
const LISTED: usize = 500;

/// What Place joins (O27.2): the strung span a place falls in, Join the
/// wires, and per section what becomes of it — or why nothing is joined.
/// A structure moved that is strung stays in its sections (said).
fn joins_text(
    ui: &mut egui::Ui,
    w: &mut StationWindow,
    model: &Model,
    plan: &Plan,
    joining: &Joining,
) {
    if !joining.strung.is_empty() {
        ui.label(
            egui::RichText::new(format!(
                "It is strung ({}): moved, it stays in its sections. Taking a structure out of a \
                 section is not built here.",
                joining.strung.join(", ")
            ))
            .weak(),
        );
        return;
    }
    if !joining.in_span() {
        if let [(_, f)] = joining.falls.as_slice()
            && let Some(why) = &f.why
        {
            ui.label(egui::RichText::new(format!("Not in a strung span: {why}.")).weak());
        } else if w.mode == Mode::Copy {
            ui.label(egui::RichText::new(NOT_STRUNG).weak());
        } else {
            ui.label(egui::RichText::new("Not in a strung span: no wire to join.").weak());
        }
        return;
    }
    let st = model
        .alignment_views()
        .iter()
        .find(|v| v.id == w.alignment)
        .map(|v| v.stationing.clone())
        .unwrap_or_default();
    // Per place: where it falls and how it is joined.
    let place_text = |id: &str, f: &span_join::Fall| -> Option<String> {
        let (a, b) = f.span.as_ref()?;
        let how = if let Some(why) = &f.why {
            format!("not joined — {why}")
        } else {
            f.joints
                .iter()
                .map(|j| {
                    let set = if j.back == j.ahead {
                        format!("set {}", j.back)
                    } else {
                        format!("sets {}/{}", j.back, j.ahead)
                    };
                    let how = if j.dead_end { "dead-end" } else { "suspension" };
                    format!("{} {how} at {set}", j.section)
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        Some(format!("{id} in the span {a}–{b}: {how}"))
    };
    let many = plan.places.len() > 1;
    let falls: Vec<String> = joining
        .falls
        .iter()
        .zip(&plan.places)
        .filter_map(|((id, f), p)| {
            let t = place_text(id, f)?;
            Some(if many {
                format!("{} · {t}", crate::stations::text(&st, p.station))
            } else {
                t
            })
        })
        .collect();
    let refused = joining
        .falls
        .iter()
        .filter(|(_, f)| f.inside && f.why.is_some())
        .count();
    // Join the wires, and (copies) how many places are in a strung span.
    ui.horizontal(|ui| {
        ui.checkbox(&mut w.join, "Join the wires");
        ohl_ui::tool_window::question(
            ui,
            "Each section strung through the span is matched to a wire point of the structure \
             put in, as Replace structure proposes (the same set, else the same side in the \
             same height order). At a suspension set the wire is clamped in: the section keeps \
             its ends and its own tension rule, unchanged. At a dead-end set the section is split \
             in two, each part keeping its cable, rule, weather and every other setting; two \
             dead-end wire points on one structure point take the two sides, joined by a new \
             jumper. Nothing is joined at a place where a section cannot be matched, has span \
             points on that span or is sagged in it. Unticked: the structure stands in the span, \
             the wires pass by it.",
        );
        if many {
            ui.label(format!(
                "{} of {} places in a strung span{}",
                falls.len(),
                plan.places.len(),
                if refused > 0 {
                    format!(", {refused} not joined")
                } else {
                    String::new()
                }
            ));
        }
    });
    if !w.join {
        ui.label(
            egui::RichText::new(
                "Not joined: the structure stands in the span, the wires pass by it (String wire \
                 strings them again).",
            )
            .weak(),
        );
        return;
    }
    let sections: Vec<String> = joining
        .joins
        .sections
        .iter()
        .map(|(id, w)| format!("{id}: {w}"))
        .chain(joining.joins.notes.iter().cloned())
        .collect();
    if !many {
        if let Some(t) = falls.first() {
            let color = if refused > 0 {
                ui.visuals().warn_fg_color
            } else {
                ui.visuals().text_color()
            };
            ui.colored_label(color, t);
        }
        for l in &sections {
            ui.label(l);
        }
        return;
    }
    // Copies: each place, then each section's result, in one box that
    // scrolls (the window keeps its height).
    let warn = ui.visuals().warn_fg_color;
    egui::ScrollArea::vertical()
        .id_salt("station-join")
        .max_height(120.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for l in falls.iter().take(LISTED) {
                if l.contains(": not joined — ") {
                    ui.colored_label(warn, l);
                } else {
                    ui.label(l);
                }
            }
            if falls.len() > LISTED {
                ui.label(format!("and {} more", falls.len() - LISTED));
            }
            if !sections.is_empty() {
                ui.separator();
            }
            for l in &sections {
                ui.label(l);
            }
            if falls.len() < plan.places.len() {
                ui.label(egui::RichText::new(NOT_STRUNG).weak());
            }
        });
}

/// Where a place is, in words: its coordinates, its base, its point.
pub fn where_text(p: &Place) -> String {
    let mut t = format!(
        "At E {:.2}, N {:.2}, z {:.2} m ({}), turned {:.2}°",
        p.position[0],
        p.position[1],
        p.position[2],
        if p.on_ground {
            "base on the ground"
        } else {
            "no ground there: at the alignment's height"
        },
        p.orientation_deg
    );
    match &p.point {
        Some((id, _, None)) => {
            t.push_str(&format!("; on alignment point {id}, tied to it"));
        }
        Some((id, _, Some(s))) => t.push_str(&format!("; on alignment point {id} (under {s})")),
        None if p.offset.abs() > NEAR_ALIGNMENT => t.push_str(&format!(
            "; beside the alignment (more than {NEAR_ALIGNMENT} m off): on its route by itself"
        )),
        None => {}
    }
    if p.angle_point && p.point.is_none() {
        t.push_str("; at an angle point: across on the bisector");
    }
    t
}

/// The type and extension of a new structure.
fn type_choice(ui: &mut egui::Ui, w: &mut StationWindow, model: &Model) {
    let types = &model.type_index;
    // (On the route of its alignment: in the version of its library set.)
    let libs = &model.line.route_libraries;
    let versions = crate::type_index::TypeIndex::versions(libs);
    let set = match libs.is_empty() {
        true => 0,
        false => (w.view(&model.alignment_views())).map_or(libs.own, |v| {
            model.library_set(&w.id, std::slice::from_ref(&v.route))
        }),
    };
    ui.horizontal(|ui| {
        let before = w.structure_type.clone();
        egui::ComboBox::from_id_salt("station-place-type")
            .selected_text(w.structure_type.as_deref().unwrap_or("(none)"))
            .height(300.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut w.structure_type, None, "(none)");
                for t in types.iter().filter(|t| !versions.contains(t.id.as_str())) {
                    ui.selectable_value(&mut w.structure_type, Some(t.id.clone()), &t.id);
                }
            });
        if w.structure_type != before {
            w.extension = None;
        }
        let extensions: Vec<String> = w
            .structure_type
            .as_deref()
            .and_then(|id| types.get(model.type_in_set(set, id)))
            .map(|t| t.extensions.iter().map(|e| e.0.clone()).collect())
            .unwrap_or_default();
        if !extensions.is_empty() {
            egui::ComboBox::from_id_salt("station-place-extension")
                .selected_text(w.extension.as_deref().unwrap_or("(base)"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut w.extension, None, "(base)");
                    for e in &extensions {
                        ui.selectable_value(&mut w.extension, Some(e.clone()), e);
                    }
                });
        }
    });
}

#[cfg(test)]
#[path = "station_place_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "station_join_tests.rs"]
mod join_tests;
