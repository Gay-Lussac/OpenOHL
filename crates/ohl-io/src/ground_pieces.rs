// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground of a stored cloud's points made piece by piece (built
//! 2026-12-17): the lowest ground point per cell, triangulated in the
//! pieces of [`ohl_terrain::pieces`]. Any piece can be made alone, and is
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
use std::sync::{Arc, Mutex};

use ohl_pointcloud::PointSource;
use ohl_pointcloud::squares::{BySquare, SquareReader};
use ohl_terrain::pieces::{self, Circle, Key, Piece, Squares};
use ohl_terrain::{Terrain, TerrainError};
use sha2::{Digest, Sha256};

use crate::ground_file;

type Square = (i64, i64);
type Points = Arc<Vec<[f64; 3]>>;

/// Squares kept in memory for the circles reaching them, at most (a square
/// of 64 m has at most 4 096 cells of 1 m: 200 MB).
const HELD: usize = 2_000;

/// Makes the pieces of one ground.
pub struct Maker {
    source: Box<dyn BySquare>,
    cell: f64,
    max_edge: f64,
    /// The folder pieces are taken from and kept in.
    folder: Option<std::path::PathBuf>,
    squares: Squares,
    there: HashSet<Square>,
    digests: Mutex<HashMap<Square, [u8; 32]>>,
    lowest: Mutex<HashMap<Square, Points>>,
    /// Pieces made, and taken from the folder.
    made: AtomicUsize,
    taken: AtomicUsize,
}

impl Maker {
    /// For the points of `source` inside `area` of `classes`: the lowest of
    /// each cell of `cell` m, no side above `max_edge` m. None where the
    /// source has no squares, or they are no whole number of cells.
    ///
    /// Cost: a look over the index of the blocks stored.
    pub fn new(
        source: &dyn PointSource,
        area: &ohl_lidar::Corridor,
        classes: &[u8],
        (cell, max_edge): (f64, f64),
        folder: Option<&Path>,
    ) -> Result<Option<Self>, String> {
        let Some(source) = source.by_square(area, classes)? else {
            return Ok(None);
        };
        let cells = source.side() / cell;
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
            made: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
        }))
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

    /// The lowest point per cell of a square.
    fn lowest(
        &self,
        reader: &mut dyn SquareReader,
        square: Square,
    ) -> Result<Vec<[f64; 3]>, String> {
        let mut cells = ohl_lidar::LowestPerCell::new(Some(self.cell));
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
                    ground_file::key(&points, key, self.cell, self.max_edge),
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
        self.lowest.lock().expect("squares").clear();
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
            let held = self.of.lowest.lock().expect("squares").get(&k).cloned();
            let points = match held {
                Some(p) => p,
                None => match self.of.lowest(self.reader, k) {
                    Ok(p) => {
                        let p = Arc::new(p);
                        let mut held = self.of.lowest.lock().expect("squares");
                        if held.len() >= HELD {
                            held.clear();
                        }
                        held.insert(k, p.clone());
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
