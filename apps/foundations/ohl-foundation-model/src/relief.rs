// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The surface of the ground round a structure as the line's terrain has it:
//! heights at the points of a square net. Never in a ground's file; where the
//! file says a `surface` itself, that counts.
//!
//! Along a way through it the surface is taken straight between a few of its
//! points, no more than [`EVEN`] beside the net. Where the net has no height
//! the ground is not known: the way ends there, and nothing is put in its
//! place.

use std::sync::Arc;

use crate::boreholes::Site;
use crate::ground::{GroundProfile, height_on};

/// How far the straight pieces of a way lie from the net at most, m. (What a
/// flown survey is off by, and less than any body that matters for a
/// foundation is thick.)
pub const EVEN: f64 = 0.2;

/// Along a way the net is looked at so often per step of it.
const OFTEN: f64 = 2.0;

/// The surface round a structure.
#[derive(Debug, Clone, PartialEq)]
pub struct Relief {
    /// Between two points of the net, m.
    step: f64,
    /// So many steps from the structure's middle to each side.
    half: usize,
    /// cm, from the back row to the one ahead, in each from left to right;
    /// none: not known.
    heights: Arc<Vec<Option<i32>>>,
    /// That in the middle, cm.
    middle: i32,
    /// How far apart the points of the terrain itself lie, half of the ground
    /// having less, m.
    pub apart: f64,
    /// Where they lie so far apart that nothing was measured between: a row of
    /// the net, its first and its last such point, and how far apart, dm; none: not
    /// known.
    bridged: Option<Arc<Vec<[u32; 4]>>>,
    /// What applies to it here: how it goes with the ground's own heights.
    pub notes: Vec<String>,
}

/// Ground where nothing was measured, drawn straight across.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bridged {
    /// The nearest of it to one of the places asked for: which, how far, m, and
    /// the way there, rad clockwise from the line ahead.
    pub near: (usize, f64, f64),
    /// How far apart the points measured lie there, m, and at the most.
    pub wide: [f64; 2],
    /// How much ground that is, m².
    pub area: f64,
}

/// Why a way ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ends {
    /// As far as was handed over.
    Edge,
    /// The terrain has a hole there, or ends.
    Gap,
}

/// The surface along a way.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// How far along and how high above the surface in the structure's
    /// middle, m.
    pub line: Vec<[f64; 2]>,
    /// Why it goes no farther back, and no farther on.
    pub ends: [Ends; 2],
}

impl Relief {
    /// Of a net of `heights`; none: there is none in the middle, or not as
    /// many as the net has.
    pub fn new(
        step: f64,
        half: usize,
        apart: f64,
        heights: Arc<Vec<Option<i32>>>,
        bridged: Option<Arc<Vec<[u32; 4]>>>,
    ) -> Option<Self> {
        let whole = heights.len() == (2 * half + 1).pow(2) && half > 0 && step > 0.0;
        let middle = (*heights.get(heights.len() / 2).filter(|_| whole)?)?;
        Some(Self {
            step,
            half,
            heights,
            middle,
            apart,
            bridged,
            notes: Vec::new(),
        })
    }

    /// How far it goes to each side, m.
    pub fn reach(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let half = self.half as f64;
        half * self.step
    }

    /// Between two of its points, m.
    pub fn step(&self) -> f64 {
        self.step
    }

    /// How far apart the places known lie, m: those of the terrain, or of the
    /// net where that is coarser.
    pub fn known_every(&self) -> f64 {
        self.apart.max(self.step * 2.0_f64.sqrt())
    }

    /// Whether it is known where nothing was measured.
    pub fn knows_bridged(&self) -> bool {
        self.bridged.is_some()
    }

    /// The ground within `far` m of one of `places` where nothing was measured
    /// over more than `over` m; none: there is none.
    pub fn bridged(&self, places: &[[f64; 2]], far: f64, over: f64) -> Option<Bridged> {
        let mut out: Option<Bridged> = None;
        #[allow(clippy::cast_precision_loss)]
        let of = |k: u32| (f64::from(k) - self.half as f64) * self.step;
        for &[row, first, last, dm] in self.bridged.iter().flat_map(|b| b.iter()) {
            let wide = f64::from(dm) / 10.0;
            if wide <= over {
                continue;
            }
            for i in first..=last {
                let near = (places.iter().enumerate())
                    .map(|(k, p)| {
                        let [x, y] = [of(i) - p[0], of(row) - p[1]];
                        (k, x.hypot(y), x.atan2(y))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                let Some(near) = near.filter(|n| n.1 <= far) else {
                    continue;
                };
                let o = out.get_or_insert(Bridged {
                    near,
                    wide: [wide; 2],
                    area: 0.0,
                });
                if near.1 < o.near.1 {
                    (o.near, o.wide[0]) = (near, wide);
                }
                o.wide[1] = o.wide[1].max(wide);
                o.area += self.step * self.step;
            }
        }
        out
    }

    /// Whether it is level all over, to [`EVEN`].
    pub fn is_level(&self) -> bool {
        let known = || self.heights.iter().flatten().copied();
        let [low, high] = [known().min(), known().max()].map(|h| h.unwrap_or(self.middle));
        f64::from(high - low) / 100.0 <= EVEN
    }

    /// In the net, from its corner, in steps: right and ahead.
    fn place(&self, at: [f64; 2]) -> [f64; 2] {
        at.map(|v| (v + self.reach()) / self.step)
    }

    /// Whether the net goes as far as `at`.
    fn has(&self, at: [f64; 2]) -> bool {
        let most = self.reach() + 1e-9;
        at.iter().all(|v| v.abs() <= most)
    }

    /// How high the surface lies at `at` (right of the structure's middle and
    /// ahead, m) above the one in the middle, m; none: not known.
    pub fn at(&self, at: [f64; 2]) -> Option<f64> {
        if !self.has(at) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cell = |v: f64| (v.max(0.0) as usize).min(2 * self.half - 1);
        let p = self.place(at);
        let [i, j] = p.map(cell);
        #[allow(clippy::cast_precision_loss)]
        let [u, v] = [p[0] - i as f64, p[1] - j as f64].map(|t| t.clamp(0.0, 1.0));
        let side = 2 * self.half + 1;
        let mut out = 0.0;
        for (di, dj, share) in [
            (0, 0, (1.0 - u) * (1.0 - v)),
            (1, 0, u * (1.0 - v)),
            (0, 1, (1.0 - u) * v),
            (1, 1, u * v),
        ] {
            if share > 1e-9 {
                let cm = self.heights[(j + dj) * side + i + di]?;
                out += share * f64::from(cm - self.middle) / 100.0;
            }
        }
        Some(out)
    }

    /// The surface along the way `d` (right, ahead; 1 m long) from `from`, as
    /// far back and on from `begin` m along it as it is known; none: it is not
    /// known at `begin`.
    pub fn along(&self, from: [f64; 2], d: [f64; 2], begin: f64) -> Option<Way> {
        let place = |s: f64| [from[0] + s * d[0], from[1] + s * d[1]];
        let first = [begin, self.at(place(begin))?];
        let by = self.step / OFTEN;
        let go = |side: f64| {
            let mut out: Vec<[f64; 2]> = Vec::new();
            let mut k = 0.0;
            loop {
                k += 1.0;
                let s = begin + side * k * by;
                match self.at(place(s)) {
                    Some(z) => out.push([s, z]),
                    None if self.has(place(s)) => return (out, Ends::Gap),
                    None => return (out, Ends::Edge),
                }
            }
        };
        let (mut line, back) = go(-1.0);
        line.reverse();
        line.push(first);
        let (on, ahead) = go(1.0);
        line.extend(on);
        Some(Way {
            line: straight(&line),
            ends: [back, ahead],
        })
    }

    /// How the ground falls at each `every`th point of the net within `far` m of one of
    /// `places`, over `over` m to each side: how steep, rad, the place, and the
    /// way it falls to, clockwise from the line ahead. Not where a height is
    /// missing for it.
    pub fn falls(
        &self,
        places: &[[f64; 2]],
        far: f64,
        over: f64,
        every: usize,
    ) -> Vec<(f64, [f64; 2], f64)> {
        let mut out = Vec::new();
        #[allow(clippy::cast_precision_loss)]
        let of = |k: usize| (k as f64 - self.half as f64) * self.step;
        for j in (0..=2 * self.half).step_by(every) {
            for i in (0..=2 * self.half).step_by(every) {
                let at = [of(i), of(j)];
                let near = |p: &[f64; 2]| (p[0] - at[0]).hypot(p[1] - at[1]) <= far;
                if !places.iter().any(near) {
                    continue;
                }
                let rise = |d: [f64; 2]| {
                    let there = |s: f64| self.at([at[0] + s * d[0], at[1] + s * d[1]]);
                    Some((there(over)? - there(-over)?) / (2.0 * over))
                };
                if let (Some(right), Some(ahead)) = (rise([1.0, 0.0]), rise([0.0, 1.0])) {
                    let steep = right.hypot(ahead).atan();
                    out.push((steep, at, (-right).atan2(-ahead)));
                }
            }
        }
        out
    }
}

/// The heights of the ground and those of the terrain may differ by that much,
/// m, before it is said: surveys of two kinds do.
const APART: f64 = 0.5;

impl GroundProfile {
    /// It on `relief`, the line's terrain round the structure at `site`, with
    /// what is said where the heights it gives itself are others.
    #[must_use]
    pub fn on_relief(&self, mut relief: Relief, site: &Site) -> Self {
        relief.notes = self.heights_beside(&relief, site);
        Self {
            relief: Some(relief),
            ..self.clone()
        }
    }

    fn heights_beside(&self, relief: &Relief, site: &Site) -> Vec<String> {
        let middle = site.at[2] + site.up;
        let more = |d: f64| {
            format!(
                "{:.1} m {}",
                d.abs(),
                if d < 0.0 { "lower" } else { "higher" }
            )
        };
        let other = |what: String, above: f64| {
            format!(
                "NOT ON THE SAFE SIDE: {what} is given {} than the line's terrain there: heights \
                 of two systems, or the ground was filled or dug since. Its layers can lie \
                 otherwise below the terrain. Safe once the two agree",
                more(above)
            )
        };
        let mut out = Vec::new();
        for (b, at) in (self.boreholes.iter()).zip(self.boreholes_at().unwrap_or_default()) {
            if let (Some(z), Some(there)) = (b.surface, relief.at(at)) {
                let above = z.si() - middle - there;
                if above.abs() > APART {
                    out.push(other(format!("the surface at borehole {}", b.name), above));
                }
            }
        }
        // (Without boreholes: where the ground was taken.)
        if let Some([east, north, z]) = self.position.filter(|_| self.boreholes.is_empty())
            && self.same_system(site.crs.as_deref()).is_ok()
        {
            let from = [east - site.at[0], north - site.at[1]];
            let there = site.right_deg.and_then(|right| {
                let (sin, cos) = right.to_radians().sin_cos();
                relief.at([from[0] * cos + from[1] * sin, from[1] * cos - from[0] * sin])
            });
            let above = z - middle;
            if let Some(there) = there.filter(|there| (above - there).abs() > APART) {
                out.push(other(
                    "the place the ground was taken at".into(),
                    above - there,
                ));
            }
            if above.abs() > APART {
                out.push(format!(
                    "NOT ON THE SAFE SIDE: the ground was taken {:.0} m away, where it lies {} \
                     than at the structure. Its layers are taken as deep below the terrain here \
                     as they are there, not at the heights they have there: a weak one can lie \
                     nearer to the surface. Safe with a borehole at the structure, or with \
                     boreholes that give the height of their `surface`",
                    from[0].hypot(from[1]),
                    more(above)
                ));
            }
        }
        out
    }
}

/// `line` with as few of its points as leave none more than [`EVEN`] beside
/// the straight pieces between them (Douglas and Peucker).
fn straight(line: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut keep = vec![false; line.len()];
    let last = line.len() - 1;
    (keep[0], keep[last]) = (true, true);
    let mut open = vec![(0, last)];
    while let Some((a, b)) = open.pop() {
        let ends = [line[a], line[b]];
        let off = |k: &usize| (line[*k][1] - height_on(&ends, line[*k][0])).abs();
        let Some(k) = (a + 1..b).max_by(|p, q| off(p).total_cmp(&off(q))) else {
            continue;
        };
        if off(&k) > EVEN {
            keep[k] = true;
            open.extend([(a, k), (k, b)]);
        }
    }
    (line.iter().zip(keep))
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relief(of: impl Fn(f64, f64) -> Option<f64>) -> Option<Relief> {
        let heights = (-40..=40).flat_map(|y| (-40..=40).map(move |x| (x, y)));
        #[allow(clippy::cast_possible_truncation)]
        let cm = heights.map(|(x, y)| of(f64::from(x), f64::from(y)).map(|z| (z * 100.0) as i32));
        Relief::new(1.0, 40, 2.0, Arc::new(cm.collect()), Some(Arc::default()))
    }

    /// Of what was not measured the nearest is found, and how much lies within
    /// the ground asked for.
    #[test]
    fn what_was_not_measured() {
        // 10 m to 14 m right in the row of the middle, 6 m wide; 20 m to 21 m
        // ahead of it, 9 m wide; at the net's corner, 45 m.
        let bridged = vec![
            [40, 50, 54, 60],
            [60, 40, 40, 90],
            [61, 40, 40, 90],
            [80, 80, 80, 450],
        ];
        let r = Relief {
            bridged: Some(Arc::new(bridged)),
            ..relief(|_, _| Some(0.0)).unwrap()
        };
        let feet = [[-3.0, 0.0], [3.0, 0.0]];
        let b = r.bridged(&feet, 30.0, 5.0).unwrap();
        assert_eq!(
            (b.near.0, b.near.1, b.wide, b.area),
            (1, 7.0, [6.0, 9.0], 7.0)
        );
        assert!((b.near.2.to_degrees() - 90.0).abs() < 1e-9);
        // The narrow one passed over: the other, straight ahead of the middle.
        let b = r.bridged(&feet, 30.0, 8.0).unwrap();
        assert_eq!((b.wide, b.area), ([9.0; 2], 2.0));
        assert_eq!(r.bridged(&feet, 6.0, 5.0), None);
    }

    /// Level up to 10 m ahead, then a bank 5 m high and 5 m long, level below:
    /// along a way slanting to it the same bank, longer.
    #[test]
    fn a_way_through_a_bank() {
        let bank = |_: f64, y: f64| Some(100.0 - (y - 10.0).clamp(0.0, 5.0));
        let r = relief(bank).unwrap();
        assert!((r.at([3.0, 12.5]).unwrap() + 2.5).abs() < 1e-9);
        assert_eq!(r.at([0.0, 40.5]), None);
        let ahead = r.along([7.0, 0.0], [0.0, 1.0], 0.0).unwrap();
        assert_eq!(ahead.ends, [Ends::Edge; 2]);
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.3;
        let want = [[-40.0, 0.0], [10.0, 0.0], [15.0, -5.0], [40.0, -5.0]];
        assert_eq!(ahead.line.len(), 4, "{:?}", ahead.line);
        assert!((ahead.line.iter().zip(want)).all(|(a, b)| near(*a, b)));
        let half = 0.5_f64.sqrt();
        let slant = r.along([0.0, 0.0], [half, half], 0.0).unwrap();
        for (s, z) in [(14.0, 0.0), (17.68, -2.5), (21.3, -5.0)] {
            let there = height_on(&slant.line, s);
            assert!((there - z).abs() <= EVEN + 0.06, "{s}: {there}");
        }
        // The steepest place is the bank, and it falls ahead.
        let falls = |from: [f64; 2], far: f64, every: usize| {
            let all = r.falls(&[from], far, 2.0, every);
            (
                all.len(),
                all.into_iter()
                    .reduce(|a, b| if b.0 > a.0 { b } else { a })
                    .unwrap(),
            )
        };
        let (all, (steep, at, way)) = falls([0.0; 2], 30.0, 1);
        assert!(all > 9 * falls([0.0; 2], 30.0, 3).0 - 200);
        assert!((steep.to_degrees() - 45.0).abs() < 0.1, "{steep}");
        assert!((at[1] - 12.5).abs() < 1.0 && way.abs() < 1e-6);
        assert!(falls([0.0, -20.0], 25.0, 1).1.0 < 1e-6);
    }

    /// It ends at a hole and says so; with none in the middle there is no
    /// surface at all.
    #[test]
    fn a_hole_ends_the_way() {
        let hole = |x: f64, y: f64| (!(8.0..=9.0).contains(&x) || y < 0.0).then_some(-0.1 * x);
        let r = relief(hole).unwrap();
        let right = r.along([0.0, 2.0], [1.0, 0.0], 0.0).unwrap();
        assert_eq!(right.ends, [Ends::Edge, Ends::Gap]);
        assert!((right.line.last().unwrap()[0] - 7.0).abs() < 1e-9);
        assert_eq!(r.along([0.0, 2.0], [1.0, 0.0], 8.0), None);
        assert!(relief(|x, _| (x < -1.0).then_some(0.0)).is_none());
    }
}
