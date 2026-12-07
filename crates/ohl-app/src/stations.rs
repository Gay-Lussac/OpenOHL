// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Stations shown and typed in the desktop app's windows (roadmap O35): an
//! alignment's start station and station equations
//! ([`ohl_line::Stationing`]) in every place that shows or takes a station
//! — the Cross-section window, the measuring tools, the Span objects
//! table, the station bounds of the structure groups. What is kept (in the
//! line, in a cut) stays the distance from the alignment's first point.

use eframe::egui;
use ohl_line::Stationing;

/// The station shown at `distance` along an alignment, as `km+m`.
pub fn text(st: &Stationing, distance: f64) -> String {
    ohl_drawing::format_station(st.shown(distance))
}

/// The distance along an alignment of length `length` of the station
/// `station` typed: refused, saying why, in a gap of its station equations
/// (no place has it); in an overlap, its first place along the alignment;
/// kept within the alignment (0 to `length`).
pub fn typed(st: &Stationing, station: f64, length: f64) -> Result<f64, String> {
    st.typed(station).map(|d| d.clamp(0.0, length.max(0.0)))
}

/// The distance of the station `station` reached by dragging: in a gap of
/// the equations, the gap's end (the first place after it), so that a
/// drag goes across it; kept within the alignment (0 to `length`).
pub fn dragged(st: &Stationing, station: f64, length: f64) -> f64 {
    let d = st.typed(station).unwrap_or_else(|_| {
        st.regions()
            .into_iter()
            .find(|r| station - r.offset < r.from)
            .map_or(station - st.start, |r| r.from)
    });
    d.clamp(0.0, length.max(0.0))
}

/// How the stations of span `span` of a section with points `points` are
/// shown: those of the alignment the span is measured on
/// ([`ohl_line::Line::span_stationing`]; none: as the distances).
pub fn of_span(
    line: &ohl_line::Line,
    points: &[ohl_line::SectionPoint],
    span: usize,
) -> Stationing {
    points
        .get(span..=span + 1)
        .map(|w| line.span_stationing(&w[0].structure, &w[1].structure))
        .unwrap_or_default()
}

/// A place on a span in words ([`ohl_line::SpanPlace::text`]), a station
/// as shown along the span's alignment (stationing `st`, [`of_span`]).
pub fn place_text(st: &Stationing, at: &ohl_line::SpanPlace) -> String {
    match at.station() {
        // (To the micrometre: no last-bit noise of the sum.)
        Some(d) => format!("st. {} m", (st.shown(d) * 1e6).round() / 1e6),
        None => at.text(),
    }
}

/// A place on a span typed ([`place_text`]): a station shown, as the
/// distance along the span's alignment kept in the line; refused in a gap
/// of the station equations.
pub fn place_typed(
    st: &Stationing,
    at: ohl_line::SpanPlace,
) -> Result<ohl_line::SpanPlace, String> {
    match at.station() {
        Some(shown) => st.typed(shown).map(ohl_line::SpanPlace::at_station),
        None => Ok(at),
    }
}

/// A field showing the station at `distance` (m from the alignment's first
/// point, what is kept) and taking a station shown: dragged, across a gap
/// to its end ([`dragged`]); typed, refused in a gap with `error` saying
/// so ([`typed`]), `distance` then unchanged.
pub fn field(
    ui: &mut egui::Ui,
    distance: &mut f64,
    st: &Stationing,
    length: f64,
    error: &mut Option<String>,
) -> egui::Response {
    let mut shown = st.shown(*distance);
    let r = crate::style::field(
        ui,
        egui::DragValue::new(&mut shown)
            .speed(1.0)
            .max_decimals(2)
            .suffix(" m"),
    );
    if r.changed() {
        if r.dragged() {
            *distance = dragged(st, shown, length);
            *error = None;
        } else {
            match typed(st, shown, length) {
                Ok(d) => {
                    *distance = d;
                    *error = None;
                }
                Err(e) => *error = Some(e),
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_line::StationEquation;

    /// From 12 000, a gap at 12 500 (to 12 600) and an overlap at 13 400
    /// (back to 13 350).
    fn stationing() -> Stationing {
        Stationing {
            start: 12_000.0,
            equations: vec![
                StationEquation {
                    back: 12_500.0,
                    ahead: 12_600.0,
                },
                StationEquation {
                    back: 13_400.0,
                    ahead: 13_350.0,
                },
            ],
        }
    }

    #[test]
    fn a_station_typed_is_the_distance_and_one_in_a_gap_is_refused() {
        let st = stationing();
        assert_eq!(typed(&st, 12_250.0, 2000.0), Ok(250.0));
        assert_eq!(typed(&st, 12_600.0, 2000.0), Ok(500.0));
        let e = typed(&st, 12_550.0, 2000.0).unwrap_err();
        assert!(e.contains("gap"), "{e}");
        // In the overlap: the first place along the alignment.
        assert_eq!(typed(&st, 13_375.0, 2000.0), Ok(1275.0));
        // Kept within the alignment.
        assert_eq!(typed(&st, 11_000.0, 2000.0), Ok(0.0));
        assert_eq!(typed(&st, 20_000.0, 2000.0), Ok(2000.0));
        assert_eq!(text(&st, 250.0), "12+250.0");
        assert_eq!(text(&st, 500.0), "12+600.0");
    }

    #[test]
    fn a_drag_goes_across_a_gap() {
        let st = stationing();
        assert_eq!(dragged(&st, 12_550.0, 2000.0), 500.0);
        assert_eq!(dragged(&st, 12_450.0, 2000.0), 450.0);
        assert_eq!(dragged(&st, 12_650.0, 2000.0), 550.0);
        // Plain stations: the distance itself.
        let plain = Stationing::default();
        assert_eq!(dragged(&plain, 123.0, 2000.0), 123.0);
        assert_eq!(typed(&plain, 123.0, 2000.0), Ok(123.0));
    }
}
