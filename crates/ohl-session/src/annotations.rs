// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Annotations (phase 2 of the measuring tools and annotations spec,
//! docs/development/measuring-tools-spec.md; decided 2026-10-25): kept
//! measurements, notes and leaders, each a project object of kind
//! [`Kind::Annotation`] — **stored apart from the line** (like a check
//! report: no part of the line, its hash or its checks' state; not in the
//! line file), **shared by everyone** (each carries its author; a
//! designer or admin may add and change any, as reports; a viewer adds,
//! changes, deletes and undoes only their own — decided 2026-11-14), and
//! **deleted with the
//! object it is attached to**: a command that leaves an anchor without
//! its object deletes the annotation in the same log entry
//! (`orphaned`), so one undo brings both back.
//!
//! **Sheet annotations** (roadmap O26 item 1, [`AnnotationKind::Sheet`]):
//! lines, arrows, clouds, dimensions and texts placed by hand on the
//! profile sheets of a route. They are kept the same way, but each point
//! is anchored to the route's drawing, not to the line's objects: in the
//! plan by its distance along the route and its offset
//! ([`Anchor::Plan`]), in the profile by its distance along the route and
//! its height ([`Anchor::Profile`]), or on the paper of the sheet that
//! holds a distance along the route ([`Anchor::Paper`]) — so a sheet
//! annotation stays on "its" sheet when the sheet set is made again with
//! other station ranges, paper or scales. They are not measurements:
//! [`crate::Session::annotations`] leaves them out,
//! [`crate::Session::sheet_annotations`] gives them; they go with their
//! route's alignment.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Command, Kind, SessionError, refused};
use ohl_line::Line;

/// What an annotation is attached to: an object of the line by id (it
/// follows the object; the object deleted, the annotation goes), or a
/// point by its coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)]
pub enum Anchor {
    /// A structure's base.
    Structure {
        /// Its id.
        structure: String,
    },
    /// A point of a structure's members or strings, by its offset from
    /// the structure's base (easting, northing, height; it follows the
    /// structure moved, not turned).
    OnStructure {
        /// The structure.
        structure: String,
        /// From its base, m.
        offset: [f64; 3],
    },
    /// A wire point of a structure (where a wire is clamped), by its set.
    Attachment {
        /// The structure.
        structure: String,
        /// The set.
        set: u32,
    },
    /// A point of a span's wire, by its share of the span's length along
    /// the wire (as solved in the weather case measured).
    Wire {
        /// The section.
        section: String,
        /// The span (0: the section's first).
        span: usize,
        /// Share of the wire's length from its back end, 0 to 1.
        fraction: f64,
    },
    /// A point of a jumper, by its share of its length.
    Jumper {
        /// The jumper.
        jumper: String,
        /// Share of its length from its first end, 0 to 1.
        fraction: f64,
    },
    /// A span point of a section, by its label.
    SpanPoint {
        /// The section.
        section: String,
        /// Its label.
        label: String,
    },
    /// An alignment point.
    AlignmentPoint {
        /// Its id.
        id: String,
    },
    /// A LiDAR point, by its coordinates and class.
    Lidar {
        /// Easting, northing, height, m.
        at: [f64; 3],
        /// Its class.
        class: u8,
    },
    /// A point of a route's plan on its sheets (a sheet annotation): its
    /// distance along the route and its offset from the route's axis.
    Plan {
        /// The route drawn (its alignment's id, as the sheets' route).
        route: String,
        /// Distance along the route from its start, m (the drawing's
        /// station before the alignment's start station and equations).
        along: f64,
        /// Offset from the axis, m (right positive looking ahead).
        offset: f64,
    },
    /// A point of a route's profile on its sheets (a sheet annotation):
    /// its distance along the route and its height.
    Profile {
        /// The route drawn.
        route: String,
        /// Distance along the route from its start, m.
        along: f64,
        /// Height, m (the line's height datum).
        height: f64,
    },
    /// A point on the paper of a route's sheet (a sheet annotation): on
    /// the sheet holding `along`, at `at` mm from the paper's top left
    /// corner (right, down).
    Paper {
        /// The route drawn.
        route: String,
        /// The distance along the route whose sheet it is on, m.
        along: f64,
        /// mm from the paper's top left corner: right, down.
        at: [f64; 2],
    },
    /// A point in space (the ground, a survey point, a point of the
    /// profile's plane).
    Point {
        /// Easting, northing, height, m.
        at: [f64; 3],
        /// What it was (shown).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        what: String,
    },
}

impl Anchor {
    /// The object of the line it is attached to (none: a point in space
    /// or of a cloud).
    pub fn object(&self) -> Option<(Kind, &str)> {
        match self {
            Anchor::Structure { structure }
            | Anchor::OnStructure { structure, .. }
            | Anchor::Attachment { structure, .. } => Some((Kind::Structure, structure)),
            Anchor::Wire { section, .. } | Anchor::SpanPoint { section, .. } => {
                Some((Kind::Section, section))
            }
            Anchor::Jumper { jumper, .. } => Some((Kind::Jumper, jumper)),
            Anchor::AlignmentPoint { id } => Some((Kind::AlignmentPoint, id)),
            Anchor::Plan { route, .. }
            | Anchor::Profile { route, .. }
            | Anchor::Paper { route, .. } => Some((Kind::Alignment, route)),
            Anchor::Lidar { .. } | Anchor::Point { .. } => None,
        }
    }

    /// A sheet annotation's anchor: its route and where along it.
    pub fn on_sheet(&self) -> Option<(&str, f64)> {
        match self {
            Anchor::Plan { route, along, .. }
            | Anchor::Profile { route, along, .. }
            | Anchor::Paper { route, along, .. } => Some((route, *along)),
            _ => None,
        }
    }

    /// Where a sheet anchor is (`plan`, `profile`, `paper`; "" for the
    /// others).
    pub fn place(&self) -> &'static str {
        match self {
            Anchor::Plan { .. } => "plan",
            Anchor::Profile { .. } => "profile",
            Anchor::Paper { .. } => "paper",
            _ => "",
        }
    }

    /// Whether what it is attached to is in `line` (a point always is).
    pub fn holds(&self, line: &Line) -> bool {
        let section = |id: &str| line.sections.iter().find(|s| s.id == id);
        match self {
            Anchor::Structure { structure } | Anchor::OnStructure { structure, .. } => {
                line.structure(structure).is_some()
            }
            Anchor::Attachment { structure, set } => line
                .wire_point(&ohl_line::SectionPoint::new(structure.clone(), *set))
                .is_some(),
            Anchor::Wire {
                section: s, span, ..
            } => section(s).is_some_and(|x| *span + 1 < x.points.len()),
            Anchor::Jumper { jumper, .. } => line.jumpers.iter().any(|j| &j.id == jumper),
            Anchor::SpanPoint { section: s, label } => {
                section(s).is_some_and(|x| x.span_points.iter().any(|p| &p.label == label))
            }
            Anchor::AlignmentPoint { id } => line.alignment_points.iter().any(|p| &p.id == id),
            // A sheet annotation goes with its route's alignment.
            Anchor::Plan { route, .. }
            | Anchor::Profile { route, .. }
            | Anchor::Paper { route, .. } => line.alignments.iter().any(|a| &a.id == route),
            Anchor::Lidar { .. } | Anchor::Point { .. } => true,
        }
    }
}

/// What an annotation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationKind {
    /// A kept measurement, drawn as a dimension.
    Dimension,
    /// Text with an arrow to its anchor.
    Leader,
    /// Text at its anchor.
    Note,
    /// Drawn by hand on a route's profile sheets ([`SHEET_SHAPES`]): its
    /// anchors are [`Anchor::Plan`], [`Anchor::Profile`] or
    /// [`Anchor::Paper`] (all of one).
    Sheet,
}

/// The shapes of a sheet annotation (its `tool`) and how many anchors
/// each takes: a line, an arrow (its head at the second point, the text at
/// the first), a cloud (two opposite corners), a dimension (its two ends;
/// the text in place of the length measured), a text and a table (two
/// opposite corners on the paper; its text the table's source, roadmap
/// O26 item 2: `report:<name>` a saved check report, `bom` the bill of
/// materials of the sheet's structures, `heights` their heights) and a
/// leader (roadmap O26 part 3: its text on the paper, its head in the plan
/// or the profile — a shape of two places; the paper point's `along` is
/// its head's, the sheet it is drawn on) and a plan detail inset (roadmap
/// O26 item 5: two opposite corners on the paper, then the place it shows
/// in the plan; the paper points' `along` its place's; its text what it
/// shows, `at=structure:<id>` or `at=point`, with `scale=`, `label=` and
/// `turn=`, separated by `;`).
pub const SHEET_SHAPES: [(&str, usize); 8] = [
    ("line", 2),
    ("arrow", 2),
    ("cloud", 2),
    ("dimension", 2),
    ("text", 1),
    ("table", 2),
    ("leader", 2),
    ("detail", 3),
];

/// The text sizes of a sheet annotation, mm on paper.
pub const SHEET_TEXT_SIZES: std::ops::RangeInclusive<f64> = 1.0..=20.0;

/// The value an annotation had when it was last computed (a reader
/// without the solved line shows it, saying so).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastValue {
    /// The value, as computed.
    pub value: f64,
    /// Its unit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The weather case it was computed in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub case: String,
}

/// An annotation, as kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annotation {
    /// Its id (unique among the line's annotations).
    pub id: String,
    /// What it is.
    pub kind: AnnotationKind,
    /// A dimension's measurement: `distance`, `height`, `stations`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tool: String,
    /// What it is attached to (a dimension: its ends; a leader or a note:
    /// one).
    pub anchors: Vec<Anchor>,
    /// A leader's or a note's text; a dimension's prefix.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Who made it.
    #[serde(default)]
    pub author: String,
    /// When (UTC, `YYYY-MM-DDTHH:MM:SSZ`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub time: String,
    /// The value when last computed (a dimension).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<LastValue>,
    /// A sheet annotation's text size, mm on paper (none: 2.5 mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
}

impl Annotation {
    /// The command keeping it (replacing one of its id).
    pub fn put(&self) -> Command {
        Command::Put {
            kind: Kind::Annotation,
            id: self.id.clone(),
            value: serde_json::to_value(self).expect("serialises"),
            ord: None,
        }
    }

    /// Whether every anchor's object is in `line`.
    pub fn holds(&self, line: &Line) -> bool {
        self.anchors.iter().all(|a| a.holds(line))
    }
}

/// The command deleting annotation `id`.
pub fn delete(id: &str) -> Command {
    Command::Delete {
        kind: Kind::Annotation,
        id: id.to_owned(),
        confirm: false,
    }
}

/// Whether `command` only puts or deletes annotations (a batch of them
/// too).
pub fn only(command: &Command) -> bool {
    match command {
        Command::Put {
            kind: Kind::Annotation,
            ..
        }
        | Command::Delete {
            kind: Kind::Annotation,
            ..
        } => true,
        Command::Batch { commands } => !commands.is_empty() && commands.iter().all(only),
        _ => false,
    }
}

/// Whether `command` only adds, changes or deletes annotations `user`
/// wrote — what a viewer may do (decided 2026-11-14). `existing`: the
/// annotation kept now under an id.
pub(crate) fn own_only<'a>(
    command: &Command,
    user: &str,
    existing: &dyn Fn(&str) -> Option<&'a Value>,
) -> bool {
    let by_user = |v: &Value| v.get("author").and_then(Value::as_str) == Some(user);
    match command {
        Command::Put {
            kind: Kind::Annotation,
            id,
            value,
            ..
        } => by_user(value) && existing(id).is_none_or(by_user),
        Command::Delete {
            kind: Kind::Annotation,
            id,
            ..
        } => existing(id).is_some_and(by_user),
        Command::Batch { commands } => {
            !commands.is_empty() && commands.iter().all(|c| own_only(c, user, existing))
        }
        _ => false,
    }
}

/// An annotation's value as kept, checked: it reads, its id matches, it
/// has an anchor (a dimension: as many as its measurement takes).
pub(crate) fn check_value(id: &str, value: &Value) -> Result<(), SessionError> {
    let a: Annotation = serde_json::from_value(value.clone())
        .map_err(|e| refused(format!("annotation {id}: {e}")))?;
    if a.id != id {
        return Err(refused(format!(
            "annotation {id}: its \"id\" field differs"
        )));
    }
    if a.kind == AnnotationKind::Sheet {
        return check_sheet(id, &a);
    }
    if let Some(x) = a.anchors.iter().find(|x| x.on_sheet().is_some()) {
        return Err(refused(format!(
            "annotation {id}: a point of a sheet ({}) on a measurement or a note",
            x.place()
        )));
    }
    let wanted = match (a.kind, a.tool.as_str()) {
        (AnnotationKind::Dimension, "height" | "clearance") => 1,
        (
            AnnotationKind::Dimension,
            "distance" | "stations" | "wire_to_wire" | "wire_to_object",
        ) => 2,
        // Three points, the vertex second (2026-11-04).
        (AnnotationKind::Dimension, "angle") => 3,
        (AnnotationKind::Dimension, other) => {
            return Err(refused(format!(
                "annotation {id}: measurement \"{other}\" (distance, height, stations, \
                 wire_to_wire, clearance, wire_to_object or angle)"
            )));
        }
        _ => 1,
    };
    if a.anchors.len() != wanted {
        return Err(refused(format!(
            "annotation {id}: {} anchors, {wanted} wanted",
            a.anchors.len()
        )));
    }
    if let Some(f) = a.anchors.iter().find_map(|x| match x {
        Anchor::Wire { fraction, .. } | Anchor::Jumper { fraction, .. } => Some(*fraction),
        _ => None,
    }) && !(0.0..=1.0).contains(&f)
    {
        return Err(refused(format!(
            "annotation {id}: a fraction of {f} (0 to 1)"
        )));
    }
    Ok(())
}

/// A sheet annotation checked: a shape of [`SHEET_SHAPES`] with its
/// anchors, all of one place (the plan, the profile or the paper) of one
/// route, finite; a text with its text; a size within
/// [`SHEET_TEXT_SIZES`].
fn check_sheet(id: &str, a: &Annotation) -> Result<(), SessionError> {
    let Some((_, wanted)) = SHEET_SHAPES.iter().find(|(s, _)| *s == a.tool) else {
        let shapes: Vec<&str> = SHEET_SHAPES.iter().map(|(s, _)| *s).collect();
        return Err(refused(format!(
            "annotation {id}: shape \"{}\" ({})",
            a.tool,
            shapes.join(", ")
        )));
    };
    if a.anchors.len() != *wanted {
        return Err(refused(format!(
            "annotation {id}: {} points, a {} takes {wanted}",
            a.anchors.len(),
            a.tool
        )));
    }
    let mut first: Option<(&str, &str)> = None;
    for (k, x) in a.anchors.iter().enumerate() {
        let Some((route, along)) = x.on_sheet() else {
            return Err(refused(format!(
                "annotation {id}: a sheet annotation's points are on the plan, the profile or \
                 the paper of a sheet"
            )));
        };
        // A leader's head: in the plan or the profile of its text's route.
        let leader_head = a.tool == "leader" && first.is_some();
        if a.tool == "detail" {
            // Two corners on the paper, then its place in the plan.
            let wanted = if k == 2 { "plan" } else { "paper" };
            if first.is_some_and(|q| q.0 != route) || x.place() != wanted {
                return Err(refused(format!(
                    "annotation {id}: a detail inset's two corners are on the paper, its place \
                     in the plan of the same route"
                )));
            }
        } else if leader_head {
            if first.is_some_and(|q| q.0 != route) || !matches!(x.place(), "plan" | "profile") {
                return Err(refused(format!(
                    "annotation {id}: a leader's text is on the paper, its head in the plan or \
                     the profile of the same route"
                )));
            }
        } else if a.tool == "leader" && x.place() != "paper" {
            return Err(refused(format!(
                "annotation {id}: a leader's text is on the paper, its head in the plan or the \
                 profile of the same route"
            )));
        } else if first.is_some_and(|q| q != (route, x.place())) {
            return Err(refused(format!(
                "annotation {id}: its points are on one route, all in its plan, all in its \
                 profile or all on the paper"
            )));
        }
        if first.is_none() || a.tool != "detail" {
            first = Some((route, x.place()));
        }
        let finite = match x {
            Anchor::Plan { offset, .. } => offset.is_finite(),
            Anchor::Profile { height, .. } => height.is_finite(),
            Anchor::Paper { at, .. } => at.iter().all(|v| v.is_finite()),
            _ => true,
        };
        if !finite || !along.is_finite() {
            return Err(refused(format!("annotation {id}: a point is not a number")));
        }
    }
    if matches!(a.tool.as_str(), "text" | "leader") && a.text.trim().is_empty() {
        return Err(refused(format!(
            "annotation {id}: a {} without its text",
            a.tool
        )));
    }
    if a.tool == "detail" && a.text.trim().is_empty() {
        return Err(refused(format!(
            "annotation {id}: a detail inset without what it shows (at=…)"
        )));
    }
    if a.tool == "table" {
        if a.anchors.iter().any(|x| x.place() != "paper") {
            return Err(refused(format!(
                "annotation {id}: a table's corners are on the paper"
            )));
        }
        if a.text.trim().is_empty() {
            return Err(refused(format!(
                "annotation {id}: a table without its source"
            )));
        }
    }
    if let Some(size) = a.size
        && !SHEET_TEXT_SIZES.contains(&size)
    {
        return Err(refused(format!(
            "annotation {id}: text size {size} mm ({} to {} mm)",
            SHEET_TEXT_SIZES.start(),
            SHEET_TEXT_SIZES.end()
        )));
    }
    Ok(())
}

/// The annotations among `objects` whose anchors `line` no longer holds
/// (their object deleted, a span gone): to delete with it.
pub(crate) fn orphaned<'a>(
    objects: impl Iterator<Item = (&'a String, &'a Value)>,
    line: &Line,
) -> Vec<String> {
    objects
        .filter_map(|(id, v)| {
            let a: Annotation = serde_json::from_value(v.clone()).ok()?;
            (!a.holds(line)).then(|| id.clone())
        })
        .collect()
}

impl crate::Session {
    /// The current line's annotations — kept measurements, notes and
    /// leaders; neither the sheet annotations ([`Self::sheet_annotations`])
    /// nor those that do not read —, in the order they were made.
    pub fn annotations(&self) -> Vec<Annotation> {
        self.annotations_where(|a| a.kind != AnnotationKind::Sheet)
    }

    /// The current line's sheet annotations ([`AnnotationKind::Sheet`]),
    /// in the order they were made.
    pub fn sheet_annotations(&self) -> Vec<Annotation> {
        self.annotations_where(|a| a.kind == AnnotationKind::Sheet)
    }

    /// The annotations that read and `keep`, in the order they were made.
    fn annotations_where(&self, keep: impl Fn(&Annotation) -> bool) -> Vec<Annotation> {
        let mut v: Vec<(i64, Annotation)> = self
            .annotation_objects()
            .filter_map(|(_, o)| Some((o.ord, serde_json::from_value((*o.value).clone()).ok()?)))
            .filter(|(_, a): &(i64, Annotation)| keep(a))
            .collect();
        v.sort_by_key(|(ord, _)| *ord);
        v.into_iter().map(|(_, a)| a).collect()
    }

    /// The annotations among the objects, by id (found by their kind: the
    /// views ask for their stamp in every frame, and a country network
    /// holds 75 000 other objects).
    fn annotation_objects(&self) -> impl Iterator<Item = (&(Kind, String), &crate::Object)> {
        self.objects
            .range((Kind::Annotation, String::new())..)
            .take_while(|((k, _), _)| *k == Kind::Annotation)
    }

    /// A stamp that changes whenever an annotation is added, changed or
    /// deleted (to read them again only then).
    pub fn annotations_stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for ((_, id), o) in self.annotation_objects() {
            (id, o.version, o.ord).hash(&mut h);
        }
        self.current_line().hash(&mut h);
        h.finish()
    }
}
