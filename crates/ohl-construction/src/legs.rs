// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Leg extensions and guy lengths from the terrain** (roadmap O30.4):
//! where each leg and each guy of a placed structure meets the ground,
//! and the extension of its type to choose.
//!
//! - **Legs** ([`LegRow`]): each supported joint of a typed structure
//!   (its type with the structure's extension, placed as the structure
//!   places it; [`ohl_structures::StructureType::extended`]) that is not a
//!   guy's anchor. Its **reveal** is how far the foot stands above the
//!   ground straight below it (negative: in the ground). Its **leg line**
//!   is its leg member — of the members ending at it, the one rising most
//!   steeply, as the leg extensions take it — produced below the foot: the
//!   point where that line meets the ground and the length along it from
//!   the foot (positive: the leg is short of the ground by that much along
//!   its slope; negative: the foot is in the ground by that much).
//! - **The extension to choose** ([`Choice`]): of the type's extensions
//!   that keep the structure's height (the same `dz`: the attachments,
//!   the sags and the clearances stay as they are), the one whose feet all
//!   stand within the reveals asked ([`LegOptions`]). Never one leaving a
//!   leg short of the ground: when none fits, the one reaching the ground
//!   with every leg (deeper than asked, said), else none (said, with by how
//!   much the least short one falls short). A type with a **set of leg
//!   extensions** (`[[leg_extension]]`, decided 2026-12-13) has each leg
//!   chosen on its own with every extension tried: per foot, of the leg
//!   as the extension makes it and each length of the set (its point
//!   lowered along the leg's line from where the extension's own leg
//!   extension leaves it), the one within the reveals nearest their
//!   middle, else the least deep one reaching the ground, else none —
//!   the structure judged by the feet of one
//!   [`ohl_structures::StructureType::extended_legs`] call with the legs
//!   chosen, never by the estimate.
//! - **Guys** ([`GuyRow`]): each cable member of the type ending at a
//!   supported joint (its anchor). The guy's line from its attachment
//!   through the type's anchor, produced or shortened to the ground,
//!   gives the anchor on the ground: the guy's length from the attachment
//!   to it (straight), its lead (horizontal, from the structure's centre)
//!   and bearing, and the ground's slope there along the guy.
//!
//! The ground is a height function (easting, northing → elevation; none
//! outside the surface): a leg or guy whose ground is unknown, or whose
//! line leaves the surface before it meets it, is said, never guessed.
//! Theory: `docs/theory/terrain.md`, "Legs, guys and stakes on the ground".

use std::collections::HashMap;

use ohl_line::{Line, Point, Structure};
use ohl_structures::extensions::LEGS;
use ohl_structures::structures::to_global;
use ohl_structures::{LegChoice, StructureLibrary, StructureType};

/// A height function: easting, northing → the ground's elevation (none:
/// outside the surface).
pub type Ground<'a> = &'a (dyn Fn(f64, f64) -> Option<f64> + Sync);

/// The reveals asked of the feet.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct LegOptions {
    /// The least reveal, m: a foot lower than this stands too deep (more
    /// excavation, the steel in the ground).
    pub reveal_min: f64,
    /// The largest reveal, m: a foot higher than this is short of the
    /// ground (its foundation cannot reach it).
    pub reveal_max: f64,
}

impl Default for LegOptions {
    fn default() -> Self {
        Self {
            reveal_min: 0.0,
            reveal_max: 1.0,
        }
    }
}

impl LegOptions {
    /// Refused when the range is empty or not finite.
    pub fn check(&self) -> Result<(), String> {
        if !self.reveal_min.is_finite() || !self.reveal_max.is_finite() {
            return Err("the reveals must be numbers".into());
        }
        if self.reveal_min > self.reveal_max {
            return Err(format!(
                "the least reveal ({:.3} m) is above the largest ({:.3} m)",
                self.reveal_min, self.reveal_max
            ));
        }
        Ok(())
    }

    /// The middle of the range: what a choice aims at.
    fn middle(&self) -> f64 {
        0.5 * (self.reveal_min + self.reveal_max)
    }
}

/// How a foot stands against the reveals asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Fit {
    /// Within them.
    Fits,
    /// Higher than the largest: the leg is short of the ground.
    Short,
    /// Lower than the least: the foot stands too deep.
    Deep,
    /// No ground under it.
    NoGround,
}

impl Fit {
    /// In words, for the tables.
    pub fn name(self) -> &'static str {
        match self {
            Fit::Fits => "fits",
            Fit::Short => "short of the ground",
            Fit::Deep => "too deep",
            Fit::NoGround => "no ground",
        }
    }

    fn of(reveal: Option<f64>, o: &LegOptions) -> Self {
        match reveal {
            None => Fit::NoGround,
            Some(r) if r > o.reveal_max + TOL => Fit::Short,
            Some(r) if r < o.reveal_min - TOL => Fit::Deep,
            Some(_) => Fit::Fits,
        }
    }
}

/// Below this a difference of heights is none, m (rounding of the files'
/// millimetres).
const TOL: f64 = 1e-6;

/// One leg of a placed structure, with the structure's extension.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LegRow {
    /// The structure.
    pub structure: String,
    /// The joint of its type (the foot).
    pub joint: String,
    /// A, B, C, D by quarter (A right-ahead, B left-ahead, C left-back, D
    /// right-back), empty on an axis (a pole's base).
    pub leg: String,
    /// The foot: easting, northing, elevation, m.
    pub foot: Point,
    /// The ground straight below it, m (none: outside the surface).
    pub ground: Option<f64>,
    /// Foot − ground, m: positive above the ground.
    pub reveal: Option<f64>,
    /// Against the reveals asked.
    pub fit: Fit,
    /// Its leg member (none: no member rises from it — the line taken
    /// straight down).
    pub member: Option<String>,
    /// The leg member's length, m.
    pub member_length: Option<f64>,
    /// The leg line's angle from the vertical, degrees.
    pub batter_deg: f64,
    /// Where the leg line meets the ground (none: not found, said in
    /// [`Self::note`]).
    pub meets: Option<Point>,
    /// The length along the leg line from the foot to the ground, m:
    /// positive below the foot (the leg short of the ground by that),
    /// negative above it (the foot in the ground).
    pub to_ground: Option<f64>,
    /// What could not be found, in words (empty: all found).
    pub note: String,
}

impl LegRow {
    /// The leg member's length to the ground: its length plus
    /// [`Self::to_ground`], m.
    pub fn total(&self) -> Option<f64> {
        Some(self.member_length? + self.to_ground?)
    }
}

/// One candidate extension of a structure, judged.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Candidate {
    /// The extension (none: the type as written).
    pub extension: Option<String>,
    /// Each leg's own leg extension with it (empty: every leg as the
    /// extension makes it).
    #[serde(skip_serializing_if = "LegChoice::is_empty")]
    pub legs: LegChoice,
    /// Each foot's reveal with it (joint, leg, reveal; none: no ground).
    pub reveals: Vec<(String, String, Option<f64>)>,
}

impl Candidate {
    /// The extension's name, "(none)" for the type as written, with the
    /// legs chosen one by one ([`name_with`]).
    pub fn name(&self) -> String {
        name_with(self.extension.as_deref(), &self.legs)
    }

    /// Every foot within the reveals asked.
    fn fits(&self, o: &LegOptions) -> bool {
        self.reveals
            .iter()
            .all(|(_, _, r)| Fit::of(*r, o) == Fit::Fits)
    }

    /// Every foot reaches the ground (none short; deeper allowed).
    fn reaches(&self, o: &LegOptions) -> bool {
        self.reveals
            .iter()
            .all(|(_, _, r)| r.is_some_and(|r| r <= o.reveal_max + TOL))
    }

    /// The farthest a foot stands from the middle of the range, m.
    fn spread(&self, o: &LegOptions) -> f64 {
        let m = o.middle();
        self.reveals
            .iter()
            .filter_map(|(_, _, r)| *r)
            .map(|r| (r - m).abs())
            .fold(0.0, f64::max)
    }

    /// The lowest reveal, m.
    fn lowest(&self) -> f64 {
        self.reveals
            .iter()
            .filter_map(|(_, _, r)| *r)
            .fold(f64::INFINITY, f64::min)
    }

    /// The highest reveal, m (the most short).
    fn highest(&self) -> f64 {
        self.reveals
            .iter()
            .filter_map(|(_, _, r)| *r)
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

/// An extension's name, "(none)" for the type as written.
pub fn name_of(extension: Option<&str>) -> String {
    extension.map_or_else(|| "(none)".to_owned(), str::to_owned)
}

/// The legs chosen one by one in words: "leg A +1.5, leg C 0" (empty:
/// none).
pub fn legs_words(legs: &LegChoice) -> String {
    legs.iter()
        .map(|(leg, name)| format!("leg {leg} {name}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// An extension's name with the legs chosen one by one: "E1 with leg A
/// +1.5, leg C 0"; [`name_of`] without legs.
pub fn name_with(extension: Option<&str>, legs: &LegChoice) -> String {
    if legs.is_empty() {
        name_of(extension)
    } else {
        format!("{} with {}", name_of(extension), legs_words(legs))
    }
}

/// What a choice came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Verdict {
    /// The extension as placed fits: kept.
    Keep,
    /// Another extension of the same height fits.
    Change,
    /// None fits, the one chosen reaches the ground with every leg but
    /// some foot stands deeper than asked.
    Deeper,
    /// None reaches the ground with every leg: nothing chosen.
    NoneReaches,
    /// The ground under some foot is unknown: nothing chosen.
    NoGround,
}

impl Verdict {
    /// Whether every foot fits with the extension chosen.
    pub fn fits(self) -> bool {
        matches!(self, Verdict::Keep | Verdict::Change)
    }
}

/// The extension to choose for one structure with legs.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Choice {
    /// The structure.
    pub structure: String,
    /// Its type.
    pub structure_type: String,
    /// Its extension as placed.
    pub current: Option<String>,
    /// Its legs chosen one by one as placed (empty: none).
    #[serde(skip_serializing_if = "LegChoice::is_empty")]
    pub current_legs: LegChoice,
    /// What it came to.
    pub verdict: Verdict,
    /// The extension chosen (with [`Verdict::Keep`], [`Verdict::Change`]
    /// and [`Verdict::Deeper`]).
    pub chosen: Option<Candidate>,
    /// Every extension of the same height tried, the one as placed
    /// first (with a set of leg extensions: each with its legs chosen).
    pub tried: Vec<Candidate>,
    /// The choice in words.
    pub words: String,
}

/// One guy of a placed structure.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct GuyRow {
    /// The structure.
    pub structure: String,
    /// The guy (its member of the type).
    pub member: String,
    /// The joint it is attached to.
    pub attachment_joint: String,
    /// Its anchor's joint in the type.
    pub anchor_joint: String,
    /// Where it is attached: easting, northing, elevation, m.
    pub attachment: Point,
    /// The type's anchor, placed, m.
    pub modelled_anchor: Point,
    /// The guy's length as modelled (attachment to the type's anchor), m.
    pub modelled_length: f64,
    /// The anchor on the ground: where the guy's line meets it (none:
    /// not found, said in [`Self::note`]).
    pub anchor: Option<Point>,
    /// The guy's straight length from the attachment to the anchor on the
    /// ground, m.
    pub length: Option<f64>,
    /// The anchor's horizontal distance from the structure's centre, m.
    pub lead: Option<f64>,
    /// The anchor's bearing from the structure's centre, degrees clockwise
    /// from grid north.
    pub bearing_deg: Option<f64>,
    /// The guy's angle from the horizontal, degrees.
    pub angle_deg: f64,
    /// The ground's slope at the anchor along the guy, degrees: positive
    /// rising away from the structure (over 1 m each way).
    pub slope_deg: Option<f64>,
    /// What could not be found, in words (empty: all found).
    pub note: String,
}

/// The legs, guys and extension choices of a line.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Legs {
    /// Every leg, structure by structure in the line's order.
    pub legs: Vec<LegRow>,
    /// Every guy.
    pub guys: Vec<GuyRow>,
    /// One per structure with legs.
    pub choices: Vec<Choice>,
    /// What was assumed or left out, in words.
    pub notes: Vec<String>,
    /// The reveals asked.
    pub options: LegOptions,
}

impl Choice {
    /// The extension and legs as placed, in words ([`name_with`]).
    pub fn current_name(&self) -> String {
        name_with(self.current.as_deref(), &self.current_legs)
    }

    /// Whether the extension or legs chosen differ from those as placed:
    /// something to apply.
    pub fn changes(&self) -> bool {
        self.chosen
            .as_ref()
            .is_some_and(|c| c.extension != self.current || c.legs != self.current_legs)
    }
}

impl Legs {
    /// The choice for structure `id`.
    pub fn choice(&self, id: &str) -> Option<&Choice> {
        self.choices.iter().find(|c| c.structure == id)
    }
}

/// A foot of a type with one extension, in the structure's axes, placed
/// at the structure's origin (its height adjustment and the extension's
/// lift applied).
#[derive(Debug, Clone)]
struct LocalFoot {
    joint: String,
    leg: String,
    at: [f64; 3],
    /// Down along the leg line (unit), none: straight down.
    down: Option<[f64; 3]>,
    member: Option<(String, f64)>,
    /// How much the extension's own leg extension lowered it, m (0: none);
    /// a leg chosen one by one starts from above that.
    own_drop: f64,
}

/// A guy of a type with one extension, in the structure's axes.
#[derive(Debug, Clone)]
struct LocalGuy {
    member: String,
    top_joint: String,
    anchor_joint: String,
    top: [f64; 3],
    anchor: [f64; 3],
}

/// What a type gives with one extension.
#[derive(Debug, Clone)]
struct Local {
    feet: Vec<LocalFoot>,
    guys: Vec<LocalGuy>,
}

/// The leg the foot at `local` (right, ahead) is: A to D by quarter, empty
/// within 1 mm of an axis (as the staking table names them).
fn leg_of(local: [f64; 2]) -> String {
    LEGS.iter()
        .find(|(_, s)| local[0] * s[0] > 1e-3 && local[1] * s[1] > 1e-3)
        .map_or(String::new(), |(l, _)| (*l).to_owned())
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The feet and guys of type `t` with extension `extension`, in its axes,
/// lifted to stand on the structure's origin.
fn local(t: &StructureType, extension: Option<&str>) -> Result<Local, String> {
    local_legs(t, extension, &ohl_structures::LegChoice::new())
}

/// [`local`] with each leg's own leg extension `legs` (as a structure
/// choosing them places it, decided 2026-12-13).
fn local_legs(
    t: &StructureType,
    extension: Option<&str>,
    legs: &ohl_structures::LegChoice,
) -> Result<Local, String> {
    let body = t.extended_legs(extension, legs)?;
    let lift = t.lift(extension)?;
    // The extension's own leg extensions: the joints they lowered (not
    // those chosen one by one) and by how much.
    let own: Vec<(&str, f64)> = extension
        .and_then(|e| t.extension(e))
        .map(|e| {
            body.lowered
                .iter()
                .filter(|(j, _)| !body.chosen.iter().any(|c| c.0 == *j))
                .filter_map(|(j, leg)| {
                    let l = e.legs.iter().find(|l| l.leg == *leg)?;
                    Some((j.as_str(), l.dz.si()))
                })
                .collect()
        })
        .unwrap_or_default();
    let pos: HashMap<&str, [f64; 3]> = body
        .nodes
        .iter()
        .map(|n| {
            let p = n.point.map(|v| v.si());
            (n.id.as_str(), [p[0], p[1], p[2] + lift])
        })
        .collect();
    let supported: Vec<&str> = body
        .nodes
        .iter()
        .filter(|n| n.support.is_some())
        .map(|n| n.id.as_str())
        .collect();
    let mut guys = Vec::new();
    let mut anchors: Vec<&str> = Vec::new();
    for m in &body.members {
        if m.kind.as_deref() != Some("cable") {
            continue;
        }
        let [a, b] = [m.nodes[0].as_str(), m.nodes[1].as_str()];
        let (top, anchor) = match (supported.contains(&a), supported.contains(&b)) {
            (false, true) => (a, b),
            (true, false) => (b, a),
            _ => continue,
        };
        let (Some(&tp), Some(&ap)) = (pos.get(top), pos.get(anchor)) else {
            continue;
        };
        anchors.push(anchor);
        guys.push(LocalGuy {
            member: m.id.clone(),
            top_joint: top.to_owned(),
            anchor_joint: anchor.to_owned(),
            top: tp,
            anchor: ap,
        });
    }
    let mut feet = Vec::new();
    for id in supported.iter().filter(|id| !anchors.contains(id)) {
        let at = pos[id];
        // The leg member: of the members ending here (guys left out), the
        // one rising most steeply to a joint above.
        let leg = body
            .members
            .iter()
            .filter(|m| m.kind.as_deref() != Some("cable"))
            .filter_map(|m| {
                let other = match (m.nodes[0].as_str(), m.nodes[1].as_str()) {
                    (a, b) if a == *id => b,
                    (a, b) if b == *id => a,
                    _ => return None,
                };
                let d = sub(at, *pos.get(other)?);
                let len = norm(d);
                (d[2] < -1e-3).then(|| (-d[2] / len, m.id.clone(), d, len))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        feet.push(LocalFoot {
            joint: (*id).to_owned(),
            leg: leg_of([at[0], at[1]]),
            at,
            down: leg.as_ref().map(|(_, _, d, len)| d.map(|v| v / len)),
            member: leg.map(|(_, id, _, len)| (id, len)),
            own_drop: own.iter().find(|o| o.0 == *id).map_or(0.0, |o| o.1),
        });
    }
    Ok(Local { feet, guys })
}

/// The point `local` of structure `s` (its axes, from its origin at the
/// ground) in the line's coordinates, its height adjustment applied.
fn place(s: &Structure, local: [f64; 3]) -> Point {
    to_global(ohl_line::links::feet(s), s.orientation_deg, local)
}

/// A direction `local` of structure `s` in the line's axes.
fn turn(s: &Structure, local: [f64; 3]) -> [f64; 3] {
    to_global([0.0; 3], s.orientation_deg, local)
}

/// Along the line from `p` in unit direction `d`, the first distance at
/// which it meets the ground, searched in steps of `step` up to `most`
/// (then halved to a tenth of a millimetre and taken
/// straight between): `Ok(None)` when it does not
/// within `most`, `Err` with the distance where the ground ends first.
fn meet(ground: Ground<'_>, p: Point, d: [f64; 3], most: f64) -> Result<Option<f64>, f64> {
    let gap = |s: f64| -> Result<f64, f64> {
        let x = [p[0] + s * d[0], p[1] + s * d[1], p[2] + s * d[2]];
        ground(x[0], x[1]).map(|g| x[2] - g).ok_or(s)
    };
    let first = gap(0.0)?;
    if first == 0.0 {
        return Ok(Some(0.0));
    }
    // The step: a quarter metre, finer along a line close to the ground's
    // own slope would only find the same first crossing later.
    let step = 0.25;
    let mut a = 0.0;
    let mut fa = first;
    while a < most {
        let b = (a + step).min(most);
        let fb = gap(b)?;
        if fb == 0.0 {
            return Ok(Some(b));
        }
        if fb.signum() != fa.signum() {
            let (mut lo, mut hi, mut flo, mut fhi) = (a, b, fa, fb);
            while hi - lo > 1e-4 {
                let mid = 0.5 * (lo + hi);
                let fm = gap(mid)?;
                if fm == 0.0 {
                    return Ok(Some(mid));
                }
                if fm.signum() == flo.signum() {
                    lo = mid;
                    flo = fm;
                } else {
                    hi = mid;
                    fhi = fm;
                }
            }
            // The last tenth of a millimetre by a straight line: exact on
            // one plane of the surface.
            return Ok(Some(lo + (hi - lo) * flo / (flo - fhi)));
        }
        a = b;
        fa = fb;
    }
    Ok(None)
}

/// How far along a leg's line the ground is searched, m.
const LEG_SEARCH: f64 = 50.0;

/// Whether the extension of `t` named `e` keeps the height of `current`
/// (the same `dz`, within a millimetre).
fn same_height(t: &StructureType, current: Option<&str>, e: Option<&str>) -> bool {
    let dz = |x: Option<&str>| x.and_then(|n| t.extension(n)).map_or(0.0, |x| x.dz.si());
    (dz(current) - dz(e)).abs() <= 1e-3
}

/// The types' feet and guys per extension, made once each.
type Cache<'a> = HashMap<(&'a str, Option<&'a str>), Result<Local, String>>;

/// What one structure gives.
#[derive(Default)]
struct One {
    legs: Vec<LegRow>,
    guys: Vec<GuyRow>,
    choice: Option<Choice>,
    note: Option<String>,
}

/// The legs, guys and extension choice of structure `s` of type `t`.
fn one<'a>(
    s: &Structure,
    t: &'a StructureType,
    cache: &Cache<'a>,
    ground: Ground<'_>,
    o: &LegOptions,
) -> One {
    let mut out = One::default();
    let current = s.extension.as_deref();
    // A structure choosing its legs one by one: its own feet (made here,
    // the few such structures each once).
    let own = (!s.legs.is_empty()).then(|| local_legs(t, current, &s.legs));
    let here = match own
        .as_ref()
        .or_else(|| cache.get(&(t.id.as_str(), current)))
    {
        Some(Ok(l)) => l,
        Some(Err(e)) => {
            out.note = Some(format!("{}: {e}", s.id));
            return out;
        }
        None => return out,
    };
    for f in &here.feet {
        out.legs.push(leg_row(s, f, ground, o));
    }
    let centre = s.position;
    for g in &here.guys {
        out.guys.push(guy_row(s, g, centre, ground));
    }
    if here.feet.is_empty() {
        return out;
    }
    // The candidates: the extension as placed, then every other of the
    // same height, the type as written included when it has that height.
    let mut names: Vec<Option<&str>> = vec![current];
    for e in std::iter::once(None).chain(t.extensions.iter().map(|e| Some(e.name.as_str()))) {
        if e != current && same_height(t, current, e) {
            names.push(e);
        }
    }
    let mut tried: Vec<Candidate> = names
        .iter()
        .enumerate()
        .map(|(k, n)| match (k, &own) {
            // As placed: with its legs chosen.
            (0, Some(o)) => (Some(o), n, s.legs.clone()),
            _ => (cache.get(&(t.id.as_str(), *n)), n, LegChoice::new()),
        })
        .filter_map(|(l, n, legs)| match l {
            Some(Ok(l)) => Some(Candidate {
                extension: n.map(str::to_owned),
                legs,
                reveals: reveals_of(s, l, ground),
            }),
            _ => None,
        })
        .collect();
    // A set of leg extensions: every extension tried with each leg
    // chosen on its own (in place of the extension alone; the one as
    // placed stays first).
    if !t.leg_extensions.is_empty() {
        tried.truncate(1);
        for n in &names {
            let Some(Ok(base)) = cache.get(&(t.id.as_str(), *n)) else {
                continue;
            };
            if let Some(c) = per_leg(s, t, *n, base, ground, o)
                && !tried
                    .iter()
                    .any(|x| x.extension == c.extension && x.legs == c.legs)
            {
                tried.push(c);
            }
        }
    }
    out.choice = Some(choose(s, t, tried, o));
    out
}

/// Each foot's reveal with the feet `l` of structure `s` (joint, leg,
/// reveal; none: no ground).
fn reveals_of(s: &Structure, l: &Local, ground: Ground<'_>) -> Vec<(String, String, Option<f64>)> {
    l.feet
        .iter()
        .map(|f| {
            let p = place(s, f.at);
            (
                f.joint.clone(),
                f.leg.clone(),
                ground(p[0], p[1]).map(|g| p[2] - g),
            )
        })
        .collect()
}

/// Structure `s` of type `t` with extension `e` (its feet `base`, no leg
/// chosen) and each leg chosen on its own from the type's set of leg
/// extensions: per foot, of the leg as the extension makes it and each
/// length of the set (its point lowered by that along the leg's line
/// from where the extension's own leg extension leaves it, the ground
/// read there), the one within the reveals nearest their middle, else the
/// least deep one reaching the ground, else the least short one. The
/// candidate's reveals are those of one
/// [`StructureType::extended_legs`] call with the legs chosen (keyed by
/// leg letter, by joint where a letter does not name that foot); none
/// when the type refuses them.
fn per_leg(
    s: &Structure,
    t: &StructureType,
    e: Option<&str>,
    base: &Local,
    ground: Ground<'_>,
    o: &LegOptions,
) -> Option<Candidate> {
    let m = o.middle();
    let reveal = |p: [f64; 3]| {
        let g = place(s, p);
        ground(g[0], g[1]).map(|z| g[2] - z)
    };
    // Each foot: the length chosen (none: as the extension makes it) and
    // where it puts the foot.
    let mut picks: Vec<(&LocalFoot, Option<&str>, [f64; 3])> = Vec::new();
    for f in &base.feet {
        let down = f.down.unwrap_or([0.0, 0.0, -1.0]);
        // Lowered by `drop`, m, along the leg's line.
        let along = |drop: f64| {
            let k = drop / -down[2];
            [0, 1, 2].map(|i| f.at[i] + down[i] * k)
        };
        let mut options: Vec<(Option<&str>, [f64; 3], f64)> = Vec::new();
        if let Some(r) = reveal(f.at) {
            options.push((None, f.at, r));
        }
        for l in &t.leg_extensions {
            let p = along(l.dz.si() - f.own_drop);
            if let Some(r) = reveal(p) {
                options.push((Some(l.name.as_str()), p, r));
            }
        }
        let best = |pick: &dyn Fn(f64) -> bool, key: &dyn Fn(f64) -> f64| {
            options
                .iter()
                .filter(|x| pick(x.2))
                .min_by(|a, b| key(a.2).total_cmp(&key(b.2)))
        };
        let fits = |r: f64| Fit::of(Some(r), o) == Fit::Fits;
        let chosen = best(&fits, &|r| (r - m).abs())
            .or_else(|| best(&|r| r <= o.reveal_max + TOL, &|r| -r))
            .or_else(|| best(&|_| true, &|r| r));
        let (name, p) = chosen.map_or((None, f.at), |x| (x.0, x.1));
        picks.push((f, name, p));
    }
    let letters = |f: &LocalFoot| {
        !f.leg.is_empty() && base.feet.iter().filter(|g| g.leg == f.leg).count() == 1
    };
    let choice = |by_letter: bool| -> LegChoice {
        picks
            .iter()
            .filter_map(|(f, name, _)| {
                let key = if by_letter && letters(f) {
                    f.leg.clone()
                } else {
                    f.joint.clone()
                };
                Some((key, (*name)?.to_owned()))
            })
            .collect()
    };
    // The feet as the type makes them with the legs chosen: where the
    // estimate put them (within a millimetre), else keyed by joint.
    let same = |l: &Local| {
        picks.iter().all(|(f, _, p)| {
            l.feet
                .iter()
                .find(|g| g.joint == f.joint)
                .is_some_and(|g| norm(sub(g.at, *p)) <= 1e-3)
        })
    };
    let mut legs = choice(true);
    let mut made = local_legs(t, e, &legs);
    if !made.as_ref().is_ok_and(same) {
        let by_joint = choice(false);
        if by_joint != legs {
            legs = by_joint;
            made = local_legs(t, e, &legs);
        }
    }
    let made = made.ok()?;
    Some(Candidate {
        extension: e.map(str::to_owned),
        legs,
        reveals: reveals_of(s, &made, ground),
    })
}

/// One leg's row.
fn leg_row(s: &Structure, f: &LocalFoot, ground: Ground<'_>, o: &LegOptions) -> LegRow {
    let foot = place(s, f.at);
    let g = ground(foot[0], foot[1]);
    let reveal = g.map(|g| foot[2] - g);
    let down = f.down.map_or([0.0, 0.0, -1.0], |d| turn(s, d));
    let batter_deg = (-down[2]).clamp(-1.0, 1.0).acos().to_degrees();
    let mut note = String::new();
    let (meets, to_ground) = match reveal {
        None => {
            note = "no ground under the foot".into();
            (None, None)
        }
        Some(r) => {
            // Down the leg line when the foot is above the ground, up it
            // when it is in the ground.
            let dir = if r >= 0.0 { down } else { down.map(|v| -v) };
            match meet(ground, foot, dir, LEG_SEARCH) {
                Ok(Some(d)) => {
                    let along = if r >= 0.0 { d } else { -d };
                    (
                        Some([0, 1, 2].map(|k| foot[k] + along * down[k])),
                        Some(along),
                    )
                }
                Ok(None) => {
                    note = format!("the leg's line meets no ground within {LEG_SEARCH:.0} m");
                    (None, None)
                }
                Err(at) => {
                    note = format!("the leg's line leaves the surface {at:.1} m from the foot");
                    (None, None)
                }
            }
        }
    };
    LegRow {
        structure: s.id.clone(),
        joint: f.joint.clone(),
        leg: f.leg.clone(),
        foot,
        ground: g,
        reveal,
        fit: Fit::of(reveal, o),
        member: f.member.as_ref().map(|m| m.0.clone()),
        member_length: f.member.as_ref().map(|m| m.1),
        batter_deg,
        meets,
        to_ground,
        note,
    }
}

/// One guy's row.
fn guy_row(s: &Structure, g: &LocalGuy, centre: Point, ground: Ground<'_>) -> GuyRow {
    let attachment = place(s, g.top);
    let modelled_anchor = place(s, g.anchor);
    let d = sub(modelled_anchor, attachment);
    let modelled_length = norm(d);
    let u = d.map(|v| v / modelled_length.max(1e-9));
    let angle_deg = (-u[2]).clamp(-1.0, 1.0).asin().to_degrees();
    let mut note = String::new();
    let most = 3.0 * modelled_length + 50.0;
    let anchor = match meet(ground, attachment, u, most) {
        Ok(Some(t)) if t > 0.0 => Some([0, 1, 2].map(|k| attachment[k] + t * u[k])),
        Ok(Some(_)) => {
            note = "its attachment is at the ground".into();
            None
        }
        Ok(None) => {
            note = format!("its line meets no ground within {most:.0} m");
            None
        }
        Err(0.0) => {
            note = "no ground under its attachment".into();
            None
        }
        Err(at) => {
            note = format!("its line leaves the surface {at:.1} m from the attachment");
            None
        }
    };
    if anchor.is_none() && note.is_empty() {
        note = "not found".into();
    }
    let (lead, bearing_deg, slope_deg) = match anchor {
        Some(a) => {
            let (dx, dy) = (a[0] - centre[0], a[1] - centre[1]);
            let lead = dx.hypot(dy);
            let bearing = (dx.atan2(dy).to_degrees()).rem_euclid(360.0);
            // The ground's slope along the guy in plan, away from the
            // structure, over 1 m each way.
            let h = u[0].hypot(u[1]);
            let slope = (h > 1e-9)
                .then(|| {
                    let (ex, ey) = (u[0] / h, u[1] / h);
                    let far = ground(a[0] + ex, a[1] + ey)?;
                    let near = ground(a[0] - ex, a[1] - ey)?;
                    Some(((far - near) / 2.0).atan().to_degrees())
                })
                .flatten();
            (Some(lead), Some(bearing), slope)
        }
        None => (None, None, None),
    };
    GuyRow {
        structure: s.id.clone(),
        member: g.member.clone(),
        attachment_joint: g.top_joint.clone(),
        anchor_joint: g.anchor_joint.clone(),
        attachment,
        modelled_anchor,
        modelled_length,
        length: anchor.map(|a| norm(sub(a, attachment))),
        anchor,
        lead,
        bearing_deg,
        angle_deg,
        slope_deg,
        note,
    }
}

/// The extension to choose of `tried` (the one as placed first).
fn choose(s: &Structure, t: &StructureType, tried: Vec<Candidate>, o: &LegOptions) -> Choice {
    let current = s.extension.clone();
    let range = format!("{:.2} to {:.2} m", o.reveal_min, o.reveal_max);
    let mut c = Choice {
        structure: s.id.clone(),
        structure_type: t.id.clone(),
        current: current.clone(),
        current_legs: s.legs.clone(),
        verdict: Verdict::NoGround,
        chosen: None,
        tried,
        words: String::new(),
    };
    let unknown: Vec<String> = c
        .tried
        .first()
        .map(|x| {
            x.reveals
                .iter()
                .filter(|r| r.2.is_none())
                .map(|r| foot_name(&r.0, &r.1))
                .collect()
        })
        .unwrap_or_default();
    if !unknown.is_empty() {
        c.words = format!(
            "no ground under {}: no extension chosen (the ground there is not guessed)",
            unknown.join(", ")
        );
        return c;
    }
    let others = c.tried.iter().filter(|x| x.extension != current).count();
    let of_height = if others == 0 {
        "the type has no other extension of this height".to_owned()
    } else {
        format!("{others} other extension(s) of this height tried")
    };
    if c.tried[0].fits(o) {
        c.verdict = Verdict::Keep;
        c.chosen = Some(c.tried[0].clone());
        c.words = format!(
            "{} as placed: every foot within the reveals ({range})",
            c.tried[0].name()
        );
        return c;
    }
    // The fitting one nearest the middle of the range; ties: the first.
    let best = |pick: &dyn Fn(&Candidate) -> bool, key: &dyn Fn(&Candidate) -> f64| {
        c.tried
            .iter()
            .filter(|x| pick(x))
            .min_by(|a, b| key(a).total_cmp(&key(b)))
            .cloned()
    };
    if let Some(x) = best(&|x| x.fits(o), &|x| x.spread(o)) {
        c.verdict = Verdict::Change;
        c.words = format!(
            "{} instead of {}: every foot within the reveals ({range}); {of_height}",
            x.name(),
            c.tried[0].name()
        );
        c.chosen = Some(x);
        return c;
    }
    // None fits: the one reaching the ground with every leg, least deep.
    if let Some(x) = best(&|x| x.reaches(o), &|x| -x.lowest()) {
        let deep: Vec<String> = x
            .reveals
            .iter()
            .filter_map(|(j, l, r)| {
                let r = (*r)?;
                (r < o.reveal_min - TOL)
                    .then(|| format!("{} {:.2} m", foot_name(j, l), o.reveal_min - r))
            })
            .collect();
        c.verdict = Verdict::Deeper;
        c.words = format!(
            "{}: every leg reaches the ground, deeper than the least reveal ({:.2} m) by {} — \
             a deeper foundation or another leg extension; none fits ({of_height})",
            x.name(),
            o.reveal_min,
            deep.join(", ")
        );
        c.chosen = Some(x);
        return c;
    }
    // None reaches: said, with the least short one.
    let least = c
        .tried
        .iter()
        .min_by(|a, b| a.highest().total_cmp(&b.highest()))
        .cloned();
    c.verdict = Verdict::NoneReaches;
    if let Some(x) = least {
        let short: Vec<String> = x
            .reveals
            .iter()
            .filter_map(|(j, l, r)| {
                let r = (*r)?;
                (r > o.reveal_max + TOL)
                    .then(|| format!("{} {:.2} m", foot_name(j, l), r - o.reveal_max))
            })
            .collect();
        c.words = format!(
            "no extension of this height reaches the ground with every leg ({of_height}); \
             the least short, {}, leaves {} short — a longer leg extension, a higher \
             foundation or another structure height",
            x.name(),
            short.join(", ")
        );
    }
    c
}

/// A foot in words: "leg A (L0A)", or the joint alone on an axis.
pub fn foot_name(joint: &str, leg: &str) -> String {
    if leg.is_empty() {
        joint.to_owned()
    } else {
        format!("leg {leg} ({joint})")
    }
}

/// One foot of a placed structure whose type has a set of leg extensions,
/// with what each length of the set would make of it
/// ([`foot_choices`]).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FootChoice {
    /// The foot as placed (with the structure's legs).
    pub row: LegRow,
    /// The key its choice is written under in the line (`legs`): the
    /// leg's letter, or its joint where no letter names it.
    pub key: String,
    /// Its leg extension as placed (none: as the extension makes it).
    pub chosen: Option<String>,
    /// As the extension makes it (none), then each length of the set:
    /// the reveal it gives (none: no ground) and how it fits.
    pub options: Vec<(Option<String>, Option<f64>, Fit)>,
}

/// Each foot of structure `s` of type `t` as placed, and per foot each
/// length of the type's set of leg extensions with the reveal it gives
/// that foot (the other legs as placed), against the reveals `o`. Exact:
/// one [`StructureType::extended_legs`] call per foot and length (the few
/// of one structure, e.g. for its Properties). Empty when the type has no
/// set; refused as the type refuses the structure's legs.
pub fn foot_choices(
    s: &Structure,
    t: &StructureType,
    ground: Ground<'_>,
    o: &LegOptions,
) -> Result<Vec<FootChoice>, String> {
    if t.leg_extensions.is_empty() {
        return Ok(Vec::new());
    }
    let ext = s.extension.as_deref();
    let lift = t.lift(ext)?;
    let placed = local_legs(t, ext, &s.legs)?;
    let body = t.extended_legs(ext, &s.legs)?;
    // The reveal of `joint` with legs `legs`, and whether `key` names it
    // there (none: the type refuses them).
    let reveal_with = |legs: &LegChoice, joint: &str, key: &str| {
        let b = t.extended_legs(ext, legs).ok()?;
        let named = b.chosen.iter().any(|c| c.0 == joint && c.1 == key);
        let p = b
            .nodes
            .iter()
            .find(|n| n.id == joint)?
            .point
            .map(|v| v.si());
        let g = place(s, [p[0], p[1], p[2] + lift]);
        Some((ground(g[0], g[1]).map(|z| g[2] - z), named))
    };
    let mut out = Vec::new();
    for f in &placed.feet {
        let row = leg_row(s, f, ground, o);
        let mine = body.chosen.iter().find(|c| c.0 == f.joint);
        let unique =
            !f.leg.is_empty() && placed.feet.iter().filter(|g| g.leg == f.leg).count() == 1;
        let mut key = match mine {
            Some(c) => c.1.clone(),
            None if unique => f.leg.clone(),
            None => f.joint.clone(),
        };
        let mut others = s.legs.clone();
        if let Some(c) = mine {
            others.remove(&c.1);
        }
        let mut options = Vec::new();
        let none = reveal_with(&others, &f.joint, "").and_then(|x| x.0);
        options.push((None, none, Fit::of(none, o)));
        for l in &t.leg_extensions {
            let mut legs = others.clone();
            legs.insert(key.clone(), l.name.clone());
            let mut got = reveal_with(&legs, &f.joint, &key);
            if got.is_some_and(|x| !x.1) && key != f.joint {
                // The letter names another joint: by the foot's joint.
                legs.remove(&key);
                key = f.joint.clone();
                legs.insert(key.clone(), l.name.clone());
                got = reveal_with(&legs, &f.joint, &key);
            }
            let r = got.filter(|x| x.1).and_then(|x| x.0);
            options.push((Some(l.name.clone()), r, Fit::of(r, o)));
        }
        out.push(FootChoice {
            row,
            key,
            chosen: mine.map(|c| c.2.clone()),
            options,
        });
    }
    Ok(out)
}

/// The legs, guys and extension choices of the typed structures of
/// `line` (as placed), their types from `types`, the ground from
/// `ground`, on `threads` threads; `done` is called with the structures
/// finished.
///
/// Expected cost: a few hundred ground heights per structure (each leg's
/// and guy's line searched in quarter-metre steps), the types' feet made
/// once per type and extension.
pub fn legs(
    line: &Line,
    types: &StructureLibrary,
    ground: Ground<'_>,
    options: LegOptions,
    threads: usize,
    done: &(dyn Fn(usize) + Sync),
) -> Legs {
    let mut out = Legs {
        options,
        ..Legs::default()
    };
    let typed: Vec<&Structure> = line
        .structures
        .iter()
        .filter(|s| s.structure_type.is_some())
        .collect();
    // Each type's feet with each extension a structure takes or could.
    let mut cache: Cache<'_> = HashMap::new();
    let mut unknown: Vec<String> = Vec::new();
    for s in &typed {
        let id = s.structure_type.as_deref().unwrap_or_default();
        let Some(t) = types.get(id) else {
            if !unknown.iter().any(|u| u == id) {
                unknown.push(id.to_owned());
            }
            continue;
        };
        for e in std::iter::once(None).chain(t.extensions.iter().map(|e| Some(e.name.as_str()))) {
            cache
                .entry((t.id.as_str(), e))
                .or_insert_with(|| local(t, e));
        }
        if let Some(e) = s.extension.as_deref()
            && t.extension(e).is_none()
        {
            cache
                .entry((t.id.as_str(), Some(e)))
                .or_insert_with(|| Err(format!("structure type {}: no extension \"{e}\"", t.id)));
        }
    }
    let work = |s: &&Structure| -> One {
        let id = s.structure_type.as_deref().unwrap_or_default();
        match types.get(id) {
            Some(t) => one(s, t, &cache, ground, &options),
            None => One::default(),
        }
    };
    let results = crate::parallel(&typed, threads, &|f| f(), &work, done);
    let mut without = 0;
    for (s, r) in typed.iter().zip(results) {
        if let Some(n) = r.note {
            out.notes.push(n);
        } else if r.legs.is_empty()
            && r.guys.is_empty()
            && s.structure_type
                .as_deref()
                .and_then(|id| types.get(id))
                .is_some()
        {
            without += 1;
        }
        out.legs.extend(r.legs);
        out.guys.extend(r.guys);
        out.choices.extend(r.choice);
    }
    for id in unknown {
        out.notes.push(format!(
            "structure type \"{id}\" is not in the library: its structures left out"
        ));
    }
    if without > 0 {
        out.notes.push(format!(
            "{without} typed structure(s) whose type has no supported joints (a type below \
             level 3, or without supports): no legs"
        ));
    }
    let short = out.legs.iter().filter(|l| l.fit == Fit::Short).count();
    if short > 0 {
        out.notes.push(format!(
            "{short} foot/feet short of the ground with the extension as placed (higher than \
             {:.2} m above it)",
            options.reveal_max
        ));
    }
    let no_ground = out.legs.iter().filter(|l| l.fit == Fit::NoGround).count();
    if no_ground > 0 {
        out.notes.push(format!(
            "{no_ground} foot/feet without ground under them: outside the terrain surface"
        ));
    }
    out.notes.push(
        "Only extensions of the structure's own height are chosen from: a change of height \
         moves the attachments, the sags and the clearances — chosen in the line, then this \
         table again."
            .into(),
    );
    out
}

#[cfg(test)]
pub(crate) mod tests;
