// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The 3D view's layers in chunks (ADR-0006, ADR-0008): what of a layer
//! lies in each 256 m tile of the project grid, and its geometry at a
//! level of detail ([`crate::lod`]).
//!
//! - **Terrain**: level 0 the TIN's triangles (by centroid); levels 1 and
//!   2 a regular grid of the surface's heights at the row's spacing.
//! - **LiDAR** held in memory: level 0 every point shown; levels 1 and 2
//!   a share of them (every n-th, the same points every time). A point
//!   cloud of the project or a COPC file is streamed by node instead
//!   ([`crate::octree`]).
//! - **Drawings** (DXF): level 0 every vertex and point; levels 1 and 2
//!   the lines simplified to the row's tolerance (Douglas–Peucker), lines
//!   and points smaller left out. Lines are cut where they cross tiles.
//! - **Structures, wires, other cases, project lines** (the network): the
//!   layers' structures and wires **by reference** ([`Net`]), by anchor;
//!   what they are drawn with at a level ([`crate::scene::Prim`]) is made
//!   when a tile of it is built. Wires are thinned at levels 1 and 2 and
//!   straight at level 3, the overview. Each level has tiles as large as
//!   it is coarse ([`NET_TILES`], [`ohl_render::pyramid`]), so a whole
//!   country is a few dozen tiles from afar. The solids of members and
//!   poles (`near`) are built apart, drawn within the solids distance
//!   whatever the level.
//!
//! An index is made when its layer changes (an edit, another weather
//! case); chunks are built from it when the view needs them.

use std::collections::HashMap;
use std::sync::Arc;

use ohl_core::grid::{Grid, Tile};
use ohl_render::pyramid::{Cell, DETAILS};
use ohl_render::{Bounds, Scene};

use crate::lod::{DetailKind, LodRow};
use crate::model::Model;
use crate::scene::{self, Detail, Layer, StructureMaker, Structures, WireItem, WireMaker, grow};

/// What a chunk of the network holds while the index is made: its box, the
/// places of its structures and wires, the box of their solids.
type Held = (Bounds, [Vec<u32>; 2], Option<Bounds>);

/// What a chunk holds.
#[derive(Debug)]
enum Content {
    /// Structures and wires: their places in the index's [`Net`]; what
    /// the solids of those that have some lie within.
    Net {
        structures: Vec<u32>,
        wires: Vec<u32>,
        near: Option<Bounds>,
    },
    /// TIN triangles (their numbers in the index's ground).
    Triangles(Arc<Vec<u32>>),
    /// Triangles of other surfaces: (surface, triangle indices).
    Others(Vec<(usize, Vec<u32>)>),
    /// LiDAR points (indices into the model's points).
    Points(Vec<u32>),
    /// Drawing lines (pieces within the tile) and points, with colours.
    Lines(Vec<Line>, Vec<Dot>),
}

/// A polyline of a drawing and its colour.
type Line = (Vec<[f64; 3]>, [u8; 4]);
/// A point of a drawing and its colour.
type Dot = ([f64; 3], [u8; 4]);

/// A chunk's LiDAR points drawn: its bounds, the indices of its points
/// into the model's, the stride (those of an index divisible by it).
pub type PointsDrawn<'a> = (Bounds, &'a [u32], usize);

/// Of a LiDAR chunk's points, those whose index (into the model's
/// points) is divisible by this are drawn at `level`: all at level 0, the
/// row's share (%) at levels 1 and 2.
pub fn points_stride(level: usize, row: &LodRow) -> usize {
    if level == 0 {
        1
    } else {
        (100.0 / row.detail[level.clamp(1, 2) - 1]).round().max(1.0) as usize
    }
}

/// The grid's level of the tiles of each level of detail of the network's
/// layers: 256 m, 1 km, 8 km and, for the overview, 65 km.
pub const NET_TILES: [i8; DETAILS] = [0, 2, 5, 8];

/// What a layer of the network draws, by reference into the model: the
/// index of a country's network is made in milliseconds and holds no
/// geometry; what a tile draws is made when the tile is built.
#[derive(Debug)]
struct Net {
    structures: Structures,
    wires: Vec<WireItem>,
    /// The weather case and whether the cases shown are drawn.
    case: usize,
    shown: bool,
    /// What the references are into: the line's version, the solves'
    /// serials, the routes worked on. Others: nothing is made from them
    /// ([`ChunkIndex::current`]).
    of: Solutions,
    /// The tiles of the coarser levels, and those in each.
    tiles: HashMap<Tile, (Bounds, Vec<Tile>)>,
}

/// What an index's references are into ([`Net::of`]).
type Solutions = (u64, std::collections::BTreeSet<String>, Vec<(u64, usize)>);

fn solutions(model: &Model) -> Solutions {
    (
        model.line_version,
        model.work_routes.clone(),
        model
            .cases
            .iter()
            .chain([&model.own.solved])
            .map(|c| (c.serial, c.shapes.len()))
            .collect(),
    )
}

/// A layer split into the tiles of the grid.
#[derive(Debug)]
pub struct ChunkIndex {
    grid: Grid,
    chunks: HashMap<Tile, (Bounds, Content)>,
    /// The TIN, for terrain chunks.
    mesh: Option<Arc<ohl_terrain::Terrain>>,
    /// The network's layers: what is drawn.
    net: Option<Net>,
}

/// Both boxes' bounds.
fn union(a: &Bounds, b: &Bounds) -> Bounds {
    Bounds {
        min: [0, 1, 2].map(|k| a.min[k].min(b.min[k])),
        max: [0, 1, 2].map(|k| a.max[k].max(b.max[k])),
    }
}

/// Lowest and highest (x, y, z) of points.
fn extent(pts: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    pts.iter().fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(lo, hi), p| {
            (
                [0, 1, 2].map(|k| lo[k].min(p[k])),
                [0, 1, 2].map(|k| hi[k].max(p[k])),
            )
        },
    )
}

/// A polyline simplified (Douglas–Peucker): no point of it farther than
/// `tol` from the result; the ends kept.
pub fn simplify(pts: &[[f64; 3]], tol: f64) -> Vec<[f64; 3]> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let dist = |p: [f64; 3], a: [f64; 3], b: [f64; 3]| {
        let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
        let t = if len2 > 0.0 {
            ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = [ap[0] - t * ab[0], ap[1] - t * ab[1], ap[2] - t * ab[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    // Ranges to look at (no recursion: long lines).
    let mut stack = vec![(0, pts.len() - 1)];
    while let Some((i, j)) = stack.pop() {
        let (mut far, mut at) = (0.0, 0);
        for k in i + 1..j {
            let d = dist(pts[k], pts[i], pts[j]);
            if d > far {
                (far, at) = (d, k);
            }
        }
        if far > tol {
            keep[at] = true;
            stack.push((i, at));
            stack.push((at, j));
        }
    }
    pts.iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

impl ChunkIndex {
    /// The chunks of `layer` (one of [`crate::lod::CHUNKED`]) for weather
    /// case `case`.
    ///
    /// Expected cost: one pass over the layer's content (5 million TIN
    /// triangles: ~0.5 s in release; wires: as drawing them).
    pub fn new(model: &Model, layer: Layer, case: usize) -> Self {
        let grid = Grid::default();
        let tile = |p: [f64; 3]| grid.tile_at(0, [p[0], p[1]]);
        let mut bounds: HashMap<Tile, Option<Bounds>> = HashMap::new();
        let mut mesh = None;
        let chunks: HashMap<Tile, Content> = match layer {
            Layer::Surfaces => {
                let mut by: HashMap<Tile, Vec<(usize, Vec<u32>)>> = HashMap::new();
                for (s, o) in model.other_surfaces.iter().enumerate() {
                    let pts = o.terrain.points();
                    for (k, t) in o.terrain.triangles().iter().enumerate() {
                        let [a, b, c] = t.map(|i| pts[i as usize]);
                        let centre = [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0);
                        let key = tile(centre);
                        let list = by.entry(key).or_default();
                        match list.last_mut() {
                            Some((j, v)) if *j == s => v.push(k as u32),
                            _ => list.push((s, vec![k as u32])),
                        }
                        let bb = bounds.entry(key).or_default();
                        for p in [a, b, c] {
                            grow(bb, p);
                        }
                    }
                }
                by.into_iter()
                    .map(|(k, v)| (k, Content::Others(v)))
                    .collect()
            }
            Layer::Ground => {
                let Some(g) = &model.ground else {
                    return Self::empty(grid);
                };
                let tiles = match &model.ground_tiles {
                    Some(t) if Arc::ptr_eq(&t.whole, g) => t.clone(),
                    _ => Arc::new(GroundTiles::of(g.clone())),
                };
                mesh = Some(tiles.of.clone());
                bounds.extend(tiles.by.iter().map(|(k, (_, b))| (*k, *b)));
                tiles
                    .by
                    .iter()
                    .map(|(k, (v, _))| (*k, Content::Triangles(v.clone())))
                    .collect()
            }
            Layer::Points => {
                let mut by: HashMap<Tile, Vec<u32>> = HashMap::new();
                for (k, (q, c)) in model.points.iter().enumerate() {
                    if model.hidden_classes.contains(c)
                        || scene::class_color(&model.scheme, *c).is_none()
                    {
                        continue;
                    }
                    let p = crate::selection::lidar_xyz(model, q);
                    let key = tile(p);
                    by.entry(key).or_default().push(k as u32);
                    grow(bounds.entry(key).or_default(), p);
                }
                by.into_iter()
                    .map(|(k, v)| (k, Content::Points(v)))
                    .collect()
            }
            Layer::Drawings => {
                let mut by: HashMap<Tile, (Vec<Line>, Vec<Dot>)> = HashMap::new();
                for d in &model.backgrounds.drawings {
                    if model
                        .hidden_backgrounds
                        .contains(&crate::backgrounds::drawing_key(&d.info.name))
                    {
                        continue;
                    }
                    let off: Vec<bool> = d.drawing.layers.iter().map(|l| l.off).collect();
                    let hidden = |layer: u32| off.get(layer as usize).copied().unwrap_or(false);
                    for l in &d.drawing.lines {
                        if hidden(l.layer) || l.points.len() < 2 {
                            continue;
                        }
                        let c = [l.color[0], l.color[1], l.color[2], 255];
                        let mut pts = l.points.clone();
                        if l.closed {
                            pts.push(pts[0]);
                        }
                        // Cut where it crosses into another tile (the
                        // crossing segment in both pieces' tiles: the
                        // first).
                        let mut piece = vec![pts[0]];
                        let mut at = tile(pts[0]);
                        for &p in &pts[1..] {
                            piece.push(p);
                            let t = tile(p);
                            if t != at {
                                let done = std::mem::replace(&mut piece, vec![p]);
                                for q in &done {
                                    grow(bounds.entry(at).or_default(), *q);
                                }
                                by.entry(at).or_default().0.push((done, c));
                                at = t;
                            }
                        }
                        if piece.len() >= 2 {
                            for q in &piece {
                                grow(bounds.entry(at).or_default(), *q);
                            }
                            by.entry(at).or_default().0.push((piece, c));
                        }
                    }
                    for m in &d.drawing.points {
                        if !hidden(m.layer) {
                            let t = tile(m.at);
                            grow(bounds.entry(t).or_default(), m.at);
                            by.entry(t)
                                .or_default()
                                .1
                                .push((m.at, [m.color[0], m.color[1], m.color[2], 255]));
                        }
                    }
                }
                by.into_iter()
                    .map(|(k, (l, p))| (k, Content::Lines(l, p)))
                    .collect()
            }
            _ => return Self::net(model, layer, case, grid),
        };
        Self {
            grid,
            chunks: chunks
                .into_iter()
                .filter_map(|(k, c)| Some((k, (bounds.remove(&k).flatten()?, c))))
                .collect(),
            mesh,
            net: None,
        }
    }

    /// The index of a layer of the network.
    ///
    /// Expected cost: one pass over the sections, the structures and the
    /// spans' points (their bounds).
    fn net(model: &Model, layer: Layer, case: usize, grid: Grid) -> Self {
        let shown = layer != Layer::OtherCases;
        let mut structures = Structures::default();
        let mut wires: Vec<WireItem> = Vec::new();
        let mut by: HashMap<Tile, Held> = HashMap::new();
        let mut put = |at: [f64; 2], b: Bounds, kind: usize, k: usize, near: Option<Bounds>| {
            let t = by
                .entry(grid.tile_at(0, at))
                .or_insert_with(|| (b, Default::default(), None));
            t.0 = union(&t.0, &b);
            t.1[kind].push(k as u32);
            t.2 = match (t.2, near) {
                (Some(a), Some(b)) => Some(union(&a, &b)),
                (a, b) => a.or(b),
            };
        };
        let span = crate::perf::span("chunks: structures, wires");
        match layer {
            Layer::Structures => {
                let _s = crate::perf::span("chunks: structures");
                structures = Structures::new(model, &model.line, &model.cases, case, None);
            }
            // The other project lines: their lines are cut to what differs
            // for the drawing only, so what they draw is made now.
            Layer::OtherLines => {
                wires = scene::prims(model, layer, case)
                    .into_iter()
                    .map(WireItem::Made)
                    .collect();
            }
            _ => {}
        }
        // (The structures' layer holds no wires: no wire maker for it.)
        let maker = (layer != Layer::Structures).then(|| {
            let _s = crate::perf::span("chunks: wire maker");
            WireMaker::new(model, &model.line, &model.cases, case, shown, None)
        });
        if let Some(maker) = &maker
            && matches!(layer, Layer::Wires | Layer::OtherCases)
        {
            let _s = crate::perf::span("chunks: wire items");
            wires = maker.items(case, shown);
        }
        drop(span);
        let _span = crate::perf::span("chunks: placed in tiles");
        for (k, s) in structures.items.iter().enumerate() {
            put(s.anchor, s.bounds, 0, k, s.near);
        }
        // Where each wire lies, found on every core (2026-12-19: 74 ms on
        // one for the wires of a country network), put in the tiles in
        // their order as before.
        let placed = maker
            .as_ref()
            .map(|m| crate::scene::placed_on_every_core(m.placer(), &wires))
            .unwrap_or_default();
        for (k, (w, p)) in wires.iter().zip(&placed).enumerate() {
            if let Some((at, b)) = *p {
                put(
                    at,
                    b,
                    1,
                    k,
                    matches!(w, WireItem::Made(p) if p.near).then_some(b),
                );
            }
        }
        drop(maker);
        drop(_span);
        let _span = crate::perf::span("chunks: coarser tiles");
        // The tiles of the coarser levels.
        let mut tiles: HashMap<Tile, (Bounds, Vec<Tile>)> = HashMap::new();
        let mut under: Vec<(Tile, Bounds)> = by.iter().map(|(t, c)| (*t, c.0)).collect();
        under.sort_by_key(|t| t.0);
        for up in NET_TILES.windows(2) {
            let mut over: Vec<Tile> = Vec::new();
            for (t, b) in &under {
                let key = (up[0]..up[1]).fold(*t, |t, _| t.parent());
                let e = tiles.entry(key).or_insert_with(|| {
                    over.push(key);
                    (*b, Vec::new())
                });
                e.0 = union(&e.0, b);
                e.1.push(*t);
            }
            under = over.into_iter().map(|t| (t, tiles[&t].0)).collect();
        }
        Self {
            grid,
            chunks: by
                .into_iter()
                .map(|(t, (b, [structures, wires], near))| {
                    (
                        t,
                        (
                            b,
                            Content::Net {
                                structures,
                                wires,
                                near,
                            },
                        ),
                    )
                })
                .collect(),
            mesh: None,
            net: Some(Net {
                structures,
                wires,
                case,
                shown,
                of: solutions(model),
                tiles,
            }),
        }
    }

    /// The tiles of a layer of the network with those in them
    /// ([`ohl_render::pyramid`]); none: a layer in chunks of one size.
    pub fn cells(&self) -> Option<Vec<Cell<Tile>>> {
        let net = self.net.as_ref()?;
        let level = |t: &Tile| NET_TILES.iter().position(|l| *l == t.level).unwrap_or(0);
        Some(
            self.chunks
                .iter()
                .map(|(t, (b, _))| Cell {
                    key: *t,
                    level: 0,
                    bounds: *b,
                    children: Vec::new(),
                })
                .chain(net.tiles.iter().map(|(t, (b, under))| Cell {
                    key: *t,
                    level: level(t),
                    bounds: *b,
                    children: under.clone(),
                }))
                .collect(),
        )
    }

    /// Whether what it refers to is still what the model holds: else
    /// nothing is built from it, it is made again.
    pub fn current(&self, model: &Model) -> bool {
        let Some(net) = &self.net else {
            return true;
        };
        let (line, routes, solves) = &net.of;
        *line == model.line_version
            && *routes == model.work_routes
            && solves.len() == model.cases.len() + 1
            && solves
                .iter()
                .zip(model.cases.iter().chain([&model.own.solved]))
                .all(|(s, c)| *s == (c.serial, c.shapes.len()))
    }

    /// The tiles of 256 m in tile `t`.
    fn under(&self, t: &Tile, out: &mut Vec<Tile>) {
        match self.net.as_ref().and_then(|n| n.tiles.get(t)) {
            Some((_, under)) => under.iter().for_each(|u| self.under(u, out)),
            None => out.push(*t),
        }
    }

    /// Draws the structures and wires of tile `tile` (of any size) as
    /// `detail` says: at level 3 the overview, else made at their level.
    fn draw_net(&self, s: &mut Scene, model: &Model, tile: &Tile, detail: Detail, per_span: usize) {
        let Some(net) = &self.net else {
            return;
        };
        if !self.current(model) {
            return;
        }
        let mut tiles = Vec::new();
        self.under(tile, &mut tiles);
        let (line, cases) = (&model.line, &model.cases);
        let makers = crate::perf::span("chunk: makers");
        let structures = StructureMaker::new(model, line, cases, None, &net.structures);
        // (An index without wires, the structures' layer's: no wire maker.
        // Decided by what the index holds, not by a layer: the solids
        // within the solids distance are drawn for any index, the other
        // project lines' with their wires' items.)
        let wires = (!net.wires.is_empty())
            .then(|| WireMaker::new(model, line, cases, net.case, net.shown, None));
        drop(makers);
        let overview = detail == Detail::Level(DETAILS - 1);
        let (made_at, level) = match detail {
            Detail::Level(l) => {
                let l = l.min(DETAILS - 2);
                (Detail::Level(l), l)
            }
            d => (d, 0),
        };
        let mut prims = Vec::new();
        let _drawn = crate::perf::span("chunk: drawn");
        for t in &tiles {
            let Some((
                _,
                Content::Net {
                    structures: st,
                    wires: w,
                    ..
                },
            )) = self.chunks.get(t)
            else {
                continue;
            };
            for k in st {
                if let Some(item) = net.structures.items.get(*k as usize) {
                    structures.make(&mut prims, item, made_at);
                }
            }
            for k in w {
                let (Some(item), Some(wires)) = (net.wires.get(*k as usize), &wires) else {
                    continue;
                };
                if overview {
                    if let Some((ends, color, width)) = wires.overview(item) {
                        s.polyline(&ends, color, width);
                    }
                } else {
                    wires.make(&mut prims, item, made_at);
                }
            }
            let near = detail == Detail::Near;
            scene::draw_prims(s, prims.iter().filter(|p| p.near == near), level, per_span);
            prims.clear();
        }
    }

    fn empty(grid: Grid) -> Self {
        Self {
            grid,
            chunks: HashMap::new(),
            mesh: None,
            net: None,
        }
    }

    /// The chunks and their bounds.
    pub fn keys(&self) -> impl Iterator<Item = (Tile, Bounds)> + '_ {
        self.chunks.iter().map(|(k, (b, _))| (*k, *b))
    }

    /// Number of chunks.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// The LiDAR points chunk `tile` draws at `level` as `row` says: its
    /// bounds, and indices into the model's points of which those
    /// divisible by the stride are drawn ([`points_stride`]).
    pub fn points_drawn(&self, tile: &Tile, level: usize, row: &LodRow) -> Option<PointsDrawn<'_>> {
        match self.chunks.get(tile) {
            Some((b, Content::Points(v))) => Some((*b, v, points_stride(level, row))),
            _ => None,
        }
    }

    /// The chunks holding solids drawn by the solids distance (members
    /// with a library profile, poles at levels 2 and 3), and the bounds of
    /// these solids.
    pub fn near_keys(&self) -> impl Iterator<Item = (Tile, Bounds)> + '_ {
        self.chunks.iter().filter_map(|(k, (_, c))| match c {
            Content::Net { near: Some(b), .. } => Some((*k, *b)),
            _ => None,
        })
    }

    /// The structure whose foundation the ray from `from` along the unit
    /// direction `along` meets first among those of `tiles`, as their solids
    /// are drawn ([`Self::build_near`]), and how far from `from`.
    pub fn foundation_hit<'a>(
        &self,
        model: &Model,
        tiles: impl Iterator<Item = &'a Tile>,
        from: [f64; 3],
        along: [f64; 3],
        shows: &dyn Fn([f64; 3]) -> bool,
    ) -> Option<(f64, String)> {
        let net = self.net.as_ref().filter(|_| self.current(model))?;
        let under = &net.structures.foundations;
        if under.is_empty() {
            return None;
        }
        let (crs, terrain) = (
            crate::stands_on::crs_of(&model.line),
            model.ground.as_deref(),
        );
        let mut first: Option<(f64, u32)> = None;
        for t in tiles {
            let Some((_, Content::Net { structures, .. })) = self.chunks.get(t) else {
                continue;
            };
            for n in structures {
                let k = net.structures.items[*n as usize].index;
                let Some(s) = model.line.structures.get(k as usize) else {
                    continue;
                };
                if let Some(d) = under.hit(k, s, crs, terrain, from, along, shows)
                    && first.is_none_or(|x| d < x.0)
                {
                    first = Some((d, k));
                }
            }
        }
        first.map(|(d, k)| (d, model.line.structures[k as usize].id.clone()))
    }

    /// The solids of chunk `tile` drawn within the solids distance
    /// ([`crate::scene::Prim::near`]), at their own level 0, of what the
    /// index holds (the structures', the other project lines'); empty
    /// where it holds none.
    pub fn build_near(&self, model: &Model, tile: &Tile) -> Scene {
        let mut s = Scene::new(model.origin);
        self.draw_net(&mut s, model, tile, Detail::Near, usize::MAX);
        s
    }

    /// The geometry of chunk `tile` at `level`, as `row` says.
    pub fn build(
        &self,
        model: &Model,
        layer: Layer,
        tile: &Tile,
        level: usize,
        row: &LodRow,
    ) -> Scene {
        let mut s = Scene::new(model.origin);
        let detail = |level: usize| row.detail[level.clamp(1, 2) - 1];
        if self.net.is_some() {
            let per_span = if level == 0 {
                usize::MAX
            } else {
                detail(level).round() as usize
            };
            // (Solids go by the solids distance: [`Self::build_near`].)
            self.draw_net(&mut s, model, tile, Detail::Level(level), per_span);
            return s;
        }
        let Some((_, content)) = self.chunks.get(tile) else {
            return s;
        };
        match content {
            Content::Net { .. } => {}
            Content::Lines(lines, points) => {
                for (pts, c) in lines {
                    if level == 0 {
                        s.polyline(pts, *c, 1.0);
                        continue;
                    }
                    let tol = detail(level);
                    let (lo, hi) = extent(pts);
                    if (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]) < tol {
                        continue;
                    }
                    s.polyline(&simplify(pts, tol), *c, 1.0);
                }
                if level == 0 {
                    for (p, c) in points {
                        s.point(*p, *c, 3.0);
                    }
                }
            }
            Content::Points(points) => {
                let stride = points_stride(level, row);
                for &k in points {
                    if !(k as usize).is_multiple_of(stride) {
                        continue;
                    }
                    let (q, c) = &model.points[k as usize];
                    if let Some(col) = scene::class_color(&model.scheme, *c) {
                        let p = crate::selection::lidar_xyz(model, q);
                        s.point(p, [col[0], col[1], col[2], 255], 2.0);
                    }
                }
            }
            Content::Others(lists) => {
                for (k, tris) in lists {
                    let Some(o) = model.other_surfaces.get(*k) else {
                        continue;
                    };
                    if level == 0 {
                        let pts = o.terrain.points();
                        for &t in tris {
                            let [a, b, c] =
                                o.terrain.triangles()[t as usize].map(|i| pts[i as usize]);
                            s.triangle([a, b, c], [scene::tinted_color(a, b, c, o.color); 3]);
                        }
                    } else {
                        let area = self.grid.bounds(tile);
                        grid_surface(
                            &mut s,
                            &o.terrain,
                            area,
                            detail(level).max(0.5),
                            |a, b, c| scene::tinted_color(a, b, c, o.color),
                        );
                    }
                }
            }
            Content::Triangles(tris) if level == 0 => {
                if let Some(m) = &self.mesh {
                    for &k in tris.iter() {
                        let [a, b, c] = m.corners(k as usize);
                        s.triangle([a, b, c], [scene::ground_color(a, b, c); 3]);
                    }
                }
            }
            Content::Triangles(_) => {
                debug_assert_eq!(DetailKind::of(layer), DetailKind::Spacing);
                if let Some(g) = &self.mesh {
                    let area = self.grid.bounds(tile);
                    let step = detail(level).max(0.5);
                    grid_surface(&mut s, g, area, step, scene::ground_color);
                }
            }
        }
        s
    }
}

/// A ground's triangles by the tiles they are drawn in: made with the
/// ground, off the window's thread, where it is made in the background
/// ([`crate::model::Model::ground_tiles`]).
#[derive(Debug)]
pub struct GroundTiles {
    /// The ground ([`crate::model::Model::ground`]).
    pub whole: Arc<ohl_terrain::Terrain>,
    /// What of it was there when the tiles were made: what is drawn
    /// ([`crate::model::Model::ground_drawn`]).
    pub of: Arc<ohl_terrain::Terrain>,
    /// Per tile the triangles whose centre lies in it, in their order, and
    /// their bounds.
    by: HashMap<Tile, (Arc<Vec<u32>>, Option<Bounds>)>,
}

impl GroundTiles {
    /// The tiles of `ground`, on every core (some 0.1 µs per triangle on
    /// one).
    pub fn of(whole: Arc<ohl_terrain::Terrain>) -> Self {
        let ground = if whole.is_part() {
            Arc::new(whole.there())
        } else {
            whole.clone()
        };
        type Tiles = HashMap<Tile, (Vec<u32>, Option<Bounds>)>;
        let grid = Grid::default();
        // Each thread some parts of the ground, or a share of its one part.
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let per = ground.num_triangles().div_ceil(threads).max(10_000);
        let mut shares: Vec<(usize, usize, usize)> = Vec::new();
        for i in 0..ground.num_parts() {
            let n = ground.part_triangles(i).1.len();
            shares.extend((0..n).step_by(per).map(|from| (i, from, per.min(n - from))));
        }
        let parts = ohl_core::parallel::on_every_core(&shares, |&(i, from, n)| {
            let mut by = Tiles::new();
            let (first, corners) = ground.part_triangles(i);
            for (k, [a, b, c]) in corners.enumerate().skip(from).take(n) {
                let centre = [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0);
                let tile = grid.tile_at(0, [centre[0], centre[1]]);
                let (list, bb) = by.entry(tile).or_default();
                list.push((first + k) as u32);
                for p in [a, b, c] {
                    grow(bb, p);
                }
            }
            Ok::<_, std::convert::Infallible>(by)
        });
        let Ok(parts) = parts;
        let mut all = Tiles::new();
        for (key, (list, b)) in parts.into_iter().flatten() {
            let (held, bb) = all.entry(key).or_default();
            held.extend(list);
            *bb = match (*bb, b) {
                (Some(x), Some(y)) => Some(union(&x, &y)),
                (x, y) => x.or(y),
            };
        }
        let by = all
            .into_iter()
            .map(|(k, (list, b))| (k, (Arc::new(list), b)))
            .collect();
        Self {
            whole,
            of: ground,
            by,
        }
    }
}

/// A surface sampled on a regular grid of `step` over `area` (the coarse
/// levels of detail), each triangle shaded by `color`.
fn grid_surface(
    s: &mut Scene,
    g: &ohl_terrain::Terrain,
    area: ohl_core::grid::Bounds,
    step: f64,
    color: impl Fn([f64; 3], [f64; 3], [f64; 3]) -> [u8; 4],
) {
    let n = ((area.max[0] - area.min[0]) / step).ceil() as usize;
    let at = |i: usize, j: usize| {
        let (x, y) = (
            (area.min[0] + i as f64 * step).min(area.max[0]),
            (area.min[1] + j as f64 * step).min(area.max[1]),
        );
        g.height(x, y).map(|z| [x, y, z])
    };
    let heights: Vec<Vec<Option<[f64; 3]>>> = (0..=n)
        .map(|i| (0..=n).map(|j| at(i, j)).collect())
        .collect();
    for i in 0..n {
        for j in 0..n {
            let (Some(a), Some(b), Some(c), Some(d)) = (
                heights[i][j],
                heights[i + 1][j],
                heights[i + 1][j + 1],
                heights[i][j + 1],
            ) else {
                continue;
            };
            s.triangle([a, b, c], [color(a, b, c); 3]);
            s.triangle([a, c, d], [color(a, c, d); 3]);
        }
    }
}

/// The point cloud of a model: project file and cloud name.
pub fn cloud_of(model: &Model) -> Option<(std::path::PathBuf, Option<String>)> {
    let (file, name) = ohl_lidar::cloud_spec(model.cloud.as_ref()?);
    Some((file.to_path_buf(), name.map(str::to_owned)))
}
