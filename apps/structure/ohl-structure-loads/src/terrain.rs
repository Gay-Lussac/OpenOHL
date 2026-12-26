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

/// A height that far above the structure's middle or below it, cm, is on no
/// ground: none.
const NO_GROUND: i32 = 10_000_000;

/// Points of the net between survey points farther apart than that, m, are
/// handed over as [`PlacedTerrain::bridged`].
pub const BRIDGED: f64 = 5.0;

/// The line's terrain round a placed structure (version 18; `bridged`: 19).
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
    /// Where they lie farther apart than 5 m, and nothing was measured
    /// between them: a row of the net, its first and its last such point, and
    /// how far apart, dm. None: a file of version 18 does not say it.
    pub bridged: Option<Arc<Vec<[u32; 4]>>>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bridged: Option<Vec<[u32; 4]>>,
    /// What version 18 had in its place: the longest side and where it is. (Of
    /// one place only, as a rule at the edge of the survey: not taken.)
    #[serde(default, skip_serializing)]
    #[allow(dead_code)]
    widest: Option<f64>,
    #[serde(default, skip_serializing)]
    #[allow(dead_code)]
    widest_at: Option<[f64; 2]>,
    /// The first height, cm, then how much higher each is than the last one
    /// known.
    rises: Vec<Option<i32>>,
}

impl PlacedTerrain {
    /// The net with points every `step` m, so many (`half`) to each side of
    /// the middle, with the height `at` right of it and ahead of it, m, and how
    /// far `apart` the terrain's own points lie there, m, for each point of the
    /// net in the order of [`Self::heights`] (0: not known).
    ///
    /// # Panics
    /// With another number of `apart` than the net has points.
    pub fn new(
        step: f64,
        half: usize,
        apart: &[f64],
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
                    .filter(|z| z.abs() < f64::from(NO_GROUND))
                    .map(|z| z as i32);
                heights.push(cm);
            }
        }
        assert_eq!(apart.len(), heights.len(), "one for each point of the net");
        let known = || {
            heights
                .iter()
                .zip(apart)
                .filter(|(h, a)| h.is_some() && **a > 0.0)
        };
        let mut all: Vec<f64> = known().map(|(_, a)| *a).collect();
        all.sort_by(f64::total_cmp);
        let median = all.get(all.len() / 2).copied().unwrap_or(0.0);
        // The bridged ones, row by row, together where they are as far apart.
        let mut bridged: Vec<[u32; 4]> = Vec::new();
        for (k, (h, a)) in heights.iter().zip(apart).enumerate() {
            if h.is_none() || *a <= BRIDGED {
                continue;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let [row, i, wide] = [
                (k / (2 * half + 1)) as u32,
                (k % (2 * half + 1)) as u32,
                (10.0 * a).round() as u32,
            ];
            match bridged.last_mut() {
                Some(b) if b[0] == row && b[2] + 1 == i && b[3] == wide => b[2] = i,
                _ => bridged.push([row, i, i, wide]),
            }
        }
        Self::of(step, half, median, Some(bridged), heights)
    }

    fn of(
        step: f64,
        half: usize,
        apart: f64,
        bridged: Option<Vec<[u32; 4]>>,
        heights: Vec<Option<i32>>,
    ) -> Self {
        let bytes: Vec<u8> = ([step, apart].iter())
            .flat_map(|v| v.to_le_bytes())
            .chain(
                bridged
                    .iter()
                    .flatten()
                    .flatten()
                    .flat_map(|v| v.to_le_bytes()),
            )
            .chain((heights.iter()).flat_map(|h| h.unwrap_or(i32::MIN).to_le_bytes()))
            .collect();
        Self {
            step,
            half,
            apart,
            bridged: bridged.map(Arc::new),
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
        let within = |b: &[u32; 4]| {
            side.is_some_and(|n| (b[0] as usize) < n && b[1] <= b[2] && (b[2] as usize) < n)
        };
        if all != Some(w.rises.len())
            || w.half == 0
            || !(w.step.is_finite() && w.step > 0.0)
            || !w.bridged.iter().flatten().all(within)
        {
            return Err("the terrain round the structure is damaged".into());
        }
        let mut last = 0_i32;
        let heights = (w.rises.into_iter())
            .map(|r| {
                r.map(|r| {
                    // (Also so that they can be written again.)
                    last = (last.checked_add(r))
                        .filter(|h| h.unsigned_abs() < NO_GROUND.unsigned_abs())
                        .ok_or("a height of the terrain round the structure is damaged")?;
                    Ok(last)
                })
                .transpose()
            })
            .collect::<Result<Vec<_>, &str>>()?;
        Ok(Self::of(w.step, w.half, w.apart, w.bridged, heights))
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
            bridged: t.bridged.map(|b| b.to_vec()),
            widest: None,
            widest_at: None,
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
            // (In the third row two points far from what was measured, and one
            // still farther; in the first a corner without a height.)
            let mut apart = [2.8; 49];
            apart[14..17].copy_from_slice(&[9.0, 9.04, 12.0]);
            apart[6] = 30.0;
            PlacedTerrain::new(2.0, 3, &apart, |[x, y]| {
                (x < 5.0 || y > 0.0).then_some(-0.1 * x + 0.25 * y + more)
            })
        };
        let t = of(0.0);
        assert_eq!(t.heights.len(), 49);
        assert_eq!((t.heights[0], t.heights[6]), (Some(-90), None));
        assert_eq!(t.heights[24], Some(0));
        assert_eq!(
            (t.apart, &t.bridged.as_ref().unwrap()[..]),
            (2.8, &[[2, 0, 1, 90], [2, 2, 2, 120]][..])
        );
        let text = serde_json::to_string(&t).unwrap();
        let read: PlacedTerrain = serde_json::from_str(&text).unwrap();
        assert_eq!(read, t);
        assert_eq!(read.print(), t.print());
        assert_ne!(of(0.01).print(), t.print());
        let short = text.replacen("\"half\":3", "\"half\":4", 1);
        assert!(serde_json::from_str::<PlacedTerrain>(&short).is_err());
        // One of version 18: nothing is known of what was not measured.
        let (from, to) = (
            text.find("\"bridged\"").unwrap(),
            text.find("\"rises\"").unwrap(),
        );
        let older = format!(
            "{}\"widest\":9.0,\"widest_at\":[4.0,-5.0],{}",
            &text[..from],
            &text[to..]
        );
        let older: PlacedTerrain = serde_json::from_str(&older).unwrap();
        assert_eq!((&older.bridged, &older.heights), (&None, &t.heights));
        let beside = text.replacen("[2,2,2,120]", "[2,2,7,120]", 1);
        assert_ne!(beside, text);
        assert!(serde_json::from_str::<PlacedTerrain>(&beside).is_err());
    }

    /// Heights no ground has are refused, those at the limit are read and
    /// written again.
    #[test]
    fn a_damaged_height_is_refused() {
        let read = |rises: &str| {
            let text =
                format!(r#"{{"step":1.0,"half":1,"apart":1.0,"bridged":[],"rises":[{rises}]}}"#);
            serde_json::from_str::<PlacedTerrain>(&text).map_err(|e| e.to_string())
        };
        let most = read("9999999,-19999998,null,0,0,0,0,0,0").unwrap();
        assert_eq!(most.heights[1], Some(-9_999_999));
        let again = serde_json::to_string(&most).unwrap();
        assert_eq!(serde_json::from_str::<PlacedTerrain>(&again).unwrap(), most);
        for bad in [
            "10000000,0,0,0,0,0,0,0,0",
            "-2147483648,0,0,0,0,0,0,0,0",
            "9999999,2147483647,0,0,0,0,0,0,0",
            "9999999,1,0,0,0,0,0,0,0",
        ] {
            let why = read(bad).unwrap_err();
            assert!(why.contains("is damaged"), "{why}");
        }
    }
}
