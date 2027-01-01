// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of a stored cloud's points made piece by piece (built
//! 2026-12-17): the lowest ground point per cell, or every one
//! (2027-01-01), triangulated in the pieces of [`ohl_terrain::pieces`]. Any piece can be made alone, and is
//! then what it is in the whole ground, to the last bit: which pieces are
//! made, when and in what order does not show in it.
//!
//! A piece made is kept on disk ([`crate::ground_file`]) with the
//! fingerprint of what it is made from: the points of the squares its
//! border reaches, and those of the squares reached by the circles that had
//! points asked for elsewhere. A point changed makes the pieces near it
//! again, not the others.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use ohl_pointcloud::PointSource;
use ohl_pointcloud::squares::{BySquare, SquareReader};
use ohl_terrain::pieces::{self, Circle, Key, Piece, Squares};
use ohl_terrain::{Terrain, TerrainError};
use sha2::{Digest, Sha256};

use crate::ground_count::Counts;
use crate::ground_file;

type Square = (i64, i64);
type Points = Arc<Vec<[f64; 3]>>;

/// Points kept in memory for the circles reaching their squares, at most:
/// 200 MB (2 000 squares of 64 m with a point in every cell of 1 m; counted by
/// squares before every point could count, up to 200 on each m²).
const HELD: usize = 8_000_000;

/// The points that pieces are made from at the same time, at most (some 330
/// bytes each while a piece is made: 1.7 GB), unless one alone has more.
/// (8 million: a tenth faster, 1.4 GB more; 3 million: a quarter slower, no
/// less, measured 2027-01-01 on 24 million ground points.)
pub const MAKING: u64 = 5_000_000;

/// The squares read for the circles, and how many points they hold.
#[derive(Default)]
struct Circled {
    squares: HashMap<Square, Points>,
    points: usize,
}

/// Lets pieces be made at the same time as long as they are made from no more
/// than `most` points together; one of more alone.
struct Room {
    most: u64,
    counts: Counts,
    taken: Mutex<u64>,
    left: Condvar,
}

/// The room a piece being made has: given back when it is dropped.
struct Taken<'r>(&'r Room, u64);

impl Room {
    /// Room for a piece of `points`: waited for.
    fn take(&self, points: u64) -> Taken<'_> {
        let mut taken = self.taken.lock().unwrap_or_else(|e| e.into_inner());
        while *taken > 0 && *taken + points > self.most {
            taken = self.left.wait(taken).unwrap_or_else(|e| e.into_inner());
        }
        *taken += points;
        Taken(self, points)
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        *self.0.taken.lock().unwrap_or_else(|e| e.into_inner()) -= self.1;
        self.0.left.notify_all();
    }
}

/// Makes the pieces of one ground.
pub struct Maker {
    source: Box<dyn BySquare>,
    /// None: every point.
    cell: Option<f64>,
    max_edge: f64,
    /// The folder pieces are taken from and kept in.
    folder: Option<std::path::PathBuf>,
    squares: Squares,
    there: HashSet<Square>,
    digests: Mutex<HashMap<Square, [u8; 32]>>,
    lowest: Mutex<Circled>,
    /// How much is made at the same time ([`Maker::within`]; none: as many
    /// pieces as are asked for).
    room: Option<Room>,
    /// Pieces made, and taken from the folder.
    made: AtomicUsize,
    taken: AtomicUsize,
}

impl Maker {
    /// For the points of `source` inside `area` of `classes`: the lowest of
    /// each cell of `cell` m (none: every point), no side above `max_edge` m.
    /// None where the source has no squares, or they are no whole number of
    /// cells.
    ///
    /// Cost: a look over the index of the blocks stored.
    pub fn new(
        source: &dyn PointSource,
        area: &ohl_lidar::Corridor,
        classes: &[u8],
        (cell, max_edge): (Option<f64>, f64),
        folder: Option<&Path>,
    ) -> Result<Option<Self>, String> {
        let Some(source) = source.by_square(area, classes)? else {
            return Ok(None);
        };
        let cells = cell.map_or(1.0, |c| source.side() / c);
        if cells != cells.round() || cells < 1.0 || max_edge > pieces::SIDE / 4.0 {
            return Ok(None);
        }
        let all = source.squares();
        Ok(Some(Self {
            cell,
            max_edge,
            folder: folder.map(Path::to_path_buf),
            squares: Squares::new(source.side(), all.iter().copied()),
            there: all.into_iter().collect(),
            source,
            digests: Mutex::default(),
            lowest: Mutex::default(),
            room: None,
            made: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
        }))
    }

    /// Makes pieces at the same time only as long as they are made from no
    /// more than `most` of the points counted together; a larger one alone.
    pub fn within(mut self, counts: Counts, most: u64) -> Self {
        self.room = Some(Room {
            most,
            counts,
            taken: Mutex::default(),
            left: Condvar::new(),
        });
        self
    }

    /// The pieces that may hold ground, in order. (A triangle's centre can
    /// lie in a piece without a point: those the points' border reaches.)
    pub fn pieces(&self) -> Vec<Key> {
        let side = self.source.side();
        let b = pieces::border(self.max_edge);
        let mut out: Vec<Key> = self
            .there
            .iter()
            .flat_map(|&(x, y)| {
                let at = |v: i64| v as f64 * side;
                let from = pieces::key_of(at(x) - b, at(y) - b);
                let to = pieces::key_of(at(x + 1) + b, at(y + 1) + b);
                (from.0..=to.0).flat_map(move |i| (from.1..=to.1).map(move |j| (i, j)))
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// How many pieces were made, and how many taken from the folder.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.made.load(Ordering::Relaxed),
            self.taken.load(Ordering::Relaxed),
        )
    }

    /// The squares piece `key` is made from.
    fn near(&self, key: Key) -> Vec<Square> {
        let side = self.source.side();
        let (lo, hi) = pieces::reach(key, self.max_edge);
        let from = lo.map(|v| (v / side).floor() as i64);
        let to = hi.map(|v| (v / side).floor() as i64);
        (from[0]..=to[0])
            .flat_map(|x| (from[1]..=to[1]).map(move |y| (x, y)))
            .filter(|k| self.there.contains(k))
            .collect()
    }

    /// What tells the points of `squares` (in order) from others.
    fn digest(
        &self,
        reader: &mut dyn SquareReader,
        squares: &[Square],
    ) -> Result<[u8; 32], String> {
        let mut h = Sha256::new();
        for k in squares {
            let held = self.digests.lock().expect("digests").get(k).copied();
            let one = match held {
                Some(d) => d,
                None => {
                    let d = reader.digest(*k)?;
                    self.digests.lock().expect("digests").insert(*k, d);
                    d
                }
            };
            h.update(one);
        }
        Ok(h.finalize().into())
    }

    /// The squares that `circles` reach, in order.
    fn reached(&self, circles: &[Circle]) -> Vec<Square> {
        let mut out = HashSet::new();
        for c in circles {
            self.squares.within(c, &mut |k| {
                out.insert(k);
                true
            });
        }
        let mut out: Vec<Square> = out.into_iter().collect();
        out.sort_unstable();
        out
    }

    /// The lowest point per cell of a square, or every one.
    fn lowest(
        &self,
        reader: &mut dyn SquareReader,
        square: Square,
    ) -> Result<Vec<[f64; 3]>, String> {
        let mut cells = ohl_lidar::LowestPerCell::new(self.cell);
        reader.points(square, &mut |x, y, z| cells.add(x, y, z))?;
        Ok(cells.into_points())
    }

    /// Piece `key`, from the folder or made.
    ///
    /// Cost: about 0.4 s made, 0.05 s taken, on one core (a piece of 90 000
    /// cells). Exit clause: the caller's, between pieces.
    fn piece(&self, reader: &mut dyn SquareReader, key: Key) -> Result<Arc<Piece>, TerrainError> {
        let said = TerrainError::Degenerate;
        let near = self.near(key);
        let kept = match &self.folder {
            None => None,
            Some(folder) => {
                let points = self.digest(reader, &near).map_err(said)?;
                Some((
                    folder,
                    // (A cell of 0 m: every point.)
                    ground_file::key(&points, key, self.cell.unwrap_or(0.0), self.max_edge),
                ))
            }
        };
        if let Some((folder, name)) = &kept
            && let Some((piece, far)) = ground_file::take(folder, name, key)
            && self
                .digest(reader, &self.reached(piece.far()))
                .map_err(said)?
                == far
        {
            self.taken.fetch_add(1, Ordering::Relaxed);
            return Ok(Arc::new(piece));
        }
        let room = self.room.as_ref();
        let _room = room.map(|r| r.take(u64::from(r.counts.near(key))));
        let mut points = Vec::new();
        for k in near {
            points.extend(self.lowest(reader, k).map_err(said)?);
        }
        let mut elsewhere = Elsewhere { of: self, reader };
        let piece = pieces::make(key, points, self.max_edge, &mut elsewhere)?;
        self.made.fetch_add(1, Ordering::Relaxed);
        if let Some((folder, name)) = &kept {
            let far = self
                .digest(reader, &self.reached(piece.far()))
                .map_err(said)?;
            ground_file::keep(folder, name, &piece, &far);
        }
        Ok(Arc::new(piece))
    }

    /// The pieces `keys` in their order, on every core; `each` is told of
    /// every piece there; stopped when it gives false.
    pub fn make(
        &self,
        keys: &[Key],
        each: &(dyn Fn(&Arc<Piece>) -> bool + Sync),
    ) -> Result<Vec<Arc<Piece>>, TerrainError> {
        // (As many readers as threads: one is taken out while in use.)
        type Readers<'a> = Mutex<Vec<Box<dyn SquareReader + 'a>>>;
        let readers: Readers<'_> = Mutex::new(Vec::new());
        let out = pieces::on_every_core(keys, |key| {
            let held = readers.lock().expect("readers").pop();
            let mut reader = match held {
                Some(r) => r,
                None => self.source.reader().map_err(TerrainError::Degenerate)?,
            };
            let piece = self.piece(reader.as_mut(), *key)?;
            readers.lock().expect("readers").push(reader);
            if !each(&piece) {
                return Err(TerrainError::Stopped);
            }
            Ok(piece)
        })?;
        if let Some(folder) = &self.folder {
            ground_file::tidy(folder);
        }
        Ok(out)
    }

    /// The ground, each piece made when it is first asked about; none
    /// without a point.
    pub fn asked(self) -> Option<Terrain> {
        let (keys, max_edge) = (self.pieces(), self.max_edge);
        (!keys.is_empty()).then(|| Terrain::asked(keys, max_edge, Arc::new(self), Vec::new()))
    }

    /// The ground of every piece; none without a triangle. `goes_on` is
    /// asked after every piece: stopped when it gives false.
    pub fn ground(
        &self,
        goes_on: &(dyn Fn() -> bool + Sync),
    ) -> Result<Option<Terrain>, TerrainError> {
        let all = self.make(&self.pieces(), &|_| goes_on())?;
        if all.iter().all(|p| p.triangles().is_empty()) {
            return Ok(None);
        }
        Terrain::of_pieces(all).map(Some)
    }
}

impl pieces::Make for Maker {
    fn make(&self, key: Key) -> Result<Arc<Piece>, String> {
        let mut reader = self.source.reader()?;
        self.piece(reader.as_mut(), key).map_err(|e| e.to_string())
    }

    /// (The squares read for the circles, up to some 200 MB, are let go:
    /// read again where one is reached later.)
    fn made(&self) {
        *self.lowest.lock().expect("squares") = Circled::default();
        if let Some(folder) = &self.folder {
            ground_file::tidy(folder);
        }
    }
}

/// The points beyond a piece's border, square by square.
struct Elsewhere<'a, 'r> {
    of: &'a Maker,
    reader: &'a mut (dyn SquareReader + 'r),
}

impl pieces::Elsewhere for Elsewhere<'_, '_> {
    fn near(
        &mut self,
        circle: &Circle,
        visit: &mut dyn FnMut([f64; 3]) -> bool,
    ) -> Result<(), String> {
        let mut failed = None;
        self.of.squares.within(circle, &mut |k| {
            let held = {
                let circled = self.of.lowest.lock().expect("squares");
                circled.squares.get(&k).cloned()
            };
            let points = match held {
                Some(p) => p,
                None => match self.of.lowest(self.reader, k) {
                    Ok(p) => {
                        let p = Arc::new(p);
                        let mut held = self.of.lowest.lock().expect("squares");
                        if held.points + p.len() > HELD {
                            *held = Circled::default();
                        }
                        if held.squares.insert(k, p.clone()).is_none() {
                            held.points += p.len();
                        }
                        p
                    }
                    Err(e) => {
                        failed = Some(e);
                        return false;
                    }
                },
            };
            points.iter().all(|p| visit(*p))
        });
        failed.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pieces are made at the same time up to the points given; a larger one
    /// alone, and it is not waited for for ever.
    #[test]
    fn no_more_is_made_at_once_than_there_is_room_for() {
        let room = Room {
            most: 10,
            counts: Counts::default(),
            taken: Mutex::default(),
            left: Condvar::new(),
        };
        let (now, most) = (Mutex::new(Vec::<u64>::new()), Mutex::new(0u64));
        std::thread::scope(|s| {
            for n in [4u64, 4, 25, 3, 9, 1, 25, 6, 5, 2] {
                let (room, now, most) = (&room, &now, &most);
                s.spawn(move || {
                    let _taken = room.take(n);
                    {
                        let mut now = now.lock().unwrap();
                        now.push(n);
                        let all: u64 = now.iter().sum();
                        assert!(all <= 10 || now.len() == 1, "{now:?} at once");
                        let mut most = most.lock().unwrap();
                        *most = (*most).max(all);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    let mut now = now.lock().unwrap();
                    let k = now.iter().position(|x| *x == n).unwrap();
                    now.remove(k);
                });
            }
        });
        assert_eq!(*most.lock().unwrap(), 25);
        assert_eq!(*room.taken.lock().unwrap(), 0);
    }
}
