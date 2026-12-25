// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground cut upright along the way a body slides, and the slices of a
//! body in it. A slice ends where its base crosses the underside of a layer
//! or the water, where one of them or the surface has a kink, and at the edge
//! of what stands on it: within a slice every height is a straight line.

use ohl_foundation_model::units::WATER;

use super::slices::Slice;

/// The values of a layer as they count.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Soil {
    /// Weight per volume above the water, N/m³.
    pub dry: f64,
    /// Full of water, N/m³.
    pub wet: f64,
    /// Cohesion, Pa.
    pub cohesion: f64,
    /// Tangent of the friction angle.
    pub friction: f64,
}

/// The heights at one place, m.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Station {
    /// Along the way the body slides.
    pub s: f64,
    /// Of the surface.
    pub surface: f64,
    /// Of the water, not above the surface.
    pub water: f64,
    /// Of the undersides of the layers but the last, each not above the one
    /// before.
    pub under: Vec<f64>,
}

/// The ground along the way: heights are straight between the stations, and
/// level beyond them.
#[derive(Debug, Clone, Default)]
pub struct Section {
    pub at: Vec<Station>,
    pub soils: Vec<Soil>,
}

/// What stands on the ground, or in it: no body goes through it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stands {
    /// Its edges, m.
    pub from: f64,
    pub to: f64,
    /// Its underside, m.
    pub base: f64,
    /// At the middle of its underside: down, the way the body slides, N/m,
    /// and the moment that tips it that way, N·m/m.
    pub load: [f64; 3],
}

/// How a stiff base presses: straight from edge to edge, only where it
/// presses at all; what its edge cannot take of the moment is a couple.
struct Pressure {
    /// Where it presses, m.
    from: f64,
    to: f64,
    /// At these two ends, Pa.
    at: [f64; 2],
    /// N·m/m, tipping the way the body slides.
    couple: f64,
}

/// The least share of its width a base stands on.
const LEAST_WIDTH: f64 = 0.1;

impl Pressure {
    fn of(f: &Stands) -> Self {
        let [down, _, tips] = f.load;
        let wide = f.to - f.from;
        let even = Self {
            from: f.from,
            to: f.to,
            at: [down / wide; 2],
            couple: tips,
        };
        if down <= 0.0 {
            return even;
        }
        let off = tips.abs() / down;
        if off <= wide / 6.0 {
            let more = 6.0 * tips / (wide * wide);
            return Self {
                at: [down / wide - more, down / wide + more],
                couple: 0.0,
                ..even
            };
        }
        let on = (3.0 * (wide / 2.0 - off)).max(LEAST_WIDTH * wide);
        let most = 2.0 * down / on;
        let couple = tips - tips.signum() * down * (wide / 2.0 - on / 3.0);
        if tips > 0.0 {
            Self {
                from: f.to - on,
                at: [0.0, most],
                couple,
                ..even
            }
        } else {
            Self {
                to: f.from + on,
                at: [most, 0.0],
                couple,
                ..even
            }
        }
    }

    /// The force between two places, N/m.
    fn between(&self, a: f64, b: f64) -> f64 {
        let (a, b) = (a.max(self.from), b.min(self.to));
        if b <= a {
            return 0.0;
        }
        let t = ((a + b) / 2.0 - self.from) / (self.to - self.from);
        (self.at[0] + (self.at[1] - self.at[0]) * t) * (b - a)
    }
}

/// Closer than that is one place, m.
const CLOSE: f64 = 1e-6;

impl Section {
    /// Which stations `s` lies between, and where.
    fn place(&self, s: f64) -> (usize, f64) {
        let last = self.at.len() - 1;
        let k = self.at.partition_point(|a| a.s <= s).clamp(1, last) - 1;
        let (a, b) = (self.at[k].s, self.at[k + 1].s);
        (k, ((s - a) / (b - a)).clamp(0.0, 1.0))
    }

    fn mix(&self, (k, t): (usize, f64), of: impl Fn(&Station) -> f64) -> f64 {
        let (a, b) = (of(&self.at[k]), of(&self.at[k + 1]));
        a + (b - a) * t
    }

    pub fn surface(&self, s: f64) -> f64 {
        self.mix(self.place(s), |a| a.surface)
    }

    pub fn water(&self, s: f64) -> f64 {
        self.mix(self.place(s), |a| a.water)
    }

    pub fn under(&self, layer: usize, s: f64) -> f64 {
        self.mix(self.place(s), |a| a.under[layer])
    }

    /// The heights of the undersides and of the water, one after the other.
    fn line(&self, i: usize, at: (usize, f64)) -> f64 {
        self.mix(at, |a| a.under.get(i).copied().unwrap_or(a.water))
    }

    /// Cuts the body above `base` into about so many `slices`, more where its
    /// base is steep, uphill first, with what `stands` on it. False: it goes
    /// through the surface, or through what stands there.
    pub fn cut(
        &self,
        base: &[[f64; 2]],
        slices: f64,
        stands: &[Stands],
        cuts: &mut Vec<f64>,
        out: &mut Vec<Slice>,
    ) -> bool {
        out.clear();
        let (first, last) = (base[0][0], base[base.len() - 1][0]);
        let within = |s: &f64| *s > first && *s < last;
        cuts.clear();
        // (None much wider, or with a base that falls much more, than its share:
        // a crack at the head ends where a slice does.)
        let falls: f64 = base.windows(2).map(|w| (w[0][1] - w[1][1]).abs()).sum();
        let share = [(last - first) / slices, falls / slices];
        for w in base.windows(2) {
            let (wide, fall) = (w[1][0] - w[0][0], (w[0][1] - w[1][1]).abs());
            let n = (wide / share[0])
                .max(fall / share[1])
                .ceil()
                .clamp(1.0, slices);
            cuts.extend((0..n as usize).map(|i| w[0][0] + wide * i as f64 / n));
        }
        cuts.push(last);
        cuts.extend(self.at.iter().map(|a| a.s).filter(within));
        cuts.extend(stands.iter().flat_map(|f| [f.from, f.to]).filter(within));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < CLOSE);
        let on = |s: f64| {
            let k = base.partition_point(|p| p[0] < s).clamp(1, base.len() - 1);
            let (a, b) = (base[k - 1], base[k]);
            a[1] + (b[1] - a[1]) * ((s - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)
        };
        let lines = self.at[0].under.len() + 1;
        let (mut a, n) = (cuts[0], cuts.len());
        for i in 1..n {
            let b = cuts[i];
            for l in 0..lines {
                let off = |s: f64| on(s) - self.line(l, self.place(s));
                // (Just inside: two lines can meet at the very end.)
                let (p, q) = (off(a), off(b));
                if p.abs() > CLOSE && q.abs() > CLOSE && (p > 0.0) != (q > 0.0) {
                    cuts.push(a + (b - a) * p / (p - q));
                }
            }
            a = b;
        }
        if cuts.len() > n {
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| *a - *b < 1e-3);
        }
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let Some(k) = self.slice([a, on(a)], [b, on(b)]) else {
                return false;
            };
            out.push(k);
        }
        stands.iter().all(|f| self.stand(f, [first, last], out))
    }

    /// Puts what `f` presses with on the slices below it.
    fn stand(&self, f: &Stands, [first, last]: [f64; 2], out: &mut [Slice]) -> bool {
        if last <= f.from + CLOSE || first >= f.to - CLOSE {
            return true;
        }
        if first > f.from + CLOSE || last < f.to - CLOSE {
            return false;
        }
        let presses = Pressure::of(f);
        for k in out.iter_mut() {
            let (a, b) = ((k.s - k.half).max(f.from), (k.s + k.half).min(f.to));
            if b - a <= CLOSE {
                continue;
            }
            if k.z > f.base + CLOSE {
                return false;
            }
            k.loaded = true;
            let part = (b - a) / (f.to - f.from);
            // (More than the ground above the base weighs is not pulled from
            // it: the foundation comes out first.)
            k.down = (k.down + presses.between(a, b)).max(0.0);
            let push = f.load[1] * part;
            k.push += push;
            k.turn -= push * (f.base - k.z) + presses.couple * part;
        }
        true
    }

    /// The slice between two points of the base, without what stands on it;
    /// none: it comes out of the ground.
    fn slice(&self, a: [f64; 2], b: [f64; 2]) -> Option<Slice> {
        let (s, z) = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0);
        let (wide, falls) = (b[0] - a[0], a[1] - b[1]);
        let long = wide.hypot(falls);
        let at = self.place(s);
        let surface = self.mix(at, |a| a.surface);
        if z > surface + CLOSE {
            return None;
        }
        let water = self.mix(at, |a| a.water).min(surface);
        let mut up = surface;
        let (mut down, mut soil) = (0.0, self.soils[self.soils.len() - 1]);
        for (i, here) in self.soils.iter().enumerate() {
            let last = i + 1 == self.soils.len();
            let to = if last {
                f64::MIN
            } else {
                self.mix(at, |a| a.under[i]).min(up)
            };
            let end = to.max(z).min(up);
            let dry = (up - end.max(water)).max(0.0).min((up - end).max(0.0));
            down += (here.dry * dry + here.wet * (up - end - dry)) * wide;
            if z < to - CLOSE {
                up = to;
                continue;
            }
            if up - to < CLOSE && !last {
                // (Not there.)
                continue;
            }
            soil = *here;
            if (z - to).abs() < 1e-4 {
                // Along the underside the weaker side counts: of two that are
                // as strong as each other it does not matter which.
                let press = (down / wide - WATER.si() * (water - z).max(0.0)).max(0.0);
                let strong = |x: &Soil| x.cohesion + press * x.friction;
                let below = (i + 1..self.soils.len()).find(|j| {
                    self.at[at.0].under.get(*j).is_none()
                        || self.mix(at, |a| a.under[*j]) < to - CLOSE
                });
                if let Some(n) = below.map(|j| self.soils[j])
                    && strong(&n) < strong(&soil)
                {
                    soil = n;
                }
            }
            break;
        }
        let begin = self.place(a[0]);
        let height = (self.mix(begin, |a| a.surface) - a[1]).max(0.0);
        Some(Slice {
            s,
            z,
            half: wide / 2.0,
            sin: falls / long,
            cos: wide / long,
            height,
            down,
            push: 0.0,
            turn: 0.0,
            water: WATER.si() * (water - z).max(0.0),
            cohesion: soil.cohesion,
            friction: soil.friction,
            loaded: false,
        })
    }
}
