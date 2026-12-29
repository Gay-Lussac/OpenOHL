// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearance to obstacles in plan (roadmap O33 part 2): the targets of the
//! clearance rules' point rules — coded survey objects and LiDAR points of
//! their classes — within the line's width, kept by every span as the
//! clearance checks keep them (`ohl_clearance`'s rules, required distances
//! and altitude).
//!
//! Each target is projected on the route's centreline and taken in the
//! wire's vertical plane (on the safe side across the line: a distance in
//! that plane is never more than the distance in space). Its rule gives
//! what the wire must pass above:
//! - a **vertical** clearance *V*: a plateau at the target's height plus
//!   *V*, the rule's vertical depth wide along the line (the wire taken at
//!   its lowest within it, as the vertical clearance check takes it);
//! - a **radial** clearance *R*: the upper half of the regular 16-gon
//!   circumscribed about the circle of radius *R* around the target (the
//!   wire above it is outside the circle), *R* reduced by the target's
//!   horizontal distance from the farthest wire in plan
//!   (\\( \sqrt{R^2 - e^2} \\), the distance in space being at least
//!   that).
//!
//! A target above the wire is taken as passed over (stricter than the
//! checks, which also accept a wire well below it).
//!
//! **Speed** without coarsening: a requirement the ground clearance keeps
//! already (its top no higher than the ground under it plus the ground
//! clearance, which every span keeps in a condition of no less sag) is
//! left out — a true bound, low vegetation drops out, most of it as it is
//! read ([`Problem::kept_by_ground`]); the rest are held in
//! a tree by station whose nodes keep the highest requirement, and a span
//! skips a node whenever the wire's lowest point over the node's stations
//! is above it (the catenary is convex: its lowest point over an interval
//! is exact). Every requirement a span could break is checked exactly.

use ohl_sagtension::SpanSolution;

use crate::{Condition, Params, Problem};

/// A target of a point rule on the route, 40 bytes: a route through a
/// forest has millions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// Station of its projection on the centreline, m.
    pub station: f64,
    /// Horizontal distance from the centreline in plan, m (0 or more).
    pub offset: f64,
    /// Height of the target, m (a coded object raised by its height).
    pub z: f64,
    /// Required clearance, m: vertical, the wire at least this above the
    /// target at its lowest within the rule's depth
    /// ([`ObstacleRule::depth`]); `radial`, the wire at least this from it.
    pub distance: f64,
    /// Its rule ([`Obstacles::rules`]).
    pub rule: u32,
    /// Its class.
    pub class: u8,
    /// A radial clearance (else a vertical one).
    pub radial: bool,
}

/// A point rule as spotting keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleRule {
    /// Its name in the rule file.
    pub name: String,
    /// The conditions of the run it applies to (by its weather cases).
    pub conditions: Vec<Condition>,
    /// Targets within this horizontal distance of a wire count for its
    /// vertical clearance, m (the rule's vertical band).
    pub band: f64,
    /// A vertical clearance is taken with the wire at its lowest within
    /// this along the line, centred on the target, m (the rule's vertical
    /// depth; 0: straight above).
    pub depth: f64,
    /// Its targets left out as they were read: kept by the ground
    /// clearance whatever the wire ([`Problem::kept_by_ground`]).
    pub low: usize,
    /// How far beside the wire in plan those reached, m: the rule's band
    /// (vertical) or the largest distance (radial).
    pub low_reach: f64,
}

impl ObstacleRule {
    /// How far beside the wire in plan `t` counts, m.
    fn reach(&self, t: &Obstacle) -> f64 {
        if t.radial { t.distance } else { self.band }
    }

    /// Counts `t`, left out ([`ObstacleRule::low`]).
    pub fn leave_out(&mut self, t: &Obstacle) {
        self.low += 1;
        self.low_reach = self.low_reach.max(self.reach(t));
    }
}

/// The obstacles of a run (none: the ground only, as before).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obstacles {
    /// The point rules kept.
    pub rules: Vec<ObstacleRule>,
    /// Their targets, but for those left out ([`ObstacleRule::low`]).
    pub targets: Vec<Obstacle>,
    /// The farthest wire from the centreline in plan of any candidate, m.
    pub half_width: f64,
    /// How far from the centreline the targets were read, m (0: not
    /// said).
    pub read_width: f64,
}

/// A target the least clearance to obstacles of a span was found at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleHit {
    /// How far the wire is above what the target requires, m (below 0:
    /// broken).
    pub margin: f64,
    /// The target ([`Obstacles::targets`]).
    pub target: usize,
    /// Station of the wire point, m.
    pub at: f64,
    /// The condition whose wire was taken: of the target's rule's
    /// conditions, the one of the largest sag (the smallest catenary
    /// parameter; the first of equal ones).
    pub condition: Condition,
}

/// Sides of the polygon circumscribed about a radial clearance's circle.
const SIDES: usize = 16;

/// A requirement in the tree: a plateau (`r == 0`) or a radial cap.
#[derive(Debug, Clone, Copy)]
struct Item {
    lo: f64,
    hi: f64,
    top: f64,
    /// The cap's centre.
    s: f64,
    z: f64,
    /// The cap's (reduced) radius, m; 0: a plateau at `top`.
    r: f64,
    target: u32,
}

impl Item {
    /// What target `t` of `rule` asks for with the wires up to `near` from
    /// the centreline in plan (none: too far aside).
    fn of(t: &Obstacle, rule: &ObstacleRule, near: f64, target: u32) -> Option<Self> {
        let lateral = (t.offset - near).max(0.0);
        let (half, top, r) = if t.radial {
            if lateral >= t.distance {
                return None;
            }
            let r = (t.distance * t.distance - lateral * lateral).sqrt();
            (r, t.z + r, r)
        } else {
            if lateral > rule.band {
                return None;
            }
            (rule.depth / 2.0, t.z + t.distance, 0.0)
        };
        Some(Self {
            lo: t.station - half,
            hi: t.station + half,
            top,
            s: t.station,
            z: t.z,
            r,
            target,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Node {
    lo: f64,
    hi: f64,
    top: f64,
    start: u32,
    end: u32,
    /// Children (none: a leaf).
    kids: Option<(u32, u32)>,
}

/// Items per leaf.
const LEAF: usize = 16;

/// The requirements of a group by station: the targets in the order of
/// their requirements' starts, each requirement worked out when looked at
/// (4 bytes a target instead of 56).
#[derive(Debug, Clone, Default)]
struct Tree {
    order: Vec<u32>,
    nodes: Vec<Node>,
}

impl Tree {
    /// Of the targets `order`, all of a requirement by `item`.
    fn new(mut order: Vec<u32>, item: &impl Fn(u32) -> Item) -> Self {
        order.sort_by(|a, b| item(*a).lo.total_cmp(&item(*b).lo));
        let mut t = Tree {
            order,
            nodes: Vec::new(),
        };
        if !t.order.is_empty() {
            t.build(0, t.order.len(), item);
        }
        t
    }

    fn build(&mut self, start: usize, end: usize, item: &impl Fn(u32) -> Item) -> u32 {
        let k = self.nodes.len();
        let mut node = Node {
            lo: item(self.order[start]).lo,
            hi: f64::NEG_INFINITY,
            top: f64::NEG_INFINITY,
            start: start as u32,
            end: end as u32,
            kids: None,
        };
        self.nodes.push(node);
        if end - start > LEAF {
            let mid = start + (end - start) / 2;
            let a = self.build(start, mid, item);
            let b = self.build(mid, end, item);
            node.kids = Some((a, b));
            for kid in [a, b].map(|k| self.nodes[k as usize]) {
                (node.hi, node.top) = (node.hi.max(kid.hi), node.top.max(kid.top));
            }
        } else {
            for i in self.order[start..end].iter().map(|&t| item(t)) {
                (node.hi, node.top) = (node.hi.max(i.hi), node.top.max(i.top));
            }
        }
        self.nodes[k] = node;
        k as u32
    }
}

/// A span's wire: the catenary from `(si, zi)` to station `sj`.
struct Wire<'a> {
    si: f64,
    sj: f64,
    zi: f64,
    /// Low point's station.
    low: f64,
    c: f64,
    sol: &'a SpanSolution,
}

impl Wire<'_> {
    fn z(&self, s: f64) -> f64 {
        self.zi
            + self
                .sol
                .elevation(ohl_core::units::Length::from_si(s - self.si))
                .si()
    }

    /// The least margin of the wire above the line through `(a, za)` with
    /// slope `m` over stations `[a, b]` within the span, and where (none:
    /// outside the span). Wire minus line is convex: least where their
    /// slopes are equal.
    fn above(&self, a: f64, b: f64, za: f64, m: f64) -> Option<(f64, f64)> {
        let (x0, x1) = (a.max(self.si), b.min(self.sj));
        if x1 < x0 {
            return None;
        }
        let x = (self.low + self.c * m.asinh()).clamp(x0, x1);
        Some((self.z(x) - (za + m * (x - a)), x))
    }

    /// The wire's lowest height over stations `[a, b]` within the span.
    fn lowest(&self, a: f64, b: f64) -> Option<f64> {
        let (x0, x1) = (a.max(self.si), b.min(self.sj));
        (x1 >= x0).then(|| self.z(self.low.clamp(x0, x1)))
    }
}

/// The unit vertices of the upper half of the circumscribed polygon, from
/// the left: (cos, sin) times the circumradius.
fn cap_vertices() -> [(f64, f64); SIDES / 2] {
    let step = std::f64::consts::PI / SIDES as f64;
    let outer = 1.0 / step.cos();
    std::array::from_fn(|k| {
        let a = std::f64::consts::PI - step - 2.0 * step * k as f64;
        (outer * a.cos(), outer * a.sin())
    })
}

impl Item {
    /// The least margin of the wire above it within the span, and where.
    fn margin(&self, w: &Wire<'_>, cap: &[(f64, f64); SIDES / 2]) -> Option<(f64, f64)> {
        if self.r == 0.0 {
            return w.above(self.lo, self.hi, self.top, 0.0);
        }
        let mut best: Option<(f64, f64)> = None;
        for e in cap.windows(2) {
            let (a, b) = (self.s + self.r * e[0].0, self.s + self.r * e[1].0);
            let (za, zb) = (self.z + self.r * e[0].1, self.z + self.r * e[1].1);
            if let Some(m) = w.above(a, b, za, (zb - za) / (b - a))
                && best.is_none_or(|x| m.0 < x.0)
            {
                best = Some(m);
            }
        }
        best
    }
}

/// One group of rules applying to the same conditions: their catenary
/// parameter (the smallest of the conditions: the largest sag) and their
/// requirements.
#[derive(Debug, Clone)]
struct Group {
    c: f64,
    /// The condition of parameter `c` ([`ObstacleHit::condition`]).
    cond: Condition,
    /// How far from the centreline in plan its wires reach, m.
    near: f64,
    tree: Tree,
}

/// The obstacles of a run indexed for its catenary parameters
/// ([`Problem::obstacle_index`]).
#[derive(Debug, Clone, Default)]
pub(crate) struct Index {
    groups: Vec<Group>,
    cap: Option<[(f64, f64); SIDES / 2]>,
    /// Requirements the ground clearance keeps already, left out.
    pub implied: usize,
    /// Requirements kept.
    pub kept: usize,
    /// The widest reach in plan the requirements need from the
    /// centreline, m (the line's half width, the wire's swing, the rules'
    /// distances).
    pub reach: f64,
}

impl Problem {
    /// The parameter of a condition, m, and the cosine of its swing (the
    /// vertical share of the load; for a case not above the truth:
    /// its parameter is the smallest and its uplift parameter the
    /// largest over the spans).
    fn condition(&self, p: &Params, c: Condition) -> (f64, f64) {
        match c {
            Condition::Design => (p.design, self.design_cos.clamp(0.0, 1.0)),
            Condition::Case(k) => self.cases.get(k).map_or((p.design, 1.0), |x| {
                (
                    x.parameter,
                    (x.parameter / x.vertical_parameter).clamp(0.0, 1.0),
                )
            }),
        }
    }

    /// The largest sideways swing of a wire of parameter `c` swung by
    /// `cos`: the sag of the longest span at the steepest rise the route
    /// allows, times the sine of the swing, m.
    pub(crate) fn swing_bound(&self, c: f64, cos: f64) -> f64 {
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        if sin == 0.0 {
            return 0.0;
        }
        let zs = self.ground.iter().map(|g| g[1]);
        let range = zs.clone().fold(f64::NEG_INFINITY, f64::max) - zs.fold(f64::INFINITY, f64::min);
        let hs = self.candidates.iter().map(|c| c.height);
        let heights =
            hs.clone().fold(f64::NEG_INFINITY, f64::max) - hs.fold(f64::INFINITY, f64::min);
        let (l, rise) = (self.max_span, range + heights);
        let Some(sol) = Self::catenary(c, l, rise) else {
            // No catenary: the whole span as the sag (more than any).
            return l * sin;
        };
        // The sag from the chord: largest where the wire's slope is the
        // chord's.
        let x = (sol.low_point_x().si() + c * (rise / l).asinh()).clamp(0.0, l);
        let wire = sol.elevation(ohl_core::units::Length::from_si(x)).si();
        (rise * x / l - wire).max(0.0) * sin
    }

    /// The obstacles indexed for the parameters `p`.
    pub(crate) fn obstacle_index(&self, p: &Params) -> Index {
        let o = &self.obstacles;
        let mut ix = Index::default();
        if o.targets.is_empty() && o.rules.iter().all(|r| r.low == 0) {
            return ix;
        }
        ix.cap = Some(cap_vertices());
        // The groups: rules with the same conditions.
        let mut keys: Vec<&[Condition]> = Vec::new();
        let rule_group: Vec<Option<usize>> = o
            .rules
            .iter()
            .map(|r| {
                if r.conditions.is_empty() {
                    return None;
                }
                Some(
                    match keys.iter().position(|k| *k == r.conditions.as_slice()) {
                        Some(g) => g,
                        None => {
                            keys.push(&r.conditions);
                            keys.len() - 1
                        }
                    },
                )
            })
            .collect();
        let mut orders: Vec<Vec<u32>> = vec![Vec::new(); keys.len()];
        let mut groups = Vec::new();
        let mut swing = Vec::new();
        for k in &keys {
            let (mut c, mut cos) = (f64::INFINITY, 1.0_f64);
            let mut which = Condition::Design;
            for &cond in *k {
                let (ck, cosk) = self.condition(p, cond);
                if ck < c {
                    (c, which) = (ck, cond);
                }
                cos = cos.min(cosk);
            }
            swing.push(self.swing_bound(c, cos));
            groups.push((c, which));
        }
        // Those left out as they were read reached as far.
        for (rule, g) in o.rules.iter().zip(&rule_group) {
            if let Some(g) = g
                && rule.low > 0
            {
                ix.implied += rule.low;
                ix.reach = ix.reach.max(o.half_width + swing[*g] + rule.low_reach);
            }
        }
        for (k, t) in o.targets.iter().enumerate() {
            let rule = &o.rules[t.rule as usize];
            let Some(g) = rule_group[t.rule as usize] else {
                continue;
            };
            let near = o.half_width + swing[g];
            ix.reach = ix.reach.max(near + rule.reach(t));
            let Some(item) = Item::of(t, rule, near, k as u32) else {
                continue;
            };
            // Kept by the ground clearance already (a true bound: every
            // span keeps it in a condition of no less sag than this
            // group's).
            if item.top <= self.lowest_ground(item.lo, item.hi) + self.clearance {
                ix.implied += 1;
                continue;
            }
            orders[g].push(k as u32);
        }
        for (((c, cond), order), swing) in groups.into_iter().zip(orders).zip(swing) {
            ix.kept += order.len();
            if !order.is_empty() {
                let near = o.half_width + swing;
                ix.groups.push(Group {
                    c,
                    cond,
                    near,
                    tree: Tree::new(order, &|k| self.requirement(k, near)),
                });
            }
        }
        ix
    }

    /// What target `k`, one of a group's tree, asks for with the group's
    /// wires up to `near` from the centreline.
    fn requirement(&self, k: u32, near: f64) -> Item {
        let t = &self.obstacles.targets[k as usize];
        Item::of(t, &self.obstacles.rules[t.rule as usize], near, k).expect("within reach")
    }

    /// Whether the ground clearance keeps what `t` of `rule` asks for,
    /// whatever the wire's tension and swing: its requirement is largest
    /// with the wire straight over it, and then no higher than the lowest
    /// ground under it plus the ground clearance (1 µm under it, so that
    /// rounding decides nothing). Such a target changes no result.
    pub fn kept_by_ground(&self, t: &Obstacle, rule: &ObstacleRule) -> bool {
        Item::of(t, rule, f64::INFINITY, 0)
            .is_some_and(|i| i.top + 1e-6 <= self.lowest_ground(i.lo, i.hi) + self.clearance)
    }

    /// The lowest ground over stations `[a, b]` (within the route).
    fn lowest_ground(&self, a: f64, b: f64) -> f64 {
        let g = &self.ground;
        let (a, b) = (a.max(g[0][0]), b.min(g[g.len() - 1][0]));
        let mut low = self.ground_at(a).min(self.ground_at(b));
        let k = g.partition_point(|p| p[0] <= a);
        for p in g[k..].iter().take_while(|p| p[0] < b) {
            low = low.min(p[1]);
        }
        low
    }

    /// The least margin over the obstacles of the span from `(si, zi)` to
    /// `(sj, zj)`; with `stop`, the first one found below 0 (none: every
    /// one kept, or no catenary solved). `sag` is the solution of
    /// parameter `c` for this span, reused when a group's is the same.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn obstacle_margin(
        &self,
        ix: &Index,
        si: f64,
        zi: f64,
        sj: f64,
        zj: f64,
        sag: (&SpanSolution, f64),
        stop: bool,
    ) -> Result<Option<ObstacleHit>, ()> {
        let Some(cap) = &ix.cap else {
            return Ok(None);
        };
        let mut best: Option<ObstacleHit> = None;
        for g in &ix.groups {
            let own;
            let sol = if g.c == sag.1 {
                sag.0
            } else {
                own = Self::catenary(g.c, sj - si, zj - zi).ok_or(())?;
                &own
            };
            let w = Wire {
                si,
                sj,
                zi,
                low: si + sol.low_point_x().si(),
                c: g.c,
                sol,
            };
            // Stop: only a margin below 0 matters.
            let mut bar = if stop {
                -1e-9
            } else {
                best.map_or(f64::INFINITY, |b| b.margin)
            };
            let mut stack = vec![0u32];
            while let Some(n) = stack.pop() {
                let node = g.tree.nodes[n as usize];
                let Some(low) = w.lowest(node.lo, node.hi) else {
                    continue;
                };
                if low - node.top >= bar {
                    continue;
                }
                match node.kids {
                    Some((a, b)) => {
                        // The nearer child last: popped first.
                        let bound = |k: u32| {
                            let x = g.tree.nodes[k as usize];
                            w.lowest(x.lo, x.hi).map_or(f64::INFINITY, |l| l - x.top)
                        };
                        if bound(a) < bound(b) {
                            stack.extend([b, a]);
                        } else {
                            stack.extend([a, b]);
                        }
                    }
                    None => {
                        for &k in &g.tree.order[node.start as usize..node.end as usize] {
                            let it = self.requirement(k, g.near);
                            let Some((m, at)) = it.margin(&w, cap) else {
                                continue;
                            };
                            if m < bar {
                                let hit = ObstacleHit {
                                    margin: m,
                                    target: it.target as usize,
                                    at,
                                    condition: g.cond,
                                };
                                if stop {
                                    return Ok(Some(hit));
                                }
                                bar = m;
                                best = Some(hit);
                            }
                        }
                    }
                }
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Candidate, spot};

    fn rng(seed: u64) -> impl FnMut() -> f64 {
        let mut x = seed
            .wrapping_mul(2862933555777941757)
            .wrapping_add(3037000493);
        move || {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (x >> 33) as f64 / (1u64 << 31) as f64
        }
    }

    fn candidate(id: &str, height: f64, cost: f64) -> Candidate {
        Candidate {
            structure_type: id.into(),
            extension: None,
            height,
            cost,
            dead_end: id.starts_with("DE"),
            capacity: None,
            swings: Vec::new(),
        }
    }

    /// Hilly ground 0–600 m, two rules (vertical 4 m in a 3 m band, 6 m
    /// deep; radial 5 m), `n` random targets up to 20 m aside and 5–25 m
    /// above the ground.
    fn problem(seed: u64, n: usize) -> Problem {
        let mut rnd = rng(seed);
        let ground: Vec<[f64; 2]> = (0..=24)
            .map(|k| [k as f64 * 25.0, 100.0 + 20.0 * rnd()])
            .collect();
        let mut p = Problem {
            ground,
            required: Vec::new(),
            forbidden: Vec::new(),
            candidates: vec![
                candidate("DE", 20.0, 10.0),
                candidate("TAN", 18.0, 4.0),
                candidate("TAN+", 26.0, 5.5),
            ],
            step: 75.0,
            max_span: 320.0,
            min_span: 0.0,
            clearance: 6.0,
            horizontal_tension: 18_000.0,
            weight: 15.0,
            design_cos: 1.0,
            wind_pressure: 0.0,
            cases: Vec::new(),
            uplift: false,
            obstacles: Obstacles {
                half_width: 4.0,
                ..Default::default()
            },
            span_cost: 1.0,
            wire_cost_per_m: 0.001,
        };
        p.obstacles.rules = ["vertical", "radial"]
            .iter()
            .map(|n| ObstacleRule {
                name: (*n).into(),
                conditions: vec![Condition::Design],
                band: 3.0,
                depth: 6.0,
                low: 0,
                low_reach: 0.0,
            })
            .collect();
        for k in 0..n {
            let station = 600.0 * rnd();
            let z = p.ground_at(station) + 5.0 + 20.0 * rnd();
            let radial = k % 2 == 1;
            p.obstacles.targets.push(Obstacle {
                station,
                offset: 20.0 * rnd(),
                z,
                class: 5,
                rule: radial.into(),
                distance: if radial { 5.0 } else { 4.0 },
                radial,
            });
        }
        p
    }

    /// Every requirement in the trees.
    fn every_item(p: &Problem, ix: &Index) -> Vec<Item> {
        (ix.groups.iter())
            .flat_map(|g| (g.tree.order.iter()).map(|&k| p.requirement(k, g.near)))
            .collect()
    }

    /// Low targets left out as they are read change nothing: the same
    /// spans to the bit with the same nearest targets, the same counts and
    /// reach, also in conditions with a swing.
    #[test]
    fn low_targets_left_out_change_nothing() {
        let mut out = 0;
        for seed in 0..12 {
            let mut all = problem(seed, 600);
            all.clearance = 9.0;
            for (k, t) in all.obstacles.targets.iter_mut().enumerate() {
                t.z -= [0.0, 4.0, 5.0][k % 3];
            }
            if seed % 2 == 1 {
                all.cases = vec![crate::CheckCase {
                    name: "wind".into(),
                    parameter: 1100.0,
                    vertical_parameter: 1500.0,
                    vertical_load: 9.0,
                    wind_pressure: 600.0,
                }];
                all.obstacles.rules[1].conditions = vec![Condition::Case(0)];
            }
            let mut read = all.clone();
            let (mut targets, mut rules) = (Vec::new(), all.obstacles.rules.clone());
            for t in &all.obstacles.targets {
                let rule = &mut rules[t.rule as usize];
                if all.kept_by_ground(t, rule) {
                    rule.leave_out(t);
                } else {
                    targets.push(*t);
                }
            }
            out += all.obstacles.targets.len() - targets.len();
            (read.obstacles.targets, read.obstacles.rules) = (targets, rules);
            let (a, b) = (
                all.obstacle_index(&all.params()),
                read.obstacle_index(&read.params()),
            );
            assert_eq!((a.kept, a.reach), (b.kept, b.reach), "seed {seed}");
            // (Those too far aside as well are counted as kept too.)
            assert!(a.implied <= b.implied, "seed {seed}");
            let run = |p: &Problem| {
                spot(p, &crate::default_budget()).map(|r| {
                    let hits: Vec<_> = (r.spans.iter())
                        .map(|s| {
                            s.obstacle
                                .map(|h| (h.margin, p.obstacles.targets[h.target], h.at))
                        })
                        .collect();
                    (r.total, r.structures, hits)
                })
            };
            match (run(&all), run(&read)) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "seed {seed}"),
                (Err(a), Err(b)) => assert_eq!(a.to_string(), b.to_string()),
                (a, b) => panic!("seed {seed}: {a:?} vs {b:?}"),
            }
        }
        assert!(out > 500, "{out}");
    }

    /// The tree's least margin is the least over every requirement (none
    /// pruned that could be lower), its stop mode says the same, and a
    /// span it keeps passes above every plateau and outside every circle
    /// as sampled densely along the wire.
    #[test]
    fn spans_keep_every_obstacle_exactly() {
        for seed in 0..8 {
            let p = problem(seed, 400);
            let params = p.params();
            let ix = p.obstacle_index(&params);
            assert!(ix.kept > 0, "seed {seed}");
            let mut rnd = rng(seed + 100);
            for _ in 0..60 {
                let si = 500.0 * rnd();
                let sj = si + 20.0 + 300.0 * rnd();
                let (zi, zj) = (
                    p.ground_at(si) + 15.0 + 20.0 * rnd(),
                    p.ground_at(sj) + 15.0 + 20.0 * rnd(),
                );
                let c = params.design;
                let sol = Problem::catenary(c, sj - si, zj - zi).unwrap();
                let hit = p
                    .obstacle_margin(&ix, si, zi, sj, zj, (&sol, c), false)
                    .unwrap();
                let stop = p
                    .obstacle_margin(&ix, si, zi, sj, zj, (&sol, c), true)
                    .unwrap();
                let w = Wire {
                    si,
                    sj,
                    zi,
                    low: si + sol.low_point_x().si(),
                    c,
                    sol: &sol,
                };
                let cap = ix.cap.unwrap();
                let items = every_item(&p, &ix);
                let every = items
                    .iter()
                    .filter_map(|it| it.margin(&w, &cap))
                    .map(|m| m.0)
                    .fold(f64::INFINITY, f64::min);
                match hit {
                    Some(h) => assert!((h.margin - every).abs() < 1e-9, "{h:?} vs {every}"),
                    None => assert!(every.is_infinite()),
                }
                assert_eq!(stop.is_some(), every < -1e-9);
                if every >= 0.0 {
                    for k in 0..=2000 {
                        let s = si + (sj - si) * k as f64 / 2000.0;
                        let z = w.z(s);
                        for it in &items {
                            if it.r == 0.0 {
                                assert!(s < it.lo || s > it.hi || z >= it.top - 1e-9);
                            } else {
                                assert!((s - it.s).hypot(z - it.z) >= it.r - 1e-9);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Requirements the ground clearance keeps already are left out, and
    /// the targets beyond the line's width and the rules' reach too.
    #[test]
    fn low_and_far_targets_are_left_out() {
        let mut p = problem(1, 0);
        p.ground = vec![[0.0, 100.0], [600.0, 100.0]];
        let s = 300.0;
        let g = p.ground_at(s);
        for (offset, z) in [
            (0.0, g + 1.0),
            (0.0, g + 10.0),
            (8.0, g + 10.0),
            (4.0 + 5.0, g + 10.0),
        ] {
            p.obstacles.targets.push(Obstacle {
                station: s,
                offset,
                z,
                class: 5,
                rule: 1,
                distance: 5.0,
                radial: true,
            });
        }
        let ix = p.obstacle_index(&p.params());
        // 1 m high: inside the ground clearance; 10 m high: kept (twice:
        // on the line and 4 m beyond its width, radius 3 m); 5 m beyond
        // the width: out of reach.
        assert_eq!((ix.kept, ix.implied), (2, 1));
        let items = every_item(&p, &ix);
        let mut r: Vec<f64> = items.iter().map(|i| i.r).collect();
        r.sort_by(f64::total_cmp);
        assert!(
            (r[0] - 3.0).abs() < 1e-12 && (r[1] - 5.0).abs() < 1e-12,
            "{r:?}"
        );
    }

    /// Timing on a dense synthetic cloud (run by hand: `cargo test
    /// --release -p ohl-spotting dense -- --ignored --nocapture`): a 5 km
    /// hilly profile at 20 m, `n` vegetation targets 0–8 m high within
    /// ±30 m, one condition and three.
    #[test]
    #[ignore]
    fn timing_on_a_dense_cloud() {
        for n in [0usize, 100_000, 1_000_000] {
            let mut rnd = rng(7);
            let mut p = problem(3, 0);
            p.ground = (0..=500)
                .map(|k| {
                    [
                        k as f64 * 10.0,
                        400.0 + 60.0 * (k as f64 / 37.0).sin() + 8.0 * rnd(),
                    ]
                })
                .collect();
            p.step = 20.0;
            p.max_span = 450.0;
            p.horizontal_tension = 25_000.0;
            p.obstacles.rules[0].depth = 2.0;
            for _ in 0..n {
                let station = 5000.0 * rnd();
                let z = p.ground_at(station) + 8.0 * rnd();
                p.obstacles.targets.push(Obstacle {
                    station,
                    offset: 30.0 * rnd(),
                    z,
                    class: 5,
                    rule: (n % 2) as u32,
                    distance: 4.0,
                    radial: false,
                });
            }
            for k in 0..n / 10 {
                p.obstacles.targets[k * 10].rule = 1;
                p.obstacles.targets[k * 10].radial = true;
            }
            for cases in [0usize, 3] {
                p.cases = (0..cases)
                    .map(|k| crate::CheckCase {
                        name: format!("case {k}"),
                        parameter: 1500.0 - 100.0 * k as f64,
                        vertical_parameter: 2500.0,
                        vertical_load: 9.0,
                        wind_pressure: 600.0,
                    })
                    .collect();
                for r in &mut p.obstacles.rules {
                    r.conditions = if cases == 0 {
                        vec![Condition::Design]
                    } else {
                        (0..cases).map(Condition::Case).collect()
                    };
                }
                let t = std::time::Instant::now();
                let r = spot(&p, &crate::default_budget());
                println!(
                    "targets {n}, cases {cases}: {:.2?} ({}; {:?})",
                    t.elapsed(),
                    r.as_ref().map_or(0, |r| r.structures.len()),
                    r.as_ref()
                        .map(|r| (r.obstacle_requirements, r.total))
                        .map_err(ToString::to_string)
                );
            }
        }
    }

    /// The dynamic programme with obstacles against every placement.
    #[test]
    fn matches_exhaustive_search_with_obstacles() {
        for seed in 0..6u64 {
            let p = problem(seed, 30);
            let inner: Vec<f64> = (1..8).map(|k| k as f64 * 75.0).collect();
            let mut best: Option<f64> = None;
            for code in 0..4usize.pow(7) {
                let mut placement = vec![(0.0, 0)];
                let mut c = code;
                for &s in &inner {
                    if c % 4 > 0 {
                        placement.push((s, c % 4 - 1));
                    }
                    c /= 4;
                }
                placement.push((600.0, 0));
                if let Ok(r) = p.evaluate(&placement) {
                    best = Some(best.map_or(r.total, |b: f64| b.min(r.total)));
                }
            }
            match (spot(&p, &crate::default_budget()), best) {
                (Ok(r), Some(b)) => {
                    assert!(
                        (r.total - b).abs() < 1e-9,
                        "seed {seed}: {} vs {b}",
                        r.total
                    );
                    assert!(
                        r.spans
                            .iter()
                            .all(|s| s.obstacle.is_none_or(|h| h.margin >= -1e-9))
                    );
                }
                (Err(crate::SpotError::Infeasible(_)), None) => {}
                (r, b) => panic!("seed {seed}: {r:?} vs {b:?}"),
            }
        }
    }

    #[test]
    fn the_cap_is_outside_its_circle() {
        let cap = cap_vertices();
        assert!((cap[0].0 + 1.0).abs() < 1e-12 && (cap[SIDES / 2 - 1].0 - 1.0).abs() < 1e-12);
        // Every edge's midpoint at the apothem 1 (the circle inside).
        for e in cap.windows(2) {
            let mid = ((e[0].0 + e[1].0) / 2.0, (e[0].1 + e[1].1) / 2.0);
            assert!((mid.0.hypot(mid.1) - 1.0).abs() < 1e-12);
            assert!(e[1].0 > e[0].0);
        }
    }
}
