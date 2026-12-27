// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The terrain background of the server joined** (roadmap O50): its
//! aerial photos, asked for tile by tile as a view needs them (protocol 5)
//! and kept on this computer ([`ohl_background::cache`]).
//!
//! - **Only the server joined is asked**, on the connection there is. It
//!   decides tile by tile what the user may see: a tile kept here is drawn
//!   once the server has said in this session that it is the one it has,
//!   and again every [`AGAIN`]. On its "none" the tile and the finer ones
//!   below it are deleted here and drawn no more.
//! - **Without the server** only in a working set exported for offline work
//!   from this computer: the tiles kept inside its area, and the coarse
//!   ones everybody may see, until the next connection says otherwise:
//!   that one asks about every sharp square kept in such an area, looked
//!   at or not.
//! - **A frame never waits**: the disk, the digests and the decoding are
//!   the work of threads of their own, which start with the first tile
//!   wanted, or where tiles are kept from before. Until a tile is there the next coarser one is drawn.
//!
//! A background only: nothing here is read by a check, a height, or an
//! export of terrain.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::emath::GuiRounding;
use ohl_background::cache::{self, Area, Owner, SetId, TileCache};
use ohl_background::photo;
use ohl_server::Invitation;
use ohl_server::client::Link;
use ohl_server::fetch::{self, BackgroundKind, FetchItem, Fetched, Queue};

use crate::model::Model;
use crate::scene::Layer;

/// Tiles in one list at most (the server takes 256).
const MAX_ASKED: usize = 200;

/// A list at most this often (the server takes ten a second).
const ASK_EVERY: Duration = Duration::from_millis(150);

/// What the server said of a tile is asked again after this.
const AGAIN: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 300 });

/// Decoded pictures kept for the views to take, bytes.
const PICTURES: usize = 64 << 20;

/// Bytes waiting to be written to the disk at most: beyond it a tile is
/// drawn and not kept.
const TO_KEEP: usize = 64 << 20;

/// Tiles known of at most.
const KNOWN: usize = 20_000;

/// Threads decoding pictures.
const DECODERS: usize = 2;

/// What the cache on the disk holds at most, bytes.
pub const DISK: u64 = 5_000_000_000;

static LIMIT: AtomicU64 = AtomicU64::new(DISK);

#[cfg(test)]
thread_local! {
    /// The cache's folder in a test (its window's thread); none: no cache,
    /// never the user's.
    pub(crate) static FOLDER: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The folder of the tiles kept: in OpenOHL's cache folder.
pub fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    return FOLDER.with(|f| f.borrow().clone());
    #[cfg(not(test))]
    ohl_io::cache::dir().map(|d| d.join("server-tiles"))
}

/// Whether there are tiles kept from before.
fn kept_before() -> bool {
    folder().is_some_and(|d| d.join(cache::FILE).exists())
}

fn open_cache(folder: Option<PathBuf>) -> TileCache {
    match folder {
        Some(d) => TileCache::open(&d, LIMIT.load(Ordering::Relaxed)),
        None => TileCache::none("this computer has no folder for it"),
    }
}

/// Whose tiles those of `invitation`'s server are.
fn owner(invitation: &Invitation, user: &str) -> Owner {
    Owner {
        server: ohl_core::text::hex(&invitation.fingerprint),
        user: user.to_owned(),
    }
}

/// A join of `user` was refused: where the server no longer knows them,
/// what is kept of it for them in `folder` ([`folder`]) is deleted. Not on
/// the window's thread.
pub fn join_refused(folder: Option<&Path>, invitation: &Invitation, user: &str, why: &str) {
    if why.contains(ohl_server::NOT_A_USER)
        && let Some(d) = folder
        && d.join(cache::FILE).exists()
    {
        TileCache::open(d, LIMIT.load(Ordering::Relaxed)).forget(&owner(invitation, user));
    }
}

/// `user` exported a working set for offline work, whose export's own
/// revision is `revision`: inside `area` (x0, y0, x1, y1) the tiles kept are
/// drawn without the server. Not on the window's thread.
fn exported(folder: Option<PathBuf>, owner: &Owner, revision: &str, area: [f64; 4]) {
    if let Some(d) = folder {
        let [x0, y0, x1, y1] = area;
        open_cache(Some(d)).exported(revision, owner, ([x0, y0], [x1, y1]));
    }
}

/// Notes the export written to `file` for its tiles, in the background.
pub fn note_export(model: &Model, file: PathBuf) {
    let Some(r) = &model.remote else {
        return;
    };
    let (of, folder) = (owner(&r.invitation, &r.link.user), folder());
    std::thread::spawn(move || {
        let meta = ohl_session::Session::open(&file).and_then(|s| s.offline_meta());
        match meta {
            Ok(Some(m)) => exported(folder, &of, &m.export, m.area),
            Ok(None) => {}
            Err(e) => log::warn!("the export's area not noted: {e}"),
        }
    });
}

/// A tile: its level, column and row (aerial photos).
pub type Key = photo::Key;

/// A set's grid as [`photo::PhotoModel`] reckons with it.
fn grid(k: &BackgroundKind) -> Option<photo::PhotoModel> {
    let levels = -10..=30;
    let good = k.side == ohl_background::TILE
        && k.cell > 0.0
        && [k.x0, k.y0, k.cell].iter().all(|v| v.is_finite())
        && levels.contains(&k.finest)
        && levels.contains(&k.coarsest)
        && k.finest <= k.coarsest;
    good.then(|| photo::PhotoModel {
        crs: k.crs.clone(),
        x0: k.x0,
        y0: k.y0,
        px: k.cell,
        finest: k.finest,
        coarsest: k.coarsest,
        reach: 1e300,
        far_level: k.everywhere,
    })
}

/// Whether two systems are the same, as far as both are named.
fn same_system(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    a.is_empty() || b.is_empty() || a.eq_ignore_ascii_case(b)
}

/// Work for the disk's thread, in this order.
enum Disk {
    /// The server's photos as it told them now (none: it has none).
    Told(Owner, Option<BackgroundKind>),
    Export(String),
    LookUp(Vec<Key>),
    Read(Key),
    Delete(Key),
}

/// A tile's bytes to decode.
struct Raw {
    generation: u64,
    key: Key,
    digest: String,
    bytes: Vec<u8>,
    /// Checked and kept already.
    from_disk: bool,
}

/// What the threads tell.
enum Told {
    /// What the export allows: its area, its set.
    Export(Option<(Area, BackgroundKind)>),
    /// Sharp squares kept in an export's area: to be asked about.
    Check(Vec<(Key, Option<String>)>),
    /// The digest of the tile kept, if one is.
    Known(Key, Option<String>),
    Picture(Key, String, Arc<egui::ColorImage>),
    /// Not on the disk any more.
    Lost(Key),
    /// Bytes that are no picture.
    Broken(Key),
}

#[derive(Default)]
struct Work {
    quit: bool,
    /// Raised when the sets change: older work is passed over.
    generation: u64,
    disk: VecDeque<(u64, Disk)>,
    raw: VecDeque<Raw>,
    keep: VecDeque<Raw>,
    keep_bytes: usize,
    limit: u64,
    /// Places the server has none at: nothing below one is written.
    none: HashSet<Key>,
}

impl Work {
    /// Whether the server said "none" at `key` or above it.
    fn is_none(&self, key: Key) -> bool {
        !self.none.is_empty() && (key.0..=30).any(|l| self.none.contains(&above(key, l)))
    }
}

/// The tile of level `level` that `key` is a part of.
fn above((l, x, y): Key, level: i8) -> Key {
    let up = u32::from(level.abs_diff(l)).min(31);
    (level.max(l), x >> up, y >> up)
}

#[derive(Default)]
struct Shared {
    work: Mutex<Work>,
    disk: Condvar,
    decode: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Work> {
        self.work
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn ask(&self, generation: u64, what: Disk) {
        let mut w = self.lock();
        if let Disk::Delete(key) = &what {
            // (Neither it nor one below it is written after it.)
            w.none.insert(*key);
            w.keep.retain(|r| above(r.key, key.0) != *key);
            w.keep_bytes = w.keep.iter().map(|r| r.bytes.len()).sum();
        }
        w.disk.push_back((generation, what));
        drop(w);
        self.disk.notify_one();
    }
}

/// What the disk's thread does next.
enum Next {
    Ask(u64, Disk),
    Keep(Raw),
    Room,
}

fn next(sh: &Shared, room: &mut bool) -> Option<Next> {
    let mut w = sh.lock();
    loop {
        if w.quit {
            return None;
        }
        if let Some((g, d)) = w.disk.pop_front() {
            return Some(Next::Ask(g, d));
        }
        if let Some(r) = w.keep.pop_front() {
            w.keep_bytes = w.keep_bytes.saturating_sub(r.bytes.len());
            // (Looked at once what waits is written.)
            *room = true;
            return Some(Next::Keep(r));
        }
        if std::mem::take(room) {
            return Some(Next::Room);
        }
        w = sh
            .disk
            .wait(w)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

/// The squares of `set` whose sharp tiles kept could be drawn without the
/// server: those of the last level before the one everybody sees, in the
/// areas of `owner`'s exports, with the digest of the one kept. The server shows or refuses such a square
/// whole.
fn to_check(
    cache: &mut TileCache,
    owner: &Owner,
    set: SetId,
    grid: &photo::PhotoModel,
) -> Vec<(Key, Option<String>)> {
    let areas = cache.areas(owner);
    if areas.is_empty() {
        return Vec::new();
    }
    let sharp = cache.finer_than(set, grid.far_level);
    let squares: BTreeSet<Key> = sharp
        .into_iter()
        .map(|k| above(k, grid.far_level - 1))
        .collect();
    let mut out: Vec<Key> = squares.into_iter().collect();
    out.retain(|k| areas.iter().any(|a| meet(grid.tile_bounds(*k), *a)));
    let with = |k: Key| (k, cache.digest_at(set, k));
    out.into_iter().map(with).collect()
}

/// Whether two areas meet.
fn meet(a: Area, b: Area) -> bool {
    (0..2).all(|k| a.0[k] <= b.1[k] && a.1[k] >= b.0[k])
}

/// The disk's thread: looks up and reads what is kept, keeps what came,
/// goes back under the limit when nothing else is to do.
fn disk_thread(
    sh: &Shared,
    folder: Option<PathBuf>,
    send: &Sender<(u64, Told)>,
    ctx: &egui::Context,
) {
    let mut cache = open_cache(folder);
    let mut set: Option<SetId> = None;
    let mut of = 0;
    // (What the last run left over the limit.)
    let mut room = true;
    while let Some(n) = next(sh, &mut room) {
        let tell = |g: u64, t: Told| {
            let _ = send.send((g, t));
        };
        match n {
            Next::Room => {
                cache.set_limit(sh.lock().limit);
                room = cache.make_room();
            }
            Next::Keep(r) => {
                if let Some(s) = set.filter(|_| r.generation == of) {
                    cache.keep(s, r.key, &r.digest, &r.bytes);
                }
            }
            Next::Ask(g, Disk::Told(owner, kind)) => {
                of = g;
                room = true;
                set = None;
                let Some(kind) = kind else {
                    cache.untold(&owner, fetch::PHOTO);
                    continue;
                };
                let text = serde_json::to_string(&kind).unwrap_or_default();
                set = cache.set(&owner, &kind.kind, &kind.of, &text);
                if let Some((s, grid)) = set.zip(grid(&kind)) {
                    let squares = to_check(&mut cache, &owner, s, &grid);
                    if !squares.is_empty() {
                        tell(g, Told::Check(squares));
                        ctx.request_repaint();
                    }
                }
            }
            Next::Ask(g, Disk::Export(revision)) => {
                of = g;
                let found = cache.of_export(&revision).and_then(|(area, sets)| {
                    sets.into_iter().find_map(|(id, grid)| {
                        let kind: BackgroundKind = serde_json::from_str(&grid).ok()?;
                        (kind.kind == fetch::PHOTO).then_some((id, area, kind))
                    })
                });
                set = found.as_ref().map(|f| f.0);
                tell(g, Told::Export(found.map(|(_, area, kind)| (area, kind))));
                ctx.request_repaint();
            }
            Next::Ask(g, Disk::LookUp(keys)) => {
                for k in keys {
                    tell(g, Told::Known(k, set.and_then(|s| cache.digest_at(s, k))));
                }
                ctx.request_repaint();
            }
            Next::Ask(g, Disk::Read(key)) => match set.and_then(|s| cache.read(s, key)) {
                Some((digest, bytes)) => {
                    sh.lock().raw.push_back(Raw {
                        generation: g,
                        key,
                        digest,
                        bytes,
                        from_disk: true,
                    });
                    sh.decode.notify_one();
                }
                None => {
                    tell(g, Told::Lost(key));
                    ctx.request_repaint();
                }
            },
            Next::Ask(g, Disk::Delete(key)) => {
                if let Some(s) = set.filter(|_| g == of) {
                    cache.delete(s, key);
                }
            }
        }
    }
}

/// A photo tile's bytes as an image; clear where there is no picture.
fn image_of(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let p = photo::decode(bytes)?;
    let pixels = p
        .rgb
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .map(|(k, c)| {
            if p.gap(k) {
                egui::Color32::TRANSPARENT
            } else {
                egui::Color32::from_rgb(c[0], c[1], c[2])
            }
        })
        .collect();
    Ok(egui::ColorImage::new([p.w, p.h], pixels))
}

/// A decoder: checks the digest of what came, makes the picture, hands the
/// bytes on to be kept.
fn decoder(sh: &Shared, send: &Sender<(u64, Told)>, ctx: &egui::Context) {
    loop {
        let raw = {
            let mut w = sh.lock();
            loop {
                if w.quit {
                    return;
                }
                if let Some(r) = w.raw.pop_front() {
                    if r.generation == w.generation {
                        break r;
                    }
                    continue;
                }
                w = sh
                    .decode
                    .wait(w)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let (g, key) = (raw.generation, raw.key);
        let good = raw.from_disk || cache::digest(&raw.bytes).eq_ignore_ascii_case(&raw.digest);
        let made = if good {
            image_of(&raw.bytes)
        } else {
            Err("not the bytes of its digest".into())
        };
        let told = match made {
            Ok(image) => Told::Picture(key, raw.digest.clone(), Arc::new(image)),
            Err(e) => {
                log::warn!("a tile of the server's background: {e}");
                Told::Broken(key)
            }
        };
        let keep = !raw.from_disk && matches!(told, Told::Picture(..));
        let _ = send.send((g, told));
        ctx.request_repaint();
        if keep {
            let mut w = sh.lock();
            if w.keep_bytes + raw.bytes.len() <= TO_KEEP && !w.is_none(key) {
                w.keep_bytes += raw.bytes.len();
                w.keep.push_back(raw);
                sh.disk.notify_one();
            }
        }
    }
}

/// The threads, while they run.
struct Threads {
    shared: Arc<Shared>,
    told: Receiver<(u64, Told)>,
}

impl Threads {
    fn start(ctx: &egui::Context) -> Self {
        let shared = Arc::new(Shared::default());
        shared.lock().limit = LIMIT.load(Ordering::Relaxed);
        let (send, told) = channel();
        let folder = folder();
        let (sh, s, c) = (shared.clone(), send.clone(), ctx.clone());
        std::thread::spawn(move || disk_thread(&sh, folder, &s, &c));
        for _ in 0..DECODERS {
            let (sh, s, c) = (shared.clone(), send.clone(), ctx.clone());
            std::thread::spawn(move || decoder(&sh, &s, &c));
        }
        Self { shared, told }
    }
}

impl Drop for Threads {
    fn drop(&mut self) {
        self.shared.lock().quit = true;
        self.shared.disk.notify_all();
        self.shared.decode.notify_all();
    }
}

/// What is known of a tile.
enum State {
    /// Looked up on the disk.
    Looking,
    /// Its digest here, if it is kept: the server is to be asked.
    Known(Option<String>),
    /// Being read or decoded.
    Making,
    /// The server has none for this user (or it is no picture).
    None(Instant),
    /// There, as the server said at this time.
    Here {
        version: u64,
        digest: String,
        said: Instant,
        picture: Option<Arc<egui::ColorImage>>,
    },
}

struct Tile {
    state: State,
    used: u64,
}

/// A tile for a view.
pub enum Got {
    /// There is none.
    Nothing,
    /// On its way.
    Coming,
    /// The one the view holds.
    Same,
    /// A picture to take, with its version.
    New(u64, Arc<egui::ColorImage>),
}

/// Where the tiles come from.
#[derive(Default)]
enum From {
    #[default]
    Nowhere,
    /// The server joined, as this user.
    Server(Owner),
    /// What is kept, inside the area of an export.
    Export(String, Option<Area>),
}

#[derive(Default)]
struct Inner {
    from: From,
    set: Option<(BackgroundKind, photo::PhotoModel)>,
    /// The project's file looked at for an export.
    looked: bool,
    /// What an export allows is being looked up.
    looking: bool,
    /// The server refused to let the user in again.
    out: bool,
    threads: Option<Threads>,
    generation: u64,
    versions: u64,
    clock: u64,
    tiles: HashMap<Key, Tile>,
    /// What the views want of the server, with how near it is.
    wishes: HashMap<Key, f64>,
    look_up: Vec<Key>,
    /// Asked after what the views want: squares an export could show.
    checks: BTreeMap<Key, Option<String>>,
    /// What the server has was handed to the disk's thread.
    told: bool,
    asked: BTreeMap<Key, u64>,
    ids: HashMap<u64, Key>,
    next: u64,
    not_before: Option<Instant>,
    /// Decoded pictures held, bytes.
    pictures: usize,
    stats: Stats,
}

/// What came and went.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Lists sent.
    pub lists: u64,
    /// Tiles whose bytes the server sent.
    pub sent: u64,
    /// Tiles the server said are those kept here.
    pub have: u64,
}

/// The background's tiles, for the views of one project.
#[derive(Default)]
pub struct ServerTiles(Mutex<Inner>);

impl std::fmt::Debug for ServerTiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerTiles").finish_non_exhaustive()
    }
}

fn size_of(image: &egui::ColorImage) -> usize {
    4 * image.pixels.len()
}

impl Inner {
    /// Everything of the set before let go.
    fn clear(&mut self) {
        self.generation += 1;
        self.tiles.clear();
        self.wishes.clear();
        self.look_up.clear();
        self.checks.clear();
        self.asked.clear();
        self.ids.clear();
        self.pictures = 0;
        if let Some(t) = &self.threads {
            let mut w = t.shared.lock();
            w.generation = self.generation;
            w.raw.clear();
            w.none.clear();
        }
    }

    /// The set there is now.
    fn set_to(&mut self, kind: Option<BackgroundKind>) {
        self.clear();
        self.set = kind.and_then(|k| grid(&k).map(|g| (k, g)));
        self.tell_disk();
    }

    /// Hands what the server has now to the disk's thread, if it runs.
    fn tell_disk(&mut self) {
        if let From::Server(o) = &self.from {
            let kind = self.set.as_ref().map(|s| s.0.clone());
            self.ask_disk(Disk::Told(o.clone(), kind));
        }
    }

    /// The threads, started with the first tile wanted.
    fn start(&mut self, ctx: &egui::Context) {
        if self.threads.is_some() {
            return;
        }
        let t = Threads::start(ctx);
        t.shared.lock().generation = self.generation;
        self.threads = Some(t);
        self.tell_disk();
    }

    fn ask_disk(&self, what: Disk) {
        if let Some(t) = &self.threads {
            t.shared.ask(self.generation, what);
        }
    }

    /// Whether a tile kept may be drawn without the server.
    fn allowed(&self, key: Key) -> bool {
        let (From::Export(_, Some(area)), Some((_, g))) = (&self.from, &self.set) else {
            return false;
        };
        key.0 >= g.far_level || meet(g.tile_bounds(key), *area)
    }

    fn want(&mut self, key: Key, near: f64, holds: Option<u64>) -> Got {
        let (clock, server) = (self.clock, matches!(self.from, From::Server(_)));
        let allowed = !server && self.allowed(key);
        let Some(t) = self.tiles.get_mut(&key) else {
            self.tiles.insert(
                key,
                Tile {
                    state: State::Looking,
                    used: clock,
                },
            );
            self.look_up.push(key);
            return Got::Coming;
        };
        t.used = clock;
        let mut wish = false;
        let mut read = false;
        let got = match &mut t.state {
            State::Looking | State::Making => Got::Coming,
            // (Not kept, but a finer one may be.)
            State::Known(None) if !server && allowed => Got::Coming,
            State::Known(_) if server => {
                wish = true;
                Got::Coming
            }
            State::Known(_) if allowed => {
                t.state = State::Making;
                read = true;
                Got::Coming
            }
            State::Known(_) => Got::Nothing,
            State::None(at) => {
                wish = server && at.elapsed() > AGAIN;
                Got::Nothing
            }
            State::Here {
                version,
                digest,
                said,
                picture,
            } => {
                wish = server && said.elapsed() > AGAIN;
                if wish && picture.is_none() && holds != Some(*version) {
                    // (Not from the disk before the server said so again.)
                    t.state = State::Known(Some(std::mem::take(digest)));
                    Got::Coming
                } else if holds == Some(*version) {
                    Got::Same
                } else if let Some(p) = picture {
                    Got::New(*version, p.clone())
                } else {
                    // (Let go of here; it is on the disk, or asked again.)
                    t.state = State::Making;
                    read = true;
                    Got::Coming
                }
            }
        };
        if read {
            self.ask_disk(Disk::Read(key));
        }
        if wish {
            let w = self.wishes.entry(key).or_insert(near);
            *w = w.min(near);
        }
        got
    }

    /// A tile's state from now on; the picture it had is let go.
    fn put(&mut self, key: Key, state: State) {
        let size = |s: &State| match s {
            State::Here {
                picture: Some(p), ..
            } => size_of(p),
            _ => 0,
        };
        self.pictures += size(&state);
        let (clock, new) = (self.clock, state);
        let t = self.tiles.entry(key).or_insert(Tile {
            state: State::Looking,
            used: clock,
        });
        let old = std::mem::replace(&mut t.state, new);
        self.pictures = self.pictures.saturating_sub(size(&old));
    }

    /// Everything known below `key` let go.
    fn forget_below(&mut self, (level, x, y): Key) {
        for q in 0..4 {
            let (Some(x), Some(y)) = (x.checked_mul(2), y.checked_mul(2)) else {
                return;
            };
            let Some(l) = level.checked_sub(1) else {
                return;
            };
            let child = (l, x + (q & 1), y + (q >> 1));
            self.wishes.remove(&child);
            if let Some(t) = self.tiles.remove(&child) {
                if let State::Here {
                    picture: Some(p), ..
                } = t.state
                {
                    self.pictures = self.pictures.saturating_sub(size_of(&p));
                }
                self.forget_below(child);
            }
        }
    }

    fn told(&mut self, t: Told) {
        match t {
            Told::Check(squares) => self.checks = squares.into_iter().collect(),
            Told::Export(found) => {
                self.looking = false;
                if let From::Export(_, area) = &mut self.from {
                    *area = found.as_ref().map(|f| f.0);
                }
                self.set = found.and_then(|(_, k)| grid(&k).map(|g| (k, g)));
            }
            Told::Known(key, digest) => {
                if let Some(t) = self.tiles.get_mut(&key)
                    && matches!(t.state, State::Looking)
                {
                    t.state = State::Known(digest);
                }
            }
            Told::Picture(key, digest, image) => {
                self.versions += 1;
                let state = State::Here {
                    version: self.versions,
                    digest,
                    said: Instant::now(),
                    picture: Some(image),
                };
                // (Refused since: not drawn.)
                if self
                    .tiles
                    .get(&key)
                    .is_some_and(|t| !matches!(t.state, State::None(_)))
                {
                    self.put(key, state);
                }
            }
            Told::Lost(key) => self.put(key, State::Known(None)),
            Told::Broken(key) => self.put(key, State::None(Instant::now())),
        }
    }

    /// The server's answer to a tile asked for.
    fn answered(&mut self, f: Fetched) {
        let h = f.header;
        let Some(key) = self.ids.remove(&h.id) else {
            return;
        };
        self.asked.remove(&key);
        self.checks.remove(&key);
        match (h.state, h.digest) {
            (fetch::State::Sent, Some(digest)) => {
                self.stats.sent += 1;
                // (One drawn already stays until the new one is made.)
                let here = self
                    .tiles
                    .get(&key)
                    .is_some_and(|t| matches!(t.state, State::Here { .. }));
                if !here {
                    self.put(key, State::Making);
                }
                if let Some(t) = &self.threads {
                    let mut w = t.shared.lock();
                    w.none.remove(&key);
                    w.raw.push_back(Raw {
                        generation: self.generation,
                        key,
                        digest,
                        bytes: f.bytes,
                        from_disk: false,
                    });
                    drop(w);
                    t.shared.decode.notify_one();
                }
            }
            (fetch::State::Have, _) => {
                self.stats.have += 1;
                match self.tiles.get_mut(&key).map(|t| &mut t.state) {
                    Some(State::Here { said, .. }) => *said = Instant::now(),
                    Some(State::Known(Some(_))) => {
                        self.put(key, State::Making);
                        self.ask_disk(Disk::Read(key));
                    }
                    _ => {}
                }
            }
            _ => {
                self.put(key, State::None(Instant::now()));
                self.forget_below(key);
                self.ask_disk(Disk::Delete(key));
            }
        }
    }

    /// The tiles wanted now, the coarse ones first, asked of the server.
    fn ask_server(&mut self, link: &Link) {
        if self.not_before.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let Some((set, _)) = &self.set else {
            return;
        };
        // (Answered since the views wished for it: not again.)
        let open = |k: &Key| match self.tiles.get(k).map(|t| &t.state) {
            Some(State::Known(_)) => true,
            Some(State::None(at)) => at.elapsed() > AGAIN,
            Some(State::Here { said, .. }) => said.elapsed() > AGAIN,
            _ => false,
        };
        let wishes = self.wishes.iter().map(|(k, n)| (*k, *n));
        let mut list: Vec<(Key, f64)> = wishes.filter(|(k, _)| open(k)).collect();
        list.sort_by(|a, b| b.0.0.cmp(&a.0.0).then(a.1.total_cmp(&b.1)));
        list.truncate(MAX_ASKED);
        let wished: HashSet<Key> = list.iter().map(|l| l.0).collect();
        let checks = self.checks.keys().filter(|k| !wished.contains(*k));
        let room = MAX_ASKED - list.len();
        list.extend(checks.take(room).map(|k| (*k, 0.0)));
        if list.len() == self.asked.len() && list.iter().all(|(k, _)| self.asked.contains_key(k)) {
            return;
        }
        let mut now = BTreeMap::new();
        let mut items = Vec::with_capacity(list.len());
        for (key, _) in list {
            let id = self.asked.get(&key).copied().unwrap_or_else(|| {
                self.next += 1;
                self.ids.insert(self.next, key);
                self.next
            });
            now.insert(key, id);
            let have = match self.tiles.get(&key).map(|t| &t.state) {
                Some(State::Known(d)) => d.clone(),
                Some(State::Here { digest, .. }) => Some(digest.clone()),
                _ => self.checks.get(&key).cloned().flatten(),
            };
            items.push(FetchItem {
                id,
                kind: set.kind.clone(),
                of: set.of.clone(),
                level: key.0,
                x: key.1,
                y: key.2,
                classes: Vec::new(),
                have,
            });
        }
        // (What is no more in the list may still be on its way.)
        if self.ids.len() > 4 * MAX_ASKED {
            let old = self.next.saturating_sub(2 * MAX_ASKED as u64);
            let asked: HashSet<u64> = now.values().copied().collect();
            self.ids.retain(|id, _| *id > old || asked.contains(id));
        }
        self.asked = now;
        self.stats.lists += 1;
        self.not_before = Some(Instant::now() + ASK_EVERY);
        // (Not connected any more: said by the connection itself.)
        let _ = link.fetch(Queue::View, items);
    }

    /// The pictures and tiles not used lately let go, over their limits.
    fn let_go(&mut self) {
        if self.pictures > PICTURES {
            let mut old: Vec<(u64, Key)> = self
                .tiles
                .iter()
                .filter(|(_, t)| {
                    matches!(
                        t.state,
                        State::Here {
                            picture: Some(_),
                            ..
                        }
                    )
                })
                .map(|(k, t)| (t.used, *k))
                .collect();
            old.sort_unstable();
            for (_, k) in old {
                if self.pictures <= PICTURES {
                    break;
                }
                if let Some(State::Here { picture, .. }) =
                    self.tiles.get_mut(&k).map(|t| &mut t.state)
                    && let Some(p) = picture.take()
                {
                    self.pictures = self.pictures.saturating_sub(size_of(&p));
                }
            }
        }
        if self.tiles.len() > KNOWN {
            let clock = self.clock;
            let asked = &self.asked;
            self.tiles
                .retain(|k, t| t.used + 1 >= clock || asked.contains_key(k));
            let held = self.tiles.values().map(|t| match &t.state {
                State::Here {
                    picture: Some(p), ..
                } => size_of(p),
                _ => 0,
            });
            self.pictures = held.sum();
        }
    }
}

impl ServerTiles {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Once a frame, before the views: where the tiles come from, what came,
    /// what the views wanted in the frame before asked for.
    pub fn frame(&self, model: &Model, ctx: &egui::Context) {
        let mut me = self.lock();
        let joined = model
            .remote
            .as_ref()
            .and_then(|r| Some((r, r.network.as_ref()?)));
        match joined {
            Some((r, _)) if me.out && r.closed.is_some() => {}
            Some((r, n)) => {
                me.out = false;
                let info = n.info.as_ref();
                let told = info.map_or(&[][..], |i| &i.background);
                let set = told.iter().find(|k| k.kind == fetch::PHOTO);
                let server = matches!(me.from, From::Server(_));
                if !server || me.set.as_ref().map(|s| &s.0) != set {
                    if !server {
                        me.from = From::Server(owner(&r.invitation, &r.link.user));
                    }
                    // (One whose grid makes no sense is none.)
                    let set = set.filter(|k| grid(k).is_some());
                    if !server || set.is_some() || me.set.is_some() {
                        me.set_to(set.cloned());
                    }
                } else if !me.told && info.is_some() {
                    me.tell_disk();
                }
                if info.is_some() && !me.told {
                    me.told = true;
                    // (Tiles kept from before are asked about though
                    // nothing is drawn.)
                    if me.threads.is_none() && kept_before() {
                        me.start(ctx);
                    }
                }
                while let Some(f) = r.link.fetched() {
                    me.answered(f);
                }
            }
            None if !me.looked => {
                me.looked = true;
                let meta = model
                    .session()
                    .and_then(|s| s.offline_meta().ok().flatten());
                if let Some(m) = meta {
                    me.from = From::Export(m.export, None);
                }
            }
            None => {}
        }
        if let Some(t) = &me.threads {
            let (told, now) = (t.told.try_iter().collect::<Vec<_>>(), me.generation);
            for (g, t) in told {
                if g == now {
                    me.told(t);
                }
            }
            if !me.look_up.is_empty() {
                let keys = std::mem::take(&mut me.look_up);
                me.ask_disk(Disk::LookUp(keys));
            }
            if let Some((r, _)) = joined
                && r.closed.is_none()
            {
                me.ask_server(&r.link);
                if !(me.asked.is_empty() && me.wishes.is_empty() && me.checks.is_empty()) {
                    ctx.request_repaint_after(Duration::from_millis(30));
                }
            }
            me.let_go();
        }
        me.wishes.clear();
        me.clock += 1;
    }

    /// Joined again, or the server has another file: everything is to be
    /// said again, and drawn meanwhile.
    pub fn again(&self) {
        let mut me = self.lock();
        me.told = false;
        me.asked.clear();
        me.ids.clear();
        me.not_before = None;
        let Some(before) = Instant::now().checked_sub(2 * AGAIN) else {
            me.clear();
            return;
        };
        for t in me.tiles.values_mut() {
            match &mut t.state {
                State::Here { said, .. } => *said = before,
                State::None(at) => *at = before,
                _ => {}
            }
        }
    }

    /// The server let the user in no more: nothing of it is drawn from now
    /// on (what the disk held is deleted by [`join_refused`]).
    pub fn not_allowed(&self) {
        let mut me = self.lock();
        me.set_to(None);
        me.out = true;
    }

    /// The server did not take the last list: the same again in a while.
    pub fn refused(&self) {
        let mut me = self.lock();
        me.asked.clear();
        me.not_before = Some(Instant::now() + Duration::from_secs(1));
    }

    /// The photos' grid when they may be drawn in a project of system
    /// `crs`; asked for the first time, an export's is looked up.
    fn photos(&self, crs: &str, ctx: &egui::Context) -> Option<photo::PhotoModel> {
        let mut me = self.lock();
        match (&me.from, &me.set) {
            (From::Nowhere, _) | (From::Server(_), None) => return None,
            (From::Export(revision, None), None) if me.threads.is_none() => {
                let ask = Disk::Export(revision.clone());
                me.start(ctx);
                me.ask_disk(ask);
                me.looking = true;
                return None;
            }
            (_, None) => return None,
            (_, Some(_)) => {}
        }
        me.start(ctx);
        let g = &me.set.as_ref()?.1;
        same_system(&g.crs, crs).then(|| g.clone())
    }

    /// Tile `key` for a view that holds version `holds` of it; `near`: how
    /// near it is, the nearer the sooner.
    fn want(&self, key: Key, near: f64, holds: Option<u64>) -> Got {
        self.lock().want(key, near, holds)
    }

    /// What there is to say of the photos in a project of system `crs`:
    /// whose they are, or why there are none.
    pub fn said(&self, crs: &str) -> Result<String, String> {
        let me = self.lock();
        match (&me.from, &me.set) {
            (From::Nowhere, _) => Err("only in a project joined on a network's server".into()),
            (From::Server(_), None) => Err("the server keeps none".into()),
            (From::Export(..), None) => {
                Err("none kept on this computer for this working set".into())
            }
            (_, Some((k, _))) if !same_system(&k.crs, crs) => Err(format!(
                "not drawn: the server's are in another coordinate system ({})",
                k.crs
            )),
            (_, Some((k, _))) => Ok(k.credit.trim().to_owned()),
        }
    }

    /// Those of the export of this revision, without its project's file.
    #[cfg(test)]
    pub(crate) fn of_export(revision: &str) -> Self {
        Self(Mutex::new(Inner {
            from: From::Export(revision.into(), None),
            looked: true,
            ..Inner::default()
        }))
    }

    /// Whether the views' last frame waits for nothing.
    #[cfg(test)]
    pub(crate) fn at_rest(&self) -> bool {
        let me = self.lock();
        !me.looking
            && me.asked.is_empty()
            && me.wishes.is_empty()
            && me.checks.is_empty()
            && me.look_up.is_empty()
            && !me
                .tiles
                .values()
                .any(|t| matches!(t.state, State::Looking | State::Making) && t.used + 2 > me.clock)
    }

    /// What came and went.
    #[cfg(test)]
    pub(crate) fn stats(&self) -> Stats {
        self.lock().stats
    }
}

/// Textures of the plan at most: 256 kB each.
const PLAN_TEXTURES: usize = 500;

/// Textures made in one frame at most.
const PLAN_UPLOADS: usize = 8;

/// A pixel of the photos is this many of the screen's at most.
const PIXEL: f64 = 1.5;

/// Tiles across the view at the coarsest level at most: farther out the
/// photos are too small to show.
const COARSEST: i64 = 16;

/// The photos under the plan: the tiles drawn, as textures.
#[derive(Default)]
pub struct PlanPhotos {
    textures: HashMap<Key, (u64, egui::TextureHandle, u64)>,
    frame: u64,
    /// Tiles drawn in the last frame.
    pub drawn: usize,
}

/// The photos' grid.
#[cfg(test)]
pub(crate) fn grid_of(tiles: &ServerTiles) -> Option<photo::PhotoModel> {
    tiles.lock().set.as_ref().map(|s| s.1.clone())
}

/// A walk down the tiles of a view.
struct Walk<'a> {
    tiles: &'a ServerTiles,
    grid: &'a photo::PhotoModel,
    ctx: &'a egui::Context,
    view: Area,
    level: i8,
    uploads: usize,
    late: bool,
    draw: Vec<Key>,
}

impl PlanPhotos {
    /// The finest level drawn in the last frame.
    #[cfg(test)]
    pub(crate) fn finest(&self) -> Option<i8> {
        let drawn = self.textures.iter().filter(|(_, t)| t.2 == self.frame);
        drawn.map(|(k, _)| k.0).min()
    }

    /// Whether `key` can be drawn: its texture made or renewed.
    fn ready(&mut self, w: &mut Walk<'_>, key: Key) -> Option<bool> {
        let (lo, hi) = w.grid.tile_bounds(key);
        let away = (0..2)
            .map(|k| 0.5 * (lo[k] + hi[k]) - 0.5 * (w.view.0[k] + w.view.1[k]))
            .fold(0.0, |a: f64, d| a.hypot(d));
        let holds = self.textures.get(&key).map(|t| t.0);
        match w.tiles.want(key, away, holds) {
            Got::Nothing => {
                self.textures.remove(&key);
                return None;
            }
            Got::New(version, image) if w.uploads < PLAN_UPLOADS => {
                w.uploads += 1;
                let name = format!("server-photo-{}-{}-{}", key.0, key.1, key.2);
                let t = w
                    .ctx
                    .load_texture(name, image, egui::TextureOptions::LINEAR);
                self.textures.insert(key, (version, t, 0));
            }
            Got::New(..) => w.late = true,
            Got::Coming | Got::Same => {}
        }
        Some(self.textures.contains_key(&key))
    }

    /// Goes down from `key` to the level wanted; `best`: the finest tile
    /// above it that can be drawn. A tile that is not there yet is passed
    /// through; one the server has not ends the way down: it has none of
    /// the finer ones either, nor may the user see them.
    fn visit(&mut self, w: &mut Walk<'_>, key: Key, best: Option<Key>) {
        let (lo, hi) = w.grid.tile_bounds(key);
        if (0..2).any(|k| lo[k] >= w.view.1[k] || hi[k] <= w.view.0[k]) {
            return;
        }
        let ready = self.ready(w, key);
        let best = if ready == Some(true) { Some(key) } else { best };
        if key.0 <= w.level || ready.is_none() {
            w.draw.extend(best);
            return;
        }
        let (level, x, y) = key;
        for q in 0..4 {
            let (Some(x), Some(y)) = (x.checked_mul(2), y.checked_mul(2)) else {
                return;
            };
            self.visit(w, (level - 1, x + (q & 1), y + (q >> 1)), best);
        }
    }

    /// Draws the photos over `view` (lowest and highest x and y shown) under
    /// the plan; `to_screen` maps the project's coordinates, `scale`: points
    /// of the screen a metre. Whether there was anything to draw.
    pub fn paint(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        model: &Model,
        view: Area,
        to_screen: &dyn Fn([f64; 3]) -> egui::Pos2,
        scale: f64,
    ) -> bool {
        self.drawn = 0;
        let tiles = &model.server_tiles;
        let Some(grid) = tiles.photos(&model.line.crs, ctx) else {
            self.textures.clear();
            return false;
        };
        self.frame += 1;
        let metres = PIXEL / (scale * f64::from(ctx.pixels_per_point()));
        let level = grid.level_for(metres);
        let (from, to) = grid.tiles_on(grid.coarsest, view);
        if (0..2).any(|k| to[k] - from[k] > COARSEST) {
            return false;
        }
        let mut w = Walk {
            tiles,
            grid: &grid,
            ctx,
            view,
            level,
            uploads: 0,
            late: false,
            draw: Vec::new(),
        };
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                if let (Ok(x), Ok(y)) = (i32::try_from(x), i32::try_from(y)) {
                    self.visit(&mut w, (grid.coarsest, x, y), None);
                }
            }
        }
        // The coarse ones first: a finer one lies over them.
        let (mut draw, late) = (w.draw, w.late);
        draw.sort_unstable_by(|a, b| b.cmp(a));
        draw.dedup();
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        for key in &draw {
            if let Some((_, t, used)) = self.textures.get_mut(key) {
                *used = self.frame;
                let (lo, hi) = grid.tile_bounds(*key);
                // (On whole pixels: no seam between two tiles.)
                let r = egui::Rect::from_two_pos(
                    to_screen([lo[0], lo[1], 0.0]),
                    to_screen([hi[0], hi[1], 0.0]),
                )
                .round_to_pixels(ctx.pixels_per_point());
                painter.image(t.id(), r, uv, egui::Color32::WHITE);
            }
        }
        self.drawn = draw.len();
        if late {
            ctx.request_repaint();
        }
        if self.textures.len() > PLAN_TEXTURES {
            let mut old: Vec<(u64, Key)> = self.textures.iter().map(|(k, t)| (t.2, *k)).collect();
            old.sort_unstable();
            let extra = self.textures.len() - PLAN_TEXTURES;
            for (used, k) in old.into_iter().take(extra) {
                if used < self.frame {
                    self.textures.remove(&k);
                }
            }
        }
        !draw.is_empty()
    }
}

/// What stands wherever the photos are drawn: that they are a background,
/// and whose they are.
pub fn credit_line(credit: &str) -> String {
    let of = if credit.is_empty() {
        String::new()
    } else {
        format!(" · photos: {credit}")
    };
    format!("background only, no check reads it{of}")
}

/// [`credit_line`] in the lower right corner of the plan.
pub fn paint_credit(painter: &egui::Painter, rect: egui::Rect, model: &Model) {
    let Ok(credit) = model.server_tiles.said(&model.line.crs) else {
        return;
    };
    let font = egui::FontId::proportional(11.0);
    let text = painter.layout(
        credit_line(&credit),
        font,
        egui::Color32::from_gray(230),
        (rect.width() - 16.0).max(40.0),
    );
    let at = rect.right_bottom() - text.size() - egui::vec2(8.0, 6.0);
    let back = egui::Rect::from_min_size(at, text.size()).expand(3.0);
    painter.rect_filled(back, 2.0, egui::Color32::from_black_alpha(150));
    painter.galley(at, text, egui::Color32::WHITE);
}

/// Project › Terrain › Backgrounds' row: shown or not, whose they are or
/// why there are none.
pub fn menu_row(ui: &mut egui::Ui, r: &mut crate::app::Ready) {
    let name = "Server's aerial photos (plan)";
    match r.model.server_tiles.said(&r.model.line.crs) {
        Err(why) => {
            ui.add_enabled(false, egui::Button::new("Server's aerial photos: none"))
                .on_disabled_hover_text(why);
        }
        Ok(credit) => {
            let mut on = r.visible.contains(&Layer::ServerPhotos);
            let hover = format!(
                "The terrain background of the server joined: {}. What was looked at is kept on \
                 this computer, not in the project",
                credit_line(&credit)
            );
            if ui.checkbox(&mut on, name).on_hover_text(hover).changed() {
                if on {
                    r.visible.insert(Layer::ServerPhotos);
                } else {
                    r.visible.remove(&Layer::ServerPhotos);
                }
            }
        }
    }
}
