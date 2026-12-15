// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The height model in the 3D view: chunked levels of detail by
//! screen-space error, read from the project in the background.
//!
//! Each stored tile is a chunk; its **error** is how far the surface it
//! draws may lie from the finest level stored there: the largest, over
//! its children, of the child's deviation from it plus the child's own
//! error ([`errors`]). Every frame the tiles in view are refined, the one
//! whose error looks largest on the screen first (error ÷ distance ×
//! pixels per radian), while that is above the error allowed and the
//! triangles stay within the budget ([`crate::lod::HeightBudget`]). A
//! tile refined where only some children are kept (the edge of the full
//! detail) is drawn with the quarters its children draw left out. Seams
//! between levels are closed by skirts (a band down from each tile's
//! edge, as deep as its error plus a sample). Tiles are read and meshed
//! by background threads; a tile not read yet is drawn by its nearest
//! coarser tile read, so the frame never waits.
//!
//! Drawn [`SINK`] lower than its heights: where the project's own ground
//! (a surface, LiDAR ground) lies within that of it, the project's ground
//! is drawn over it (no flicker between the two). Display only: no height
//! of it is read by anything else.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use eframe::egui;
use ohl_background::height::{self, HeightModel, HeightStore};
use ohl_render::lod::Frustum;
use ohl_render::{Bounds, GpuScene, Scene};

/// The height model is drawn this much lower than its heights, m.
pub const SINK: f64 = 1.0;

/// Threads that read and mesh tiles.
const READERS: usize = 2;

/// Meshed tiles put on the GPU per frame at most.
const UPLOADS_PER_FRAME: usize = 4;

/// Triangles of a tile drawn whole: two per cell.
const TILE_TRIANGLES: u64 = 2 * (height::CELLS as u64) * (height::CELLS as u64);

/// A tile: level, column, row.
pub type Key = (u8, u32, u32);

/// A tile drawn: its key and the quarters left out (bit `q`: quarter
/// `q`, west to east then north to south).
type Drawn = (Key, u8);

/// The tiles' errors: for each tile kept, how far the surface it draws may
/// lie from the finest level kept there, m.
pub fn errors(index: &height::TileIndex) -> HashMap<Key, f32> {
    let mut err: HashMap<Key, f32> = HashMap::new();
    let top = index.keys().map(|k| k.0).max().unwrap_or(0);
    for level in 0..=top {
        for (&key, _) in index.range((level, 0, 0)..=(level, u32::MAX, u32::MAX)) {
            let mut e = 0f32;
            if level > 0 {
                for c in children(key) {
                    if let Some(v) = index.get(&c) {
                        e = e.max(v[0] + err.get(&c).copied().unwrap_or(0.0));
                    }
                }
            }
            err.insert(key, e);
        }
    }
    err
}

/// The four children of a tile (quarter 0 to 3).
pub fn children((level, tx, ty): Key) -> [Key; 4] {
    let l = level.saturating_sub(1);
    [
        (l, 2 * tx, 2 * ty),
        (l, 2 * tx + 1, 2 * ty),
        (l, 2 * tx, 2 * ty + 1),
        (l, 2 * tx + 1, 2 * ty + 1),
    ]
}

/// A tile's parent.
fn parent((level, tx, ty): Key) -> Key {
    (level + 1, tx / 2, ty / 2)
}

/// Meshes a tile: two triangles per cell with data, shaded, `SINK` low,
/// skirts along its edges `skirt` deep; quarters in `skip` left out.
#[allow(clippy::too_many_arguments)]
pub fn mesh(
    t: &height::HeightTile,
    m: &HeightModel,
    look: &crate::height_model::Relief,
    origin: [f64; 3],
    skip: u8,
    skirt: f64,
) -> Scene {
    let n = height::SIDE;
    let half = height::CELLS as usize / 2;
    let s = m.spacing_of(t.level);
    let x0 = m.x0 + f64::from(t.tx) * f64::from(height::CELLS) * s;
    let y0 = m.y0 - f64::from(t.ty) * f64::from(height::CELLS) * s;
    let colors = crate::height_model::shade(&t.h, s, look, m.lo as f32, m.hi as f32);
    let p = |i: usize, j: usize| -> Option<([f64; 3], [u8; 4])> {
        let v = t.h[j * n + i];
        let c = colors[j * n + i]?;
        Some((
            [x0 + i as f64 * s, y0 - j as f64 * s, f64::from(v) - SINK],
            [c[0], c[1], c[2], 255],
        ))
    };
    let quarter = |i: usize, j: usize| u8::from(i >= half) + 2 * u8::from(j >= half);
    let mut scene = Scene::new(origin);
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            if skip & (1 << quarter(i, j)) != 0 {
                continue;
            }
            let (Some(a), Some(b), Some(c), Some(d)) =
                (p(i, j), p(i + 1, j), p(i, j + 1), p(i + 1, j + 1))
            else {
                continue;
            };
            scene.triangle([a.0, c.0, b.0], [a.1, c.1, b.1]);
            scene.triangle([b.0, c.0, d.0], [b.1, c.1, d.1]);
        }
    }
    // Skirts: the four edges, cell by cell.
    let mut band = |u: ([f64; 3], [u8; 4]), v: ([f64; 3], [u8; 4])| {
        let (mut ud, mut vd) = (u.0, v.0);
        ud[2] -= skirt;
        vd[2] -= skirt;
        scene.triangle([u.0, ud, v.0], [u.1, u.1, v.1]);
        scene.triangle([v.0, ud, vd], [v.1, u.1, v.1]);
    };
    for k in 0..n - 1 {
        for (a, b, cell) in [
            ((k, 0), (k + 1, 0), (k, 0)),
            ((k, n - 1), (k + 1, n - 1), (k, n - 2)),
            ((0, k), (0, k + 1), (0, k)),
            ((n - 1, k), (n - 1, k + 1), (n - 2, k)),
        ] {
            if skip & (1 << quarter(cell.0, cell.1)) != 0 {
                continue;
            }
            if let (Some(u), Some(v)) = (p(a.0, a.1), p(b.0, b.1)) {
                band(u, v);
            }
        }
    }
    scene
}

/// A tile asked of the readers.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ask {
    drawn: Drawn,
    skirt: f64,
}

/// The readers' queue: the tiles wanted, most urgent first (made again
/// each frame), those a reader has taken and not sent yet, and whether to
/// stop.
#[derive(Default)]
struct Queue {
    asks: Vec<Ask>,
    taken: HashSet<Drawn>,
    quit: bool,
}

type Shared = Arc<(Mutex<Queue>, Condvar)>;

/// A tile meshed, with the look it was shaded in.
type Built = (Drawn, u64, Option<Scene>);

/// What the last frame drew.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    /// Tiles drawn.
    pub drawn: usize,
    /// Triangles drawn.
    pub triangles: u64,
    /// Tiles on the GPU.
    pub held: usize,
    /// Triangles on the GPU.
    pub held_triangles: u64,
    /// Tiles being read.
    pub pending: usize,
    /// The budget stopped the refining.
    pub capped: bool,
}

struct Entry {
    gpu: GpuScene,
    triangles: u64,
    used: u64,
}

/// The height model in the 3D view.
#[derive(Default)]
pub struct Terrain3d {
    file: PathBuf,
    model: Option<HeightModel>,
    index: height::TileIndex,
    errors: HashMap<Key, f32>,
    origin: [f64; 3],
    look: u64,
    shared: Option<Shared>,
    built: Option<std::sync::mpsc::Receiver<Built>>,
    cache: HashMap<Drawn, Entry>,
    drawn: Vec<Drawn>,
    frame: u64,
    /// What the last frame did.
    pub stats: Stats,
}

impl std::fmt::Debug for Terrain3d {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Terrain3d")
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

impl Drop for Terrain3d {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Terrain3d {
    fn stop(&mut self) {
        if let Some(sh) = self.shared.take() {
            sh.0.lock().unwrap_or_else(|e| e.into_inner()).quit = true;
            sh.1.notify_all();
        }
        self.built = None;
    }

    /// Nothing kept (the model or the project changed).
    pub fn forget(&mut self) {
        self.stop();
        *self = Self::default();
    }

    /// Opens `file`'s model and starts the readers.
    fn open(&mut self, file: &Path, origin: [f64; 3], ctx: &egui::Context) {
        self.forget();
        self.file = file.to_path_buf();
        self.origin = origin;
        let Ok(Some(store)) = HeightStore::read_only(file) else {
            return;
        };
        let Ok(Some(model)) = store.model() else {
            return;
        };
        self.index = store.index().unwrap_or_default();
        self.errors = errors(&self.index);
        let shared: Shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (send, recv) = std::sync::mpsc::channel::<Built>();
        for _ in 0..READERS {
            let (sh, send, ctx, file, m) = (
                shared.clone(),
                send.clone(),
                ctx.clone(),
                file.to_path_buf(),
                model.clone(),
            );
            std::thread::spawn(move || reader(&sh, &send, &ctx, &file, &m, origin));
        }
        self.model = Some(model);
        self.shared = Some(shared);
        self.built = Some(recv);
    }

    /// The tiles to draw this frame, the missing ones asked for; uploads
    /// those read. `pixels_per_radian`: the view's pixels per radian;
    /// returns whether what is drawn changed.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        ctx: &egui::Context,
        device: &eframe::wgpu::Device,
        file: &Path,
        origin: [f64; 3],
        frustum: &Frustum,
        pixels_per_radian: f64,
        budget: &crate::lod::HeightBudget,
    ) -> bool {
        if self.file != file || self.origin != origin || self.shared.is_none() {
            self.open(file, origin, ctx);
        }
        let Some(m) = self.model.clone() else {
            return false;
        };
        self.frame += 1;
        let look = crate::height_model::look_version();
        if look != self.look {
            self.look = look;
            self.cache.clear();
        }
        let mut changed = false;
        // What the readers made.
        let mut uploads = 0;
        while uploads < UPLOADS_PER_FRAME {
            let Some(Ok((d, l, scene))) =
                self.built.as_ref().map(std::sync::mpsc::Receiver::try_recv)
            else {
                break;
            };
            if let Some(sh) = &self.shared {
                sh.0.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .taken
                    .remove(&d);
            }
            if l != self.look {
                continue;
            }
            if let Some(s) = scene {
                let triangles = s.counts().2 as u64;
                self.cache.insert(
                    d,
                    Entry {
                        gpu: GpuScene::new(device, &s),
                        triangles,
                        used: self.frame,
                    },
                );
                uploads += 1;
                changed = true;
            }
        }
        // The tiles wanted: refined by screen-space error within the
        // budget.
        let bounds = |k: Key| -> Bounds {
            let (lo, hi) = m.tile_bounds(k.0, k.1, k.2);
            let z = self.index.get(&k).copied().unwrap_or([0.0, 0.0, 0.0]);
            let e = f64::from(self.errors.get(&k).copied().unwrap_or(0.0));
            Bounds {
                min: [lo[0], lo[1], f64::from(z[1]) - SINK - e],
                max: [hi[0], hi[1], f64::from(z[2])],
            }
        };
        let sse = |k: Key| -> f64 {
            let e = f64::from(self.errors.get(&k).copied().unwrap_or(0.0));
            e / frustum.distance(&bounds(k)).max(1.0) * pixels_per_radian
        };
        let top = self.index.keys().map(|k| k.0).max().unwrap_or(0);
        let roots: Vec<Key> = self
            .index
            .range((top, 0, 0)..)
            .map(|(k, _)| *k)
            .filter(|k| frustum.sees(&bounds(*k)))
            .collect();
        let mut heap: BinaryHeap<(u64, Key)> = BinaryHeap::new();
        let mut leaves: HashMap<Key, u8> = HashMap::new();
        let mut triangles = 0u64;
        for r in roots {
            leaves.insert(r, 0);
            triangles += TILE_TRIANGLES;
            heap.push((sse(r).to_bits(), r));
        }
        let mut capped = false;
        while let Some((e, k)) = heap.pop() {
            if f64::from_bits(e) <= budget.max_error || k.0 == 0 {
                if k.0 > 0 {
                    break;
                }
                continue;
            }
            let kids: Vec<(usize, Key)> = children(k)
                .into_iter()
                .enumerate()
                .filter(|(_, c)| self.index.contains_key(c))
                .collect();
            if kids.is_empty() {
                continue;
            }
            let seen: Vec<(usize, Key)> = kids
                .iter()
                .copied()
                .filter(|(_, c)| frustum.sees(&bounds(*c)))
                .collect();
            let more = seen.len() as u64 * TILE_TRIANGLES;
            if triangles + more > budget.triangles {
                capped = true;
                break;
            }
            triangles += more;
            let mut mask = 0u8;
            for (q, _) in &kids {
                mask |= 1 << q;
            }
            if mask == 0b1111 {
                leaves.remove(&k);
                triangles -= TILE_TRIANGLES;
            } else {
                leaves.insert(k, mask);
            }
            for (_, c) in seen {
                leaves.insert(c, 0);
                heap.push((sse(c).to_bits(), c));
            }
        }
        // What is drawn: each wanted tile read, else its nearest coarser
        // tile read (whole).
        let mut wanted: Vec<(f64, Ask)> = Vec::new();
        let mut drawn: Vec<Drawn> = Vec::new();
        let mut seen_fallback: HashSet<Drawn> = HashSet::new();
        for (&k, &mask) in &leaves {
            let d = (k, mask);
            if self.cache.contains_key(&d) {
                drawn.push(d);
                continue;
            }
            let skirt = f64::from(self.errors.get(&k).copied().unwrap_or(0.0)) + m.spacing_of(k.0);
            wanted.push((frustum.distance(&bounds(k)), Ask { drawn: d, skirt }));
            let mut up = k;
            loop {
                if self.cache.contains_key(&(up, 0)) {
                    if seen_fallback.insert((up, 0)) {
                        drawn.push((up, 0));
                    }
                    break;
                }
                if up.0 >= top {
                    break;
                }
                up = parent(up);
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut pending = 0;
        if let Some(sh) = &self.shared {
            let mut q = sh.0.lock().unwrap_or_else(|e| e.into_inner());
            // The queue made again: what is wanted now, less what a reader
            // is reading (no longer wanted: dropped).
            let taken = std::mem::take(&mut q.taken);
            q.asks = wanted
                .iter()
                .map(|w| w.1)
                .filter(|a| !taken.contains(&a.drawn))
                .collect();
            q.taken = taken;
            pending = q.asks.len() + q.taken.len();
            sh.1.notify_all();
        }
        drawn.sort_unstable();
        if drawn != self.drawn {
            changed = true;
        }
        for d in &drawn {
            if let Some(e) = self.cache.get_mut(d) {
                e.used = self.frame;
            }
        }
        // Kept on the GPU: up to twice the budget, the least recently
        // drawn dropped first.
        let mut held: u64 = self.cache.values().map(|e| e.triangles).sum();
        if held > 2 * budget.triangles {
            let mut by_age: Vec<(u64, Drawn)> = self
                .cache
                .iter()
                .filter(|(_, e)| e.used != self.frame)
                .map(|(d, e)| (e.used, *d))
                .collect();
            by_age.sort_unstable();
            for (_, d) in by_age {
                if held <= 2 * budget.triangles {
                    break;
                }
                if let Some(e) = self.cache.remove(&d) {
                    held -= e.triangles;
                }
            }
        }
        self.stats = Stats {
            drawn: drawn.len(),
            triangles: drawn
                .iter()
                .filter_map(|d| self.cache.get(d))
                .map(|e| e.triangles)
                .sum(),
            held: self.cache.len(),
            held_triangles: held,
            pending,
            capped,
        };
        if !wanted.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        self.drawn = drawn;
        changed
    }

    /// The scenes drawn in this frame.
    pub fn scenes(&self) -> impl Iterator<Item = &GpuScene> {
        self.drawn
            .iter()
            .filter_map(|d| self.cache.get(d).map(|e| &e.gpu))
    }
}

/// A reader: takes the most urgent tile asked, reads and meshes it.
fn reader(
    sh: &Shared,
    send: &std::sync::mpsc::Sender<Built>,
    ctx: &egui::Context,
    file: &Path,
    m: &HeightModel,
    origin: [f64; 3],
) {
    let Ok(Some(store)) = HeightStore::read_only(file) else {
        return;
    };
    loop {
        let ask = {
            let mut q = sh.0.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if q.quit {
                    return;
                }
                if !q.asks.is_empty() {
                    let a = q.asks.remove(0);
                    q.taken.insert(a.drawn);
                    break a;
                }
                q = sh.1.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        let look_v = crate::height_model::look_version();
        let look = crate::height_model::relief();
        let ((level, tx, ty), skip) = ask.drawn;
        let scene = store
            .tile(level, tx, ty)
            .ok()
            .flatten()
            .map(|t| mesh(&t, m, &look, origin, skip, ask.skirt));
        if send.send((ask.drawn, look_v, scene)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}
