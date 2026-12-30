// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **LiDAR points of the starter template** (`starter-lidar.laz`,
//! tutorial chapter 11): invented points on the starter's invented ground,
//! along the line the tutorial builds. Not a survey of any place.
//!
//! The ground points lie on the survey points' ground (between the four
//! round them), so that the ground of chapter 1 and the points agree. The
//! trees are placed by hand ([`TREES`]) so that the vegetation check has
//! each of its answers: young trees grown up under the wires, a wood of
//! which some trees could fall onto them, trees too far away to matter.

use std::collections::BTreeMap;

use ohl_lidar::LidarPoint;

use crate::{Rng, mm};

/// The points lie within this distance of [`AXIS`], m: as far as the
/// vegetation check looks beside the tutorial's wires, and some more.
pub const HALF_WIDTH: f64 = 64.0;

/// The axis the points lie along: the tutorial's six alignment points
/// (chapter 2) end in end, E and N in metres.
pub const AXIS: [[f64; 2]; 3] = [[0.0, 0.0], [600.0, 0.0], [1000.0, 200.0]];

/// Spacing of the ground points, m (each moved a little from the grid).
const SPACING: f64 = 2.5;

/// A tree: E, N of its trunk, its height, the radius of its crown, m.
type Tree = [f64; 4];

/// The trees, in metres.
pub const TREES: &[Tree] = &[
    // Young trees on the small rise between T3 and T4, under the wires.
    [462.0, 3.0, 5.6, 1.6],
    [468.0, -2.5, 6.4, 1.8],
    [474.0, 5.0, 6.0, 1.7],
    [481.0, 0.5, 5.2, 1.5],
    // A wood north of the wires between T2 and T3: some of its trees
    // could reach them falling.
    [226.0, 21.0, 20.5, 3.4],
    [235.0, 28.0, 22.0, 3.8],
    [243.0, 19.5, 18.0, 3.0],
    [252.0, 25.0, 23.5, 3.9],
    [261.0, 33.0, 21.0, 3.6],
    [270.0, 20.0, 21.5, 3.3],
    [279.0, 27.5, 19.0, 3.2],
    [288.0, 22.0, 24.0, 3.8],
    [297.0, 31.0, 22.5, 3.7],
    [306.0, 20.5, 19.5, 3.1],
    [315.0, 26.0, 21.0, 3.5],
    [324.0, 34.0, 23.0, 3.7],
    // Low trees far from the wires between T5 and T6: harmless.
    [868.0, 168.0, 8.0, 2.2],
    [876.0, 173.0, 7.2, 2.0],
    [884.0, 176.0, 9.0, 2.4],
    [893.0, 181.0, 7.8, 2.1],
];

/// How many shrubs stand along the line (at most 1.4 m high).
const SHRUBS: usize = 90;

/// The heights of the ground by the survey points: a regular grid.
struct Survey {
    heights: BTreeMap<(i64, i64), f64>,
    step: f64,
}

impl Survey {
    /// The grid of `text` (`x,y,z,code,line`, one header line).
    fn parse(text: &str) -> Result<Self, String> {
        let mut heights = BTreeMap::new();
        for (k, row) in text.lines().enumerate().skip(1) {
            let mut fields = row.split(',').map(|f| f.trim().parse::<f64>());
            let mut next = || match fields.next() {
                Some(Ok(v)) => Ok(v),
                _ => Err(format!("survey line {}: no x, y, z", k + 1)),
            };
            let (x, y, z) = (next()?, next()?, next()?);
            heights.insert((mm(x * 1000.0) as i64, mm(y * 1000.0) as i64), z);
        }
        let first = heights.keys().next().ok_or("the survey has no point")?;
        let second = heights
            .keys()
            .find(|k| k.0 == first.0 && k.1 > first.1)
            .ok_or("the survey is no grid")?;
        let step = (second.1 - first.1) as f64 / 1000.0;
        Ok(Self { heights, step })
    }

    /// The ground at (`x`, `y`): between the four survey points round it.
    fn at(&self, x: f64, y: f64) -> Result<f64, String> {
        let s = self.step;
        let (i, j) = ((x / s).floor(), (y / s).floor());
        let corner = |di: f64, dj: f64| {
            let key = |v: f64| (v * s * 1000.0).round() as i64;
            (self.heights.get(&(key(i + di), key(j + dj))))
                .copied()
                .ok_or_else(|| format!("the survey has no ground at {x:.1}, {y:.1}"))
        };
        let (u, v) = (x / s - i, y / s - j);
        let south = corner(0.0, 0.0)? * (1.0 - u) + corner(1.0, 0.0)? * u;
        let north = corner(0.0, 1.0)? * (1.0 - u) + corner(1.0, 1.0)? * u;
        Ok(south * (1.0 - v) + north * v)
    }
}

/// How far (`x`, `y`) is from [`AXIS`], m.
fn off_axis(x: f64, y: f64) -> f64 {
    AXIS.windows(2)
        .map(|w| {
            let ([ax, ay], [bx, by]) = (w[0], w[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0.0, 1.0);
            let (px, py) = (x - ax - t * dx, y - ay - t * dy);
            (px * px + py * py).sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

/// The starter's LiDAR points on the ground of `survey` (the text of
/// `starter-survey.csv`), the same every time: ground (class 2) every
/// 2.5 m, fewer under the trees; [`TREES`] (class 5, high
/// vegetation); shrubs (class 3, low vegetation).
pub fn starter_lidar(survey: &str) -> Result<Vec<LidarPoint>, String> {
    let ground = Survey::parse(survey)?;
    let mut rng = Rng(0x5747_4152_5445_5221);
    let mut out = Vec::new();
    let mut add = |x: f64, y: f64, z: f64, class: u8, returns: (u8, u8), intensity: usize| {
        out.push(LidarPoint {
            x: mm(x),
            y: mm(y),
            z: mm(z),
            class,
            intensity: intensity as u16,
            return_number: returns.0,
            number_of_returns: returns.1,
        });
    };
    // The ground, row by row.
    let ends = |k: usize| {
        let v = AXIS.map(|p| p[k]);
        let lo = v.iter().copied().fold(f64::INFINITY, f64::min) - HALF_WIDTH;
        let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max) + HALF_WIDTH;
        ((lo / SPACING).ceil() as i64, (hi / SPACING).floor() as i64)
    };
    let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
    for j in y0..=y1 {
        for i in x0..=x1 {
            let x = i as f64 * SPACING + rng.range(-0.7, 0.7);
            let y = j as f64 * SPACING + rng.range(-0.7, 0.7);
            let (noise, seen) = (rng.range(-0.03, 0.03), rng.f64());
            let intensity = rng.int(90, 160);
            if off_axis(x, y) > HALF_WIDTH {
                continue;
            }
            let shade = TREES.iter().any(|t| {
                let (dx, dy) = (x - t[0], y - t[1]);
                dx * dx + dy * dy < t[3] * t[3]
            });
            // (Under a crown two pulses of three stop in the leaves.)
            if !shade || seen < 1.0 / 3.0 {
                let returns = if shade { (2, 2) } else { (1, 1) };
                add(x, y, ground.at(x, y)? + noise, 2, returns, intensity);
            }
        }
    }
    // The trees: the top, then points in the crown, a dome of the upper
    // two thirds of the height.
    for &[x, y, height, radius] in TREES {
        let base = ground.at(x, y)?;
        add(x, y, base + height, 5, (1, 2), rng.int(30, 80));
        let count = (14.0 * radius * radius) as usize;
        for _ in 0..count {
            let (u, v) = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
            let (far, deep, intensity) = (u * u + v * v, rng.f64(), rng.int(30, 80));
            if far > 1.0 {
                continue;
            }
            let dome = height * (1.0 - 0.66 * far);
            let z = dome - deep * deep * 0.3 * height;
            let (px, py) = (x + u * radius, y + v * radius);
            add(px, py, base + z, 5, (1, 2), intensity);
        }
    }
    // Shrubs, wherever they fall.
    let mut shrubs = 0;
    while shrubs < SHRUBS {
        let (x, y) = (rng.range(0.0, 1000.0), rng.range(-30.0, 230.0));
        let height = rng.range(0.5, 1.4);
        if off_axis(x, y) > HALF_WIDTH - 2.0 {
            continue;
        }
        shrubs += 1;
        for _ in 0..6 {
            let (px, py) = (x + rng.range(-0.7, 0.7), y + rng.range(-0.7, 0.7));
            let z = ground.at(px, py)? + height * rng.range(0.5, 1.0);
            add(px, py, z, 3, (1, 1), rng.int(40, 90));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A survey of level ground gives points at its height, the same every
    /// time; one that does not reach the points' edge, or no grid, is
    /// refused.
    #[test]
    fn points_lie_on_the_survey_or_are_refused() {
        let survey = |reach: i64| {
            let mut t = "x,y,z,code,line\n".to_owned();
            for i in -reach..=60 {
                for j in -reach..=20 {
                    t.push_str(&format!("{},{},500.0,GND,\n", i * 20, j * 20));
                }
            }
            t
        };
        let points = starter_lidar(&survey(5)).unwrap();
        assert_eq!(points, starter_lidar(&survey(5)).unwrap());
        for p in &points {
            assert!(off_axis(p.x, p.y) < HALF_WIDTH + 5.0);
            let up = p.z - 500.0;
            match p.class {
                2 => assert!(up.abs() < 0.031),
                3 => assert!((0.2..1.5).contains(&up)),
                _ => assert!((0.0..=24.0).contains(&up), "{up}"),
            }
        }
        assert!(starter_lidar(&survey(1)).is_err(), "too small");
        assert!(starter_lidar("x,y,z\n").is_err());
        assert!(starter_lidar("x,y,z\n1,2,three\n").is_err());
    }
}
