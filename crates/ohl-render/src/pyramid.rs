// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Levels of detail in tiles as large as they are coarse (2026-12-17):
//! the layers that cover a whole country's network.
//!
//! A [`crate::lod::ChunkSet`] holds every level of a layer in the same
//! small tiles: from afar a network of thousands of kilometres is
//! thousands of tiles to look at and to draw one by one in every frame.
//! A [`Pyramid`] draws each level in tiles of its own size, each tile of a
//! coarse level holding those of the next finer one: a frame goes down
//! from the coarsest tiles, only into those in view and near enough, so it
//! costs what is seen, not what there is.
//!
//! A tile not built yet is drawn at the coarser tile over it, else by the
//! finer ones under it already built: the view never waits and shows no
//! hole where something is built. After [`Pyramid::reset`] (the layer
//! changed) the tiles of before are drawn until those that replace them
//! are there.
//!
//! Display only: the engineering model is never simplified.

use std::collections::HashMap;
use std::hash::Hash;

use crate::lod::{Frustum, PlanStats, Wanted};
use crate::{Bounds, GpuScene};

/// The levels of detail of a [`Pyramid`]: 0 full detail to 3 the overview.
pub const DETAILS: usize = 4;

/// When a layer is drawn and at which level of detail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    /// Tiles farther from the eye than this are not drawn, m.
    pub render_distance: f64,
    /// Distance from which level 1, 2 and 3 are drawn, m (infinite: never
    /// coarser than the level before).
    pub from: [f64; DETAILS - 1],
}

/// A tile of one level: its bounds, the tiles of the next finer level in
/// it, and whether it draws anything itself (else only a way to those in
/// it).
#[derive(Debug, Clone)]
pub struct Cell<K> {
    /// The tile.
    pub key: K,
    /// Level of detail.
    pub level: usize,
    /// What it holds lies within.
    pub bounds: Bounds,
    /// The tiles of the next finer level in it.
    pub children: Vec<K>,
}

#[derive(Debug)]
struct Node<K> {
    level: usize,
    bounds: Bounds,
    children: Vec<K>,
    /// The tiles of full detail in it (itself, at level 0).
    finest: usize,
    scene: Option<GpuScene>,
    /// The scene is of before the last [`Pyramid::reset`]: drawn until it
    /// is built again.
    old: bool,
    /// The plan it was last drawn at.
    used: u64,
}

/// The tiles of one layer and what of them is on the GPU.
#[derive(Debug)]
pub struct Pyramid<K> {
    nodes: HashMap<K, Node<K>>,
    /// The tiles of the coarsest level.
    roots: Vec<K>,
    drawn: Vec<K>,
    plans: u64,
    /// Statistics of the last plan, counted in the tiles of full detail: a
    /// coarse tile drawn counts for those it stands for.
    pub stats: PlanStats,
    finest: usize,
}

/// The tiles of a [`Pyramid`] laid out ([`Pyramid::layout`]), nothing of
/// them built.
#[derive(Debug)]
pub struct Layout<K> {
    nodes: HashMap<K, Node<K>>,
    roots: Vec<K>,
    finest: usize,
}

impl<K> Default for Pyramid<K> {
    fn default() -> Self {
        Self {
            nodes: HashMap::new(),
            roots: Vec::new(),
            drawn: Vec::new(),
            plans: 0,
            stats: PlanStats::default(),
            finest: 0,
        }
    }
}

/// Bytes of a layer kept on the GPU: above it the tiles not drawn for the
/// longest go (those drawn stay, whatever they take).
const KEPT_BYTES: u64 = 384 << 20;

impl<K: Eq + Hash + Clone + Ord> Pyramid<K> {
    /// The tiles `cells`; what was built before is drawn until it is built
    /// again (a tile gone: no longer).
    pub fn reset(&mut self, cells: impl IntoIterator<Item = Cell<K>>) {
        let before = self.reset_to(Self::layout(cells));
        drop(before);
    }

    /// The tiles `cells` laid out for [`Pyramid::reset_to`]: on any thread
    /// (2026-12-20: 150 ms on a country's network).
    pub fn layout(cells: impl IntoIterator<Item = Cell<K>>) -> Layout<K> {
        let mut p = Self::default();
        let mut inside: std::collections::HashSet<K> = std::collections::HashSet::new();
        for c in cells {
            p.finest += usize::from(c.level == 0);
            inside.extend(c.children.iter().cloned());
            p.nodes.insert(
                c.key,
                Node {
                    level: c.level,
                    bounds: c.bounds,
                    children: c.children,
                    finest: usize::from(c.level == 0),
                    old: false,
                    scene: None,
                    used: 0,
                },
            );
        }
        p.roots = p
            .nodes
            .keys()
            .filter(|k| !inside.contains(k))
            .cloned()
            .collect();
        p.roots.sort();
        let roots = p.roots.clone();
        for k in &roots {
            p.count(k);
        }
        Layout {
            nodes: p.nodes,
            roots: p.roots,
            finest: p.finest,
        }
    }

    /// The tiles of `layout` ([`Pyramid::reset`] in two steps): what was
    /// built before is drawn until it is built again (a tile gone: no
    /// longer). What is let go is handed back, to be freed elsewhere: the
    /// tiles of before, whole, but the scenes carried over (only the tiles
    /// built are looked at; 2026-12-21: the tiles of before freed one by
    /// one here took 120–190 ms on a country's network).
    pub fn reset_to(&mut self, layout: Layout<K>) -> Layout<K> {
        let Layout {
            mut nodes,
            roots,
            finest,
        } = layout;
        let mut before = std::mem::take(&mut self.nodes);
        for (k, b) in before.iter_mut().filter(|(_, b)| b.scene.is_some()) {
            if let Some(n) = nodes.get_mut(k).filter(|n| n.level == b.level) {
                n.used = b.used;
                n.old = true;
                n.scene = b.scene.take();
            }
        }
        self.nodes = nodes;
        self.drawn.clear();
        self.finest = finest;
        let roots_before = std::mem::replace(&mut self.roots, roots);
        self.stats = PlanStats::default();
        Layout {
            nodes: before,
            roots: roots_before,
            finest: 0,
        }
    }

    /// The tiles of full detail in tile `key`, kept with it.
    fn count(&mut self, key: &K) -> usize {
        let Some(n) = self.nodes.get(key) else {
            return 0;
        };
        if n.level == 0 {
            return n.finest;
        }
        let children = n.children.clone();
        let finest = children.iter().map(|c| self.count(c)).sum();
        if let Some(n) = self.nodes.get_mut(key) {
            n.finest = finest;
        }
        finest
    }

    /// Every tile built again (another detail), drawn as it is until then.
    pub fn outdated(&mut self) {
        for n in self.nodes.values_mut() {
            n.old = n.scene.is_some();
        }
    }

    /// Whether it has no tiles.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Picks the tiles drawn in this frame; returns those to build: those
    /// where nothing is drawn meanwhile first, then the nearest.
    pub fn plan(&mut self, frustum: &Frustum, rule: &Rule) -> Vec<Wanted<K>> {
        self.plans += 1;
        let mut walk = Walk {
            nodes: &self.nodes,
            frustum,
            rule,
            drawn: std::mem::take(&mut self.drawn),
            wanted: Vec::new(),
        };
        walk.drawn.clear();
        for k in &self.roots {
            walk.visit(k);
        }
        let Walk {
            drawn, mut wanted, ..
        } = walk;
        let mut stats = PlanStats {
            chunks: self.finest,
            pending: wanted.len(),
            ..PlanStats::default()
        };
        for k in &drawn {
            let n = self.nodes.get_mut(k).expect("drawn");
            n.used = self.plans;
            stats.drawn[n.level] += n.finest;
        }
        self.drawn = drawn;
        self.stats = stats;
        wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.distance.total_cmp(&b.1.distance)));
        wanted.into_iter().map(|w| w.1).collect()
    }

    /// Keeps tile `key` as built now (drawn from the next plan); the tiles
    /// not drawn for the longest go when the layer takes too much.
    pub fn insert(&mut self, key: &K, scene: GpuScene) {
        if let Some(n) = self.nodes.get_mut(key) {
            n.scene = Some(scene);
            n.old = false;
            n.used = self.plans;
        }
        if self.plans.is_multiple_of(32) {
            self.let_go(KEPT_BYTES);
        }
    }

    /// Drops the tiles not drawn for the longest until at most `bytes` are
    /// held (never those drawn at the last plan).
    pub fn let_go(&mut self, bytes: u64) {
        let mut held: u64 = self.scenes().map(GpuScene::bytes).sum();
        if held <= bytes {
            return;
        }
        let mut idle: Vec<(u64, K)> = self
            .nodes
            .iter()
            .filter(|(_, n)| n.scene.is_some() && n.used < self.plans)
            .map(|(k, n)| (n.used, k.clone()))
            .collect();
        idle.sort();
        // (A quarter more, so that it is not done again at every tile.)
        for (_, k) in idle {
            if held <= bytes / 4 * 3 {
                break;
            }
            if let Some(s) = self.nodes.get_mut(&k).and_then(|n| n.scene.take()) {
                held -= s.bytes();
            }
        }
    }

    /// The tiles to draw, as the last plan says.
    pub fn drawn(&self) -> impl Iterator<Item = &GpuScene> {
        self.drawn
            .iter()
            .filter_map(|k| self.nodes.get(k).and_then(|n| n.scene.as_ref()))
    }

    /// The tiles drawn at the last plan, each with its level.
    pub fn shown(&self) -> impl Iterator<Item = (&K, usize)> {
        self.drawn
            .iter()
            .filter_map(|k| Some((k, self.nodes.get(k)?.level)))
    }

    /// Everything on the GPU.
    pub fn scenes(&self) -> impl Iterator<Item = &GpuScene> {
        self.nodes.values().filter_map(|n| n.scene.as_ref())
    }
}

/// A plan being made.
struct Walk<'a, K> {
    nodes: &'a HashMap<K, Node<K>>,
    frustum: &'a Frustum,
    rule: &'a Rule,
    drawn: Vec<K>,
    /// With each, whether something is drawn in its place meanwhile.
    wanted: Vec<(bool, Wanted<K>)>,
}

impl<K: Eq + Hash + Clone> Walk<'_, K> {
    /// Draws what of tile `key` is seen; false where something is missing.
    fn visit(&mut self, key: &K) -> bool {
        let Some(n) = self.nodes.get(key) else {
            return true;
        };
        let distance = self.frustum.distance(&n.bounds);
        if distance > self.rule.render_distance || !self.frustum.sees(&n.bounds) {
            return true;
        }
        if n.level > 0 && distance < self.rule.from[n.level - 1] {
            // Near: the finer tiles in it.
            let (start, first) = (self.drawn.len(), self.wanted.len());
            let mut all = true;
            for c in &n.children {
                all &= self.visit(c);
            }
            if all {
                return true;
            }
            if n.scene.is_some() {
                // Until they are all there, this one.
                self.drawn.truncate(start);
                self.drawn.push(key.clone());
                for w in &mut self.wanted[first..] {
                    w.0 = true;
                }
                return true;
            }
            return false;
        }
        if n.scene.is_some() && !n.old {
            self.drawn.push(key.clone());
            return true;
        }
        let covered = if n.scene.is_some() {
            self.drawn.push(key.clone());
            true
        } else {
            self.finer(n)
        };
        self.wanted.push((
            covered,
            Wanted {
                key: key.clone(),
                level: n.level,
                distance,
            },
        ));
        covered
    }

    /// Draws the finer tiles built in `n`, whose own is not; whether they
    /// cover it.
    fn finer(&mut self, n: &Node<K>) -> bool {
        if n.children.is_empty() {
            return false;
        }
        let nodes = self.nodes;
        let mut all = true;
        for c in &n.children {
            let Some(m) = nodes.get(c) else {
                continue;
            };
            if !self.frustum.sees(&m.bounds) {
                continue;
            }
            if m.scene.is_some() {
                self.drawn.push(c.clone());
            } else {
                all &= self.finer(m);
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, Scene};

    /// Tiles of 1 km in a row of `n`, a coarser one over each ten, one
    /// over all.
    fn cells(n: u32) -> Vec<Cell<(usize, u32)>> {
        let bounds = |from: u32, to: u32| Bounds {
            min: [f64::from(from) * 1e3, 0.0, 0.0],
            max: [f64::from(to) * 1e3, 10.0, 30.0],
        };
        let mut out: Vec<Cell<(usize, u32)>> = (0..n)
            .map(|k| Cell {
                key: (0, k),
                level: 0,
                bounds: bounds(k, k + 1),
                children: Vec::new(),
            })
            .collect();
        for k in 0..n.div_ceil(10) {
            let to = (10 * k + 10).min(n);
            out.push(Cell {
                key: (1, k),
                level: 1,
                bounds: bounds(10 * k, to),
                children: (10 * k..to).map(|c| (0, c)).collect(),
            });
        }
        out.push(Cell {
            key: (2, 0),
            level: 2,
            bounds: bounds(0, n),
            children: (0..n.div_ceil(10)).map(|c| (1, c)).collect(),
        });
        out
    }

    fn seen(x: f64, distance: f64) -> Frustum {
        Frustum::new(
            &Camera {
                target: [x, 0.0, 0.0],
                distance,
                yaw: (-90f64).to_radians(),
                pitch: 20f64.to_radians(),
                fov_y: 45f64.to_radians(),
                exaggeration: 1.0,
                ortho: false,
            },
            1.5,
        )
    }

    const RULE: Rule = Rule {
        render_distance: f64::INFINITY,
        from: [5e3, 50e3, f64::INFINITY],
    };

    fn scene(device: &wgpu::Device) -> GpuScene {
        let mut s = Scene::new([0.0; 3]);
        s.polyline(&[[0.0; 3], [1.0, 0.0, 0.0]], [255; 4], 1.0);
        GpuScene::new(device, &s)
    }

    /// Every tile of full detail in view is drawn once, by itself or by a
    /// tile over it; never two over each other; nothing is missing once a
    /// coarse tile is built, while the finer ones are.
    #[test]
    fn what_is_in_view_is_drawn_once_and_without_holes() {
        let Ok((device, _)) = crate::headless_device() else {
            return;
        };
        let mut p = Pyramid::default();
        p.reset(cells(200));
        let far = seen(100e3, 400e3);
        let wanted = p.plan(&far, &RULE);
        assert_eq!(wanted.len(), 1, "from afar one tile");
        assert_eq!(p.drawn().count(), 0);
        p.insert(&wanted[0].key, scene(&device));
        assert!(p.plan(&far, &RULE).is_empty());
        assert_eq!(p.stats.drawn, [0, 0, 200, 0]);
        // Near: the coarse tile until those in view are built.
        let near = seen(100e3, 2e3);
        let wanted = p.plan(&near, &RULE);
        assert!(wanted.len() > 1 && wanted.len() < 40, "{}", wanted.len());
        assert!(wanted.iter().any(|w| w.level == 0));
        assert_eq!(p.stats.drawn, [0, 0, 200, 0]);
        let mut left = wanted.len();
        while let Some(w) = p.plan(&near, &RULE).first().cloned() {
            p.insert(&w.key, scene(&device));
            left -= 1;
            // No tile drawn lies in another one drawn.
            let shown: Vec<(usize, u32)> = p.shown().map(|(k, _)| *k).collect();
            for (l, k) in &shown {
                assert!(*l == 2 || !shown.contains(&(2, 0)));
                assert!(*l != 0 || !shown.contains(&(1, k / 10)));
            }
            assert!(!shown.is_empty());
        }
        assert_eq!(left, 0);
        assert!(p.stats.drawn[0] > 0 && p.stats.drawn[2] == 0);
        // Back to afar at once; changed: drawn as before until built again.
        assert!(p.plan(&far, &RULE).is_empty());
        p.reset(cells(200));
        assert_eq!(p.plan(&far, &RULE).len(), 1);
        assert_eq!(p.stats.drawn, [0, 0, 200, 0]);
        // What is not drawn goes first when the layer takes too much.
        p.let_go(0);
        assert_eq!(p.scenes().count(), 1);
    }

    /// A reset in two steps keeps the scenes of the tiles still there
    /// (drawn until built again) and hands back every tile of before, with
    /// the scenes of those gone, to be freed elsewhere.
    #[test]
    fn a_reset_keeps_the_tiles_still_there_and_hands_back_the_rest() {
        let Ok((device, _)) = crate::headless_device() else {
            return;
        };
        let mut p = Pyramid::default();
        p.reset(cells(200));
        // Built around 150 km: tiles on both sides of what stays.
        let near = seen(150e3, 2e3);
        while let Some(w) = p.plan(&near, &RULE).first().cloned() {
            p.insert(&w.key, scene(&device));
        }
        let far = seen(100e3, 400e3);
        for w in p.plan(&far, &RULE) {
            p.insert(&w.key, scene(&device));
        }
        let built: Vec<(usize, u32)> = p
            .nodes
            .iter()
            .filter(|(_, n)| n.scene.is_some())
            .map(|(k, _)| *k)
            .collect();
        let new = cells(150);
        let stays = |k: &(usize, u32)| new.iter().any(|c| c.key == *k);
        let (kept, gone): (Vec<_>, Vec<_>) = built.iter().partition(|k| stays(k));
        assert!(!kept.is_empty() && !gone.is_empty(), "{built:?}");
        let back = p.reset_to(Pyramid::layout(new));
        // Every tile of before handed back, the scenes of those gone with
        // them, none of those still there.
        assert_eq!(back.nodes.len(), 200 + 20 + 1);
        for k in &gone {
            assert!(back.nodes[k].scene.is_some(), "{k:?}");
        }
        assert_eq!(
            back.nodes.values().filter(|n| n.scene.is_some()).count(),
            gone.len()
        );
        // Those still there drawn until built again.
        assert_eq!(p.scenes().count(), kept.len());
        for k in &kept {
            assert!(p.nodes[k].old && p.nodes[k].scene.is_some(), "{k:?}");
        }
        assert_eq!(p.finest, 150);
        assert_eq!(p.roots, vec![(2, 0)]);
        let wanted = p.plan(&far, &RULE);
        assert_eq!(wanted.len(), 1);
        assert_eq!(
            p.stats.drawn,
            [0, 0, 150, 0],
            "the root of before drawn meanwhile"
        );
    }
}
