// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Boreholes: a ground whose layers were found at several places.
//!
//! ```toml
//! [[layer]]                        # from the surface down, with the values
//! name = "Loam"                    # of the ground; how deep they go stands
//! weight = "18 kN/m3"              # with the boreholes
//! [[layer]]
//! name = "Clay"
//! [[layer]]
//! name = "Gravel"
//!
//! [[borehole]]
//! name = "BH-1"
//! position = [2600010.0, 1200005.0] # east, north, in the ground's `crs`
//! # at = [12.0, -3.0]              # or right of the line and ahead, m, from
//! #                                # the middle of the one structure
//! surface = "455.2 m"              # height of the surface there
//! date = "2026-04-02"
//! water = "2.1 m"                  # or no_water_to = "9 m"
//! layer = [
//!     { name = "Loam", to = "1.2 m" },
//!     { name = "Gravel", to = "9 m" },   # no clay here; the end, in gravel
//! ]
//! ```
//!
//! Layers belong together by their name, which whoever writes the file gives
//! them. One not named in a borehole that goes deeper is not there. The
//! lowest depth is the end of the borehole: that layer goes on below, nobody
//! saw how far.
//!
//! **Between boreholes** every underside is taken straight: a plane through
//! the three round the place, a line between two (level across), the
//! boreholes' triangles for more. **Outside them** the nearest place between
//! them is carried on level. The way is said with the result ([`Between`]).
//!
//! **Where the boreholes leave open which layer is there**, the weaker one is
//! taken: a layer found in one borehole and not in the next can end anywhere
//! between them, one a borehole ended in can go on, and where the surface
//! does not run straight between the boreholes the layers can follow it or
//! not. Two layers of which none is the weaker in every value are taken as
//! one with the lower of each; a value one of them does not have is missing.
//! The highest stiffness of the layers not taken is kept beside
//! ([`Layer::instead`]): where feet are to differ as much as they can, the
//! ground under one of them is as stiff as any of them.

use ohl_core::units::Length;
use serde::{Deserialize, Serialize};

use crate::ground::{GroundProfile, Instead, Layer, Water};
use crate::origin::{Given, Origin};
use crate::problem::Problems;

/// One borehole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Borehole {
    /// Its name.
    pub name: String,
    /// Where it is: right of the line and ahead, m, from the structure's
    /// middle. For a ground of one structure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<[f64; 2]>,
    /// Where it is: east and north, m, in the ground's coordinate system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 2]>,
    /// The height of the surface there (with `position` in the line's
    /// heights). None in every borehole: only the depths count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Length>,
    /// When it was made.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Where its depths come from; none: as the ground's values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// The document they are in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The depth of the highest level of the groundwater there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water: Option<Length>,
    /// No groundwater down to this depth. Neither: not looked for, said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_water_to: Option<Length>,
    /// The layers found, from the surface down.
    #[serde(rename = "layer", default)]
    pub layers: Vec<Found>,
}

/// A layer found in a borehole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Found {
    /// The name of one of the ground's layers.
    pub name: String,
    /// The depth of its underside; of the lowest: the borehole's end.
    pub to: Length,
}

/// Where a structure stands, as its line says it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Site {
    /// East, north, height, m.
    pub at: [f64; 3],
    /// The coordinate system (none: not said).
    pub crs: Option<String>,
    /// The way the structure's right points, degrees from east, counter-
    /// clockwise seen from above (none: not said).
    pub right_deg: Option<f64>,
    /// How far the terrain in its middle lies above `at`, m.
    pub up: f64,
}

/// The boreholes as a structure sees them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stood {
    /// Right of the line and ahead of its middle, m; or why not known.
    at: Result<Vec<[f64; 2]>, String>,
    triangles: Vec<[usize; 3]>,
    /// The height of the surface in its middle, m (none: not known, it is
    /// taken straight between the boreholes).
    height: Option<f64>,
}

impl Stood {
    fn new(at: Result<Vec<[f64; 2]>, String>, height: Option<f64>) -> Self {
        let triangles = at.as_ref().map_or_else(|_| Vec::new(), |a| triangles(a));
        Self {
            at,
            triangles,
            height,
        }
    }
}

/// Where a place lies between the boreholes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Between {
    /// The boreholes it is taken from, by index, and the share of each.
    pub shares: Vec<(usize, f64)>,
    /// How far outside them, or beside the line between two, m.
    pub beside: f64,
    /// Down to where the shallowest of them looked, m.
    pub looked_to: f64,
    /// How much higher the surface lies than straight between them, m.
    pub above: f64,
    /// The layers that can be there by one reading and not by the other:
    /// what is taken, in words.
    pub taken: Vec<String>,
}

/// Shares and depths below that are none.
const NONE: f64 = 1e-6;

/// Twice the area of a triangle, positive counter-clockwise.
fn area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}

/// The shares of the corners of `t` in `p` (below 0: outside).
fn corners(t: [[f64; 2]; 3], p: [f64; 2]) -> [f64; 3] {
    let all = area(t[0], t[1], t[2]);
    [
        area(p, t[1], t[2]) / all,
        area(t[0], p, t[2]) / all,
        area(t[0], t[1], p) / all,
    ]
}

/// The triangles between places: no other place in the circle through the
/// corners of one (Delaunay). Few places, so each three are tried; four or
/// more on one circle: those of the first ones.
fn triangles(at: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let mut out: Vec<[usize; 3]> = Vec::new();
    let far = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let of = |t: [usize; 3]| t.map(|k| at[k]);
    // Whether the insides of two triangles meet: no side of either has the
    // other wholly beyond it.
    let meet = |a: [usize; 3], b: [usize; 3]| {
        let apart = |a: [[f64; 2]; 3], b: [[f64; 2]; 3]| {
            (0..3).any(|k| {
                let (p, q, r) = (a[k], a[(k + 1) % 3], a[(k + 2) % 3]);
                let side = area(p, q, r).signum();
                let small = 1e-9 * far(p, q).powi(2);
                b.iter().all(|c| side * area(p, q, *c) <= small)
            })
        };
        !apart(of(a), of(b)) && !apart(of(b), of(a))
    };
    for i in 0..at.len() {
        for j in i + 1..at.len() {
            for k in j + 1..at.len() {
                let [a, b, c] = of([i, j, k]);
                let longest = far(a, b).max(far(b, c)).max(far(a, c));
                let twice = area(a, b, c);
                // (Nearly on one line: the line between two of them.)
                if twice.abs() < 1e-3 * longest * longest {
                    continue;
                }
                let (bx, by) = (b[0] - a[0], b[1] - a[1]);
                let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
                let (bb, cc) = (bx * bx + by * by, cx * cx + cy * cy);
                let middle = [
                    a[0] + (cy * bb - by * cc) / (2.0 * twice),
                    a[1] + (bx * cc - cx * bb) / (2.0 * twice),
                ];
                let r = far(middle, a);
                let free = (at.iter().enumerate())
                    .all(|(n, p)| [i, j, k].contains(&n) || far(middle, *p) > r * (1.0 - 1e-9));
                if free && !out.iter().any(|t| meet(*t, [i, j, k])) {
                    out.push([i, j, k]);
                }
            }
        }
    }
    out
}

/// The boreholes `p` lies between with their shares, and how far beside.
fn shares(at: &[[f64; 2]], triangles: &[[usize; 3]], p: [f64; 2]) -> (Vec<(usize, f64)>, f64) {
    let kept = |all: Vec<(usize, f64)>| -> Vec<(usize, f64)> {
        let kept: Vec<_> = all.into_iter().filter(|(_, w)| *w > NONE).collect();
        let sum: f64 = kept.iter().map(|k| k.1).sum();
        kept.into_iter().map(|(k, w)| (k, w / sum)).collect()
    };
    for t in triangles {
        let w = corners(t.map(|k| at[k]), p);
        if w.iter().all(|w| *w >= -1e-9) {
            return (kept(t.iter().copied().zip(w).collect()), 0.0);
        }
    }
    let far = |a: [f64; 2]| (a[0] - p[0]).hypot(a[1] - p[1]);
    // The nearest place on a line between two; of those as near the shortest
    // line, so between neighbours.
    let mut best = (vec![(0, 1.0)], f64::INFINITY, f64::INFINITY);
    if at.len() == 1 {
        best.1 = far(at[0]);
    }
    for i in 0..at.len() {
        for j in i + 1..at.len() {
            let (a, b) = (at[i], at[j]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = along[0].hypot(along[1]);
            let t = ((p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1]) / length.powi(2);
            let t = t.clamp(0.0, 1.0);
            let d = far([a[0] + t * along[0], a[1] + t * along[1]]);
            if d < best.1 - NONE || (d < best.1 + NONE && length < best.2) {
                best = (vec![(i, 1.0 - t), (j, t)], d, length);
            }
        }
    }
    let beside = if best.1 < 1e-3 { 0.0 } else { best.1 };
    (kept(best.0), beside)
}

/// Where the underside of a layer is in a borehole, m deep.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reach {
    /// Found; or the layer is not there: that of the layer above.
    At(f64),
    /// It ended before, there.
    Below(f64),
}

/// How the ground's layers lie in one borehole.
struct Hole {
    share: f64,
    /// Per layer, its underside.
    to: Vec<Reach>,
    /// Which of them were found, down to the last one.
    there: Vec<bool>,
    /// The layer it ended in.
    last: usize,
    end: f64,
}

impl Hole {
    fn new(b: &Borehole, share: f64, layers: &[Layer]) -> Self {
        let found: Vec<Option<f64>> = (layers.iter())
            .map(|l| Some(b.layers.iter().find(|f| f.name == l.name)?.to.si()))
            .collect();
        let last = found.iter().rposition(Option::is_some).unwrap_or(0);
        let end = found.get(last).copied().flatten().unwrap_or(0.0);
        let mut above = 0.0;
        let to = (found.iter().enumerate())
            .map(|(k, f)| {
                if k >= last {
                    return Reach::Below(end);
                }
                above = f.unwrap_or(above);
                Reach::At(above)
            })
            .collect();
        Self {
            share,
            to,
            there: found.iter().map(Option::is_some).collect(),
            last,
            end,
        }
    }

    /// The depth of the top of layer `k`.
    fn top(&self, k: usize) -> f64 {
        match k.checked_sub(1).map(|k| self.to[k]) {
            None => 0.0,
            Some(Reach::At(d) | Reach::Below(d)) => d,
        }
    }
}

/// The mean of `of` by the shares of `holes`.
fn mean<'h>(holes: impl Iterator<Item = &'h Hole> + Clone, of: impl Fn(&Hole) -> f64) -> f64 {
    let sum: f64 = holes.clone().map(|h| h.share).sum();
    holes.map(|h| h.share * of(h)).sum::<f64>() / sum
}

/// Whether nothing in `a` is above what `b` has, and it has all that `b` has.
fn weaker(a: &Layer, b: &Layer) -> bool {
    let below = |a: Option<f64>, b: Option<f64>| b.is_none_or(|b| a.is_some_and(|a| a <= b));
    values(a).into_iter().zip(values(b)).all(|(a, b)| below(a, b))
        // (Softer with a larger one.)
        && match (&a.poisson_ratio, &b.poisson_ratio) {
            (_, None) => true,
            (Some(a), Some(b)) => a.value >= b.value,
            (None, Some(_)) => false,
        }
}

/// What a layer carries by, each less on the safe side.
fn values(l: &Layer) -> [Option<f64>; 10] {
    let volume = |v: &Option<Given<crate::units::ForcePerVolume>>| v.as_ref().map(|v| v.value.si());
    let stress = |v: &Option<Given<ohl_core::units::Stress>>| v.as_ref().map(|v| v.value.si());
    [
        volume(&l.weight),
        volume(&l.weight_saturated),
        l.friction_angle.as_ref().map(|v| v.value.si()),
        stress(&l.cohesion),
        stress(&l.undrained_strength),
        stress(&l.stiffness),
        volume(&l.subgrade_at_2m),
        volume(&l.subgrade_constant),
        stress(&l.rock_strength),
        stress(&l.bond_strength),
    ]
}

/// The lower value of both; one that is missing in either is missing.
fn lower<T: PartialOrd + Clone>(a: &Option<Given<T>>, b: &Option<Given<T>>) -> Option<Given<T>> {
    let (a, b) = (a.as_ref()?, b.as_ref()?);
    Some(if b.value < a.value { b } else { a }.clone())
}

fn higher<T: PartialOrd + Clone>(a: &Option<Given<T>>, b: &Option<Given<T>>) -> Option<Given<T>> {
    let (a, b) = (a.as_ref()?, b.as_ref()?);
    Some(if b.value > a.value { b } else { a }.clone())
}

/// A layer that can be either: the worse of every value.
fn either(a: &Layer, b: &Layer) -> Layer {
    if weaker(a, b) {
        return a.clone();
    }
    let known = a.name.split(" or ").any(|n| n == b.name);
    Layer {
        name: if known {
            a.name.clone()
        } else {
            format!("{} or {}", a.name, b.name)
        },
        to: a.to,
        slope: None,
        slope_direction: None,
        weight: lower(&a.weight, &b.weight),
        weight_saturated: lower(&a.weight_saturated, &b.weight_saturated),
        friction_angle: lower(&a.friction_angle, &b.friction_angle),
        cohesion: lower(&a.cohesion, &b.cohesion),
        undrained_strength: lower(&a.undrained_strength, &b.undrained_strength),
        stiffness: lower(&a.stiffness, &b.stiffness),
        stiffness_upper: higher(&a.stiffness_upper, &b.stiffness_upper),
        poisson_ratio: higher(&a.poisson_ratio, &b.poisson_ratio),
        subgrade_at_2m: lower(&a.subgrade_at_2m, &b.subgrade_at_2m),
        subgrade_constant: lower(&a.subgrade_constant, &b.subgrade_constant),
        rock_strength: lower(&a.rock_strength, &b.rock_strength),
        bond_strength: lower(&a.bond_strength, &b.bond_strength),
        instead: a.instead.clone(),
    }
}

/// Where a layer can be by some reading, m deep.
struct Extent {
    layer: usize,
    from: f64,
    to: f64,
}

/// The undersides of the layers straight between `holes`, and where a layer
/// can be besides.
fn readings(holes: &[Hole], layers: usize) -> (Vec<f64>, Vec<Extent>) {
    let mut to = Vec::with_capacity(layers);
    for k in 0..layers {
        let known = holes.iter().filter(|h| matches!(h.to[k], Reach::At(_)));
        let depth = |h: &Hole| match h.to[k] {
            Reach::At(d) | Reach::Below(d) => d,
        };
        let above = to.last().copied().unwrap_or(0.0);
        to.push(if known.clone().next().is_none() {
            f64::INFINITY
        } else {
            // (One that ended before: as in the others, below its end.)
            let there = mean(known, depth);
            let all = mean(holes.iter(), |h| match h.to[k] {
                Reach::At(d) => d,
                Reach::Below(end) => end.max(there),
            });
            all.max(above)
        });
    }
    let top = |k: usize| k.checked_sub(1).map_or(0.0, |k: usize| to[k]);
    let thick = |k: &usize| to[*k] - top(*k) > NONE;
    let mut out = Vec::new();
    for (k, &under) in to.iter().enumerate() {
        let there = holes.iter().filter(|h| h.there[k]);
        let gone = holes.iter().any(|h| !h.there[k] && k < h.last);
        if there.clone().next().is_some() && gone {
            // It can end at once, or only at the next borehole.
            let full = (
                mean(there.clone(), |h| h.top(k)),
                mean(there, |h| match h.to[k] {
                    Reach::At(d) | Reach::Below(d) => d,
                }),
            );
            out.push(Extent {
                layer: k,
                from: full.0.min(top(k)),
                to: full.1.max(under),
            });
            let beside = [(0..k).rev().find(thick), (k + 1..layers).find(thick)];
            out.extend(beside.into_iter().flatten().map(|layer| Extent {
                layer,
                from: top(k),
                to: under,
            }));
        }
        if holes.iter().any(|h| h.last == k) && under.is_finite() {
            // A borehole ended in it: it can go on there, or the next one
            // can begin at once.
            out.push(Extent {
                layer: k,
                from: top(k),
                to: f64::INFINITY,
            });
            let at_once = mean(holes.iter(), |h| match h.to[k] {
                Reach::At(d) | Reach::Below(d) => d,
            });
            out.extend((k + 1..layers).find(thick).map(|layer| Extent {
                layer,
                from: at_once,
                to: under,
            }));
        }
    }
    (to, out)
}

impl GroundProfile {
    /// It at a structure of a line: its boreholes as that structure sees
    /// them.
    #[must_use]
    pub fn at_site(&self, site: Option<&Site>) -> Self {
        let mut out = self.clone();
        if !self.boreholes.is_empty() {
            out.stood = Some(self.stand(site));
        }
        out
    }

    fn stand(&self, site: Option<&Site>) -> Stood {
        let own: Option<Vec<_>> = self.boreholes.iter().map(|b| b.at).collect();
        if let Some(own) = own {
            return Stood::new(Ok(own), None);
        }
        let Some(site) = site else {
            return Stood::new(
                Err(
                    "its boreholes have coordinates, and where the structure stands is not known"
                        .into(),
                ),
                None,
            );
        };
        let at = (|| {
            self.same_system(site.crs.as_deref())?;
            let right = site
                .right_deg
                .ok_or("the line does not say which way the structure looks")?;
            let (sin, cos) = right.to_radians().sin_cos();
            (self.boreholes.iter())
                .map(|b| {
                    let p = b.position.ok_or("a borehole without its place")?;
                    let (east, north) = (p[0] - site.at[0], p[1] - site.at[1]);
                    Ok([east * cos + north * sin, north * cos - east * sin])
                })
                .collect()
        })();
        let known = self.boreholes.iter().all(|b| b.surface.is_some());
        Stood::new(at, known.then_some(site.at[2] + site.up))
    }

    /// It for who reads its layers by their number: every one of the file with
    /// its own values, as deep as in the structure's middle. One that is not
    /// reached there lies below the deepest borehole. Without boreholes: as
    /// it is.
    #[must_use]
    pub fn as_in_the_middle(&self) -> Self {
        let Ok((there, Some(_))) = self.under_of([0.0; 2]) else {
            return self.clone();
        };
        let ends = (self.boreholes.iter()).filter_map(|b| Some(b.layers.last()?.to.si()));
        let mut above = ends.fold(0.0, f64::max);
        let last = self.layers.len().saturating_sub(1);
        let mut layers = self.layers.clone();
        for (k, l) in layers.iter_mut().enumerate().take(last) {
            above = (there.layers.get(k).and_then(|l| l.to)).map_or(above, Length::si);
            l.to = Some(Length::from_si(above));
        }
        Self { layers, ..there }
    }

    /// The boreholes' places, right of the line and ahead of the structure's
    /// middle, m (none: not known, or there are none).
    pub fn boreholes_at(&self) -> Option<Vec<[f64; 2]>> {
        match &self.stood {
            Some(s) => s.at.clone().ok(),
            None => self.stand(None).at.ok(),
        }
        .filter(|a| !a.is_empty())
    }

    /// How high the surface lies straight between the boreholes, m, by the
    /// shares of a place; none: their heights are not given.
    fn straight(&self, shares: &[(usize, f64)]) -> Option<f64> {
        (shares.iter())
            .map(|(k, w)| Some(w * self.boreholes[*k].surface?.si()))
            .sum()
    }

    /// How much higher the surface straight between the boreholes lies at
    /// `at` than in the structure's middle, m.
    pub(crate) fn between_rises(&self, at: [f64; 2]) -> Option<f64> {
        let made;
        let stood = match &self.stood {
            Some(s) => s,
            None => {
                made = self.stand(None);
                &made
            }
        };
        let places = stood.at.as_ref().ok()?;
        let of = |p| self.straight(&shares(places, &stood.triangles, p).0);
        Some(of(at)? - of([0.0; 2])?)
    }

    /// The ground straight down at `at` between the boreholes, as one whose
    /// undersides and water go along with the surface, and how it was taken.
    /// Layers below one that goes on are left out. `rise`: how much higher the
    /// surface lies there than in the structure's middle, m (none: by the
    /// ground's slope).
    pub(crate) fn between(
        &self,
        at: [f64; 2],
        rise: Option<f64>,
    ) -> Result<(Self, Between), String> {
        let made;
        let stood = match &self.stood {
            Some(s) => s,
            None => {
                made = self.stand(None);
                &made
            }
        };
        let places = (stood.at.as_ref()).map_err(|e| {
            format!(
                "ground {}: {e}. Open the structure from its line, or give the boreholes' places \
                 by `at`, in metres from the structure's middle",
                self.id
            )
        })?;
        let (shares, beside) = shares(places, &stood.triangles, at);
        let holes: Vec<Hole> = (shares.iter())
            .map(|(k, w)| Hole::new(&self.boreholes[*k], *w, &self.layers))
            .collect();
        // How much higher the surface is than straight between them.
        let above = (|| {
            let there = self.straight(&shares)?;
            let middle =
                self.straight(&crate::boreholes::shares(places, &stood.triangles, [0.0; 2]).0)?;
            let rise = (rise.or_else(|| self.surface_at(at))).unwrap_or(there - middle);
            Some(stood.height.unwrap_or(middle) + rise - there)
        })()
        .unwrap_or(0.0);
        let mut out = Between {
            looked_to: holes.iter().map(|h| h.end).fold(f64::INFINITY, f64::min),
            shares,
            beside,
            above,
            taken: Vec::new(),
        };
        let mut column = self.clone();
        (column.boreholes, column.stood) = (Vec::new(), None);
        column.layers = self.weakest(&holes, above, &mut out.taken);
        column.water = self.water_between(&out.shares, above);
        Ok((column, out))
    }

    /// The layers from the surface down, at every depth the weakest that a
    /// reading of `holes` puts there: along with the surface, and at the
    /// heights they have in the boreholes (`above`: how much deeper that
    /// is, m).
    fn weakest(&self, holes: &[Hole], above: f64, taken: &mut Vec<String>) -> Vec<Layer> {
        let count = self.layers.len();
        let (straight, more) = readings(holes, count);
        let shifts = if above.abs() > NONE {
            vec![0.0, above]
        } else {
            vec![0.0]
        };
        let mut ends: Vec<f64> = (shifts.iter())
            .flat_map(|s| {
                (straight.iter().copied())
                    .chain(more.iter().flat_map(|e| [e.from, e.to]))
                    .map(move |d| d + s)
            })
            .filter(|d| d.is_finite() && *d > NONE)
            .collect();
        ends.sort_by(f64::total_cmp);
        ends.dedup_by(|a, b| *a - *b < NONE);
        ends.push(f64::INFINITY);
        let mut layers = self.layers.clone();
        let mut to: Vec<Option<f64>> = vec![None; count];
        // (Those that are no longer as the file has them.)
        let mut mixed = vec![false; count];
        let (mut top, mut now) = (0.0, 0);
        for end in ends {
            let at = if end.is_finite() {
                f64::midpoint(top, end)
            } else {
                top + 1.0
            };
            // (Above the surface of the boreholes: as at theirs.)
            let in_it = |s: f64| {
                let d = (at - s).max(0.0);
                straight.iter().position(|t| *t > d).unwrap_or(count - 1)
            };
            let first = in_it(0.0);
            let mut can = vec![first];
            for s in &shifts {
                let more = (more.iter())
                    .filter(|e| e.from + s <= at && at < e.to + s)
                    .map(|e| e.layer);
                for k in std::iter::once(in_it(*s)).chain(more) {
                    if !can.contains(&k) {
                        can.push(k);
                    }
                }
            }
            let of = |k: usize| &self.layers[k];
            let least = (can.iter().copied()).find(|a| can.iter().all(|b| weaker(of(*a), of(*b))));
            // (Upwards again in the list, or none the weaker of all: one
            // that has the worse of each value.)
            let k = least.unwrap_or(first).max(now);
            if least != Some(k) {
                let all = least.map_or(can.clone(), |k| vec![k]);
                layers[k] = all
                    .iter()
                    .fold(layers[k].clone(), |l, b| either(&l, of(*b)));
                mixed[k] = true;
            }
            let all = &mut layers[k].instead;
            let mut keep = |of: &Layer, to: f64| {
                all.retain(|i| i.name != of.name);
                all.push(Instead {
                    name: of.name.clone(),
                    to,
                    stiffness_upper: of.stiffness_upper.clone(),
                    poisson_ratio: of.poisson_ratio.clone(),
                });
            };
            // (Mixed with another it has the larger Poisson's ratio of both,
            // and is softer by it: as it is by itself it is kept too. Not one
            // of those here: down to here.)
            if mixed[k] {
                let here = can.contains(&k);
                keep(of(k), if here { end } else { top });
            }
            if end - top > 0.005 {
                // (Deeper with every step down the column.)
                for c in can.iter().filter(|c| **c != k) {
                    keep(of(*c), end);
                }
            }
            // (Said too where the weaker one is the one straight between, once
            // another counts for a stiff foot.)
            let stiffer = (can.iter()).any(|c| *c != k && of(*c).stiffness_upper.is_some());
            let other = least != Some(first) || k != first || stiffer;
            if can.len() > 1 && end - top > 0.005 && other {
                let names: Vec<&str> = can.iter().map(|k| of(*k).name.as_str()).collect();
                let which = match least.filter(|l| *l == k) {
                    Some(l) => format!("{}, the weakest", of(l).name),
                    None => "the worse of each value, none where only one of them has it".into(),
                };
                let mut text = format!("{} can be there, taken: {which}", names.join(" or "));
                if stiffer {
                    text += "; for a foot on stiff ground the stiffest of them";
                }
                if !taken.contains(&text) {
                    taken.push(text);
                }
            }
            (now, top) = (k, end);
            to[k] = Some(end);
        }
        let mut above = 0.0;
        for (l, to) in layers.iter_mut().zip(to) {
            above = to.unwrap_or(above);
            (l.slope, l.slope_direction) = (None, None);
            l.to = above.is_finite().then(|| Length::from_si(above));
        }
        layers.truncate(now + 1);
        layers
    }

    /// The water: straight between the levels found and the depths down to
    /// which none was, the higher one of both readings. Not said in one of
    /// them: not known.
    fn water_between(&self, shares: &[(usize, f64)], above: f64) -> Option<Water> {
        let floods = self.water.as_ref().is_some_and(|w| w.floods);
        let holes = || shares.iter().map(|(k, w)| (&self.boreholes[*k], w));
        let depth: Option<f64> = holes()
            .map(|(b, w)| Some(w * b.water.or(b.no_water_to)?.si()))
            .sum();
        let given = depth.map(|depth| Given {
            value: Length::from_si((depth + above.min(0.0)).max(0.0)),
            origin: holes().map(|(b, _)| b.origin.unwrap_or(self.origin)).max(),
            source: String::new(),
        });
        let found = holes().any(|(b, _)| b.water.is_some());
        (floods || given.is_some()).then(|| Water {
            depth: given.clone().filter(|_| found || floods),
            none_down_to: given.filter(|_| !found && !floods),
            slope: None,
            slope_direction: None,
            floods,
        })
    }

    /// Where a place between the boreholes is, in words.
    pub fn between_words(&self, b: &Between) -> String {
        let name = |k: usize| self.boreholes.get(k).map_or("", |b| b.name.as_str());
        let names: Vec<String> = (b.shares.iter())
            .map(|(k, w)| match b.shares.len() {
                1 => name(*k).to_owned(),
                _ => format!("{} ({:.0} %)", name(*k), 100.0 * w),
            })
            .collect();
        let all = names.join(", ");
        match (names.len(), b.beside > 0.0) {
            (1, false) => format!("at {all}"),
            (1, true) => format!("{:.1} m from {all}, carried on level", b.beside),
            (_, false) => format!("between {all}"),
            (_, true) => format!(
                "{:.1} m beside the line between {all}, carried on level",
                b.beside
            ),
        }
    }

    /// What of its boreholes cannot be.
    pub(crate) fn check_boreholes(&self, out: &mut Problems) {
        if self.boreholes.is_empty() {
            return;
        }
        let of = std::mem::take(&mut out.of);
        for (k, l) in self.layers.iter().enumerate() {
            out.of = self.layer_name(k);
            out.base = format!("layer.{k}");
            if self.layers[..k].iter().any(|b| b.name == l.name) {
                out.say(
                    "name",
                    "two layers of one name: the boreholes name theirs by it",
                );
            }
            for (key, there) in [
                ("to", l.to.is_some()),
                ("slope", l.slope.is_some()),
                ("slope_direction", l.slope_direction.is_some()),
            ] {
                if there {
                    out.say(key, "with boreholes the depths stand there, not here");
                }
            }
        }
        out.base.clear();
        out.of.clone_from(&of);
        if let Some(w) = &self.water
            && (w.depth.is_some() || w.none_down_to.is_some())
        {
            out.say("water", "with boreholes the water stands there, not here");
        }
        let names: Vec<&str> = self.layers.iter().map(|l| l.name.as_str()).collect();
        let first = &self.boreholes[0];
        for (k, b) in self.boreholes.iter().enumerate() {
            out.base = format!("borehole.{k}");
            out.of = format!("borehole {} of {of}", b.name);
            b.check(out, first, &names);
            let near = |c: &&Borehole| {
                let d = |a: Option<[f64; 2]>, b: Option<[f64; 2]>| {
                    a.zip(b)
                        .is_some_and(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01)
                };
                d(b.at, c.at) || d(b.position, c.position)
            };
            if let Some(c) = self.boreholes[..k].iter().find(near) {
                let key = if b.at.is_some() { "at" } else { "position" };
                out.say(key, format!("it stands where {} does", c.name));
            }
            if self.boreholes[..k].iter().any(|c| c.name == b.name) {
                out.say("name", "two boreholes of one name");
            }
        }
        out.base.clear();
        out.of = of;
    }
}

impl Borehole {
    fn check(&self, out: &mut Problems, first: &Self, names: &[&str]) {
        if self.name.trim().is_empty() {
            out.say("name", "a borehole without a name");
        }
        match (self.at, self.position) {
            (Some(_), Some(_)) | (None, None) => out.say_with(
                "at",
                &["position"],
                "its place takes either `at`, metres from the structure's middle, or `position`, \
                 coordinates",
            ),
            (at, _) if at.is_some() != first.at.is_some() => {
                let key = if at.is_some() { "at" } else { "position" };
                out.say(key, "all boreholes by `at`, or all by `position`");
            }
            (at, position) => {
                let finite =
                    |p: Option<[f64; 2]>| p.is_none_or(|p| p.iter().all(|v| v.is_finite()));
                if !finite(at) {
                    out.say("at", "it is not a number");
                }
                if !finite(position) {
                    out.say("position", "it is not a number");
                }
            }
        }
        if self.surface.is_some() != first.surface.is_some() {
            out.say(
                "surface",
                "the height of the surface at every borehole, or at none",
            );
        }
        if self.surface.is_some_and(|s| !s.si().is_finite()) {
            out.say("surface", "it is not a number");
        }
        if self.water.is_some() && self.no_water_to.is_some() {
            out.say_with("water", &["no_water_to"], "either water or no_water_to");
        }
        for (key, d) in [("water", self.water), ("no_water_to", self.no_water_to)] {
            if d.is_some_and(|d| !(d.si().is_finite() && d.si() >= 0.0)) {
                out.say(key, "the water's depth is below 0");
            }
        }
        if self.layers.is_empty() {
            out.say("layer", "no layer found in it");
        }
        let (mut top, mut before) = (0.0, None);
        for (j, f) in self.layers.iter().enumerate() {
            let key = |k: &str| format!("layer.{j}.{k}");
            let which = names.iter().position(|n| *n == f.name);
            match which {
                None => out.say(
                    &key("name"),
                    format!("no layer {:?}; the ground has {}", f.name, names.join(", ")),
                ),
                Some(k) if before.is_some_and(|b| b >= k) => out.say(
                    &key("name"),
                    format!(
                        "{} stands above {} in the ground's layers: one that comes again deeper \
                         is a layer of its own, with a name of its own",
                        f.name,
                        before.map_or("", |b| names[b])
                    ),
                ),
                Some(k) => before = Some(k),
            }
            let to = f.to.si();
            if to.is_finite() && to > top {
                top = to;
            } else {
                out.say(
                    &key("to"),
                    format!("{}: to {to} m is not below its top, {top} m", f.name),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loam, clay and gravel, the clay the weakest of them; `more`: the
    /// boreholes.
    fn ground(more: &str) -> Result<GroundProfile, String> {
        GroundProfile::parse(&format!(
            r#"
            format = "ohl-ground"
            version = 1
            id = "G-1"
            origin = "report"
            source = "Ground report (invented)"
            crs = "EPSG:2056"
            [[layer]]
            name = "Loam"
            weight = "18 kN/m3"
            friction_angle = "28 deg"
            [[layer]]
            name = "Clay"
            weight = "17 kN/m3"
            friction_angle = "22 deg"
            undrained_strength = "40 kPa"
            [[layer]]
            name = "Gravel"
            weight = "21 kN/m3"
            friction_angle = "36 deg"
            {more}"#
        ))
    }

    /// A borehole at `at` with its layers and more keys.
    fn hole(name: &str, at: [f64; 2], layers: &[(&str, f64)], more: &str) -> String {
        let layers: Vec<String> = (layers.iter())
            .map(|(n, to)| format!("{{ name = \"{n}\", to = \"{to} m\" }}"))
            .collect();
        format!(
            "\n[[borehole]]\nname = \"{name}\"\nat = [{:?}, {:?}]\nlayer = [{}]\n{more}\n",
            at[0],
            at[1],
            layers.join(", ")
        )
    }

    const ALL: [(&str, f64); 3] = [("Loam", 1.0), ("Clay", 3.0), ("Gravel", 9.0)];

    /// The undersides in m and the water.
    fn depths(g: &GroundProfile, at: [f64; 2]) -> (Vec<Option<f64>>, Option<f64>) {
        let u = g.under(at).unwrap();
        let round = |v: f64| (v * 1e6).round() / 1e6;
        (
            u.layers.iter().map(|l| Some(round(l.to?.si()))).collect(),
            (u.water).and_then(|w| Some(round(w.depth?.value.si()))),
        )
    }

    #[test]
    fn between_three_boreholes_a_plane_by_hand() {
        let g = ground(
            &[
                hole("A", [0.0, 0.0], &ALL, "water = \"2 m\""),
                hole(
                    "B",
                    [10.0, 0.0],
                    &[("Loam", 2.0), ("Clay", 5.0), ("Gravel", 8.0)],
                    "water = \"4 m\"",
                ),
                hole(
                    "C",
                    [0.0, 10.0],
                    &[("Loam", 1.0), ("Clay", 7.0), ("Gravel", 12.0)],
                    "no_water_to = \"6 m\"",
                ),
            ]
            .concat(),
        )
        .unwrap();
        // Shares 0.5, 0.2, 0.3: loam 0.5 + 0.4 + 0.3, clay 1.5 + 1 + 2.1,
        // water 1 + 0.8 + 1.8.
        assert_eq!(
            depths(&g, [2.0, 3.0]),
            (vec![Some(1.2), Some(4.6), None], Some(3.6))
        );
        let (_, b) = g.under_of([2.0, 3.0]).unwrap();
        let b = b.unwrap();
        assert!((b.beside, b.looked_to, b.above) == (0.0, 8.0, 0.0), "{b:?}");
        assert!(b.taken.is_empty(), "{b:?}");
        assert_eq!(g.between_words(&b), "between A (50 %), B (20 %), C (30 %)");
        // Outside: 5 m from the middle of B and C, theirs carried on level.
        let out = [5.0 + 5.0 / 2.0_f64.sqrt(), 5.0 + 5.0 / 2.0_f64.sqrt()];
        assert_eq!(
            depths(&g, out),
            (vec![Some(1.5), Some(6.0), None], Some(5.0))
        );
        let b = g.under_of(out).unwrap().1.unwrap();
        assert!((b.beside - 5.0).abs() < 1e-9);
        assert!(
            g.between_words(&b).contains("5.0 m beside the line"),
            "{b:?}"
        );
        assert!(g.lies_uneven());
    }

    #[test]
    fn one_borehole_is_carried_on_and_two_go_straight() {
        let one = ground(&hole("A", [3.0, 4.0], &ALL, "")).unwrap();
        assert_eq!(depths(&one, [0.0; 2]).0, [Some(1.0), Some(3.0), None]);
        let b = one.under_of([0.0; 2]).unwrap().1.unwrap();
        assert_eq!(one.between_words(&b), "5.0 m from A, carried on level");
        // The water is not said in it: not known, taken at the surface.
        assert!(one.under([0.0; 2]).unwrap().water.is_none());
        let deep = [("Loam", 2.0), ("Clay", 7.0), ("Gravel", 9.0)];
        let two = [
            hole("A", [0.0, -10.0], &ALL, ""),
            hole("B", [0.0, 30.0], &deep, ""),
        ];
        let two = ground(&two.concat()).unwrap();
        // A quarter of the way, 4 m beside: level across.
        assert_eq!(depths(&two, [4.0, 0.0]).0, [Some(1.25), Some(4.0), None]);
        assert!((two.under_of([4.0, 0.0]).unwrap().1.unwrap().beside - 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_weak_layer_that_ends_reaches_to_the_next_borehole() {
        let without = [("Loam", 2.0), ("Gravel", 9.0)];
        let g = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &without, ""),
        ];
        let g = ground(&g.concat()).unwrap();
        // In the middle the clay straight: 1.5 to 2.5 m; as thick as in A:
        // 1 to 3 m, and that is the weaker reading.
        assert_eq!(depths(&g, [5.0, 0.0]).0, [Some(1.0), Some(3.0), None]);
        let b = g.under_of([5.0, 0.0]).unwrap().1.unwrap();
        assert!(
            b.taken.iter().any(|t| t.contains("Clay, the weakest")),
            "{b:?}"
        );
        // At B itself there is none.
        assert_eq!(depths(&g, [10.0, 0.0]).0, [Some(2.0), Some(2.0), None]);
        // A strong one that ends does not count: gravel between clay.
        let strong = |text: &str| {
            text.replace("\"28 deg\"", "\"36 deg\"")
                .replace("\"18 kN/m3\"", "\"21 kN/m3\"")
        };
        let mut top = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &[("Clay", 3.0), ("Gravel", 9.0)], ""),
        ]
        .concat();
        top = strong(&ground(&top).map(|g| toml::to_string(&g).unwrap()).unwrap());
        let g = GroundProfile::parse(&top).unwrap();
        assert_eq!(depths(&g, [5.0, 0.0]).0, [Some(0.0), Some(3.0), None]);
    }

    #[test]
    fn a_borehole_that_ended_can_go_on_in_its_layer() {
        // B ended in clay at 2 m: the clay can go on there.
        let short = [("Loam", 1.0), ("Clay", 2.0)];
        let g = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &short, ""),
        ];
        let g = ground(&g.concat()).unwrap();
        assert_eq!(depths(&g, [5.0, 0.0]).0, [Some(1.0), None]);
        assert_eq!(depths(&g, [0.0, 0.0]).0, [Some(1.0), Some(3.0), None]);
        let b = g.under_of([5.0, 0.0]).unwrap().1.unwrap();
        assert!((b.looked_to - 2.0).abs() < 1e-12);
        // B ended in loam at 0.4 m: the clay can begin at once.
        let g = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &[("Loam", 0.4)], ""),
        ];
        let g = ground(&g.concat()).unwrap();
        assert_eq!(depths(&g, [5.0, 0.0]).0[0], Some(0.7));
    }

    /// The weaker layer is taken, and the highest stiffness of the one that is
    /// not is kept, as deep as that one can be: under B's end for good, beside
    /// a lens down to its underside. Where all agree nothing is.
    #[test]
    fn the_stiffness_of_a_layer_not_taken_is_kept() {
        let stiff = |mut g: GroundProfile| {
            for l in g.layers.iter_mut().filter(|l| l.name == "Gravel") {
                l.stiffness_upper = Some(Given {
                    value: ohl_core::units::Stress::from_si(180e6),
                    origin: Some(Origin::Report),
                    source: String::new(),
                });
            }
            g
        };
        let kept = |g: &GroundProfile, at: [f64; 2]| -> Vec<(String, String, f64)> {
            let layers = g.under(at).unwrap().layers;
            (layers.iter())
                .flat_map(|l| l.instead.iter().map(move |i| (l, i)))
                .filter(|(_, i)| i.stiffness_upper.is_some())
                .map(|(l, i)| (l.name.clone(), i.name.clone(), i.to))
                .collect()
        };
        let clay = |of: &str, to: f64| ("Clay".to_owned(), of.to_owned(), to);
        // B ended in clay at 2 m.
        let ended = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &[("Loam", 1.0), ("Clay", 2.0)], ""),
        ];
        let g = stiff(ground(&ended.concat()).unwrap());
        assert_eq!(kept(&g, [5.0, 0.0]), [clay("Gravel", f64::INFINITY)]);
        assert!(kept(&g, [0.0, 0.0]).is_empty());
        // None in B: clay from 1 to 3 m in the middle, gravel can be there.
        let ends = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &[("Loam", 2.0), ("Gravel", 9.0)], ""),
        ];
        let g = stiff(ground(&ends.concat()).unwrap());
        assert_eq!(kept(&g, [5.0, 0.0]), [clay("Gravel", 3.0)]);
        // In no file.
        let column = g.under([5.0, 0.0]).unwrap();
        assert!(!toml::to_string(&column).unwrap().contains("instead"));
    }

    /// Clay heavier than the gravel: neither is the weaker one, and the mean of
    /// both has the clay's Poisson's ratio with the gravel's highest stiffness.
    /// The gravel as it is by itself is kept, on whichever side of the
    /// straight line the mean is named after.
    #[test]
    fn of_two_mixed_each_keeps_its_own_poisson_ratio() {
        let holes = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &[("Loam", 2.0), ("Gravel", 9.0)], ""),
        ];
        let mut g = ground(&holes.concat()).unwrap();
        let values = [(18e3, 0.3, 20e6), (25e3, 0.4, 20e6), (20e3, 0.3, 180e6)];
        for (l, (weight, nu, upper)) in g.layers.iter_mut().zip(values) {
            l.weight = Some(Given::plain(crate::units::ForcePerVolume::new(weight)));
            l.poisson_ratio = Some(Given::plain(nu));
            l.stiffness_upper = Some(Given::plain(ohl_core::units::Stress::from_si(upper)));
        }
        let column = g.under([5.0, 0.0]).unwrap().layers;
        let (both, mut found) = (["Clay", "Gravel"], 0);
        for l in column
            .iter()
            .filter(|l| both.iter().all(|n| l.name.contains(n)))
        {
            let nu = |l: &Option<Given<f64>>| l.as_ref().unwrap().value;
            assert_eq!(nu(&l.poisson_ratio), 0.4);
            let own = l.instead.iter().find(|i| i.name == "Gravel").unwrap();
            let upper = own.stiffness_upper.as_ref().unwrap().value.si();
            assert_eq!((nu(&own.poisson_ratio), upper), (0.3, 180e6));
            found += 1;
        }
        assert!(found > 0, "{column:?}");
    }

    #[test]
    fn of_two_that_cannot_be_compared_the_worse_of_each_value() {
        let without = [("Loam", 1.0), ("Gravel", 9.0)];
        let g = [
            hole("A", [0.0, 0.0], &ALL, ""),
            hole("B", [10.0, 0.0], &without, ""),
        ];
        let mut g = ground(&g.concat()).unwrap();
        // Clay given only by its undrained strength.
        g.layers[1].friction_angle = None;
        let u = g.under([5.0, 0.0]).unwrap();
        let l = u.layers.iter().find(|l| l.name.contains(" or ")).unwrap();
        assert!(l.friction_angle.is_none() && l.undrained_strength.is_none());
        assert!((l.weight.as_ref().unwrap().value.si() - 17e3).abs() < 1e-6);
    }

    #[test]
    fn the_surface_and_the_heights_by_hand() {
        let same = [("Loam", 1.0), ("Clay", 3.0), ("Gravel", 9.0)];
        let holes = [
            hole("A", [-10.0, 0.0], &same, "surface = \"450 m\""),
            hole("B", [10.0, 0.0], &same, "surface = \"452 m\""),
        ]
        .concat();
        let g = ground(&holes).unwrap();
        // Straight between them: 0.1 m per m, 1 m at 10 m.
        assert!((g.surface_at([5.0, 0.0]).unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(depths(&g, [5.0, 0.0]).0, [Some(1.0), Some(3.0), None]);
        // A level surface given: 0.5 m lower there than straight between
        // them. The layers along with it, 1 and 3 m, or at their heights,
        // 0.5 and 2.5 m: clay from 0.5 to 3 m.
        let mut level = g.clone();
        level.slope = Some(Given::plain(ohl_core::units::Angle::from_si(0.0)));
        assert_eq!(depths(&level, [5.0, 0.0]).0, [Some(0.5), Some(3.0), None]);
        let b = level.under_of([5.0, 0.0]).unwrap().1.unwrap();
        assert!((b.above + 0.5).abs() < 1e-12);
        // 0.5 m higher at the other side: 1 and 3 m, or 1.5 and 3.5 m.
        assert_eq!(depths(&level, [-5.0, 0.0]).0, [Some(1.0), Some(3.5), None]);
    }

    #[test]
    fn coordinates_are_seen_from_the_structure() {
        let holes = hole("A", [0.0, 0.0], &ALL, "surface = \"455 m\"")
            .replace("at = [0.0, 0.0]", "position = [2600010.0, 1200020.0]");
        let g = ground(&holes).unwrap();
        let e = g.under([0.0; 2]).unwrap_err();
        assert!(e.contains("coordinates"), "{e}");
        assert!(g.boreholes_at().is_none());
        let mut site = Site {
            at: [2_600_000.0, 1_200_000.0, 456.0],
            crs: Some("EPSG:2056".into()),
            right_deg: Some(0.0),
            up: 0.0,
        };
        let at = g.at_site(Some(&site)).boreholes_at().unwrap();
        assert_eq!(at, [[10.0, 20.0]]);
        // The line ahead to the west, its right to the north.
        site.right_deg = Some(90.0);
        let stood = g.at_site(Some(&site));
        let at = stood.boreholes_at().unwrap()[0];
        assert!(
            (at[0] - 20.0).abs() < 1e-9 && (at[1] + 10.0).abs() < 1e-9,
            "{at:?}"
        );
        // The terrain 1 m higher than at the borehole: along with it 1 and
        // 3 m, at their heights 2 and 4 m.
        assert_eq!(depths(&stood, [0.0; 2]).0, [Some(1.0), Some(4.0), None]);
        site.crs = Some("EPSG:3857".into());
        let e = g.at_site(Some(&site)).under([0.0; 2]).unwrap_err();
        assert!(e.contains("EPSG:3857"), "{e}");
        let d = g.distance_to([2_600_000.0, 1_200_000.0, 0.0], Some("EPSG:2056"));
        assert!((d.unwrap() - 500.0_f64.sqrt()).abs() < 1e-6);
    }

    #[test]
    fn what_boreholes_cannot_be() {
        let says = |more: &str, what: &str| {
            let e = ground(more).unwrap_err();
            assert!(e.contains(what), "{e}");
        };
        says(
            &hole("A", [0.0; 2], &[("Peat", 1.0)], ""),
            "no layer \"Peat\"",
        );
        let turned = [("Clay", 1.0), ("Loam", 2.0)];
        says(&hole("A", [0.0; 2], &turned, ""), "a layer of its own");
        let up = [("Loam", 2.0), ("Clay", 1.0)];
        says(&hole("A", [0.0; 2], &up, ""), "not below its top");
        let two = |b: &str| hole("A", [0.0; 2], &ALL, "") + b;
        says(
            &two(&hole("B", [0.0; 2], &ALL, "")),
            "it stands where A does",
        );
        says(&two(&hole("A", [1.0; 2], &ALL, "")), "of one name");
        let high = hole("B", [1.0; 2], &ALL, "surface = \"450 m\"");
        says(&two(&high), "at every borehole, or at none");
        let place = hole("B", [1.0; 2], &ALL, "").replace("at =", "position =");
        says(&two(&place), "all boreholes by `at`, or all by `position`");
        let both = "water = \"1 m\"\nno_water_to = \"2 m\"";
        says(
            &hole("A", [0.0; 2], &ALL, both),
            "either water or no_water_to",
        );
        let text = hole("A", [0.0; 2], &ALL, "") + "[water]\ndepth = \"1 m\"";
        says(&text, "the water stands there");
    }

    #[test]
    fn triangles_cover_what_is_between_and_do_not_overlap() {
        // A square with one in it, and one far off.
        let at = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
            [4.0, 6.0],
        ];
        let t = triangles(&at);
        let sum: f64 = t
            .iter()
            .map(|t| area(at[t[0]], at[t[1]], at[t[2]]).abs())
            .sum();
        assert!((sum - 200.0).abs() < 1e-9, "{t:?}");
        // A bare square: four on one circle, two triangles.
        assert_eq!(triangles(&at[..4]).len(), 2);
        // On one line: none.
        assert!(triangles(&[[0.0, 0.0], [5.0, 0.0], [9.0, 0.0]]).is_empty());
        let (s, beside) = shares(&[[0.0, 0.0], [5.0, 0.0], [9.0, 0.0]], &[], [7.0, 2.0]);
        assert_eq!((s, beside), (vec![(1, 0.5), (2, 0.5)], 2.0));
    }
}
