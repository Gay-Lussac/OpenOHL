// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A placed structure's stick drawing in memory (2026-12-19): its
//! polylines as indices into one list of points, each point once (a joint
//! shared by many members is kept once), shared when copied. The same
//! polylines, point for point and bit for bit, as a list of lists of
//! points (`Vec<Vec<[f64; 3]>>`, what files hold): on a country network
//! with the masts' outlines a list per two-point member, about 680 per
//! mast, took 1.3 GB with the copy the resolve cache keeps.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A point, metres.
type Point = [f64; 3];

/// Polylines of points (a placed structure's stick drawing), each point
/// held once; cheap to copy (shared).
#[derive(Clone, Default)]
pub struct Stick(Option<Arc<Data>>);

#[derive(Clone, Default)]
struct Data {
    /// The points, each once.
    points: Vec<Point>,
    /// Each polyline's points, by their place in `points`.
    index: Vec<u32>,
    /// Where each polyline starts in `index`, and the end (one more than
    /// the polylines).
    starts: Vec<u32>,
}

/// One polyline of a [`Stick`].
#[derive(Clone, Copy)]
pub struct StickLine<'a> {
    points: &'a [Point],
    index: &'a [u32],
}

/// Makes a [`Stick`]: points added once each (by their place), polylines
/// of them.
#[derive(Default)]
pub struct StickBuilder {
    data: Data,
}

impl StickBuilder {
    /// An empty one.
    pub fn new() -> Self {
        Self {
            data: Data {
                starts: vec![0],
                ..Data::default()
            },
        }
    }

    /// Adds point `p`: its place, for [`StickBuilder::line`].
    pub fn point(&mut self, p: Point) -> u32 {
        self.data.points.push(p);
        u32::try_from(self.data.points.len() - 1).expect("fewer than 2^32 points")
    }

    /// Adds a polyline through the points at `places`.
    pub fn line(&mut self, places: impl IntoIterator<Item = u32>) {
        self.data.index.extend(places);
        self.data
            .starts
            .push(u32::try_from(self.data.index.len()).expect("fewer than 2^32 points"));
    }

    /// Adds a polyline of points of its own.
    pub fn line_of(&mut self, points: impl IntoIterator<Item = Point>) {
        for p in points {
            let k = self.point(p);
            self.data.index.push(k);
        }
        self.data
            .starts
            .push(u32::try_from(self.data.index.len()).expect("fewer than 2^32 points"));
    }

    /// The stick drawing (none: empty).
    pub fn build(mut self) -> Stick {
        if self.data.starts.len() < 2 {
            return Stick(None);
        }
        self.data.points.shrink_to_fit();
        self.data.index.shrink_to_fit();
        self.data.starts.shrink_to_fit();
        Stick(Some(Arc::new(self.data)))
    }
}

impl Stick {
    /// The polylines `lines`, each point held once (the same bits: points
    /// equal as numbers but not in their bits, 0 and −0, stay two).
    pub fn from_lines<L, P>(lines: L) -> Self
    where
        L: IntoIterator<Item = P>,
        P: IntoIterator<Item = Point>,
    {
        let mut b = StickBuilder::new();
        let mut seen: HashMap<[u64; 3], u32> = HashMap::new();
        for l in lines {
            let mut places = Vec::new();
            for p in l {
                let key = p.map(f64::to_bits);
                let k = match seen.get(&key) {
                    Some(&k) => k,
                    None => {
                        let k = b.point(p);
                        seen.insert(key, k);
                        k
                    }
                };
                places.push(k);
            }
            b.line(places);
        }
        b.build()
    }

    /// Its polylines as lists of points.
    pub fn to_vecs(&self) -> Vec<Vec<Point>> {
        self.lines().map(|l| l.to_vec()).collect()
    }

    /// The number of polylines.
    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |d| d.starts.len() - 1)
    }

    /// Whether it has no polyline.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Polyline `k`.
    pub fn get(&self, k: usize) -> Option<StickLine<'_>> {
        let d = self.0.as_deref()?;
        let (a, b) = (*d.starts.get(k)?, *d.starts.get(k + 1)?);
        Some(StickLine {
            points: &d.points,
            index: &d.index[a as usize..b as usize],
        })
    }

    /// The polylines, in order.
    pub fn lines(&self) -> impl ExactSizeIterator<Item = StickLine<'_>> + Clone {
        let (points, index, starts): (&[Point], &[u32], &[u32]) = match self.0.as_deref() {
            Some(d) => (&d.points, &d.index, &d.starts),
            None => (&[], &[], &[0]),
        };
        starts.windows(2).map(move |w| StickLine {
            points,
            index: &index[w[0] as usize..w[1] as usize],
        })
    }

    /// Empties it.
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// The polylines, in order ([`Stick::lines`]).
    pub fn iter(&self) -> impl ExactSizeIterator<Item = StickLine<'_>> + Clone {
        self.lines()
    }

    /// Every point of it, each once, in no order of the polylines.
    pub fn points(&self) -> &[Point] {
        self.0.as_deref().map_or(&[], |d| &d.points)
    }

    /// Every point of it, each once, to change: a change moves the point
    /// in every polyline through it (a copy shared with others is copied
    /// first). For changes of each point by itself (moving, turning,
    /// another coordinate system): two points the same before stay the
    /// same after, as in lists of lists of points.
    pub fn points_mut(&mut self) -> &mut [Point] {
        match self.0.as_mut() {
            Some(d) => &mut Arc::make_mut(d).points,
            None => &mut [],
        }
    }

    /// Bytes it holds (shared ones counted in full).
    pub fn bytes(&self) -> usize {
        self.0.as_deref().map_or(0, |d| {
            d.points.capacity() * size_of::<Point>()
                + (d.index.capacity() + d.starts.capacity()) * size_of::<u32>()
        })
    }
}

impl<'a> StickLine<'a> {
    /// Its number of points.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Whether it has no point.
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Point `i`.
    pub fn get(&self, i: usize) -> Option<&'a Point> {
        let (points, index): (&'a [Point], &'a [u32]) = (self.points, self.index);
        index.get(i).map(|&k| &points[k as usize])
    }

    /// Its first point.
    pub fn first(&self) -> Option<&'a Point> {
        self.get(0)
    }

    /// Its last point.
    pub fn last(&self) -> Option<&'a Point> {
        self.get(self.len().checked_sub(1)?)
    }

    /// Its points, in order.
    pub fn iter(
        &self,
    ) -> impl DoubleEndedIterator<Item = &'a Point> + ExactSizeIterator + Clone + use<'a> {
        let (points, index): (&'a [Point], &'a [u32]) = (self.points, self.index);
        index.iter().map(move |&k| &points[k as usize])
    }

    /// Each two points following each other (a slice's `windows(2)`).
    pub fn segments(&self) -> impl Iterator<Item = (Point, Point)> + Clone + use<'a> {
        let (points, index): (&'a [Point], &'a [u32]) = (self.points, self.index);
        index
            .windows(2)
            .map(move |w| (points[w[0] as usize], points[w[1] as usize]))
    }

    /// Its points as a list.
    pub fn to_vec(&self) -> Vec<Point> {
        self.iter().copied().collect()
    }
}

impl<'a> std::ops::Index<usize> for StickLine<'a> {
    type Output = Point;
    fn index(&self, i: usize) -> &Point {
        &self.points[self.index[i] as usize]
    }
}

impl<'a> IntoIterator for StickLine<'a> {
    type Item = &'a Point;
    type IntoIter = Box<dyn DoubleEndedIterator<Item = &'a Point> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

impl<'a> IntoIterator for &'a Stick {
    type Item = StickLine<'a>;
    type IntoIter = Box<dyn ExactSizeIterator<Item = StickLine<'a>> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.lines())
    }
}

/// The same polylines, point for point (numbers compared as numbers, as
/// lists of lists of points are).
impl PartialEq for Stick {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .lines()
                .zip(other.lines())
                .all(|(a, b)| a.len() == b.len() && a.iter().zip(b.iter()).all(|(p, q)| p == q))
    }
}

impl PartialEq<Vec<Vec<Point>>> for Stick {
    fn eq(&self, other: &Vec<Vec<Point>>) -> bool {
        self.len() == other.len()
            && self
                .lines()
                .zip(other)
                .all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p == q))
    }
}

impl std::fmt::Debug for Stick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.lines()).finish()
    }
}

impl std::fmt::Debug for StickLine<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl From<Vec<Vec<Point>>> for Stick {
    fn from(lines: Vec<Vec<Point>>) -> Self {
        Self::from_lines(lines)
    }
}

impl FromIterator<Vec<Point>> for Stick {
    fn from_iter<I: IntoIterator<Item = Vec<Point>>>(lines: I) -> Self {
        Self::from_lines(lines)
    }
}

/// Written as a list of lists of points, as before.
impl Serialize for Stick {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = s.serialize_seq(Some(self.len()))?;
        for l in self.lines() {
            seq.serialize_element(&LineOut(l))?;
        }
        seq.end()
    }
}

struct LineOut<'a>(StickLine<'a>);

impl Serialize for LineOut<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.0.iter())
    }
}

/// Read from a list of lists of points.
impl<'de> Deserialize<'de> for Stick {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::from_lines(Vec::<Vec<Point>>::deserialize(d)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<Vec<Point>> {
        vec![
            vec![[0.0, 0.0, 0.0], [1.0, 2.0, 3.0]],
            vec![[1.0, 2.0, 3.0], [0.1 + 0.2, -0.0, f64::MAX]],
            vec![],
            vec![[0.0, 0.0, 0.0], [-0.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
            vec![[f64::NAN, 1.0, 2.0]],
        ]
    }

    /// Point for point and bit for bit the lists it was made of; the
    /// points held once each (0 and −0 two).
    #[test]
    fn the_same_polylines_to_the_bit() {
        let s = Stick::from_lines(lines());
        let bits = |v: &Vec<Vec<Point>>| -> Vec<Vec<[u64; 3]>> {
            v.iter()
                .map(|l| l.iter().map(|p| p.map(f64::to_bits)).collect())
                .collect()
        };
        assert_eq!(bits(&s.to_vecs()), bits(&lines()));
        assert_eq!(s.len(), 5);
        assert_eq!(s.points().len(), 5);
        let l = s.get(1).unwrap();
        assert_eq!(
            (l.len(), l[0], *l.last().unwrap()),
            (2, [1.0, 2.0, 3.0], [0.1 + 0.2, -0.0, f64::MAX])
        );
        assert_eq!(l.segments().count(), 1);
        assert!(s.get(2).unwrap().is_empty());
        assert!(s.get(5).is_none());
        // Equal as the lists are: not with a NaN.
        assert!(s != s.clone());
        let t = Stick::from_lines(lines().into_iter().take(4));
        assert!(t == t.clone());
        assert!(t == lines().into_iter().take(4).collect::<Vec<_>>());
        assert!(Stick::default().is_empty());
        assert!(Stick::default() == Stick::from_lines(Vec::<Vec<Point>>::new()));
    }

    /// Written and read as a list of lists of points.
    #[test]
    fn written_as_lists() {
        let v: Vec<Vec<Point>> = lines().into_iter().take(4).collect();
        let s = Stick::from_lines(v.clone());
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            serde_json::to_string(&v).unwrap()
        );
        let back: Stick = serde_json::from_str(&serde_json::to_string(&v).unwrap()).unwrap();
        assert_eq!(format!("{back:?}"), format!("{v:?}"));
    }

    /// Made of points added once: the polylines through them.
    #[test]
    fn built_by_places() {
        let mut b = StickBuilder::new();
        let (a, c) = (b.point([0.0; 3]), b.point([1.0; 3]));
        b.line([a, c]);
        b.line_of([[2.0; 3], [3.0; 3]]);
        b.line([c, a, c]);
        let s = b.build();
        assert_eq!(
            s.to_vecs(),
            vec![
                vec![[0.0; 3], [1.0; 3]],
                vec![[2.0; 3], [3.0; 3]],
                vec![[1.0; 3], [0.0; 3], [1.0; 3]]
            ]
        );
        assert!(StickBuilder::new().build().is_empty());
    }
}
