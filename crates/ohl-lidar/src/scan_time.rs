// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The time of a scan** (decided 2026-12-08: "displaying the time of
//! scan would help"): the first and last time stamp of the points of a
//! LAS/LAZ file inside each of some areas — a section's spans — so a
//! section's as-built state can be read at the time its wires were
//! scanned.
//!
//! A point's time stamp is its GPS time (ASPRS LAS: point formats 1 and 3
//! and up; formats 0 and 2 carry none). The header's global encoding says
//! which GPS time ([`las::GpsTimeType`]):
//!
//! - **standard** (adjusted standard GPS time): seconds since the GPS
//!   epoch, 1980-01-06 00:00:00 UTC, minus 10⁹ — a date and time
//!   ([`unix_seconds`]: GPS time runs ahead of UTC by the leap seconds
//!   since the epoch, taken off);
//! - **week**: seconds since the start of the GPS week (Sunday 00:00:00),
//!   with no week number — a day of the week and a time, no date.
//!
//! The point store keeps no time stamps, so they are read from the files
//! the cloud was imported from (where they still are): each file read
//! whole (cost: as a LAZ import, ~1 min per 10⁸ points).

use std::path::{Path, PathBuf};

use las::{PointDataBuilder, Reader};
use ohl_core::budget::Budget;

use crate::LidarError;

/// The time stamps of the points of one area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScanTime {
    /// The first time stamp, as stored (GPS time, s).
    pub first: f64,
    /// The last time stamp, as stored (GPS time, s).
    pub last: f64,
    /// The points with a time stamp.
    pub points: u64,
    /// GPS week time (no date) rather than adjusted standard GPS time.
    pub week: bool,
}

impl ScanTime {
    /// One more time stamp `t`.
    fn add(&mut self, t: f64) {
        self.first = self.first.min(t);
        self.last = self.last.max(t);
        self.points += 1;
    }
}

/// What [`scan_times`] found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanTimes {
    /// Per area, in the order given: the time stamps of its points (none:
    /// no point there had one).
    pub areas: Vec<Option<ScanTime>>,
    /// Per area, the points there without a time stamp (a file of point
    /// format 0 or 2).
    pub without: Vec<u64>,
    /// The files not found or not readable, with why.
    pub unread: Vec<(PathBuf, String)>,
    /// Files of both kinds of GPS time were read (an area's range then
    /// mixes them: said).
    pub mixed: bool,
}

/// The time stamps of the points of `tiles` inside each of `areas` (plan
/// rectangles: lowest x, y, highest x, y), of the `classes` (all without
/// them); withheld points left out. A file that is not there or cannot be
/// read is listed in [`ScanTimes::unread`], the others read.
///
/// Cost: every file read whole (~1 min per 10⁸ points of LAZ). Exit
/// clause: `budget`, checked every 50 000 points.
pub fn scan_times(
    tiles: &[PathBuf],
    areas: &[[f64; 4]],
    classes: Option<&[u8]>,
    budget: &Budget,
) -> Result<ScanTimes, LidarError> {
    let run = budget.start();
    let mut out = ScanTimes {
        areas: vec![None; areas.len()],
        without: vec![0; areas.len()],
        ..ScanTimes::default()
    };
    // Every area at once: their extent first.
    let Some(all) = areas.iter().copied().reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    }) else {
        return Ok(out);
    };
    let inside = |a: &[f64; 4], x: f64, y: f64| x >= a[0] && x <= a[2] && y >= a[1] && y <= a[3];
    let mut kinds = [false; 2];
    for path in tiles {
        let mut reader = match Reader::from_path(path) {
            Ok(r) => r,
            Err(e) => {
                out.unread.push((path.clone(), e.to_string()));
                continue;
            }
        };
        let header = reader.header().clone();
        let b = header.bounds();
        if b.max.x < all[0] || b.min.x > all[2] || b.max.y < all[1] || b.min.y > all[3] {
            // Not trusted for an import; for the time of a scan near the
            // line a tile whose header puts it elsewhere is left out.
            continue;
        }
        let week = !header.gps_time_type().is_standard();
        let timed = header.point_format().has_gps_time;
        let mut data = PointDataBuilder::new().for_header(&header).build();
        loop {
            run.check()
                .map_err(|stop| LidarError::Stopped(stop.to_string()))?;
            let n = reader
                .fill_points(50_000, &mut data)
                .map_err(|e| LidarError::File(path.clone(), e.to_string()))?;
            if n == 0 {
                break;
            }
            for point in data.points() {
                let p = point.map_err(|e| LidarError::File(path.clone(), e.to_string()))?;
                if p.is_withheld || !inside(&all, p.x, p.y) {
                    continue;
                }
                let class = u8::from(p.classification);
                if classes.is_some_and(|c| !c.contains(&class)) {
                    continue;
                }
                for (k, a) in areas.iter().enumerate() {
                    if !inside(a, p.x, p.y) {
                        continue;
                    }
                    match p.gps_time.filter(|t| timed && t.is_finite()) {
                        Some(t) => {
                            kinds[usize::from(week)] = true;
                            out.areas[k]
                                .get_or_insert(ScanTime {
                                    first: t,
                                    last: t,
                                    points: 0,
                                    week,
                                })
                                .add(t);
                        }
                        None => out.without[k] += 1,
                    }
                }
            }
        }
    }
    out.mixed = kinds[0] && kinds[1];
    Ok(out)
}

/// GPS − UTC, s, from each date on (Unix seconds of the UTC date; IERS
/// Bulletin C): 13 s from 1999-01-01 to 18 s from 2017-01-01 (none since).
const LEAP_SECONDS: [(f64, f64); 6] = [
    (915_148_800.0, 13.0),
    (1_136_073_600.0, 14.0),
    (1_230_768_000.0, 15.0),
    (1_341_100_800.0, 16.0),
    (1_435_708_800.0, 17.0),
    (1_483_228_800.0, 18.0),
];

/// The GPS epoch, 1980-01-06 00:00:00 UTC, in Unix seconds.
const GPS_EPOCH: f64 = 315_964_800.0;

/// The UTC time of adjusted standard GPS time `t` (s; GPS seconds since
/// the epoch minus 10⁹), in Unix seconds — the leap seconds since the
/// epoch taken off (before 1999 the 13 s of 1999: a scan's time to the
/// minute is what is shown).
pub fn unix_seconds(t: f64) -> f64 {
    let gps = GPS_EPOCH + t + 1e9;
    let leap = LEAP_SECONDS
        .iter()
        .rev()
        .find(|(from, leap)| gps - leap >= *from)
        .map_or(13.0, |(_, l)| *l);
    gps - leap
}

/// GPS week time `t` (s since Sunday 00:00:00 of its week) as the day of
/// the week (0 Sunday … 6 Saturday) and the time of day in seconds.
pub fn week_day_time(t: f64) -> (u32, f64) {
    let t = t.rem_euclid(7.0 * 86_400.0);
    ((t / 86_400.0).floor() as u32, t.rem_euclid(86_400.0))
}

/// The files of `tiles` that exist, in order.
pub fn existing(tiles: &[PathBuf]) -> Vec<PathBuf> {
    tiles
        .iter()
        .filter(|p| Path::new(p).is_file())
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An INVENTED cloud (not from any survey): points over two areas,
    /// the first scanned at 10:41–10:43 UTC on 2026-05-12 (adjusted
    /// standard GPS time), the second with no point; a file without time
    /// stamps over the first counts its points as without.
    #[test]
    fn the_time_of_a_scan_per_area() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-lidar-scan-time-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 2026-05-12 10:41:00 UTC as adjusted standard GPS time.
        let utc0 = 1_778_582_460.0;
        let t0 = utc0 + 18.0 - GPS_EPOCH - 1e9;
        let write = |name: &str, format: u8, standard: bool, points: &[(f64, f64, f64)]| {
            let mut b = las::Builder::from((1, 4));
            b.point_format = las::point::Format::new(format).unwrap();
            if standard {
                b.gps_time_type = las::GpsTimeType::Standard;
            }
            let path = dir.join(name);
            let mut w = las::Writer::from_path(&path, b.into_header().unwrap()).unwrap();
            for &(x, y, t) in points {
                w.write_point(las::Point {
                    x,
                    y,
                    z: 20.0,
                    classification: las::point::Classification::new(14).unwrap(),
                    gps_time: (format == 1).then_some(t),
                    ..Default::default()
                })
                .unwrap();
            }
            w.close().unwrap();
            path
        };
        let timed = write(
            "timed.las",
            1,
            true,
            &[
                (5.0, 5.0, t0),
                (6.0, 5.0, t0 + 120.0),
                (500.0, 500.0, t0 + 9e5),
            ],
        );
        let plain = write("plain.las", 0, false, &[(5.0, 6.0, 0.0)]);
        let areas = [[0.0, 0.0, 10.0, 10.0], [50.0, 50.0, 60.0, 60.0]];
        let budget = Budget::new();
        let gone = dir.join("gone.las");
        let r = scan_times(&[timed, plain, gone.clone()], &areas, Some(&[14]), &budget).unwrap();
        let a = r.areas[0].unwrap();
        assert_eq!((a.points, a.week), (2, false));
        assert!((unix_seconds(a.first) - utc0).abs() < 1e-3);
        assert!((unix_seconds(a.last) - utc0 - 120.0).abs() < 1e-3);
        assert_eq!(r.areas[1], None);
        assert_eq!(r.without, vec![1, 0]);
        assert_eq!(r.unread.len(), 1);
        assert_eq!(r.unread[0].0, gone);
        assert!(!r.mixed);
        // Another class only: nothing.
        let none = scan_times(
            &existing(&[dir.join("timed.las")]),
            &areas,
            Some(&[2]),
            &budget,
        )
        .unwrap();
        assert_eq!(none.areas, vec![None, None]);
        // Week time: Tuesday 10:41.
        assert_eq!(week_day_time(2.0 * 86_400.0 + 38_460.0), (2, 38_460.0));
        // The leap seconds by date.
        assert!(
            (unix_seconds(1_483_228_800.0 + 18.0 - GPS_EPOCH - 1e9) - 1_483_228_800.0).abs() < 1e-6
        );
        assert!(
            (unix_seconds(1_450_000_000.0 + 17.0 - GPS_EPOCH - 1e9) - 1_450_000_000.0).abs() < 1e-6
        );
        assert!(
            (unix_seconds(1_400_000_000.0 + 16.0 - GPS_EPOCH - 1e9) - 1_400_000_000.0).abs() < 1e-6
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
