// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The stations shown along an alignment (roadmap O35): its **start
//! station** and its **station equations** (breaks in the stationing).
//!
//! Every calculation, and every station kept in a file (a span point at a
//! station, a structure group's station bounds), works on the distance
//! along the alignment from its first point, in plan — as before. What is
//! shown and typed is the station: that distance plus the start station,
//! changed at each station equation. [`Stationing::shown`] turns a
//! distance into the station shown, [`Stationing::typed`] a station typed
//! back into the distance; with neither a start station nor an equation
//! both are the distance itself.
//!
//! A station equation says that the station `back` (reached along the
//! alignment) is, from there on, the station `ahead`: a gap when `ahead`
//! is larger, an overlap (stations met twice) when smaller.

use serde::{Deserialize, Serialize};

/// A break in an alignment's stationing: where the station shown reaches
/// `back`, it goes on from `ahead` (line file version 25).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StationEquation {
    /// The station on the back side (as shown before the break), m.
    pub back: f64,
    /// The station on the ahead side (as shown after it), m.
    pub ahead: f64,
}

/// How the stations of an alignment are shown: its start station and its
/// station equations ([`crate::Alignment::start_station`],
/// [`crate::Alignment::station_equations`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stationing {
    /// The station of the alignment's first point, m.
    pub start: f64,
    /// Its breaks, in order along it.
    pub equations: Vec<StationEquation>,
}

/// A stretch of an alignment with one offset: from the distance `from`
/// along it, a station shown is the distance plus `offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationRegion {
    /// Where it starts: the distance along the alignment, m.
    pub from: f64,
    /// Where it ends (the next region's start; the last: infinite), m.
    pub to: f64,
    /// Station shown = distance + offset, m.
    pub offset: f64,
}

impl Stationing {
    /// Stations shown as the distances themselves (no start station, no
    /// equation).
    pub fn is_plain(&self) -> bool {
        self.start == 0.0 && self.equations.is_empty()
    }

    /// The stretches of one offset each, in order: the first from
    /// −infinity (before the first point the start station's offset
    /// goes on), the last to +infinity. An equation that comes before the
    /// one in front of it ([`Self::check`] refuses it) is left out.
    pub fn regions(&self) -> Vec<StationRegion> {
        let mut out = vec![StationRegion {
            from: f64::NEG_INFINITY,
            to: f64::INFINITY,
            offset: self.start,
        }];
        for e in &self.equations {
            let last = *out.last().expect("one region");
            let at = e.back - last.offset;
            // (Not after the one before, or not a number: left out.)
            if !at.is_finite() || !e.ahead.is_finite() || at <= last.from {
                continue;
            }
            out.last_mut().expect("one region").to = at;
            out.push(StationRegion {
                from: at,
                to: f64::INFINITY,
                offset: e.ahead - at,
            });
        }
        out
    }

    /// The station shown at `distance` along the alignment, m. At an
    /// equation itself: the station ahead.
    pub fn shown(&self, distance: f64) -> f64 {
        if self.equations.is_empty() {
            return distance + self.start;
        }
        let regions = self.regions();
        let r = regions
            .iter()
            .rev()
            .find(|r| distance >= r.from)
            .unwrap_or(&regions[0]);
        distance + r.offset
    }

    /// The distance along the alignment of the station `station` typed:
    /// in the first stretch that shows it (an overlap shows some stations
    /// twice: the first along the alignment). Refused, saying why, in a
    /// gap of an equation (no place has that station).
    pub fn typed(&self, station: f64) -> Result<f64, String> {
        if self.equations.is_empty() {
            return Ok(station - self.start);
        }
        let regions = self.regions();
        for r in &regions {
            let d = station - r.offset;
            if d < r.to || r.to == f64::INFINITY {
                if d >= r.from {
                    return Ok(d);
                }
                break;
            }
        }
        Err(format!(
            "station {station} is in a gap of the station equations: no place has it"
        ))
    }

    /// Refused, saying which, when a value is not a finite number or an
    /// equation's back station does not come after the one before it
    /// along the alignment (after the start for the first).
    pub fn check(&self) -> Result<(), String> {
        if !self.start.is_finite() {
            return Err("the start station is not a number".into());
        }
        let mut from = 0.0;
        let mut offset = self.start;
        for (k, e) in self.equations.iter().enumerate() {
            if !e.back.is_finite() || !e.ahead.is_finite() {
                return Err(format!("station equation {}: not a number", k + 1));
            }
            let at = e.back - offset;
            if at <= from {
                return Err(format!(
                    "station equation {} ({} = {}): its back station must come after {}",
                    k + 1,
                    e.back,
                    e.ahead,
                    if k == 0 {
                        format!("the start station {}", self.start)
                    } else {
                        format!("the equation before ({})", from + offset)
                    }
                ));
            }
            from = at;
            offset = e.ahead - at;
        }
        Ok(())
    }

    /// The station equations in words: `1250 = 1300; 2000 = 1900` (back
    /// = ahead, `;` between; empty: none). Read back by
    /// [`parse_station_equations`].
    pub fn equations_text(&self) -> String {
        equations_text(&self.equations)
    }
}

impl crate::Line {
    /// How the stations of alignment `id` are shown (none such: as the
    /// distances themselves).
    pub fn stationing_of(&self, id: &str) -> Stationing {
        self.alignment_by_id(id)
            .map(crate::Alignment::stationing)
            .unwrap_or_default()
    }

    /// How the stations of the span between structures `a` and `b` are
    /// shown: those of the alignment [`crate::Line::span_stations`]
    /// measures it on (none holds both: as the distances themselves).
    pub fn span_stationing(&self, a: &str, b: &str) -> Stationing {
        self.views()
            .iter()
            .find(|v| v.structures.iter().any(|s| s == a) && v.structures.iter().any(|s| s == b))
            .map(|v| v.stationing.clone())
            .unwrap_or_default()
    }
}

/// [`Stationing::equations_text`] of `equations`.
pub fn equations_text(equations: &[StationEquation]) -> String {
    equations
        .iter()
        .map(|e| format!("{} = {}", e.back, e.ahead))
        .collect::<Vec<_>>()
        .join("; ")
}

/// A station in words: metres (`1250.5`) or kilometres and metres
/// (`1+250.5`).
pub fn parse_station(text: &str) -> Option<f64> {
    let t = text.trim();
    let s = match t.split_once('+') {
        Some((km, m)) if !km.trim().is_empty() => {
            km.trim().parse::<f64>().ok()? * 1000.0 + m.trim().parse::<f64>().ok()?
        }
        _ => t.parse().ok()?,
    };
    s.is_finite().then_some(s)
}

/// Station equations as written in words ([`equations_text`]): `back =
/// ahead` pairs separated by `;`, each station in metres or `km+m`;
/// empty: none. A pair that does not read is refused, saying which.
pub fn parse_station_equations(text: &str) -> Result<Vec<StationEquation>, String> {
    let mut out = Vec::new();
    for (k, part) in text.split(';').enumerate() {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (back, ahead) = part
            .split_once('=')
            .and_then(|(b, a)| Some((parse_station(b)?, parse_station(a)?)))
            .ok_or_else(|| {
                format!(
                    "station equation {} \"{part}\": write back = ahead, e.g. 1250 = 1300",
                    k + 1
                )
            })?;
        out.push(StationEquation { back, ahead });
    }
    Ok(out)
}

/// The distance `x` along an alignment of length `length` measured from
/// its other end: `length − x`. A distance given to the micrometre (every
/// one typed) gives one to the micrometre, so that doing it twice gives
/// `x` back exactly (an alignment reversed twice is the same file, byte for
/// byte); another (worked out to the last bit) is mirrored as it is.
pub(crate) fn mirrored(length: f64, x: f64) -> f64 {
    let micro = |v: f64| (v * 1e6).round() / 1e6;
    if micro(x) == x {
        micro(length - x)
    } else {
        length - x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(back: f64, ahead: f64) -> StationEquation {
        StationEquation { back, ahead }
    }

    #[test]
    fn a_start_station_shifts_every_station() {
        let s = Stationing {
            start: 12_000.0,
            equations: Vec::new(),
        };
        assert_eq!(s.shown(0.0), 12_000.0);
        assert_eq!(s.shown(250.5), 12_250.5);
        assert_eq!(s.typed(12_250.5), Ok(250.5));
        assert!(Stationing::default().is_plain());
        assert_eq!(Stationing::default().shown(7.0), 7.0);
    }

    #[test]
    fn equations_make_gaps_and_overlaps() {
        // From 0: at shown 1000 it goes on from 1100 (a gap of 100), at
        // shown 1500 (distance 1400) back to 1450 (an overlap of 50).
        let s = Stationing {
            start: 0.0,
            equations: vec![eq(1000.0, 1100.0), eq(1500.0, 1450.0)],
        };
        assert_eq!(s.check(), Ok(()));
        assert_eq!(s.shown(999.0), 999.0);
        assert_eq!(s.shown(1000.0), 1100.0);
        assert_eq!(s.shown(1399.0), 1499.0);
        assert_eq!(s.shown(1400.0), 1450.0);
        assert_eq!(s.shown(1500.0), 1550.0);
        assert_eq!(s.typed(500.0), Ok(500.0));
        assert!(s.typed(1050.0).unwrap_err().contains("gap"));
        assert_eq!(s.typed(1200.0), Ok(1100.0));
        // In the overlap: the first place along the alignment.
        assert_eq!(s.typed(1460.0), Ok(1360.0));
        assert_eq!(s.typed(1520.0), Ok(1470.0));
        for d in [0.0, 300.0, 999.9, 1000.0, 1250.0, 1400.0, 2000.0] {
            let back = s.typed(s.shown(d)).unwrap();
            assert!(back <= d + 1e-9, "{d}: {back}");
        }
    }

    /// Written only when given, at version 25; read back the same; a line
    /// without keeps its version and its text.
    #[test]
    fn a_start_station_is_written_at_version_25_only_when_given() {
        let line = crate::tests::example();
        let plain = line.to_json();
        assert!(!plain.contains("start_station") && !plain.contains("\"version\": 25"));
        let mut given = line.clone();
        given.alignments[0].start_station = 1500.0;
        given.alignments[0].station_equations = vec![eq(1600.0, 1700.0)];
        let text = given.to_json();
        assert!(text.contains("\"version\": 25"), "{text}");
        assert!(text.contains("\"start_station\": 1500.0"));
        let back = crate::Line::from_json(&text).unwrap();
        assert_eq!(
            back.alignments[0].stationing(),
            given.alignments[0].stationing()
        );
        assert_eq!(back.to_json(), text);
        let views = back.alignment_views();
        assert_eq!(views[0].stationing.shown(0.0), 1500.0);
        // An equation out of order is refused when the line is checked.
        given.alignments[0].station_equations = vec![eq(1400.0, 1700.0)];
        assert!(
            given
                .validate()
                .unwrap_err()
                .to_string()
                .contains("start station")
        );
    }

    #[test]
    fn equations_out_of_order_are_refused() {
        let s = Stationing {
            start: 500.0,
            equations: vec![eq(400.0, 1000.0)],
        };
        assert!(s.check().unwrap_err().contains("start station 500"));
        let s = Stationing {
            start: 0.0,
            equations: vec![eq(1000.0, 2000.0), eq(1500.0, 3000.0)],
        };
        assert!(s.check().unwrap_err().contains("equation 2"));
    }

    #[test]
    fn equations_read_and_write_as_words() {
        let e = parse_station_equations("1+250 = 1300; 2000=1+900.5;").unwrap();
        assert_eq!(e, vec![eq(1250.0, 1300.0), eq(2000.0, 1900.5)]);
        assert_eq!(equations_text(&e), "1250 = 1300; 2000 = 1900.5");
        assert_eq!(parse_station_equations(" ").unwrap(), Vec::new());
        assert!(
            parse_station_equations("1250 1300")
                .unwrap_err()
                .contains("equation 1")
        );
    }

    #[test]
    fn mirroring_twice_gives_the_value_back() {
        for (l, x) in [
            (1_234.567_891, 100.1),
            (987.654_321, 0.3),
            (3.0, 0.1),
            (10_000.123, 9_999.9),
        ] {
            let y = mirrored(l, x);
            assert!((y - (l - x)).abs() <= 5e-7);
            assert_eq!(mirrored(l, y), x, "{l} {x}");
        }
    }
}
