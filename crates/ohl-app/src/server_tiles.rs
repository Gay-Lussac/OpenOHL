// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The terrain background of the server joined** (roadmap O50): its
//! aerial photos and heights, asked for tile by tile as a view needs them
//! (protocol 5) and kept on this computer ([`ohl_background::cache`]).
//!
//! - **Only the server joined is asked**, on the connection there is. It
//!   decides tile by tile what the user may see: a tile kept here is drawn
//!   once the server has said in this session that it is the one it has,
//!   and again every [`AGAIN`]. On its "none" the tile and the finer ones
//!   below it are deleted here and drawn no more. While they cannot be
//!   (another program holds the file, a full disk), it is tried again, and
//!   nothing at or below that place is handed out.
//! - **Without the server** only in a working set exported for offline work
//!   from this computer: the tiles kept inside its area, and the coarse
//!   ones everybody may see, until the next connection says otherwise:
//!   that one asks about every sharp square kept in such an area, looked
//!   at or not.
//! - **A frame never waits**: the disk, the digests and the decoding are
//!   the work of threads of their own, which start with the first tile
//!   wanted, or where tiles are kept from before. Until a tile is there the
//!   next coarser one is drawn.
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
use ohl_background::{height, photo};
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

/// Decoded tiles kept for the views to take, bytes.
const HELD: usize = 64 << 20;

/// Bytes waiting to be written to the disk at most: beyond it a tile is
/// drawn and not kept.
const TO_KEEP: usize = 64 << 20;

/// Tiles known of at most.
const KNOWN: usize = 20_000;

/// A change of the disk that did not go is tried again after this, then
/// each time after twice as long, up to [`LONGEST`].
const LATER: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 5000 });

/// See [`LATER`].
const LONGEST: Duration = Duration::from_secs(60);

/// Threads decoding tiles.
const DECODERS: usize = 2;

/// What the cache on the disk holds at most, bytes, unless set otherwise.
pub const DISK: u64 = 5_000_000_000;

/// The limit in force.
#[cfg(not(test))]
static LIMIT: AtomicU64 = AtomicU64::new(DISK);

#[cfg(test)]
thread_local! {
    /// As above; each test's own (its window's thread).
    static LIMIT: std::cell::Cell<u64> = const { std::cell::Cell::new(DISK) };
}

fn limit() -> u64 {
    #[cfg(test)]
    return LIMIT.get();
    #[cfg(not(test))]
    LIMIT.load(Ordering::Relaxed)
}

fn limit_to(bytes: u64) {
    #[cfg(test)]
    LIMIT.set(bytes);
    #[cfg(not(test))]
    LIMIT.store(bytes, Ordering::Relaxed);
}

/// Its key in the application's storage, GB (none: [`DISK`]).
const LIMIT_KEY: &str = "views.server_tiles_gb";

/// What may be set, GB.
const LIMITS: std::ops::RangeInclusive<f64> = 0.1..=1000.0;

/// The limit set before, from the application's storage.
pub fn load(storage: &dyn eframe::Storage) {
    let gb = storage
        .get_string(LIMIT_KEY)
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| LIMITS.contains(v));
    limit_to(gb.map_or(DISK, |g| (g * 1e9) as u64));
}

/// Writes the limit in force.
pub fn save(storage: &mut dyn eframe::Storage) {
    // (The default is not written: it may change.)
    let gb = match limit() {
        DISK => String::new(),
        b => (b as f64 / 1e9).to_string(),
    };
    storage.set_string(LIMIT_KEY, gb);
}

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

/// Jobs of [`apart`] that run.
static APART: AtomicU64 = AtomicU64::new(0);

/// Does `job` with what is kept, on a thread of its own: no project has it
/// open.
fn apart(job: impl FnOnce(&mut TileCache) + Send + 'static) {
    let Some(d) = folder().filter(|_| kept_before()) else {
        return;
    };
    APART.fetch_add(1, Ordering::Relaxed);
    std::thread::spawn(move || {
        job(&mut open_cache(Some(d)));
        APART.fetch_sub(1, Ordering::Relaxed);
    });
}

/// What is kept takes on the disk, bytes: looked at on a thread, again
/// every 2 s while it is shown. None: not yet, or nowhere.
fn room_now(ctx: &egui::Context) -> Option<u64> {
    const EVERY: Duration = Duration::from_secs(2);
    static SAID: Mutex<(Option<Instant>, Option<u64>)> = Mutex::new((None, None));
    let d = folder()?;
    // (A test's folder is its own.)
    if cfg!(test) {
        return Some(cache::on_disk(&d));
    }
    ctx.request_repaint_after(EVERY);
    let lock = || {
        SAID.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    };
    let mut said = lock();
    if said.0.is_none_or(|at| at.elapsed() >= EVERY) {
        said.0 = Some(Instant::now());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let now = cache::on_disk(&d);
            lock().1 = Some(now);
            ctx.request_repaint();
        });
    }
    said.1
}

/// What the limit does (the setting's help).
const LIMIT_HELP: &str = "The aerial photos and heights of a server joined that were looked at \
    are kept on this computer, so that the next look needs no sending: the server only says \
    whether they are still the right ones. Beyond the limit the least recently used go. Lower: \
    less of the disk, and more is sent again. Higher: larger areas stay. \
    Never fewer on the view, only later. Kept for every project on this computer.";

/// What Empty does.
const EMPTY_HELP: &str = "Deletes every tile kept on this computer, of every server and user. \
    Joined to a server, the views fetch theirs again. Working sets exported for offline work \
    before show no photos any more until they are exported again. No project is changed.";

/// Whether there are tiles kept from before.
fn kept_before() -> bool {
    folder().is_some_and(|d| d.join(cache::FILE).exists())
}

fn open_cache(folder: Option<PathBuf>) -> TileCache {
    match folder {
        Some(d) => TileCache::open(&d, limit()),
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

/// Who is still to be forgotten, in which folder: nothing is handed out
/// there without the server until it is done.
static LEAVING: Mutex<Vec<(PathBuf, Owner)>> = Mutex::new(Vec::new());

fn leaving() -> MutexGuard<'static, Vec<(PathBuf, Owner)>> {
    LEAVING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Calls `done` until it is: again after [`LATER`], and so on.
fn until_done(mut done: impl FnMut() -> bool) {
    let mut wait = LATER;
    while !done() {
        std::thread::sleep(wait);
        wait = (2 * wait).min(LONGEST);
    }
}

/// A join of `user` was refused: where the server no longer knows them,
/// what is kept of it for them in `folder` ([`folder`]) is deleted; if that
/// cannot be now, later. Not on the window's thread.
pub fn join_refused(folder: Option<&Path>, invitation: &Invitation, user: &str, why: &str) {
    if why.contains(ohl_server::NOT_A_USER)
        && let Some(d) = folder
        && d.join(cache::FILE).exists()
    {
        let who = (d.to_owned(), owner(invitation, user));
        leaving().push(who.clone());
        let mut cache = TileCache::open(d, limit());
        let mut forget = move || {
            let done = cache.forget(&who.1);
            if done {
                leaving().retain(|l| *l != who);
            }
            done
        };
        if !forget() {
            std::thread::spawn(move || until_done(forget));
        }
    }
}

/// `user` exported a working set for offline work, whose export's own
/// revision is `revision`: inside `area` (x0, y0, x1, y1) the tiles kept are
/// drawn without the server. Returns when it is noted: on a thread of its
/// own.
fn exported(folder: Option<PathBuf>, owner: &Owner, revision: &str, area: [f64; 4]) {
    if let Some(d) = folder {
        let [x0, y0, x1, y1] = area;
        let mut cache = open_cache(Some(d));
        until_done(|| cache.exported(revision, owner, ([x0, y0], [x1, y1])));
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
            Ok(Some(m)) => {
                let all = m.covers().into_iter().reduce(|a, b| a.union(&b));
                let all = all.map_or(m.area, |b| ohl_session::offline::corners(&b));
                exported(folder, &of, &m.export, all);
            }
            Ok(None) => {}
            Err(e) => log::warn!("the export's area not noted: {e}"),
        }
    });
}

/// A tile: its level, column and row.
pub type Key = photo::Key;

/// What a tile holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum What {
    /// A picture from above.
    Photos,
    /// Heights of the ground.
    Heights,
}

impl What {
    /// Both.
    pub const ALL: [What; 2] = [What::Photos, What::Heights];

    /// The kind to ask the server for.
    fn kind(self) -> &'static str {
        match self {
            What::Photos => fetch::PHOTO,
            What::Heights => fetch::HEIGHT,
        }
    }
}

/// A tile of one of the sets.
type Spot = (What, Key);

/// One of each kind of set.
type Each<T> = [Option<T>; 2];

/// What a view draws of a tile.
#[derive(Debug, Clone)]
pub enum Piece {
    /// A picture.
    Photo(Arc<egui::ColorImage>),
    /// Heights, m, [`height::SIDE`] a row, row by row from the north-west;
    /// NaN: none.
    Heights(Arc<Vec<f32>>),
}

impl Piece {
    fn bytes(&self) -> usize {
        match self {
            Piece::Photo(p) => 4 * p.pixels.len(),
            Piece::Heights(h) => 4 * h.len(),
        }
    }
}

/// A set's grid as [`photo::PhotoModel`] reckons with it: a "pixel" of
/// heights is the distance between two of them.
fn grid(k: &BackgroundKind) -> Option<photo::PhotoModel> {
    const _: () = assert!(ohl_background::TILE == height::CELLS);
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

/// The sets of `told` this program can draw.
fn sets_of(told: &[BackgroundKind]) -> Each<BackgroundKind> {
    What::ALL.map(|w| {
        let k = told.iter().find(|k| k.kind == w.kind());
        // (One whose grid makes no sense is none.)
        k.filter(|k| grid(k).is_some()).cloned()
    })
}

/// Whether two systems are the same, as far as both are named.
fn same_system(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    a.is_empty() || b.is_empty() || a.eq_ignore_ascii_case(b)
}

/// Work for the disk's thread, in this order.
enum Disk {
    /// The server's sets as it told them now (none: it has none).
    Told(Owner, Box<Each<BackgroundKind>>),
    Export(String),
    LookUp(Vec<Spot>),
    Read(Spot),
    Delete(Spot),
    /// All of it, of every server and user.
    Empty,
}

/// What there is to say of the tiles kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Said {
    /// Whether any can be kept now.
    keeps: bool,
    /// Why not, or what happened.
    why: Option<String>,
    /// All is to be deleted, and not yet.
    emptying: bool,
}

impl Said {
    /// In words; none: all as usual.
    fn words(&self) -> Option<String> {
        let why = self.why.as_deref();
        Some(match (self.emptying, self.keeps, why) {
            (true, _, None) => "Being emptied.".into(),
            (true, _, Some(why)) => format!(
                "Not emptied yet: {why}. It is tried again until it is done, and nothing of it \
                 is read meanwhile."
            ),
            (_, false, why) => format!(
                "Nothing can be kept now: {}. The photos are drawn as the server sends them, and \
                 sent again the next time.",
                why.unwrap_or("the file is not open")
            ),
            (_, true, Some(why)) => format!("The tiles kept: {why}."),
            (_, true, None) => return None,
        })
    }
}

/// A tile's bytes to decode.
struct Raw {
    generation: u64,
    key: Spot,
    digest: String,
    bytes: Vec<u8>,
    /// Checked and kept already.
    from_disk: bool,
}

/// What the threads tell.
enum Told {
    /// What the export allows: its area, its sets.
    Export(Option<(Area, Box<Each<BackgroundKind>>)>),
    /// Sharp tiles kept in an export's area: to be asked about.
    Check(Vec<(Spot, Option<String>)>),
    /// The digest of the tile kept, if one is.
    Known(Spot, Option<String>),
    Piece(Spot, String, Piece),
    /// Not on the disk any more.
    Lost(Spot),
    /// Bytes that are no picture or heights.
    Broken(Spot),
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
    /// The limit is another one: the room is looked at.
    look: bool,
    /// None: the disk's thread is just starting.
    said: Option<Said>,
    /// Places the server has none at: nothing below one is written.
    none: HashSet<Spot>,
    /// The disk's thread waits, with nothing left to try again.
    #[cfg(test)]
    idle: bool,
}

impl Work {
    /// Whether the server said "none" at `key` or above it.
    fn is_none(&self, (what, key): Spot) -> bool {
        let none = |l| self.none.contains(&(what, above(key, l)));
        !self.none.is_empty() && (key.0..=30).any(none)
    }
}

/// The tile of level `level` that `key` is a part of.
fn above((l, x, y): Key, level: i8) -> Key {
    let up = u32::from(level.abs_diff(l)).min(31);
    (level.max(l), x >> up, y >> up)
}

/// Whether `key` is `of` or lies in it.
fn is_in(key: Spot, of: Spot) -> bool {
    key.0 == of.0 && above(key.1, of.1.0) == of.1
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
            w.keep.retain(|r| !is_in(r.key, *key));
            w.keep_bytes = w.keep.iter().map(|r| r.bytes.len()).sum();
        }
        if let Disk::Empty = &what {
            w.keep.clear();
            w.keep_bytes = 0;
            w.said.get_or_insert_default().emptying = true;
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
    /// What did not go before, once more.
    Again,
}

/// The next thing to do; `again`: when what did not go is tried once more.
fn next(sh: &Shared, room: &mut bool, again: Option<Instant>) -> Option<Next> {
    let mut w = sh.lock();
    loop {
        #[cfg(test)]
        {
            w.idle = false;
        }
        if w.quit {
            return None;
        }
        *room |= std::mem::take(&mut w.look);
        let wait = again.map(|t| t.saturating_duration_since(Instant::now()));
        if wait.is_some_and(|w| w.is_zero()) {
            return Some(Next::Again);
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
        #[cfg(test)]
        {
            w.idle = wait.is_none();
        }
        w = match wait {
            None => sh
                .disk
                .wait(w)
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            Some(t) => {
                let woken = sh.disk.wait_timeout(w, t);
                woken.unwrap_or_else(std::sync::PoisonError::into_inner).0
            }
        };
    }
}

/// What the server is to be asked about of the sharp tiles of `set` kept
/// that could be drawn without it: those in the areas of `owner`'s exports,
/// with the digest of the one kept. Of photos the squares of the last level
/// before the one everybody sees: the server shows or refuses such a square
/// whole. Of heights every tile: it looks at each one's own place.
fn to_check(
    cache: &mut TileCache,
    owner: &Owner,
    (what, set): (What, SetId),
    grid: &photo::PhotoModel,
) -> Vec<(Spot, Option<String>)> {
    let areas = cache.areas(owner);
    if areas.is_empty() {
        return Vec::new();
    }
    let sharp = cache.finer_than(set, grid.far_level);
    let asked = |k: Key| match what {
        What::Photos => above(k, grid.far_level - 1),
        What::Heights => k,
    };
    let mut out: Vec<Key> = sharp
        .into_iter()
        .map(asked)
        .collect::<BTreeSet<Key>>()
        .into_iter()
        .collect();
    out.retain(|k| areas.iter().any(|a| meet(grid.tile_bounds(*k), *a)));
    let with = |k: Key| ((what, k), cache.digest_at(set, k));
    out.into_iter().map(with).collect()
}

/// Whether two areas meet.
fn meet(a: Area, b: Area) -> bool {
    (0..2).all(|k| a.0[k] <= b.1[k] && a.1[k] >= b.0[k])
}

/// What the disk's thread works with.
struct Disks {
    cache: TileCache,
    folder: Option<PathBuf>,
    sets: Each<SetId>,
    /// The generation `sets` are of.
    of: u64,
    /// What did not go yet, in its order: sets told, exports, deletes.
    later: VecDeque<(u64, Disk)>,
    /// What the server told last, for a new file.
    last: Option<(u64, Owner, Each<BackgroundKind>)>,
    send: Sender<(u64, Told)>,
    ctx: egui::Context,
}

impl Disks {
    fn tell(&self, g: u64, t: Told) {
        let _ = self.send.send((g, t));
        self.ctx.request_repaint();
    }

    /// Does what waits in `later`, as far as it goes; whether all of it did.
    fn settle(&mut self) -> bool {
        while let Some((g, what)) = self.later.pop_front() {
            // (Deletes after one another in one change.)
            let mut keys = Vec::new();
            if let Disk::Delete(key) = &what {
                keys.push(*key);
                while let Some((h, Disk::Delete(k))) = self.later.front()
                    && *h == g
                {
                    keys.push(*k);
                    self.later.pop_front();
                }
            }
            let done = match &what {
                Disk::Told(owner, kinds) => self.told(g, owner, kinds),
                Disk::Export(revision) => self.export(g, revision),
                Disk::Empty => self.empty(g),
                _ => self.delete(g, &keys),
            };
            if !done {
                for k in keys.into_iter().skip(1).rev() {
                    self.later.push_front((g, Disk::Delete(k)));
                }
                self.later.push_front((g, what));
                return false;
            }
        }
        true
    }

    /// Nothing kept at `spots` and below them any more; whether that went.
    fn delete(&mut self, g: u64, spots: &[Spot]) -> bool {
        What::ALL.into_iter().all(|w| {
            let of = spots.iter().filter(|s| s.0 == w);
            let keys: Vec<Key> = of.map(|s| s.1).collect();
            match self.sets[w as usize].filter(|_| g == self.of && !keys.is_empty()) {
                Some(set) => self.cache.delete(set, &keys),
                None => true,
            }
        })
    }

    /// All deleted; whether that went. The sets are put into the file
    /// again; without the server nothing can be drawn any more.
    fn empty(&mut self, g: u64) -> bool {
        if !self.cache.empty() {
            return false;
        }
        self.sets = [None; 2];
        let told = |l: &(u64, Disk)| matches!(l.1, Disk::Told(..) | Disk::Export(_));
        if !self.later.iter().any(told) {
            match self.last.clone() {
                Some((g, o, kinds)) => {
                    self.later.push_front((g, Disk::Told(o, Box::new(kinds))));
                }
                None => self.tell(g, Told::Export(None)),
            }
        }
        true
    }

    /// Says what there is to say, for Settings.
    fn say(&self, sh: &Shared) {
        let (keeps, why) = self.cache.state();
        let mut w = sh.lock();
        let all = |(_, d): &(u64, Disk)| matches!(d, Disk::Empty);
        let said = Said {
            keeps,
            why: why.map(str::to_owned),
            emptying: self.later.iter().any(all) || w.disk.iter().any(all),
        };
        if w.said.as_ref() != Some(&said) {
            w.said = Some(said);
            self.ctx.request_repaint();
        }
    }

    /// The server's sets are `kinds` now; whether the cache knows it.
    fn told(&mut self, g: u64, owner: &Owner, kinds: &Each<BackgroundKind>) -> bool {
        (self.of, self.sets) = (g, [None; 2]);
        self.last = Some((g, owner.clone(), kinds.clone()));
        let mut squares = Vec::new();
        let mut sets = [None; 2];
        for w in What::ALL {
            let Some(kind) = &kinds[w as usize] else {
                if !self.cache.untold(owner, w.kind()) {
                    return false;
                }
                continue;
            };
            let text = serde_json::to_string(kind).unwrap_or_default();
            let set = self.cache.set(owner, &kind.kind, &kind.of, &text);
            if set.is_none() && !self.cache.nowhere() {
                return false;
            }
            sets[w as usize] = set;
            if let Some((s, grid)) = set.zip(grid(kind)) {
                squares.extend(to_check(&mut self.cache, owner, (w, s), &grid));
            }
        }
        self.sets = sets;
        if !squares.is_empty() {
            self.tell(g, Told::Check(squares));
        }
        true
    }

    /// What the export `revision` allows looked up; whether that went.
    fn export(&mut self, g: u64, revision: &str) -> bool {
        (self.of, self.sets) = (g, [None; 2]);
        let leaves = |l: &(PathBuf, Owner)| Some(&l.0) == self.folder.as_ref();
        if leaving().iter().any(leaves) {
            return false;
        }
        let found = self.cache.of_export(revision);
        if found.is_none() && !self.cache.state().0 && !self.cache.nowhere() {
            return false;
        }
        let found = found.map(|(area, sets)| {
            let mut kinds = [None, None];
            for (id, grid) in sets {
                let kind = serde_json::from_str::<BackgroundKind>(&grid);
                let what = |k: &BackgroundKind| What::ALL.into_iter().find(|w| w.kind() == k.kind);
                if let Ok(k) = kind
                    && let Some(w) = what(&k)
                {
                    self.sets[w as usize] = Some(id);
                    kinds[w as usize] = Some(k);
                }
            }
            (area, Box::new(kinds))
        });
        self.tell(g, Told::Export(found));
        true
    }

    /// The set tile `key` may be handed out of: none while the sets are not
    /// known, or where it or one above it is still to be deleted.
    fn may(&self, key: Spot) -> Option<SetId> {
        let held = |(_, d): &(u64, Disk)| match d {
            Disk::Delete(of) => is_in(key, *of),
            _ => true,
        };
        self.sets[key.0 as usize].filter(|_| !self.later.iter().any(held))
    }
}

/// The disk's thread: looks up and reads what is kept, keeps what came,
/// goes back under the limit when nothing else is to do. What deletes, or
/// says which set there is, is never passed over: it is tried until it
/// goes.
fn disk_thread(
    sh: &Shared,
    folder: Option<PathBuf>,
    send: &Sender<(u64, Told)>,
    ctx: &egui::Context,
) {
    let mut me = Disks {
        cache: open_cache(folder.clone()),
        folder,
        sets: [None; 2],
        of: 0,
        later: VecDeque::new(),
        last: None,
        send: send.clone(),
        ctx: ctx.clone(),
    };
    // (What the last run left over the limit.)
    let mut room = true;
    // The file was held or the disk full when room was to be made: once more.
    let mut room_later = false;
    let mut again: Option<Instant> = None;
    let mut wait = LATER;
    me.say(sh);
    while let Some(n) = next(sh, &mut room, again) {
        let try_now = match n {
            Next::Room => {
                me.cache.set_limit(sh.lock().limit);
                room = me.cache.make_room();
                room_later = !room && me.cache.put_off();
                false
            }
            Next::Keep(r) => {
                // (Not while the file cannot be written: only drawn.)
                if me.later.is_empty()
                    && let Some(s) = me.sets[r.key.0 as usize]
                    && r.generation == me.of
                {
                    me.cache.keep(s, r.key.1, &r.digest, &r.bytes);
                }
                false
            }
            Next::Ask(g, Disk::LookUp(keys)) => {
                for k in keys {
                    let digest = me.may(k).and_then(|s| me.cache.digest_at(s, k.1));
                    let _ = me.send.send((g, Told::Known(k, digest)));
                }
                me.ctx.request_repaint();
                false
            }
            Next::Ask(g, Disk::Read(key)) => {
                match me.may(key).and_then(|s| me.cache.read(s, key.1)) {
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
                    None => me.tell(g, Told::Lost(key)),
                }
                false
            }
            Next::Ask(g, Disk::Empty) => {
                // (First of all, and at once: it takes with it what was to go.)
                let goes = |(_, d): &(u64, Disk)| matches!(d, Disk::Delete(_) | Disk::Empty);
                me.later.retain(|l| !goes(l));
                me.later.push_front((g, Disk::Empty));
                true
            }
            Next::Ask(g, what) => {
                room |= matches!(what, Disk::Told(..));
                me.later.push_back((g, what));
                again.is_none()
            }
            Next::Again => {
                room |= room_later;
                true
            }
        };
        // (The file was damaged and is a new one: the sets are put into it.)
        let renewed = me.cache.renewed();
        if renewed {
            me.sets = [None; 2];
            if let Some((g, owner, kinds)) = me.last.clone() {
                me.later.push_front((g, Disk::Told(owner, Box::new(kinds))));
            }
        }
        if try_now || renewed {
            let done = me.settle();
            wait = match again {
                Some(_) if !done => (2 * wait).min(LONGEST),
                _ => LATER,
            };
            again = (!done).then(|| Instant::now() + wait);
        }
        if room_later && again.is_none() {
            again = Some(Instant::now() + LATER);
        }
        me.say(sh);
    }
    // (Closed meanwhile: once more.)
    me.settle();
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

/// A decoder: checks the digest of what came, makes the picture or the
/// heights, hands the bytes on to be kept.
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
        let made = match key.0 {
            _ if !good => Err("not the bytes of its digest".into()),
            What::Photos => image_of(&raw.bytes).map(|i| Piece::Photo(Arc::new(i))),
            What::Heights => height::decode(&raw.bytes).map(|h| Piece::Heights(Arc::new(h))),
        };
        let told = match made {
            Ok(piece) => Told::Piece(key, raw.digest.clone(), piece),
            Err(e) => {
                log::warn!("a tile of the server's background: {e}");
                Told::Broken(key)
            }
        };
        let keep = !raw.from_disk && matches!(told, Told::Piece(..));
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
        shared.lock().limit = limit();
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
    /// The server has none for this user (or its bytes are damaged).
    None(Instant),
    /// There, as the server said at this time.
    Here {
        version: u64,
        digest: String,
        said: Instant,
        piece: Option<Piece>,
    },
}

impl State {
    /// Those of the piece held.
    fn bytes(&self) -> usize {
        match self {
            State::Here { piece: Some(p), .. } => p.bytes(),
            _ => 0,
        }
    }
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
    /// The tile, to take, with its version.
    New(u64, Piece),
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
    sets: Each<(BackgroundKind, photo::PhotoModel)>,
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
    tiles: HashMap<Spot, Tile>,
    /// What the views want of the server, with how near it is.
    wishes: HashMap<Spot, f64>,
    look_up: Vec<Spot>,
    /// Asked after what the views want: squares an export could show.
    checks: BTreeMap<Spot, Option<String>>,
    /// What the server has was handed to the disk's thread.
    told: bool,
    asked: BTreeMap<Spot, u64>,
    ids: HashMap<u64, Spot>,
    next: u64,
    not_before: Option<Instant>,
    /// A server a test plays: takes lists, answers.
    #[cfg(test)]
    played: Option<Played>,
    /// Pieces held for the views to take, bytes.
    held: usize,
    stats: Stats,
}

#[cfg(test)]
type Played = (Sender<Vec<FetchItem>>, Receiver<Fetched>);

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

/// A set the server or an export told, with its grid.
fn with_grid(k: BackgroundKind) -> Option<(BackgroundKind, photo::PhotoModel)> {
    let g = grid(&k)?;
    Some((k, g))
}

impl Inner {
    /// Everything of the sets before let go.
    fn clear(&mut self) {
        self.generation += 1;
        self.tiles.clear();
        self.wishes.clear();
        self.look_up.clear();
        self.checks.clear();
        self.asked.clear();
        self.ids.clear();
        self.held = 0;
        if let Some(t) = &self.threads {
            let mut w = t.shared.lock();
            w.generation = self.generation;
            w.raw.clear();
            w.none.clear();
        }
    }

    /// The sets there are now.
    fn set_to(&mut self, kinds: Each<BackgroundKind>) {
        self.clear();
        self.sets = kinds.map(|k| k.and_then(with_grid));
        self.tell_disk();
    }

    /// The sets there are.
    fn kinds(&self) -> Each<&BackgroundKind> {
        self.sets.each_ref().map(|s| s.as_ref().map(|s| &s.0))
    }

    /// Hands what the server has now to the disk's thread, if it runs.
    fn tell_disk(&mut self) {
        if let From::Server(o) = &self.from {
            let kinds = self.kinds().map(|k| k.cloned());
            self.ask_disk(Disk::Told(o.clone(), Box::new(kinds)));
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
    fn allowed(&self, (what, key): Spot) -> bool {
        let set = &self.sets[what as usize];
        let (From::Export(_, Some(area)), Some((_, g))) = (&self.from, set) else {
            return false;
        };
        key.0 >= g.far_level || meet(g.tile_bounds(key), *area)
    }

    fn want(&mut self, key: Spot, near: f64, holds: Option<u64>) -> Got {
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
                piece,
            } => {
                wish = server && said.elapsed() > AGAIN;
                if wish && piece.is_none() && holds != Some(*version) {
                    // (Not from the disk before the server said so again.)
                    t.state = State::Known(Some(std::mem::take(digest)));
                    Got::Coming
                } else if holds == Some(*version) {
                    Got::Same
                } else if let Some(p) = piece {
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

    /// A tile's state from now on; the piece it had is let go.
    fn put(&mut self, key: Spot, state: State) {
        self.held += state.bytes();
        let (clock, new) = (self.clock, state);
        let t = self.tiles.entry(key).or_insert(Tile {
            state: State::Looking,
            used: clock,
        });
        let old = std::mem::replace(&mut t.state, new);
        self.held = self.held.saturating_sub(old.bytes());
    }

    /// Everything known below `key` let go.
    fn forget_below(&mut self, (what, (level, x, y)): Spot) {
        for q in 0..4 {
            let (Some(x), Some(y)) = (x.checked_mul(2), y.checked_mul(2)) else {
                return;
            };
            let Some(l) = level.checked_sub(1) else {
                return;
            };
            let child = (what, (l, x + (q & 1), y + (q >> 1)));
            self.wishes.remove(&child);
            if let Some(t) = self.tiles.remove(&child) {
                self.held = self.held.saturating_sub(t.state.bytes());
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
                let kinds = found.map(|f| *f.1).unwrap_or_default();
                self.sets = kinds.map(|k| k.and_then(with_grid));
            }
            Told::Known(key, digest) => {
                if let Some(t) = self.tiles.get_mut(&key)
                    && matches!(t.state, State::Looking)
                {
                    t.state = State::Known(digest);
                }
            }
            Told::Piece(key, digest, piece) => {
                self.versions += 1;
                let state = State::Here {
                    version: self.versions,
                    digest,
                    said: Instant::now(),
                    piece: Some(piece),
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
        if let Some(items) = self.list() {
            // (Not connected any more: said by the connection itself.)
            let _ = link.fetch(Queue::View, items);
        }
    }

    /// The list of them, when it is time for one.
    fn list(&mut self) -> Option<Vec<FetchItem>> {
        if self.not_before.is_some_and(|t| Instant::now() < t) {
            return None;
        }
        if self.sets.iter().all(Option::is_none) {
            return None;
        }
        // (Answered since the views wished for it: not again.)
        let open = |k: &Spot| match self.tiles.get(k).map(|t| &t.state) {
            Some(State::Known(_)) => true,
            Some(State::None(at)) => at.elapsed() > AGAIN,
            Some(State::Here { said, .. }) => said.elapsed() > AGAIN,
            _ => false,
        };
        let wishes = self.wishes.iter().map(|(k, n)| (*k, *n));
        let mut list: Vec<(Spot, f64)> = wishes.filter(|(k, _)| open(k)).collect();
        // (The coarse ones first: how far below the coarsest of its set;
        // of two as coarse the heights, which a picture lies on.)
        let turn = |(what, key): Spot| {
            let g = self.sets[what as usize].as_ref();
            (
                g.map_or(0, |g| g.1.coarsest.abs_diff(key.0)),
                what == What::Photos,
            )
        };
        list.sort_by(|a, b| turn(a.0).cmp(&turn(b.0)).then(a.1.total_cmp(&b.1)));
        list.truncate(MAX_ASKED);
        let wished: HashSet<Spot> = list.iter().map(|l| l.0).collect();
        let checks = self.checks.keys().filter(|k| !wished.contains(*k));
        let room = MAX_ASKED - list.len();
        list.extend(checks.take(room).map(|k| (*k, 0.0)));
        if list.len() == self.asked.len() && list.iter().all(|(k, _)| self.asked.contains_key(k)) {
            return None;
        }
        let mut now = BTreeMap::new();
        let mut items = Vec::with_capacity(list.len());
        for (key, _) in list {
            let Some((set, _)) = &self.sets[key.0 as usize] else {
                continue;
            };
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
                level: key.1.0,
                x: key.1.1,
                y: key.1.2,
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
        Some(items)
    }

    /// As with a server joined, with the one a test plays.
    #[cfg(test)]
    fn play(&mut self, ctx: &egui::Context) {
        let Some((ask, got)) = self.played.take() else {
            return;
        };
        while let Ok(f) = got.try_recv() {
            self.answered(f);
        }
        if let Some(items) = self.list() {
            ask.send(items).unwrap();
        }
        self.played = Some((ask, got));
        // (At rest with nothing asked for: a picture is then taken.)
        if !self.asked.is_empty() || self.not_before.is_some_and(|t| Instant::now() < t) {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    /// The pieces and tiles not used lately let go, over their limits.
    fn let_go(&mut self) {
        if self.held > HELD {
            let held = self.tiles.iter().filter(|(_, t)| t.state.bytes() > 0);
            let mut old: Vec<(u64, Spot)> = held.map(|(k, t)| (t.used, *k)).collect();
            old.sort_unstable();
            for (_, k) in old {
                if self.held <= HELD {
                    break;
                }
                if let Some(State::Here { piece, .. }) =
                    self.tiles.get_mut(&k).map(|t| &mut t.state)
                    && let Some(p) = piece.take()
                {
                    self.held = self.held.saturating_sub(p.bytes());
                }
            }
        }
        if self.tiles.len() > KNOWN {
            let clock = self.clock;
            let asked = &self.asked;
            self.tiles
                .retain(|k, t| t.used + 1 >= clock || asked.contains_key(k));
            self.held = self.tiles.values().map(|t| t.state.bytes()).sum();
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
                let sets = sets_of(told);
                let server = matches!(me.from, From::Server(_));
                if !server || me.kinds() != sets.each_ref().map(Option::as_ref) {
                    if !server {
                        me.from = From::Server(owner(&r.invitation, &r.link.user));
                    }
                    me.set_to(sets);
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
        #[cfg(test)]
        me.play(ctx);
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
        me.set_to([None, None]);
        me.out = true;
    }

    /// The server did not take the last list: the same again in a while.
    pub fn refused(&self) {
        let mut me = self.lock();
        me.asked.clear();
        me.not_before = Some(Instant::now() + Duration::from_secs(1));
    }

    /// The grid of the server's `what` when they may be drawn in a project
    /// of system `crs`; asked for the first time, an export's are looked up.
    pub fn grid(&self, what: What, crs: &str, ctx: &egui::Context) -> Option<photo::PhotoModel> {
        let mut me = self.lock();
        if me.sets.iter().all(Option::is_none) {
            if let From::Export(revision, None) = &me.from
                && me.threads.is_none()
            {
                let ask = Disk::Export(revision.clone());
                me.start(ctx);
                me.ask_disk(ask);
                me.looking = true;
            }
            return None;
        }
        let g = me.sets[what as usize].as_ref()?.1.clone();
        if !same_system(&g.crs, crs) {
            return None;
        }
        me.start(ctx);
        Some(g)
    }

    /// Tile `key` for a view that holds version `holds` of it; `near`: how
    /// near it is, the nearer the sooner.
    pub fn want(&self, what: What, key: Key, near: f64, holds: Option<u64>) -> Got {
        self.lock().want((what, key), near, holds)
    }

    /// What there is to say of the server's `what` in a project of system
    /// `crs`: whose they are, or why there are none.
    pub fn said(&self, what: What, crs: &str) -> Result<String, String> {
        let me = self.lock();
        match (&me.from, &me.sets[what as usize]) {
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

    /// Those of a server a test plays, which has `kinds`.
    #[cfg(test)]
    pub(crate) fn played(
        kinds: &[BackgroundKind],
        ask: Sender<Vec<FetchItem>>,
        got: Receiver<Fetched>,
    ) -> Self {
        let owner = Owner {
            server: "ab".repeat(32),
            user: "tester".into(),
        };
        Self(Mutex::new(Inner {
            from: From::Server(owner),
            sets: sets_of(kinds).map(|k| k.and_then(with_grid)),
            looked: true,
            played: Some((ask, got)),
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

    /// Whether the disk's thread has done all it was asked: what is to be
    /// deleted is deleted.
    #[cfg(test)]
    pub(crate) fn disk_at_rest(&self) -> bool {
        self.lock().threads.as_ref().is_none_or(|t| {
            let w = t.shared.lock();
            w.idle && !w.look && w.disk.is_empty() && w.keep.is_empty()
        })
    }

    /// Holds `bytes` at most from now on; what is over goes, the least used
    /// first.
    pub(crate) fn set_limit(&self, bytes: u64) {
        limit_to(bytes);
        match &self.lock().threads {
            Some(t) => {
                let mut w = t.shared.lock();
                (w.limit, w.look) = (bytes, true);
                t.shared.disk.notify_one();
            }
            None => apart(|c| {
                until_done(|| {
                    // (Another one may have been set while this waited.)
                    c.set_limit(limit());
                    while c.make_room() {}
                    !c.put_off()
                });
            }),
        }
    }

    /// Everything kept deleted, of every server and user: now, or as soon as
    /// the file can be written.
    pub(crate) fn empty(&self) {
        let me = self.lock();
        if me.threads.is_some() {
            me.ask_disk(Disk::Empty);
        } else {
            apart(|c| until_done(|| c.empty()));
        }
    }

    /// The setting, in Calculation options and under Project › Terrain ›
    /// Backgrounds: the most kept, what it takes now, Empty, and what there
    /// is to say of it.
    pub fn kept_ui(&self, ui: &mut egui::Ui) {
        let (draft, sure) = (
            egui::Id::new("server-tiles-gb"),
            egui::Id::new("server-tiles-sure"),
        );
        let set = limit();
        let typed = ui.data(|d| d.get_temp::<f64>(draft));
        let mut gb = typed.unwrap_or(set as f64 / 1e9);
        let mut said = self
            .lock()
            .threads
            .as_ref()
            .and_then(|t| t.shared.lock().said.clone())
            .unwrap_or(Said {
                keeps: true,
                ..Said::default()
            });
        said.emptying |= APART.load(Ordering::Relaxed) > 0;
        ui.horizontal_wrapped(|ui| {
            ui.label("Server's photos and heights kept, at most");
            let value = egui::DragValue::new(&mut gb)
                .range(LIMITS)
                .speed(0.1)
                .max_decimals(1)
                .update_while_editing(false)
                .suffix(" GB");
            let r = crate::style::field(ui, value).on_hover_text(LIMIT_HELP);
            // (Taken when the mouse lets go: nothing is deleted for a value
            // passed on the way.)
            if r.changed() || typed.is_some() {
                if r.dragged() {
                    ui.data_mut(|d| d.insert_temp(draft, gb));
                } else {
                    ui.data_mut(|d| d.remove_temp::<f64>(draft));
                    self.set_limit((gb * 1e9) as u64);
                }
            }
            if set != DISK
                && ui
                    .small_button("Default")
                    .on_hover_text(format!("{:.0} GB", DISK as f64 / 1e9))
                    .clicked()
            {
                self.set_limit(DISK);
            }
            if ui.data(|d| d.get_temp::<bool>(sure)).is_none() {
                let empty = ui.add_enabled(!said.emptying, egui::Button::new("Empty").small());
                if empty.on_hover_text(EMPTY_HELP).clicked() {
                    ui.data_mut(|d| d.insert_temp(sure, true));
                }
            } else {
                let yes = ui.small_button("Empty: sure").on_hover_text(EMPTY_HELP);
                if yes.clicked() {
                    self.empty();
                }
                if ui.small_button("Keep").clicked() || yes.clicked() {
                    ui.data_mut(|d| d.remove_temp::<bool>(sure));
                }
            }
        });
        let now = match room_now(ui.ctx()) {
            Some(b) => format!("Now {}. ", crate::height_model::bytes_words(b)),
            None => String::new(),
        };
        ui.label(
            egui::RichText::new(format!(
                "{now}What goes is fetched from the server again when it is looked at. \
                 Pictures only: never a result."
            ))
            .small()
            .weak(),
        );
        if let Some(words) = said.words() {
            let words = egui::RichText::new(words).small();
            ui.label(words.color(ui.visuals().warn_fg_color));
        }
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
    let me = tiles.lock();
    let photos = me.sets[What::Photos as usize].as_ref();
    photos.map(|s| s.1.clone())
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
        match w.tiles.want(What::Photos, key, away, holds) {
            Got::Nothing => {
                self.textures.remove(&key);
                return None;
            }
            Got::New(version, Piece::Photo(image)) if w.uploads < PLAN_UPLOADS => {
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
        let Some(grid) = tiles.grid(What::Photos, &model.line.crs, ctx) else {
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

/// What stands wherever the server's tiles are drawn: that they are a
/// background, and whose each of `shown` is (its name, its credit).
pub fn credit_line(shown: &[(&str, String)]) -> String {
    let mut line = "background only, no check reads it".to_owned();
    for (what, credit) in shown.iter().filter(|s| !s.1.is_empty()) {
        line += &format!(" · {what}: {credit}");
    }
    line
}

/// [`credit_line`] of `what` of the server's in the upper right corner of a
/// view (below are the tools, their hint and the legends); where it ends.
pub fn paint_credit(
    painter: &egui::Painter,
    rect: egui::Rect,
    model: &Model,
    what: &[What],
) -> f32 {
    let said = |w: &What| {
        let name = match w {
            What::Photos => "photos",
            What::Heights => "heights",
        };
        let credit = model.server_tiles.said(*w, &model.line.crs).ok()?;
        Some((name, credit))
    };
    let shown: Vec<_> = what.iter().filter_map(said).collect();
    if shown.is_empty() {
        return rect.top();
    }
    let font = egui::FontId::proportional(11.0);
    let text = painter.layout(
        credit_line(&shown),
        font,
        egui::Color32::from_gray(230),
        // (Beside the middle, where the 3D view says how to free the mouse.)
        (0.5 * rect.width() - 70.0).max(160.0),
    );
    let at = rect.right_top() + egui::vec2(-8.0 - text.size().x, 6.0);
    let back = egui::Rect::from_min_size(at, text.size()).expand(3.0);
    painter.rect_filled(back, 2.0, egui::Color32::from_black_alpha(150));
    painter.galley(at, text, egui::Color32::WHITE);
    back.bottom()
}

/// Project › Terrain › Backgrounds' rows of the server's: shown or not,
/// whose they are or why there are none.
pub fn menu_row(ui: &mut egui::Ui, r: &mut crate::app::Ready) {
    let said = |w: What| r.model.server_tiles.said(w, &r.model.line.crs);
    let (photos, heights) = (said(What::Photos), said(What::Heights));
    let kept = "What was looked at is kept on this computer, not in the project";
    match &photos {
        Err(why) => {
            ui.add_enabled(false, egui::Button::new("Server's aerial photos: none"))
                .on_disabled_hover_text(why);
        }
        Ok(credit) => {
            let hover = format!(
                "The terrain background of the server joined: {}. {kept}",
                credit_line(&[("photos", credit.clone())])
            );
            switch(ui, r, Layer::ServerPhotos).on_hover_text(hover);
        }
    }
    let own = r.model.backgrounds.height.is_some();
    if photos.is_ok() && own || heights.is_ok() {
        let mut shown = Vec::new();
        shown.extend(photos.ok().map(|c| ("photos", c)));
        if !own {
            shown.extend(heights.ok().map(|c| ("heights", c)));
        }
        let hover = match r.view3d.ground.cannot.as_ref() {
            Some(why) => format!("Not drawn on this computer: {why}"),
            None => format!(
                "The photos laid over the ground of the 3D view: over the project's height \
                 model where it has one, else over the server's heights, always below the \
                 project's own ground; {}. Off at first: each frame takes about 1 ms longer \
                 with it on a fast computer, more on one with a small graphics chip. {kept}",
                credit_line(&shown)
            ),
        };
        let may = r.view3d.ground.cannot.is_none();
        ui.add_enabled_ui(may, |ui| {
            switch(ui, r, Layer::ServerGround)
                .on_hover_text(hover.clone())
                .on_disabled_hover_text(hover);
        });
    }
    crate::menu::options_menu(ui, "Server's tiles kept on this computer", |ui| {
        ui.set_max_width(380.0);
        r.model.server_tiles.kept_ui(ui);
    });
}

/// Shows or hides `layer`.
fn switch(ui: &mut egui::Ui, r: &mut crate::app::Ready, layer: Layer) -> egui::Response {
    let mut on = r.visible.contains(&layer);
    let row = ui.checkbox(&mut on, layer.name());
    if row.changed() {
        if on {
            r.visible.insert(layer);
        } else {
            r.visible.remove(&layer);
        }
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another program holds the file: the tiles refused are not handed out,
    /// others are, and they are deleted once it lets go.
    #[test]
    fn a_tile_that_cannot_be_deleted_yet_is_not_handed_out() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-server-tiles-held-{}", std::process::id())),
        );
        let user = Owner {
            server: "ab".repeat(32),
            user: "tester".into(),
        };
        let kind = BackgroundKind {
            kind: fetch::PHOTO.into(),
            of: "s1".into(),
            crs: String::new(),
            x0: 0.0,
            y0: 0.0,
            cell: 1.0,
            side: ohl_background::TILE,
            finest: 0,
            coarsest: 4,
            everywhere: 2,
            credit: String::new(),
        };
        let (send, _told) = channel();
        let mut d = Disks {
            cache: TileCache::open(&dir, 1 << 40),
            folder: Some(dir),
            sets: [None; 2],
            of: 0,
            later: VecDeque::new(),
            last: None,
            send,
            ctx: egui::Context::default(),
        };
        d.later
            .push_back((1, Disk::Told(user, Box::new([Some(kind), None]))));
        assert!(d.settle());
        let set = d.sets[0].unwrap();
        let photo = |k: Key| (What::Photos, k);
        let (gone, below, other) = ((1, 2, 2), (0, 5, 4), (1, 3, 2));
        for k in [gone, below, other] {
            d.cache.keep(set, k, &cache::digest(b"t"), b"t");
        }
        let program = rusqlite::Connection::open(d.cache.file()).unwrap();
        program.execute_batch("BEGIN IMMEDIATE").unwrap();
        d.later.push_back((1, Disk::Delete(photo(gone))));
        d.later.push_back((1, Disk::Delete(photo((1, 8, 8)))));
        assert!(!d.settle());
        assert_eq!(d.later.len(), 2);
        assert_eq!((d.may(photo(gone)), d.may(photo(below))), (None, None));
        assert_eq!(d.may(photo(other)), Some(set));
        assert!(d.cache.digest_at(set, below).is_some(), "still there");
        program.execute_batch("ROLLBACK").unwrap();
        assert!(d.settle());
        assert_eq!(d.may(photo(below)), Some(set));
        assert_eq!(d.cache.digest_at(set, below), None);
        assert!(d.cache.digest_at(set, other).is_some());
    }
}
