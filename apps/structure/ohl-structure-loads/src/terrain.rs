// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The line's terrain round a placed structure, as it is handed over: its
//! heights at the points of a square net that looks the way the structure
//! does. In a file they are whole centimetres, each as the difference from
//! the last one known, row by row: a net of 26 000 takes 50 KB on level ground and
//! some 100 KB on a slope.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// The line's terrain round a placed structure (version 18).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct PlacedTerrain {
    /// Between two points of the net, m.
    pub step: f64,
    /// So many steps from the structure's middle to each side.
    pub half: usize,
    /// How far apart the points of the terrain itself lie, m: the longest side
    /// of its triangles, half of the ground having less.
    pub apart: f64,
    /// The longest of these sides, m: nothing was measured between its ends.
    pub widest: f64,
    /// The middle of that triangle, right of the structure's and ahead, m.
    pub widest_at: [f64; 2],
    /// Above the height of the structure's middle in the line, cm: from the
    /// back row to the one ahead, in each from left to right. None: no
    /// terrain there.
    pub heights: Arc<Vec<Option<i32>>>,
    /// Another number whenever any of it is another one.
    print: u64,
}

/// It in a file.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    step: f64,
    half: usize,
    apart: f64,
    widest: f64,
    widest_at: [f64; 2],
    /// The first height, cm, then how much higher each is than the last one
    /// known.
    rises: Vec<Option<i32>>,
}

impl PlacedTerrain {
    /// The net with points every `step` m, so many (`half`) to each side of
    /// the middle, with the height `at` right of it and ahead of it, m; how far
    /// apart the terrain's own points lie, half of it and at the widest, there.
    pub fn new(
        step: f64,
        half: usize,
        apart: f64,
        widest: (f64, [f64; 2]),
        mut at: impl FnMut([f64; 2]) -> Option<f64>,
    ) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let place = |k: usize| (k as f64 - half as f64) * step;
        let mut heights = Vec::with_capacity((2 * half + 1).pow(2));
        for ahead in 0..=2 * half {
            for right in 0..=2 * half {
                // (A height no ground has is none.)
                #[allow(clippy::cast_possible_truncation)]
                let cm = (at([place(right), place(ahead)]))
                    .map(|z| (100.0 * z).round())
                    .filter(|z| z.abs() < 1e7)
                    .map(|z| z as i32);
                heights.push(cm);
            }
        }
        Self::of(step, half, apart, widest, heights)
    }

    fn of(
        step: f64,
        half: usize,
        apart: f64,
        (widest, widest_at): (f64, [f64; 2]),
        heights: Vec<Option<i32>>,
    ) -> Self {
        // (To the centimetre, as the heights.)
        let widest_at = widest_at.map(|v| (100.0 * v).round() / 100.0);
        let [right, ahead] = widest_at;
        let bytes: Vec<u8> = ([step, apart, widest, right, ahead].iter())
            .flat_map(|v| v.to_le_bytes())
            .chain((heights.iter()).flat_map(|h| h.unwrap_or(i32::MIN).to_le_bytes()))
            .collect();
        Self {
            step,
            half,
            apart,
            widest,
            widest_at,
            print: ohl_core::text::fnv1a(&bytes),
            heights: Arc::new(heights),
        }
    }

    /// Another number whenever any of it is another one.
    pub fn print(&self) -> u64 {
        self.print
    }
}

impl TryFrom<Written> for PlacedTerrain {
    type Error = String;

    fn try_from(w: Written) -> Result<Self, String> {
        let side = w.half.checked_mul(2).and_then(|n| n.checked_add(1));
        let all = side.and_then(|n| n.checked_mul(n));
        if all != Some(w.rises.len()) || w.half == 0 || !(w.step.is_finite() && w.step > 0.0) {
            return Err("the terrain round the structure is damaged".into());
        }
        let mut last = 0_i32;
        let heights = (w.rises.into_iter())
            .map(|r| {
                r.map(|r| {
                    last = last
                        .checked_add(r)
                        .ok_or("a height of the terrain is damaged")?;
                    Ok(last)
                })
                .transpose()
            })
            .collect::<Result<Vec<_>, &str>>()?;
        let widest = (w.widest, w.widest_at);
        Ok(Self::of(w.step, w.half, w.apart, widest, heights))
    }
}

impl From<PlacedTerrain> for Written {
    fn from(t: PlacedTerrain) -> Self {
        let mut last = 0;
        let rises = (t.heights.iter())
            .map(|h| h.map(|h| h - std::mem::replace(&mut last, h)))
            .collect();
        Self {
            step: t.step,
            half: t.half,
            apart: t.apart,
            widest: t.widest,
            widest_at: t.widest_at,
            rises,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PlacedTerrain;

    /// Written and read it is the same to the centimetre, holes too; a file
    /// cut short is refused.
    #[test]
    fn the_terrain_round_a_structure_goes_through_a_file() {
        let of = |more: f64| {
            PlacedTerrain::new(2.0, 3, 2.8, (9.0, [4.0, -5.0]), |[x, y]| {
                (x < 5.0 || y > 0.0).then_some(-0.1 * x + 0.25 * y + more)
            })
        };
        let t = of(0.0);
        assert_eq!(t.heights.len(), 49);
        assert_eq!((t.heights[0], t.heights[6]), (Some(-90), None));
        assert_eq!(t.heights[24], Some(0));
        let text = serde_json::to_string(&t).unwrap();
        let read: PlacedTerrain = serde_json::from_str(&text).unwrap();
        assert_eq!(read, t);
        assert_eq!(read.print(), t.print());
        assert_ne!(of(0.01).print(), t.print());
        let short = text.replacen("\"half\":3", "\"half\":4", 1);
        assert!(serde_json::from_str::<PlacedTerrain>(&short).is_err());
    }
}
