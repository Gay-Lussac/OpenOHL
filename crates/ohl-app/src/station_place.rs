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

/// What the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A new structure at the station.
    New,
    /// The structure chosen moved to the station.
    Move,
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
    /// As the structure chosen stands (Move).
    Kept,
}

/// The Place by station window.
#[derive(Debug, Clone, PartialEq)]
pub struct StationWindow {
    /// What it does.
    pub mode: Mode,
    /// The structure moved (chosen by a click on it).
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
    let ground = model.ground_at(xy[0], xy[1]);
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
    let place = place_at(model, view, station, offset, Turn::Along, 0.0);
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

/// The structure standing within [`SAME_PLACE`] of plan point `at`,
/// other than `but`.
fn standing_at<'l>(line: &'l Line, at: [f64; 3], but: Option<&str>) -> Option<&'l str> {
    line.structures
        .iter()
        .filter(|s| Some(s.id.as_str()) != but)
        .find(|s| (s.position[0] - at[0]).hypot(s.position[1] - at[1]) < SAME_PLACE)
        .map(|s| s.id.as_str())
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

    /// Takes the station and offset of `hover` (a click in the 3D view).
    pub fn take(&mut self, hover: &Hover) {
        self.alignment.clone_from(&hover.alignment);
        self.station = hover.station;
        self.offset = hover.offset;
        self.station_error = None;
    }

    /// Its title.
    pub fn title(&self) -> String {
        match (self.mode, &self.structure) {
            (Mode::Move, Some(id)) => format!("Move {id} by station"),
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

    /// Where it places, in station order: refused (why) when nothing can
    /// be placed.
    pub fn places(&self, model: &Model) -> Result<Vec<Place>, String> {
        if let Some(e) = &self.station_error {
            return Err(e.clone());
        }
        let views = model.alignment_views();
        let view = self.view(&views)?;
        let moved = self.moved(model)?;
        let (turn, angle) = match (self.turn, moved) {
            (Turn::Kept, Some(s)) => (Turn::Given, s.orientation_deg),
            (Turn::Kept, None) => (Turn::Along, 0.0),
            (t, _) => (t, self.angle_deg),
        };
        let place = place_at(model, view, self.station, self.offset, turn, angle);
        let but = moved.map(|s| s.id.as_str());
        if let Some(other) = standing_at(&model.line, place.position, but) {
            return Err(format!("{other} stands there (within {SAME_PLACE} m)"));
        }
        Ok(vec![place])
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
        let places = self.places(model).ok()?;
        let place = places.first()?;
        (place.point.as_ref().map(|p| &p.0) != Some(&point)).then_some(point)
    }

    /// Its command: what it does in words and the command (one step).
    pub fn command(&self, model: &Model) -> Result<(String, Command), String> {
        let stored = model
            .stored_line()
            .ok_or("read-only: open a project to edit")?;
        let views = model.alignment_views();
        let view = self.view(&views)?;
        let places = self.places(model)?;
        let place = places.first().ok_or("nothing to place")?;
        if self.mode == Mode::Move {
            return self.move_command(model, stored, view, place);
        }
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
        let Ok(places) = self.places(model) else {
            return g;
        };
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
            .map(|s| s.members)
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

/// The window's inside: its fields, where it places, the buttons.
pub fn ui(ui: &mut egui::Ui, w: &mut StationWindow, model: &Model) -> Out {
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
            let label = |v: &AlignmentView| {
                if v.route == v.id {
                    v.id.clone()
                } else {
                    format!("{} (route {})", v.id, v.route)
                }
            };
            let shown = views
                .iter()
                .find(|v| v.id == w.alignment)
                .map_or_else(|| w.alignment.clone(), label);
            egui::ComboBox::from_id_salt("station-place-alignment")
                .selected_text(shown)
                .height(300.0)
                .show_ui(ui, |ui| {
                    for v in views.iter().filter(|v| v.alignment.len() > 1) {
                        ui.selectable_value(&mut w.alignment, v.id.clone(), label(v));
                    }
                });
            ui.end_row();
            let view = views.iter().find(|v| v.id == w.alignment);
            let length = view.map_or(0.0, |v| route::plan_length(&route::positions(&v.alignment)));
            let st = view.map(|v| v.stationing.clone()).unwrap_or_default();
            crate::tool_ui::label(
                ui,
                "Station",
                "As shown along the alignment (its start station and station equations); a \
                 station in a gap of the equations is refused",
            );
            ui.horizontal(|ui| {
                crate::stations::field(ui, &mut w.station, &st, length, &mut w.station_error);
                ui.label(
                    egui::RichText::new(format!(
                        "{} (from {} to {})",
                        crate::stations::text(&st, w.station),
                        crate::stations::text(&st, 0.0),
                        crate::stations::text(&st, length)
                    ))
                    .weak(),
                );
            });
            ui.end_row();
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
    // Where it goes, and why it cannot (always visible).
    let made = w.command(model);
    let places = w.places(model);
    if let Ok(places) = &places
        && let Some(p) = places.first()
    {
        ui.label(where_text(p));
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
    if let Err(e) = &made {
        ui.colored_label(ui.visuals().error_fg_color, e);
    } else if let Some(e) = &w.refused {
        ui.colored_label(ui.visuals().error_fg_color, format!("Not placed: {e}"));
    }
    let why = made.as_ref().err().map(String::as_str);
    let action = match w.mode {
        Mode::New => "Place",
        Mode::Move => "Move",
    };
    match crate::tool_ui::buttons(ui, action, made.is_ok(), why, crate::tool_ui::Keys::Both) {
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
        ui.add_enabled_ui(picked.is_some(), |ui| {
            ui.radio_value(
                &mut w.mode,
                Mode::Move,
                format!("Move {}", picked.as_deref().unwrap_or("a structure")),
            )
            .on_disabled_hover_text(none);
        });
        // Moving: from where it stands.
        if w.mode == Mode::Move
            && before != Mode::Move
            && let Some(id) = &picked
        {
            w.pick(model, id);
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
    let types: Vec<&ohl_structures::StructureType> = model
        .types
        .as_ref()
        .map(|(s, _)| s.iter().collect())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        let before = w.structure_type.clone();
        egui::ComboBox::from_id_salt("station-place-type")
            .selected_text(w.structure_type.as_deref().unwrap_or("(none)"))
            .height(300.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut w.structure_type, None, "(none)");
                for t in &types {
                    ui.selectable_value(&mut w.structure_type, Some(t.id.clone()), &t.id);
                }
            });
        if w.structure_type != before {
            w.extension = None;
        }
        let extensions: Vec<String> = w
            .structure_type
            .as_deref()
            .and_then(|id| types.iter().find(|t| t.id == id))
            .map(|t| t.extensions.iter().map(|e| e.name.clone()).collect())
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
