// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The surface taken from the line's terrain: along each strip, and what is
//! said of it. Nothing is put where the terrain ends: a strip ends there, and
//! a foot whose ground goes farther stays open.

use ohl_foundation_model::relief::{EVEN, Ends, Relief, Way};

use super::{STEP, Strip, Strips};

/// Over so many metres the steepness of the ground is compared, half of it to
/// each side ([`Relief::steepest`]).
const HALF_OVER: f64 = 2.0;
/// Ground steeper by more than that than any strip met is said, rad.
const STEEPER: f64 = 0.087;

/// Points of the terrain farther apart than that, m, and three times as far as
/// the rest, leave a hole that is drawn straight across: said with its place.
const BRIDGED: f64 = 5.0;

/// "3.0 m right and 12.0 m behind".
fn place([right, ahead]: [f64; 2]) -> String {
    let side = |v: f64, [on, back]: [&str; 2]| {
        format!("{:.0} m {}", v.abs(), if v < 0.0 { back } else { on })
    };
    format!(
        "{} and {} of the structure's middle",
        side(right, ["right", "left"]),
        side(ahead, ["ahead", "behind"])
    )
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
        let under =
            |w: &Way| w.line[0][0] <= own - half && w.line[w.line.len() - 1][0] >= own + half;
        relief.along(from, d, own).filter(under).ok_or_else(|| {
            let which = foot.map_or("the structure's middle".to_owned(), |k| {
                format!("the foundation of foot {}", self.feet[k].id)
            });
            format!(
                "the line's terrain ends or has a hole under {which}, and the ground gives no \
                 `surface`"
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
        (self.all.iter().filter(|s| s.foot == Some(foot)))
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
             known, and nothing is taken in its place; the ground's `surface` can give it"
        ))
    }

    /// What is said of the terrain the surface is taken from; or that it was
    /// not.
    pub(super) fn of_the_terrain(&self) -> Vec<String> {
        let Some(r) = self.relief else {
            return (self.ground.relief.iter())
                .map(|_| {
                    "the surface is the one the ground's file gives (`surface`), not the line's \
                     terrain"
                        .to_owned()
                })
                .collect();
        };
        let [apart, widest] = r.known_every();
        let needs = self.feet.iter().map(|f| f.needs).fold(0.0, f64::max);
        let mut out = vec![
            format!(
                "the surface is the line's terrain, {:.0} m to each side of the structure: the \
                 ground's file gives no `surface`. It is taken straight between its bends, at most \
                 {EVEN} m beside the terrain",
                r.reach()
            ),
            format!(
                "NOT ON THE SAFE SIDE: the terrain is known about every {apart:.1} m, at its \
                 widest every {widest:.1} m. A bank, a wall or a cut shorter than that is flatter \
                 in it than it is, or not in it at all, and so is ground under water, and the \
                 edges of every bank are rounded a little; F is then too high. Safe with the `points` of a `surface` measured there"
            ),
            format!(
                "NOT ON THE SAFE SIDE: the way a body slides is not known beforehand, so it is \
                 looked for every 15° all round, through each foot and the structure's middle. A \
                 long bank between two of these ways is met less than 1 % flatter than it is. A \
                 short one, or one that runs towards the foot, can be missed: {needs:.0} m from a \
                 foot the ways lie {:.0} m apart. Safe with the `points` of a `surface` through it",
                needs * STEP
            ),
        ];
        if let Some(at) = r
            .widest_at
            .filter(|_| widest > BRIDGED && widest > 3.0 * apart)
        {
            out.push(format!(
                "NOT ON THE SAFE SIDE: round {}, nothing was measured over {widest:.0} m, and the \
                 terrain is drawn straight across: a building, water or a hole in the survey. A \
                 bank there is not in it. Safe with the `points` of a `surface` measured there",
                place(at)
            ));
        }
        out.extend(self.steeper_missed(r));
        out.extend(self.steeper_below());
        for (k, f) in self.feet.iter().enumerate() {
            if let Some((far, way)) = self.nearest_end(k, |e| e == Ends::Gap) {
                out.push(format!(
                    "NOT ON THE SAFE SIDE: the terrain has a hole or ends {far:.0} m from foot {}, \
                     {way:.0}° from the line ahead. Nothing is taken in its place, and no body \
                     that would reach it is looked at; one can slide there. Safe with a `surface` \
                     that goes on",
                    f.id
                ));
            }
        }
        out.push(
            "NOT ON THE SAFE SIDE: what lies farther than the terrain taken is not known, and a \
             bank there can work its way back. Safe with a `surface` that goes as far"
                .to_owned(),
        );
        out.extend(r.notes.iter().cloned());
        out
    }

    /// Said where the ground a foot needs is steeper somewhere than any strip
    /// met it.
    fn steeper_missed(&self, r: &Relief) -> Option<String> {
        let places: Vec<[f64; 2]> = self.feet.iter().map(|f| f.at).collect();
        let far = (self.feet.iter())
            .map(|f| f.needs + 0.5 * f.plan[0].max(f.plan[1]))
            .fold(0.0, f64::max);
        let (steep, at, falls) = r.steepest(&places, far)?;
        let met = (self.all.iter())
            .filter_map(|s| {
                let foot = &self.feet[s.foot?];
                let d: [f64; 2] = s.way.sin_cos().into();
                let own = foot.at[0] * d[0] + foot.at[1] * d[1];
                let height = |a: f64| r.at([s.from[0] + a * d[0], s.from[1] + a * d[1]]);
                let mut most = 0.0_f64;
                let mut a = own - far;
                while a <= own + far {
                    if let (Some(up), Some(low)) = (height(a - HALF_OVER), height(a + HALF_OVER)) {
                        most = most.max((up - low) / (2.0 * HALF_OVER));
                    }
                    a += 0.5;
                }
                Some(most.atan())
            })
            .fold(0.0, f64::max);
        (steep > met + STEEPER).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: {}, the ground falls by {:.0}° towards {:.0}° from the line \
                 ahead, and the strips looked at met {:.0}° at most: what slides there is missed. \
                 Safe with the `points` of a `surface` through that place",
                place(at),
                steep.to_degrees(),
                falls.to_degrees().rem_euclid(360.0),
                met.to_degrees()
            )
        })
    }

    /// Said where the terrain falls steeper right below a foot than the slope
    /// the other methods take.
    fn steeper_below(&self) -> Option<String> {
        let slope = self.ground.slope.as_ref()?.value.si();
        let steepest = (self.all.iter())
            .filter_map(|s| {
                let own = &s.on[s.holds()?];
                let foot = &self.feet[own.foot];
                let middle = 0.5 * (own.from + own.to);
                let end = own.to + foot.depth;
                let height = |a: f64| s.sections[0].surface(a);
                Some((height(middle) - height(end)) / (end - middle))
            })
            .fold(0.0, f64::max)
            .atan();
        (steepest > slope + 0.01).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: right below a foot the line's terrain falls by {:.0}°, and \
                 the other methods take a slope of {:.0}°; safe with the steeper one as the \
                 ground's `slope`",
                steepest.to_degrees(),
                slope.to_degrees()
            )
        })
    }
}
