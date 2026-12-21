// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **One kind of joint across different widths** (2026-12-21): the panels
//! of a tapering body are the same panel at other sizes — a joint of one
//! and of the next have the same members arriving, a few degrees flatter
//! and shorter. [`crate::joint_kinds`] takes two joints as one kind only
//! where one is the other moved, mirrored or turned to a tenth of a degree
//! and 2 mm: on a tapering tower that leaves the symmetry (four joints from
//! one). Here two joints are of one kind when, under one of the same eight
//! maps, their member ends pair one to one with
//!
//! - the same class (leg, bracing, horizontal…);
//! - directions within a limit ([`NEAR_DEG`] to start with);
//! - the same shape of cross-section (an angle, two angles…), turned alike
//!   within the same limit; its size may differ;
//!
//! their lengths free. A brace of the same shape that is turned another way
//! about its own axis (a layout may turn the horizontals of one level
//! differently at each corner) is still of the kind, and is named
//! ([`Near::turned`]): the copy has to turn it. The member the others bolt
//! onto is never one of them. The limit is the tool's, not a standard's: it says
//! which joints are *offered* a detail, never that the detail holds there —
//! what a copy needs changed and whether it fits is looked at joint by joint
//! ([`crate::use_detail`]), its strength only by a run.
//!
//! Deterministic: the maps in their fixed order, the nearer directions
//! first, the earlier map where two are as near. Where two ends could be
//! swapped without being farther, the match says so ([`Near::two_ways`]).

use std::collections::BTreeMap;

use crate::joint_kinds::{Like, Map, like, maps};
use crate::joints::{Arrival, JointDetail, JointDetails, Profile};
use ohl_core::geometry::vec3::{add, cross, dot, norm, scale, sub};
use ohl_structures::StructureType;

/// How far the directions of two matched member ends may differ, degrees,
/// to start with (the tool's limit, not a standard's; a choice in the
/// window). Counted on an invented body of 13 panels, 10, 20 and 30° give
/// the same seven kinds.
pub const NEAR_DEG: f64 = 10.0;

/// The choices of the limit, degrees.
pub const NEAR_CHOICES: [f64; 4] = [2.0, 5.0, 10.0, 20.0];

/// Two pairings (or maps) this close are taken as near: the sum over the
/// ends of the angles squared, degrees².
const AS_NEAR: f64 = 0.05;

/// The most pairings looked at for one map (a joint with that many ends
/// alike within the limit has no pairing worth offering).
const PAIRINGS_MAX: usize = 20_000;

/// What an end turned another way weighs in a pairing, degrees²: more than
/// any difference of direction, so the pairing with the fewest of them wins.
const TURNED: f64 = 1.0e5;

/// Two outlines of one shape, each to its own size, are turned alike when
/// their corners lie this near beyond the limit's turn (their proportions
/// differ a little from size to size).
const PROPORTIONS: f64 = 0.06;

/// Joint `like.joint` of the kind of joint `like.of`, its member ends a
/// little otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    /// The match: its map carries the source's steel there (the turn that
    /// takes up the change of slope of the member the others bolt onto
    /// within it).
    pub like: Like,
    /// It is the source moved, mirrored or turned, no more
    /// ([`crate::joint_kinds`]).
    pub exact: bool,
    /// The farthest a member's direction differs, degrees.
    pub off_deg: f64,
    /// The member ends of another size of section: (the source's section,
    /// the section here), each pair once.
    pub sizes: Vec<(String, String)>,
    /// The member ends turned another way about their own axis: (the
    /// source's member, the member here).
    pub turned: Vec<(String, String)>,
    /// Two of its ends could be swapped and be as near.
    pub two_ways: bool,
    /// How it differs, in words ("braces up to 1.7° flatter, up to 0.6 m
    /// longer"); exact: how it is moved.
    pub words: String,
}

/// Joint `b` is of the kind of joint `a`, directions within `limit_deg`;
/// `sizes`: sections of another size too. None: not of its kind.
pub fn near(a: &JointDetail, b: &JointDetail, limit_deg: f64, sizes: bool) -> Option<Near> {
    if a.arrivals.len() != b.arrivals.len() || a.arrivals.is_empty() {
        return None;
    }
    if let Some(l) = like(a, b, false) {
        return Some(Near {
            words: l.map.name.to_owned(),
            like: l,
            exact: true,
            off_deg: 0.0,
            sizes: Vec::new(),
            turned: Vec::new(),
            two_ways: false,
        });
    }
    let mut best: Option<(f64, Map, Vec<usize>, bool)> = None;
    for map in maps() {
        let Some((cost, pairs, two)) = pairing(a, b, &map, limit_deg, sizes) else {
            continue;
        };
        if best.as_ref().is_none_or(|x| cost < x.0 - AS_NEAR) {
            best = Some((cost, map, pairs, two));
        }
    }
    let (_, map, pairs, two_ways) = best?;
    let ends: Vec<(&Arrival, &Arrival)> = a
        .arrivals
        .iter()
        .zip(&pairs)
        .map(|(x, k)| (x, &b.arrivals[*k]))
        .collect();
    let off_deg = ends
        .iter()
        .map(|(x, y)| angle_deg(map.apply(x.direction), y.direction))
        .fold(0.0, f64::max);
    let mut other: Vec<(String, String)> = Vec::new();
    for (x, y) in &ends {
        if let (Some(p), Some(q)) = (&x.profile, &y.profile)
            && p.section_id != q.section_id
        {
            let pair = (p.section.clone(), q.section.clone());
            if !other.contains(&pair) {
                other.push(pair);
            }
        }
    }
    let turned: Vec<(String, String)> = ends
        .iter()
        .filter(|(x, y)| alike(x, y, &map, limit_deg, sizes) == Some(false))
        .map(|(x, y)| (x.member.clone(), y.member.clone()))
        .collect();
    let of = host(a).map(|h| h.member.as_str());
    if turned.iter().any(|(m, _)| Some(m.as_str()) == of) {
        return None;
    }
    let words = words(&map, &ends, &other, turned.len());
    // The change of slope of what the others bolt onto, taken into the map:
    // a plate on it, a hole through it lie on its steel here too.
    let map = match host(a).and_then(|h| ends.iter().find(|(x, _)| x.member == h.member)) {
        Some((x, y)) => settled(&map, x, y).unwrap_or(map),
        None => map,
    };
    Some(Near {
        like: Like {
            joint: b.id.clone(),
            of: a.id.clone(),
            map,
            from: a.position,
            to: b.position,
            pairs: ends
                .iter()
                .map(|(x, y)| (x.member.clone(), y.member.clone()))
                .collect(),
        },
        exact: false,
        off_deg,
        sizes: other,
        turned,
        two_ways,
        words,
    })
}

/// The member end of `j` the others bolt onto: the one most ends (or the
/// plates they bolt onto) name; else a leg, else the first.
pub(crate) fn host(j: &JointDetail) -> Option<&Arrival> {
    let named = |a: &&Arrival| {
        j.arrivals
            .iter()
            .filter(|x| x.onto.value.as_ref() == Some(&a.member))
            .count()
            + j.plates
                .iter()
                .filter(|p| p.leg.as_ref() == Some(&a.member))
                .count()
    };
    let most = j.arrivals.iter().map(|a| named(&a)).max()?;
    j.arrivals
        .iter()
        .find(|a| most > 0 && named(a) == most)
        .or_else(|| {
            j.arrivals
                .iter()
                .find(|a| a.class.as_deref() == Some("leg"))
        })
        .or(j.arrivals.first())
}

/// `map` turned further so that member end `x`, its legs where they are,
/// comes to lie on `y`. None: no profile to tell by (the direction alone
/// says no turn about it).
fn settled(map: &Map, x: &Arrival, y: &Arrival) -> Option<Map> {
    let (p, q) = (x.profile.as_ref()?, y.profile.as_ref()?);
    // Right-handed or left-handed alike: a direction, one across it, the
    // third by them.
    let across = map.apply(p.axes[1]);
    let theirs = [q.axes[1], q.axes[2]]
        .into_iter()
        .flat_map(|v| [v, scale(v, -1.0)])
        .max_by(|u, v| dot(*u, across).total_cmp(&dot(*v, across)))?;
    let frame = |d: [f64; 3], v: [f64; 3]| {
        let v = sub(v, scale(d, dot(d, v)));
        let v = scale(v, 1.0 / norm(v));
        [d, v, cross(d, v)]
    };
    let from = frame(map.apply(x.direction), across);
    let to = frame(y.direction, theirs);
    // r = Σ to_k ⊗ from_k, then r · m.
    let mut r = [[0.0; 3]; 3];
    for k in 0..3 {
        for (i, row) in r.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v += to[k][i] * from[k][j];
            }
        }
    }
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| r[i][k] * map.m[k][j]).sum();
        }
    }
    Some(Map { m, ..*map })
}

/// The nearest pairing of `a`'s member ends with `b`'s under `map`: the
/// angles squared summed, the end of `b` for each of `a`, and whether
/// another is as near.
fn pairing(
    a: &JointDetail,
    b: &JointDetail,
    map: &Map,
    limit_deg: f64,
    sizes: bool,
) -> Option<(f64, Vec<usize>, bool)> {
    let mut can: Vec<Vec<(f64, usize)>> = Vec::with_capacity(a.arrivals.len());
    for x in &a.arrivals {
        let mut row: Vec<(f64, usize)> = b
            .arrivals
            .iter()
            .enumerate()
            .filter_map(|(k, y)| {
                let deg = angle_deg(map.apply(x.direction), y.direction);
                let same = alike(x, y, map, limit_deg, sizes).filter(|_| deg <= limit_deg)?;
                Some((deg * deg + if same { 0.0 } else { TURNED }, k))
            })
            .collect();
        if row.is_empty() {
            return None;
        }
        row.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
        can.push(row);
    }
    struct Walk<'a> {
        can: &'a [Vec<(f64, usize)>],
        used: Vec<bool>,
        now: Vec<usize>,
        best: Option<(f64, Vec<usize>)>,
        second: f64,
        steps: usize,
    }
    impl Walk<'_> {
        fn go(&mut self, cost: f64) {
            self.steps += 1;
            if self.steps > PAIRINGS_MAX {
                return;
            }
            let k = self.now.len();
            if k == self.can.len() {
                match &self.best {
                    Some((c, _)) if cost >= *c => self.second = self.second.min(cost),
                    _ => {
                        if let Some((c, _)) = &self.best {
                            self.second = *c;
                        }
                        self.best = Some((cost, self.now.clone()));
                    }
                }
                return;
            }
            for &(c, i) in &self.can[k] {
                if self.used[i] || cost + c > self.second {
                    continue;
                }
                self.used[i] = true;
                self.now.push(i);
                self.go(cost + c);
                self.now.pop();
                self.used[i] = false;
            }
        }
    }
    let mut w = Walk {
        can: &can,
        used: vec![false; b.arrivals.len()],
        now: Vec::new(),
        best: None,
        second: f64::INFINITY,
        steps: 0,
    };
    w.go(0.0);
    // (Not all looked at: another may be as near.)
    let second = if w.steps > PAIRINGS_MAX {
        0.0
    } else {
        w.second
    };
    w.best
        .map(|(cost, pairs)| (cost, pairs, second - cost <= AS_NEAR))
}

/// Whether member ends `x` and `y` are of one sort: class, shape of section
/// (size free when `sizes`). Some(true): turned alike under `map` within
/// `limit_deg` too; Some(false): turned another way.
fn alike(x: &Arrival, y: &Arrival, map: &Map, limit_deg: f64, sizes: bool) -> Option<bool> {
    if x.class != y.class || x.modelling != y.modelling {
        return None;
    }
    let (p, q) = match (&x.profile, &y.profile) {
        (None, None) => return Some(true),
        (Some(p), Some(q)) => (p, q),
        _ => return None,
    };
    if (!sizes && p.section_id != q.section_id) || shape(p) != shape(q) {
        return None;
    }
    Some(turned_alike(p, q, map, limit_deg))
}

/// Section `p`, carried by `map`, is turned as `q` is, within `limit_deg`.
fn turned_alike(p: &Profile, q: &Profile, map: &Map, limit_deg: f64) -> bool {
    match (legs(p), legs(q)) {
        (Some(mine), Some(theirs)) => {
            let near = |k: usize, i: usize| {
                angle_deg(map.apply(mine[k].0), theirs[i].0) <= limit_deg
                    // (The long leg on the long one, where they differ.)
                    && ((mine[k].1 - mine[1 - k].1) * (theirs[i].1 - theirs[1 - i].1) >= 0.0)
            };
            (near(0, 0) && near(1, 1)) || (near(0, 1) && near(1, 0))
        }
        _ => {
            // The outline to its own size, each corner near one there.
            let to = |p: &Profile| -> Vec<[f64; 3]> {
                let far = p
                    .outline
                    .iter()
                    .map(|c| c[0].hypot(c[1]))
                    .fold(1e-9, f64::max);
                p.outline
                    .iter()
                    .map(|c| {
                        scale(
                            add(scale(p.axes[1], c[0]), scale(p.axes[2], c[1])),
                            1.0 / far,
                        )
                    })
                    .collect()
            };
            let theirs = to(q);
            let within = 2.0 * (limit_deg.to_radians() / 2.0).sin() + PROPORTIONS;
            to(p).iter().all(|c| {
                let c = map.apply(*c);
                theirs.iter().any(|d| norm(sub(c, *d)) <= within)
            })
        }
    }
}

/// The shape of a section, whatever its size: an angle or not, how many
/// parts, how many corners.
fn shape(p: &Profile) -> (bool, usize, usize) {
    (p.angle.is_some(), p.parts.len(), p.outline.len())
}

/// A single angle's two legs from its heel: their directions (the
/// structure's axes) and widths.
fn legs(p: &Profile) -> Option<[([f64; 3], f64); 2]> {
    let g = p.angle?;
    let from_heel = |k: usize| if g.heel[k] <= 0.0 { 1.0 } else { -1.0 };
    Some([
        (scale(p.axes[1], from_heel(0)), g.b),
        (scale(p.axes[2], from_heel(1)), g.h),
    ])
}

/// The angle between two unit directions, degrees.
fn angle_deg(u: [f64; 3], v: [f64; 3]) -> f64 {
    norm(cross(u, v)).atan2(dot(u, v)).to_degrees()
}

/// How the ends differ, in words.
fn words(
    map: &Map,
    ends: &[(&Arrival, &Arrival)],
    sizes: &[(String, String)],
    turned: usize,
) -> String {
    // The legs are the body's own slope: said only where nothing else is.
    let braces: Vec<&(&Arrival, &Arrival)> = ends
        .iter()
        .filter(|(x, _)| x.class.as_deref() != Some("leg"))
        .collect();
    let (what, list) = if braces.is_empty() {
        ("legs", ends.iter().collect())
    } else {
        ("braces", braces)
    };
    let slope = |d: [f64; 3]| d[2].abs().clamp(0.0, 1.0).asin().to_degrees();
    let most = |v: Vec<f64>| {
        v.into_iter()
            .fold(0.0_f64, |m, x| if x.abs() > m.abs() { x } else { m })
    };
    let steeper = most(
        list.iter()
            .map(|(x, y)| slope(y.direction) - slope(x.direction))
            .collect(),
    );
    let aside = most(
        list.iter()
            .map(|(x, y)| angle_deg(map.apply(x.direction), y.direction))
            .collect(),
    );
    let longer = most(list.iter().map(|(x, y)| y.length - x.length).collect());
    let mut said = Vec::new();
    if steeper.abs() >= 0.05 {
        said.push(format!(
            "{what} up to {:.1}° {}",
            steeper.abs(),
            if steeper > 0.0 { "steeper" } else { "flatter" }
        ));
    } else if aside >= 0.05 {
        said.push(format!("{what} turned by up to {aside:.1}°"));
    }
    if longer.abs() >= 0.005 {
        said.push(format!(
            "up to {:.2} m {}",
            longer.abs(),
            if longer > 0.0 { "longer" } else { "shorter" }
        ));
    }
    for (p, q) in sizes {
        said.push(format!("{q} instead of {p}"));
    }
    if turned > 0 {
        said.push(format!("{turned} member(s) turned otherwise"));
    }
    if said.is_empty() {
        map.name.to_owned()
    } else {
        said.join(", ")
    }
}

/// The joints of `d` of the kind of joint `id`, each with its match, in the
/// file's order, `id` left out.
pub fn near_joint(d: &JointDetails, id: &str, limit_deg: f64, sizes: bool) -> Vec<Near> {
    d.joint(id)
        .map(|a| near_of(d, a, limit_deg, sizes))
        .unwrap_or_default()
}

/// The joints of `d` of the kind of `a` (another structure's joint, or one
/// of `d`: itself left out).
pub fn near_of(d: &JointDetails, a: &JointDetail, limit_deg: f64, sizes: bool) -> Vec<Near> {
    let key = bucket(a);
    d.joints
        .iter()
        .filter(|b| !std::ptr::eq(*b, a) && bucket(b) == key)
        .filter_map(|b| near(a, b, limit_deg, sizes))
        .collect()
}

/// One end's part of [`bucket`].
type EndKey<'a> = (Option<&'a str>, bool, Option<(bool, usize, usize)>);

/// A rough key: joints whose keys differ are of no one kind.
fn bucket(j: &JointDetail) -> Vec<EndKey<'_>> {
    let mut k: Vec<_> = j
        .arrivals
        .iter()
        .map(|a| {
            (
                a.class.as_deref(),
                a.modelling,
                a.profile.as_ref().map(shape),
            )
        })
        .collect();
    k.sort();
    k
}

/// One kind of joint of a structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    /// Its joints, in the file's order: the first is the one the others
    /// are like.
    pub joints: Vec<String>,
    /// The member ends arriving at one of them.
    pub ends: usize,
}

/// Every joint of `d` with a member arriving, by kind, the kinds with the
/// most joints first (then the file's order). Each joint is of the kind of
/// the first one before it that it is like.
pub fn kinds_near(d: &JointDetails, limit_deg: f64, sizes: bool) -> Vec<Kind> {
    let mut reps: BTreeMap<_, Vec<(usize, &JointDetail)>> = BTreeMap::new();
    let mut out: Vec<Kind> = Vec::new();
    for j in d.joints.iter().filter(|j| !j.arrivals.is_empty()) {
        let list = reps.entry(bucket(j)).or_default();
        match list
            .iter()
            .find(|(_, r)| near(r, j, limit_deg, sizes).is_some())
        {
            Some((k, _)) => out[*k].joints.push(j.id.clone()),
            None => {
                list.push((out.len(), j));
                out.push(Kind {
                    joints: vec![j.id.clone()],
                    ends: j.arrivals.len(),
                });
            }
        }
    }
    out.sort_by_key(|k| std::cmp::Reverse(k.joints.len()));
    out
}

/// One kind of joint and how far its joints are, for a list of what there
/// is to do.
#[derive(Debug, Clone, PartialEq)]
pub struct KindRow {
    /// The member ends arriving at one of its joints, in words
    /// ("2 leg, 4 bracing").
    pub what: String,
    /// Its joints, in the file's order.
    pub joints: Vec<String>,
    /// Those of them whole ([`crate::joint_state::JointState::Whole`]): a
    /// detail at every end and none asked for by hand.
    pub detailed: Vec<String>,
    /// Those of them feet ([`crate::joint_state::JointState::Foot`]):
    /// whole but for their base, given by hand. Counted apart, never
    /// detailed.
    pub feet: Vec<String>,
}

impl KindRow {
    /// The joints still without a whole detail, the feet apart.
    pub fn to_do(&self) -> Vec<&str> {
        self.joints
            .iter()
            .filter(|j| !self.detailed.contains(j) && !self.feet.contains(j))
            .map(String::as_str)
            .collect()
    }

    /// Every joint of it whole (no foot, none to do).
    pub fn finished(&self) -> bool {
        self.detailed.len() == self.joints.len()
    }
}

/// The joints of structure `t` (its details `d`) where two or more members
/// meet, by kind ([`kinds_near`]), each with those detailed and the feet,
/// by the one rule of [`crate::joint_state`]: detailed, every end has its
/// joint detail ([`StructureType::ends_without_joint_details`]) and the
/// layout's record asks for no hand detail there. **Nothing is said of
/// whether a joint holds.**
pub fn kind_rows(t: &StructureType, d: &JointDetails, limit_deg: f64, sizes: bool) -> Vec<KindRow> {
    use crate::joint_state::JointState;
    let states: BTreeMap<String, JointState> =
        crate::joint_state::joint_states(t).into_iter().collect();
    let of = |k: &[String], s: JointState| -> Vec<String> {
        k.iter()
            .filter(|j| states.get(*j) == Some(&s))
            .cloned()
            .collect()
    };
    let member: BTreeMap<&str, &ohl_structures::structures::TypeMember> =
        t.members.iter().map(|m| (m.id.as_str(), m)).collect();
    kinds_near(d, limit_deg, sizes)
        .into_iter()
        .filter(|k| k.ends >= 2)
        .map(|k| {
            let mut count: Vec<(String, usize)> = Vec::new();
            for a in d.joint(&k.joints[0]).iter().flat_map(|j| &j.arrivals) {
                // Its class, else its group without the level's number.
                let name = a.class.clone().unwrap_or_else(|| {
                    member
                        .get(a.member.as_str())
                        .and_then(|m| m.group.as_deref())
                        .map_or("member", |g| {
                            g.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-')
                        })
                        .to_owned()
                });
                match count.iter_mut().find(|x| x.0 == name) {
                    Some(x) => x.1 += 1,
                    None => count.push((name, 1)),
                }
            }
            KindRow {
                what: count
                    .iter()
                    .map(|(n, k)| format!("{k} {n}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                detailed: of(&k.joints, JointState::Whole),
                feet: of(&k.joints, JointState::Foot),
                joints: k.joints,
            }
        })
        .collect()
}
