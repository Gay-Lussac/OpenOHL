// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The strips the ground is cut into, with their layers and what stands on
//! them.
//!
//! One strip per foot and direction, as wide as its foundation. The feet
//! beside it count with the share that stands on it. A wider strip under a
//! group of feet is not looked at: forces and moments of the equilibrium go
//! with the loads in proportion, so it is a mix of the narrow ones, and one of
//! these is as bad (a test shows it).

mod terrain;

use std::f64::consts::PI;

use ohl_core::units::{Angle, Stress};
use ohl_foundation_model::ground::{GroundProfile, Plane, height_on};
use ohl_foundation_model::loads::{CaseLoads, FootLoad, SupportLoads};
use ohl_foundation_model::relief::{Ends, Relief};

use super::once::Once;
use super::section::{Section, Soil, Stands, Station};
use super::{Task, Under, pushes};
use crate::Input;
use crate::site::Site;

/// Between two directions looked at.
const STEP: f64 = PI / 12.0;
/// So many of them round.
const ROUND: i32 = 24;
/// Deeper than any body goes, m: where nothing is known to be.
const NOWHERE: f64 = 1e6;
/// So many on each side of the fall: 75°.
const BESIDE: i32 = 5;

/// The surface a slope is looked at with: that of the ground's file, else the
/// line's terrain.
pub(super) fn relief(ground: &GroundProfile) -> Option<&Relief> {
    ground.relief.as_ref().filter(|_| ground.surface.is_none())
}

/// A layer as it is cut.
pub(super) struct Layer {
    /// For the results.
    pub name: String,
    /// The ground at the top that is not counted on: it weighs, and holds
    /// nothing.
    pub top: bool,
}

/// What stands on a strip.
#[derive(Debug, Clone, Copy)]
pub(super) struct On {
    /// Which foot.
    pub foot: usize,
    /// Its share on the strip.
    share: f64,
    /// Its edges along the way, and the height of its underside, m.
    pub from: f64,
    pub to: f64,
    pub base: f64,
}

/// One upright strip.
pub(super) struct Strip {
    /// The foot it is of (none: the slope by itself).
    pub foot: Option<usize>,
    /// The way bodies slide in it, clockwise from the line ahead, rad.
    pub way: f64,
    /// Its number of [`STEP`]s from the fall.
    turned: i32,
    /// It passes beside its foot: how far to the right of it, looking the way
    /// bodies slide, m. Only what slides by itself is looked for in it.
    pub aside: Option<f64>,
    /// The place it was put through, then.
    through: Option<[f64; 2]>,
    /// Where places along it are counted from, right and ahead, m.
    pub from: [f64; 2],
    /// m.
    pub width: f64,
    /// How far is looked, uphill and downhill, m.
    pub reach: [f64; 2],
    /// With the drained and the undrained strengths.
    pub sections: [Section; 2],
    pub on: Vec<On>,
    /// Where the surface is steeper than on both sides.
    pub banks: Vec<Bank>,
    /// Along the line's terrain: why it ends uphill and downhill. Beyond
    /// [`Self::reach`] nothing is known then.
    pub ends: Option<[Ends; 2]>,
}

/// A stretch of the surface steeper than what lies beside it.
pub(super) struct Bank {
    /// Its upper and its lower end, m along.
    pub at: [f64; 2],
    /// How far round it is looked, m along: four times its height beyond.
    pub reach: [f64; 2],
}

/// Which stretches of the surface along `line` fall steeper than those beside
/// them.
pub(super) fn steepest(line: &[[f64; 2]]) -> impl Iterator<Item = usize> + use<> {
    let falls: Vec<f64> = (line.windows(2))
        .map(|w| (w[0][1] - w[1][1]) / (w[1][0] - w[0][0]).max(1e-9))
        .collect();
    (0..falls.len()).filter(move |&k| {
        let beside = |k: Option<usize>| k.and_then(|k| falls.get(k)).copied().unwrap_or(0.0);
        falls[k] > beside(k.checked_sub(1)).max(beside(Some(k + 1))).max(0.0) + 1e-6
    })
}

/// How many banks along the surface `line` are searched by themselves.
pub(super) fn banks_in(line: &[[f64; 2]]) -> usize {
    let long = |a: [f64; 2], b: [f64; 2]| b[0] - a[0] + 8.0 * (a[1] - b[1]);
    let whole = (line.first().zip(line.last())).map_or(0.0, |(a, b)| b[0] - a[0]);
    steepest(line)
        .filter(|&k| long(line[k], line[k + 1]) < 0.5 * whole)
        .count()
}

/// How many ways through the structure's middle are looked at on a terrain,
/// and the banks along all of them.
pub(super) fn banks_round(r: &Relief) -> (usize, usize) {
    let along = |k: i32| {
        let d = (f64::from(k) * STEP).sin_cos();
        r.along([0.0; 2], d.into(), 0.0)
    };
    // (Back along one way is the next one half round, its banks others.)
    let banks = (0..ROUND)
        .filter_map(along)
        .map(|w| banks_in(&w.line))
        .sum();
    (ROUND.unsigned_abs() as usize, banks)
}

/// What is looked along beside so many `feet` on a terrain, in searches along
/// one way: the first look at all of it, and those taken.
pub(super) fn across(feet: usize) -> f64 {
    terrain::GLANCES + (feet * terrain::MOST) as f64
}

/// The banks in the surface with this `height`, whose bends lie at `kinks`;
/// not those the steps of a grid over all of `reach` find.
fn banks(height: &dyn Fn(f64) -> f64, kinks: &[f64], reach: [f64; 2]) -> Vec<Bank> {
    let mut line: Vec<[f64; 2]> = kinks.iter().map(|&s| [s, height(s)]).collect();
    line.sort_by(|a, b| a[0].total_cmp(&b[0]));
    steepest(&line)
        .map(|k| {
            let [[from, high], [to, low]] = [line[k], line[k + 1]];
            let far = 4.0 * (high - low);
            Bank {
                at: [from, to],
                reach: [from - far, to + far],
            }
        })
        .filter(|b| b.reach[1] - b.reach[0] < 0.5 * (reach[1] - reach[0]))
        .collect()
}

/// What a foot's foundation puts on the ground.
pub(super) struct Foot {
    id: String,
    /// Right and ahead of the structure's middle, m.
    at: [f64; 2],
    plan: [f64; 2],
    round: bool,
    /// Its underside below the surface, m.
    depth: f64,
    /// And below the foot, where its loads act, m.
    arm: f64,
    /// Its weight more than that of the ground in its place, N.
    more: f64,
    /// How far from its edge the ground it needs goes, m ([`needs`]).
    needs: f64,
}

/// All strips.
pub(super) struct Strips<'a> {
    ground: &'a GroundProfile,
    pub(super) feet: Vec<Foot>,
    pub layers: Vec<Layer>,
    pub all: Vec<Strip>,
    /// The way the surface falls; none: it is level. With the line's terrain
    /// the one the directions are counted from.
    fall: Option<f64>,
    /// The line's terrain, where the surface is taken from it.
    relief: Option<&'a Relief>,
    /// The surface along it.
    line: Vec<[f64; 2]>,
    /// A layer has both a drained and an undrained strength.
    both: bool,
    /// Groundwater was found, or is taken.
    pub water: bool,
    pub notes: Vec<String>,
}

impl<'a> Strips<'a> {
    pub fn new(input: &Input<'a>, sites: &[Site]) -> Result<Self, String> {
        let ground = input.ground;
        let friction = (ground.layers.iter())
            .filter_map(|l| Some(l.friction_angle.as_ref()?.value.si()))
            .fold(0.0, f64::max);
        let raked = (input.foundation.footing.iter().flat_map(|f| &f.piles))
            .map(|p| p.length.si() * p.rake.si().sin().abs())
            .fold(0.0, f64::max);
        let feet = (sites.iter().zip(&input.loads.feet))
            .map(|(s, f)| {
                let mut foot = foot(s, &f.id, [f.position[0], f.position[1]])?;
                foot.needs = raked + needs(foot.depth, foot.plan[0].max(foot.plan[1]), friction);
                Ok(foot)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let relief = relief(ground);
        let (fall, line) = match relief {
            // (All round is looked: this one is among them.)
            Some(_) => (
                Some((ground.slope_direction.as_ref()).map_or(0.0, |a| a.value.si())),
                Vec::new(),
            ),
            None => surface(ground)?,
        };
        let water = ground.water_taken(NOWHERE);
        let mut layers: Vec<Layer> = (0..ground.layers.len())
            .map(|k| Layer {
                name: ground.layer_name(k),
                top: false,
            })
            .collect();
        let mut notes: Vec<String> = water.note.into_iter().collect();
        if let Some(d) = not_counted(ground) {
            notes.push(format!(
                "the uppermost {d:.2} m of the ground, not counted on, weighs and holds nothing; \
                 what slides in it alone takes nothing a foot counts on, and is not looked at"
            ));
            layers.insert(
                0,
                Layer {
                    name: "the ground not counted on".into(),
                    top: true,
                },
            );
        }
        if !ground.boreholes.is_empty() {
            notes.push(
                "between boreholes every layer has the lowest strengths it has at any place of \
                 the strip (safe side)"
                    .into(),
            );
        }
        if let (Some(s), Some(level)) = (&ground.surface, &ground.level_beside)
            && s.points.is_empty()
        {
            notes.push(format!(
                "the {:.1} m of level ground downhill are not counted here: the surface falls \
                 through the structure's middle (safe side); its points say more (page Ground \
                 layers, *Points, uphill first*: `points`)",
                level.value.si()
            ));
        }
        if fall.is_some() {
            let most = feet.iter().map(|f| f.needs).fold(0.0, f64::max);
            notes.push(format!(
                "ground that slides without a foot counts for it where it comes nearer than \
                 {most:.1} m to its foundation: as far as the ground it needs goes, taken long \
                 (safe side)"
            ));
        }
        let both = (ground.layers.iter())
            .any(|l| l.friction_angle.is_some() && l.undrained_strength.is_some());
        let mut out = Self {
            ground,
            feet,
            layers,
            all: Vec::new(),
            fall,
            relief,
            line,
            both,
            water: water.depth.is_some(),
            notes,
        };
        if let Some(steeper) = out.steeper_beside() {
            out.notes.push(steeper);
        }
        let turned = out.turned(input.loads);
        if fall.is_some() {
            for k in out.round() {
                let strip = out.strip(None, k)?;
                out.all.push(strip);
            }
        }
        for (foot, ways) in turned.iter().enumerate() {
            let mut any: Vec<i32> = ways.iter().flatten().copied().collect();
            any.sort_by_key(|k| (k.abs(), *k));
            any.dedup();
            for k in any {
                let strip = out.strip(Some(foot), k)?;
                out.all.push(strip);
            }
        }
        out.notes.extend(out.of_the_terrain());
        Ok(out)
    }

    /// The directions looked at where the surface alone decides, as
    /// [`STEP`]s from the fall: on a terrain all round, for it can fall any
    /// way.
    fn round(&self) -> std::ops::RangeInclusive<i32> {
        match self.relief {
            Some(_) => 1 - ROUND / 2..=ROUND / 2,
            None => -BESIDE..=BESIDE,
        }
    }

    /// The directions looked at for each foot, without the structure's loads
    /// and then under each load case, as [`STEP`]s from the fall: up to 75°
    /// beside it, and on from there to where the foot or the structure is
    /// pushed, and one more. On level ground up to 75° beside the foot's push.
    fn turned(&self, loads: &SupportLoads) -> Vec<Vec<Vec<i32>>> {
        let zero = self.fall.unwrap_or(0.0);
        // (The nearest direction, from −11 to 12.)
        #[allow(clippy::cast_possible_truncation)]
        let near = |way: f64| within_round(((way - zero) / STEP).round() as i32);
        let without: Vec<i32> = match self.fall {
            Some(_) => self.round().collect(),
            None => Vec::new(),
        };
        (0..self.feet.len())
            .map(|foot| {
                let mut out = vec![without.clone()];
                out.extend(loads.cases.iter().map(|c| {
                    let own = pushes(&c.feet[foot]).map(near);
                    let sum = c.sum();
                    let whole = pushes(&FootLoad {
                        force: sum,
                        moment: [0.0; 3],
                    })
                    .map(near);
                    let mut ways = without.clone();
                    if self.relief.is_some() {
                        return ways;
                    }
                    if self.fall.is_some() {
                        for k in own.into_iter().chain(whole) {
                            let side = if k < 0 { -1 } else { 1 };
                            ways.extend((BESIDE + 1..=k.abs() + 1).map(|k| within_round(side * k)));
                        }
                    } else {
                        let own = own.or(whole).unwrap_or(0);
                        ways.extend((-BESIDE..=BESIDE).map(|k| within_round(own + k)));
                        let whole = whole.unwrap_or(own);
                        ways.extend((-1..=1).map(|k| within_round(whole + k)));
                    }
                    ways.sort_unstable();
                    ways.dedup();
                    ways
                }));
                out
            })
            .collect()
    }

    /// With the drained strengths, with the undrained ones too where a layer
    /// has both.
    pub fn kinds(&self) -> &'static [bool] {
        if self.both { &[false, true] } else { &[false] }
    }

    /// All searches, those first that tell most: along the fall with the
    /// largest pull up and the largest push downhill of each foot, then
    /// without loads, then all others. Load cases with the same loads: once.
    pub fn tasks(&self, loads: &SupportLoads, once: &Once) -> Vec<Task> {
        let turned = self.turned(loads);
        let mut out = Vec::new();
        let kinds = self.kinds();
        for (strip, s) in self.all.iter().enumerate() {
            let mut of = |under: Under| {
                out.extend(kinds.iter().map(|undrained| Task {
                    strip,
                    undrained: *undrained,
                    under,
                }));
            };
            if s.aside.is_some() {
                of(Under::Nothing);
                continue;
            }
            // (Level ground does not slide by itself.)
            if self.fall.is_some() && self.round().contains(&s.turned) {
                of(Under::Nothing);
            }
            let Some(foot) = s.foot else {
                continue;
            };
            for (k, ways) in turned[foot].iter().enumerate() {
                // (Those with the same loads: the first of them.)
                let again = k.checked_sub(1).is_some_and(|c| once.first(c) != c);
                if ways.contains(&s.turned) && !again {
                    of(k.checked_sub(1).map_or(Under::Foundation, Under::Case));
                }
            }
        }
        let most: Vec<[Option<usize>; 2]> = (0..self.feet.len())
            .map(|foot| {
                let (sin, cos) = self.fall.unwrap_or(0.0).sin_cos();
                let at = |by: &dyn Fn(&FootLoad) -> f64| {
                    let most = (0..loads.cases.len()).max_by(|a, b| {
                        let of = |k: &usize| by(&loads.cases[*k].feet[foot]);
                        of(a).total_cmp(&of(b))
                    });
                    most.map(|k| once.first(k))
                };
                [
                    at(&|l| l.force[2]),
                    at(&|l| l.force[0] * sin + l.force[1] * cos),
                ]
            })
            .collect();
        out.sort_by_key(|t| {
            let s = &self.all[t.strip];
            let tells = match t.under {
                Under::Case(k) => s.foot.is_some_and(|f| most[f].contains(&Some(k))),
                Under::Nothing | Under::Foundation => true,
            };
            match (s.turned == 0, tells) {
                (true, true) => 0,
                (true, false) => 1,
                _ => 1 + s.turned.abs(),
            }
        });
        out
    }

    /// The strip of `foot` (none: through the structure's middle, nothing on
    /// it) turned so many [`STEP`]s from the fall.
    fn strip(&self, foot: Option<usize>, turned: i32) -> Result<Strip, String> {
        let way = self.fall.unwrap_or(0.0) + f64::from(turned) * STEP;
        self.cut(foot, way, turned, None)
    }

    /// The strip of `foot` that goes the `way`: under it, or `through` a place
    /// beside it.
    fn cut(
        &self,
        foot: Option<usize>,
        way: f64,
        turned: i32,
        through: Option<[f64; 2]>,
    ) -> Result<Strip, String> {
        // (Right and ahead.)
        let d: [f64; 2] = way.sin_cos().into();
        let across = |p: [f64; 2]| p[0] * d[1] - p[1] * d[0];
        let of = foot.map(|k| &self.feet[k]);
        let place = through.or(of.map(|f| f.at)).unwrap_or_default();
        let middle = across(place);
        let from = [middle * d[1], -middle * d[0]];
        let width = of.map_or(1.0, |f| f.wide([d[1], -d[0]]));
        let at = |s: f64| [from[0] + s * d[0], from[1] + s * d[1]];

        let long = self.feet.iter().map(|f| f.wide(d)).fold(0.0, f64::max);
        let deep = self.feet.iter().map(|f| f.depth).fold(0.0, f64::max);
        let own = place[0] * d[0] + place[1] * d[1];
        let along = match self.relief {
            Some(r) => Some(self.along(r, foot.filter(|_| through.is_none()), from, d, own)?),
            None => None,
        };
        let kinks = match &along {
            Some(w) => w.line.iter().map(|p| p[0]).collect(),
            None => self.kinks(d, from),
        };
        let height = |s: f64| match &along {
            Some(w) => height_on(&w.line, s),
            None => self.surface(at(s)),
        };
        let margin = (3.0 * (deep + long)).max(10.0);
        // (Nearly along the contour the ends of the fall lie far away.)
        let far = self.line.iter().map(|p| p[0].abs()).fold(margin, f64::max);
        let ends = [f64::min, f64::max].map(|f| kinks.iter().copied().fold(own, f));
        // (Nothing is known beyond the terrain.)
        let reach = match &along {
            Some(_) => ends,
            None => [
                ends[0].max(own - 1.5 * far) - margin,
                ends[1].min(own + 1.5 * far) + margin,
            ],
        };
        let (stations, weakest) = self.stations(&at, &height, &kinks, reach)?;
        let sections = [false, true]
            .map(|undrained| {
                Ok::<_, String>(Section {
                    soils: self.soils(&weakest, &stations, undrained)?,
                    at: stations.clone(),
                })
            })
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let Ok(sections) = <[Section; 2]>::try_from(sections) else {
            return Err("no section".into());
        };
        let on = (self.feet.iter().enumerate())
            .filter(|(k, _)| foot.is_some() && (through.is_none() || foot == Some(*k)))
            .filter_map(|(k, f)| {
                let own = f.wide([d[1], -d[0]]);
                let off = (across(f.at) - middle).abs();
                let share = ((0.5 * (own + width) - off) / own).min(1.0);
                let share = if through.is_some() { 0.0 } else { share };
                if share < 1e-6 && through.is_none() {
                    return None;
                }
                let s = f.at[0] * d[0] + f.at[1] * d[1];
                Some(On {
                    foot: k,
                    share,
                    from: s - 0.5 * f.wide(d),
                    to: s + 0.5 * f.wide(d),
                    base: sections[0].surface(s) - f.depth,
                })
            })
            .collect();
        let mut banks = banks(&|s| sections[0].surface(s), &kinks, reach);
        if along.is_some() {
            for b in &mut banks {
                b.reach = [b.reach[0].max(reach[0]), b.reach[1].min(reach[1])];
            }
        }
        Ok(Strip {
            banks,
            ends: along.map(|w| w.ends),
            foot,
            way,
            turned,
            through,
            aside: through.and(of).map(|f| middle - across(f.at)),
            from,
            width,
            reach,
            sections,
            on,
        })
    }

    /// Where the surface has a kink along `d` from `from`, m.
    fn kinks(&self, d: [f64; 2], from: [f64; 2]) -> Vec<f64> {
        let Some(fall) = self.fall else {
            return Vec::new();
        };
        let (right, ahead) = fall.sin_cos();
        let falls = d[0] * right + d[1] * ahead;
        if falls.abs() < 1e-6 {
            return Vec::new();
        }
        let start = from[0] * right + from[1] * ahead;
        (self.line.iter()).map(|p| (p[0] - start) / falls).collect()
    }

    /// How much farther along the strip `s` of a foot the surface is as high as
    /// in the one through the structure's middle turned like it, m; none: level
    /// ground. (A terrain is another one there: as far along.)
    pub fn same_height(&self, s: &Strip) -> Option<f64> {
        if self.relief.is_some() {
            return Some(0.0);
        }
        let (right, ahead) = self.fall?.sin_cos();
        let (x, y) = s.way.sin_cos();
        Some(-(s.from[0] * right + s.from[1] * ahead) / (x * right + y * ahead))
    }

    /// Whether a body of the slope by itself lies near enough beside `strip`,
    /// turned like its own, to take ground its foot needs. (Where the surface
    /// is the same everywhere across its fall it can slide in either.)
    pub fn beside(&self, strip: &Strip, from: [f64; 2]) -> bool {
        let Some(foot) = strip.foot.filter(|_| self.relief.is_some()) else {
            return true;
        };
        let off = (strip.from[0] - from[0]).hypot(strip.from[1] - from[1]);
        off <= self.feet[foot].needs + 0.5 * strip.width
    }

    /// How high the surface lies at a place, m.
    fn surface(&self, at: [f64; 2]) -> f64 {
        let (right, ahead) = self.fall.unwrap_or(0.0).sin_cos();
        height_on(&self.line, at[0] * right + at[1] * ahead)
    }

    /// The heights along a strip, and per layer the ground's own with the
    /// lowest strengths met.
    fn stations(
        &self,
        at: &dyn Fn(f64) -> [f64; 2],
        height: &dyn Fn(f64) -> f64,
        kinks: &[f64],
        reach: [f64; 2],
    ) -> Result<(Vec<Station>, GroundProfile), String> {
        // (Layers with a slope of their own go on where a body is looked for
        // farther away.)
        let [lo, hi] = match self.relief {
            Some(_) => reach,
            None => [reach[0].min(-1.0) * 3.0, reach[1].max(1.0) * 3.0],
        };
        let mut cuts = vec![lo, hi];
        cuts.extend(kinks.iter().filter(|s| **s > lo && **s < hi));
        let drilled = !self.ground.boreholes.is_empty();
        if drilled {
            let mut s = lo;
            while s < hi {
                cuts.push(s);
                s += if (reach[0]..reach[1]).contains(&s) {
                    1.0
                } else {
                    5.0
                };
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 1e-6);
        let mut weakest = self.ground.clone();
        let mut lines = Vec::with_capacity(cuts.len());
        for s in &cuts {
            lines.push(self.heights(at(*s), height(*s), drilled.then_some(&mut weakest))?);
        }
        // Where two of them cross each other.
        let mut out: Vec<(f64, Vec<f64>)> = Vec::new();
        for (k, line) in lines.iter().enumerate() {
            if k > 0 {
                let (a, b, before) = (cuts[k - 1], cuts[k], &lines[k - 1]);
                let mut cross = Vec::new();
                for i in 0..line.len() {
                    for j in 0..i {
                        let (p, q) = (before[i] - before[j], line[i] - line[j]);
                        if p * q < 0.0 {
                            cross.push(p / (p - q));
                        }
                    }
                }
                cross.sort_by(f64::total_cmp);
                out.extend((cross.into_iter()).map(|t| {
                    let mix = (before.iter().zip(line)).map(|(p, q)| p + (q - p) * t);
                    (a + (b - a) * t, mix.collect())
                }));
            }
            out.push((cuts[k], line.clone()));
        }
        out.dedup_by(|a, b| a.0 - b.0 < 1e-6);
        let stations = (out.into_iter())
            .map(|(s, line)| {
                let surface = line[0];
                let mut above = surface;
                let under = (line[2..].iter())
                    .map(|z| {
                        above = z.min(above);
                        above
                    })
                    .collect();
                Station {
                    s,
                    surface,
                    water: line[1].min(surface),
                    under,
                }
            })
            .collect();
        Ok((stations, weakest))
    }

    /// The heights at a place: of the `surface`, the water, the undersides of
    /// the layers but the last. Between boreholes the layers' strengths there
    /// lower those in `weakest`.
    fn heights(
        &self,
        at: [f64; 2],
        surface: f64,
        weakest: Option<&mut GroundProfile>,
    ) -> Result<Vec<f64>, String> {
        let under = weakest
            .is_some()
            .then(|| self.ground.under_at(at, surface))
            .transpose()?;
        let here = under.as_ref().unwrap_or(self.ground);
        if let Some(w) = weakest {
            for (w, l) in w.layers.iter_mut().zip(&here.layers) {
                weaker(w, l);
            }
        }
        let water = &here.water;
        let own = |of: Option<bool>, plane: Plane, depth: f64| {
            match of {
                // (With a slope of its own: a plane through its depth in the
                // structure's middle.)
                Some(true) if under.is_none() => self.ground.height_of(plane, at),
                _ => Some(surface - depth),
            }
            .ok_or_else(|| format!("ground {}: a slope without its direction", self.ground.id))
        };
        let depth = here.water_taken(NOWHERE).depth;
        let sloping = (water.as_ref()).map(|w| w.slope.is_some() && w.depth.is_some() && !w.floods);
        let mut out = vec![
            surface,
            depth.map_or(Ok(-NOWHERE), |d| own(sloping, Plane::Water, d))?,
        ];
        out.extend(not_counted(self.ground).map(|d| surface - d));
        for (k, l) in here.layers.iter().enumerate().take(here.layers.len() - 1) {
            let to = l.to.map_or(NOWHERE, |t| t.si());
            out.push(own(Some(l.slope.is_some()), Plane::Underside(k), to)?);
        }
        Ok(out)
    }

    /// The values of the layers as they are cut; the error names what is
    /// missing.
    fn soils(
        &self,
        ground: &GroundProfile,
        at: &[Station],
        undrained: bool,
    ) -> Result<Vec<Soil>, String> {
        let extra = usize::from(self.layers[0].top);
        let mut out = Vec::new();
        for (k, l) in ground.layers.iter().enumerate() {
            let name = || self.ground.layer_name(k);
            let missing = |what: &str| format!("{what} of {} is missing", name());
            let cut = k + extra;
            // Where it is, and whether the water stands in it.
            let there = at.iter().any(|a| {
                let top = (cut.checked_sub(1)).map_or(a.surface, |j| a.under[j]);
                a.under.get(cut).is_none_or(|u| top - u > 1e-6)
            });
            let wet = at.iter().any(|a| {
                let top = (cut.checked_sub(1)).map_or(a.surface, |j| a.under[j]);
                let under = a.under.get(cut).copied().unwrap_or(-NOWHERE);
                a.water.min(top) - under > 1e-6
            });
            let angle = l.friction_angle.as_ref().map(|v| v.value);
            let own = l.undrained_strength.as_ref().map(|v| v.value);
            let (cohesion, friction) = match (angle, own) {
                (Some(a), None) => drained(l.cohesion.as_ref().map(|v| v.value), a),
                (Some(a), Some(_)) if !undrained => {
                    drained(l.cohesion.as_ref().map(|v| v.value), a)
                }
                (_, Some(c)) => (c.si(), 0.0),
                (None, None) if there => {
                    return Err(missing(
                        "the angle of friction (page Ground layers, *Angle of friction*: \
                         `friction_angle`) or the undrained strength",
                    ));
                }
                (None, None) => (0.0, 0.0),
            };
            let dry = (l.weight.as_ref())
                .map(|v| v.value.si())
                .or((!there).then_some(0.0))
                .ok_or_else(|| missing("the weight"))?;
            let full = (l.weight_saturated.as_ref())
                .map(|v| v.value.si())
                .or((!(there && wet)).then_some(dry))
                .ok_or_else(|| {
                    missing(
                        "the weight full of water (page Ground layers, *Weight, saturated*: \
                             `weight_saturated`), which it is below the groundwater,",
                    )
                })?;
            out.push(Soil {
                dry,
                wet: full,
                cohesion,
                friction,
            });
        }
        if extra > 0 {
            out.insert(
                0,
                Soil {
                    cohesion: 0.0,
                    friction: 0.0,
                    ..out[0]
                },
            );
        }
        Ok(out)
    }

    /// Said where the profile given is steeper right below the feet than the
    /// slope the other methods take.
    fn steeper_beside(&self) -> Option<String> {
        let slope = self.ground.slope.as_ref()?.value.si();
        let points = &self.ground.surface.as_ref()?.points;
        let (right, ahead) = self.fall?.sin_cos();
        let steepest = (self.feet.iter())
            .map(|f| {
                let at = f.at[0] * right + f.at[1] * ahead;
                let half = 0.5 * f.wide([right, ahead]);
                let end = at + half + f.depth;
                (height_on(&self.line, at) - height_on(&self.line, end)) / (end - at)
            })
            .fold(0.0, f64::max)
            .atan();
        (!points.is_empty() && steepest > slope + 0.01).then(|| {
            format!(
                "NOT ON THE SAFE SIDE: right below a foot the surface given (page Ground layers, \
                 *The surface along its fall*: `surface`) falls by {:.0}°, and the other methods \
                 take the {:.0}° of the slope (page Ground layers, *Slope of the surface*: \
                 `slope`); safe with the steeper one there",
                steepest.to_degrees(),
                slope.to_degrees()
            )
        })
    }
}

fn drained(cohesion: Option<Stress>, angle: Angle) -> (f64, f64) {
    (cohesion.map_or(0.0, Stress::si), angle.si().tan())
}

/// The strengths of `w` no higher than those of `l`; one that `l` does not
/// have is gone.
fn weaker(w: &mut ohl_foundation_model::ground::Layer, l: &ohl_foundation_model::ground::Layer) {
    match (&mut w.friction_angle, &l.friction_angle) {
        (Some(w), Some(l)) if l.value < w.value => w.value = l.value,
        (Some(_), None) => w.friction_angle = None,
        _ => {}
    }
    for (w, l) in [
        (&mut w.cohesion, &l.cohesion),
        (&mut w.undrained_strength, &l.undrained_strength),
    ] {
        match (w.as_mut(), l) {
            (Some(w), Some(l)) if l.value < w.value => w.value = l.value,
            (Some(_), None) => *w = None,
            _ => {}
        }
    }
}

/// Down to where the ground is not counted on, m.
fn not_counted(ground: &GroundProfile) -> Option<f64> {
    (ground.not_counted_to.as_ref())
        .map(|d| d.value.si())
        .filter(|d| *d > 0.0)
}

/// A number of [`STEP`]s from −11 to 12.
fn within_round(k: i32) -> i32 {
    (k + ROUND / 2 - 1).rem_euclid(ROUND) - (ROUND / 2 - 1)
}

/// The way the surface falls (none: it is level) and its height along it.
fn surface(ground: &GroundProfile) -> Result<(Option<f64>, Vec<[f64; 2]>), String> {
    let slope = ground.slope.as_ref().map(|s| s.value.si());
    let way = ground.slope_direction.as_ref().map(|a| a.value.si());
    let level = Ok((None, vec![[0.0; 2]]));
    let Some(s) = &ground.surface else {
        return match slope {
            Some(0.0) => level,
            Some(_) => Err(
                "how far the slope goes on, or its profile, is not given (page Ground layers, *The \
                            surface along its fall*: `surface`), and no line gives its terrain \
                            there"
                    .into(),
            ),
            None => Err(
                "the slope of the surface is not given (page Ground layers, *Slope of the \
                         surface*: `slope`; 0 deg where it is level)"
                    .into(),
            ),
        };
    };
    if s.points.is_empty() && slope.is_none() {
        return Err(
            "the slope of the surface is not given (page Ground layers, *Slope of the \
                    surface*: `slope`)"
                .into(),
        );
    }
    let line = s.line(slope.unwrap_or(0.0));
    if line.windows(2).all(|w| w[0][1] == w[1][1]) {
        return level;
    }
    let way = way.ok_or(
        "the way the surface falls to is not given (page Ground layers, *It falls \
                         towards*: `slope_direction`)",
    )?;
    Ok((Some(way), line))
}

fn foot(site: &Site, id: &str, at: [f64; 2]) -> Result<Foot, String> {
    let more = if site.embedded {
        // (A pole weighs about what the ground in its place did.)
        0.0
    } else {
        let area = if site.round {
            PI / 4.0 * site.width * site.width
        } else {
            site.plan[0] * site.plan[1]
        };
        (|| Ok(site.own_weight()? + site.ground_on_pad()? - site.stress(site.depth)? * area))()
            .map_err(|m: ohl_foundation_model::origin::Missing| m.to_string())?
    };
    Ok(Foot {
        id: id.to_owned(),
        at,
        plan: site.plan,
        round: site.round,
        depth: site.top + site.depth,
        arm: site.top + site.depth + site.foot,
        more: more + site.hangs + site.lies,
        needs: 0.0,
    })
}

/// How far from its edge the ground goes that a foundation needs, so `deep`
/// and `wide` (m) in ground with this friction angle (rad): twice Rankine's
/// passive wedge on level ground in front of its depth (one on ground that
/// falls away is longer), and beyond it all that moves when the ground under
/// it gives way by Prandtl's figure.
pub(super) fn needs(deep: f64, wide: f64, friction: f64) -> f64 {
    let wedge = (PI / 4.0 + friction / 2.0).tan();
    wedge * (2.0 * deep + wide * (PI / 2.0 * friction.tan()).exp())
}

impl Foot {
    /// How far it reaches along `d`, m.
    fn wide(&self, d: [f64; 2]) -> f64 {
        if self.round {
            self.plan[0]
        } else {
            self.plan[0] * d[0].abs() + self.plan[1] * d[1].abs()
        }
    }
}

impl Strip {
    /// Which of [`Self::on`] a body has to hold.
    pub fn holds(&self) -> Option<usize> {
        self.on.iter().position(|o| Some(o.foot) == self.foot)
    }

    /// From where to where the ground goes that its foot needs, m: beside the
    /// foot less far, as it is measured from the foundation.
    pub fn near(&self, of: &Strips) -> Option<[f64; 2]> {
        let own = &self.on[self.holds()?];
        let needs = of.feet[own.foot].needs;
        let gap = self.aside.map_or(0.0, |a| (a.abs() - self.width).max(0.0));
        let needs = (needs * needs - gap * gap).max(0.0).sqrt();
        Some([own.from - needs, own.to + needs])
    }

    /// The feet on it, to draw them: which, from where to where, and their
    /// underside.
    pub fn feet(&self) -> Vec<(usize, [f64; 3])> {
        (self.on.iter())
            .filter(|_| self.aside.is_none())
            .map(|o| (o.foot, [o.from, o.to, o.base]))
            .collect()
    }

    /// What presses on it, per metre of its width.
    pub fn stands(&self, of: &Strips, under: Under, loads: &[CaseLoads]) -> Vec<Stands> {
        let loads = match under {
            Under::Nothing => return Vec::new(),
            Under::Foundation => None,
            Under::Case(c) => Some(&loads[c].feet[..]),
        };
        let (sin, cos) = self.way.sin_cos();
        (self.on.iter())
            .map(|o| {
                let foot = &of.feet[o.foot];
                let load = loads.map_or(FootLoad::default(), |l| l[o.foot]);
                let [x, y] = load.moment_at(foot.arm);
                let down = foot.more - load.force[2];
                let push = load.force[0] * sin + load.force[1] * cos;
                let tips = y * sin - x * cos;
                Stands {
                    from: o.from,
                    to: o.to,
                    base: o.base,
                    load: [down, push, tips].map(|v| v * o.share / self.width),
                }
            })
            .collect()
    }
}
