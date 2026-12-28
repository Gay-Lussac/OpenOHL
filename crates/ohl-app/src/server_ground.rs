// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The aerial photos of the server joined over the ground of the 3D view
//! (roadmap O50).
//!
//! - **The ground** is the project's own height model where it has one,
//!   else the server's heights. It is cut into the photo tiles' squares,
//!   each a patch of 32 × 32 cells with its photo ([`ohl_render::drape`]):
//!   a finer square is drawn where a pixel of the photo would look larger
//!   than [`PIXEL`] of the screen.
//! - **The project's own ground is never covered.** The patch lies
//!   [`SINK`] low, and where the project's ground reaches
//!   ([`Model::ground_drawn`]) that much below it at least
//!   ([`crate::ground_below`]).
//! - **A frame never waits.** Heights are read and patches made by threads
//!   of their own; a square not there yet is drawn as part of the coarser
//!   one, and until the coarsest ones are there the 3D view draws the
//!   ground as without photos. A few pieces go to the graphics card in one
//!   frame, within a fixed amount of its memory
//!   ([`ohl_render::drape::Limits`]).
//!
//! A background only: nothing reads a height of it.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use eframe::egui;
use eframe::wgpu;
use ohl_background::height::{self, HeightStore};
use ohl_background::photo::{Key, PhotoModel};
use ohl_render::drape::{self, CELLS, Drape, Draped, Limits, Patch, PatchMesh, Picture, Pixels};
use ohl_render::lod::Frustum;
use ohl_render::{Bounds, Renderer, Vertex};
use ohl_terrain::Terrain;

use crate::ground_below::{self, Grid, Lowest};
use crate::height_view::SINK;
use crate::model::Model;
use crate::server_tiles::{Got, Piece, What};

/// A pixel of the photo looks this large on the screen at most, px.
const PIXEL: f64 = 1.5;

/// Threads making patches and pictures.
const MAKERS: usize = 2;

/// Pictures and patches put on the graphics card in one frame at most.
const UPLOADS: (usize, usize) = (4, 8);

/// The coarsest squares drawn at most.
const ROOTS: usize = 64;

/// Height tiles kept by each maker that reads the project's own: 264 kB
/// each.
const HEIGHT_TILES: usize = 100;

/// How far beyond what is known of a square its finer ones may reach up
/// and down, m.
const BEYOND: f64 = 150.0;

/// The heights a patch is made from: tiles in the photos' manner
/// ([`PhotoModel`]: a "pixel" is the distance between two heights).
#[derive(Clone)]
struct Heights {
    grid: PhotoModel,
    /// Lowest and highest, for the tint; none: grey.
    range: Option<(f32, f32)>,
    /// The project's file, where they are its own.
    file: Option<PathBuf>,
}

impl Heights {
    /// The level whose heights lie as close as cells of `cell` m need.
    fn level(&self, cell: f64) -> i8 {
        self.grid.level_for(cell)
    }

    fn same(&self, other: &Self) -> bool {
        let g = |h: &Self| {
            let g = &h.grid;
            (
                [g.x0, g.y0, g.px].map(f64::to_bits),
                g.finest,
                g.coarsest,
                h.range.map(|r| (r.0.to_bits(), r.1.to_bits())),
            )
        };
        self.file == other.file && g(self) == g(other)
    }
}

type Samples = Arc<Vec<f32>>;

/// Height tiles of the server's, with their versions.
type Tiles = HashMap<Key, (u64, Samples)>;

/// Which of them a patch was made from.
type MadeOf = Vec<(Key, u64)>;

/// What to make.
struct Ask {
    key: Key,
    near: f64,
    stamp: u64,
    what: Make,
}

enum Make {
    /// The patch, from the height tiles handed over (the server's; the
    /// project's own are read).
    Patch(Tiles),
    /// The picture with its smaller copies.
    Picture(u64, Arc<egui::ColorImage>),
}

/// What was made.
enum Made {
    /// The patch, its lowest and highest place; none: no heights there.
    Patch(Key, u64, MadeOf, Option<(PatchMesh, Bounds)>),
    Picture(Key, u64, Result<Pixels, String>),
}

/// What patches are made with.
struct With {
    grid: PhotoModel,
    heights: Heights,
    own: Option<Arc<Terrain>>,
    origin: [f64; 3],
}

#[derive(Default)]
struct Work {
    quit: bool,
    asks: Vec<Ask>,
    /// Taken by a maker, not told yet.
    patches: HashSet<Key>,
    pictures: HashSet<Key>,
    with: Option<Arc<With>>,
    /// Per part of the project's ground its lowest places, once made.
    lowest: HashMap<usize, Arc<Lowest>>,
}

#[derive(Default)]
struct Shared {
    work: Mutex<Work>,
    more: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// A square's patch on the graphics card.
struct Square {
    /// None: there are no heights.
    patch: Option<Patch>,
    bounds: Option<Bounds>,
    of: MadeOf,
    stamp: u64,
    used: u64,
}

struct Shot {
    picture: Picture,
    version: u64,
    used: u64,
}

/// What the last frame did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Squares drawn, and those of them with a photo.
    pub drawn: (usize, usize),
    /// Bytes on the graphics card.
    pub bytes: u64,
    /// Pieces being made.
    pub pending: usize,
}

/// A square drawn, with the part of a picture over it.
type Shown = (Key, Option<(Key, [f32; 2], f32)>);

/// The photos over the ground of the 3D view.
#[derive(Default)]
pub struct ServerGround {
    drape: Option<Drape>,
    /// Why this graphics card draws none.
    pub cannot: Option<String>,
    /// That, to be said once.
    pub say: Option<String>,
    /// How often its memory did not do.
    short: u32,
    shared: Option<Arc<Shared>>,
    made: Option<Receiver<Made>>,
    with: Option<Arc<With>>,
    stamp: u64,
    /// Which ground of the project the patches keep below.
    own: usize,
    look: u64,
    squares: HashMap<Key, Square>,
    shots: HashMap<Key, Shot>,
    patches_made: Vec<(Key, MadeOf, PatchMesh, Bounds)>,
    pictures_made: Vec<(Key, u64, Pixels)>,
    drawn: Vec<Shown>,
    frame: u64,
    /// What the last frame did.
    pub stats: Stats,
}

impl std::fmt::Debug for ServerGround {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerGround")
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Drop for ServerGround {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The view a frame is made for.
pub struct View<'a> {
    /// What it sees.
    pub frustum: &'a Frustum,
    /// The eye.
    pub eye: [f64; 3],
    /// How far it sees, m.
    pub reach: f64,
    /// Its pixels a radian.
    pub pixels_per_radian: f64,
}

/// The heights the photos lie on: the project's own height model, else the
/// server's.
fn heights_of(model: &Model, ctx: &egui::Context) -> Option<Heights> {
    if let Some(m) = &model.backgrounds.height {
        return Some(Heights {
            grid: PhotoModel {
                crs: m.crs.clone(),
                x0: m.x0,
                y0: m.y0,
                px: m.spacing,
                finest: 0,
                coarsest: m.levels.saturating_sub(1).min(30) as i8,
                reach: 1e300,
                far_level: 0,
            },
            range: Some((m.lo as f32, m.hi as f32)),
            file: Some(model.sources.file.clone()),
        });
    }
    let grid = model
        .server_tiles
        .grid(What::Heights, &model.line.crs, ctx)?;
    Some(Heights {
        grid,
        range: None,
        file: None,
    })
}

/// The squares' grid: the photos', else one whose patches have a point at
/// every height.
fn squares_of(photos: Option<&PhotoModel>, heights: &Heights) -> PhotoModel {
    let h = &heights.grid;
    photos.cloned().unwrap_or_else(|| PhotoModel {
        px: h.px * CELLS as f64 / f64::from(ohl_background::TILE),
        coarsest: h.coarsest + 3,
        ..h.clone()
    })
}

/// Metres between two points of a patch at `level`.
fn cell(grid: &PhotoModel, level: i8) -> f64 {
    grid.px_of(level) * f64::from(ohl_background::TILE) / CELLS as f64
}

/// The heights at places, bilinear, from tiles found by `tile` (none:
/// there is none, a coarser one is taken).
struct Sampler<'a, T: FnMut(Key) -> Option<Samples>> {
    grid: &'a PhotoModel,
    tile: T,
}

impl<T: FnMut(Key) -> Option<Samples>> Sampler<'_, T> {
    fn at(&mut self, p: [f64; 2], level: i8) -> f64 {
        for l in level..=self.grid.coarsest {
            let s = self.grid.px_of(l);
            let u = (p[0] - self.grid.x0) / s;
            let v = (self.grid.y0 - p[1]) / s;
            let across = f64::from(height::CELLS);
            let (tx, ty) = ((u / across).floor(), (v / across).floor());
            if tx.abs() > 1e9 || ty.abs() > 1e9 {
                return f64::NAN;
            }
            let Some(h) = (self.tile)((l, tx as i32, ty as i32)) else {
                continue;
            };
            let (u, v) = (u - tx * across, v - ty * across);
            let last = height::CELLS as usize - 1;
            let (i, j) = ((u as usize).min(last), (v as usize).min(last));
            let (a, b) = (u - i as f64, v - j as f64);
            let z = |i: usize, j: usize| f64::from(h[j * height::SIDE + i]);
            let z = (1.0 - b) * ((1.0 - a) * z(i, j) + a * z(i + 1, j))
                + b * ((1.0 - a) * z(i, j + 1) + a * z(i + 1, j + 1));
            if z.is_finite() {
                return z;
            }
        }
        f64::NAN
    }
}

/// The patch of square `key`, and its lowest and highest place; none where
/// there are no heights.
fn patch(
    with: &With,
    key: Key,
    tile: impl FnMut(Key) -> Option<Samples>,
    lowest: impl Fn(usize) -> Arc<Lowest>,
) -> Option<(PatchMesh, Bounds)> {
    let cell = cell(&with.grid, key.0);
    let (lo, hi) = with.grid.tile_bounds(key);
    // One cell more all round: a point on the edge is shaded and lowered as
    // the square beside does it.
    let n = drape::SIDE + 2;
    let at = [lo[0] - cell, hi[1] + cell];
    let level = with.heights.level(cell);
    let mut sampler = Sampler {
        grid: &with.heights.grid,
        tile,
    };
    let mut z = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let p = [at[0] + i as f64 * cell, at[1] - j as f64 * cell];
            z.push(sampler.at(p, level));
        }
    }
    if z.iter().all(|z| z.is_nan()) {
        return None;
    }
    let mut look = crate::height_model::relief();
    look.tint &= with.heights.range.is_some();
    let (low, high) = with.heights.range.unwrap_or((0.0, 1.0));
    let h: Vec<f32> = z.iter().map(|z| *z as f32).collect();
    let colors = crate::height_model::shade_grid(&h, n, cell, &look, low, high);
    let mut grid = Grid::new(at, cell, n, z.iter().map(|z| z - SINK).collect());
    if let Some(own) = &with.own {
        grid.below_ground(own, SINK, lowest);
    }
    let (z, most) = grid.lowered();
    let skirt = 4.0 * cell + most;
    let point = |k: usize, down: f64| {
        let (i, j) = (k % drape::SIDE + 1, k / drape::SIDE + 1);
        let (at, k) = (
            [at[0] + i as f64 * cell, at[1] - j as f64 * cell],
            j * n + i,
        );
        // (Without a height no triangle has it as a corner.)
        let z = if z[k].is_finite() {
            z[k] - down
        } else {
            with.origin[2]
        };
        let c = colors[k].unwrap_or_default();
        Vertex {
            position: [
                (at[0] - with.origin[0]) as f32,
                (at[1] - with.origin[1]) as f32,
                (z - with.origin[2]) as f32,
            ],
            color: [c[0], c[1], c[2], 255],
        }
    };
    let whole = drape::SIDE * drape::SIDE;
    let from = |k: usize| match k.checked_sub(whole) {
        Some(low) => drape::edge(low / drape::SIDE, low % drape::SIDE),
        None => k,
    };
    let points = (0..drape::POINTS)
        .map(|k| point(from(k), if k < whole { 0.0 } else { skirt }))
        .collect();
    let there = |k: usize| {
        let k = from(k);
        z[(k / drape::SIDE + 1) * n + k % drape::SIDE + 1].is_finite()
    };
    let mut range = (f64::INFINITY, f64::NEG_INFINITY);
    for k in (0..whole).filter(|k| there(*k)) {
        let z = z[(k / drape::SIDE + 1) * n + k % drape::SIDE + 1];
        range = (range.0.min(z), range.1.max(z));
    }
    if range.0 > range.1 {
        return None;
    }
    let all = (0..whole).all(there);
    let mesh = PatchMesh {
        points,
        triangles: (!all).then(|| drape::triangles(|k| !there(k))),
    };
    let bounds = Bounds {
        min: [lo[0], lo[1], range.0],
        max: [hi[0], hi[1], range.1],
    };
    Some((mesh, bounds))
}

/// A picture as the graphics card takes it, with its smaller copies.
fn pixels(image: &egui::ColorImage) -> Result<Pixels, String> {
    let rgba = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    Pixels::new(image.size[0] as u32, rgba)
}

/// A maker: takes the most urgent piece asked for, makes it.
fn maker(sh: &Shared, send: &Sender<Made>, ctx: &egui::Context) {
    // The project's own heights, read here.
    let mut store: Option<(PathBuf, Option<HeightStore>)> = None;
    let mut read: HashMap<Key, Option<Samples>> = HashMap::new();
    loop {
        let (ask, with) = {
            let mut w = sh.lock();
            loop {
                if w.quit {
                    return;
                }
                if let (Some(with), Some(ask)) = (w.with.clone(), w.asks.pop()) {
                    match &ask.what {
                        Make::Patch(_) => w.patches.insert(ask.key),
                        Make::Picture(..) => w.pictures.insert(ask.key),
                    };
                    break (ask, with);
                }
                w = sh
                    .more
                    .wait(w)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let made = match ask.what {
            Make::Picture(version, image) => Made::Picture(ask.key, version, pixels(&image)),
            Make::Patch(tiles) => {
                let file = with.heights.file.as_ref();
                if let Some(f) = file
                    && store.as_ref().is_none_or(|s| s.0 != *f)
                {
                    read.clear();
                    let opened = HeightStore::read_only(f).ok().flatten();
                    store = Some((f.clone(), opened));
                }
                if read.len() > HEIGHT_TILES {
                    read.clear();
                }
                let own = store.as_ref().filter(|_| file.is_some());
                let mut tile = |k: Key| -> Option<Samples> {
                    let Some((_, own)) = own else {
                        return tiles.get(&k).map(|t| t.1.clone());
                    };
                    let from = || {
                        let level = u8::try_from(k.0).ok()?;
                        let (x, y) = (u32::try_from(k.1).ok()?, u32::try_from(k.2).ok()?);
                        let t = own.as_ref()?.tile(level, x, y).ok().flatten()?;
                        Some(Arc::new(t.h))
                    };
                    read.entry(k).or_insert_with(from).clone()
                };
                let lowest = |part: usize| -> Arc<Lowest> {
                    if let Some(l) = sh.lock().lowest.get(&part) {
                        return l.clone();
                    }
                    let own = with.own.as_deref();
                    let l = own.map(|g| ground_below::lowest(g, part));
                    let l = Arc::new(l.unwrap_or_default());
                    let mut w = sh.lock();
                    if w.with.as_ref().is_some_and(|w| Arc::ptr_eq(w, &with)) {
                        w.lowest.insert(part, l.clone());
                    }
                    l
                };
                let made = patch(&with, ask.key, &mut tile, lowest);
                let of = tiles.iter().map(|(k, t)| (*k, t.0)).collect();
                Made::Patch(ask.key, ask.stamp, of, made)
            }
        };
        if send.send(made).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// A square on the way down: what is known of its heights, the best
/// picture over it.
#[derive(Clone, Copy)]
struct Node {
    z: (f64, f64),
    best: Option<(Key, [f32; 2], f32)>,
}

impl ServerGround {
    fn stop(&mut self) {
        if let Some(sh) = self.shared.take() {
            sh.lock().quit = true;
            sh.more.notify_all();
        }
        self.made = None;
    }

    /// Nothing of the ground kept; whether there was anything drawn.
    fn clear(&mut self) -> bool {
        if let Some(sh) = &self.shared {
            let mut w = sh.lock();
            w.asks.clear();
            w.with = None;
            w.lowest.clear();
        }
        self.with = None;
        self.stamp += 1;
        self.squares.clear();
        self.shots.clear();
        self.patches_made.clear();
        self.pictures_made.clear();
        self.stats = Stats::default();
        !std::mem::take(&mut self.drawn).is_empty()
    }

    /// Whether the ground is drawn here now, in place of the project's
    /// height model.
    pub fn draws(&self) -> bool {
        !self.drawn.is_empty()
    }

    /// What of the server's is drawn.
    pub fn shows(&self) -> &'static [What] {
        let own = self.with.as_ref().is_some_and(|w| w.heights.file.is_some());
        let photo = self.drawn.iter().any(|d| d.1.is_some());
        match (photo, own) {
            (true, true) => &[What::Photos],
            (true, false) => &What::ALL,
            (false, false) => &[What::Heights],
            (false, true) => &[],
        }
    }

    /// Not shown: everything let go.
    pub fn hide(&mut self) -> bool {
        if self.with.is_none() {
            return false;
        }
        self.stop();
        self.drape = None;
        self.clear()
    }

    /// What is drawn in this frame.
    pub fn draped(&self) -> Option<(&Drape, Vec<Draped<'_>>)> {
        let drape = self.drape.as_ref().filter(|_| self.draws())?;
        let all = self.drawn.iter().filter_map(|(k, best)| {
            let picture =
                best.and_then(|(p, at, wide)| Some((&self.shots.get(&p)?.picture, at, wide)));
            Some(Draped {
                patch: self.squares.get(k)?.patch.as_ref()?,
                picture,
            })
        });
        Some((drape, all.collect()))
    }

    /// Something of the graphics card failed: less is asked of it, at the
    /// third time nothing more.
    fn failed(&mut self, why: String) {
        self.short += 1;
        log::warn!("the server's photos in the 3D view: {why}");
        self.clear();
        self.drape = None;
        if self.short >= 3 {
            self.stop();
            self.say = Some(format!(
                "The server's photos are not drawn over the ground of the 3D view on this \
                 computer: {why}"
            ));
            self.cannot = Some(why);
        }
    }

    /// As if the graphics card had failed three times.
    #[cfg(test)]
    pub(crate) fn fail_for_a_test(&mut self) {
        (0..3).for_each(|_| self.failed("a test".into()));
    }

    /// The squares to draw for `view`, what is missing asked for, what was
    /// made put on the graphics card. Whether what is drawn changed.
    pub fn frame(
        &mut self,
        ctx: &egui::Context,
        rs: &eframe::egui_wgpu::RenderState,
        renderer: &Renderer,
        model: &Model,
        view: &View<'_>,
    ) -> bool {
        if self.cannot.is_some() {
            return false;
        }
        let photos = model.server_tiles.grid(What::Photos, &model.line.crs, ctx);
        let heights = heights_of(model, ctx).filter(|h| photos.is_some() || h.file.is_none());
        let Some(heights) = heights else {
            return self.hide();
        };
        let (device, queue) = (&rs.device, &rs.queue);
        if self.drape.is_none() {
            let made = self.new_drape(rs, renderer, model.origin);
            match made {
                Ok(d) => self.drape = Some(d),
                Err(e) => {
                    self.failed(e);
                    return true;
                }
            }
        }
        self.start(ctx);
        let mut changed = self.follow(model, photos.as_ref(), heights);
        self.frame += 1;
        changed |= self.receive(device, queue);
        if self.cannot.is_some() || self.drape.is_none() {
            return true;
        }
        let mut asks = Vec::new();
        let drawn = self.plan(model, photos.as_ref(), view, &mut asks);
        self.ask(ctx, asks);
        if drawn != self.drawn {
            self.drawn = drawn;
            changed = true;
        }
        self.let_go();
        changed
    }

    fn new_drape(
        &self,
        rs: &eframe::egui_wgpu::RenderState,
        renderer: &Renderer,
        origin: [f64; 3],
    ) -> Result<Drape, String> {
        let mut limits = Limits::of(&rs.adapter, &rs.device)?;
        limits.bytes >>= self.short;
        limits.drawn >>= self.short;
        Drape::new(&rs.device, &rs.queue, renderer, limits, origin)
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.shared.is_some() {
            return;
        }
        let shared = Arc::new(Shared::default());
        let (send, made) = channel();
        for _ in 0..MAKERS {
            let (sh, send, ctx) = (shared.clone(), send.clone(), ctx.clone());
            std::thread::spawn(move || maker(&sh, &send, &ctx));
        }
        self.shared = Some(shared);
        self.made = Some(made);
    }

    /// What the patches are made with now: another grid lets go of all,
    /// another ground of the project or another look makes them anew.
    fn follow(&mut self, model: &Model, photos: Option<&PhotoModel>, heights: Heights) -> bool {
        let grid = squares_of(photos, &heights);
        let own_key = model.ground_drawn_key();
        let look = crate::height_model::look_version();
        let same =
            |w: &With| w.grid == grid && w.heights.same(&heights) && w.origin == model.origin;
        let mut changed = false;
        if !self.with.as_deref().is_some_and(same) {
            changed = self.clear();
        } else if self.own == own_key && self.look == look {
            return false;
        }
        self.stamp += 1;
        self.patches_made.clear();
        (self.own, self.look) = (own_key, look);
        if let Some(d) = &mut self.drape {
            d.origin = model.origin;
        }
        let with = Arc::new(With {
            grid,
            heights,
            own: model.ground_drawn(),
            origin: model.origin,
        });
        if let Some(sh) = &self.shared {
            let mut w = sh.lock();
            w.asks.clear();
            w.lowest.clear();
            w.with = Some(with.clone());
        }
        self.with = Some(with);
        changed
    }

    /// What the makers made: taken, and a few pieces put on the graphics
    /// card.
    fn receive(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let (Some(made), Some(sh)) = (&self.made, &self.shared) else {
            return false;
        };
        for m in made.try_iter() {
            let mut w = sh.lock();
            match m {
                Made::Patch(key, stamp, of, p) => {
                    w.patches.remove(&key);
                    drop(w);
                    if stamp != self.stamp {
                        continue;
                    }
                    match p {
                        Some((mesh, bounds)) => self.patches_made.push((key, of, mesh, bounds)),
                        None => {
                            let none = Square {
                                patch: None,
                                bounds: None,
                                of,
                                stamp,
                                used: self.frame,
                            };
                            self.squares.insert(key, none);
                        }
                    }
                }
                Made::Picture(key, version, p) => {
                    w.pictures.remove(&key);
                    drop(w);
                    if let Ok(p) = p {
                        self.pictures_made.push((key, version, p));
                    }
                }
            }
        }
        let n = self.pictures_made.len().min(UPLOADS.0);
        let m = self.patches_made.len().min(UPLOADS.1);
        if n + m == 0 {
            return false;
        }
        let pictures: Vec<_> = self.pictures_made.drain(..n).collect();
        let patches: Vec<_> = self.patches_made.drain(..m).collect();
        let Some(drape) = &self.drape else {
            return false;
        };
        let put = drape.upload(
            device,
            queue,
            &pictures.iter().map(|p| &p.2).collect::<Vec<_>>(),
            &patches.iter().map(|p| &p.2).collect::<Vec<_>>(),
        );
        match put {
            Ok((shots, there)) => {
                for ((key, version, _), picture) in pictures.into_iter().zip(shots) {
                    let shot = Shot {
                        picture,
                        version,
                        used: self.frame,
                    };
                    self.shots.insert(key, shot);
                }
                for ((key, of, _, bounds), patch) in patches.into_iter().zip(there) {
                    let square = Square {
                        patch: Some(patch),
                        bounds: Some(bounds),
                        of,
                        stamp: self.stamp,
                        used: self.frame,
                    };
                    self.squares.insert(key, square);
                }
            }
            Err(e) => self.failed(e),
        }
        true
    }

    /// The height tiles square `key` is made from, as far as the server's
    /// are wanted; none while one is on its way.
    fn tiles_for(&self, model: &Model, key: Key, near: f64) -> Option<Tiles> {
        let with = self.with.as_deref()?;
        let mut out = HashMap::new();
        if with.heights.file.is_some() {
            return Some(out);
        }
        let h = &with.heights.grid;
        let cell = cell(&with.grid, key.0);
        let (mut lo, mut hi) = with.grid.tile_bounds(key);
        for k in 0..2 {
            lo[k] -= cell;
            hi[k] += cell;
        }
        let (from, to) = h.tiles_on(with.heights.level(cell), (lo, hi));
        let mut there = true;
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let (Ok(x), Ok(y)) = (i32::try_from(x), i32::try_from(y)) else {
                    continue;
                };
                // (Where there is none, the next coarser one; its gaps are
                // filled by a coarser one again.)
                let mut k = (with.heights.level(cell), x, y);
                loop {
                    match model.server_tiles.want(What::Heights, k, near, None) {
                        Got::New(version, Piece::Heights(h)) => {
                            out.insert(k, (version, h));
                            break;
                        }
                        Got::Nothing if k.0 < h.coarsest => k = ohl_background::photo::parent(k),
                        Got::Nothing => break,
                        _ => {
                            there = false;
                            break;
                        }
                    }
                }
            }
        }
        there.then_some(out)
    }

    /// The best picture over square `key` below one with `best`; whether
    /// there may be sharper ones below.
    fn picture(
        &mut self,
        model: &Model,
        key: Key,
        near: f64,
        best: Option<(Key, [f32; 2], f32)>,
        asks: &mut Vec<Ask>,
    ) -> (Option<(Key, [f32; 2], f32)>, bool) {
        let holds = self.shots.get(&key).map(|s| s.version);
        let got = model.server_tiles.want(What::Photos, key, near, holds);
        let sharper = !matches!(got, Got::Nothing);
        match got {
            Got::Nothing => {
                self.shots.remove(&key);
            }
            Got::New(version, Piece::Photo(image)) => {
                let made = self.pictures_made.iter();
                if !made.map(|p| (p.0, p.1)).any(|p| p == (key, version)) {
                    asks.push(Ask {
                        key,
                        near,
                        stamp: self.stamp,
                        what: Make::Picture(version, image),
                    });
                }
            }
            _ => {}
        }
        match self.shots.get_mut(&key) {
            Some(s) => {
                s.used = self.frame;
                (Some((key, [0.0; 2], 1.0)), sharper)
            }
            None => (best, sharper),
        }
    }

    /// Whether square `key` can be drawn; made or made anew where needed.
    fn ready(&mut self, model: &Model, key: Key, near: f64, asks: &mut Vec<Ask>) -> bool {
        let (there, fresh) = match self.squares.get_mut(&key) {
            Some(s) => {
                s.used = self.frame;
                // (The server says again and again whether its heights are
                // still those, and still for this user.)
                let still = |(k, version): &(Key, u64)| {
                    let held = Some(*version);
                    let got = model.server_tiles.want(What::Heights, *k, near, held);
                    !matches!(got, Got::Nothing | Got::New(..))
                };
                if !s.of.iter().all(still) {
                    s.stamp = 0;
                }
                (true, s.stamp == self.stamp)
            }
            None => (false, false),
        };
        if !fresh
            && !self.patches_made.iter().any(|p| p.0 == key)
            && let Some(tiles) = self.tiles_for(model, key, near)
        {
            asks.push(Ask {
                key,
                near,
                stamp: self.stamp,
                what: Make::Patch(tiles),
            });
        }
        there
    }

    /// The squares to draw, with their pictures: from the coarsest ones the
    /// one that looks largest on the screen is refined first, while there
    /// is room.
    fn plan(
        &mut self,
        model: &Model,
        photos: Option<&PhotoModel>,
        view: &View<'_>,
        asks: &mut Vec<Ask>,
    ) -> Vec<Shown> {
        let (Some(with), Some(drape)) = (self.with.clone(), &self.drape) else {
            return Vec::new();
        };
        let most = drape.limits().drawn;
        let g = &with.grid;
        // Finer than this the heights have nothing more to show.
        let finest = with.heights.grid.px;
        let bounds = |key: Key, z: (f64, f64)| {
            let (lo, hi) = g.tile_bounds(key);
            Bounds {
                min: [lo[0], lo[1], z.0],
                max: [hi[0], hi[1], z.1],
            }
        };
        let size = |key: Key, near: f64| g.px_of(key.0) * view.pixels_per_radian / near.max(1.0);
        let known = |me: &Self, key: Key, z: (f64, f64)| match me.squares.get(&key) {
            Some(Square {
                bounds: Some(b), ..
            }) => (b.min[2], b.max[2]),
            _ => z,
        };
        // The coarsest squares in sight, the nearest first.
        let eye = [view.eye[0], view.eye[1]];
        let area = (eye.map(|v| v - view.reach), eye.map(|v| v + view.reach));
        let (from, to) = g.tiles_on(g.coarsest, area);
        let mut roots: Vec<(f64, Key, (f64, f64))> = Vec::new();
        if (0..2).all(|k| to[k] - from[k] <= 400) {
            for y in from[1]..to[1] {
                for x in from[0]..to[0] {
                    let (Ok(x), Ok(y)) = (i32::try_from(x), i32::try_from(y)) else {
                        continue;
                    };
                    let key = (g.coarsest, x, y);
                    let z = known(self, key, (-500.0, 5000.0));
                    let b = bounds(key, z);
                    if view.frustum.sees(&b) {
                        roots.push((view.frustum.distance(&b), key, z));
                    }
                }
            }
        }
        roots.sort_by(|a, b| a.0.total_cmp(&b.0));
        roots.truncate(ROOTS);
        let mut nodes: HashMap<Key, Node> = HashMap::new();
        let mut heap: BinaryHeap<(u64, Key)> = BinaryHeap::new();
        let mut out: Vec<Shown> = Vec::new();
        for (near, key, z) in roots {
            if self.ready(model, key, near, asks) {
                nodes.insert(key, Node { z, best: None });
                heap.push((size(key, near).to_bits(), key));
            }
        }
        while let Some((s, key)) = heap.pop() {
            let node = nodes[&key];
            let near = view.frustum.distance(&bounds(key, node.z));
            let (best, sharper) = if photos.is_some() {
                self.picture(model, key, near, node.best, asks)
            } else {
                (None, false)
            };
            let sharper = sharper && key.0 > g.finest;
            let rougher = cell(g, key.0) > 1.5 * finest;
            let split = f64::from_bits(s) > PIXEL
                && (sharper || rougher)
                && key.0 > i8::MIN + 1
                && self.squares.get(&key).is_some_and(|q| q.patch.is_some());
            if split {
                let z = (node.z.0 - BEYOND, node.z.1 + BEYOND);
                let seen: Vec<(usize, Key, (f64, f64), f64)> = children(key)
                    .into_iter()
                    .enumerate()
                    .filter_map(|(q, c)| {
                        let z = known(self, c, z);
                        let b = bounds(c, z);
                        (view.frustum.sees(&b)).then(|| (q, c, z, view.frustum.distance(&b)))
                    })
                    .collect();
                let mut ready = out.len() + heap.len() + seen.len() <= most;
                if ready {
                    for (_, c, _, near) in &seen {
                        ready &= self.ready(model, *c, *near, asks);
                    }
                }
                if ready {
                    for (q, c, z, near) in seen {
                        let best = best.map(|(k, at, wide)| {
                            let half = 0.5 * wide;
                            let (x, y) = ((q & 1) as f32, (q >> 1) as f32);
                            (k, [at[0] + x * half, at[1] + y * half], half)
                        });
                        nodes.insert(c, Node { z, best });
                        heap.push((size(c, near).to_bits(), c));
                    }
                    continue;
                }
            }
            if let Some((p, ..)) = best
                && let Some(s) = self.shots.get_mut(&p)
            {
                s.used = self.frame;
            }
            out.push((key, best));
        }
        out.sort_by_key(|o| o.0);
        out.retain(|o| self.squares.get(&o.0).is_some_and(|s| s.patch.is_some()));
        self.stats.drawn = (out.len(), out.iter().filter(|o| o.1.is_some()).count());
        out
    }

    /// Hands `asks` to the makers in place of the list before.
    fn ask(&mut self, ctx: &egui::Context, mut asks: Vec<Ask>) {
        let Some(sh) = &self.shared else {
            return;
        };
        // (The last is taken first: patches before pictures, the coarse
        // ones first, then the near ones.)
        let turn = |a: &Ask| (matches!(a.what, Make::Patch(_)), a.key.0);
        asks.sort_by(|a, b| turn(a).cmp(&turn(b)).then(b.near.total_cmp(&a.near)));
        let mut w = sh.lock();
        asks.retain(|a| match a.what {
            Make::Patch(_) => !w.patches.contains(&a.key),
            Make::Picture(..) => !w.pictures.contains(&a.key),
        });
        self.stats.pending = asks.len()
            + w.patches.len()
            + w.pictures.len()
            + self.patches_made.len()
            + self.pictures_made.len();
        w.asks = asks;
        drop(w);
        sh.more.notify_all();
        if self.stats.pending > 0 {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// What was not used lately let go, over the graphics card's budget.
    fn let_go(&mut self) {
        let Some(most) = self.drape.as_ref().map(|d| d.limits().bytes) else {
            return;
        };
        let patch = |s: &Square| s.patch.as_ref().map_or(0, Patch::bytes);
        let mut held: u64 = self.squares.values().map(patch).sum::<u64>()
            + self.shots.values().map(|s| s.picture.bytes()).sum::<u64>();
        if held > most || self.squares.len() > 20_000 {
            // (A little more than needed, not at every frame again.)
            let goal = most - most / 8;
            let mut old: Vec<(u64, bool, Key)> = self
                .squares
                .iter()
                .map(|(k, s)| (s.used, false, *k))
                .chain(self.shots.iter().map(|(k, s)| (s.used, true, *k)))
                .filter(|o| o.0 < self.frame)
                .collect();
            old.sort_unstable();
            for (_, picture, k) in old {
                if held <= goal && self.squares.len() <= 15_000 {
                    break;
                }
                held -= if picture {
                    self.shots.remove(&k).map_or(0, |s| s.picture.bytes())
                } else {
                    self.squares.remove(&k).map_or(0, |s| patch(&s))
                };
            }
        }
        self.stats.bytes = held;
    }
}

/// The four squares of `key`: west to east, then north to south.
fn children((level, x, y): Key) -> [Key; 4] {
    let (x, y) = (x.saturating_mul(2), y.saturating_mul(2));
    [0, 1, 2, 3].map(|q| (level - 1, x + (q & 1), y + (q >> 1)))
}
