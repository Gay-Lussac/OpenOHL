// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The surface taken from the line's terrain: along each strip, and what is
//! said of it. Nothing is put where the terrain ends: a strip ends there, and
//! a foot whose ground goes farther stays open.

use ohl_foundation_model::relief::{EVEN, Ends, Relief, Way};

use super::{Strip, Strips};

/// Two heights of a flown survey are off against each other by up to that, m.
const SURVEYED: f64 = 0.1;

/// Points of the terrain so many times farther apart than half of them leave
/// ground where nothing was measured, drawn straight across: said with its
/// place.
const BRIDGED: f64 = 3.0;

/// Beside the feet a way is looked along down the fall at a place every so many
/// points of the net, the fall taken over so many m to each side, where it is
/// steeper than that, rad.
const EVERY: usize = 3;
const FALLS_OVER: f64 = 4.0;
const LEVEL: f64 = 0.1;
/// For each foot so many of these, the lowest that lie so far apart, m, are
/// then searched like the ways through it.
pub(super) const MOST: usize = 4;
const APART: f64 = 5.0;
/// The first look at all of them takes as long as so many full searches along
/// one way. (Measured, 2026-12-26.)
pub(super) const GLANCES: f64 = 20.0;

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Strips<'_> {
    /// The surface along the strip of `foot` (none: through the structure's
    /// middle) from `from` the way `d`, whose foot stands `own` m along.
    pub(super) fn along(
        &self,
        relief: &Relief,
        foot: Option<usize>,
        from: [f64; 2],
        d: [f64; 2],
        own: f64,
    ) -> Result<Way, String> {
        let half = foot.map_or(0.0, |k| 0.5 * self.feet[k].wide(d));
        // (One height alone is no surface.)
        let under = |w: &Way| {
            let [first, last] = [w.line[0][0], w.line[w.line.len() - 1][0]];
            first < last && first <= own - half && last >= own + half
        };
        relief.along(from, d, own).filter(under).ok_or_else(|| {
            let which = foot.map_or("the structure's middle".to_owned(), |k| {
                format!("the foundation of foot {}", self.feet[k].id)
            });
            format!(
                "the line's terrain ends or has a hole under {which}, and the ground gives no \
                 surface of its own (page Ground layers, *The surface along its fall*: \
                 `surface`)"
            )
        })
    }

    /// How far a strip of a foot goes on past the edges of its foundation, m,
    /// and why no farther, on the side where that is nearer.
    fn goes_on(strip: &Strip) -> Option<(f64, Ends, f64)> {
        let own = &strip.on[strip.holds()?];
        let ends = strip.ends?;
        let back = (
            own.from - strip.reach[0],
            ends[0],
            strip.way + std::f64::consts::PI,
        );
        let on = (strip.reach[1] - own.to, ends[1], strip.way);
        Some(if back.0 < on.0 { back } else { on })
    }

    /// The strips of `foot` with [`Self::goes_on`], the nearest end.
    fn nearest_end(&self, foot: usize, of: impl Fn(Ends) -> bool) -> Option<(f64, f64)> {
        (self
            .all
            .iter()
            .filter(|s| s.foot == Some(foot) && s.aside.is_none()))
        .filter_map(Self::goes_on)
        .filter(|e| of(e.1))
        .map(|(far, _, way)| (far, way.to_degrees().rem_euclid(360.0)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Why what slides beside `foot` is not known: the terrain ends nearer to
    /// it than the ground it needs goes (none: it does not).
    pub fn terrain_ends(&self, foot: usize) -> Option<String> {
        let needs = self.feet[foot].needs;
        let (far, way) = self.nearest_end(foot, |_| true).filter(|e| e.0 < needs)?;
        Some(format!(
            "the line's terrain ends or has a hole {far:.0} m from its foundation, {way:.0}° from \
             the line ahead, and the ground it needs goes {needs:.0} m; what slides there is not \
             known, and nothing is taken in its place; a surface given with the ground can say it \
             (page Ground layers, *The surface along its fall*: `surface`)"
        ))
    }

    /// What is said of the terrain the surface is taken from; or that it was
    /// not.
    pub(super) fn of_the_terrain(&self) -> Vec<String> {
        let Some(r) = self.relief else {
            return (self.ground.relief.iter())
                .map(|_| {
                    "the surface is the one the ground's file gives (page Ground layers, *The \
                     surface along its fall*: `surface`), not the line's terrain"
                        .to_owned()
                })
                .collect();
        };
        let mut out = vec![format!(
            "the surface is the line's terrain, {:.0} m to each side of the structure: the \
                 ground's file gives none (page Ground layers, *The surface along its fall*: \
                 `surface`). It is taken straight between its bends, at most {EVEN} m beside the \
                 terrain",
            r.reach()
        )];
        out.extend(self.bridged(r));
        out.extend(self.steeper_below(r));
        for (k, f) in self.feet.iter().enumerate() {
            // (Farther than the ground it needs: with what holds always.)
            let near = self.nearest_end(k, |e| e == Ends::Gap);
            if let Some((far, way)) = near.filter(|n| n.0 < f.needs) {
                out.push(format!(
                    "NOT ON THE SAFE SIDE: the terrain has a hole or ends {far:.0} m from foot {}, \
                     {way:.0}° from the line ahead. Nothing is taken in its place, and no body \
                     that would reach it is looked at; one can slide there. Safe with a surface \
                     given that goes on (page Ground layers, *The surface along its fall*: \
                     `surface`)",
                    f.id
                ));
            }
        }
        out.extend(r.notes.iter().cloned());
        out
    }

    /// What is not on the safe side with every terrain, wherever the structure
    /// stands: nothing of it asks to look at one place.
    pub fn with_any_terrain(&self) -> Vec<String> {
        let Some(r) = self.relief else {
            return Vec::new();
        };
        let ends = (self.feet.iter().enumerate())
            .filter_map(|(k, f)| Some((self.nearest_end(k, |e| e == Ends::Gap)?, f)))
            .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        let ends = ends.map_or(String::new(), |((far, way), f)| {
            format!(
                ", nor past its end or a hole in it, the nearest {far:.0} m from foot {}, \
                 {way:.0}° from the line ahead",
                f.id
            )
        });
        vec![
            format!(
                "the line's terrain is known about every {:.1} m. A bank, a wall or a cut shorter \
                 than that is flatter in it than it is, or not in it at all, and so is ground \
                 under water, and the edges of every bank are rounded a little; F is then too \
                 high. Safe with the points of a surface measured there (page Ground layers, \
                 *Points, uphill first*: `points`)",
                r.known_every()
            ),
            format!(
                "the way a body slides on the line's terrain is not known beforehand. It is looked \
                 for every 15° all round, through each foot and the structure's middle, and beside \
                 the feet down the fall of the ground every {:.0} m: there coarsely, and the \
                 {MOST} lowest for each foot as finely as the others. At five places on real \
                 ground a search of all of them as finely found an F lower by up to 7 %; elsewhere \
                 it can be more. Safe with the points of a surface where a bank is (page Ground \
                 layers, *Points, uphill first*: `points`)",
                r.step() * EVERY as f64
            ),
            format!(
                "nothing is known farther than the {:.0} m of the line's terrain that are \
                 taken{ends}. Nothing is put there, no body that would reach it is looked at, and \
                 a bank there can work its way back. Safe with a surface given that goes as far \
                 (page Ground layers, *The surface along its fall*: `surface`)",
                r.reach()
            ),
        ]
    }

    /// Said where nothing was measured in the ground a foot needs.
    fn bridged(&self, r: &Relief) -> Option<String> {
        if !r.knows_bridged() {
            return Some(
                "NOT ON THE SAFE SIDE: where nothing was measured in the line's terrain is not \
                 known: the line's values were written by a program of before 2026-12-26. A \
                 building or water near a foot can hide a bank. Safe once the structure is opened \
                 from the line again"
                    .into(),
            );
        }
        let places: Vec<[f64; 2]> = self.feet.iter().map(|f| f.at).collect();
        let b = r.bridged(&places, self.far(), BRIDGED * r.known_every())?;
        let (foot, away, way) = b.near;
        let [here, most] = b.wide;
        let most = match most > here + 0.5 {
            true => format!(", at most over {most:.0} m,"),
            false => String::new(),
        };
        Some(format!(
            "NOT ON THE SAFE SIDE: {away:.0} m from the middle of foot {}, {:.0}° from the line \
             ahead, nothing was measured over {here:.0} m, and the terrain is drawn straight \
             across: a building, water, thick growth or a hole in the survey. In the ground the \
             feet need that is so{most} on {:.0} m². A bank there is not in it. Safe with the \
             points of a surface measured there (page Ground layers, *Points, uphill first*: \
             `points`)",
            self.feet[foot].id,
            way.to_degrees().rem_euclid(360.0),
            b.area
        ))
    }

    /// How far from the middle of a foot the ground goes that the feet need, m.
    fn far(&self) -> f64 {
        (self.feet.iter())
            .map(|f| f.needs + 0.5 * f.plan[0].max(f.plan[1]))
            .fold(0.0, f64::max)
    }

    /// A strip through each place beside the feet, in the ground they need,
    /// down the fall there: what slides across the ways through the feet. To be
    /// looked along coarsely; [`Self::through`] takes the lowest.
    pub fn beside_the_feet(&self) -> Result<Vec<Strip>, String> {
        let Some(r) = self.relief else {
            return Ok(Vec::new());
        };
        let feet: Vec<[f64; 2]> = self.feet.iter().map(|f| f.at).collect();
        let nearest = |at: [f64; 2]| {
            let far = |k: &usize| apart(feet[*k], at);
            (0..feet.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
        };
        // (One height alone is no surface.)
        let known = |at: [f64; 2], way: f64| {
            let (sin, cos) = way.sin_cos();
            [-0.5, 0.5]
                .iter()
                .any(|s| r.at([at[0] + s * sin, at[1] + s * cos]).is_some())
        };
        r.falls(&feet, self.far(), FALLS_OVER, EVERY)
            .into_iter()
            .filter(|(steep, at, way)| *steep > LEVEL && known(*at, *way))
            .map(|(_, at, way)| self.cut(nearest(at), way, 0, Some(at)))
            .collect()
    }

    /// Takes for each foot the ways of `found`, the lowest first, that come
    /// through ground it needs.
    pub fn through(&mut self, found: &[&Strip]) -> Result<(), String> {
        for k in 0..self.feet.len() {
            let f = &self.feet[k];
            let (from, far) = (f.at, f.needs + 0.5 * f.plan[0].max(f.plan[1]));
            let mut taken: Vec<[f64; 2]> = Vec::new();
            for s in found {
                let Some(at) = s.through.filter(|at| apart(*at, from) <= far) else {
                    continue;
                };
                if taken.len() == MOST {
                    break;
                }
                if taken.iter().all(|t| apart(*t, at) >= APART) {
                    self.all.push(self.cut(Some(k), s.way, 0, Some(at))?);
                    taken.push(at);
                }
            }
        }
        Ok(())
    }

    /// Said where the terrain falls steeper right below a foot than the slope
    /// the other methods take, by more than a survey is off by.
    fn steeper_below(&self, r: &Relief) -> Option<String> {
        let slope = self.ground.slope.as_ref()?.value.si();
        let (steepest, over) = (self.all.iter().filter(|s| s.aside.is_none()))
            .filter_map(|s| {
                let own = &s.on[s.holds()?];
                let foot = &self.feet[own.foot];
                let middle = 0.5 * (own.from + own.to);
                let end = own.to + foot.depth;
                // (Not of the section: its surface is evened by up to [`EVEN`].)
                let (sin, cos) = s.way.sin_cos();
                let height = |a: f64| r.at([s.from[0] + a * sin, s.from[1] + a * cos]);
                Some((
                    (height(middle)? - height(end)?) / (end - middle),
                    end - middle,
                ))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        let steepest = steepest.atan();
        (steepest > slope + (SURVEYED / over).atan()).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: right below a foot the line's terrain falls by {:.0}°, and \
                 the other methods take a slope of {:.0}°; safe with the steeper one as the \
                 ground's slope (page Ground layers, *Slope of the surface*: `slope`)",
                steepest.to_degrees(),
                slope.to_degrees()
            )
        })
    }
}
