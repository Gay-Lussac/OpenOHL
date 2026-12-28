// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the solve of the wires leaves out, in the words of **the electric
//! and the magnetic field** ([`of_field`], 2026-12-25): below the wires the
//! field is the larger the lower they hang, and beside the line the further
//! the wind blows them out. Each note says what is left out, why the field
//! can then be larger than shown and what makes it safe; one that does not
//! apply to the weather case (a local ice factor in a case without ice) is
//! not said.

use std::collections::HashSet;

use ohl_line::condition::Condition;
use ohl_line::solve::SectionShape;
use ohl_line::{Line, Section};
use ohl_loads::jumper_notes::{Computed, wire_note};
use ohl_weather::WeatherCase;

use super::{
    Creepless, LOW_ICE_PREFIX, LOW_WIND_PREFIX, NAMED, NO_WEIGHT_PREFIX, NO_WIND_AREA_PREFIX,
    Valueless, low_spans, named, of_shapes, on_several_sets, past_knee,
};
use crate::calculation::Calc;

/// Where a field is computed: what a lower wire does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldAt {
    /// The electric or the magnetic field around the line.
    Around,
    /// The electric field at the surface of the wires (the conductor surface
    /// gradient): the wind blowing them out does not matter to it.
    Wires,
}

impl FieldAt {
    /// What lower wires mean, after "the wires can hang lower".
    fn when_lower(self) -> &'static str {
        match self {
            Self::Around => {
                "the field at the ground and at the other places below the wires can be larger \
                 than shown"
            }
            Self::Wires => "the gradient at the wires can be a little larger than shown",
        }
    }
}

/// What a field computed from `line` (as it was solved) leaves out of the
/// solve of its wires, each once. `shapes`: its solved sections; `solved`:
/// the weather case and the calculation a section was solved in (none: its
/// own); `every_set`: the largest over the parameter sets of the routes is
/// kept. (A wire that is missing from the field is not said here.)
pub fn of_field<'a>(
    line: &Line,
    library: &ohl_cables::Library,
    shapes: &[SectionShape],
    solved: &dyn Fn(&Section) -> (&'a WeatherCase, Calc),
    at: FieldAt,
    every_set: bool,
) -> Vec<String> {
    let lower = at.when_lower();
    let around = at == FieldAt::Around;
    let mut out = vec![rigid(line, lower)];
    let past = less_sag(line, library, shapes);
    if !past.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} computed with a bimetallic model (a compression \
             limit, a bird cage or a gap type) whose hot sag is not the largest. Left out: outer \
             strands that go on taking compression, with which the wires hang lower; {lower}. \
             Safe: the default model, compression without limit (Criteria › Bimetallic conductor \
             model, or the wire type's own)",
            named(&past)
        ));
    }
    out.extend(low_factors(line, solved, at));
    // The strings without a value: those that change where the wires hang (not
    // those no wire hangs on).
    let without = Valueless::of(line);
    // The structures of the sections solved with wind.
    let windy: HashSet<&str> = if around && !(without.wind.is_empty() && without.weight.is_empty())
    {
        line.sections
            .iter()
            .filter(|s| has_wind(solved(s).0))
            .flat_map(|s| s.points.iter().map(|p| p.structure.as_str()))
            .collect()
    } else {
        HashSet::new()
    };
    let heavy: Vec<&str> = (without.weight.iter())
        .filter(|s| s.wire && (s.tension || windy.contains(s.structure.as_str())))
        .map(|s| s.name.as_str())
        .collect();
    if !heavy.is_empty() {
        out.push(format!(
            "{NO_WEIGHT_PREFIX}: the string(s) {} have no weight and are computed as weighing \
             nothing. Left out: their own weight, under which a tension string droops and a \
             suspension string swings less in the wind, so that the wires hang lower; {lower}. \
             Safe: the weight of the data sheet, at the string or in its insulator assembly",
            named(&heavy)
        ));
    }
    let light: Vec<&str> = (without.wind.iter())
        .filter(|s| s.wire && !s.tension && windy.contains(s.structure.as_str()))
        .map(|s| s.name.as_str())
        .collect();
    if !light.is_empty() {
        out.push(format!(
            "{NO_WIND_AREA_PREFIX}: the suspension string(s) {} have no wind area and are \
             computed as standing out of the wind. Left out: the wind on them, which swings them \
             further; beside the line, on the side the wind blows to, the field can be larger \
             than shown. Safe: the wind area of the string (its length by its width, where the \
             data sheet gives none), at the string or in its insulator assembly",
            named(&light)
        ));
    }
    out.extend(before_creep(line, library, solved, lower));
    let taken: HashSet<&str> = shapes.iter().map(|s| s.section.as_str()).collect();
    let on = |id: &str, _: &str| taken.is_empty() || taken.contains(id);
    let result = match at {
        FieldAt::Around => Computed::Field,
        FieldAt::Wires => Computed::Gradient,
    };
    out.extend(wire_note(line, result, &on));
    let several = if every_set {
        Vec::new()
    } else {
        on_several_sets(line, &|_| true)
    };
    if !several.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} are on routes of different parameters (Criteria \
             › Parameters per route) and computed here under the first route's only. Left out: \
             the others', under which the wires can hang lower; {lower}. Safe: the field windows \
             of OHL-Design, which keep the larger of the routes' values",
            named(&several)
        ));
    }
    // (Of the shapes one state, whatever cases the sections are solved in:
    // the engines say the lifted strings in the same words, once.)
    out.extend(ohl_line::solve::lifted_notes([("", shapes)]));
    out.extend(
        of_shapes(shapes)
            .into_iter()
            .map(|n| format!("{n}. Where the wires hang lower, {lower}")),
    );
    out
}

/// The structures rigid in the solve, at every calculation level.
fn rigid(line: &Line, lower: &str) -> String {
    let level = if line.solver.structures.is_default() {
        String::new()
    } else {
        format!(
            " (the line asks for {}; the fields do not take it)",
            line.solver.structures.describe()
        )
    };
    format!(
        "NOT ON THE SAFE SIDE: the structures rigid in the wire solve{level}. Left out: a \
         structure giving under the wires' pull, which lets them hang lower; {lower}. Safe: a \
         margin on the limit"
    )
}

/// The sections computed with a bimetallic model whose hot sag is not the
/// largest: those past the knee point, and those of a gap type (past it by
/// its nature, its sections do not say it of their spans).
fn less_sag<'a>(
    line: &'a Line,
    library: &ohl_cables::Library,
    shapes: &'a [SectionShape],
) -> Vec<&'a str> {
    let mut out = past_knee(shapes, "the sag");
    let wires = line.route_wires();
    for (s, each) in line.sections.iter().zip(&wires.section_each) {
        let gap = each
            .iter()
            .filter_map(|w| library.get(w))
            .any(|c| line.bimetallic.apply(c).is_gap());
        if gap && !out.contains(&s.id.as_str()) {
            out.push(&s.id);
        }
    }
    out
}

/// A local wind or ice factor below 1 in a case that has wind or ice.
fn low_factors<'a>(
    line: &Line,
    solved: &dyn Fn(&Section) -> (&'a WeatherCase, Calc),
    at: FieldAt,
) -> Vec<String> {
    let wind = low_spans(
        line,
        |s| {
            if at == FieldAt::Around && has_wind(solved(s).0) {
                &s.wind_factors
            } else {
                &[]
            }
        },
        NAMED,
    )
    .map(|spans| {
        format!(
            "{LOW_WIND_PREFIX}: a local wind factor below 1 on {spans}. Left out: the case's full \
             wind there, which blows the wires further out; beside the line, on the side the wind \
             blows to, the field can be larger than shown if the shelter is not there for every \
             wind direction and season, or is lost (trees felled, buildings removed). Safe where \
             a wind study of the site or the design code's terrain factor gives the factor"
        )
    });
    let ice = low_spans(
        line,
        |s| {
            if solved(s).0.has_ice() {
                &s.ice_factors
            } else {
                &[]
            }
        },
        NAMED,
    )
    .map(|spans| {
        format!(
            "{LOW_ICE_PREFIX}: a local ice factor below 1 on {spans}. Left out: the case's full \
             ice there, under which the wires hang lower; {} if the site can ice as much as the \
             case. Safe where a study of the site gives the factor and the design code allows it",
            at.when_lower()
        )
    });
    wind.into_iter().chain(ice).collect()
}

/// Wires before their creep, or without creep data.
fn before_creep<'a>(
    line: &Line,
    library: &ohl_cables::Library,
    solved: &dyn Fn(&Section) -> (&'a WeatherCase, Calc),
    lower: &str,
) -> Vec<String> {
    let Creepless {
        initial,
        none,
        types,
    } = Creepless::of(line, library, |s| -> Vec<Condition> {
        vec![solved(s).1.unwrap_or(s.calculation).condition]
    });
    let mut out = Vec::new();
    if !initial.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} computed in the initial condition, before creep. \
             Left out: the years, in which the wires stretch and hang lower; {lower}. Safe: the \
             calculation Max Sag or Creep, with a wire type that gives its creep",
            named(&initial)
        ));
    }
    if !none.is_empty() {
        out.push(format!(
            "NOT ON THE SAFE SIDE: section(s) {} computed after creep, but wire type {} gives no \
             creep data for its model: the same as before creep. Left out: the creep, with which \
             the wires hang lower; {lower}. Safe: the maker's creep data in the wire library",
            named(&none),
            named(&types)
        ));
    }
    out
}

fn has_wind(case: &WeatherCase) -> bool {
    case.wind_pressure.si() > 0.0
}

#[cfg(test)]
mod tests {
    use super::super::tests::{library, line};
    use super::*;
    use ohl_core::units::{ForcePerLength, Stress, Temperature};
    use ohl_line::SpanWind;
    use ohl_line::condition::Calculation;

    fn case(wind: f64, ice: f64) -> WeatherCase {
        let mut c = WeatherCase::still("invented", Temperature::from_celsius(40.0));
        c.wind_pressure = Stress::from_si(wind);
        c.ice_load = (ice > 0.0).then(|| ForcePerLength::from_si(ice));
        c
    }

    /// The notes of `line` in `case`, computed after creep.
    fn notes(line: &Line, case: &WeatherCase, at: FieldAt) -> Vec<String> {
        let calc = Some(Calculation::CREEP_FE);
        of_field(line, &library(), &[], &|_| (case, calc), at, false)
    }

    /// `n` says what is left out, why the field can be larger and what makes
    /// it safe.
    fn whole(n: &str) {
        assert!(n.contains("NOT ON THE SAFE SIDE"), "{n}");
        assert!(n.contains("Left out: ") && n.contains("Safe"), "{n}");
        assert!(n.contains("larger than shown"), "{n}");
        assert!(!n.contains("clearance"), "a clearance's words: {n}");
    }

    /// The rigid structures always; the wires before creep by the case's
    /// calculation, else the section's own.
    #[test]
    fn a_field_says_the_structures_rigid_and_the_creep() {
        let (line, still) = (line(), case(0.0, 0.0));
        let after = notes(&line, &still, FieldAt::Around);
        assert_eq!(after.len(), 2, "{after:?}");
        assert!(after[0].contains("structures rigid"), "{after:?}");
        // (The library's wire gives no creep data.)
        assert!(after[1].contains("gives no creep data"), "{after:?}");
        let own = of_field(
            &line,
            &library(),
            &[],
            &|_| (&still, None),
            FieldAt::Around,
            false,
        );
        assert_eq!(own.len(), 2, "{own:?}");
        assert!(own[1].contains("before creep") && own[1].contains("section(s) S "));
        own.iter().for_each(|n| whole(n));
        let wires = notes(&line, &still, FieldAt::Wires);
        assert!(wires[0].contains("the gradient at the wires"), "{wires:?}");
    }

    /// A local factor below 1 only in a case that has the wind or the ice it
    /// lowers; the wind not for the gradient at the wires.
    #[test]
    fn a_field_says_a_low_factor_where_the_case_has_it() {
        let mut line = line();
        let half = vec![SpanWind {
            span: 1,
            factor: 0.5,
        }];
        line.sections[0].wind_factors = half.clone();
        line.sections[0].ice_factors = half;
        let said = |wind, ice, at| -> Vec<bool> {
            let n = notes(&line, &case(wind, ice), at);
            n.iter().for_each(|n| whole(n));
            [LOW_WIND_PREFIX, LOW_ICE_PREFIX]
                .iter()
                .map(|p| {
                    n.iter()
                        .any(|n| n.starts_with(p) && n.contains("S span 2 × 0.5"))
                })
                .collect()
        };
        assert_eq!(said(0.0, 0.0, FieldAt::Around), [false, false]);
        assert_eq!(said(300.0, 0.0, FieldAt::Around), [true, false]);
        assert_eq!(said(0.0, 10.0, FieldAt::Around), [false, true]);
        assert_eq!(said(300.0, 10.0, FieldAt::Wires), [false, true]);
    }

    /// A tension string without a weight (the wire hangs lower); in a case
    /// with wind also a suspension string without a weight (it swings less)
    /// or without a wind area (it swings further); not the others.
    #[test]
    fn a_field_says_the_strings_without_what_moves_the_wires() {
        let mut line = line();
        line.structures[1].strings[0].insulator = None;
        let mut end = line.structures[1].strings[0].clone();
        end.strain = true;
        line.structures[0].strings = vec![end];
        let of = |line: &Line, wind| -> Vec<String> {
            notes(line, &case(wind, 0.0), FieldAt::Around)
                .into_iter()
                .filter(|n| n.starts_with("STRINGS WITHOUT"))
                .inspect(|n| whole(n))
                .collect()
        };
        let still = of(&line, 0.0);
        assert_eq!(still.len(), 1, "{still:?}");
        assert!(still[0].starts_with(NO_WEIGHT_PREFIX) && still[0].contains("T1 S1 have"));
        let windy = of(&line, 300.0);
        assert_eq!(windy.len(), 2, "{windy:?}");
        assert!(windy[0].starts_with(NO_WEIGHT_PREFIX) && windy[0].contains("T1 S1, T2 S1 have"));
        assert!(windy[1].starts_with(NO_WIND_AREA_PREFIX) && windy[1].contains("T2 S1 have"));
    }

    /// What a solved section says of itself, with what it does to the field;
    /// a bird cage past its knee point, not the default model.
    #[test]
    fn a_field_says_what_the_solve_says() {
        use ohl_cables::mechanics::OuterState;
        let (mut line, library, still) = (line(), library(), case(0.0, 0.0));
        line.structures[1].strings[0].stiffness = Some(5e7);
        let mut shape = ohl_line::solve::solve_line(&line, &library, &still)
            .remove(0)
            .unwrap();
        let of = |shape: &SectionShape| -> Vec<String> {
            of_field(
                &line,
                &library,
                std::slice::from_ref(shape),
                &|_| (&still, Some(Calculation::CREEP_FE)),
                FieldAt::Around,
                false,
            )
        };
        shape.flags.clear();
        let before = of(&shape);
        let flag = |s| ohl_line::bimetallic::past_knee_flag(0, s).unwrap();
        shape.flags = vec![flag(OuterState::Compression(1e6))];
        assert_eq!(of(&shape), before, "the default: the largest sag");
        shape.flags = vec![flag(OuterState::Slack)];
        let bird = of(&shape);
        assert!(bird[1].contains("bimetallic model") && bird[1].contains("section(s) S "));
        bird.iter()
            .filter(|n| !before.contains(n))
            .for_each(|n| whole(n));
        assert_eq!(bird.len(), before.len() + 1, "{bird:?}");
        shape.flags = vec!["NOT ON THE SAFE SIDE: more sag; use FE".into()];
        let own = of(&shape);
        assert!(
            own.iter()
                .any(|n| n.starts_with("NOT ON THE SAFE SIDE: more sag") && n.contains("larger")),
            "{own:?}"
        );
    }

    /// A jumper on a clamp hanging on strings, its load estimated: said in a
    /// field's words, for the sections solved.
    #[test]
    fn a_field_says_the_clamps_with_an_estimated_jumper() {
        let (mut line, still) = (line(), case(0.0, 0.0));
        let jumper = r#"{"id": "J", "cable": "acsr-drake-26-7", "length": 6.0,
            "from": {"structure": "T2", "set": 1}, "to": {"structure": "T3", "set": 1}}"#;
        line.jumpers.push(serde_json::from_str(jumper).unwrap());
        for (at, words) in [
            (FieldAt::Around, "for the field near the clamps"),
            (FieldAt::Wires, "for the gradient at the wires"),
        ] {
            let mut said = notes(&line, &still, at);
            said.retain(|n| n.contains("T2 set 1 (J)"));
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].contains(words), "{said:?}");
            whole(&said[0]);
        }
        line.structures[1].strings[0].stiffness = Some(5e7);
        let shapes: Vec<SectionShape> = ohl_line::solve::solve_line(&line, &library(), &still)
            .into_iter()
            .map(Result::unwrap)
            .collect();
        let of = |shapes: &[SectionShape]| {
            let calc = |_: &Section| (&still, None);
            let n = of_field(&line, &library(), shapes, &calc, FieldAt::Around, false);
            n.iter().any(|n| n.contains("T2 set 1 (J)"))
        };
        assert!(of(&shapes));
        let mut other = shapes[0].clone();
        other.section = "other".into();
        assert!(!of(&[other]));
    }
}
