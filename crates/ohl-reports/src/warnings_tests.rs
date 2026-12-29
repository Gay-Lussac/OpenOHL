// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a report is given that is not on the safe side, or not checked:
//! asked of every report of this crate, in every place it takes notes. (The
//! load cases by a design code are a report of `ohl-structure-link`, asked
//! there.)

use ohl_document::{Block, Document, Judgement};

use crate::tests::{example, root};
use crate::{Report, Run};

/// Notes whose warning stands after what they are about.
const UNSAFE: &str = "S1 span 2, invented: measured to a centre line, NOT ON THE SAFE SIDE";
const OPEN: &str = "S1 span 3, invented: no ground there, NOT CHECKED";
const QUIET: &str = "S1 span 4, invented: nothing left out";

fn given() -> Vec<String> {
    [UNSAFE, OPEN, QUIET].map(str::to_owned).to_vec()
}

/// A report as the window and the command line have it.
struct Shown {
    document: Document,
    verdict: String,
    not_safe: Vec<String>,
}

impl From<Report> for Shown {
    fn from(r: Report) -> Self {
        Self {
            document: r.document,
            verdict: r.verdict,
            not_safe: r.not_safe,
        }
    }
}

/// The notes given stand among the warnings, once per place given; these
/// stand directly under the head line; it counts those not on the safe side
/// and does not hold.
fn asked(name: &str, r: impl Into<Shown>, takes_notes: bool) {
    let r = r.into();
    let warned = |note: &str| r.not_safe.iter().any(|n| n.contains(note));
    assert_eq!(warned(UNSAFE), takes_notes, "{name}: {:?}", r.not_safe);
    assert_eq!(warned(OPEN), takes_notes, "{name}: {:?}", r.not_safe);
    // (The bill's notes are all of what is not counted.)
    assert!(!warned(QUIET) || name == "material", "{name}");
    let k = (r.document.blocks.iter())
        .position(|b| matches!(b, Block::Verdict(..)))
        .unwrap_or_else(|| panic!("{name}: no head line"));
    let Block::Verdict(judged, words) = &r.document.blocks[k] else {
        unreachable!()
    };
    assert_eq!(*words, r.verdict, "{name}");
    let (open, rest): (Vec<&String>, Vec<_>) =
        (r.not_safe.iter()).partition(|n| ohl_document::is_open(n));
    let n = (rest.iter())
        .filter(|n| n.contains("NOT ON THE SAFE SIDE"))
        .count();
    let counted = match (open.len(), n) {
        (0, 0) => String::new(),
        (o, 0) => format!("; {o} not checked: see below"),
        (0, n) => format!("; {n} not on the safe side: see below"),
        (o, n) => format!("; {o} not checked, {n} not on the safe side: see below"),
    };
    let end = words.strip_suffix('.').unwrap_or(words);
    assert!(end.ends_with(&counted), "{name}: {words}");
    assert_eq!(words.contains(": see below"), !counted.is_empty());
    if !r.not_safe.is_empty() {
        assert_eq!(
            r.document.blocks.get(k + 1),
            Some(&Block::List(r.not_safe.clone())),
            "{name}: under the head line"
        );
    }
    if takes_notes {
        assert_ne!(*judged, Judgement::Holds, "{name}: NOT CHECKED");
        assert_ne!(*judged, Judgement::ValuesOnly, "{name}: NOT CHECKED");
    }
}

#[test]
fn every_warning_a_report_is_given_is_counted_in_its_head_line() {
    let (line, library, cases) = example();
    let (t, day) = ("Example", "2026-12-26");
    let every: Vec<String> = line.sections.iter().map(|s| s.id.clone()).collect();
    let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    let solved: Vec<_> = ohl_line::solve::solve_line(&line, &library, &cases[0])
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let given = given();

    {
        use crate::summary::*;
        let mut s = summary(
            &Inputs {
                line: &line,
                library: &library,
                sections: &every,
                case: Some(CaseShapes {
                    case: &cases[0],
                    shapes: &solved,
                    failed: &[],
                }),
                ground: None,
            },
            SummaryOptions {
                sagging: false,
                wire_lengths: false,
            },
            &Run::default(),
        );
        s.solve_notes.extend(given.clone());
        let shown = Shown {
            document: document(&s, t, day),
            verdict: verdict(&s),
            not_safe: not_safe(&s),
        };
        asked("summary", shown, true);
    }
    {
        use crate::criteria::*;
        let inp = Inputs {
            line: &line,
            weather: &cases,
            weather_source: "test",
            rule_files: &[],
            load_cases: None,
        };
        let shown = Shown {
            document: document(&inp, t, day),
            verdict: verdict(&inp),
            not_safe: not_safe(&inp),
        };
        asked("criteria", shown, false);
    }
    {
        use crate::heights::*;
        let mut h = heights(&line, None, None, Some(200.0), "test");
        h.solve_notes.clone_from(&given);
        let shown = Shown {
            document: document(&h, t, day),
            verdict: verdict(&h),
            not_safe: not_safe(&h),
        };
        asked("heights", shown, true);
    }
    {
        use crate::clearances::*;
        let result = ohl_clearance::zone_run::ZoneCheckResult {
            rules: Vec::new(),
            states: Vec::new(),
            arcs: Vec::new(),
            arc_spans: 0,
            band_margin: None,
            sections: Vec::new(),
            zone: ohl_clearance::zone::ZoneReport {
                notes: given.clone(),
                ..Default::default()
            },
            failed: Vec::new(),
            solving: Default::default(),
            checking: Default::default(),
            cuts: Vec::new(),
            cutting: Default::default(),
        };
        let inp = Inputs {
            line: &line,
            result: &result,
            measure: ohl_clearance::zone::Measure::Vertical,
            classes: &[],
            source: "test",
        };
        let shown = Shown {
            document: document(&inp, t, day),
            verdict: verdict(&inp),
            not_safe: not_safe(&inp),
        };
        asked("clearances", shown, true);
    }
    {
        use crate::wire_clearances::*;
        let inp = Inputs {
            line: &line,
            findings: &[],
            rules: &[],
            notes: &given,
            not_all_checked: &[],
            classes: &[],
            cases: "every case",
            source: "test",
        };
        let shown = Shown {
            document: document(&inp, t, day),
            verdict: verdict(&inp),
            not_safe: not_safe(&inp),
        };
        asked("wires", shown, true);
    }
    {
        use crate::internal::*;
        let report = ohl_clearance::internal::InternalReport {
            notes: given.clone(),
            ..Default::default()
        };
        let inp = Inputs {
            line: &line,
            report: &report,
            rules: &[],
            views: &[],
            source: "test",
        };
        let shown = Shown {
            document: document(&inp, t, day),
            verdict: verdict(&inp),
            not_safe: not_safe(&inp),
        };
        asked("internal", shown, true);
    }
    {
        use crate::galloping::*;
        let params = ohl_clearance::galloping::GallopingParams::load(
            &root().join("examples/synthetic-line/galloping-example.ohlg"),
        )
        .unwrap();
        let budget = ohl_core::budget::Budget::new();
        let one = checked(&params, &[], "glaze", &[], given.clone(), &budget).unwrap();
        let inp = Inputs {
            line: &line,
            cases: &[one],
            source: "test",
            stale: None,
        };
        asked("galloping", report(&inp, t, day), true);
    }
    {
        use crate::thermal_limit::*;
        let inp = Inputs {
            line: &line,
            library: &library,
            limits: &[],
            drawn: &[],
            options: &Default::default(),
            base: "still air",
            method: Default::default(),
            ambient: &[],
            notes: &given,
            source: "test",
            stale: None,
        };
        asked("thermal limit", report(&inp, t, day), true);
    }
    {
        use crate::danger_trees::*;
        let inp = Inputs {
            line: &line,
            findings: &Vec::new(),
            sites: &Default::default(),
            names: &[],
            drawn: &[],
            questionable: &[],
            questionable_points: 0,
            params: &Default::default(),
            has_ground: true,
            points: 0,
            cases: &names,
            classes: &[],
            notes: &given,
            source: "test",
            stale: None,
            unchecked: &[],
            sections: 0,
        };
        asked("danger trees", report(&inp, t, day), true);
    }
    {
        use crate::span_report::*;
        let inp = Inputs {
            line: &line,
            whole: &line,
            library: &library,
            weather: &cases,
            cases: &names[..1],
            conditions: &[ohl_loads::WireCondition::Initial],
            sections: None,
            notes: &given,
        };
        let w = wind_weight(&inp, &Run::default());
        asked("spans", report(&w, t, day), true);
    }
    {
        use crate::departure::*;
        let inp = Inputs {
            line: &line,
            whole: &line,
            library: &library,
            cases: &cases[..1],
            calculations: &[None],
            sections: None,
            notes: &given,
        };
        let d = departure(&inp, &Run::default());
        let r = report(&line, &d, &Limits::default(), t, day);
        asked("departure", r, true);
    }
    // The structures' loads and their usage: what the run says, and what a
    // load case and a structure's own checks say.
    let load_cases = vec![ohl_loads::LoadCase::from_weather(&names[0])];
    let budget = ohl_loads::default_budget();
    let loads = ohl_loads::structure_loads(&line, &library, &cases, &load_cases, &budget).unwrap();
    let types = ohl_structures::StructureLibrary::default();
    let used = ohl_loads::capacity::usage(&line, &types, &library, &cases, &loads);
    for of_run in [true, false] {
        use crate::usage::Last;
        let (mut loads, mut used) = (loads.clone(), used.clone());
        let mut notes = Vec::new();
        if of_run {
            notes.clone_from(&given);
        } else {
            loads[0].notes.extend(given.iter().cloned());
            used[0].structures[0].notes.extend(given.iter().cloned());
        }
        {
            use crate::structure_loads::*;
            let inp = Inputs {
                line: &line,
                loads: Last::Run {
                    result: Loads {
                        cases: &loads,
                        usage: &used,
                        failed: &[],
                        notes: &notes,
                    },
                    stale: None,
                },
                structures: None,
                source: "test",
                run_here: false,
                page_each: false,
            };
            asked("structure loads", report(&inp, t, day), true);
        }
        {
            use crate::usage::*;
            let inp = Inputs {
                line: &line,
                wires: Last::None,
                strings: Last::None,
                structures: Last::Run {
                    result: Structures {
                        usage: &used,
                        failed: &[],
                        notes: &notes,
                    },
                    stale: None,
                },
                sources: ["wires", "strings", "structures"],
                run_here: false,
            };
            let u = crate::usage::usage(&inp);
            asked("usage", report(&inp, &u, t, day), true);
        }
    }
    {
        use crate::alignment_points::*;
        let p = alignment_points(&line, None);
        asked("alignment points", report(&p, t, day), false);
    }
    {
        use crate::material::*;
        let mut bill = ohl_bom::parts::parts_bill(&line, &Default::default());
        // Of one structure (after every other structure's), and of the bill.
        let last = line.structures.last().unwrap().id.clone();
        for structure in [None, Some(last)] {
            bill.notes
                .extend(given.iter().map(|text| ohl_bom::parts::Note {
                    structure: structure.clone(),
                    text: text.clone(),
                }));
        }
        let inp = Inputs {
            line: &line,
            bill: &bill,
            structures: None,
            library: "test",
            missing: &[],
            page_each: false,
        };
        asked("material", report(&inp, &material(&inp), t, day), true);
    }
    {
        use crate::wire_data::*;
        let inp = Inputs {
            line: &line,
            library: &library,
            files: &[],
            sections: None,
        };
        let mut w = wire_data(&inp);
        w.wires[0].notes.extend(given.iter().cloned());
        asked("wire data", report(&inp, &w, t, day), true);
    }
}
