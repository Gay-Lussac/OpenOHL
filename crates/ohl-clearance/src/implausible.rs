// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Solutions that are no real wire: [`ohl_loads::implausible`], which the loads
//! need too (2026-12-29), and how the checks here say them.

pub use ohl_loads::implausible::{
    ROOM, Strung, jumper, real_alone, real_jumper, real_section, real_sections, section,
};

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::budget::Budget;
    use ohl_core::units::Temperature;
    use ohl_line::{Line, Stringing};
    use ohl_weather::WeatherCase;

    /// The example's sections are real wires in every case of its file; the
    /// first, cut to its one span T3–T4 (over several the solve itself gives
    /// up) and strung with 1 N, is none: said in the wind positions, as in the
    /// zones' states, by its name, and the others stay as they are.
    #[test]
    fn a_section_strung_with_one_newton_is_not_solved() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let ex = root.join("examples/synthetic-line");
        let line = Line::load(&ex.join("synthetic-line.ohl.json")).unwrap();
        let cases = ohl_weather::WeatherCases::load(&ex.join("weather-cases.ohlwc")).unwrap();
        for c in &cases.cases {
            let solved = ohl_line::solve::solve_line(&line, &library, c);
            for r in real_sections(&line, &library, c, solved) {
                assert!(r.is_ok(), "{}: {r:?}", c.name);
            }
        }
        let mut bad = line.clone();
        let Stringing::Tension {
            horizontal_tension, ..
        } = &mut bad.sections[0].stringing
        else {
            panic!("strung otherwise");
        };
        *horizontal_tension = 1.0;
        bad.sections[0].points = line.sections[0].points[2..4].to_vec();
        bad.sections[0].span_points.clear();
        let id = bad.sections[0].id.clone();
        let still = [WeatherCase::still("still", Temperature::from_celsius(10.0))];
        let limit = std::time::Duration::from_secs(20);
        let budget = Budget::new().time_limit(limit);
        let of = |line: &Line| {
            let options = Default::default();
            crate::positions::solve_positions(line, &library, &still, options, &budget).unwrap()
        };
        let (as_is, with) = (of(&line), of(&bad));
        let marked = format!("{}: case \"still\"", crate::not_checked::MARK);
        let named = format!("section {id} not solved: no usable solution");
        let said = |n: &&String| n.starts_with(&marked) && n.contains(&named);
        assert_eq!(
            with.notes.iter().filter(said).count(),
            1,
            "{:?}",
            with.notes
        );
        assert!(with.spans.iter().all(|s| s.wire.section != id));
        assert!(with.plan_spread(&bad) <= as_is.plan_spread(&line));
        let others = as_is.spans.iter().filter(|s| s.wire.section != id).count();
        assert!(others > 0 && with.spans.len() == others);

        let states = crate::zone::wind_states(&still, |_| true, &Default::default());
        let done = std::sync::atomic::AtomicUsize::new(0);
        let solved =
            crate::zone::solve_states(&bad, &library, &states, &[], true, &budget, &done).unwrap();
        assert!(
            (solved.failed.iter()).any(|f| f.starts_with(&id) && f.contains("no usable solution")),
            "{:?}",
            solved.failed
        );
        assert!((solved.shapes.iter().flatten()).all(|s| s.section != id));

        // At the pressures between the band's too, where jumpers are solved.
        let j = line.jumpers[0].id.clone();
        let part = crate::jumper_swaps::jumpers_part(&bad, std::slice::from_ref(&j));
        assert!(part.sections.iter().any(|s| s.id == id), "beside it");
        let wanted = [(ohl_weather::WindSide::Left, 0.0, vec![j])];
        let at = |_, _| still[0].clone();
        let bad_drawn = crate::pass::Pass::drawn(&bad);
        let swaps =
            crate::jumper_swaps::solve_swaps(&bad_drawn, &library, &wanted, 0.0, at, &budget)
                .unwrap();
        assert!(
            swaps[0].failed.iter().any(|f| f.starts_with(&named)),
            "{:?}",
            swaps[0].failed
        );
    }
}
