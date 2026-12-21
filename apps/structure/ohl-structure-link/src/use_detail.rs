// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Use this detail at other joints** (2026-12-21): one joint's detail —
//! every member end's connection there, the joint's plates, the bolts where
//! two members cross — copied onto the joints of its kind: those that are
//! the joint moved, mirrored or turned ([`crate::joint_kinds`]), and those
//! of the same kind at another width of the body
//! ([`crate::joint_kinds_near`]). It took the place of *Apply this joint's
//! detail to similar joints* (2026-11-19), which knew the first only.
//!
//! **What a copy keeps**: how each end is held, the leg bolted, its face,
//! the number, size and grade of its bolts, its gauge lines, gauges, pitch
//! and distances; a plate's thickness, steel and welds; what bolts onto
//! what, said with the members and plates there
//! ([`ohl_structure_edit::refs`]).
//!
//! **What is worked out again** where the angles differ (each said,
//! [`Use::changes`]):
//!
//! - the bolts lie along each member's own line, so they turn with it; the
//!   bolts of an end lapped on a member are moved along it so that they
//!   stay at the same place across that member's leg (on its gauge line);
//! - a plate's outline is carried there and laid in the plane its members'
//!   legs give there; where a bolt then lies too near its edge it is drawn
//!   again round its bolts;
//! - the angle of a bent plate;
//! - where the copy would run into something there, where the steel stops
//!   (`cut`) — else kept;
//! - a brace that is turned another way about its own axis there
//!   ([`Near::turned`]) is turned as at the joint copied from, said with the
//!   angle. That changes its other end too: where that joint keeps a detail
//!   it is looked at again, and the copy does not fit where that one no
//!   longer does; a turn given by hand, or a joint detailed by hand at the
//!   other end, is never touched without the person's own tick;
//! - on another size of section a gauge that leaves a bolt too near the edge
//!   is taken in proportion to that leg.
//!
//! The number and size of the bolts are **never** changed.
//!
//! **Whether it fits** ([`Use::why_not`]) is looked at on a copy, in each
//! joint's own place, against what the joint copied from shows itself: no
//! more parts running into each other, no bolt nearer an edge than the
//! design code's distances (the structure's default minimums where no code
//! gives any), each leg flat on what it bolts onto, every bolt inside its
//! plate. A joint where it does not fit is never taken by itself; taken by
//! hand, it is written and marked as needing a hand detail, with why.
//! **None of this says that a joint holds**: no force is looked at here;
//! that is known after a run only.
//!
//! A joint with a splice (the source or the other) is left, said: its
//! covers are not copied.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_edit::connection_edits::mm;
use ohl_structure_edit::refs::{Names, rename};
use ohl_structures::bolts::BoltLibrary;
use ohl_structures::connections::TypePlate;
use ohl_structures::{LibraryItem, StructureType};
use ohl_structures_fe::Model;
use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};

use crate::joint_kinds_near::{Near, near_of};
use crate::joints::{Arrival, JointDetail, JointDetails, Problem};
use crate::layout_run::{LayoutRecord, drawn_only};
use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};

/// How much worse than at the joint copied from a distance may be before it
/// counts, m (the files write tenths of a millimetre).
const SLACK: f64 = 5e-4;

/// A bolt moved along its member by less than this is left where it is, m.
const MOVED: f64 = 5e-4;

/// What to look for.
#[derive(Clone, Copy)]
pub struct UseAsk<'a> {
    /// The cross-sections.
    pub sections: &'a SectionLibrary,
    /// The bolts.
    pub bolts: &'a BoltLibrary,
    /// The structure's folder (its design code's values; none: not saved).
    pub dir: Option<&'a Path>,
    /// How far directions may differ within one kind, degrees.
    pub limit_deg: f64,
    /// Members of another size of section too.
    pub sizes: bool,
    /// Only these joints are looked at (none: all).
    pub only: Option<&'a BTreeSet<String>>,
}

/// One joint the detail can be used at.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    /// The joint.
    pub joint: String,
    /// The match.
    pub near: Near,
    /// It has a detail already that somebody gave by hand.
    pub by_hand: bool,
    /// It has a detail already that the automatic layout made (and none
    /// given by hand): replaced too if it is ticked, so not ticked by itself.
    pub laid_out: bool,
    /// It turns a member somebody has to agree to turn, and why: its turn
    /// was given by hand, or the joint at its other end is detailed by hand.
    pub turn_asks: Option<String>,
    /// Its member ends given the source's connections.
    pub ends: usize,
    /// Its plates replaced (before) and made (after).
    pub plates: (usize, usize),
    /// What is worked out again there, each in words (none: the detail as
    /// it is).
    pub changes: Vec<String>,
    /// Why it does not fit there (none: it fits).
    pub why_not: Option<String>,
    /// How it is written there.
    adapt: Adapt,
}

impl Use {
    /// Taken unless the person says otherwise: it fits, one way, it has no
    /// detail of its own yet (laid out or by hand), and nothing given by
    /// hand is turned.
    pub fn taken(&self) -> bool {
        self.why_not.is_none()
            && !self.replaces()
            && self.turn_asks.is_none()
            && !self.near.two_ways
    }

    /// It has a detail of its own, the layout's or a person's, which the
    /// copy replaces if it is ticked.
    pub fn replaces(&self) -> bool {
        self.by_hand || self.laid_out
    }

    /// It is ticked only by a tick of its own, never with others (All, a
    /// drag): what it replaces or turns was given by hand.
    pub fn own_tick(&self) -> bool {
        self.by_hand || self.turn_asks.is_some()
    }

    /// Why it is not taken by itself though it fits, in words (none: it is,
    /// or it does not fit).
    pub fn asks(&self) -> Option<&str> {
        if self.why_not.is_some() {
            None
        } else if self.by_hand {
            Some("has its own detail (by hand): replaced if ticked")
        } else if self.laid_out {
            Some("has its own detail (laid out): replaced if ticked")
        } else if let Some(why) = &self.turn_asks {
            Some(why)
        } else if self.near.two_ways {
            Some("two ways to match its members: look at it")
        } else {
            None
        }
    }

    /// What it has in common with the joints beside which it can be shown
    /// in one line: how it differs, what changes, why it does not fit, its
    /// own names left out.
    pub fn group(&self) -> String {
        let how = if self.near.exact {
            "the same, mirrored or turned"
        } else {
            self.near.words.as_str()
        };
        let own: BTreeSet<&str> = self
            .near
            .like
            .pairs
            .iter()
            .map(|(_, b)| b.as_str())
            .chain([self.joint.as_str()])
            .collect();
        let bare = |s: &str| -> String {
            s.split(' ')
                .map(|w| {
                    let id = w.trim_matches(|c: char| ",;:()".contains(c));
                    let id = id.strip_suffix("'s").unwrap_or(id);
                    let plate = id
                        .strip_prefix('G')
                        .is_some_and(|n| n.parse::<u32>().is_ok());
                    if own.contains(id) || plate { "_" } else { w }
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "{how}|{}|{:?}",
            bare(&self.fit_words()),
            (
                self.by_hand,
                self.laid_out,
                self.turn_asks.as_deref().map(bare),
                self.near.two_ways
            )
        )
    }

    /// Whether and how it fits, in words.
    pub fn fit_words(&self) -> String {
        match &self.why_not {
            Some(why) => format!("does not fit: {why}"),
            None if self.changes.is_empty() => "fits".to_owned(),
            None => format!("fits: {}", self.changes.join(", ")),
        }
    }
}

/// Where joint `joint`'s detail can be used.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UsePlan {
    /// The joint copied from.
    pub joint: String,
    /// The joints of its kind, in the file's order.
    pub uses: Vec<Use>,
    /// Those of its kind it cannot be copied to at all, with why.
    pub left: Vec<(String, String)>,
    /// How long it took, s.
    pub seconds: f64,
}

/// How a detail is written at one joint where it is not carried there as it
/// is (the source's members and plates).
#[derive(Debug, Clone, PartialEq, Default)]
struct Adapt {
    /// Each plate's outline (none here: carried as it is).
    outlines: BTreeMap<String, Outline>,
    /// Each bent plate's angle, radians.
    bends: BTreeMap<String, f64>,
    /// The bolts of each member end moved along it, m.
    along: BTreeMap<String, f64>,
    /// The gauges of each member end, times this.
    gauges: BTreeMap<String, f64>,
    /// Where the steel stops worked out again.
    cuts: bool,
    /// The members here turned: the roll each takes, radians (from its axes
    /// without any reference or orientation), and by how much that turns
    /// it, degrees.
    turns: BTreeMap<String, (f64, f64)>,
    /// The members here that lie another way than the source's and keep
    /// lying so: their bolts at the same distances from their own heel and
    /// end, through the leg that lies as the source's does.
    lies: BTreeSet<String>,
    /// The detailed joints at the other end of a member turned: they keep
    /// their detail, which lies on or beside that member.
    seen_at: BTreeMap<String, Seen>,
}

/// A detailed joint a member turned for a copy elsewhere runs to.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    /// The member turned.
    member: String,
    /// What no longer fits there with it turned (none: as before).
    short: Option<String>,
}

/// A plate's outline where it is copied to.
#[derive(Debug, Clone, PartialEq)]
enum Outline {
    /// These corners.
    At(Vec<[f64; 3]>),
    /// None given: drawn round its bolts.
    Round,
}

/// The joint copied from, read.
struct Source<'a> {
    doc: DocumentMut,
    t: StructureType,
    rec: LayoutRecord,
    detail: &'a JointDetail,
}

impl Source<'_> {
    fn plates(&self) -> Vec<&TypePlate> {
        let j = &self.detail.id;
        self.t.plates.iter().filter(|p| p.joint == *j).collect()
    }
}

fn parse(text: &str) -> Result<StructureType, String> {
    StructureType::parse(Path::new("structure.ohls"), text).map_err(|e| e.message)
}

/// Where in `text` joint `from.1`'s detail can be used, `from.0` the
/// structure it is in (`text` itself, or another one's).
pub fn use_detail_plan(
    text: &str,
    from: (&str, &str),
    ask: &UseAsk<'_>,
) -> Result<UsePlan, String> {
    let start = std::time::Instant::now();
    let same = from.0 == text;
    let t = parse(text)?;
    let d = match ask.only {
        None => crate::joints::joint_details(text, ask.sections, ask.bolts)?,
        Some(only) => {
            let mut at = only.clone();
            at.insert(from.1.to_owned());
            crate::joints::joint_details_at(text, ask.sections, ask.bolts, Some(&at))?
        }
    };
    let other = if same {
        None
    } else {
        Some(crate::joints::joint_details_at(
            from.0,
            ask.sections,
            ask.bolts,
            Some(&[from.1.to_owned()].into()),
        )?)
    };
    let detail = other
        .as_ref()
        .unwrap_or(&d)
        .joint(from.1)
        .ok_or_else(|| format!("no joint {} in detail", from.1))?;
    for x in [Some(&d), other.as_ref()].into_iter().flatten() {
        // (Without its steel nothing could be looked at.)
        if !x.level3 {
            return Err(match x.notes.first() {
                Some(n) => format!("the joints cannot be looked at: {n}"),
                None => "the joints cannot be looked at: the members have no sections".to_owned(),
            });
        }
    }
    let source = read_source(from.0, detail)?;
    let mut plan = UsePlan {
        joint: from.1.to_owned(),
        ..Default::default()
    };
    let given = by_hand(&t);
    let laid = LayoutRecord::of(&t);
    for n in near_of(&d, detail, ask.limit_deg, ask.sizes) {
        let joint = n.like.joint.clone();
        if ask.only.is_some_and(|o| !o.contains(&joint)) {
            continue;
        }
        if !detail.splices.is_empty() {
            plan.left.push((
                joint,
                format!(
                    "{} has a splice: its covers are not copied (by hand)",
                    from.1
                ),
            ));
            continue;
        }
        if d.joint(&joint).is_some_and(|j| !j.splices.is_empty()) {
            plan.left
                .push((joint, "a splice there: not replaced (by hand)".to_owned()));
            continue;
        }
        let ends = n
            .like
            .pairs
            .iter()
            .filter(|(a, _)| source.t.connection(a, &detail.id).is_some())
            .count();
        let (turns, lies) = turns_of(&n, detail, &d);
        let adapt = Adapt {
            turns,
            lies,
            // (Its plane there is not known yet.)
            outlines: if n.exact {
                BTreeMap::new()
            } else {
                source
                    .plates()
                    .iter()
                    .filter(|p| !p.outline.is_empty())
                    .map(|p| (p.id.clone(), Outline::Round))
                    .collect()
            },
            ..Default::default()
        };
        plan.uses.push(Use {
            by_hand: given.contains(&joint),
            laid_out: !given.contains(&joint) && detailed(&t, &joint),
            turn_asks: None,
            ends,
            plates: (
                t.plates.iter().filter(|p| p.joint == joint).count(),
                source.plates().len(),
            ),
            changes: Vec::new(),
            why_not: None,
            near: n,
            joint,
            adapt,
        });
    }
    // A member that lies another way there is left as it lies where the
    // detail fits it so: no steel of the structure is changed.
    let (mut lying, mut rest): (Vec<Use>, Vec<Use>) = plan
        .uses
        .iter()
        .cloned()
        .partition(|u| !u.near.turned.is_empty());
    let (mut turning, mut as_they_lie) = (Vec::new(), Vec::new());
    if !lying.is_empty() {
        for u in &mut lying {
            u.adapt
                .lies
                .extend(std::mem::take(&mut u.adapt.turns).into_keys());
        }
        fit(text, &t, &d, &source, from.0, ask, &mut lying)?;
        for u in lying {
            match plan.uses.iter().find(|x| x.joint == u.joint) {
                Some(x) if u.why_not.is_some() && !x.adapt.turns.is_empty() => {
                    turning.push(x.clone());
                    as_they_lie.push(u);
                }
                _ => rest.push(u),
            }
        }
    }
    let place = |uses: &mut Vec<Use>, was: &[Use]| {
        uses.sort_by_key(|u| was.iter().position(|x| x.joint == u.joint));
    };
    if turning.is_empty() {
        let bare = rest.iter().any(|u| u.near.turned.is_empty());
        if bare {
            fit(text, &t, &d, &source, from.0, ask, &mut rest)?;
        }
        place(&mut rest, &plan.uses);
        plan.uses = rest;
    } else {
        let was = std::mem::take(&mut plan.uses);
        let names: BTreeSet<String> = turning.iter().map(|u| u.joint.clone()).collect();
        plan.uses = rest;
        plan.uses.append(&mut turning);
        place(&mut plan.uses, &was);
        one_turn_each(
            &t,
            &d,
            if same { Some(from.1) } else { None },
            &given,
            &laid,
            &mut plan,
            &names,
        );
        fit(text, &t, &d, &source, from.0, ask, &mut plan.uses)?;
        // Turned it does not fit either: as it lies, nothing else changed.
        for k in 0..plan.uses.len() {
            let u = &plan.uses[k];
            let shared = |m: &String| {
                plan.uses
                    .iter()
                    .any(|v| v.joint != u.joint && v.adapt.turns.contains_key(m))
            };
            if u.why_not.is_some()
                && !u.adapt.turns.keys().any(shared)
                && let Some(x) = as_they_lie.iter().find(|x| x.joint == u.joint)
            {
                plan.uses[k] = x.clone();
            }
        }
    }
    plan.seconds = start.elapsed().as_secs_f64();
    Ok(plan)
}

/// `text` with the detail of `plan` (worked out for the same `text` and
/// `from`) written at the joints `at` of it, those where it does not fit
/// marked as needing a hand detail.
pub fn use_detail(
    text: &str,
    from: (&str, &str),
    ask: &UseAsk<'_>,
    plan: &UsePlan,
    at: &BTreeSet<String>,
) -> Result<String, String> {
    let uses: Vec<&Use> = plan.uses.iter().filter(|u| at.contains(&u.joint)).collect();
    if uses.is_empty() {
        return Ok(text.to_owned());
    }
    let t = parse(text)?;
    let mut only: BTreeSet<String> = at.clone();
    only.insert(from.1.to_owned());
    let d = crate::joints::joint_details_at(text, ask.sections, ask.bolts, Some(&only))?;
    let other = if from.0 == text {
        None
    } else {
        Some(crate::joints::joint_details_at(
            from.0,
            ask.sections,
            ask.bolts,
            Some(&[from.1.to_owned()].into()),
        )?)
    };
    let detail = other
        .as_ref()
        .unwrap_or(&d)
        .joint(from.1)
        .ok_or_else(|| format!("no joint {} in detail", from.1))?;
    let source = read_source(from.0, detail)?;
    Ok(write(text, &t, &d, &source, &uses, true)?.to_string())
}

fn read_source<'a>(text: &str, detail: &'a JointDetail) -> Result<Source<'a>, String> {
    let t = parse(text)?;
    Ok(Source {
        doc: text.parse().map_err(|e| format!("not TOML: {e}"))?,
        rec: LayoutRecord::of(&t),
        t,
        detail,
    })
}

/// The turns of the members of the joint matched by `n` that lie another
/// way there: each member's roll; and those no turn of which lies as the
/// source's does (an angle with unequal legs is not its own mirror image).
fn turns_of(
    n: &Near,
    detail: &JointDetail,
    d: &JointDetails,
) -> (BTreeMap<String, (f64, f64)>, BTreeSet<String>) {
    let (mut out, mut lies) = (BTreeMap::new(), BTreeSet::new());
    for (m, there) in &n.turned {
        let found = arrival(detail, m)
            .and_then(|x| Some((x, x.profile.as_ref()?)))
            .zip(
                d.joint(&n.like.joint)
                    .and_then(|j| Some((j, arrival(j, there)?)))
                    .and_then(|(j, y)| Some((j, y, y.profile.as_ref()?))),
            );
        let Some(((x, p), (j, y, q))) = found else {
            continue;
        };
        let onto = |v: [f64; 3]| between(n.like.map.apply(x.direction), y.direction, v);
        let want = [
            onto(n.like.map.apply(p.axes[1])),
            onto(n.like.map.apply(p.axes[2])),
        ];
        let far = add(j.position, scale(y.direction, y.length));
        let ends = if y.end == 0 {
            [j.position, far]
        } else {
            [far, j.position]
        };
        // (Its own outline where the source's lies: the same, or another
        // size of it.)
        match crate::mirror_roll::turn_onto(&q.outline, want, ends, 0.0, crate::mirror_roll::LANDS)
        {
            Some(x) if !x.reversed => {
                let new = crate::export::member_axes(ends[0], ends[1], None, x.roll)[1];
                let old = q.axes[1];
                let by = (dot(new, old) / (norm(new) * norm(old))).clamp(-1.0, 1.0);
                out.insert(there.clone(), (x.roll, by.acos().to_degrees()));
            }
            _ => {
                lies.insert(there.clone());
            }
        }
    }
    (out, lies)
}

/// `v` turned by the least turn that carries direction `from` onto `to`.
pub(crate) fn between(from: [f64; 3], to: [f64; 3], v: [f64; 3]) -> [f64; 3] {
    let axis = cross(from, to);
    let (s, c) = (norm(axis), dot(from, to));
    if s < 1e-12 {
        return v;
    }
    let k = scale(axis, 1.0 / s);
    add(
        add(scale(v, c), scale(cross(k, v), s)),
        scale(k, dot(k, v) * (1.0 - c)),
    )
}

/// Member `m`'s turn was given by hand (not *Orient angles*' nor the
/// layout's).
fn turned_by_hand(t: &StructureType, rec: &LayoutRecord, m: &str) -> bool {
    !rec.oriented.contains_key(m)
        && !rec.rolled.contains_key(m)
        && t.members
            .iter()
            .find(|x| x.id == m)
            .is_some_and(|x| x.roll.is_some() || x.reference.is_some() || x.orientation.is_some())
}

/// A member lies one way: where a joint of `plan` would turn one that has
/// to lie as it does, or another way, for the joint at its other end, it is
/// taken as that joint has it, and the detail given to it as it then lies
/// ([`Adapt::lies`]); and each detailed joint at the other end of a member
/// turned that keeps its detail is noted. `own`: the joint copied from, in
/// the same structure; `given`: the joints detailed by hand; `turning`: the
/// joints whose members may be turned.
fn one_turn_each(
    t: &StructureType,
    d: &JointDetails,
    own: Option<&str>,
    given: &BTreeSet<String>,
    laid: &LayoutRecord,
    plan: &mut UsePlan,
    turning: &BTreeSet<String>,
) {
    for k in 0..plan.uses.len() {
        let u = &plan.uses[k];
        if !turning.contains(&u.joint) {
            continue;
        }
        let mut as_there = Vec::new();
        for (m, (roll, _)) in &u.adapt.turns {
            let Some(a) = d.joint(&u.joint).and_then(|j| arrival(j, m)) else {
                continue;
            };
            let there = if own == Some(a.other.as_str()) {
                None
            } else {
                match plan.uses.iter().position(|v| v.joint == a.other) {
                    // (Its other end is on neither: it may turn.)
                    None => continue,
                    // The first of the two in the plan says how it lies.
                    Some(v) if v > k && turning.contains(&a.other) => continue,
                    Some(v) => plan.uses[v].adapt.turns.get(m).copied(),
                }
            };
            let same = there.is_some_and(|(r, _)| {
                let x = (r - roll).rem_euclid(std::f64::consts::TAU);
                x.min(std::f64::consts::TAU - x) < 0.5_f64.to_radians()
            });
            if !same {
                as_there.push((m.clone(), there));
            }
        }
        // (A later one that does not turn a member this one does.)
        let u = &mut plan.uses[k];
        for (m, there) in as_there {
            u.adapt.turns.remove(&m);
            if let Some(x) = there {
                u.adapt.turns.insert(m.clone(), x);
            }
            u.adapt.lies.insert(m);
        }
        let mine: Vec<(String, (f64, f64))> =
            u.adapt.turns.iter().map(|(m, x)| (m.clone(), *x)).collect();
        let here = u.joint.clone();
        for (m, x) in mine {
            // The one at its other end, further down, that leaves it as it
            // lies: it lies as this one turns it.
            let other = d
                .joint(&here)
                .and_then(|j| arrival(j, &m))
                .map(|a| a.other.clone());
            if let Some(v) = plan.uses[k + 1..]
                .iter_mut()
                .find(|v| Some(&v.joint) == other.as_ref())
                && !v.adapt.turns.contains_key(&m)
            {
                v.adapt.turns.insert(m.clone(), x);
                v.adapt.lies.insert(m);
            }
        }
    }
    for u in &mut plan.uses {
        u.turn_asks = u
            .adapt
            .turns
            .keys()
            .find(|m| turned_by_hand(t, laid, m))
            .map(|m| format!("turns {m}, whose turn was given by hand"));
    }
    let joints: BTreeSet<String> = plan.uses.iter().map(|u| u.joint.clone()).collect();
    for u in &mut plan.uses {
        for m in u.adapt.turns.keys() {
            let Some(a) = d.joint(&u.joint).and_then(|j| arrival(j, m)) else {
                continue;
            };
            // (One of the plan gets the copy too, unless it is detailed by
            // hand: that one is not replaced by itself.)
            let by_hand = given.contains(&a.other);
            if !detailed(t, &a.other) || (joints.contains(&a.other) && !by_hand) {
                continue;
            }
            if by_hand && u.turn_asks.is_none() {
                u.turn_asks = Some(format!(
                    "turns {m}, and {} at its other end is detailed by hand",
                    a.other
                ));
            }
            u.adapt.seen_at.insert(
                a.other.clone(),
                Seen {
                    member: m.clone(),
                    short: None,
                },
            );
        }
    }
}

/// Anything is given at joint `j`.
fn detailed(t: &StructureType, j: &str) -> bool {
    t.connections.iter().any(|c| c.joint == j)
        || t.plates.iter().any(|p| p.joint == j)
        || t.crossings.iter().any(|c| c.joint == j)
}

/// The joints with a detail somebody gave: a connection, a plate or a
/// crossing bolt there that is not the automatic layout's.
fn by_hand(t: &StructureType) -> BTreeSet<String> {
    let rec = LayoutRecord::of(t);
    let laid = |j: &str| rec.joints.contains(j) && !rec.hand.contains_key(j);
    let valued = |f: &BTreeSet<String>| f.iter().any(|x| !drawn_only(x));
    let mut out: BTreeSet<String> = t
        .connections
        .iter()
        .filter(|c| {
            !rec.ends
                .get(&(c.member.clone(), c.joint.clone()))
                .is_some_and(valued)
        })
        .map(|c| c.joint.clone())
        .collect();
    out.extend(
        t.plates
            .iter()
            .filter(|p| !rec.made.get(&p.id).is_some_and(|(_, f)| valued(f)))
            .map(|p| p.joint.clone()),
    );
    out.extend(
        t.crossings
            .iter()
            .filter(|c| !laid(&c.joint))
            .map(|c| c.joint.clone()),
    );
    out
}

/// Works out for each of `uses` what has to change there and whether it
/// fits: written on a copy, looked at, and written again with what helps.
fn fit(
    text: &str,
    t: &StructureType,
    d: &JointDetails,
    source: &Source<'_>,
    source_text: &str,
    ask: &UseAsk<'_>,
    uses: &mut [Use],
) -> Result<(), String> {
    let at: BTreeSet<String> = uses.iter().map(|u| u.joint.clone()).collect();
    let look = |uses: &[Use]| -> Result<(JointDetails, Option<Model>), String> {
        let refs: Vec<&Use> = uses.iter().collect();
        let after = write(text, t, d, source, &refs, false)?.to_string();
        let (x, mut m) =
            crate::joints::joint_details_and_model(&after, ask.sections, ask.bolts, Some(&at))?;
        with_values(&mut m, ask.dir);
        Ok((x, m))
    };
    let own = {
        let only = [source.detail.id.clone()].into();
        let (x, mut m) = crate::joints::joint_details_and_model(
            source_text,
            ask.sections,
            ask.bolts,
            Some(&only),
        )?;
        with_values(&mut m, ask.dir);
        x.joint(&source.detail.id)
            .map(|j| Faults::of(j, m.as_ref()))
            .unwrap_or_default()
    };
    let (mut now, mut model) = look(uses)?;
    if uses.iter().any(|u| !u.near.exact) {
        for u in uses.iter_mut().filter(|u| !u.near.exact) {
            if let Some(here) = now.joint(&u.joint) {
                settle(source, here, u);
            }
        }
        (now, model) = look(uses)?;
    }
    let faults = |now: &JointDetails, model: &Option<Model>, u: &Use| -> Faults {
        now.joint(&u.joint)
            .map(|j| {
                Faults::of(j, model.as_ref()).beyond(&own, |who| {
                    let of = |(a, b): &(String, String)| (b == who).then(|| a.clone());
                    u.near.like.pairs.iter().find_map(of)
                })
            })
            .unwrap_or_default()
    };
    let first: Vec<Faults> = uses.iter().map(|u| faults(&now, &model, u)).collect();
    // Written again with what may help where something is wrong.
    let mut tried = uses.to_vec();
    let mut again = false;
    for (u, f) in tried.iter_mut().zip(&first) {
        again |= helped(source, f, u);
    }
    let mut left = first;
    if again {
        let (now, model) = look(&tried)?;
        for ((u, x), f) in uses.iter_mut().zip(tried).zip(left.iter_mut()) {
            if x.adapt == u.adapt {
                continue;
            }
            let after = faults(&now, &model, &x);
            if after.count() < f.count() {
                *u = x;
                *f = after;
            }
        }
    }
    other_ends(text, t, d, source, ask, uses)?;
    for (u, f) in uses.iter_mut().zip(&left) {
        u.changes = said(source, u);
        let there = u.adapt.seen_at.iter().find_map(|(j, x)| {
            let why = x.short.as_ref()?;
            Some(format!(
                "with {} turned the detail at {j} no longer fits: {why}",
                x.member
            ))
        });
        // A member without a cross-section: nothing says whether it fits.
        let bare = u.near.like.pairs.iter().find(|(a, b)| {
            let no = |j: Option<&JointDetail>, m: &str| {
                j.and_then(|j| arrival(j, m))
                    .is_none_or(|x| x.profile.is_none())
            };
            source.t.connection(a, &source.detail.id).is_some()
                && (no(Some(source.detail), a) || no(d.joint(&u.joint), b))
        });
        let there =
            there.or(bare.map(|(_, b)| {
                format!("{b} has no cross-section that can be drawn: not looked at")
            }));
        u.why_not = match (there, f.words()) {
            (Some(a), Some(b)) => Some(format!("{a}; {b}")),
            (a, b) => a.or(b),
        };
    }
    Ok(())
}

/// Looks again at the detailed joints at the other end of the members that
/// `uses` turn: what is wrong there that was not before.
fn other_ends(
    text: &str,
    t: &StructureType,
    d: &JointDetails,
    source: &Source<'_>,
    ask: &UseAsk<'_>,
    uses: &mut [Use],
) -> Result<(), String> {
    let joints: BTreeSet<String> = uses
        .iter()
        .flat_map(|u| u.adapt.seen_at.keys().cloned())
        .collect();
    if joints.is_empty() {
        return Ok(());
    }
    // (Each keeps its own detail here: one that could get the copy too does
    // not.)
    let turning: Vec<&Use> = uses
        .iter()
        .filter(|u| !u.adapt.turns.is_empty() && !joints.contains(&u.joint))
        .collect();
    let after = write(text, t, d, source, &turning, false)?.to_string();
    let look = |text: &str| faults_at(text, &joints, ask.sections, ask.bolts, ask.dir);
    let (was, mut now) = (look(text)?, look(&after)?);
    let short: BTreeMap<String, Option<String>> = was
        .iter()
        .filter_map(|(j, own)| {
            let same = |who: &str| Some(who.to_owned());
            Some((j.clone(), now.remove(j)?.beyond(own, same).words()))
        })
        .collect();
    for u in uses.iter_mut() {
        let itself = joints.contains(&u.joint);
        for (j, x) in &mut u.adapt.seen_at {
            x.short = match short.get(j) {
                Some(w) if !itself => w.clone(),
                _ => Some("not looked at, both ends would be turned: look at it".to_owned()),
            };
        }
    }
    Ok(())
}

/// What is wrong at `joints` of `text`, each looked at in its place.
fn faults_at(
    text: &str,
    joints: &BTreeSet<String>,
    sections: &SectionLibrary,
    bolts: &BoltLibrary,
    dir: Option<&Path>,
) -> Result<BTreeMap<String, Faults>, String> {
    let (x, mut m) = crate::joints::joint_details_and_model(text, sections, bolts, Some(joints))?;
    with_values(&mut m, dir);
    Ok(joints
        .iter()
        .filter_map(|j| Some((j.clone(), Faults::of(x.joint(j)?, m.as_ref()))))
        .collect())
}

/// Those of `joints` with something wrong in `after` that was not so, or
/// less, in `before`, each with what: parts running into each other, a bolt
/// too near an end or an edge by the design code's distances, a leg that no
/// longer lies on what it bolts onto. Geometry only: not whether it holds.
pub fn no_longer_fit(
    before: &str,
    after: &str,
    joints: &BTreeSet<String>,
    sections: &SectionLibrary,
    bolts: &BoltLibrary,
    dir: Option<&Path>,
) -> Result<Vec<(String, String)>, String> {
    let was = faults_at(before, joints, sections, bolts, dir)?;
    let same = |who: &str| Some(who.to_owned());
    Ok(faults_at(after, joints, sections, bolts, dir)?
        .into_iter()
        .filter_map(|(j, f)| {
            let own = was.get(&j).cloned().unwrap_or_default();
            Some((j, f.beyond(&own, same).words()?))
        })
        .collect())
}

fn with_values(m: &mut Option<Model>, dir: Option<&Path>) {
    if let Some(m) = m {
        // (Values that do not read: said where the structure is checked;
        // here the method's own.)
        let _ = ohl_member_check::with_parameters(m, dir);
    }
}

/// What a joint at another width needs, from the detail as first written
/// there (`here`: its plates drawn round their bolts): each outline in the
/// plane of its plate there, each bend's angle, the bolts lapped on a
/// member moved to stay on its gauge line.
fn settle(source: &Source<'_>, here: &JointDetail, u: &mut Use) {
    let detail = source.detail;
    // (Written in the source's order.)
    let plates: Vec<_> = detail.plates.iter().zip(&here.plates).collect();
    for p in source.plates() {
        let Some((_, q)) = plates.iter().find(|(x, _)| x.id == p.id) else {
            continue;
        };
        if !p.outline.is_empty()
            && let (Some(n), Some(on)) = (q.through, q.outline.first())
        {
            let n = scale(n, 1.0 / norm(n));
            u.adapt.outlines.insert(
                p.id.clone(),
                Outline::At(
                    p.outline
                        .iter()
                        .map(|c| {
                            let c = u.near.like.point(c.map(|v| v.si()));
                            sub(c, scale(n, dot(n, sub(c, *on))))
                        })
                        .collect(),
                ),
            );
        }
        if let Some(b) = &p.bend {
            let turn = |x: &str, now: bool| {
                plates
                    .iter()
                    .find(|(s, _)| s.id == x)
                    .and_then(|(s, q)| if now { q.through } else { s.through })
            };
            if let (Some(a0), Some(b0), Some(a1), Some(b1)) = (
                turn(&p.id, false),
                turn(&b.to, false),
                turn(&p.id, true),
                turn(&b.to, true),
            ) {
                let between = |u: [f64; 3], v: [f64; 3]| {
                    (dot(u, v) / (norm(u) * norm(v))).clamp(-1.0, 1.0).acos()
                };
                let more = between(a1, b1) - between(a0, b0);
                // (Through one face or the other: the turn grows or
                // shrinks with the angle between the two.)
                let was = b.angle.si();
                let grows = (between(a0, b0) - was).abs()
                    <= (std::f64::consts::PI - between(a0, b0) - was).abs();
                let angle = was + if grows { more } else { -more };
                if (angle - was).abs() >= 0.05_f64.to_radians() {
                    u.adapt.bends.insert(p.id.clone(), angle);
                }
            }
        }
    }
    // A bolt given its place along the member: on another slope that place
    // lies elsewhere across the leg it is lapped on.
    for (m, there) in &u.near.like.pairs {
        let Some(c) = source.t.connection(m, &detail.id) else {
            continue;
        };
        if c.bolt_points.is_empty() {
            continue;
        }
        let end = |j: &JointDetail, id: &str| -> Option<(f64, f64)> {
            let a = j.arrivals.iter().find(|a| a.member == id)?;
            let f = Flange::under(a, j)?;
            let q = *a.bolt_points.first()?;
            Some((f.across(q), dot(a.direction, f.across)))
        };
        if let (Some((was, _)), Some((now, per))) = (end(detail, m), end(here, there))
            && per.abs() > 0.2
        {
            let by = (was - now) / per;
            if by.abs() >= MOVED {
                u.adapt.along.insert(m.clone(), (by * 1e4).round() / 1e4);
            }
        }
    }
}

/// What may help against `f` at `u`, added to how it is written there;
/// false: nothing to try.
fn helped(source: &Source<'_>, f: &Faults, u: &mut Use) -> bool {
    let mut any = false;
    for x in &f.list {
        match x.kind {
            Kind::Plate => {
                // (The plate's place among the joint's.)
                let Some(p) = source.plates().get(x.nth).map(|p| p.id.clone()) else {
                    continue;
                };
                if u.adapt
                    .outlines
                    .get(&p)
                    .is_some_and(|o| *o != Outline::Round)
                {
                    u.adapt.outlines.insert(p, Outline::Round);
                    any = true;
                }
            }
            Kind::Edge if !u.near.sizes.is_empty() => {
                let Some((m, there)) = u.near.like.pairs.iter().find(|p| p.1 == x.who) else {
                    continue;
                };
                if let Some(k) = x.leg.and_then(|w| {
                    let was = leg_width(source.detail, m)?;
                    Some(w / was)
                }) && k < 1.0 - 1e-6
                    && !there.is_empty()
                {
                    u.adapt.gauges.insert(m.clone(), k);
                    any = true;
                }
            }
            Kind::Clash if !u.near.exact && !u.adapt.cuts => {
                let given = source
                    .t
                    .connections
                    .iter()
                    .any(|c| c.joint == source.detail.id && c.cut.is_some());
                if given {
                    u.adapt.cuts = true;
                    any = true;
                }
            }
            _ => {}
        }
    }
    any
}

/// The width of the leg member `m` is bolted by at joint `j`, m.
fn leg_width(j: &JointDetail, m: &str) -> Option<f64> {
    let a = j.arrivals.iter().find(|a| a.member == m)?;
    let g = a.profile.as_ref()?.angle?;
    Some(if a.leg_y { g.b } else { g.h })
}

/// What is worked out again at `u`, in words.
fn said(source: &Source<'_>, u: &Use) -> Vec<String> {
    let mut out = Vec::new();
    let here = |m: &String| u.near.like.member(m).unwrap_or(m).to_owned();
    for (m, (_, by)) in &u.adapt.turns {
        out.push(format!("turns {m} by {by:.0}°"));
    }
    if !u.adapt.lies.is_empty() {
        out.push(format!(
            "{} left as {} here, the bolts through the leg that lies alike",
            u.adapt.lies.iter().cloned().collect::<Vec<_>>().join(", "),
            if u.adapt.lies.len() == 1 {
                "it lies"
            } else {
                "they lie"
            }
        ));
    }
    if u.adapt.cuts {
        out.push("where the steel stops worked out again".to_owned());
    }
    let most = u.adapt.along.values().fold(0.0_f64, |m, x| m.max(x.abs()));
    if most > 0.0 {
        out.push(format!(
            "bolts of {} moved along by up to {:.0} mm, to the same line of the leg",
            u.adapt
                .along
                .keys()
                .map(here)
                .collect::<Vec<_>>()
                .join(", "),
            (most * 1000.0).max(1.0)
        ));
    }
    for (m, k) in &u.adapt.gauges {
        let g = source
            .t
            .connection(m, &source.detail.id)
            .and_then(|c| {
                c.gauges
                    .first()
                    .copied()
                    .or(c.bolt_points.first().map(|p| p[1]))
            })
            .map(|g| g.si() * 1000.0);
        out.push(match g {
            Some(g) => format!("gauge of {} {g:.0} → {:.0} mm", here(m), g * k),
            None => format!("gauge of {} to its leg", here(m)),
        });
    }
    let round = u
        .adapt
        .outlines
        .values()
        .filter(|o| **o == Outline::Round)
        .count();
    match round {
        0 => {}
        1 => out.push("1 plate drawn again round its bolts".to_owned()),
        n => out.push(format!("{n} plates drawn again round their bolts")),
    }
    if let Some(a) = u.adapt.bends.values().next() {
        out.push(format!("bent to {:.1}°", a.to_degrees()));
    }
    out
}

/// The flange a member end is lapped on: a single angle's leg.
struct Flange {
    heel: [f64; 3],
    /// From the heel across the leg (unit).
    across: [f64; 3],
    width: f64,
    t: f64,
    root: f64,
    member: String,
}

impl Flange {
    /// The leg under the bolts of `a` at `j`, on the member it bolts onto.
    /// None: onto a plate or nothing, one part with it, in line with it,
    /// no single angle.
    fn under(a: &Arrival, j: &JointDetail) -> Option<Self> {
        let o = a.onto.value.as_ref()?;
        if a.continuous.is_some() || a.bolt_points.is_empty() {
            return None;
        }
        let l = j.arrivals.iter().find(|b| b.member == *o)?;
        if dot(a.direction, l.direction).abs() > 0.94 {
            return None;
        }
        let p = l.profile.as_ref()?;
        let g = p.angle?;
        let from_heel = |k: usize| if g.heel[k] <= 0.0 { 1.0 } else { -1.0 };
        let n = a.bolt_axis;
        let (k, width) = if dot(p.axes[2], n).abs() >= dot(p.axes[1], n).abs() {
            (0, g.b)
        } else {
            (1, g.h)
        };
        Some(Self {
            heel: add(
                add(j.position, l.offset),
                add(scale(p.axes[1], g.heel[0]), scale(p.axes[2], g.heel[1])),
            ),
            across: scale(p.axes[k + 1], from_heel(k)),
            width,
            t: g.t,
            root: g.r,
            member: l.member.clone(),
        })
    }

    /// How far across the leg from its heel `q` lies, m.
    fn across(&self, q: [f64; 3]) -> f64 {
        dot(sub(q, self.heel), self.across)
    }
}

/// What is wrong at a joint, as far as geometry tells.
#[derive(Debug, Clone, PartialEq, Default)]
struct Faults {
    list: Vec<Fault>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// Parts running into each other.
    Clash,
    /// A leg that does not lie on what it bolts onto, or nests badly.
    Seat,
    /// A bolt too near the end of its member.
    End,
    /// A bolt too near an edge or the root of its member's leg.
    Edge,
    /// A bolt too near an edge or the root of the leg it is lapped on.
    Host,
    /// A bolt outside its plate or too near its edge.
    Plate,
}

#[derive(Debug, Clone, PartialEq)]
struct Fault {
    kind: Kind,
    /// The member (a clash: empty; a plate: its id).
    who: String,
    /// Which bolt or plate.
    nth: usize,
    /// How much is missing, m (a clash: 1 each).
    by: f64,
    /// The width of its leg, m.
    leg: Option<f64>,
    words: String,
}

impl Faults {
    fn of(j: &JointDetail, model: Option<&Model>) -> Self {
        let mut list = Vec::new();
        let mut add = |kind, who: &str, nth, by: f64, leg, words: String| {
            if by > 0.0 {
                list.push(Fault {
                    kind,
                    who: who.to_owned(),
                    nth,
                    by,
                    leg,
                    words,
                });
            }
        };
        for (k, c) in j.clashes.iter().enumerate() {
            add(Kind::Clash, "", k, 1.0, None, c.words());
        }
        for a in &j.arrivals {
            for (p, words) in &a.problems {
                if !matches!(p, Problem::Clash { .. }) {
                    add(Kind::Seat, &a.member, 0, 1.0, None, words.clone());
                }
            }
            if a.continuous.is_some() || a.bolt_flat.is_empty() {
                continue;
            }
            let idx = model.and_then(|m| m.members.iter().position(|x| x.id == a.member));
            let rules = |part| {
                let (m, i) = (model?, idx?);
                crate::member_view::rules_in(m, i, a.end, None, part)
            };
            if let Some(r) = rules(None) {
                let cut = a.cut.value.unwrap_or(0.0);
                for (i, p) in a.bolt_flat.iter().enumerate() {
                    let e = p[0] - cut;
                    add(
                        Kind::End,
                        &a.member,
                        i,
                        r.end - e,
                        None,
                        format!(
                            "a bolt {:.0} mm from the end of {}, {:.0} mm needed",
                            e * 1000.0,
                            a.member,
                            r.end * 1000.0
                        ),
                    );
                    if let Some((w, _)) = r.leg {
                        add(
                            Kind::Edge,
                            &a.member,
                            i,
                            r.edge - (w - p[1]),
                            Some(w),
                            format!(
                                "a bolt {:.0} mm from the edge of {}'s leg, {:.0} mm needed",
                                (w - p[1]) * 1000.0,
                                a.member,
                                r.edge * 1000.0
                            ),
                        );
                        add(
                            Kind::Edge,
                            &a.member,
                            i,
                            r.least_gauge() - p[1],
                            Some(w),
                            format!("a bolt in the root of {}'s leg", a.member),
                        );
                    }
                }
            }
            if let Some(f) = Flange::under(a, j) {
                let least = rules(Some((f.t, None)));
                let half = a.bolts.value.as_ref().map_or(0.0, |b| b.diameter / 2.0);
                for (i, q) in a.bolt_points.iter().enumerate() {
                    let across = f.across(*q);
                    if let Some(r) = &least {
                        add(
                            Kind::Host,
                            &a.member,
                            i,
                            r.edge - (f.width - across),
                            None,
                            format!(
                                "the bolt of {} {:.0} mm from the edge of {}'s leg, {:.0} mm needed",
                                a.member,
                                (f.width - across) * 1000.0,
                                f.member,
                                r.edge * 1000.0
                            ),
                        );
                    }
                    add(
                        Kind::Host,
                        &a.member,
                        i,
                        f.t + f.root + half - across,
                        None,
                        format!("the bolt of {} in the root of {}'s leg", a.member, f.member),
                    );
                }
            }
        }
        for (k, p) in j.plates.iter().enumerate() {
            for n in &p.notes {
                add(Kind::Plate, &p.id, k, 1.0, None, n.clone());
            }
        }
        Self { list }
    }

    /// Those that joint `own` (the one copied from) does not show itself,
    /// or not as much; `of` says which member there a member here is.
    fn beyond(self, own: &Faults, of: impl Fn(&str) -> Option<String>) -> Self {
        let there = |who: &str| of(who).unwrap_or_else(|| who.to_owned());
        let count = |f: &Faults, kind| f.list.iter().filter(|x| x.kind == kind).count();
        let clashes = count(&self, Kind::Clash).saturating_sub(count(own, Kind::Clash));
        let mut seen = 0;
        Self {
            list: self
                .list
                .iter()
                .filter(|x| match x.kind {
                    // (Which of them is new is not known: as many as are
                    // new, the last ones.)
                    Kind::Clash => {
                        seen += 1;
                        seen > count(&self, Kind::Clash) - clashes
                    }
                    Kind::Plate => {
                        let n = |f: &Faults| {
                            f.list
                                .iter()
                                .filter(|y| y.kind == Kind::Plate && y.nth == x.nth)
                                .count()
                        };
                        n(&self) > n(own)
                    }
                    _ => {
                        let who = there(&x.who);
                        let was = own
                            .list
                            .iter()
                            .filter(|y| y.kind == x.kind && y.who == who && y.nth == x.nth)
                            .map(|y| y.by)
                            .fold(0.0, f64::max);
                        x.by > was + SLACK
                    }
                })
                .cloned()
                .collect(),
        }
    }

    fn count(&self) -> usize {
        self.list.len()
    }

    /// The first two in words, the rest counted; none: nothing wrong.
    fn words(&self) -> Option<String> {
        if self.list.is_empty() {
            return None;
        }
        let mut each: Vec<&str> = Vec::new();
        for x in &self.list {
            if !each.contains(&x.words.as_str()) {
                each.push(&x.words);
            }
        }
        let mut s = each.iter().take(2).copied().collect::<Vec<_>>().join("; ");
        if each.len() > 2 {
            s.push_str(&format!("; {} more", each.len() - 2));
        }
        Some(s)
    }
}

/// `text` with the source's detail written at each of `uses`; `mark`: those
/// where it does not fit marked as needing a hand detail.
fn write(
    text: &str,
    t: &StructureType,
    d: &JointDetails,
    source: &Source<'_>,
    uses: &[&Use],
    mark: bool,
) -> Result<DocumentMut, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let mut rec = LayoutRecord::of(t);
    let mut taken: BTreeSet<String> = t
        .plates
        .iter()
        .map(|p| p.id.clone())
        .chain(t.members.iter().map(|m| m.id.clone()))
        .chain(t.splices.iter().map(|s| s.id.clone()))
        .collect();
    // (A field of the source's file version may be newer than this file's.)
    if let Some(v) = source
        .t
        .version
        .filter(|v| t.version.is_none_or(|w| w < *v))
    {
        ohl_structure_edit::raise_version(&mut doc, i64::from(v));
    }
    let written: BTreeSet<&str> = uses.iter().map(|u| u.joint.as_str()).collect();
    for u in uses {
        for (m, (roll, _)) in &u.adapt.turns {
            turn(&mut doc, m, *roll);
            // (Given with the detail: no later run turns it back.)
            rec.rolled.remove(m);
            rec.oriented.remove(m);
            // Detailed at its other end, and not by this copy: looked at
            // there, unless it was seen to fit as before.
            let other = t
                .members
                .iter()
                .find(|x| x.id == *m)
                .and_then(|x| x.nodes.iter().find(|n| **n != u.joint));
            if mark
                && let Some(o) = other
                && !written.contains(o.as_str())
                && detailed(t, o)
                && u.adapt.seen_at.get(o).is_none_or(|x| x.short.is_some())
            {
                rec.hand.insert(
                    o.clone(),
                    format!(
                        "{m} was turned for the detail at {}: its end here to be looked at",
                        u.joint
                    ),
                );
            }
        }
    }
    for u in uses {
        write_one(&mut doc, &mut rec, &mut taken, t, d, source, u);
        if mark && let Some(why) = &u.why_not {
            rec.hand.insert(
                u.joint.clone(),
                format!("the detail of {} does not fit here: {why}", u.near.like.of),
            );
        }
    }
    if rec != LayoutRecord::of(t) {
        rec.write(&mut doc);
    }
    Ok(doc)
}

/// Member `m`'s turn given as a roll alone.
fn turn(doc: &mut DocumentMut, m: &str, roll: f64) {
    if let Some(a) = doc.get_mut("member").and_then(Item::as_array_of_tables_mut)
        && let Some(x) = a
            .iter_mut()
            .find(|x| x.get("id").and_then(Item::as_str) == Some(m))
    {
        x.remove("reference");
        x.remove("orientation");
    }
    ohl_structure_edit::edits::set_member_roll(doc, m, roll);
}

/// The source's detail written at one joint, its own taken out.
fn write_one(
    doc: &mut DocumentMut,
    rec: &mut LayoutRecord,
    taken: &mut BTreeSet<String>,
    t: &StructureType,
    d: &JointDetails,
    source: &Source<'_>,
    u: &Use,
) {
    let l = &u.near.like;
    let joint = source.detail.id.as_str();
    // Its own detail out: its plates, its members' connections there, the
    // record's marks of them. (Their ids free again: used again, the same
    // ids.)
    for p in t.plates.iter().filter(|p| p.joint == l.joint) {
        ohl_structure_edit::connection_edits::remove_plate(doc, &p.id);
        rec.made.remove(&p.id);
        rec.provisional.remove(&(p.id.clone(), l.joint.clone()));
        taken.remove(&p.id);
    }
    for (_, m) in &l.pairs {
        ohl_structure_edit::connection_edits::clear_connection(doc, m, &l.joint);
        rec.ends.remove(&(m.clone(), l.joint.clone()));
        rec.provisional.remove(&(m.clone(), l.joint.clone()));
    }
    if let Some(a) = doc
        .get_mut("crossing")
        .and_then(Item::as_array_of_tables_mut)
    {
        a.retain(|x| x.get("joint").and_then(Item::as_str) != Some(l.joint.as_str()));
        if a.is_empty() {
            doc.remove("crossing");
        }
    }
    rec.joints.remove(&l.joint);
    rec.hand.remove(&l.joint);
    // The source's plates, new ids here.
    let source_plates = source.plates();
    let mut plate_of: BTreeMap<&str, String> = BTreeMap::new();
    for p in &source_plates {
        let id = ohl_structure_edit::edits::next_id(taken.iter().map(String::as_str), &p.id);
        taken.insert(id.clone());
        plate_of.insert(&p.id, id);
    }
    // Every name of the source's tables said with what is here: its own
    // members and the copied plates (the one list of the fields that name
    // something, `ohl_structure_edit::refs`). A name with nothing here for
    // it — the source names a member that does not meet there — is not
    // copied: here it could be another member's.
    let mut name_here = |names: Names, o: &str| -> Option<String> {
        match names {
            Names::Joint => (o == joint).then(|| l.joint.clone()),
            Names::Member => l.member(o).map(str::to_owned),
            Names::Plate => plate_of.get(o).cloned(),
            Names::Onto => l
                .member(o)
                .map(str::to_owned)
                .or_else(|| plate_of.get(o).cloned()),
            Names::Splice => None,
        }
    };
    // The leg of an equal angle its bolts name, under a mirror the other
    // one here ([`crate::joint_kinds::leg_here`]).
    let leg_at = |x: &mut dyn TableLike, member: &str, angle: Option<u32>| {
        let (Some(of), Some(here)) = (arrival(source.detail, member), l.member(member)) else {
            return;
        };
        let Some((j, here)) = d.joint(&l.joint).and_then(|j| Some((j, arrival(j, here)?))) else {
            return;
        };
        // (As it lies once turned.)
        let turned = u.adapt.turns.get(&here.member).map(|roll| {
            let far = add(j.position, scale(here.direction, here.length));
            let (a, b) = if here.end == 0 {
                (j.position, far)
            } else {
                (far, j.position)
            };
            let mut x = here.clone();
            if let Some(p) = &mut x.profile {
                p.axes = crate::export::member_axes(a, b, None, roll.0);
            }
            x
        });
        let here = turned.as_ref().unwrap_or(here);
        let part = angle.and_then(|k| crate::joint_kinds::part_here(of, here, l, k));
        if let (Some(was), Some(now)) = (angle, part)
            && was != now
        {
            x.insert("angle", toml_edit::value(i64::from(now)));
        }
        if let Some(leg) = x.get("leg").and_then(Item::as_str)
            && let Some(leg) = crate::joint_kinds::leg_here(of, here, l, leg, angle.zip(part))
        {
            x.insert("leg", toml_edit::value(leg));
        }
    };
    for p in &source_plates {
        let Some(mut x) = table_of(&source.doc, "plate", |x| {
            x.get("id").and_then(Item::as_str) == Some(p.id.as_str())
        }) else {
            continue;
        };
        for (key, given) in [("leg_bolts", &p.leg_bolts), ("also_bolts", &p.also_bolts)] {
            if let Some(b) = given
                && let Some(h) = x.get_mut(key).and_then(Item::as_table_like_mut)
            {
                leg_at(h, &b.member, b.angle);
            }
        }
        rename(&mut x, "plate", &mut name_here);
        let round = |id: &str| u.adapt.outlines.get(id) == Some(&Outline::Round);
        if let Some(b) = x.get_mut("bend").and_then(Item::as_table_like_mut)
            && let Some(bend) = p.bend.as_ref()
        {
            if round(&p.id) || round(&bend.to) {
                // (Worked out from the two flats as they are drawn.)
                b.remove("line");
            } else if !bend.line.is_empty() {
                let line: Vec<[f64; 3]> = bend
                    .line
                    .iter()
                    .map(|q| l.point(q.map(|v| v.si())))
                    .collect();
                b.insert("line", points(&line));
            }
            if let Some(a) = u.adapt.bends.get(&p.id) {
                b.insert(
                    "angle",
                    toml_edit::value(format!("{:.2} deg", a.to_degrees())),
                );
            }
        }
        match u.adapt.outlines.get(&p.id) {
            Some(Outline::Round) => {
                x.remove("outline");
            }
            Some(Outline::At(o)) => {
                x.insert("outline", points(o));
            }
            None if !p.outline.is_empty() => {
                let o: Vec<[f64; 3]> = p
                    .outline
                    .iter()
                    .map(|q| l.point(q.map(|v| v.si())))
                    .collect();
                x.insert("outline", points(&o));
            }
            None => {}
        }
        push(doc, "plate", x);
        // How it lies (the drawing reads it there) goes with it, its own
        // provisional bolts too.
        let here = plate_of[p.id.as_str()].clone();
        let lies = source.rec.made.get(&p.id).map(|(_, f)| drawn_marks(f));
        if let Some(f) = lies.filter(|f| !f.is_empty()) {
            rec.made.insert(here.clone(), (l.joint.clone(), f));
        }
        if source
            .rec
            .provisional
            .contains(&(p.id.clone(), joint.to_owned()))
        {
            rec.provisional.insert((here, l.joint.clone()));
        }
    }
    // The source's connections at the joint, onto its members and plates
    // here.
    for (a, b) in &l.pairs {
        let Some(mut x) = table_of(&source.doc, "connection", |x| {
            x.get("member").and_then(Item::as_str) == Some(a.as_str())
                && x.get("joint").and_then(Item::as_str) == Some(joint)
        }) else {
            continue;
        };
        // (Lying another way, which leg would be taken without one given is
        // another: said.)
        if u.adapt.lies.contains(b)
            && x.get("leg").is_none()
            && let Some(leg) = arrival(source.detail, a).and_then(leg_name)
        {
            x.insert("leg", toml_edit::value(leg));
        }
        leg_at(&mut x, a, None);
        rename(&mut x, "connection", &mut name_here);
        if let Some(c) = source.t.connection(a, joint) {
            moved(&mut x, c, u.adapt.along.get(a), u.adapt.gauges.get(a));
        }
        if u.adapt.cuts {
            x.remove("cut");
        }
        push(doc, "connection", x);
        let from = (a.clone(), joint.to_owned());
        let to = (b.clone(), l.joint.clone());
        if let Some(f) = source.rec.ends.get(&from).map(drawn_marks)
            && !f.is_empty()
        {
            rec.ends.insert(to.clone(), f);
        }
        if source.rec.provisional.contains(&from) {
            rec.provisional.insert(to);
        }
    }
    // (An end with nothing but its names gives nothing.)
    // The bolts where two runs cross.
    for mut x in crossings_at(&source.doc, joint) {
        // (Both members or none: a crossing bolt is through two.)
        if rename(&mut x, "crossing", &mut name_here).is_empty() {
            push(doc, "crossing", x);
        }
    }
    // (Given by hand from here on: no value of it is marked as the layout's
    // own, so that no later run or edit lays it out anew.)
    if let Some(why) = source.rec.hand.get(joint) {
        rec.hand.insert(l.joint.clone(), l.words(why));
    }
}

/// The leg end `a` is bolted by, as the file names it (none: no single
/// angle).
fn leg_name(a: &Arrival) -> Option<&'static str> {
    let g = a.profile.as_ref()?.angle?;
    Some(if a.leg_y == (g.b >= g.h) {
        "long"
    } else {
        "short"
    })
}

/// The places of connection `c` in its copy `x` moved `along` the member
/// (where its steel stops with them) and its gauges times `gauge`.
fn moved(
    x: &mut Table,
    c: &ohl_structures::connections::TypeConnection,
    along: Option<&f64>,
    gauge: Option<&f64>,
) {
    let (by, k) = (along.copied().unwrap_or(0.0), gauge.copied().unwrap_or(1.0));
    if by == 0.0 && k == 1.0 {
        return;
    }
    // (To half a millimetre, as a gauge is marked.)
    let across = |v: f64| {
        if k == 1.0 {
            v
        } else {
            (v * k * 2000.0).round() / 2000.0
        }
    };
    if !c.bolt_points.is_empty() {
        let mut a = Array::new();
        for p in &c.bolt_points {
            let mut q = Array::new();
            q.push(mm(p[0].si() + by));
            q.push(mm(across(p[1].si())));
            a.push(Value::Array(q));
        }
        x.insert("bolt_points", Item::Value(Value::Array(a)));
    }
    if k != 1.0 && !c.gauges.is_empty() {
        let mut a = Array::new();
        for g in &c.gauges {
            a.push(mm(across(g.si())));
        }
        x.insert("gauges", Item::Value(Value::Array(a)));
    }
    if by != 0.0
        && let Some(cut) = c.cut
    {
        x.insert("cut", Item::Value(mm(cut.si() + by)));
    }
}

/// Those of the layout's marks `f` that say how an end or a plate lies.
fn drawn_marks(f: &BTreeSet<String>) -> BTreeSet<String> {
    f.iter().filter(|x| drawn_only(x)).cloned().collect()
}

/// Member `member`'s end at joint `j`.
fn arrival<'a>(j: &'a JointDetail, member: &str) -> Option<&'a Arrival> {
    j.arrivals.iter().find(|a| a.member == member)
}

/// Copies of the crossing bolts at `joint`.
fn crossings_at(doc: &DocumentMut, joint: &str) -> Vec<Table> {
    doc.get("crossing")
        .and_then(Item::as_array_of_tables)
        .map(|a| {
            a.iter()
                .filter(|x| x.get("joint").and_then(Item::as_str) == Some(joint))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// A copy of the first table of array `key` that `pick` takes.
fn table_of(doc: &DocumentMut, key: &str, pick: impl Fn(&Table) -> bool) -> Option<Table> {
    doc.get(key)
        .and_then(Item::as_array_of_tables)
        .and_then(|a| a.iter().find(|x| pick(x)).cloned())
}

/// `x` added to the array of tables `key` — its own place and its sub-tables'
/// (`[plate.leg_bolts]`, `[plate.bend]`, `[[plate.weld]]`) left to follow it
/// (copied with the source's places, a sub-table would be written beside
/// the source's: a duplicate key).
pub(crate) fn push(doc: &mut DocumentMut, key: &str, mut x: Table) {
    x.set_position(None);
    for (_, item) in x.iter_mut() {
        match item {
            Item::Table(t) => t.set_position(None),
            Item::ArrayOfTables(a) => {
                for t in a.iter_mut() {
                    t.set_position(None);
                }
            }
            _ => {}
        }
    }
    if doc.get(key).and_then(Item::as_array_of_tables).is_none() {
        doc.insert(key, Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    }
    if let Some(a) = doc.get_mut(key).and_then(Item::as_array_of_tables_mut) {
        a.push(x);
    }
}

/// Points as the files write them (metres to a tenth of a millimetre).
fn points(pts: &[[f64; 3]]) -> Item {
    let mut a = Array::new();
    for p in pts {
        let mut q = Array::new();
        for v in p {
            q.push(format!("{v:.4} m"));
        }
        a.push(Value::Array(q));
    }
    Item::Value(Value::Array(a))
}
