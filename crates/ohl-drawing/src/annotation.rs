// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Free annotation on the sheets (roadmap O26 item 1): lines, arrows,
//! clouds, dimensions and texts placed by hand on a route's profile
//! sheets, kept with the project (as the session's sheet annotations,
//! read from their JSON as they are kept: [`SheetAnnotation`]).
//!
//! Every point is anchored to the **route**, not to a sheet, so an
//! annotation stays on "its" sheet when the sheet set is made again with
//! other station ranges, paper or scales:
//!
//! - **in the plan** ([`SheetPoint::Plan`]): a distance along the route
//!   and an offset from its axis — drawn on every sheet whose plan shows
//!   that stretch, clipped to the plan panel (a line crossing a match
//!   line is drawn on both sheets, each its part);
//! - **in the profile** ([`SheetPoint::Profile`]): a distance along the
//!   route and a height — the same in the profile panel (a stepped datum:
//!   each point in the height range of its part);
//! - **on the paper** ([`SheetPoint::Paper`]): mm from the paper's top
//!   left corner, on the one sheet holding the distance along the route
//!   it was placed with (the middle of the sheet it was placed on).
//!
//! Drawn on layer [`Layer::Annotation`] (`OHL_ANNOTATION`, its pen from
//! the template's `[layers]`) into the sheet's drawing model, so the
//! preview, SVG, PDF, PNG and DXF hold the same items. Not drawn on one
//! continuous drawing nor in the model-space DXF files.
//!
//! A **table** ([`Shape::Table`], roadmap O26 item 2) is an annotation
//! too: two opposite corners on the paper, its text the table's source
//! ([`Source`]); its rows are made when the sheets are drawn and drawn by
//! [`crate::inset`].
//!
//! A **plan detail inset** ([`Shape::Detail`], roadmap O26 item 5) is
//! the other shape of two places: two opposite corners on the paper (its
//! box) and the place it shows in the plan (its third point), its text
//! what it shows, at what scale and how turned ([`crate::detail::Detail`]);
//! drawn by [`crate::detail`] on the sheet holding its place.
//!
//! A **leader** ([`Shape::Leader`], roadmap O26 part 3) is a shape
//! of two places: its text on the paper (its first point) and a line with
//! an arrow head from the text to a point of the plan or the profile (its
//! second point). It is drawn on the one sheet holding that point's
//! distance along the route — its paper end goes with it to that sheet
//! when the set is made again — and its line leaves the text's side
//! facing the point, so it follows the text moved.

use serde::{Deserialize, Serialize};

use crate::model::{Anchor, Clip, Color, Item, Layer, Path, Pen, Text};

/// The annotations' own colour (a template's `[layers.OHL_ANNOTATION]`
/// may change it): magenta, apart from every colour the sheets use.
pub const COLOR: Color = Color(0xc0, 0x00, 0x78);

/// The pen width of the annotations, mm.
pub const PEN_WIDTH: f64 = 0.35;

/// A text's size when none is given, mm.
pub const TEXT_SIZE: f64 = 2.5;

/// What an annotation is (its `tool` as kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A straight line between its two points.
    Line,
    /// A line with its head at the second point, its text (if any) at
    /// the first.
    Arrow,
    /// A cloud around the rectangle of its two opposite corners.
    Cloud,
    /// A dimension between its two points: arrows at both ends, the
    /// length measured (or its text) at its middle.
    Dimension,
    /// A text at its point (lines split at line breaks).
    Text,
    /// A table inset between two opposite corners on the paper, its text
    /// its source ([`Source`]; drawn by [`crate::inset`]).
    Table,
    /// A text on the paper (its first point) with a line and an arrow
    /// head to a point of the plan or the profile (its second point).
    Leader,
    /// A plan detail inset: two opposite corners on the paper and the
    /// place it shows in the plan, its text what it shows
    /// ([`crate::detail::Detail`]; drawn by [`crate::detail`]).
    Detail,
}

impl Shape {
    /// Every shape, in the tool row's order.
    pub const ALL: [Shape; 8] = [
        Shape::Text,
        Shape::Leader,
        Shape::Arrow,
        Shape::Line,
        Shape::Dimension,
        Shape::Cloud,
        Shape::Table,
        Shape::Detail,
    ];

    /// Its key as kept.
    pub fn key(self) -> &'static str {
        match self {
            Shape::Line => "line",
            Shape::Arrow => "arrow",
            Shape::Cloud => "cloud",
            Shape::Dimension => "dimension",
            Shape::Text => "text",
            Shape::Table => "table",
            Shape::Leader => "leader",
            Shape::Detail => "detail",
        }
    }

    /// Its name in the program.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Line => "Line",
            Shape::Arrow => "Arrow",
            Shape::Cloud => "Cloud",
            Shape::Dimension => "Dimension",
            Shape::Text => "Text",
            Shape::Table => "Table",
            Shape::Leader => "Leader",
            Shape::Detail => "Detail",
        }
    }

    /// How many points it takes.
    pub fn points(self) -> usize {
        match self {
            Shape::Text => 1,
            Shape::Detail => 3,
            _ => 2,
        }
    }
}

/// The text size of a table when none is given, mm.
pub const TABLE_TEXT_SIZE: f64 = 2.0;

/// Where a table's rows come from (its text as kept: [`Source::key`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// A check report saved on the project line (`report:<name>`): its
    /// rows over the whole line, continued on the next sheets.
    Report(String),
    /// The bill of materials of the sheet's structures (`bom`): drawn on
    /// every sheet of the route, each with its own structures.
    Bom,
    /// The heights of the sheet's structures (`heights`): as the bill.
    Heights,
    /// The bill of parts of the sheet's structures (`parts`, roadmap O31
    /// part 2): their parts from the parts library, as the bill.
    Parts,
    /// The bill of materials of the whole line in full (`bill`: its
    /// structures, insulator assemblies and wire lengths), for a set's
    /// appendix ([`crate::pages`]).
    Bill,
}

impl Source {
    /// Read from its key (none: unknown).
    pub fn parse(key: &str) -> Option<Self> {
        match key.trim() {
            "bom" => Some(Self::Bom),
            "heights" => Some(Self::Heights),
            "parts" => Some(Self::Parts),
            "bill" => Some(Self::Bill),
            k => k
                .strip_prefix("report:")
                .filter(|n| !n.trim().is_empty())
                .map(|n| Self::Report(n.to_owned())),
        }
    }

    /// Its key, as kept.
    pub fn key(&self) -> String {
        match self {
            Self::Report(n) => format!("report:{n}"),
            Self::Bom => "bom".into(),
            Self::Heights => "heights".into(),
            Self::Parts => "parts".into(),
            Self::Bill => "bill".into(),
        }
    }

    /// Its name in the program.
    pub fn name(&self) -> String {
        match self {
            Self::Report(n) => format!("Check report \"{n}\""),
            Self::Bom => "Bill of materials of the sheet's structures".into(),
            Self::Heights => "Heights of the sheet's structures".into(),
            Self::Parts => "Bill of parts of the sheet's structures".into(),
            Self::Bill => "Bill of materials of the line in full".into(),
        }
    }

    /// Whether its rows are those of the sheet's structures (drawn on
    /// every sheet of the route), else of the whole line (drawn on the
    /// sheet it was placed on, continued on the next ones).
    pub fn per_sheet(&self) -> bool {
        matches!(self, Self::Bom | Self::Heights | Self::Parts)
    }
}

/// Where a point of an annotation is (see the module).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum SheetPoint {
    /// In the plan.
    Plan {
        /// The route.
        route: String,
        /// Distance along the route from its start, m.
        along: f64,
        /// Offset from the axis, m (right positive).
        offset: f64,
    },
    /// In the profile.
    Profile {
        /// The route.
        route: String,
        /// Distance along the route from its start, m.
        along: f64,
        /// Height, m.
        height: f64,
    },
    /// On the paper of the sheet holding `along`.
    Paper {
        /// The route.
        route: String,
        /// The distance along the route whose sheet it is on, m.
        along: f64,
        /// mm from the paper's top left corner: right, down.
        at: [f64; 2],
    },
}

impl SheetPoint {
    /// Its route.
    pub fn route(&self) -> &str {
        match self {
            SheetPoint::Plan { route, .. }
            | SheetPoint::Profile { route, .. }
            | SheetPoint::Paper { route, .. } => route,
        }
    }

    /// Its distance along the route, m.
    pub fn along(&self) -> f64 {
        match self {
            SheetPoint::Plan { along, .. }
            | SheetPoint::Profile { along, .. }
            | SheetPoint::Paper { along, .. } => *along,
        }
    }

    /// Where it is: the plan, the profile or the paper.
    pub fn place(&self) -> Place {
        match self {
            SheetPoint::Plan { .. } => Place::Plan,
            SheetPoint::Profile { .. } => Place::Profile,
            SheetPoint::Paper { .. } => Place::Paper,
        }
    }
}

/// Where an annotation's points are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The plan panel.
    Plan,
    /// The profile panel.
    Profile,
    /// The paper.
    Paper,
}

impl Place {
    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Place::Plan => "in the plan",
            Place::Profile => "in the profile",
            Place::Paper => "on the paper",
        }
    }
}

/// An annotation of the sheets, as kept (the session's annotation JSON:
/// its other fields are not read here).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetAnnotation {
    /// Its id.
    pub id: String,
    /// Its shape.
    #[serde(rename = "tool")]
    pub shape: Shape,
    /// Its points (as many as its shape takes), all of one place.
    #[serde(rename = "anchors")]
    pub points: Vec<SheetPoint>,
    /// Its text (an arrow's at its tail, a dimension's in place of the
    /// length measured).
    #[serde(default)]
    pub text: String,
    /// Its text size, mm (none: [`TEXT_SIZE`]).
    #[serde(default)]
    pub size: Option<f64>,
}

impl SheetAnnotation {
    /// Its route (its first point's).
    pub fn route(&self) -> &str {
        self.points.first().map_or("", |p| p.route())
    }

    /// Where its points are (a leader: its text's, on the paper).
    pub fn place(&self) -> Option<Place> {
        self.points.first().map(SheetPoint::place)
    }

    /// Where it points to: a leader's head (in the plan or the profile), a
    /// detail inset's place (in the plan), else where its points are.
    pub fn target_place(&self) -> Option<Place> {
        match self.shape {
            Shape::Leader => self.points.get(1).map(SheetPoint::place),
            Shape::Detail => self.points.get(2).map(SheetPoint::place),
            _ => self.place(),
        }
    }

    /// Whether it is a leader as kept: its text on the paper, its head in
    /// the plan or the profile of the same route.
    fn is_leader(&self) -> bool {
        self.shape == Shape::Leader
            && matches!(
                self.points.as_slice(),
                [SheetPoint::Paper { route: r0, .. }, head]
                    if head.place() != Place::Paper && head.route() == r0
            )
    }

    /// Whether it is a detail inset as kept: two corners on the paper and
    /// its place in the plan, all of one route.
    pub(crate) fn is_detail(&self) -> bool {
        self.shape == Shape::Detail
            && matches!(
                self.points.as_slice(),
                [
                    SheetPoint::Paper { route: r0, .. },
                    SheetPoint::Paper { route: r1, .. },
                    SheetPoint::Plan { route: r2, .. },
                ] if r0 == r1 && r1 == r2
            )
    }

    /// Its text size, mm.
    pub fn text_size(&self) -> f64 {
        self.size.unwrap_or(match self.shape {
            Shape::Table => TABLE_TEXT_SIZE,
            _ => TEXT_SIZE,
        })
    }

    /// A table's source (none: not a table, or a source unknown).
    pub fn source(&self) -> Option<Source> {
        (self.shape == Shape::Table)
            .then(|| Source::parse(&self.text))
            .flatten()
    }

    /// A table's or a detail inset's rectangle on the paper: left, top,
    /// right, bottom, mm (none: neither, or not on the paper).
    pub fn table_box(&self) -> Option<[f64; 4]> {
        match (self.shape, self.points.as_slice()) {
            (
                Shape::Table,
                [
                    SheetPoint::Paper { at: a, .. },
                    SheetPoint::Paper { at: b, .. },
                ],
            )
            | (
                Shape::Detail,
                [
                    SheetPoint::Paper { at: a, .. },
                    SheetPoint::Paper { at: b, .. },
                    _,
                ],
            ) => Some([
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[0].max(b[0]),
                a[1].max(b[1]),
            ]),
            _ => None,
        }
    }

    /// Its distances along the route: the least and the largest, m.
    fn along_range(&self) -> [f64; 2] {
        self.points
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |r, p| {
                [r[0].min(p.along()), r[1].max(p.along())]
            })
    }
}

/// A panel of a sheet: its rectangle and how heights or offsets map
/// into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// Left, top, width, height, mm.
    pub rect: [f64; 4],
}

/// One part of the profile panel with its own height range (a stepped
/// datum: more than one).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfilePart {
    /// Its stretch along the route, m.
    pub along: [f64; 2],
    /// The height at the panel's top, m.
    pub top: f64,
}

/// Where things are on one sheet of a route: what places an annotation
/// on it and finds the point under a click ([`SheetPlace::locate`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SheetPlace {
    /// The route.
    pub route: String,
    /// The paper, mm.
    pub paper: [f64; 2],
    /// The stretch along the route drawn, m.
    pub from: f64,
    /// Its end, m.
    pub to: f64,
    /// The last sheet of the route (it holds its end too).
    pub last: bool,
    /// The left edge of the panels, mm.
    pub left: f64,
    /// mm per m along the route.
    pub h: f64,
    /// The plan panel and its axis (y, mm) and mm per m across (none: the
    /// profile alone).
    pub plan: Option<(Panel, f64, f64)>,
    /// The profile panel, its parts and mm per m of height.
    pub profile: (Panel, Vec<ProfilePart>, f64),
    /// The tables placed on an earlier sheet whose rows continue on this
    /// one (their ids): shown here too ([`crate::inset`]).
    pub continued: Vec<String>,
    /// The true plan's turn (none: the plan straightened along the
    /// route): a point in the plan stands where its station and offset
    /// are on the ground ([`crate::true_plan`]).
    pub turn: Option<crate::true_plan::PlanTurn>,
    /// The route's structures: id, distance along the route and offset,
    /// m (a detail inset placed at one shows it: [`crate::detail`]).
    pub structures: Vec<(String, f64, f64)>,
    /// The detail insets showing a structure, each with the distance
    /// along the route where that structure stands now (id, m): the
    /// sheet holding it shows the inset ([`crate::detail::follow`]).
    pub followed: Vec<(String, f64)>,
}

impl SheetPlace {
    /// x on the paper of distance `along`, mm.
    fn x(&self, along: f64) -> f64 {
        self.left + (along - self.from) * self.h
    }

    /// The profile part holding `along` (the first of two at a step).
    fn part(&self, along: f64) -> Option<&ProfilePart> {
        let parts = &self.profile.1;
        parts
            .iter()
            .find(|p| along <= p.along[1] + 1e-6)
            .or(parts.last())
    }

    /// Whether this sheet holds distance `along` (a paper annotation's
    /// sheet): from its start to before its end, the last sheet its end
    /// too.
    pub fn holds(&self, along: f64) -> bool {
        along >= self.from - 1e-6
            && (along < self.to - 1e-6 || (self.last && along <= self.to + 1e-6))
    }

    /// Point `p` on the paper, mm (none: its plan is not drawn, or it is
    /// of another route).
    pub fn to_paper(&self, p: &SheetPoint) -> Option<[f64; 2]> {
        if p.route() != self.route {
            return None;
        }
        match p {
            SheetPoint::Plan { along, offset, .. } => {
                let (_, axis, k) = self.plan.as_ref()?;
                Some(match &self.turn {
                    Some(t) => t.at(*along, *offset),
                    None => [self.x(*along), axis + offset * k],
                })
            }
            SheetPoint::Profile { along, height, .. } => {
                let part = self.part(*along)?;
                Some([
                    self.x(*along),
                    self.profile.0.rect[1] + (part.top - height) * self.profile.2,
                ])
            }
            SheetPoint::Paper { at, .. } => Some(*at),
        }
    }

    /// The point at `mm` on the paper in the place `place`: in the plan or
    /// the profile its distance along the route and offset or height
    /// (outside the panel too: the second point of a shape follows its
    /// first's place); on the paper, the sheet's middle as its distance.
    pub fn point(&self, place: Place, mm: [f64; 2]) -> Option<SheetPoint> {
        let route = self.route.clone();
        let along = self.from + (mm[0] - self.left) / self.h;
        Some(match place {
            Place::Plan => {
                let (_, axis, k) = self.plan.as_ref()?;
                match &self.turn {
                    Some(t) => {
                        let (along, offset) = t.station_offset(mm);
                        SheetPoint::Plan {
                            route,
                            along,
                            offset,
                        }
                    }
                    None => SheetPoint::Plan {
                        route,
                        along,
                        offset: (mm[1] - axis) / k,
                    },
                }
            }
            Place::Profile => {
                let part = self.part(along)?;
                SheetPoint::Profile {
                    route,
                    along,
                    height: part.top - (mm[1] - self.profile.0.rect[1]) / self.profile.2,
                }
            }
            Place::Paper => SheetPoint::Paper {
                route,
                along: 0.5 * (self.from + self.to),
                at: mm,
            },
        })
    }

    /// The place under `mm`: the plan panel, the profile panel, else the
    /// paper.
    pub fn place_at(&self, mm: [f64; 2]) -> Place {
        let inside = |r: [f64; 4]| {
            mm[0] >= r[0] && mm[0] <= r[0] + r[2] && mm[1] >= r[1] && mm[1] <= r[1] + r[3]
        };
        if self.plan.as_ref().is_some_and(|(p, ..)| inside(p.rect)) {
            Place::Plan
        } else if inside(self.profile.0.rect) {
            Place::Profile
        } else {
            Place::Paper
        }
    }

    /// The point under `mm` in the place under it ([`Self::place_at`]).
    pub fn locate(&self, mm: [f64; 2]) -> Option<SheetPoint> {
        self.point(self.place_at(mm), mm)
    }

    /// Whether annotation `a` is drawn on this sheet: of its route; on
    /// the paper, this sheet holding its distance; in the plan or the
    /// profile, a point within this sheet's stretch (a text: its point).
    pub fn shows(&self, a: &SheetAnnotation) -> bool {
        if a.route() != self.route || a.points.len() != a.shape.points() {
            return false;
        }
        if a.shape == Shape::Leader {
            // On the sheet holding its head (the plan drawn when it is in
            // the plan).
            return a.is_leader()
                && self.holds(a.points[1].along())
                && (a.points[1].place() != Place::Plan || self.plan.is_some());
        }
        if a.shape == Shape::Detail {
            // On the sheet holding its place (a structure: where it
            // stands now).
            let along = self
                .followed
                .iter()
                .find(|(id, _)| *id == a.id)
                .map_or(a.points[2].along(), |(_, s)| *s);
            return a.is_detail() && self.holds(along);
        }
        if a.shape == Shape::Table {
            // A table of the sheet's structures is on every sheet; one of
            // the line on its sheet and those it continues on.
            return a.place() == Some(Place::Paper)
                && (a.source().is_some_and(|s| s.per_sheet())
                    || self.holds(a.points[0].along())
                    || self.continued.contains(&a.id));
        }
        match a.place() {
            None => false,
            Some(Place::Paper) => self.holds(a.points[0].along()),
            Some(Place::Plan) if self.plan.is_none() => false,
            Some(_) => {
                let [lo, hi] = a.along_range();
                lo <= self.to + 1e-6 && hi >= self.from - 1e-6
            }
        }
    }

    /// The rectangle annotation `a` is clipped to (its panel; none: the
    /// paper).
    fn clip(&self, a: &SheetAnnotation) -> Option<[f64; 4]> {
        if matches!(a.shape, Shape::Leader | Shape::Detail) {
            return None;
        }
        match a.place()? {
            Place::Plan => self.plan.as_ref().map(|(p, ..)| p.rect),
            Place::Profile => Some(self.profile.0.rect),
            Place::Paper => None,
        }
    }

    /// Annotation `a`'s points on this sheet's paper, mm.
    pub fn paper_points(&self, a: &SheetAnnotation) -> Option<Vec<[f64; 2]>> {
        a.points.iter().map(|p| self.to_paper(p)).collect()
    }
}

/// What annotation `a` measures when its text is empty (a dimension): in
/// the plan the distance in the straightened plan (the true plan: on the
/// ground), in the profile the
/// height between its ends when it stands more upright than flat on the
/// paper, else the distance along the route, m; on the paper, mm.
pub fn measured(a: &SheetAnnotation, place: &SheetPlace) -> Option<String> {
    let [p, q] = [a.points.first()?, a.points.get(1)?];
    Some(match (p, q) {
        (
            SheetPoint::Plan {
                along: a0,
                offset: o0,
                ..
            },
            SheetPoint::Plan {
                along: a1,
                offset: o1,
                ..
            },
        ) => match &place.turn {
            // The true plan: the distance on the ground.
            Some(t) => {
                let p = ohl_line::route::point_at(&t.centre, *a0, *o0);
                let q = ohl_line::route::point_at(&t.centre, *a1, *o1);
                format!("{:.1} m", (q[0] - p[0]).hypot(q[1] - p[1]))
            }
            None => format!("{:.1} m", (a1 - a0).hypot(o1 - o0)),
        },
        (
            SheetPoint::Profile {
                along: a0,
                height: h0,
                ..
            },
            SheetPoint::Profile {
                along: a1,
                height: h1,
                ..
            },
        ) => {
            let upright = ((h1 - h0) * place.profile.2).abs() > ((a1 - a0) * place.h).abs();
            if upright {
                format!("{:.2} m", (h1 - h0).abs())
            } else {
                format!("{:.1} m", (a1 - a0).abs())
            }
        }
        (SheetPoint::Paper { at: x, .. }, SheetPoint::Paper { at: y, .. }) => {
            format!("{:.0} mm", (y[0] - x[0]).hypot(y[1] - x[1]))
        }
        _ => return None,
    })
}

/// A text item of the annotations.
fn text(at: [f64; 2], size: f64, anchor: Anchor, color: Color, t: &str) -> Item {
    Item::Text(Text {
        layer: Layer::Annotation,
        at,
        text: t.to_owned(),
        size,
        anchor,
        bold: false,
        color,
    })
}

/// A path of the annotations.
fn path(points: Vec<[f64; 2]>, closed: bool, pen: &Pen) -> Item {
    Item::Path(Path {
        layer: Layer::Annotation,
        points,
        closed,
        pen: pen.clone(),
        title: None,
    })
}

/// An arrow's head at `tip`, coming from `from`: two strokes 2.5 mm long
/// at ±20°.
fn head(tip: [f64; 2], from: [f64; 2], pen: &Pen) -> Item {
    let (dx, dy) = (from[0] - tip[0], from[1] - tip[1]);
    let len = dx.hypot(dy).max(1e-9);
    let (ux, uy) = (dx / len, dy / len);
    let side = |a: f64| {
        let (c, s) = (a.cos(), a.sin());
        [
            tip[0] + 2.5 * (ux * c - uy * s),
            tip[1] + 2.5 * (ux * s + uy * c),
        ]
    };
    let a = 20f64.to_radians();
    path(vec![side(a), tip, side(-a)], false, pen)
}

/// The lines of a text at `at` (its first line's baseline), each
/// `1.3 × size` under the one before.
fn lines(items: &mut Vec<Item>, at: [f64; 2], size: f64, anchor: Anchor, color: Color, t: &str) {
    for (k, l) in t.lines().enumerate() {
        items.push(text(
            [at[0], at[1] + k as f64 * 1.3 * size],
            size,
            anchor,
            color,
            l,
        ));
    }
}

/// A cloud around the rectangle of corners `a` and `b`: arcs of about
/// 4 mm along each side, bulging outwards.
fn cloud(a: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let mut out = Vec::new();
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        let len = (q[0] - p[0]).hypot(q[1] - p[1]);
        let n = (len / 4.0).round().max(1.0) as usize;
        // Outwards: the side's normal to the left of its way round
        // (clockwise on paper, y down).
        let (ux, uy) = ((q[0] - p[0]) / len.max(1e-9), (q[1] - p[1]) / len.max(1e-9));
        let normal = [uy, -ux];
        for i in 0..n {
            let s0 = i as f64 / n as f64;
            let s1 = (i + 1) as f64 / n as f64;
            let r = 0.5 * len / n as f64;
            let mid = [
                p[0] + (q[0] - p[0]) * 0.5 * (s0 + s1),
                p[1] + (q[1] - p[1]) * 0.5 * (s0 + s1),
            ];
            for j in 0..8 {
                let t = std::f64::consts::PI * j as f64 / 8.0;
                // From the arc's start round to its end, bulging out.
                let (c, s) = (t.cos(), t.sin());
                out.push([
                    mid[0] - ux * r * c + normal[0] * r * s,
                    mid[1] - uy * r * c + normal[1] * r * s,
                ]);
            }
        }
    }
    out
}

/// The items of annotation `a` at its points `p` on the paper, mm.
fn items_of(a: &SheetAnnotation, p: &[[f64; 2]], place: &SheetPlace, pen: &Pen) -> Vec<Item> {
    let mut items = Vec::new();
    let size = a.text_size();
    let color = pen.color;
    match a.shape {
        Shape::Text => lines(&mut items, p[0], size, Anchor::Start, color, &a.text),
        Shape::Line => items.push(path(p.to_vec(), false, pen)),
        Shape::Arrow => {
            items.push(path(p.to_vec(), false, pen));
            items.push(head(p[1], p[0], pen));
            if !a.text.trim().is_empty() {
                // The text beyond the tail, away from the head.
                let right = p[1][0] >= p[0][0];
                let (x, anchor) = if right {
                    (p[0][0] - 1.0, Anchor::End)
                } else {
                    (p[0][0] + 1.0, Anchor::Start)
                };
                lines(
                    &mut items,
                    [x, p[0][1] + size / 3.0],
                    size,
                    anchor,
                    color,
                    &a.text,
                );
            }
        }
        Shape::Cloud => items.push(path(cloud(p[0], p[1]), true, pen)),
        // Its rows are made when the sheets are drawn: [`crate::inset`];
        // a detail inset's window: [`crate::detail`].
        Shape::Table | Shape::Detail => {}
        Shape::Leader => {
            lines(&mut items, p[0], size, Anchor::Start, color, &a.text);
            let tail = leader_tail(a, p[0], p[1]);
            items.push(path(vec![tail, p[1]], false, pen));
            items.push(head(p[1], tail, pen));
        }
        Shape::Dimension => {
            items.push(path(p.to_vec(), false, pen));
            items.push(head(p[0], p[1], pen));
            items.push(head(p[1], p[0], pen));
            let label = if a.text.trim().is_empty() {
                measured(a, place).unwrap_or_default()
            } else {
                a.text.clone()
            };
            let mid = [0.5 * (p[0][0] + p[1][0]), 0.5 * (p[0][1] + p[1][1])];
            // Over the line (beside it when it stands upright).
            let upright = (p[1][1] - p[0][1]).abs() > (p[1][0] - p[0][0]).abs();
            let (at, anchor) = if upright {
                ([mid[0] + 1.0, mid[1] + size / 3.0], Anchor::Start)
            } else {
                ([mid[0], mid[1] - 1.0], Anchor::Middle)
            };
            lines(&mut items, at, size, anchor, color, &label);
        }
    }
    items
}

/// The pen of the annotations: the template's for [`Layer::Annotation`],
/// else [`COLOR`] at [`PEN_WIDTH`].
pub(crate) fn pen(t: &crate::template::SheetTemplate) -> Pen {
    t.pen(Layer::Annotation, Pen::new(COLOR, PEN_WIDTH))
}

/// Where a leader's line leaves its text at `at` (its first line's
/// baseline) towards its head `to`: 1 mm beside the text's box, on the
/// side facing the head, at the middle of the first line.
pub fn leader_tail(a: &SheetAnnotation, at: [f64; 2], to: [f64; 2]) -> [f64; 2] {
    let b = text_box(a, at);
    let y = at[1] - 0.35 * a.text_size();
    if to[0] >= 0.5 * (b[0] + b[2]) {
        [b[2] + 1.0, y]
    } else {
        [b[0] - 1.0, y]
    }
}

/// Draws the annotations of `list` this sheet shows ([`SheetPlace::shows`])
/// into `items`: in the plan and the profile clipped to their panel.
pub(crate) fn draw(items: &mut Vec<Item>, place: &SheetPlace, list: &[SheetAnnotation], pen: &Pen) {
    for a in list.iter().filter(|a| place.shows(a)) {
        let Some(p) = place.paper_points(a) else {
            continue;
        };
        let drawn = items_of(a, &p, place, pen);
        match place.clip(a) {
            Some(rect) => items.push(Item::Clip(Clip { rect, items: drawn })),
            None => items.extend(drawn),
        }
    }
}

/// The annotations of `route` in `list` that none of the sheets `places`
/// shows (a station range narrowed, the plan left out …): their ids.
pub fn not_shown<'a>(
    route: &str,
    list: &'a [SheetAnnotation],
    places: &[SheetPlace],
) -> Vec<&'a str> {
    list.iter()
        .filter(|a| a.route() == route && !places.iter().any(|p| p.shows(a)))
        .map(|a| a.id.as_str())
        .collect()
}

/// The annotations on the paper of this sheet that fall outside it,
/// partly or wholly (placed on a larger paper, the paper changed since):
/// in words, one each (none: all on it). Their extent: a text's box, a
/// table's room, the other shapes' points.
pub fn off_paper(place: &SheetPlace, list: &[SheetAnnotation]) -> Vec<String> {
    let [w, h] = place.paper;
    list.iter()
        .filter(|a| a.place() == Some(Place::Paper) && place.shows(a))
        .filter_map(|a| {
            let b = match (a.shape, a.table_box()) {
                (Shape::Table | Shape::Detail, Some(b)) => b,
                (Shape::Text | Shape::Leader, _) => text_box(a, place.paper_points(a)?[0]),
                _ => place.paper_points(a)?.iter().fold(
                    [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                    |b, q| {
                        [
                            b[0].min(q[0]),
                            b[1].min(q[1]),
                            b[2].max(q[0]),
                            b[3].max(q[1]),
                        ]
                    },
                ),
            };
            let outside = b[0] < -1e-6 || b[1] < -1e-6 || b[2] > w + 1e-6 || b[3] > h + 1e-6;
            let wholly = b[0] > w || b[1] > h || b[2] < 0.0 || b[3] < 0.0;
            outside.then(|| {
                format!(
                    "{} {} {} outside the paper ({w:.0} × {h:.0} mm; placed on a larger one?): \
                     move it on the Sheet preview",
                    a.shape.name(),
                    a.id,
                    if wholly { "lies wholly" } else { "runs partly" }
                )
            })
        })
        .collect()
}

/// Whether annotation `a` lies within `tolerance` mm of `mm` on this
/// sheet: a line of it, its cloud's rectangle, a text's box (its width
/// estimated from its characters).
pub fn hit(a: &SheetAnnotation, place: &SheetPlace, mm: [f64; 2], tolerance: f64) -> bool {
    if !place.shows(a) {
        return false;
    }
    if a.shape == Shape::Detail {
        // Its box, or its place's mark in the plan.
        let on_mark = place
            .to_paper(&a.points[2])
            .is_some_and(|p| (p[0] - mm[0]).hypot(p[1] - mm[1]) <= 2.0 * tolerance);
        return on_mark
            || a.table_box().is_some_and(|b| {
                mm[0] >= b[0] - tolerance
                    && mm[0] <= b[2] + tolerance
                    && mm[1] >= b[1] - tolerance
                    && mm[1] <= b[3] + tolerance
            });
    }
    let Some(p) = place.paper_points(a) else {
        return false;
    };
    let near_segment = |s: [f64; 2], e: [f64; 2]| {
        let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((mm[0] - s[0]) * dx + (mm[1] - s[1]) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (mm[0] - s[0] - t * dx).hypot(mm[1] - s[1] - t * dy) <= tolerance
    };
    let in_box = |b: [f64; 4]| {
        mm[0] >= b[0] - tolerance
            && mm[0] <= b[2] + tolerance
            && mm[1] >= b[1] - tolerance
            && mm[1] <= b[3] + tolerance
    };
    match a.shape {
        Shape::Text => in_box(text_box(a, p[0])),
        Shape::Leader => {
            in_box(text_box(a, p[0])) || near_segment(leader_tail(a, p[0], p[1]), p[1])
        }
        Shape::Cloud | Shape::Table => in_box([
            p[0][0].min(p[1][0]),
            p[0][1].min(p[1][1]),
            p[0][0].max(p[1][0]),
            p[0][1].max(p[1][1]),
        ]),
        _ => near_segment(p[0], p[1]),
    }
}

/// A text's box on the paper (left, top, right, bottom, mm) at its point
/// `at`: its lines' widths estimated.
pub fn text_box(a: &SheetAnnotation, at: [f64; 2]) -> [f64; 4] {
    let size = a.text_size();
    let width = a
        .text
        .lines()
        .map(|l| crate::pdf::text_width(l, size, false))
        .fold(0.0, f64::max);
    let n = a.text.lines().count().max(1) as f64;
    [
        at[0],
        at[1] - size,
        at[0] + width,
        at[1] + (n - 1.0) * 1.3 * size + 0.3 * size,
    ]
}

/// Annotation `a` moved by `d` mm on the paper of `place`: each point
/// where it lands, in its own place (none: it cannot be placed there); a
/// detail inset its box only (its place stays).
pub fn moved(a: &SheetAnnotation, place: &SheetPlace, d: [f64; 2]) -> Option<SheetAnnotation> {
    if a.shape == Shape::Detail {
        return moved_points(a, place, d, &|k| k < 2);
    }
    moved_points(a, place, d, &|_| true)
}

/// Annotation `a` with only its point `k` moved by `d` mm on the paper of
/// `place` (a leader's text, or its head; a detail inset's place, 2): as
/// [`moved`].
pub fn moved_point(
    a: &SheetAnnotation,
    place: &SheetPlace,
    d: [f64; 2],
    k: usize,
) -> Option<SheetAnnotation> {
    moved_points(a, place, d, &|j| j == k)
}

/// Annotation `a` with the points `which` takes moved by `d` mm: each in
/// its own place; on the paper it keeps its sheet, a leader's text the
/// sheet of its head, a detail inset's box the sheet of its place.
fn moved_points(
    a: &SheetAnnotation,
    place: &SheetPlace,
    d: [f64; 2],
    which: &dyn Fn(usize) -> bool,
) -> Option<SheetAnnotation> {
    let mut points = a
        .points
        .iter()
        .enumerate()
        .map(|(k, p)| {
            // (A point that stays need not be on this sheet's paper: a
            // detail's place on a sheet drawing the profile alone.)
            if which(k) {
                place.to_paper(p)
            } else {
                Some([0.0, 0.0])
            }
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .zip(&a.points)
        .enumerate()
        .map(|(k, (p, old))| {
            if !which(k) {
                return Some(old.clone());
            }
            let new = place.point(old.place(), [p[0] + d[0], p[1] + d[1]])?;
            // On the paper it keeps the sheet it was on.
            Some(match (new, old) {
                (SheetPoint::Paper { route, at, .. }, SheetPoint::Paper { along, .. }) => {
                    SheetPoint::Paper {
                        route,
                        along: *along,
                        at,
                    }
                }
                (new, _) => new,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if a.shape == Shape::Leader
        && let [SheetPoint::Paper { along, .. }, head] = points.as_mut_slice()
    {
        *along = head.along();
    }
    if a.shape == Shape::Detail
        && let [
            SheetPoint::Paper { along: a0, .. },
            SheetPoint::Paper { along: a1, .. },
            at,
        ] = points.as_mut_slice()
    {
        (*a0, *a1) = (at.along(), at.along());
    }
    Some(SheetAnnotation {
        points,
        ..a.clone()
    })
}
