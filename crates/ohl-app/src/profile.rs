// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The profile view of a route: ground along the centreline, wires and
//! structures by station; heights fitted to the visible stretch, or drawn
//! at a fixed ratio to the stations (View › Profile aspect ratio), kept
//! when zooming. Scroll: zoom at the pointer, drag: move (up and down too
//! at a fixed ratio), click: select, double-click: show the whole route.

use eframe::egui;
use ohl_drawing::RouteDrawing;

use crate::model::Model;
use crate::scene::rgb;
use crate::selection::Selection;
use crate::worked_part::Why;

/// The profile page's section of the views' page: its bar's **Profile:
/// user guide ↗** (the help review, decided 2026-12-06: every window
/// opens its own section).
pub const HELP: (&str, &str) = ("user-guide/views", "the-profile-view");

/// State of the profile view.
#[derive(Default)]
pub struct ProfileView {
    /// What it shows (none yet: the route with most structures).
    pub(crate) show: Option<Show>,
    pub(crate) drawing: Option<(Key, Built)>,
    /// The spans between its structures not calculated (their routes not
    /// worked on; on a large line not solved yet): drawn faded and said,
    /// never among the drawing's wires.
    pub(crate) not_calculated: Vec<NotCalculatedAlong>,
    /// Where a click under the pointer would pick (the snap marker): the
    /// click's own search, again only when the pointer or the view moved.
    pub snap_hover: ohl_ui::snap_marker::Hover,
    /// Each route's corridor as last made (by alignment id), kept while
    /// what it is made from is unchanged (an edit of the line leaves it).
    corridors: Vec<(String, CorridorKey, Built)>,
    /// The alignments drawn, one after the other: what the ground along
    /// them is made of.
    parts: Vec<Part>,
    /// What they were drawn for.
    parts_for: Option<Show>,
    /// The ground along each alignment as last made ([`Along`]), by
    /// alignment id: kept while its centreline, the line width and the
    /// surface are the same (an edit leaves it).
    grounds: Vec<(String, GroundKey, std::sync::Arc<Along>)>,
    /// What of them is in the drawing ([`ProfileView::take_ground`]).
    ground_in: Option<GroundIn>,
    /// Those being made on a thread.
    ground_job: Option<GroundJob>,
    /// The line width the ground along the alignments was last asked
    /// with, m ([`ProfileView::ground_boxes`]).
    ground_depth: f64,
    /// The LiDAR points of each alignment's corridor read from the cloud
    /// by place, where those loaded are a thinned share
    /// ([`Model::points_by_place`]), by alignment id;
    placed: PlacedRead,
    /// those being read on a thread.
    placed_job: Option<std::sync::mpsc::Receiver<PlacedRead>>,
    /// The drawings of the line made last, by what is shown: kept when
    /// only the points read by place came (2026-12-18: the line drawn again
    /// for them, 0.16 s of a 0.5 s frame on a country network); forgotten
    /// with the drawing ([`ProfileView::invalidate`]).
    made: Option<(Key, Vec<(usize, ohl_drawing::RouteDrawing)>)>,
    /// What is said of the LiDAR points drawn: being read, a share.
    pub(crate) points_note: Option<String>,
    /// The drawing and the surface whose ground is all in it: nothing to
    /// look at until either changes.
    ground_done: Option<(u64, std::sync::Weak<ohl_terrain::Terrain>)>,
    /// How many times a thread was started for them (tests).
    #[cfg(test)]
    pub(crate) ground_threads: usize,
    /// How many times a thread was started to read points by place, and
    /// whether the drawing said so meanwhile (tests).
    #[cfg(test)]
    pub(crate) placed_threads: (usize, bool),
    /// How many times the line's drawings were kept for the points read
    /// by place (the tests).
    #[cfg(test)]
    pub(crate) made_kept: usize,
    /// The ground drawn is not the one of now (being made).
    pub(crate) ground_waits: bool,
    /// The ground could not be made, or was refused (its memory): none of
    /// it is asked for here.
    ground_refused: bool,
    /// Why the ground along what is shown is not there, though that of the
    /// routes worked on may be.
    ground_not: Option<NotMade>,
    /// Visible stations.
    range: Option<[f64; 2]>,
    /// At a fixed aspect ratio: the height at the middle of the view.
    z_centre: Option<f64>,
    /// What the last frame showed: stations, heights, its size in points.
    pub(crate) shown: Option<([f64; 2], [f64; 2], [f64; 2])>,
    /// Where the last frame drew it.
    pub(crate) rect: Option<egui::Rect>,
    /// The wires' colours, line codes and directions.
    styles: crate::wire_style::StyleCache,
    /// Kept while the view does not move (forgotten with the drawing):
    /// the heights seen at the stations shown,
    extent: Option<([u64; 2], (f64, f64))>,
    /// the corridor's shapes (survey dots, ground, drawings),
    back: Option<((ViewKey, u64), Vec<egui::Shape>)>,
    /// the wires' shapes,
    wires: Option<(WiresKey, Vec<egui::Shape>)>,
    /// the LiDAR points dotted (one per pixel and class colour): where,
    /// and the point (what a click picks, [`crate::selection::LidarShown`]).
    lidar_dots: Vec<(egui::Pos2, crate::model::LidarPoint)>,
    /// The sheet preview's sheets drawn in the last frame: alignment,
    /// sheet number, first and last station on the profile (shifted as
    /// the alignment is), with warnings or not.
    pub(crate) sheets_drawn: Vec<(String, usize, f64, f64, bool)>,
    /// The lines on the ground beside the line, when shown in the
    /// profile too (none: not drawn) ...
    pub ground_lines: Option<std::sync::Arc<crate::ground_lines::Drawn>>,
    /// ... along the alignments shown (the lines they were found for,
    /// the profile's alignments): each side's pieces of (station, height).
    ground_along: Option<GroundAlong>,
    /// What Checks › Vegetation found ...
    pub vegetation: crate::vegetation::Overlay,
    /// ... and whether its grow-in and danger-tree layers are shown;
    pub vegetation_layers: [bool; 3],
    /// its points' stations and offsets along a route (route, the
    /// report's serial, grow-in, danger trees),
    vegetation_along: Option<VegetationAlong>,
    /// the same being made on a thread ([`ProfileView::vegetation_placed`]),
    vegetation_piece: Option<crate::off_thread::Piece<(String, u64), PlacedAlong>>,
    /// counted up when another report is shown.
    vegetation_serial: u64,
    /// The clearances below a requirement (the Clearances window, the
    /// Vertical and Radial clearances windows), as in the 3D view: (the
    /// end at the wire, the end at the target); a vertical one has the
    /// same x and y at both ends, so it is drawn vertical here too ...
    pub marks: Vec<([f64; 3], [f64; 3])>,
    /// What the On span window would add, where (display only): at its
    /// stations, one alignment shown.
    pub ghost: crate::span_tool::Ghost,
    /// ... dimmed while out of date;
    pub marks_stale: bool,
    /// their ends' stations and offsets along the profile's centreline
    /// ([`MarksAlong`]).
    marks_along: MarksAlong,
    /// Counted up when the drawing (its centreline) is made again.
    drawing_serial: u64,
    /// How long making the drawing took the last time.
    took: std::time::Duration,
    /// The line has changed since the drawing while something is dragged:
    /// made again once the drag rests for [`RESTED`], counted from the
    /// first frame shown after its last step (none yet).
    outdated: Option<Option<std::time::Instant>>,
    /// The drawing being made off the window's thread (a large line,
    /// [`crate::off_thread`]), for what it shows.
    piece: Option<crate::off_thread::Piece<Key, DrawingMade>>,
    /// Why the drawing of what is shown could not be made (an alignment
    /// without a profile): said until something changes.
    failed: Option<(Key, String)>,
    /// The line or its solves changed: made again in frames with time
    /// for it ([`crate::frame_work`]), the drawing of before shown until
    /// then: the line's drawings first (`made`), then
    /// the rest (`rest_waits`).
    stale: bool,
    /// The line's drawings made again after a change, the rest waiting for
    /// a frame with time for it.
    rest_waits: bool,
    /// A box or lasso being drawn to select LiDAR points
    /// ([`crate::area`]).
    pub area: Option<crate::area::AreaDrag>,
    /// The LiDAR points a box or lasso selected (its dots), how many, how
    /// long finding them took; taken by the app.
    pub area_picked: Option<(Vec<crate::model::LidarPoint>, usize, std::time::Duration)>,
    /// A right-click opens a menu of its own with "Cross-section here"
    /// (off in the app: the object's menu has it, [`ProfileView::cut_at`]).
    pub cut_menu: bool,
    /// Where the last right-click was: alignment, station on it (the
    /// distance from its first point).
    cut_at: Option<(String, f64)>,
    /// That place's station as shown (the alignment's start station and
    /// station equations).
    cut_shown: f64,
    /// "Cross-section here" chosen: alignment, station; taken by the app.
    pub cut_request: Option<(String, f64)>,
    /// A measuring tool is held: what is under the cursor is found every
    /// frame the pointer moves ([`ProfileView::hover_use`]).
    pub measuring: bool,
    /// What is under the cursor, as a click of the tool button would
    /// find it (a measuring tool held).
    pub hover_use: Option<crate::selection::Use>,
    /// The measuring tools' lines and points.
    pub measure: crate::measure::Overlay,
    /// The kept measurement or note under the last tool click (its
    /// annotation's id); taken by the app.
    pub annotation_hit: Option<String>,
}

/// The stations and offsets of the vegetation points along a route: the
/// route, the report's serial, then the grow-in points, the danger trees
/// and the questionable trees.
type VegetationAlong = (String, u64, PlacedAlong);

/// The stations and offsets of the grow-in points, the danger trees and
/// the questionable trees.
pub(crate) type PlacedAlong = [Vec<(f64, f64)>; 3];

/// More vegetation points than these are placed along a route on a thread
/// of their own.
const PLACED_AT_ONCE: usize = 5_000;

/// The points of `overlay` placed along `centreline`: each as
/// [`ohl_line::route::project`] places it, bit for bit
/// ([`ohl_drawing::Projector`]).
pub(crate) fn place_vegetation(
    centreline: &[[f64; 3]],
    overlay: &crate::vegetation::Overlay,
) -> PlacedAlong {
    let on = ohl_drawing::Projector::of(centreline);
    [
        overlay.grow.each_point(|p| on.project(p)),
        overlay.fall.each_point(|p| on.project(p)),
        ohl_core::parallel::map_by_parts(&overlay.questionable, 4096, |p| on.project(*p)),
    ]
}

/// A clearance mark: the end at the wire, the end at the target.
type Mark = ([f64; 3], [f64; 3]);

/// The clearance marks' ends along the profile's centreline: each end's
/// (station, offset), worked out once per drawing and set of marks
/// (2026-11-10: both ends of every mark were projected onto the
/// centreline on every frame). Kept with the marks they are of: marks
/// set from anywhere are seen by comparing them.
#[derive(Default)]
struct MarksAlong {
    /// The drawing's serial and the marks these are of (none: not made).
    made_for: Option<(u64, Vec<Mark>)>,
    along: Vec<[(f64, f64); 2]>,
}

#[cfg(test)]
thread_local! {
    /// How often this thread projected a set of marks.
    static MARKS_PROJECTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl MarksAlong {
    /// The ends of `marks` along `centreline` (the drawing `serial`'s),
    /// in the marks' order.
    fn get(&mut self, serial: u64, centreline: &[[f64; 3]], marks: &[Mark]) -> &[[(f64, f64); 2]] {
        if self
            .made_for
            .as_ref()
            .is_none_or(|(s, m)| *s != serial || m != marks)
        {
            #[cfg(test)]
            MARKS_PROJECTED.with(|n| n.set(n.get() + 1));
            self.along = marks
                .iter()
                .map(|(at, to)| [at, to].map(|p| ohl_line::route::project(centreline, *p)))
                .collect();
            self.made_for = Some((serial, marks.to_vec()));
        }
        &self.along
    }
}

/// The lines on the ground along the profile: what they were found for
/// (the lines, the alignments' starts), each side's pieces of (station,
/// height).
type GroundAlong = (
    usize,
    Vec<(f64, String)>,
    Vec<(crate::ground_lines::Side, Vec<Vec<[f64; 2]>>)>,
);

/// Where the view is: stations, heights, its rectangle (bits of each).
type ViewKey = [u64; 8];

/// What the wires were drawn for: the view, the selection, the styles,
/// arrows or not.
type WiresKey = (ViewKey, Vec<Selection>, Option<u64>, bool);

/// What the drawing was made for: the route (none: all), the weather
/// case, the line width (the corridor's half width).
type Key = (Show, usize, u64);

/// A drawing made in this time is made at every step of a drag.
const QUICK: std::time::Duration = std::time::Duration::from_millis(30);

/// A drag rests after this time without a step: a profile that takes
/// longer is made again then.
const RESTED: std::time::Duration = std::time::Duration::from_millis(250);

/// What the profile shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Show {
    /// A route: its alignments one after the other, in their order.
    Route(String),
    /// One alignment alone.
    Alignment(String),
    /// Every alignment, one after the other, in their order.
    All,
}

/// Every alignment, as the list of what the profile can show has it.
const ALL: (&str, &str) = ("all", "all alignments, in order");

impl Show {
    /// Its key in the list: `r:` a route, `a:` an alignment.
    fn key(&self) -> String {
        match self {
            Show::Route(r) => format!("r:{r}"),
            Show::Alignment(a) => format!("a:{a}"),
            Show::All => ALL.0.to_owned(),
        }
    }

    /// Of the key `key`.
    fn of_key(key: &str) -> Self {
        match key.split_once(':') {
            Some(("r", r)) => Show::Route(r.to_owned()),
            Some(("a", a)) => Show::Alignment(a.to_owned()),
            _ => Show::All,
        }
    }
}

/// What the profile can show: each route with an alignment, then its
/// alignments; those of the routes worked on first.
fn shows(
    ctx: &egui::Context,
    model: &Model,
    routes: &[ohl_line::route::AlignmentView],
) -> std::sync::Arc<crate::object_list::Rows> {
    use crate::object_list::{Division, Entry, kept_for, route_label};
    kept_for(ctx, egui::Id::new("profile-shows"), model, &(), || {
        let mut out = Vec::new();
        for r in &model.line.routes {
            let on = vec![r.id.clone()];
            let mut its = routes.iter().filter(|a| a.route == r.id).peekable();
            if its.peek().is_some() {
                let label = format!("route {}", route_label(r));
                out.push(Entry::new(format!("r:{}", r.id), label, Some(&on)));
            }
            for a in its {
                let label = format!("    alignment {}", a.id);
                out.push(Entry::new(format!("a:{}", a.id), label, Some(&on)));
            }
        }
        model.divided(out, Division::None)
    })
}

/// What the profile shows first: the first of the routes worked on that
/// has an alignment (as Apply in Versions › Working on… shows it), else
/// the route with most structures (a main run, not a short spur);
/// `routes`: the line's alignments.
pub(crate) fn default_show(model: &Model, routes: &[ohl_line::route::AlignmentView]) -> Show {
    let line = &model.line;
    let has = |r: &str| routes.iter().any(|a| a.route == r);
    if let Some(r) = model
        .working_on()
        .and_then(|on| on.iter().find(|r| has(r.as_str())))
    {
        return Show::Route(r.clone());
    }
    let count = |r: &str| {
        let mut ids: Vec<&String> = routes
            .iter()
            .filter(|a| a.route == *r)
            .flat_map(|a| &a.structures)
            .collect();
        ids.sort();
        ids.dedup();
        ids.len()
    };
    line.routes
        .iter()
        .filter(|r| has(&r.id))
        .rev()
        .max_by_key(|r| count(&r.id))
        .map_or(Show::All, |r| Show::Route(r.id.clone()))
}

impl ProfileView {
    /// The alignments drawn, and those the corridors, the ground along
    /// them and the points read by place are kept for (tests).
    #[cfg(test)]
    pub(crate) fn kept_for(&self) -> [Vec<String>; 4] {
        let mut ids = [
            self.parts.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
            self.corridors.iter().map(|c| c.0.clone()).collect(),
            self.grounds.iter().map(|g| g.0.clone()).collect(),
            self.placed.iter().map(|p| p.0.clone()).collect(),
        ];
        ids.iter_mut().for_each(|v| v.sort());
        ids
    }

    /// Why the ground along what is shown is not there (tests).
    #[cfg(test)]
    pub(crate) fn ground_said(&self) -> Option<&str> {
        self.ground_not.as_ref().map(|n| n.why.as_str())
    }

    /// What the profile is to show when it is not what it drew (other
    /// routes applied, their drawing to come).
    fn to_show_other(&self) -> Option<&Show> {
        match (&self.show, &self.parts_for) {
            (Some(show), Some(drawn)) if show != drawn => Some(show),
            _ => None,
        }
    }

    /// Where the profile asks the ground along the alignments it draws:
    /// the box of each piece of their centrelines, the line width (at
    /// least a metre) on either side; with a key, the same while they are
    /// (decided 2026-12-20: the pieces of the ground there are kept, as
    /// those near the routes worked on, when the others are let go). None
    /// while the profile is to show something else than it drew (other
    /// routes applied: what it drew is no longer shown, 2026-12-21).
    pub(crate) fn ground_boxes(&self) -> (u64, Vec<crate::lidar_edit::Box2>) {
        use std::hash::{Hash, Hasher};
        let mut key = std::collections::hash_map::DefaultHasher::new();
        if let Some(show) = self.to_show_other() {
            show.hash(&mut key);
            return (key.finish(), Vec::new());
        }
        self.ground_depth.max(1.0).to_bits().hash(&mut key);
        for p in &self.parts {
            p.id.hash(&mut key);
            (std::sync::Arc::as_ptr(&p.centre) as usize).hash(&mut key);
        }
        (key.finish(), self.parts_boxes(self.ground_depth))
    }

    /// The ground of the project now (every frame, shown or not): what is
    /// made on another stops, as it holds the pieces of that one.
    pub(crate) fn ground_now(&mut self, ground: Option<&std::sync::Arc<ohl_terrain::Terrain>>) {
        let now = ground.map_or(std::ptr::null(), std::sync::Arc::as_ptr);
        if self
            .ground_job
            .as_ref()
            .is_some_and(|j| !std::ptr::eq(j.of.as_ptr(), now))
        {
            self.ground_job = None;
        }
    }

    /// The boxes along the alignments drawn ([`boxes_along`]).
    fn parts_boxes(&self, depth: f64) -> Vec<crate::lidar_edit::Box2> {
        self.parts
            .iter()
            .flat_map(|p| boxes_along(&p.centre, depth))
            .collect()
    }
}

/// The box of each piece of `centre`, `depth` (at least a metre) around:
/// where the ground along it is asked ([`Along::of`]).
fn boxes_along(centre: &[[f64; 3]], depth: f64) -> Vec<crate::lidar_edit::Box2> {
    let reach = depth.max(1.0);
    centre
        .windows(2)
        .map(|w| {
            (
                [0, 1].map(|k| w[0][k].min(w[1][k]) - reach),
                [0, 1].map(|k| w[0][k].max(w[1][k]) + reach),
            )
        })
        .collect()
}

/// An alignment drawn: its id, its centreline and where it begins on the
/// profile.
struct Part {
    id: String,
    centre: std::sync::Arc<Vec<[f64; 3]>>,
    at: f64,
}

/// What the ground along an alignment ([`Along`]) is made from: its
/// centreline (bits), the line width (bits) and the surface (compared as
/// the same one; not held, as a large one takes a gigabyte). One made in
/// pieces by its number: with other pieces of it there, it is the same
/// ground, and what was made along it stays (2026-12-26: made again at
/// every letting go of pieces before, each time with its pieces).
struct GroundKey {
    centre: Vec<u64>,
    depth: u64,
    of: std::sync::Weak<ohl_terrain::Terrain>,
    number: Option<u64>,
}

impl PartialEq for GroundKey {
    fn eq(&self, o: &Self) -> bool {
        let same = match (self.number, o.number) {
            (Some(a), Some(b)) => a == b,
            _ => std::sync::Weak::ptr_eq(&self.of, &o.of),
        };
        self.depth == o.depth && same && self.centre == o.centre
    }
}

/// The ground along alignments being made on a thread.
struct GroundJob {
    /// Each alignment's as it is made, or why it is not (the last then).
    made: std::sync::mpsc::Receiver<Result<Made, String>>,
    /// The alignments, and how many are still to come.
    ids: Vec<String>,
    left: usize,
    /// The ground asked: the thread holds its pieces.
    of: std::sync::Weak<ohl_terrain::Terrain>,
    /// Stops it when it is dropped (another ground there, another profile
    /// asked, the project closed).
    _stop: crate::lidar_edit::StopAtEnd,
}

/// The ground along what is shown was not made: why, and on which ground,
/// with which limit and which routes worked on (another of these: tried
/// again).
struct NotMade {
    /// The drawing's serial then.
    drawing: u64,
    of: std::sync::Weak<ohl_terrain::Terrain>,
    room: crate::lidar_edit::Room,
    routes: std::collections::BTreeSet<String>,
    why: String,
}

/// Exit clause of the ground along the alignments shown.
const GROUND_MOST: std::time::Duration = std::time::Duration::from_secs(600);

/// The ground along the alignments `missing` on `on`, each sent when it is
/// made: its pieces on every core, then along it.
fn make_along(
    missing: Vec<Missing>,
    depth: f64,
    on: &ohl_terrain::Terrain,
    stop: &ohl_core::budget::CancelToken,
    send: &dyn Fn(Result<Made, String>) -> bool,
) {
    let started = std::time::Instant::now();
    for (id, centre, key) in missing {
        let made = crate::job::on_ground(|| {
            let keys = on.keys_near(&boxes_along(&centre, depth));
            on.prepare(&keys, &|| {
                !stop.is_cancelled() && started.elapsed() < GROUND_MOST
            })
            .map_err(|e| match started.elapsed() < GROUND_MOST {
                true => e,
                false => "stopped after 10 minutes".to_owned(),
            })?;
            Along::unless(&centre, depth, on, &|| stop.is_cancelled())
                .map(std::sync::Arc::new)
                .ok_or_else(|| "stopped".to_owned())
        });
        let failed = made.is_err();
        if !send(made.map(|a| (id, key, a))) || failed {
            return;
        }
    }
}

/// The ground along an alignment to make: its id, its centreline, what from.
type Missing = (String, std::sync::Arc<Vec<[f64; 3]>>, GroundKey);

/// The ground made along an alignment: its id, what from, what.
type Made = (String, GroundKey, std::sync::Arc<Along>);

/// What of the ground is in the drawing: the drawing's serial, and what
/// each alignment's is (its place in memory; none: not there).
type GroundIn = (u64, Vec<Option<usize>>);

/// The ground along one alignment, by its own stations: under the
/// centreline, at the line width on either side, and the surface's points
/// between them, by station.
struct Along {
    ground: ohl_drawing::Profile,
    sides: Vec<(f64, ohl_drawing::Profile)>,
    survey: Vec<[f64; 2]>,
}

impl Along {
    fn of(centre: &[[f64; 3]], depth: f64, g: &ohl_terrain::Terrain) -> Self {
        Self::unless(centre, depth, g, &|| false).expect("not stopped")
    }

    /// The same, none where `stopped` says so on the way (asked before each
    /// of its steps).
    fn unless(
        centre: &[[f64; 3]],
        depth: f64,
        g: &ohl_terrain::Terrain,
        stopped: &dyn Fn() -> bool,
    ) -> Option<Self> {
        let along = |o: f64| (!stopped()).then(|| ohl_drawing::ground_profile(centre, o, g));
        if stopped() {
            return None;
        }
        let mut survey = Vec::new();
        if let Some(c) = Corridor::of(centre, depth) {
            let near: Vec<[f64; 3]> = g
                .points_near(&c.boxes())
                .into_iter()
                .flat_map(|part| on_every_core(part, |p| c.may_hold(p).then_some(*p)))
                .collect();
            let stride = near.len().div_ceil(MAX_SURVEY).max(1);
            let near: Vec<[f64; 3]> = near.into_iter().step_by(stride).collect();
            survey = on_every_core(&near, |p| c.holds(*p));
            survey.sort_by(|a, b| a[0].total_cmp(&b[0]));
        }
        Some(Self {
            ground: along(0.0)?,
            sides: side_offsets(depth)
                .into_iter()
                .map(|o| Some((o, along(o)?)))
                .collect::<Option<_>>()?,
            survey,
        })
    }
}

/// The offsets of the lines drawn beside the centreline: the line width on
/// either side.
fn side_offsets(depth: f64) -> Vec<f64> {
    if depth > 0.0 {
        vec![-depth, depth]
    } else {
        Vec::new()
    }
}

/// A surface of at most so many points is followed at once; a larger one
/// on a thread, the profile drawn meanwhile.
const SMALL_GROUND: usize = 200_000;

/// What lies within the line width of a centreline.
struct Corridor<'a> {
    centre: &'a [[f64; 3]],
    depth: f64,
    lo: [f64; 2],
    hi: [f64; 2],
}

impl<'a> Corridor<'a> {
    /// None without a width or a line.
    fn of(centre: &'a [[f64; 3]], depth: f64) -> Option<Self> {
        if depth <= 0.0 || centre.len() < 2 {
            return None;
        }
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in centre {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k] - depth);
                hi[k] = hi[k].max(p[k] + depth);
            }
        }
        Some(Self {
            centre,
            depth,
            lo,
            hi,
        })
    }

    /// The box of each piece of it.
    fn boxes(&self) -> Vec<([f64; 2], [f64; 2])> {
        self.centre
            .windows(2)
            .map(|w| {
                (
                    [0, 1].map(|k| w[0][k].min(w[1][k]) - self.depth),
                    [0, 1].map(|k| w[0][k].max(w[1][k]) + self.depth),
                )
            })
            .collect()
    }

    /// Whether `p` is in its box (a point outside is not within).
    fn may_hold(&self, p: &[f64; 3]) -> bool {
        (0..2).all(|k| p[k] >= self.lo[k] && p[k] <= self.hi[k])
    }

    /// The station and height of `p` beside the centreline (not beyond its
    /// ends), when within the width.
    fn holds(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        if !self.may_hold(&p) {
            return None;
        }
        let (st, off) = ohl_line::route::project(self.centre, p);
        let back = ohl_line::route::point_at(self.centre, st, off);
        let beside = (back[0] - p[0]).hypot(back[1] - p[1]) < 0.01 * self.depth.max(1.0);
        (off.abs() <= self.depth && beside).then_some([st, p[2]])
    }
}

/// What a route's corridor ([`corridor`]) is made from: its centreline
/// (bits), the width (bits), the drawings (held, compared as the same
/// ones) and the LiDAR points loaded (where, how many, their revision).
struct CorridorKey {
    centre: Vec<u64>,
    depth: u64,
    points: (usize, usize, u64),
    drawings: Vec<std::sync::Arc<ohl_background::Drawing>>,
    /// The survey's codes as sorted (held: the same one).
    survey: usize,
}

impl PartialEq for CorridorKey {
    fn eq(&self, o: &Self) -> bool {
        self.centre == o.centre
            && self.depth == o.depth
            && self.points == o.points
            && self.survey == o.survey
            && self.drawings.len() == o.drawings.len()
            && self
                .drawings
                .iter()
                .zip(&o.drawings)
                .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
    }
}

/// What `corridor` would be made from now.
fn corridor_key(
    model: &Model,
    points: &[crate::model::LidarPoint],
    centre: &[[f64; 3]],
    depth: f64,
) -> CorridorKey {
    CorridorKey {
        centre: centre.iter().flatten().map(|v| v.to_bits()).collect(),
        depth: depth.to_bits(),
        points: (
            points.as_ptr() as usize,
            points.len(),
            model.revisions.points,
        ),
        drawings: model
            .backgrounds
            .drawings
            .iter()
            .map(|d| d.drawing.clone())
            .collect(),
        survey: model
            .survey
            .as_ref()
            .map_or(0, |s| std::sync::Arc::as_ptr(s) as usize),
    }
}

/// The profile drawing and what is seen in the corridor around it.
#[derive(Clone)]
pub(crate) struct Built {
    pub(crate) drawing: RouteDrawing,
    /// Survey (ground surface) points in the corridor: station, z.
    pub(crate) survey: Vec<[f64; 2]>,
    /// 3D drawing lines in the corridor: drawing, colour, (station, z).
    pub(crate) lines: Vec<(String, [u8; 3], Vec<[f64; 2]>)>,
    /// 3D drawing points in the corridor: drawing, colour, (station, z).
    pub(crate) points: Vec<(String, [u8; 3], [f64; 2])>,
    /// LiDAR points shown (of the budget loaded) in the corridor:
    /// (station, z), class, the point (mm from the model's origin); by
    /// station.
    pub(crate) lidar: Vec<LidarDrawn>,
    /// Coded survey points that are targets (O28) in the corridor:
    /// (station, z) of the target, the surveyed point's z, class, code;
    /// by station.
    pub(crate) targets: Vec<SurveyMark>,
    /// Survey points turned off (O37 part 2) in the corridor: (station,
    /// z), drawn grey; those filtered out on import are not drawn.
    pub(crate) off: Vec<[f64; 2]>,
    /// All alignments: where each begins, and its name.
    pub(crate) joints: Vec<(f64, String)>,
}

/// A coded survey point drawn in the profile (O28): (station, z) of the
/// target, the surveyed point's z, its class and code.
pub(crate) type SurveyMark = ([f64; 2], f64, u8, String);

/// The colour of survey points turned off (O37 part 2), in the profile
/// and the plan.
pub(crate) const OFF_GREY: egui::Color32 = egui::Color32::from_gray(120);

/// Most survey points drawn (more are thinned evenly).
const MAX_SURVEY: usize = 200_000;

/// The LiDAR points of a corridor read by place: those of the finest level
/// of detail of at most 4 × [`MAX_SURVEY`] points, and the share of the
/// cloud's points that is (1: all).
pub(crate) struct Placed {
    points: Vec<crate::model::LidarPoint>,
    share: f64,
    /// Those within the corridor as drawn, found on the thread that read
    /// them (2026-12-18: 0.2 s of the frame they came in on a country).
    within: Vec<LidarDrawn>,
}

/// What the points of a corridor read by place are of: the centreline
/// (bits), the line width (bits), the cloud and the points' revision.
type PlacedKey = (Vec<u64>, u64, String, u64);

/// The points read by place of each route: its id, what they were read
/// for, the points.
type PlacedRead = Vec<(String, PlacedKey, std::sync::Arc<Placed>)>;

/// Keeps of `list` those of the alignments `shown` (by `id`), the others
/// freed off the window's thread ([`crate::off_thread::dropped`]).
fn only_shown<T: Send + 'static>(
    list: &mut Vec<T>,
    id: impl Fn(&T) -> &String,
    shown: &std::collections::HashSet<&str>,
) {
    if list.iter().all(|t| shown.contains(id(t).as_str())) {
        return;
    }
    let (kept, gone): (Vec<T>, Vec<T>) = std::mem::take(list)
        .into_iter()
        .partition(|t| shown.contains(id(t).as_str()));
    *list = kept;
    crate::off_thread::dropped(gone);
}

/// Reads the points of the corridor `depth` m beside `centre` of the cloud
/// `spec`, in mm from `origin`.
///
/// Cost: a look at the list of blocks, then decoding at most 4 ×
/// [`MAX_SURVEY`] points (~50 ns each) and those of the blocks beside.
fn read_placed(spec: &str, origin: [f64; 3], centre: &[[f64; 3]], depth: f64) -> Placed {
    let read = || -> Result<Placed, String> {
        let source = ohl_pointcloud::open_source(spec)?;
        let line: Vec<[f64; 2]> = centre.iter().map(|p| [p[0], p[1]]).collect();
        // (A metre wider: a point on its edge is not lost to rounding;
        // the corridor drawn takes its own.)
        let area = ohl_lidar::Corridor::new(&[line], depth + 1.0);
        let mm = |v: f64, i: usize| ((v - origin[i]) * 1000.0).round() as i32;
        let mut points = Vec::new();
        let budget =
            ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(120));
        let (_, share) =
            source.visit_share(&area, 4 * MAX_SURVEY as u64, &budget, &mut |x, y, z, c| {
                points.push(([mm(x, 0), mm(y, 1), mm(z, 2)], c));
            })?;
        let within = Corridor::of(centre, depth)
            .map(|c| lidar_within(&c, origin, &points))
            .unwrap_or_default();
        Ok(Placed {
            points,
            share,
            within,
        })
    };
    read().unwrap_or_else(|e| {
        log::warn!("the LiDAR points along the profile not read: {e}");
        Placed {
            points: Vec::new(),
            share: 0.0,
            within: Vec::new(),
        }
    })
}

/// Said in the profile while the LiDAR points near the line are read.
pub(crate) const POINTS_READ: &str = "the LiDAR points near the line are being read: a thinned share of the cloud is shown meanwhile";

/// Said in the profile while its ground is being made: none drawn yet, or
/// the one before.
const GROUND_WAITS: [&str; 2] = [
    "the ground along the line is being drawn…",
    "the ground along the line is being drawn again: the one shown is from before the change",
];

/// What a drawing of the profile is made from besides the model
/// ([`make_drawing`]).
struct DrawingFor<'a> {
    case: usize,
    routes: &'a [ohl_line::route::AlignmentView],
    show: &'a Show,
    depth: f64,
    /// The line's drawings when kept for what is shown.
    made: Option<(Key, Vec<(usize, RouteDrawing)>)>,
    /// The points read by place so far.
    placed: &'a PlacedRead,
    /// The corridors kept, one per route (handed back with the drawing).
    corridors: Vec<(String, CorridorKey, Built)>,
}

/// A drawing of the profile made ([`make_drawing`]).
pub(crate) struct DrawingMade {
    /// The line's drawings, or why there is none.
    lines: Result<Vec<(usize, RouteDrawing)>, String>,
    /// The alignments drawn.
    parts: Vec<Part>,
    /// The corridors kept, one per route.
    corridors: Vec<(String, CorridorKey, Built)>,
    /// The points to read by place: route, key, centreline.
    missing: Vec<(String, PlacedKey, Vec<[f64; 3]>)>,
    points_note: Option<String>,
    /// The drawing (none: nothing to draw).
    built: Option<Built>,
    not_calculated: Vec<NotCalculatedAlong>,
    took: std::time::Duration,
}

/// The drawing of what the profile shows, from the model and `f`: the
/// same whichever thread makes it (the window's, or its own on a large
/// line).
fn make_drawing(model: &Model, f: DrawingFor<'_>) -> DrawingMade {
    let DrawingFor {
        case,
        routes,
        show,
        depth,
        made,
        placed,
        mut corridors,
    } = f;
    let started = std::time::Instant::now();
    let made_span = crate::perf::span("profile: drawn of the line");
    let lines = match made {
        Some((_, made)) => Ok(made),
        None => line_drawn(model, case, routes, show, depth),
    };
    let lines = match lines {
        Ok(lines) => lines,
        Err((k, e)) => {
            return DrawingMade {
                lines: Err(format!("profile of {}: {e}", routes[k].id)),
                parts: Vec::new(),
                corridors,
                missing: Vec::new(),
                points_note: None,
                built: None,
                not_calculated: Vec::new(),
                took: started.elapsed(),
            };
        }
    };
    drop(made_span);
    let _rest = crate::perf::span("profile: corridors and joined");
    let mut drawn = Vec::new();
    let mut parts = Vec::new();
    // The points read by place: those of every alignment drawn, the
    // missing ones read on a thread (meanwhile those loaded).
    let by_place = model.points_by_place();
    let mut missing: Vec<(String, PlacedKey, Vec<[f64; 3]>)> = Vec::new();
    let mut shares: Vec<f64> = Vec::new();
    let mut at = 0.0;
    for (k, d) in &lines {
        let k = *k;
        parts.push(Part {
            id: routes[k].id.clone(),
            centre: std::sync::Arc::new(d.centreline.clone()),
            at,
        });
        at += d.length;
        let placed = by_place.and_then(|spec| {
            let key: PlacedKey = (
                d.centreline.iter().flatten().map(|v| v.to_bits()).collect(),
                depth.to_bits(),
                spec.to_owned(),
                model.revisions.points,
            );
            let held = placed
                .iter()
                .find(|(id, at, _)| *id == routes[k].id && *at == key)
                .map(|p| p.2.clone());
            if held.is_none() {
                missing.push((routes[k].id.clone(), key, d.centreline.clone()));
            }
            held
        });
        if let Some(p) = &placed {
            shares.push(p.share);
        }
        let points: &[crate::model::LidarPoint] =
            placed.as_ref().map_or(&model.points, |p| &p.points);
        let ck = corridor_key(model, points, &d.centreline, depth);
        let route = &routes[k].id;
        let kept = corridors
            .iter()
            .find(|(r, key, _)| r == route && *key == ck);
        let mut b = match kept {
            Some((.., b)) => b.clone(),
            None => {
                let _s = crate::perf::span("profile: corridor found");
                let within = placed.as_ref().map(|p| &p.within[..]);
                let b = corridor(model, points, within, &d.centreline, d.length, depth);
                // One per route.
                corridors.retain(|(r, ..)| r != route);
                corridors.push((route.clone(), ck, b.clone()));
                b
            }
        };
        // What the drawings show along the line: a
        // connection beside it only within the width.
        b.drawing = {
            let _s = crate::perf::span("profile: shown of the drawing");
            d.shown(depth)
        };
        drawn.push((format!("alignment {}", routes[k].id), b));
    }
    let points_note = if !missing.is_empty() {
        Some(POINTS_READ.into())
    } else {
        shares
            .iter()
            .copied()
            .fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.min(s))))
            .filter(|s| *s < 1.0)
            .map(|s| {
                format!(
                    "LiDAR points near the line: about 1 in {:.0} of the cloud's (a \
                     level of detail), at most {MAX_SURVEY} drawn",
                    1.0 / s.max(1e-9)
                )
            })
    };
    let joining = crate::perf::span("profile: joined");
    let built = joined(drawn).map(|mut built| {
        // By station: those of the view found by bisection.
        stable_sort_on_every_core(&mut built.lidar, |a, b| a.0[0].total_cmp(&b.0[0]));
        built.targets.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        built.off.sort_by(|a, b| a[0].total_cmp(&b[0]));
        built
    });
    drop(joining);
    let not_calculated = match &built {
        Some(built) => {
            let _s = crate::perf::span("profile: not calculated along");
            not_calculated_along(model, case, &built.drawing)
        }
        None => Vec::new(),
    };
    DrawingMade {
        lines: Ok(lines),
        parts,
        corridors,
        missing,
        points_note,
        built,
        not_calculated,
        took: started.elapsed(),
    }
}

/// The routes of `show` drawn from the line solved in `case` (without the
/// ground): the drawings of the profile, before the corridors.
fn line_drawn(
    model: &Model,
    case: usize,
    routes: &[ohl_line::route::AlignmentView],
    show: &Show,
    depth: f64,
) -> Result<Vec<(usize, ohl_drawing::RouteDrawing)>, (usize, String)> {
    let solved = model.cases.get(case);
    let shapes = model.shapes_shown_ref(case);
    let options = ohl_drawing::Options {
        side_offsets: side_offsets(depth),
        ..ohl_drawing::Options::default()
    };
    let wanted: Vec<usize> = (0..routes.len())
        .filter(|&k| match show {
            Show::Route(r) => &routes[k].route == r,
            Show::Alignment(a) => &routes[k].id == a,
            Show::All => true,
        })
        .collect();
    // The line looked up once for all of them (2026-12-17: each
    // alignment searched the whole line, 80 s on a country
    // network).
    model.line_indexed(|| {
        // The line's systems and circuits: kept while the line
        // is the same.
        let electrical = model.kept.profile_electrical.get(model.line_version, || {
            let _s = crate::perf::span("profile: systems and circuits");
            std::sync::Arc::new(ohl_drawing::Electrical::of(&model.line))
        });
        let whole = {
            let _s = crate::perf::span("profile: the line looked up");
            ohl_drawing::Whole::with(
                &model.line,
                shapes,
                solved.map_or(&[][..], |s| &s.jumpers),
                electrical,
            )
        };
        wanted
            .into_iter()
            .map(|k| {
                // (Without the ground: `take_ground`.)
                let mut d = {
                    let _s = crate::perf::span("profile: route drawn");
                    whole
                        .build(&routes[k], None, &[], &options)
                        .map_err(|e| (k, e))?
                };
                let _s = crate::perf::span("profile: members along");
                crate::scene::set_drawn_members(&mut d, &model.line, &model.bodies);
                Ok((k, d))
            })
            .collect::<Result<Vec<_>, _>>()
    })
}

/// What `f` gives for each of `items`, in their order, worked out on every
/// core (a point is projected on every stretch of the centreline: 2026-12-17,
/// a second and more for a long line on one).
fn on_every_core<T: Sync, U: Send>(items: &[T], f: impl Fn(&T) -> Option<U> + Sync) -> Vec<U> {
    let per = items.len().div_ceil(ohl_core::parallel::count()).max(1_000);
    ohl_core::parallel::map_by_parts(items, per, f)
        .into_iter()
        .flatten()
        .collect()
}

/// `items` sorted as `sort_by(cmp)` sorts them (stable: of those equal,
/// the first first), parts sorted on every core and merged (2026-12-19:
/// the LiDAR points of a corridor, 50 ms on one).
fn stable_sort_on_every_core<T: Send + Clone>(
    items: &mut Vec<T>,
    cmp: impl Fn(&T, &T) -> std::cmp::Ordering + Sync,
) {
    /// Fewer than this: sorted on one core.
    const FEW: usize = 50_000;
    let threads = ohl_core::parallel::count();
    if items.len() < FEW || threads < 2 {
        items.sort_by(cmp);
        return;
    }
    let per = items.len().div_ceil(threads);
    let cmp = &cmp;
    std::thread::scope(|s| {
        for part in items.chunks_mut(per) {
            s.spawn(move || part.sort_by(cmp));
        }
    });
    // The sorted parts merged pairwise, the earlier part's first when
    // equal (as the sort of the whole keeps them).
    let mut runs: Vec<std::ops::Range<usize>> = (0..items.len())
        .step_by(per)
        .map(|a| a..(a + per).min(items.len()))
        .collect();
    let mut from = std::mem::take(items);
    while runs.len() > 1 {
        let mut to = Vec::with_capacity(from.len());
        let mut merged = Vec::with_capacity(runs.len().div_ceil(2));
        for pair in runs.chunks(2) {
            let start = to.len();
            match pair {
                [a, b] => {
                    let (mut i, mut j) = (a.start, b.start);
                    while i < a.end && j < b.end {
                        if cmp(&from[j], &from[i]) == std::cmp::Ordering::Less {
                            to.push(from[j].clone());
                            j += 1;
                        } else {
                            to.push(from[i].clone());
                            i += 1;
                        }
                    }
                    to.extend_from_slice(&from[i..a.end]);
                    to.extend_from_slice(&from[j..b.end]);
                }
                [a] => to.extend_from_slice(&from[a.clone()]),
                _ => unreachable!("pairs"),
            }
            merged.push(start..to.len());
        }
        from = to;
        runs = merged;
    }
    *items = from;
}

/// The LiDAR points of `points` (in mm from `origin`) within the corridor,
/// thinned to [`MAX_SURVEY`], as (station, offset), class, point.
fn lidar_within(
    within: &Corridor,
    origin: [f64; 3],
    points: &[crate::model::LidarPoint],
) -> Vec<LidarDrawn> {
    let (lo, hi) = (within.lo, within.hi);
    // The LiDAR points loaded (thinned to the point budget), each class
    // as in the other views.
    let near_lidar: Vec<&crate::model::LidarPoint> = points
        .iter()
        .filter(|(q, _)| {
            let (x, y) = (
                origin[0] + f64::from(q[0]) / 1000.0,
                origin[1] + f64::from(q[1]) / 1000.0,
            );
            x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1]
        })
        .collect();
    let stride = near_lidar.len().div_ceil(MAX_SURVEY).max(1);
    let near_lidar: Vec<&crate::model::LidarPoint> =
        near_lidar.into_iter().step_by(stride).collect();
    on_every_core(&near_lidar, |(q, c)| {
        let p = [0, 1, 2].map(|k| origin[k] + f64::from(q[k]) / 1000.0);
        Some((within.holds(p)?, *c, *q))
    })
}

/// A LiDAR point in the profile: (station, height), class, the point.
type LidarDrawn = ([f64; 2], u8, [i32; 3]);

/// What lies within `depth` (the line width) of the centreline `centre`
/// (`length` long): the LiDAR points loaded (`lidar`: those of them
/// within, already found), the 3D lines and points of the drawings (the
/// ground's: [`Along`]).
fn corridor(
    model: &Model,
    points: &[crate::model::LidarPoint],
    lidar: Option<&[LidarDrawn]>,
    centre: &[[f64; 3]],
    length: f64,
    depth: f64,
) -> Built {
    let mut out = Built {
        drawing: RouteDrawing {
            route: String::new(),
            name: String::new(),
            length,
            centreline: Vec::new(),
            stations: Vec::new(),
            stationings: Vec::new(),
            structures: Vec::new(),
            ground: Vec::new(),
            sides: Vec::new(),
            wires: Vec::new(),
            circuits: Vec::new(),
            isoclearance: Vec::new(),
            markers: Vec::new(),
            alignment: Vec::new(),
            ..RouteDrawing::default()
        },
        survey: Vec::new(),
        lines: Vec::new(),
        points: Vec::new(),
        lidar: Vec::new(),
        targets: Vec::new(),
        off: Vec::new(),
        joints: Vec::new(),
    };
    let Some(within) = Corridor::of(centre, depth) else {
        return out;
    };
    let inside = |p: [f64; 3]| within.holds(p);
    out.lidar = match lidar {
        Some(l) => l.to_vec(),
        None => lidar_within(&within, model.origin, points),
    };
    // The coded survey points that are targets (O28), by station.
    if let Some(s) = &model.survey {
        out.targets = s
            .split
            .targets
            .iter()
            .filter(|t| t.is_object())
            .filter_map(|t| {
                let at = inside(t.xyz)?;
                Some((at, t.xyz[2] - t.height, t.class, t.code.to_string()))
            })
            .collect();
        out.targets.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        // Turned off (O37 part 2): grey; filtered out: not drawn.
        if let Some((_, kept)) = &s.kept {
            out.off = kept
                .points
                .iter()
                .filter(|p| p.state == ohl_session::survey::State::Off)
                .filter_map(|p| inside(p.xyz))
                .collect();
        }
    }
    for d in &model.backgrounds.drawings {
        let name = &d.info.name;
        for l in &d.drawing.lines {
            // Flat (2D) drawings have no heights to show.
            if l.points.iter().all(|p| p[2] == 0.0) {
                continue;
            }
            let mut run: Vec<[f64; 2]> = Vec::new();
            for p in &l.points {
                match inside(*p) {
                    Some(q) => run.push(q),
                    None if run.len() > 1 => {
                        out.lines
                            .push((name.clone(), l.color, std::mem::take(&mut run)))
                    }
                    None => run.clear(),
                }
            }
            if run.len() > 1 {
                out.lines.push((name.clone(), l.color, run));
            }
        }
        for m in &d.drawing.points {
            if m.at[2] != 0.0
                && let Some(q) = inside(m.at)
            {
                out.points.push((name.clone(), m.color, q));
            }
        }
    }
    out
}

/// `b` moved `ds` along the stations.
fn shifted(mut b: Built, ds: f64) -> Built {
    let d = &mut b.drawing;
    for run in d
        .ground
        .iter_mut()
        .chain(d.sides.iter_mut().flat_map(|s| &mut s.1))
    {
        for p in run {
            p[0] += ds;
        }
    }
    for w in &mut d.wires {
        for p in &mut w.points {
            p[0] += ds;
        }
    }
    for m in &mut d.structures {
        m.station += ds;
        for p in m
            .attachments
            .iter_mut()
            .chain(m.sticks.iter_mut().flatten())
            .chain(m.members.iter_mut().flatten())
            .chain(m.pole.iter_mut().flatten())
        {
            p[0] += ds;
        }
    }
    for s in &mut d.stations {
        s.station += ds;
    }
    for s in &mut d.stationings {
        s.0 += ds;
    }
    for m in &mut d.markers {
        m.0[0] += ds;
    }
    for p in b
        .survey
        .iter_mut()
        .chain(b.points.iter_mut().map(|x| &mut x.2))
        .chain(b.lidar.iter_mut().map(|x| &mut x.0))
        .chain(b.targets.iter_mut().map(|x| &mut x.0))
        .chain(b.off.iter_mut())
    {
        p[0] += ds;
    }
    for p in &mut b.drawing.alignment {
        p.station += ds;
    }
    for l in &mut b.lines {
        for p in &mut l.2 {
            p[0] += ds;
        }
    }
    b
}

/// The alignments one after the other: each begins where the one before
/// ends (its first station after the last of the one before).
fn joined(parts: Vec<(String, Built)>) -> Option<Built> {
    let mut iter = parts.into_iter();
    let (name, first) = iter.next()?;
    let mut out = first;
    // Each by its drawing's name, else (an alignment without a name: one
    // made by New alignment) its id, from the name it joins with.
    let named = |d: &str, joint: &str| {
        if d.trim().is_empty() {
            joint.trim_start_matches("alignment ").to_owned()
        } else {
            d.to_owned()
        }
    };
    let mut names = vec![named(&out.drawing.name, &name)];
    out.joints.push((0.0, name));
    for (name, b) in iter {
        let at = out.drawing.length;
        let b = shifted(b, at);
        names.push(named(&b.drawing.name, &name));
        out.joints.push((at, name));
        let (d, e) = (&mut out.drawing, b.drawing);
        d.length += e.length;
        d.centreline.extend(e.centreline);
        d.stations.extend(e.stations);
        d.stationings.extend(e.stationings);
        d.structures.extend(e.structures);
        d.ground.extend(e.ground);
        for (off, prof) in e.sides {
            match d.sides.iter_mut().find(|s| s.0 == off) {
                Some(s) => s.1.extend(prof),
                None => d.sides.push((off, prof)),
            }
        }
        d.wires.extend(e.wires);
        d.markers.extend(e.markers);
        d.alignment.extend(e.alignment);
        out.survey.extend(b.survey);
        out.lidar.extend(b.lidar);
        out.targets.extend(b.targets);
        out.off.extend(b.off);
        out.lines.extend(b.lines);
        out.points.extend(b.points);
    }
    out.drawing.name = format!("All alignments ({})", names.join(", "));
    Some(out)
}

impl ProfileView {
    /// The alignment and station of the last right-click, if on one.
    pub fn cut_at(&self) -> Option<(String, f64)> {
        self.cut_at.clone()
    }

    /// The LiDAR points dotted in the last frame: where, and the point
    /// (tests).
    #[cfg(test)]
    pub fn lidar_dots(&self) -> &[(egui::Pos2, crate::model::LidarPoint)] {
        &self.lidar_dots
    }

    /// The pieces of the lines on the ground drawn along the profile, by
    /// side: left, right (tests).
    #[cfg(test)]
    pub fn ground_profiles(&self) -> [usize; 2] {
        let mut n = [0; 2];
        for (side, pieces) in self.ground_along.iter().flat_map(|g| &g.2) {
            n[usize::from(*side == crate::ground_lines::Side::Right)] += pieces.len();
        }
        n
    }

    /// Draws what Checks › Vegetation found (nothing: the default).
    pub fn set_vegetation(&mut self, overlay: crate::vegetation::Overlay) {
        self.vegetation = overlay;
        self.vegetation_serial += 1;
    }

    /// Shows stations `range` (tests).
    #[cfg(test)]
    pub fn set_range(&mut self, range: [f64; 2]) {
        self.range = Some(range);
    }

    /// The line changed by a step of a drag: the drawing is made again at
    /// once where that is quick; else once the drag rests, so that the
    /// other views follow the pointer (2026-12-17: over a second a step on
    /// a country network).
    pub fn dragged(&mut self) {
        if self.drawing.is_some() && self.took > QUICK {
            self.outdated = Some(None);
        } else {
            self.invalidate();
        }
    }

    /// The line or its solves changed (not by a drag): the drawing made
    /// again, in a frame with time for it where it takes long (a large
    /// line, [`crate::frame_work`]), the one of before shown until then.
    pub fn changed(&mut self) {
        if self.drawing.is_some() && self.took > QUICK {
            self.stale = true;
            self.rest_waits = false;
            self.made = None;
            self.piece = None;
            self.failed = None;
        } else {
            self.invalidate();
        }
    }

    /// Whether its drawing is being made off the window's thread (the
    /// benchmarks and tests wait for it).
    #[cfg(test)]
    pub fn pending(&self) -> bool {
        self.piece.is_some()
    }

    /// Forgets the drawing (after the model or case changed).
    pub fn invalidate(&mut self) {
        self.piece = None;
        self.failed = None;
        self.stale = false;
        self.rest_waits = false;
        // (Freed off the window's thread on a large line.)
        crate::off_thread::dropped(self.made.take());
        self.outdated = None;
        crate::off_thread::dropped(self.drawing.take());
        self.extent = None;
        self.back = None;
        self.wires = None;
    }

    /// Shows the view.
    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        case: usize,
        selection: &mut Selection,
        snaps: &crate::selection::Snaps,
        drawings: &mut crate::drawings::Drawings,
        buttons: (egui::PointerButton, egui::PointerButton),
    ) -> Option<crate::selection::Use> {
        let _span = crate::perf::span("profile");
        self.sheets_drawn.clear();
        let routes = {
            let _s = crate::perf::span("profile: alignments");
            model.alignment_views()
        };
        if routes.is_empty() {
            ui.label(
                "No alignment yet: define the route, then draw its alignment (New alignment tool).",
            );
            return None;
        }
        let has = |r: &str| routes.iter().any(|a| a.route == r);
        let valid = |s: &Show| match s {
            Show::Route(r) => has(r),
            Show::Alignment(a) => routes.iter().any(|x| &x.id == a),
            Show::All => true,
        };
        if !self.show.as_ref().is_some_and(valid) {
            self.show = Some(default_show(model, &routes));
        }
        let show = self.show.clone().expect("chosen above");
        {
            let _s = crate::perf::span("profile: header");
            self.header_ui(ui, model, &routes, &show, drawings);
        }
        // The line width: the drawings' (one setting).
        let depth = drawings.line_width();
        {
            let _span = crate::perf::span("profile: build");
            self.build(ui, model, case, &routes, &show, depth)?;
        }
        {
            let _span = crate::perf::span("profile: ground");
            self.take_ground(ui.ctx(), model, depth);
        }
        let sheets_span = crate::perf::span("profile: sheets");
        let (sheets, curves) = sheet_preview(
            ui,
            drawings,
            model,
            case,
            &self.drawing.as_ref().expect("built").1,
        );
        drop(sheets_span);
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let width = f64::from(rect.width()).max(1.0);
        let height = f64::from(rect.height()).max(1.0);
        // A fixed ratio: pixels per metre of height, from the stations'.
        let ratio = model.profile_ratio.filter(|k| *k > 0.0);
        let placing = crate::perf::span("profile: view placed");
        let ([s0, s1], area_done) = self.navigate(ui, &response, rect, width, ratio, buttons);
        let (z0, z1) = self.heights_shown(&[s0, s1], ratio, width, height);
        drop(placing);
        self.shown = Some(([s0, s1], [z0, z1], [width, height]));
        self.rect = Some(rect);
        let fr = Frame {
            rect,
            s0,
            s1,
            z0,
            z1,
            width,
        };
        let painter = ui.painter_at(rect);
        let first = crate::perf::span("profile: grid, vegetation, marks");
        paint_grid(&painter, &fr);
        self.paint_vegetation(&painter, &fr, depth);
        self.paint_marks(&painter, &fr, depth);
        drop(first);
        let view_key: ViewKey = [
            s0.to_bits(),
            s1.to_bits(),
            z0.to_bits(),
            z1.to_bits(),
            u64::from(rect.min.x.to_bits()),
            u64::from(rect.min.y.to_bits()),
            u64::from(rect.max.x.to_bits()),
            u64::from(rect.max.y.to_bits()),
        ];
        {
            let _s = crate::perf::span("profile: corridor painted");
            self.paint_corridor(&painter, &fr, model, view_key);
        }
        let span = crate::perf::span("profile: ground lines");
        self.paint_ground_lines(&painter, &fr, model);
        drop(span);
        {
            let _s = crate::perf::span("profile: joints painted");
            self.paint_joints(&painter, &fr);
        }
        {
            let _s = crate::perf::span("profile: structures painted");
            self.paint_structures(&painter, &fr, model, selection);
        }
        {
            let _s = crate::perf::span("profile: wires painted");
            self.paint_wires(&painter, &fr, model, case, selection, view_key);
        }
        let last = crate::perf::span("profile: sheets and title");
        self.paint_sheets(&painter, &fr, sheets, curves);
        self.paint_title(&painter, &fr, ratio);
        drop(last);
        if let Some(note) = &self.points_note {
            painter.text(
                rect.center_top() + egui::vec2(0.0, 40.0),
                egui::Align2::CENTER_TOP,
                note,
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        }
        if self.ground_refused {
            painter.text(
                rect.center_top() + egui::vec2(0.0, 24.0),
                egui::Align2::CENTER_TOP,
                "The ground is not drawn: it was not made (the status bar says why)",
                egui::FontId::proportional(12.0),
                ui.visuals().warn_fg_color,
            );
        }
        if let Some(not) = &self.ground_not {
            // (On a ground of its own: names of structures lie there.)
            let words = painter.layout_no_wrap(
                format!("The ground is not drawn: {}", not.why),
                egui::FontId::proportional(12.0),
                ui.visuals().warn_fg_color,
            );
            let at = rect.center_top() + egui::vec2(-words.size().x / 2.0, 56.0);
            let behind = egui::Rect::from_min_size(at, words.size()).expand(4.0);
            painter.rect_filled(behind, 2.0, ui.visuals().extreme_bg_color);
            painter.galley(at, words, ui.visuals().warn_fg_color);
        }
        if model.ground_not_chosen {
            // (Under the other lines about the ground, where there is one.)
            let down = match self.ground_waits || self.ground_refused {
                true => 76.0,
                false => 28.0,
            };
            let colour = ui.visuals().error_fg_color;
            let words = painter.layout_no_wrap(
                crate::check_ground::NOT_CHOSEN_SHORT.to_owned(),
                egui::FontId::proportional(12.0),
                colour,
            );
            let at = rect.center_top() + egui::vec2(-words.size().x / 2.0, down);
            let behind = egui::Rect::from_min_size(at, words.size()).expand(4.0);
            painter.rect_filled(behind, 2.0, ui.visuals().extreme_bg_color);
            painter.galley(at, words, colour);
        }
        if self.ground_waits {
            let before = &self.drawing.as_ref().expect("built").1.drawing.ground;
            painter.text(
                rect.center_top() + egui::vec2(0.0, 24.0),
                egui::Align2::CENTER_TOP,
                GROUND_WAITS[usize::from(!before.is_empty())],
                egui::FontId::proportional(12.0),
                ui.visuals().warn_fg_color,
            );
        }
        let pointer = crate::perf::span("profile: pointer");
        self.hover_and_measure(ui, &response, &fr, snaps);
        self.area_ui(ui, &fr, area_done);
        let used = self.clicks(ui, &response, &fr, snaps, selection, buttons);
        drop(pointer);
        self.snap_hover.paint(&painter);
        used
    }

    /// The bar above the view: what the profile is of, the line width,
    /// the sheet preview's menu.
    fn header_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        routes: &[ohl_line::route::AlignmentView],
        show: &Show,
        drawings: &mut crate::drawings::Drawings,
    ) {
        ui.horizontal(|ui| {
            ui.label("Profile of");
            let label = match show {
                Show::Route(r) => format!("route {r}"),
                Show::Alignment(a) => format!("alignment {a}"),
                Show::All => ALL.1.to_owned(),
            };
            let rows = shows(ui.ctx(), model, routes);
            let key = show.key();
            let how = crate::object_list::Choose {
                current: Some(&key),
                first: if routes.len() > 1 { &[ALL] } else { &[] },
                note: "Not on the routes worked on: the profile shows it all the same; its \
                       wires are drawn from their stringing data, not calculated",
            };
            let (picked, r) =
                crate::object_list::combo(ui, "profile-route", &rows, label, None, how);
            if let Some(key) = picked {
                self.show = Some(Show::of_key(&key));
                self.range = None;
            }
            r.on_hover_text(
                "A route: its alignments one after the other, in their order; or one alignment \
                 alone",
            );
            ui.separator();
            ui.label("line width ±");
            let mut width = drawings.line_width();
            if ui
                .add(
                    egui::DragValue::new(&mut width)
                        .range(crate::drawings::LINE_WIDTHS)
                        .speed(0.5)
                        .max_decimals(1)
                        .suffix(" m"),
                )
                .on_hover_text(crate::drawings::LINE_WIDTH_HELP)
                .changed()
            {
                drawings.set_line_width(width);
            }
            ui.separator();
            // Ticks keep it open.
            crate::menu::options_menu(ui, "Profile sheets", |ui| drawings.preview_menu(ui));
            ui.separator();
            crate::help::guide_button(ui, "Profile", HELP);
        });
    }

    /// Makes the drawing of what is shown when it is not the one kept
    /// (none: an alignment has no profile, said in the view). On a large
    /// line it is made off the window's thread ([`crate::off_thread`]),
    /// the drawing of before shown until it is there.
    fn build(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        case: usize,
        routes: &std::sync::Arc<[ohl_line::route::AlignmentView]>,
        show: &Show,
        depth: f64,
    ) -> Option<()> {
        let key = (show.clone(), case, depth.to_bits());
        let off = crate::off_thread::wanted_for(model);
        // After a change (a large line): the line's drawings in a frame,
        // the rest in another, the drawing of before shown until then
        // (made off the window's thread: all of it in one piece).
        if self.stale && !off {
            if crate::frame_work::may_start() {
                self.stale = false;
                match line_drawn(model, case, routes, show, depth) {
                    Ok(made) if self.drawing.is_some() => {
                        self.made = Some((key.clone(), made));
                        self.rest_waits = true;
                    }
                    _ => self.invalidate(),
                }
            }
            ui.ctx().request_repaint();
        }
        if self.rest_waits {
            if crate::frame_work::may_start() {
                let made = self.made.take();
                self.invalidate();
                self.made = made;
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(at) = &mut self.outdated {
            let at = at.get_or_insert_with(std::time::Instant::now);
            match RESTED.checked_sub(at.elapsed()) {
                Some(left) if !left.is_zero() => ui.ctx().request_repaint_after(left),
                _ if off => {
                    self.outdated = None;
                    self.stale = true;
                }
                _ => self.invalidate(),
            }
        }
        // The points read by place came: drawn with them.
        if let Some(job) = &self.placed_job {
            match job.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.placed_job = None,
                Ok(read) => {
                    self.placed_job = None;
                    for p in read {
                        self.placed.retain(|q| q.0 != p.0);
                        self.placed.push(p);
                    }
                    // The line's drawings as they are (a change of the
                    // line since forgot them; one waiting for a drag to
                    // rest is made now).
                    let made = self.made.take().filter(|_| self.outdated.is_none());
                    if off && self.drawing.is_some() {
                        // (The drawing of before shown until then.)
                        self.outdated = None;
                        self.stale = true;
                    } else {
                        self.invalidate();
                    }
                    self.made = made;
                }
            }
        }
        let wanted = self.drawing.as_ref().is_none_or(|(k, _)| *k != key) || (off && self.stale);
        if !wanted {
            self.piece = None;
            return Some(());
        }
        if let Some((k, why)) = &self.failed
            && *k == key
        {
            ui.label(why.as_str());
            return None;
        }
        self.outdated = None;
        let kept = self.made.take().filter(|(k, _)| *k == key);
        #[cfg(test)]
        let kept_used = kept.is_some();
        let made = if off {
            // Off the window's thread: taken when it is there and still
            // for what is shown (a change since dropped it, [`Self::changed`]).
            // (Taken in a frame with time for it: its painting takes
            // 50-70 ms on a country.)
            let polled = self.piece.as_ref().filter(|p| p.key == key).map(|p| {
                if crate::frame_work::may_start() {
                    p.poll()
                } else {
                    ui.ctx().request_repaint();
                    None
                }
            });
            match polled {
                Some(Some(Some(made))) => {
                    self.piece = None;
                    self.stale = false;
                    made
                }
                Some(None) => {
                    self.made = kept;
                    return self.drawing.is_some().then_some(()).or_else(|| {
                        ui.label("Drawing the profile…");
                        None
                    });
                }
                // None under way (or its thread ended without it: started
                // again).
                other => {
                    crate::off_thread::dropped(other);
                    let _s = crate::perf::span("profile: started");
                    #[cfg(test)]
                    {
                        self.made_kept += usize::from(kept_used);
                    }
                    let copy = model.shared_copy();
                    let (routes, show) = (routes.clone(), show.clone());
                    let placed = self.placed.clone();
                    let corridors = std::mem::take(&mut self.corridors);
                    self.piece = Some(crate::off_thread::Piece::start(
                        ui.ctx(),
                        key.clone(),
                        move |_| {
                            Some(make_drawing(
                                &copy,
                                DrawingFor {
                                    case,
                                    routes: &routes,
                                    show: &show,
                                    depth,
                                    made: kept,
                                    placed: &placed,
                                    corridors,
                                },
                            ))
                        },
                    ));
                    return self.drawing.is_some().then_some(()).or_else(|| {
                        ui.label("Drawing the profile…");
                        None
                    });
                }
            }
        } else {
            #[cfg(test)]
            {
                self.made_kept += usize::from(kept_used);
            }
            let inputs = DrawingFor {
                case,
                routes,
                show,
                depth,
                made: kept,
                placed: &self.placed,
                corridors: std::mem::take(&mut self.corridors),
            };
            make_drawing(model, inputs)
        };
        self.take_drawing(ui, model, key, made)
    }

    /// The drawing made ([`make_drawing`]) taken: shown from now on, the
    /// points it misses read on a thread (meanwhile those loaded).
    fn take_drawing(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        key: Key,
        made: DrawingMade,
    ) -> Option<()> {
        let _s = crate::perf::span("profile: drawing taken");
        // (What it replaces freed off the window's thread on a large line,
        // [`crate::off_thread::dropped`]: up to 85 ms on a country,
        // 2026-12-21.)
        crate::off_thread::dropped(std::mem::replace(&mut self.corridors, made.corridors));
        let lines = match made.lines {
            Ok(lines) => lines,
            Err(why) => {
                ui.label(why.as_str());
                self.failed = Some((key, why));
                return None;
            }
        };
        crate::off_thread::dropped(self.made.replace((key.clone(), lines)));
        crate::off_thread::dropped(std::mem::replace(&mut self.parts, made.parts));
        self.parts_for = Some(key.0.clone());
        // What was kept for the alignments no longer drawn let go
        // (2026-12-21: on a country, a far route's corridors, ground and
        // points read held with the first one's, 460 MB instead of 301 MB);
        // made again the same if they are drawn again.
        let shown: std::collections::HashSet<&str> =
            self.parts.iter().map(|p| p.id.as_str()).collect();
        only_shown(&mut self.corridors, |c| &c.0, &shown);
        only_shown(&mut self.grounds, |g| &g.0, &shown);
        only_shown(&mut self.placed, |p| &p.0, &shown);
        self.points_note = made.points_note;
        let missing = made.missing;
        if !missing.is_empty() && self.placed_job.is_none() {
            let (tx, rx) = std::sync::mpsc::channel();
            let ctx = ui.ctx().clone();
            let origin = model.origin;
            let depth = f64::from_bits(key.2);
            crate::off_thread::spawn("profile points read", None, move || {
                let read = missing
                    .into_iter()
                    .map(|(id, key, centre)| {
                        let p = read_placed(&key.2, origin, &centre, depth);
                        (id, key, std::sync::Arc::new(p))
                    })
                    .collect();
                let _ = tx.send(read);
                ctx.request_repaint();
            });
            self.placed_job = Some(rx);
            #[cfg(test)]
            {
                self.placed_threads.0 += 1;
                self.placed_threads.1 |= self.points_note.as_deref() == Some(POINTS_READ);
            }
        }
        let built = made.built?;
        crate::off_thread::dropped(std::mem::replace(
            &mut self.not_calculated,
            made.not_calculated,
        ));
        crate::off_thread::dropped(self.drawing.replace((key, built)));
        self.drawing_serial += 1;
        self.took = made.took;
        self.extent = None;
        self.back = None;
        self.wires = None;
        Some(())
    }

    /// Puts the ground of now into the drawing. It is made apart from the
    /// line, as it takes nothing of it but the centreline (2026-12-17):
    /// the one of a large surface on a thread, 2 s without an answer from
    /// the window before. Meanwhile the one made before is drawn, if any,
    /// and the view says so ([`GROUND_WAITS`]).
    fn take_ground(&mut self, ctx: &egui::Context, model: &Model, depth: f64) {
        use std::sync::Arc;
        use std::sync::mpsc::TryRecvError;
        let of = model
            .ground
            .as_ref()
            .map_or_else(std::sync::Weak::new, Arc::downgrade);
        let room = crate::lidar_edit::Room::now();
        let mut failed = None;
        if let Some(mut job) = self.ground_job.take() {
            let ended = loop {
                match job.made.try_recv() {
                    Ok(Ok(m)) => {
                        job.left -= 1;
                        self.grounds.retain(|g| g.0 != m.0);
                        self.grounds.push(m);
                    }
                    Ok(Err(why)) => failed = Some(why),
                    Err(TryRecvError::Empty) => break false,
                    Err(TryRecvError::Disconnected) => break true,
                }
            };
            if ended && job.left > 0 && failed.is_none() {
                failed = Some("the work stopped".to_owned());
            }
            // (Of a ground no longer there: stopped, as it holds the pieces
            // of that one and makes more of them; what is still missing is
            // made on the one of now.)
            // The same for alignments no longer shown.
            let shown = self.parts.iter().any(|p| job.ids.contains(&p.id));
            if !shown || !std::sync::Weak::ptr_eq(&job.of, &of) {
                failed = None;
            } else if !ended && failed.is_none() {
                self.ground_job = Some(job);
            }
        }
        if let Some(why) = failed {
            self.ground_not = Some(NotMade {
                drawing: self.drawing_serial,
                of: of.clone(),
                room,
                routes: model.work_routes.clone(),
                why,
            });
        }
        // (Tried again where something it depended on is another.)
        if self.ground_not.as_ref().is_some_and(|n| {
            !(n.drawing == self.drawing_serial
                && std::sync::Weak::ptr_eq(&n.of, &of)
                && n.room == room
                && n.routes == model.work_routes)
        }) {
            self.ground_not = None;
            self.ground_done = None;
        }
        let refused = matches!(model.ground_wait, Some(crate::model::GroundWait::Failed(_)));
        // (Refused before and no longer: asked for now.)
        if let Some((serial, done)) = &self.ground_done
            && *serial == self.drawing_serial
            && std::sync::Weak::ptr_eq(done, &of)
            && self.ground_refused <= refused
        {
            return;
        }
        // Not made again on another ground for alignments no longer to be
        // shown (2026-12-21: after a far route applied, the pieces of the
        // ground let go along the route of before made again for them,
        // 107 on a country): the ground drawn kept until the drawing of
        // what is to be shown comes.
        if self.to_show_other().is_some() && self.ground_in.is_some() {
            return;
        }
        self.ground_waits = false;
        self.ground_refused = false;
        self.ground_depth = depth;
        let mut now: Vec<Option<Arc<Along>>> = Vec::new();
        if let Some(g) = &model.ground {
            let mut missing: Vec<Missing> = Vec::new();
            for p in &self.parts {
                let key = GroundKey {
                    centre: p.centre.iter().flatten().map(|v| v.to_bits()).collect(),
                    depth: depth.to_bits(),
                    of: of.clone(),
                    number: g.ground_number(),
                };
                if !self
                    .grounds
                    .iter()
                    .any(|(id, k, _)| *id == p.id && *k == key)
                {
                    missing.push((p.id.clone(), p.centre.clone(), key));
                }
            }
            let asked: Vec<String> = missing.iter().map(|m| m.0.clone()).collect();
            if !missing.is_empty() && !g.is_part() && g.num_points() <= SMALL_GROUND {
                for (id, centre, key) in missing {
                    let along = Arc::new(Along::of(&centre, depth, g));
                    self.grounds.retain(|g| g.0 != id);
                    self.grounds.push((id, key, along));
                }
            } else if !missing.is_empty() && refused {
                self.ground_refused = true;
                self.ground_job = None;
            } else if !missing.is_empty() && self.ground_not.is_none() {
                // (One at a time: what changed meanwhile comes after it; and
                // after the pieces near the routes worked on, whose making
                // first lets go of those no longer needed.)
                let making = g.is_part()
                    && matches!(model.ground_wait, Some(crate::model::GroundWait::Making));
                if self.ground_job.is_some() || making {
                    self.ground_waits = true;
                } else if let Some(why) =
                    crate::lidar_edit::beyond_the_room(model, g, &self.parts_boxes(depth), room)
                {
                    self.ground_not = Some(NotMade {
                        drawing: self.drawing_serial,
                        of: of.clone(),
                        room,
                        routes: model.work_routes.clone(),
                        why,
                    });
                } else {
                    self.ground_waits = true;
                    let (tx, rx) = std::sync::mpsc::channel();
                    let stop = crate::lidar_edit::StopAtEnd::default();
                    let (ctx, on, token) = (ctx.clone(), g.clone(), stop.0.clone());
                    self.ground_job = Some(GroundJob {
                        made: rx,
                        ids: asked.clone(),
                        left: missing.len(),
                        of: of.clone(),
                        _stop: stop,
                    });
                    crate::off_thread::spawn("profile ground", None, move || {
                        make_along(missing, depth, &on, &token, &|made| {
                            let taken = tx.send(made).is_ok();
                            ctx.request_repaint();
                            taken
                        });
                        // (The ground let go before the window looks.)
                        drop((on, tx));
                        ctx.request_repaint();
                    });
                    #[cfg(test)]
                    {
                        self.ground_threads += 1;
                    }
                }
            }
            // (Said not to be drawn: nor is the one made before, at another
            // width or on another ground.)
            if self.ground_refused || self.ground_not.is_some() {
                self.grounds.retain(|g| !asked.contains(&g.0));
            }
            let made = |p: &Part| {
                self.grounds
                    .iter()
                    .find(|(id, ..)| *id == p.id)
                    .map(|(.., a)| a.clone())
            };
            now = self.parts.iter().map(made).collect();
        } else {
            self.grounds.clear();
        }
        self.ground_done = (!self.ground_waits).then_some((self.drawing_serial, of));
        let of_now = now
            .iter()
            .map(|a| a.as_ref().map(|a| Arc::as_ptr(a) as usize))
            .collect();
        let of_now = Some((self.drawing_serial, of_now));
        if self.ground_in == of_now {
            return;
        }
        self.ground_in = of_now;
        let Some((_, built)) = &mut self.drawing else {
            return;
        };
        let moved = |runs: &ohl_drawing::Profile, ds: f64| -> ohl_drawing::Profile {
            runs.iter()
                .map(|r| r.iter().map(|p| [p[0] + ds, p[1]]).collect())
                .collect()
        };
        built.drawing.ground.clear();
        built.drawing.sides.clear();
        built.survey.clear();
        for (p, a) in self.parts.iter().zip(&now) {
            let Some(a) = a else { continue };
            built.drawing.ground.extend(moved(&a.ground, p.at));
            for (off, runs) in &a.sides {
                let runs = moved(runs, p.at);
                match built.drawing.sides.iter_mut().find(|s| s.0 == *off) {
                    Some(s) => s.1.extend(runs),
                    None => built.drawing.sides.push((*off, runs)),
                }
            }
            // (By station: each alignment's are, one after the other.)
            built
                .survey
                .extend(a.survey.iter().map(|q| [q[0] + p.at, q[1]]));
        }
        self.extent = None;
        self.back = None;
    }

    /// Moves the view as the pointer says (drag, scroll, double-click) and
    /// follows a box or lasso being drawn: the stations shown now, and
    /// the area when one was finished.
    fn navigate(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        width: f64,
        ratio: Option<f64>,
        buttons: (egui::PointerButton, egui::PointerButton),
    ) -> ([f64; 2], Option<crate::area::Area>) {
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        let range = self.range.get_or_insert([0.0, d.length.max(1.0)]);
        let vscale = |r: &[f64; 2]| ratio.map(|k| k * width / (r[1] - r[0]).max(1e-9));
        let before = *range;
        // Alt + drag of the selecting button: a box or lasso of the LiDAR
        // points dotted (the view does not move meanwhile).
        let (area_done, drawing) = crate::area::frame(&mut self.area, ui, response, buttons.0);
        // The navigation scheme: a drag pans (Orbit: any button; CAD: the
        // middle one), a double middle-click shows the whole route (CAD).
        let mouse = ohl_ui::navigation::Mouse::get(ui.ctx());
        if let Some(delta) = mouse.pan_2d(ui, response).filter(|_| !drawing) {
            let ds = -f64::from(delta.x) / width * (range[1] - range[0]);
            range[0] += ds;
            range[1] += ds;
            if let (Some(v), Some(z)) = (vscale(range), self.z_centre.as_mut()) {
                *z += f64::from(delta.y) / v;
            }
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0
                && let Some(pos) = response.hover_pos()
            {
                let at = range[0] + f64::from(pos.x - rect.min.x) / width * (range[1] - range[0]);
                let f = (-f64::from(scroll) * 0.002).exp();
                let span = ((range[1] - range[0]) * f).clamp(5.0, d.length.max(5.0) * 2.0);
                let t = (at - range[0]) / (range[1] - range[0]);
                range[0] = at - t * span;
                range[1] = range[0] + span;
                // The height under the pointer stays under it.
                if let (Some(v0), Some(v1), Some(z)) =
                    (vscale(&before), vscale(range), self.z_centre.as_mut())
                {
                    let dy = f64::from(rect.center().y - pos.y);
                    let z_at = *z + dy / v0;
                    *z = z_at - dy / v1;
                }
            }
        }
        // A double-click of the select button ([`crate::controls::click_buttons`]).
        if response.double_clicked_by(buttons.0) || mouse.fit_asked(response) {
            *range = [0.0, d.length.max(1.0)];
            self.z_centre = None;
        }
        (*range, area_done)
    }

    /// The heights shown at the stations `range`: those of what is
    /// visible, or at a fixed ratio those the view's height holds.
    fn heights_shown(
        &mut self,
        range: &[f64; 2],
        ratio: Option<f64>,
        width: f64,
        height: f64,
    ) -> (f64, f64) {
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        let vscale = |r: &[f64; 2]| ratio.map(|k| k * width / (r[1] - r[0]).max(1e-9));
        let [s0, s1] = *range;
        // Heights of what is visible (found again when the stations
        // shown change).
        let stations = [s0.to_bits(), s1.to_bits()];
        let (z0, z1) = match self.extent {
            Some((k, z)) if k == stations => z,
            _ => {
                let (mut z0, mut z1) = (f64::INFINITY, f64::NEG_INFINITY);
                let mut see = |s: f64, z: f64| {
                    if s >= s0 && s <= s1 {
                        z0 = z0.min(z);
                        z1 = z1.max(z);
                    }
                };
                for run in d.ground.iter().chain(d.sides.iter().flat_map(|s| &s.1)) {
                    for p in run {
                        see(p[0], p[1]);
                    }
                }
                for w in &d.wires {
                    for p in &w.points {
                        see(p[0], p[2]);
                    }
                }
                for m in &d.structures {
                    see(m.station, m.base);
                    see(m.station, m.top);
                }
                if !z0.is_finite() {
                    (z0, z1) = (0.0, 100.0);
                }
                self.extent = Some((stations, (z0, z1)));
                (z0, z1)
            }
        };
        let pad = (z1 - z0).max(10.0) * 0.08;
        let (z0, z1) = match vscale(range) {
            // Fixed ratio: the heights the view's height holds, around
            // its centre (first: the middle of what is seen).
            Some(v) => {
                let c = *self.z_centre.get_or_insert(0.5 * (z0 + z1));
                let half = 0.5 * height / v;
                (c - half, c + half)
            }
            None => {
                self.z_centre = None;
                (z0 - pad, z1 + pad)
            }
        };
        (z0, z1)
    }

    /// Each vegetation point's station and offset along the route shown,
    /// worked out once per report and route. Many of them on a thread of
    /// their own, not drawn until they are there (2026-12-27: 1.9 s of the
    /// frame in which the result of five routes came).
    fn vegetation_placed(&mut self, ctx: &egui::Context) {
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        let key = (d.route.clone(), self.vegetation_serial);
        let is_of = |v: &VegetationAlong| v.0 == key.0 && v.1 == key.1;
        if self.vegetation_along.as_ref().is_some_and(is_of) {
            return;
        }
        self.vegetation_along = None;
        let v = &self.vegetation;
        let many = v.grow.len() + v.fall.len() + v.questionable.len();
        let mut placed = None;
        if many > PLACED_AT_ONCE || (many > 0 && crate::off_thread::wanted()) {
            match self.vegetation_piece.as_ref().filter(|p| p.key == key) {
                // (Its thread ended without it: made here.)
                Some(p) => match p.poll() {
                    None => return,
                    Some(made) => placed = made,
                },
                None => {
                    let (centreline, overlay) = (d.centreline.clone(), v.clone());
                    self.vegetation_piece =
                        Some(crate::off_thread::Piece::start(ctx, key, move |_| {
                            Some(place_vegetation(&centreline, &overlay))
                        }));
                    return;
                }
            }
        }
        self.vegetation_piece = None;
        let placed = placed.unwrap_or_else(|| place_vegetation(&d.centreline, v));
        self.vegetation_along = Some((key.0, key.1, placed));
    }

    /// The vegetation check's grow-in points, danger trees and questionable
    /// trees, and what their marks are.
    fn paint_vegetation(&mut self, painter: &egui::Painter, fr: &Frame, depth: f64) {
        let Frame { rect, s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        self.vegetation_placed(painter.ctx());
        // What Checks › Vegetation found within the line width: grow-in
        // points (cyan dots), danger trees (an orange trunk).
        let [grows, falls, questionable] = self.vegetation_layers;
        let stale = self.vegetation.stale;
        let color = |c: [u8; 3]| {
            crate::revision::dimmed32(egui::Color32::from_rgb(c[0], c[1], c[2]), stale)
        };
        // One mark a pixel.
        let near =
            |(st, off): (f64, f64)| (off.abs() <= depth && st >= s0 && st <= s1).then_some(st);
        if let Some((_, _, [grow_at, fall_at, questionable_at])) = &self.vegetation_along {
            if grows {
                let mut dotted = PixelSet::new(rect);
                let c = color(self.vegetation.colors[0]);
                for (p, at) in self.vegetation.grow.points().zip(grow_at) {
                    if let Some(st) = near(*at) {
                        let q = to_screen(st, p[2]);
                        if dotted.insert(q) {
                            painter.circle_filled(q, 3.0, c);
                        }
                    }
                }
            }
            if falls {
                let mut dotted = PixelSet::new(rect);
                let c = color(self.vegetation.colors[1]);
                for ((top, base), at) in self.vegetation.fall.trees().zip(fall_at) {
                    if let Some(st) = near(*at) {
                        let q = to_screen(st, top[2]);
                        if dotted.insert(q) {
                            painter.line_segment(
                                [to_screen(st, base[2]), q],
                                egui::Stroke::new(2.0, c),
                            );
                        }
                    }
                }
            }
            if questionable {
                let mut dotted = PixelSet::new(rect);
                let c = color(crate::scene::QUESTIONABLE);
                for (p, at) in self.vegetation.questionable.iter().zip(questionable_at) {
                    if let Some(st) = near(*at) {
                        let q = to_screen(st, p[2]);
                        if dotted.insert(q) {
                            crate::vegetation::paint_cross(painter, q, c);
                        }
                    }
                }
            }
        }
        // Above the sheets' strip.
        use crate::scene::Layer;
        self.vegetation
            .paint_legend(painter, rect, 26.0, |l| match l {
                Layer::GrowIn => grows,
                Layer::FallIn => falls,
                _ => questionable,
            });
    }

    /// The clearance marks.
    fn paint_marks(&mut self, painter: &egui::Painter, fr: &Frame, depth: f64) {
        let Frame { s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        // The clearances below a requirement within the line width: each
        // end at its own station (a vertical one: one station, a vertical
        // stroke from the target up to the wire's height).
        if !self.marks.is_empty() {
            let c =
                crate::revision::dimmed32(egui::Color32::from_rgb(255, 60, 50), self.marks_stale);
            let target =
                crate::revision::dimmed32(egui::Color32::from_rgb(255, 160, 60), self.marks_stale);
            let along = self
                .marks_along
                .get(self.drawing_serial, &d.centreline, &self.marks);
            for ((at, to), &[(sa, oa), (st, ot)]) in self.marks.iter().zip(along) {
                let within = |s: f64, o: f64| o.abs() <= depth && s >= s0 && s <= s1;
                if !(within(sa, oa) || within(st, ot)) {
                    continue;
                }
                let (a, b) = (to_screen(sa, at[2]), to_screen(st, to[2]));
                painter.line_segment([a, b], egui::Stroke::new(2.0, c));
                painter.circle_filled(a, 3.5, c);
                painter.circle_filled(b, 2.5, target);
            }
        }
    }

    /// The corridor behind the line: survey and LiDAR dots, the ground at
    /// its edges and under the centreline, the 3D drawings in it.
    fn paint_corridor(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame,
        model: &Model,
        view_key: ViewKey,
    ) {
        let Frame { rect, s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        let d = &built.drawing;
        let visible = |p: &[f64; 2]| p[0] >= s0 - (s1 - s0) && p[0] <= s1 + (s1 - s0);
        // The corridor: survey points, the ground at its edges, the 3D
        // drawings in it (those not hidden), under the centreline ground;
        // made again when the view moves.
        let hidden = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            model.hidden_backgrounds.hash(&mut h);
            model.hidden_classes.hash(&mut h);
            h.finish()
        };
        if self
            .back
            .as_ref()
            .is_none_or(|(k, _)| *k != (view_key, hidden))
        {
            let mut out = Vec::new();
            let dots_span = crate::perf::span("corridor: dots");
            // The dots as one mesh of small squares (as a circle that
            // small looks): tens of thousands of circle shapes cost their
            // tessellation every frame, a mesh next to nothing.
            let mut dots = egui::epaint::Mesh::default();
            let mut dot = |q: egui::Pos2, r: f32, c: egui::Color32| {
                dots.add_colored_rect(
                    egui::Rect::from_center_size(q, egui::vec2(2.0 * r, 2.0 * r)),
                    c,
                );
            };
            // One dot per pixel: points falling on a pixel already dotted
            // look the same drawn once (a far view of a long corridor has
            // tens of thousands).
            let survey = &built.survey;
            let from = survey.partition_point(|p| p[0] < s0);
            let to = survey.partition_point(|p| p[0] <= s1);
            let mut dotted = PixelSet::new(rect);
            for p in &survey[from..to.max(from)] {
                let q = to_screen(p[0], p[1]);
                if dotted.insert(q) {
                    dot(q, 1.2, egui::Color32::from_rgb(120, 150, 110));
                }
            }
            // The LiDAR points (classes hidden in Project › Terrain › LiDAR classes
            // shown left out), one per pixel and class colour.
            let lidar = &built.lidar;
            let from = lidar.partition_point(|p| p.0[0] < s0);
            let to = lidar.partition_point(|p| p.0[0] <= s1);
            let mut dotted = PixelSet::new(rect);
            self.lidar_dots.clear();
            // Each part's first point on each pixel found on every core,
            // then the first of all of them on each (the same dots as
            // going through them all one after another).
            let (off_classes, scheme) = (&model.hidden_classes, &model.scheme);
            let firsts = first_on_each_pixel(&lidar[from..to.max(from)], rect, |(p, c, _)| {
                if off_classes.contains(c) {
                    return None;
                }
                crate::scene::class_color(scheme, *c)?;
                Some(to_screen(p[0], p[1]))
            });
            for (q, (_, c, at)) in firsts {
                if dotted.insert(q) {
                    let col = crate::scene::class_color(&model.scheme, *c).expect("coloured above");
                    dot(q, 1.0, egui::Color32::from_rgb(col[0], col[1], col[2]));
                    self.lidar_dots.push((q, (*at, *c)));
                }
            }
            out.push(egui::Shape::mesh(dots));
            drop(dots_span);
            let _rest = crate::perf::span("corridor: codes, sides, drawings, ground");
            // The coded survey points (O28): a symbol in the class's
            // colour at the target, a stem down to the surveyed point
            // when the code gives an object height, the code beside it
            // where there is room.
            // Survey points turned off (O37 part 2): grey rings.
            let off = &built.off;
            let (a, b) = (
                off.partition_point(|p| p[0] < s0),
                off.partition_point(|p| p[0] <= s1),
            );
            for p in &off[a..b.max(a)] {
                out.push(egui::Shape::circle_stroke(
                    to_screen(p[0], p[1]),
                    2.5,
                    egui::Stroke::new(1.0, OFF_GREY),
                ));
            }
            let targets = &built.targets;
            let from = targets.partition_point(|p| p.0[0] < s0);
            let to = targets.partition_point(|p| p.0[0] <= s1);
            let mut labels = LabelRoom::default();
            for (p, foot, c, code) in &targets[from..to.max(from)] {
                if model.hidden_classes.contains(c) {
                    continue;
                }
                let col = crate::scene::class_color(&model.scheme, *c)
                    .map_or(egui::Color32::GRAY, |c| {
                        egui::Color32::from_rgb(c[0], c[1], c[2])
                    });
                let q = to_screen(p[0], p[1]);
                if *foot < p[1] {
                    out.push(egui::Shape::line_segment(
                        [to_screen(p[0], *foot), q],
                        egui::Stroke::new(1.0, col),
                    ));
                }
                out.push(survey_symbol(q, col));
                if labels.take(q) {
                    let g =
                        painter.layout_no_wrap(code.clone(), egui::FontId::proportional(10.0), col);
                    let at = q + egui::vec2(5.0, -5.0 - g.size().y);
                    out.push(egui::Shape::galley(at, g, col));
                }
            }
            for (_, prof) in &d.sides {
                for run in prof {
                    let pts = crate::plan::thin_px(
                        run.iter()
                            .filter(|p| visible(p))
                            .map(|p| to_screen(p[0], p[1])),
                    );
                    out.push(egui::Shape::line(
                        pts,
                        egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 100, 75)),
                    ));
                }
            }
            let shown_drawing = |name: &str| {
                !model
                    .hidden_backgrounds
                    .contains(&crate::backgrounds::drawing_key(name))
            };
            for (name, c, run) in &built.lines {
                if !shown_drawing(name) || run.iter().all(|p| p[0] < s0 || p[0] > s1) {
                    continue;
                }
                let pts = crate::plan::thin_px(run.iter().map(|p| to_screen(p[0], p[1])));
                out.push(egui::Shape::line(
                    pts,
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(c[0], c[1], c[2])),
                ));
            }
            for (name, c, p) in &built.points {
                if shown_drawing(name) && p[0] >= s0 && p[0] <= s1 {
                    out.push(egui::Shape::circle_filled(
                        to_screen(p[0], p[1]),
                        2.0,
                        egui::Color32::from_rgb(c[0], c[1], c[2]),
                    ));
                }
            }
            for run in &d.ground {
                let pts = crate::plan::thin_px(
                    run.iter()
                        .filter(|p| visible(p))
                        .map(|p| to_screen(p[0], p[1])),
                );
                out.push(egui::Shape::line(
                    pts,
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(170, 140, 100)),
                ));
            }
            self.back = Some(((view_key, hidden), out));
        }
        if let Some((_, shapes)) = &self.back {
            let _s = crate::perf::span("corridor: shapes given");
            painter.extend(shapes.iter().cloned());
        }
    }

    /// The lines on the ground beside the line, along the profile.
    fn paint_ground_lines(&mut self, painter: &egui::Painter, fr: &Frame, model: &Model) {
        let Frame { s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        let visible = |p: &[f64; 2]| p[0] >= s0 - (s1 - s0) && p[0] <= s1 + (s1 - s0);
        // The lines on the ground beside the line (View › Lines on the
        // ground beside the line, "in the profile too"): the ground along
        // each, by the station of its points; the right side (near)
        // solid, the left (far) dashed.
        match self
            .ground_lines
            .as_ref()
            .filter(|_| model.ground_lines.profile)
        {
            None => self.ground_along = None,
            Some(drawn) => {
                let id = std::sync::Arc::as_ptr(drawn) as usize;
                if self
                    .ground_along
                    .as_ref()
                    .is_none_or(|g| g.0 != id || g.1 != built.joints)
                {
                    let mut sides = Vec::new();
                    for (at, name) in &built.joints {
                        let alignment = name.strip_prefix("alignment ").unwrap_or(name);
                        sides.extend(crate::ground_lines::along(drawn, alignment, *at));
                    }
                    self.ground_along = Some((id, built.joints.clone(), sides));
                }
                let [r, g, b] = model.ground_lines.color;
                let stroke =
                    egui::Stroke::new(model.ground_lines.width, egui::Color32::from_rgb(r, g, b));
                for (side, pieces) in &self.ground_along.as_ref().expect("made above").2 {
                    for piece in pieces {
                        if piece.iter().all(|p| p[0] < s0 || p[0] > s1) {
                            continue;
                        }
                        let pts = crate::plan::thin_px(
                            piece
                                .iter()
                                .filter(|p| visible(p))
                                .map(|p| to_screen(p[0], p[1])),
                        );
                        if pts.len() < 2 {
                            continue;
                        }
                        if *side == crate::ground_lines::Side::Right {
                            painter.add(egui::Shape::line(pts, stroke));
                        } else {
                            painter.extend(egui::Shape::dashed_line(&pts, stroke, 6.0, 4.0));
                        }
                    }
                }
            }
        }
    }

    /// Where each alignment begins (several shown).
    fn paint_joints(&self, painter: &egui::Painter, fr: &Frame) {
        let Frame {
            rect, s0, s1, z0, ..
        } = *fr;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        // All alignments: where each begins.
        if built.joints.len() > 1 {
            for (at, name) in &built.joints {
                if *at < s0 || *at > s1 {
                    continue;
                }
                let x = to_screen(*at, z0).x;
                painter.line_segment(
                    [egui::pos2(x, rect.min.y + 22.0), egui::pos2(x, rect.max.y)],
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 120, 170)),
                );
                painter.text(
                    egui::pos2(x + 4.0, rect.min.y + 24.0),
                    egui::Align2::LEFT_TOP,
                    name,
                    egui::FontId::proportional(10.5),
                    egui::Color32::from_rgb(140, 170, 220),
                );
            }
        }
    }

    /// The structures: members, sticks or a mast line, a pole's
    /// silhouette, the name.
    fn paint_structures(
        &self,
        painter: &egui::Painter,
        fr: &Frame,
        model: &Model,
        selection: &Selection,
    ) {
        let Frame { rect, s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        for m in &d.structures {
            // Only those within the stretch shown (with room for their
            // width and name).
            if m.station < s0 - 100.0 || m.station > s1 + 100.0 {
                continue;
            }
            let selected = crate::selection::all_selected(selection, model)
                .any(|x| matches!(x, Selection::Structure(id) if *id == m.id));
            // Away from the alignment (a connection beside the line, on the
            // route because it gives it): projected, fainter, its distance
            // written.
            let away = m.offset.abs() > ohl_line::NEAR_ALIGNMENT;
            let col = if selected {
                egui::Color32::WHITE
            } else if away {
                egui::Color32::from_gray(120)
            } else {
                egui::Color32::from_gray(190)
            };
            // Members (levels 2 and 3), else the stick drawing, else a
            // mast line.
            let lines = if m.members.is_empty() {
                &m.sticks
            } else {
                &m.members
            };
            // Under 80 px tall on the screen its bars blur into one shape:
            // the mast and an arm out to each point instead (display only;
            // a lattice has thousands of bars, each a shape every frame).
            let tall = (to_screen(m.station, m.base).y - to_screen(m.station, m.top).y).abs();
            if !lines.is_empty() && tall < 80.0 && lines.len() > 40 {
                let stroke = egui::Stroke::new(if selected { 2.0 } else { 1.0 }, col);
                painter.line_segment(
                    [to_screen(m.station, m.base), to_screen(m.station, m.top)],
                    stroke,
                );
                for p in &m.attachments {
                    painter
                        .line_segment([to_screen(m.station, p[2]), to_screen(p[0], p[2])], stroke);
                }
            } else if lines.is_empty() {
                painter.line_segment(
                    [to_screen(m.station, m.base), to_screen(m.station, m.top)],
                    egui::Stroke::new(if selected { 3.0 } else { 1.5 }, col),
                );
            } else {
                for st in lines {
                    let pts: Vec<egui::Pos2> = st.iter().map(|p| to_screen(p[0], p[2])).collect();
                    painter.add(egui::Shape::line(
                        pts,
                        egui::Stroke::new(if selected { 2.0 } else { 1.0 }, col),
                    ));
                }
            }
            // A pole (levels 2 and 3): its silhouette by height.
            if m.pole.len() >= 2 {
                let sides: Vec<(f64, f64, f64)> = m
                    .pole
                    .iter()
                    .filter(|r| !r.is_empty())
                    .map(|r| {
                        let lo = r.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
                        let hi = r.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
                        (lo, hi, r[0][2])
                    })
                    .collect();
                let pts: Vec<egui::Pos2> = sides
                    .iter()
                    .map(|s| to_screen(s.0, s.2))
                    .chain(sides.iter().rev().map(|s| to_screen(s.1, s.2)))
                    .collect();
                painter.add(egui::Shape::closed_line(
                    pts,
                    egui::Stroke::new(if selected { 2.0 } else { 1.0 }, col),
                ));
            }
            // Kept inside the view at its ends.
            let mut at = to_screen(m.station, m.top) + egui::vec2(0.0, -6.0);
            at.x = at.x.clamp(rect.min.x + 24.0, rect.max.x - 24.0);
            let name = if away {
                let side = if m.offset > 0.0 { "right" } else { "left" };
                format!("{} ({:.0} m {side})", m.id, m.offset.abs())
            } else {
                m.id.clone()
            };
            painter.text(
                at,
                egui::Align2::CENTER_BOTTOM,
                name,
                egui::FontId::proportional(11.0),
                col,
            );
        }
    }

    /// The wires, and the section labels and sags on them.
    fn paint_wires(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame,
        model: &Model,
        case: usize,
        selection: &Selection,
        view_key: ViewKey,
    ) {
        let Frame { rect, s0, s1, .. } = *fr;
        let to_screen = fr.to_screen();
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        // Coloured and coded as Project › Sections › Display options say (made
        // again when the view, the selection or the styles change).
        let display = &model.section_display;
        let arrows = display.direction[crate::annotations::View::Profile as usize];
        // (The styles made again first when the line changed: their key.)
        self.styles.get(model, &model.line, display.coloring);
        let wires_key: WiresKey = (
            view_key,
            crate::selection::all_selected(selection, model)
                .cloned()
                .collect(),
            self.styles.key(),
            arrows,
        );
        if self.wires.as_ref().is_none_or(|(k, _)| *k != wires_key) {
            let styles = self.styles.get(model, &model.line, display.coloring);
            let mut out = Vec::new();
            for w in &d.wires {
                // Out of the stations shown: not drawn.
                if w.points.iter().all(|p| p[0] < s0) || w.points.iter().all(|p| p[0] > s1) {
                    continue;
                }
                let traced = trace_selection(&w.label);
                let selected = traced
                    .as_ref()
                    .is_some_and(|s| crate::selection::is_selected(selection, model, s));
                let directions = arrows.then(|| styles.directions(&model.line));
                let (style, forward) = match &traced {
                    Some(Selection::Span { section, .. }) => (
                        Some(styles.section(section)),
                        directions.and_then(|d| d.sections.get(section).copied()),
                    ),
                    Some(Selection::Jumper(id)) => (
                        Some(styles.jumper(id)),
                        directions.and_then(|d| d.jumpers.get(id).copied()),
                    ),
                    _ => (None, None),
                };
                let c = style.as_ref().map_or_else(|| rgb(&w.color), |s| s.color);
                let pts = crate::plan::thin_px(w.points.iter().map(|p| to_screen(p[0], p[2])));
                crate::plan::styled_wire_shapes(
                    &mut out,
                    &pts,
                    style.as_ref().map_or(&[][..], |s| &s.pattern),
                    forward.filter(|_| arrows),
                    egui::Stroke::new(
                        if selected { 3.5 } else { 1.3 },
                        if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(c[0], c[1], c[2])
                        },
                    ),
                );
            }
            self.wires = Some((wires_key, out));
        }
        if let Some((_, shapes)) = &self.wires {
            painter.extend(shapes.iter().cloned());
        }
        // Not calculated (not worked on, or not solved yet: those in the
        // stretch shown asked for): faded, said at the top.
        if !self.not_calculated.is_empty() {
            let [r, g, b, a] = crate::scene::FADED;
            let faded = egui::Color32::from_rgba_unmultiplied(r, g, b, a);
            for x in &self.not_calculated {
                let p = &x.points;
                if p.iter().all(|p| p[0] < s0) || p.iter().all(|p| p[0] > s1) {
                    continue;
                }
                if x.why == Why::NotYet {
                    model.ask_for(&x.section);
                }
                if x.why == Why::NotYet || !model.hide_other_routes {
                    painter.add(egui::Shape::line(
                        p.iter().map(|p| to_screen(p[0], p[1])).collect(),
                        egui::Stroke::new(1.0, faded),
                    ));
                }
            }
            let said: Vec<String> = [Why::NotWorkedOn, Why::NotYet]
                .into_iter()
                .filter_map(|why| {
                    let n = self.not_calculated.iter().filter(|x| x.why == why).count();
                    (n > 0).then(|| {
                        format!(
                            "{n} span{} here {}: {}",
                            if n == 1 { "" } else { "s" },
                            why.what(),
                            match why {
                                Why::NotWorkedOn => why.how(),
                                Why::NotYet => "solved as you look at them",
                            }
                        )
                    })
                })
                .collect();
            painter.text(
                rect.left_top() + egui::vec2(8.0, 20.0),
                egui::Align2::LEFT_TOP,
                said.join("; "),
                egui::FontId::proportional(11.0),
                egui::Color32::from_gray(190),
            );
        }
        // Section labels and sags (Project › Sections › Display options), on this
        // route's traces of the spans.
        paint_span_notes(painter, rect, model, case, &d.wires, to_screen);
    }

    /// The sheet preview: the lines the sheets carry, the match lines and
    /// the strip of sheets along the bottom.
    fn paint_sheets(
        &mut self,
        painter: &egui::Painter,
        fr: &Frame,
        sheets: Sheets<'_>,
        curves: Curves<'_>,
    ) {
        let Frame {
            rect, s0, s1, z0, ..
        } = *fr;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        // The sheet preview: match lines across the view at each sheet's
        // ends, the sheets in a strip along the bottom (warned ones amber,
        // the part beyond what the sheet holds darker), their numbers.
        for (at, c) in &curves {
            for run in &c.runs {
                let pts: Vec<egui::Pos2> = run.iter().map(|q| to_screen(at + q[0], q[1])).collect();
                painter.extend(egui::Shape::dashed_line(
                    &pts,
                    egui::Stroke::new(1.2, egui::Color32::from_rgb(200, 60, 60)),
                    8.0,
                    3.0,
                ));
            }
            if let Some(q) = c
                .runs
                .iter()
                .flatten()
                .nth(c.runs.iter().map(Vec::len).sum::<usize>() / 2)
            {
                painter.text(
                    to_screen(at + q[0], q[1]) + egui::vec2(0.0, -4.0),
                    egui::Align2::CENTER_BOTTOM,
                    &c.label,
                    egui::FontId::proportional(10.0),
                    egui::Color32::from_rgb(200, 60, 60),
                );
            }
        }
        let match_line = egui::Color32::from_rgb(70, 140, 230);
        let warn = egui::Color32::from_rgb(230, 160, 50);
        let strip = rect.max.y - 18.0..=rect.max.y;
        let several = built.joints.len() > 1;
        for (k, (at, id, s)) in sheets.iter().enumerate() {
            let (a, b) = (at + s.from, at + s.to);
            if b < s0 || a > s1 {
                continue;
            }
            let warned = !s.warnings.is_empty();
            self.sheets_drawn
                .push((id.to_string(), s.number, a, b, warned));
            let (xa, xb) = (to_screen(a, z0).x, to_screen(b, z0).x);
            let clip = |x: f32| x.clamp(rect.min.x, rect.max.x);
            let fill = if warned {
                egui::Color32::from_rgba_unmultiplied(230, 160, 50, 60)
            } else if k % 2 == 0 {
                egui::Color32::from_rgba_unmultiplied(70, 140, 230, 55)
            } else {
                egui::Color32::from_rgba_unmultiplied(70, 140, 230, 30)
            };
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(clip(xa)..=clip(xb), strip.clone()),
                0.0,
                fill,
            );
            if s.to - s.from > s.reach + 1e-6 {
                let xr = to_screen(at + s.from + s.reach, z0).x;
                painter.rect_filled(
                    egui::Rect::from_x_y_ranges(clip(xr)..=clip(xb), strip.clone()),
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(230, 160, 50, 110),
                );
            }
            for x in [xa, xb] {
                if x >= rect.min.x && x <= rect.max.x {
                    painter.extend(egui::Shape::dashed_line(
                        &[egui::pos2(x, rect.min.y), egui::pos2(x, rect.max.y)],
                        egui::Stroke::new(1.0, match_line),
                        6.0,
                        4.0,
                    ));
                }
            }
            let label = format!(
                "{}Sheet {}{}",
                if several {
                    format!("{id} · ")
                } else {
                    String::new()
                },
                s.number,
                if warned { " ⚠" } else { "" }
            );
            let (l, r) = (clip(xa), clip(xb));
            if r - l > 24.0 {
                painter.text(
                    egui::pos2(0.5 * (l + r), rect.max.y - 9.0),
                    egui::Align2::CENTER_CENTER,
                    if r - l > 90.0 {
                        label
                    } else {
                        s.number.to_string()
                    },
                    egui::FontId::proportional(10.5),
                    if warned { warn } else { match_line },
                );
            }
        }
    }

    /// The line at the top: what is shown, from where to where, at which
    /// ratio.
    fn paint_title(&self, painter: &egui::Painter, fr: &Frame, ratio: Option<f64>) {
        let Frame { rect, s0, s1, .. } = *fr;
        let d = &self.drawing.as_ref().expect("built").1.drawing;
        painter.text(
            rect.left_top() + egui::vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            format!(
                "{} — stations {} to {}, {}",
                d.name,
                d.station_text(s0.max(0.0)),
                d.station_text(s1.min(d.length)),
                match ratio {
                    Some(k) => format!("aspect 1:{} (heights ×{})", ratio_text(k), ratio_text(k)),
                    None => "heights not to scale".into(),
                }
            ),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(150),
        );
    }

    /// What is under the cursor while a measuring tool is held, and the
    /// measuring tools' lines and points.
    fn hover_and_measure(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        fr: &Frame,
        snaps: &crate::selection::Snaps,
    ) {
        let rect = fr.rect;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        let d = &built.drawing;
        // One alignment shown (not several one after the other): a point
        // of the profile's plane is a point on its axis.
        let single = built.joints.len() <= 1;
        let marker = ohl_ui::snap_marker::Settings::get(ui.ctx());
        let picker = Picker {
            fr: *fr,
            d,
            lidar_dots: &self.lidar_dots,
            snaps,
            single,
            radius: marker.radius(2.0) as f32,
        };
        let use_at = |pos: egui::Pos2| picker.use_at(pos);
        // The snap marker: the click's own search, again when the pointer
        // or the view moved (or the LiDAR points dotted changed).
        match response.hover_pos() {
            Some(pos) if marker.show => {
                let key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    let Frame {
                        rect,
                        s0,
                        s1,
                        z0,
                        z1,
                        ..
                    } = *fr;
                    [s0, s1, z0, z1].map(f64::to_bits).hash(&mut h);
                    [
                        rect.min.x,
                        rect.min.y,
                        rect.max.x,
                        rect.max.y,
                        marker.distance,
                    ]
                    .map(f32::to_bits)
                    .hash(&mut h);
                    (&snaps.0, self.lidar_dots.len(), d.wires.len()).hash(&mut h);
                    h.finish()
                };
                if self.snap_hover.stale(pos, key) {
                    let at = picker.pick_at(pos).1;
                    self.snap_hover.found(pos, key, at);
                }
            }
            _ => self.snap_hover.clear(),
        }
        if !self.measuring {
            self.hover_use = None;
        } else if let Some(pos) = response.hover_pos() {
            if ui.input(|i| i.pointer.is_moving()) || self.hover_use.is_none() {
                self.hover_use = Some(use_at(pos));
            }
        } else {
            self.hover_use = None;
        }
        // The measuring tools' lines and points, at their stations (one
        // alignment shown).
        if single && !self.measure.is_empty() {
            let painter = ui.painter_at(rect);
            self.measure.paint(
                &painter,
                &|p| {
                    let (s, _) = ohl_line::route::project(&d.centreline, p);
                    Some(to_screen(s, p[2]))
                },
                None,
            );
        }
        // What the On span window would add, at its stations.
        if single && !self.ghost.is_empty() {
            crate::plan::paint_ghost(&ui.painter_at(rect), &self.ghost, &|p| {
                let (s, _) = ohl_line::route::project(&d.centreline, p);
                Some(to_screen(s, p[2]))
            });
        }
    }

    /// A box or lasso: the LiDAR points it selected when finished, the
    /// one being drawn.
    fn area_ui(&mut self, ui: &egui::Ui, fr: &Frame, area_done: Option<crate::area::Area>) {
        let rect = fr.rect;
        if let Some(area) = area_done {
            let started = std::time::Instant::now();
            let picked: Vec<crate::model::LidarPoint> = self
                .lidar_dots
                .iter()
                .filter(|(q, _)| {
                    area.contains([f64::from(q.x - rect.min.x), f64::from(q.y - rect.min.y)])
                })
                .map(|(_, p)| *p)
                .collect();
            let n = picked.len();
            self.area_picked = Some((picked, n, started.elapsed()));
        }
        if let Some(a) = &self.area {
            a.paint(&ui.painter_at(rect));
        }
    }

    /// The clicks: select, the right-click's place and its menu, the
    /// tool's use (what it found).
    fn clicks(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        fr: &Frame,
        snaps: &crate::selection::Snaps,
        selection: &mut Selection,
        buttons: (egui::PointerButton, egui::PointerButton),
    ) -> Option<crate::selection::Use> {
        let Frame {
            rect,
            s0,
            s1,
            width,
            ..
        } = *fr;
        let to_screen = fr.to_screen();
        let built = &self.drawing.as_ref().expect("built").1;
        let d = &built.drawing;
        let single = built.joints.len() <= 1;
        let picker = Picker {
            fr: *fr,
            d,
            lidar_dots: &self.lidar_dots,
            snaps,
            single,
            radius: ohl_ui::snap_marker::Settings::get(ui.ctx()).radius(2.0) as f32,
        };
        let pick = |pos: egui::Pos2| picker.pick(pos);
        let use_at = |pos: egui::Pos2| picker.use_at(pos);
        let (select_button, tool_button) = buttons;
        if response.clicked_by(select_button)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let picked = pick(pos);
            crate::selection::clicked(ui.ctx(), &picked);
            *selection = picked;
        }
        // A right-click: where it was along which alignment, for the menu.
        if response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let s = s0 + f64::from(pos.x - rect.min.x) / width * (s1 - s0);
            self.cut_at = built
                .joints
                .iter()
                .rev()
                .find(|(at, _)| *at <= s)
                .or(built.joints.first())
                .map(|(at, name)| {
                    let id = name.strip_prefix("alignment ").unwrap_or(name);
                    (id.to_owned(), (s - at).max(0.0))
                });
            self.cut_shown = d.station_at(s);
        }
        if self.cut_menu
            && let Some((alignment, station)) = self.cut_at.clone()
        {
            let mut chosen = false;
            response.context_menu(|ui| {
                if ui
                    .button(format!(
                        "Cross-section here (station {})",
                        ohl_drawing::format_station(self.cut_shown)
                    ))
                    .on_hover_text(
                        "A cut across the line at this station, perpendicular to the \
                         alignment, in a tab of its own (C: the window)",
                    )
                    .clicked()
                {
                    chosen = true;
                    ui.close();
                }
            });
            if chosen {
                self.cut_request = Some((alignment, station));
            }
        }
        if response.clicked_by(tool_button)
            && let Some(pos) = response.interact_pointer_pos()
        {
            if single {
                self.annotation_hit = self.measure.hit(
                    &|p| {
                        let (s, _) = ohl_line::route::project(&d.centreline, p);
                        Some(to_screen(s, p[2]))
                    },
                    pos,
                    None,
                );
            }
            return Some(use_at(pos));
        }
        None
    }
}

/// Where a frame draws: the view's rectangle, the stations and heights
/// shown, the rectangle's width in points.
#[derive(Clone, Copy)]
struct Frame {
    rect: egui::Rect,
    s0: f64,
    s1: f64,
    z0: f64,
    z1: f64,
    width: f64,
}

impl Frame {
    /// Where a station and a height are on the screen.
    fn to_screen(self) -> impl Fn(f64, f64) -> egui::Pos2 + Copy + use<> {
        let Frame {
            rect,
            s0,
            s1,
            z0,
            z1,
            width,
        } = self;
        move |s: f64, z: f64| {
            egui::pos2(
                rect.min.x + ((s - s0) / (s1 - s0) * width) as f32,
                rect.max.y - ((z - z0) / (z1 - z0) * f64::from(rect.height())) as f32,
            )
        }
    }
}

/// The sheet preview's sheets: where each one's alignment begins on the
/// profile, the alignment, the sheet.
type Sheets<'a> = Vec<(f64, &'a str, &'a ohl_drawing::SheetLayout)>;

/// The lines below the lowest conductor the sheets carry: where each
/// one's alignment begins on the profile, the line.
type Curves<'a> = Vec<(f64, &'a ohl_drawing::curves::Curve)>;

/// The export's sheets of the alignments shown, each moved as its
/// alignment is on this profile, and the lines below the lowest conductor
/// they carry; what the preview says is written above the view.
fn sheet_preview<'a>(
    ui: &mut egui::Ui,
    drawings: &'a mut crate::drawings::Drawings,
    model: &Model,
    case: usize,
    built: &Built,
) -> (Sheets<'a>, Curves<'a>) {
    // The sheet preview: the export's sheets of the alignments shown,
    // each moved as its alignment is on this profile.
    let mut sheets: Vec<(f64, &str, &ohl_drawing::SheetLayout)> = Vec::new();
    // The lines below the lowest conductor the sheets carry.
    let mut curves: Vec<(f64, &ohl_drawing::curves::Curve)> = Vec::new();
    match drawings.preview(ui.ctx(), model, case) {
        None => {}
        Some(Err(e)) => {
            crate::menu::message(
                ui,
                format!("Sheet preview: {e}"),
                Some(ui.visuals().warn_fg_color),
            );
        }
        Some(Ok(p)) if p.paper.is_none() => {
            ui.label(
                egui::RichText::new(
                    "Sheet preview: the export writes one continuous drawing (no sheet \
                         format chosen in Plans & sheets › Profile sheets…)",
                )
                .small()
                .weak(),
            );
        }
        Some(Ok(p)) => {
            for (at, name) in &built.joints {
                let id = name.strip_prefix("alignment ").unwrap_or(name);
                if let Some(r) = p.route(id) {
                    sheets.extend(r.sheets.iter().map(|s| (*at, r.id.as_str(), s)));
                    curves.extend(r.curves.iter().map(|c| (*at, c)));
                }
            }
            // Those of the alignments shown.
            let warnings: Vec<String> = p
                .warnings()
                .into_iter()
                .filter(|w| {
                    sheets
                        .iter()
                        .any(|(_, id, _)| w.starts_with(&format!("route {id}: ")))
                })
                .collect();
            let page = p.paper.as_deref().unwrap_or("");
            ui.label(
                egui::RichText::new(format!(
                    "Sheet preview: {} sheet(s) {page}, {} warning(s) — as Plans & sheets › \
                         Profile sheets… writes them",
                    sheets.len(),
                    warnings.len()
                ))
                .small(),
            );
            if !warnings.is_empty() {
                crate::menu::message(ui, warnings.join("\n"), Some(ui.visuals().warn_fg_color));
            }
        }
    }
    (sheets, curves)
}

/// A span of the profile not calculated.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NotCalculatedAlong {
    /// Its section.
    pub section: String,
    /// Why it is not calculated.
    pub why: Why,
    /// Where it is drawn: (distance along, height).
    pub points: Vec<[f64; 2]>,
}

/// The spans of the sections not calculated with weather case `case` shown
/// ([`Model::not_calculated_shown`]) between two structures drawn in `d`.
fn not_calculated_along(
    model: &Model,
    case: usize,
    d: &ohl_drawing::RouteDrawing,
) -> Vec<NotCalculatedAlong> {
    let shown = model.not_calculated_shown(case);
    if shown.is_empty() {
        return Vec::new();
    }
    let here: std::collections::HashSet<&str> = d
        .structures
        .iter()
        .filter(|m| !m.away)
        .map(|m| m.id.as_str())
        .collect();
    let sections: std::collections::HashMap<&str, &ohl_line::Section> = model
        .line
        .sections
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();
    let mut out = Vec::new();
    // (The same stations as `ohl_line::route::project`, found faster.)
    let centre = ohl_drawing::Projector::of(&d.centreline);
    for drawn in shown.iter() {
        let Some(sec) = sections.get(drawn.section.as_str()) else {
            continue;
        };
        for (ends, points) in sec.points.windows(2).zip(&drawn.spans) {
            if points.len() > 1 && ends.iter().all(|p| here.contains(p.structure.as_str())) {
                out.push(NotCalculatedAlong {
                    section: drawn.section.clone(),
                    why: drawn.why,
                    points: points
                        .iter()
                        .map(|p| [centre.project(*p).0, p[2]])
                        .collect(),
                });
            }
        }
    }
    out
}

/// The background and the height grid.
fn paint_grid(painter: &egui::Painter, fr: &Frame) {
    let Frame {
        rect, s0, z0, z1, ..
    } = *fr;
    let to_screen = fr.to_screen();
    painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(24, 28, 34));
    // Height grid.
    let step = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0]
        .into_iter()
        .find(|s| (z1 - z0) / s <= 8.0)
        .unwrap_or(1000.0);
    let mut z = (z0 / step).ceil() * step;
    while z < z1 {
        let y = to_screen(s0, z).y;
        painter.line_segment(
            [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
            egui::Stroke::new(1.0, egui::Color32::from_gray(45)),
        );
        painter.text(
            egui::pos2(rect.max.x - 4.0, y - 2.0),
            egui::Align2::RIGHT_BOTTOM,
            format!("{z:.0}"),
            egui::FontId::proportional(10.0),
            egui::Color32::from_gray(130),
        );
        z += step;
    }
}

/// What a click finds: where the frame draws, the drawing, the LiDAR
/// points dotted, the kinds picked, whether one alignment is shown.
struct Picker<'a> {
    fr: Frame,
    d: &'a RouteDrawing,
    lidar_dots: &'a [(egui::Pos2, crate::model::LidarPoint)],
    snaps: &'a crate::selection::Snaps,
    single: bool,
    /// How far from the pointer a click picks, px (the snap distance,
    /// 2 px less).
    radius: f32,
}

impl Picker<'_> {
    /// What is at `pos`.
    fn pick(&self, pos: egui::Pos2) -> Selection {
        self.pick_at(pos).0
    }

    /// What is at `pos`, and the point it snapped to (the snap marker's
    /// place): on a structure's line at the pointer's height, the wire's
    /// nearest point drawn, the LiDAR dot.
    fn pick_at(&self, pos: egui::Pos2) -> (Selection, Option<egui::Pos2>) {
        let (d, snaps, radius) = (self.d, self.snaps, self.radius);
        let to_screen = self.fr.to_screen();
        // Picking: structures by station, wires by nearest point. A
        // left-click selects, whatever tool is held; a right-click selects
        // and opens the object's menu (the profile uses no tool, decided
        // 2026-11-01 and 2026-11-14; [`crate::controls::click_buttons`]).
        let mut best: Option<(f32, Selection, egui::Pos2)> = None;
        let mut consider = |d: f32, s: Selection, at: egui::Pos2| {
            let on = s.kind().is_some_and(|k| snaps.on(k));
            if on && d < radius && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, s, at));
            }
        };
        for m in &d.structures {
            let a = to_screen(m.station, m.base);
            let b = to_screen(m.station, m.top);
            let dx = (pos.x - a.x).abs();
            if pos.y >= b.y - radius && pos.y <= a.y + 4.0 {
                let at = egui::pos2(a.x, pos.y.clamp(b.y.min(a.y), a.y.max(b.y)));
                consider(dx - 3.0, Selection::Structure(m.id.clone()), at);
            }
        }
        for w in &d.wires {
            let Some(sel) = trace_selection(&w.label) else {
                continue;
            };
            let nearest = w
                .points
                .iter()
                .map(|p| {
                    let q = to_screen(p[0], p[2]);
                    (q.distance(pos), q)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((dmin, q)) = nearest {
                consider(dmin, sel, q);
            }
        }
        // The LiDAR points dotted (every one drawn can be clicked; a
        // point under another's dot is drawn as that one).
        if let Some((d, p, q)) = self
            .lidar_dots
            .iter()
            .map(|(q, p)| (q.distance(pos), *p, *q))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d, _, _)| *d <= radius)
        {
            // Over the wires at about the same distance (as in 3D).
            consider((d - 4.0).max(0.0), Selection::LidarPoint(p), q);
        }
        best.map_or((Selection::None, None), |b| (b.1, Some(b.2)))
    }

    /// What a click of the tool button at `pos` finds.
    fn use_at(&self, pos: egui::Pos2) -> crate::selection::Use {
        // What a click of the tool button at `pos` finds: the object, on a
        // wire the point of it clicked, else the point of the profile's
        // plane there (on the axis, at the cursor's height).
        let Frame {
            rect,
            s0,
            s1,
            z0,
            z1,
            width,
        } = self.fr;
        let (d, single) = (self.d, self.single);
        let to_screen = self.fr.to_screen();
        let target = self.pick(pos);
        let s = s0 + f64::from(pos.x - rect.min.x) / width * (s1 - s0);
        let z = z0 + f64::from(rect.max.y - pos.y) / f64::from(rect.height()) * (z1 - z0);
        let at = single.then(|| {
            let xy = ohl_line::route::point_at(&d.centreline, s, 0.0);
            [xy[0], xy[1], z]
        });
        let mut on: Option<(f32, [f64; 3])> = None;
        if matches!(target, Selection::Span { .. } | Selection::Jumper(_)) {
            for w in d
                .wires
                .iter()
                .filter(|w| trace_selection(&w.label).as_ref() == Some(&target))
            {
                for k in 1..w.points.len().min(w.xy.len()) {
                    let (p, q) = (w.points[k - 1], w.points[k]);
                    let (a, b) = (to_screen(p[0], p[2]), to_screen(q[0], q[2]));
                    let ab = b - a;
                    let len2 = ab.length_sq();
                    let u = if len2 > 0.0 {
                        ((pos - a).dot(ab) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let e = (a + ab * u).distance(pos);
                    if on.is_none_or(|o| e < o.0) {
                        let u = f64::from(u);
                        let (xa, xb) = (w.xy[k - 1], w.xy[k]);
                        on = Some((
                            e,
                            [
                                xa[0] + u * (xb[0] - xa[0]),
                                xa[1] + u * (xb[1] - xa[1]),
                                p[2] + u * (q[2] - p[2]),
                            ],
                        ));
                    }
                }
            }
        }
        crate::selection::Use {
            target,
            at,
            on: on.map(|o| o.1),
        }
    }
}
/// The pixels of a view already drawn on (one bit each).
/// The symbol of a coded survey point (O28) at `q` in the plan and the
/// profile: a triangle standing on its point, outlined in its class's
/// colour (a LiDAR point is a dot).
pub(crate) fn survey_symbol(q: egui::Pos2, col: egui::Color32) -> egui::Shape {
    egui::Shape::convex_polygon(
        vec![
            q + egui::vec2(0.0, -5.0),
            q + egui::vec2(4.5, 3.0),
            q + egui::vec2(-4.5, 3.0),
        ],
        col.gamma_multiply(0.35),
        egui::Stroke::new(1.5, col),
    )
}

/// Where the labels of the coded survey points go: one per 60 × 14 px
/// cell, the first that asks (the others drawn without their code).
#[derive(Default)]
pub(crate) struct LabelRoom(std::collections::HashSet<(i32, i32)>);

impl LabelRoom {
    /// Whether a label at `q` has room (and takes it).
    pub(crate) fn take(&mut self, q: egui::Pos2) -> bool {
        self.0
            .insert(((q.x / 60.0).floor() as i32, (q.y / 14.0).floor() as i32))
    }
}

/// The items of `items` that `at` puts first on a pixel of `rect` (none:
/// not drawn), in their order, with where: each part's found on every core
/// (2026-12-19: the LiDAR points of a corridor painted, 150 ms on one).
/// Some are on a pixel an earlier part has: whoever dots them marks the
/// pixels again in order ([`PixelSet`]), and so dots what going through
/// all of them on one core does.
fn first_on_each_pixel<'a, T: Sync>(
    items: &'a [T],
    rect: egui::Rect,
    at: impl Fn(&T) -> Option<egui::Pos2> + Sync,
) -> Vec<(egui::Pos2, &'a T)> {
    /// Fewer than this: on one core.
    const FEW: usize = 20_000;
    let threads = ohl_core::parallel::count();
    let part = |items: &'a [T]| {
        let mut dotted = PixelSet::new(rect);
        items
            .iter()
            .filter_map(|x| {
                let q = at(x)?;
                dotted.insert(q).then_some((q, x))
            })
            .collect::<Vec<_>>()
    };
    if items.len() < FEW || threads < 2 {
        return part(items);
    }
    let parts: Vec<&'a [T]> = items.chunks(items.len().div_ceil(threads)).collect();
    ohl_core::parallel::each_part(&parts, |items: &&'a [T]| part(items))
        .into_iter()
        .flatten()
        .collect()
}

pub(crate) struct PixelSet {
    origin: egui::Pos2,
    width: usize,
    height: usize,
    bits: Vec<u64>,
}

impl PixelSet {
    /// None of `rect`'s pixels yet (a margin of a pixel around it).
    pub(crate) fn new(rect: egui::Rect) -> Self {
        let width = rect.width().max(0.0) as usize + 3;
        let height = rect.height().max(0.0) as usize + 3;
        Self {
            origin: rect.min - egui::vec2(1.0, 1.0),
            width,
            height,
            bits: vec![0; (width * height).div_ceil(64)],
        }
    }

    /// Marks the pixel of `p`; whether it was not marked yet (points off
    /// the view: false, nothing to draw).
    pub(crate) fn insert(&mut self, p: egui::Pos2) -> bool {
        let (x, y) = ((p.x - self.origin.x).round(), (p.y - self.origin.y).round());
        if !(x >= 0.0 && y >= 0.0) {
            return false;
        }
        let (x, y) = (x as usize, y as usize);
        if x >= self.width || y >= self.height {
            return false;
        }
        let k = y * self.width + x;
        let (word, bit) = (k / 64, 1u64 << (k % 64));
        let fresh = self.bits[word] & bit == 0;
        self.bits[word] |= bit;
        fresh
    }
}

/// The aspect ratios offered (heights drawn this many times larger than
/// stations).
pub const RATIOS: [f64; 6] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0];

/// A ratio as written (`10`, `2.5`).
pub fn ratio_text(k: f64) -> String {
    let t = format!("{k:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// View › Profile aspect ratio: fitted heights, a ratio of the list or
/// one typed; whether it changed. The menu stays open (radio choices).
/// The typed choice is remembered as chosen (in the menu's memory) even
/// when its value is one of the list's, and keeps its last value.
pub fn ratio_menu(ui: &mut egui::Ui, ratio: &mut Option<f64>) -> bool {
    let before = *ratio;
    let id = egui::Id::new("profile-ratio-typed");
    // (chosen, its value).
    let (mut typed, mut value) = ui
        .data(|d| d.get_temp::<(bool, f64)>(id))
        .unwrap_or((false, 3.0));
    // A ratio not in the list is a typed one (set elsewhere, remembered).
    if let Some(k) = *ratio
        && !RATIOS.contains(&k)
    {
        typed = true;
        value = k;
    }
    if ratio.is_none() {
        typed = false;
    }
    ui.label(
        egui::RichText::new("Stations : heights in the profile view (yours only)")
            .small()
            .weak(),
    );
    if ui
        .radio(ratio.is_none(), "Fit the heights (changes when zooming)")
        .clicked()
    {
        *ratio = None;
        typed = false;
    }
    for k in RATIOS {
        let text = if k == 1.0 {
            "1:1 (true scale)".to_owned()
        } else {
            format!("1:{} (heights ×{})", ratio_text(k), ratio_text(k))
        };
        if ui.radio(!typed && *ratio == Some(k), text).clicked() {
            *ratio = Some(k);
            typed = false;
        }
    }
    ui.horizontal(|ui| {
        if ui
            .radio(typed, "1:")
            .on_hover_text("A ratio of your own: type it or drag")
            .clicked()
        {
            typed = true;
            *ratio = Some(value);
        }
        let r = crate::style::field(
            ui,
            egui::DragValue::new(&mut value)
                .range(0.1..=500.0)
                .speed(0.1)
                .max_decimals(2),
        );
        // Typing or dragging the value chooses it.
        if r.changed() || (r.gained_focus() && !typed) {
            typed = true;
            *ratio = Some(value);
        }
        r.on_hover_text("Heights drawn this many times larger than stations");
    });
    ui.data_mut(|d| d.insert_temp(id, (typed, value)));
    *ratio != before
}

/// What a trace is, from its label: `S1 span 0 (circuit phase)` or
/// `jumper J1`.
/// Traces farther than this beyond the view's sides, px (the view's own
/// width when that is more), get no note made: a note is centred on its
/// trace, so one that far out neither shows nor takes the place of one
/// that shows.
const NOTE_MARGIN_PX: f32 = 2000.0;

/// The section labels and sags (Project › Sections › Display options) on
/// the route's traces of the spans, `wires`: a note at each trace's point
/// at mid-station, overlapping ones left out ([`span_notes`]).
fn paint_span_notes(
    painter: &egui::Painter,
    rect: egui::Rect,
    model: &Model,
    case: usize,
    wires: &[ohl_drawing::Trace],
    to_screen: impl Fn(f64, f64) -> egui::Pos2,
) {
    let (notes, written) = span_notes(rect, model, case, wires, to_screen);
    let mut placer = crate::annotations::Placer::default();
    for (at, k) in written {
        placer.paint(painter, at, &notes[k]);
    }
}

/// The notes of [`paint_span_notes`] and, in the order they are written,
/// where each is (a note of a span is written on each of its traces).
/// Only the notes of the traces written on are made, found by section
/// and span (decided 2026-11-10: a note was made for every span of the
/// line on every frame, and all of them looked through for every trace).
fn span_notes(
    rect: egui::Rect,
    model: &Model,
    case: usize,
    wires: &[ohl_drawing::Trace],
    to_screen: impl Fn(f64, f64) -> egui::Pos2,
) -> (Vec<crate::annotations::Note>, Vec<(egui::Pos2, usize)>) {
    let view = crate::annotations::View::Profile;
    let display = &model.section_display;
    if !display.label[view as usize] && !display.sag[view as usize] {
        return Default::default();
    }
    let on = traces_noted(rect, wires, to_screen);
    if on.is_empty() {
        return Default::default();
    }
    let wanted: std::collections::HashSet<(&str, usize)> =
        on.iter().map(|(s, k, _)| (s.as_str(), *k)).collect();
    let notes = crate::annotations::notes_of(model, case, view, |shape, k| {
        wanted.contains(&(shape.section.as_str(), k))
    });
    // A span's notes in the order they were made (its label, its sag).
    let mut of_span: std::collections::HashMap<(&str, usize), Vec<usize>> =
        std::collections::HashMap::new();
    for (k, n) in notes.iter().enumerate() {
        of_span
            .entry((n.section.as_str(), n.span))
            .or_default()
            .push(k);
    }
    let written = on
        .iter()
        .flat_map(|(section, span, at)| {
            of_span
                .get(&(section.as_str(), *span))
                .into_iter()
                .flatten()
                .map(|k| (*at, *k))
        })
        .collect();
    (notes, written)
}

/// The traces of spans a note is written on, in their order: (section,
/// span, where on screen — the trace's point at mid-station). Not those
/// too short on screen, nor those far beyond the view's sides
/// ([`NOTE_MARGIN_PX`]).
fn traces_noted(
    rect: egui::Rect,
    wires: &[ohl_drawing::Trace],
    to_screen: impl Fn(f64, f64) -> egui::Pos2,
) -> Vec<(String, usize, egui::Pos2)> {
    let margin = rect.width().max(NOTE_MARGIN_PX);
    let (lo, hi) = (rect.min.x - margin, rect.max.x + margin);
    let mut on = Vec::new();
    for w in wires {
        let (Some(first), Some(last)) = (w.points.first(), w.points.last()) else {
            continue;
        };
        let (a, b) = (to_screen(first[0], first[2]), to_screen(last[0], last[2]));
        if a.distance(b) < crate::annotations::MIN_SPAN_PX || a.x.max(b.x) < lo || a.x.min(b.x) > hi
        {
            continue;
        }
        let Some(Selection::Span { section, span }) = trace_selection(&w.label) else {
            continue;
        };
        // The trace's point at mid-station.
        let mid = 0.5 * (first[0] + last[0]);
        let Some(m) = w
            .points
            .iter()
            .min_by(|p, q| (p[0] - mid).abs().total_cmp(&(q[0] - mid).abs()))
        else {
            continue;
        };
        on.push((section, span, to_screen(m[0], m[2])));
    }
    on
}

fn trace_selection(label: &str) -> Option<Selection> {
    if let Some(id) = label.strip_prefix("jumper ") {
        return Some(Selection::Jumper(id.to_owned()));
    }
    let (sec, rest) = label.split_once(" span ")?;
    let span = rest.split_whitespace().next()?.parse().ok()?;
    Some(Selection::Span {
        section: sec.to_owned(),
        span,
    })
}

#[cfg(test)]
mod tests {
    use crate::selection::Selection;

    #[test]
    fn labels() {
        assert_eq!(
            super::trace_selection("sec12 span 3 (380 kV L1)"),
            Some(Selection::Span {
                section: "sec12".into(),
                span: 3
            })
        );
        assert_eq!(
            super::trace_selection("jumper J1"),
            Some(Selection::Jumper("J1".into()))
        );
        assert_eq!(super::trace_selection("ground"), None);
    }

    /// The clearance marks' ends along the centreline are projected once
    /// per drawing and set of marks (2026-11-10), and are what projecting
    /// each end gives.
    #[test]
    fn marks_are_projected_once_per_drawing_and_marks() {
        use super::{MARKS_PROJECTED, MarksAlong};
        let centreline = [[0.0, 0.0, 0.0], [100.0, 0.0, 5.0], [100.0, 80.0, 9.0]];
        let other = [[0.0, 10.0, 0.0], [200.0, 10.0, 0.0]];
        let marks = vec![
            ([30.0, 4.0, 20.0], [30.0, 4.0, 2.0]),
            ([103.0, 40.0, 25.0], [110.0, 42.0, 1.0]),
        ];
        let direct = |c: &[[f64; 3]], m: &[super::Mark]| -> Vec<[(f64, f64); 2]> {
            m.iter()
                .map(|(at, to)| {
                    [
                        ohl_line::route::project(c, *at),
                        ohl_line::route::project(c, *to),
                    ]
                })
                .collect()
        };
        let projected = || MARKS_PROJECTED.with(std::cell::Cell::get);
        let mut along = MarksAlong::default();
        let before = projected();
        for _ in 0..5 {
            assert_eq!(
                along.get(1, &centreline, &marks),
                direct(&centreline, &marks)
            );
        }
        assert_eq!(projected(), before + 1);
        // The first mark: 30 m along, 4 m to the left.
        assert_eq!(along.get(1, &centreline, &marks)[0][0], (30.0, -4.0));
        // Another drawing (its centreline): again.
        assert_eq!(along.get(2, &other, &marks), direct(&other, &marks));
        assert_eq!(along.get(2, &other, &marks), direct(&other, &marks));
        assert_eq!(projected(), before + 2);
        // Other marks, set from anywhere: again; none: none.
        let fewer = marks[1..].to_vec();
        assert_eq!(along.get(2, &other, &fewer), direct(&other, &fewer));
        assert_eq!(along.get(2, &other, &fewer), direct(&other, &fewer));
        assert_eq!(projected(), before + 3);
        assert!(along.get(2, &other, &[]).is_empty());
    }

    /// The profile's section labels and sags as written until 2026-11-10:
    /// a note made for every span of the line, all of them looked through
    /// for every trace. Where each note is written, in order.
    fn span_notes_before(
        model: &crate::model::Model,
        case: usize,
        wires: &[ohl_drawing::Trace],
        to_screen: impl Fn(f64, f64) -> eframe::egui::Pos2,
    ) -> Vec<(eframe::egui::Pos2, crate::annotations::Note)> {
        let notes = crate::annotations::notes(model, case, crate::annotations::View::Profile, None);
        let mut out = Vec::new();
        for w in wires {
            let Some(Selection::Span { section, span }) = super::trace_selection(&w.label) else {
                continue;
            };
            let (Some(first), Some(last)) = (w.points.first(), w.points.last()) else {
                continue;
            };
            let (a, b) = (to_screen(first[0], first[2]), to_screen(last[0], last[2]));
            if a.distance(b) < crate::annotations::MIN_SPAN_PX {
                continue;
            }
            let mid = 0.5 * (first[0] + last[0]);
            let Some(m) = w
                .points
                .iter()
                .min_by(|p, q| (p[0] - mid).abs().total_cmp(&(q[0] - mid).abs()))
            else {
                continue;
            };
            for note in notes
                .iter()
                .filter(|n| n.section == section && n.span == span)
            {
                out.push((to_screen(m[0], m[2]), note.clone()));
            }
        }
        out
    }

    /// The notes written on the profile's traces are those written
    /// before (same notes, same places, same order) for every trace
    /// within the view and its margin; traces far beyond the view's
    /// sides get none any more (they neither showed nor took a place).
    #[test]
    fn span_notes_are_those_written_before() {
        use eframe::egui;
        let mut model = crate::tests::synthetic();
        let view = crate::annotations::View::Profile as usize;
        // Traces as the profile has them: station, offset, height (the
        // easting for the station), two of each span, a jumper, the
        // ground.
        let mut wires = Vec::new();
        for shape in &model.cases[0].shapes {
            for (k, span) in shape.spans.iter().enumerate() {
                for copy in ["", " (other case)"] {
                    wires.push(ohl_drawing::Trace {
                        label: format!("{} span {k}{copy}", shape.section),
                        points: span.points.iter().map(|p| [p[0], 0.0, p[2]]).collect(),
                        ..Default::default()
                    });
                }
            }
        }
        wires.push(ohl_drawing::Trace {
            label: "jumper J1".into(),
            points: vec![[0.0, 0.0, 10.0], [500.0, 0.0, 10.0]],
            ..Default::default()
        });
        wires.push(ohl_drawing::Trace::default());
        assert!(wires.len() > 10);
        let (lo, hi) = wires
            .iter()
            .flat_map(|w| &w.points)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p[0]), hi.max(p[0]))
            });
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(1200.0, 600.0));
        // The stations `from`..`to` across the view.
        let screen = |from: f64, to: f64| {
            move |s: f64, z: f64| {
                egui::pos2(
                    rect.min.x + ((s - from) / (to - from) * f64::from(rect.width())) as f32,
                    rect.max.y - (z * 2.0) as f32,
                )
            }
        };
        let now = |model: &crate::model::Model, to_screen: &dyn Fn(f64, f64) -> egui::Pos2| {
            let (notes, written) = super::span_notes(rect, model, 0, &wires, to_screen);
            written
                .into_iter()
                .map(|(at, k)| (at, notes[k].clone()))
                .collect::<Vec<_>>()
        };
        // Nothing ticked: nothing, as before.
        let whole = screen(lo, hi);
        assert!(now(&model, &whole).is_empty());
        assert!(span_notes_before(&model, 0, &wires, whole).is_empty());
        for (label, sag) in [(true, false), (false, true), (true, true)] {
            model.section_display.label[view] = label;
            model.section_display.sag[view] = sag;
            // The whole line in view, and a part of it enlarged within
            // the margin of the view's sides.
            let (third, span) = (lo + (hi - lo) / 3.0, (hi - lo) / 3.0);
            for to_screen in [screen(lo, hi), screen(third, third + span)] {
                let before = span_notes_before(&model, 0, &wires, to_screen);
                assert!(!before.is_empty());
                assert_eq!(now(&model, &to_screen), before, "label {label}, sag {sag}");
            }
        }
        // Enlarged a hundredfold on the line's start: the notes of the
        // traces within the margin of the view, as before; none of those
        // farther out.
        let near = screen(lo, lo + (hi - lo) / 100.0);
        let margin = rect.width().max(super::NOTE_MARGIN_PX);
        let all = span_notes_before(&model, 0, &wires, near);
        let kept = now(&model, &near);
        assert!(!kept.is_empty() && kept.iter().all(|k| all.contains(k)));
        // (Those left out: farther than the margin beyond the view.)
        assert!(kept.len() < all.len());
        for gone in all.iter().filter(|n| !kept.contains(n)) {
            assert!(gone.0.x > rect.max.x + margin, "{gone:?}");
        }
        // The order of those kept is the order before.
        let order: Vec<_> = all.iter().filter(|n| kept.contains(n)).cloned().collect();
        assert_eq!(kept, order);
    }

    /// Sorted in parts on every core and merged: as sorted on one, of
    /// those equal the first first, at every count around the parts'
    /// sizes (2026-12-19).
    #[test]
    fn sorted_on_every_core_as_on_one() {
        for n in [0, 1, 49_999, 50_000, 50_001, 123_457, 400_000] {
            // Few keys: many equal, told apart by where they were.
            let items: Vec<(f64, usize)> = (0..n)
                .map(|k| (((k * 7_919) % 1_009) as f64 * 0.5 - 100.0, k))
                .collect();
            let mut one = items.clone();
            one.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut every = items;
            super::stable_sort_on_every_core(&mut every, |a, b| a.0.total_cmp(&b.0));
            assert_eq!(every, one, "{n} items");
        }
    }

    /// The points dotted with each part's first on each pixel found on
    /// every core are those dotted going through them all on one: the
    /// same points, pixels and order, some off the view and some left
    /// out (2026-12-19).
    #[test]
    fn the_first_on_each_pixel_found_on_every_core_as_on_one() {
        let rect = eframe::egui::Rect::from_min_size(
            eframe::egui::pos2(10.0, 20.0),
            eframe::egui::vec2(300.0, 200.0),
        );
        for n in [0, 5, 19_999, 20_000, 100_003] {
            let items: Vec<(f32, f32, usize)> = (0..n)
                .map(|k| {
                    let t = k as f32;
                    (
                        (t * 0.37).sin() * 170.0 + 160.0,
                        (t * 0.011).cos() * 120.0 + 120.0,
                        k,
                    )
                })
                .collect();
            let at = |x: &(f32, f32, usize)| (x.2 % 7 != 3).then(|| eframe::egui::pos2(x.0, x.1));
            let mut one = super::PixelSet::new(rect);
            let alone: Vec<(eframe::egui::Pos2, usize)> = items
                .iter()
                .filter_map(|x| {
                    let q = at(x)?;
                    one.insert(q).then_some((q, x.2))
                })
                .collect();
            let mut dotted = super::PixelSet::new(rect);
            let every: Vec<(eframe::egui::Pos2, usize)> =
                super::first_on_each_pixel(&items, rect, at)
                    .into_iter()
                    .filter(|(q, _)| dotted.insert(*q))
                    .map(|(q, x)| (q, x.2))
                    .collect();
            assert!(n < 20_000 || alone.len() > 1_000, "{} dots", alone.len());
            assert_eq!(every, alone, "{n} points");
        }
    }
}
