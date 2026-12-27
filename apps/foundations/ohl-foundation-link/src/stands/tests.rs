// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the search under tied feet says of load cases it cannot take as the
//! others: without a result on feet that do not move, without one in any end,
//! with combinations nothing was found for.

use std::path::Path;

use ohl_foundation_calc::{Input, calculate};
use ohl_foundation_model::loads::{LOADS_FILE_FORMAT, LOADS_FILE_VERSION};
use ohl_sections::SectionLibrary;
use ohl_structure_link::analyse_structure_with;
use ohl_structure_loads::{At, LoadRow, LoadTable, Source};
use ohl_structures::{LibraryItem as _, StructureType};

use super::*;
use crate::check_report::report;
use crate::open::open;

/// Four hinged legs from (±2, ±2, 0) m to a top at (0, 0, 4) m.
fn pyramid() -> String {
    let mut text = r#"id = "py"
name = "pyramid (invented)"
kind = "lattice"
[analysis]
nonlinear = false
self_weight = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "200 MPa"
[[section]]
id = "s"
material = "steel"
area = "1000 mm2"
iy = "200 cm4"
iz = "200 cm4"
[[node]]
id = "top"
point = [0, 0, 4]
"#
    .to_owned();
    for (id, x, y) in [("bl", -2, -2), ("br", 2, -2), ("ar", 2, 2), ("al", -2, 2)] {
        text += &format!(
            "[[node]]\nid = \"{id}\"\npoint = [{x}, {y}, 0]\nsupport = \"pinned\"\n\
             [[member]]\nid = \"leg {id}\"\nnodes = [\"{id}\", \"top\"]\nsection = \"s\"\n\
             kind = \"truss\"\n"
        );
    }
    text
}

fn example(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/foundations");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The pyramid under a wind on tied footings in gravel.
struct Site {
    foundation: FoundationType,
    ground: GroundProfile,
}

impl Site {
    fn new() -> Self {
        Self {
            foundation: FoundationType::parse(&example("pad-with-tie-beams.ohlfo")).unwrap(),
            ground: GroundProfile::parse(&example("gravel.ohlgr")).unwrap(),
        }
    }

    fn giving(&self) -> Giving<'_> {
        Giving {
            foundation: &self.foundation,
            ground: &self.ground,
            progress: None,
        }
    }

    fn input<'a>(&'a self, loads: &'a SupportLoads) -> Input<'a> {
        Input {
            foundation: &self.foundation,
            ground: &self.ground,
            loads,
            rotation_limit: None,
            software: "test",
        }
    }

    /// `f` with what [`on_giving`] is given; not `firm`: as if the structure
    /// had no result on feet that do not move.
    fn with<T>(&self, firm: bool, f: impl FnOnce(&Again, SupportLoads) -> T) -> T {
        let text = pyramid();
        let t = StructureType::parse(Path::new("structure.ohls"), &text).unwrap();
        let table = LoadTable {
            rows: vec![LoadRow {
                case: "wind".into(),
                load: None,
                at: At::Joint,
                label: "top".into(),
                force: [60e3, 10e3, 200e3],
                source: Source::Typed,
                evaluated: None,
                missing: None,
                note: String::new(),
                area: None,
                moment: [0.0; 3],
            }],
        };
        let cases = [CaseToRun {
            name: "wind".into(),
            strength: 1.0,
            self_weight: 0.0,
        }];
        let sections = SectionLibrary::default();
        let input = RunInput {
            structure: &t,
            text: &text,
            dir: None,
            sections: &sections,
            table: &table,
            recipes: &[],
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        };
        let budget = crate::default_budget();
        let options = JointOptions::default();
        let mut run = analyse_structure_with(&input, &budget, options).unwrap();
        let feet = crate::feet_of(run.cases[0].fe.as_ref().unwrap().as_ref().unwrap());
        let mut out = SupportLoads {
            format: LOADS_FILE_FORMAT.into(),
            version: LOADS_FILE_VERSION,
            software: "test".into(),
            structure: t.id.clone(),
            cases: Vec::new(),
            failed: Vec::new(),
            notes: Vec::new(),
            feet,
        };
        if firm {
            let (solve, feet, notes) = solves(&run.cases[0], &out.feet).unwrap().remove(0);
            out.cases.push(CaseLoads {
                case: "wind".into(),
                solve,
                clause: String::new(),
                own_factor: None,
                feet,
                of_weight: Vec::new(),
                incomplete: Vec::new(),
                notes,
                stands: None,
            });
        } else {
            let why = "no balance (as if)".to_owned();
            run.cases[0].fe = Some(Err(why.clone()));
            out.failed.push(FailedCase {
                case: "wind".into(),
                why,
            });
        }
        let x = Again {
            input: &input,
            asked: 1,
            budget: &budget,
            options,
            rigid: &run,
            took: Duration::ZERO,
            alone: &[],
            measured: None,
            surveyed_under: None,
            times: 1.0,
        };
        f(&x, out)
    }

    /// That `note` stands once among what is open of this foundation, and in
    /// the report.
    fn says(&self, l: &SupportLoads, note: &str) {
        assert!(note.contains("NOT ON THE SAFE SIDE") && note.contains("safe "));
        assert_eq!(l.notes.iter().filter(|n| *n == note).count(), 1);
        // (As [`on_giving`] begins what it says.)
        let mut l = l.clone();
        l.notes.insert(0, GIVES.to_owned());
        let l = &l;
        let input = self.input(l);
        let r = calculate(&input).unwrap();
        let here = open(Some(&r), l, None).here;
        assert_eq!(here.iter().filter(|p| p.text == note).count(), 1);
        let html = report(&input, &r, &[], "2026-12-24").html();
        assert!(html.contains(note), "{note}");
    }
}

/// A load case that has no result on feet that do not move is searched as one
/// that has: nothing of it is left out in silence. That it has none stays.
#[test]
fn a_case_without_a_result_on_firm_feet_is_searched_too() {
    let site = Site::new();
    let [with, without] = [true, false].map(|firm| {
        site.with(firm, |x, mut out| {
            let done = on_giving(x, &site.giving(), &mut out).unwrap();
            (out, done.searched.unwrap())
        })
    });
    assert_eq!((with.0.failed.len(), without.0.failed.len()), (0, 1));
    assert_eq!((with.1.cases, without.1.cases), (1, 1));
    assert!(with.1.solves > 0 && without.1.solves > 0);
    // (Which are solved may differ, as what the members resist is read from
    // one solve less: not what the feet have at the most.)
    let most = |l: &SupportLoads, up: f64| -> Vec<f64> {
        (0..4)
            .map(|k| {
                (l.cases.iter().filter(|c| c.solve.starts_with(ON_GIVING)))
                    .map(|c| up * c.feet[k].force[2])
                    .fold(f64::NEG_INFINITY, f64::max)
            })
            .collect()
    };
    for up in [1.0, -1.0] {
        for (a, b) in most(&with.0, up).iter().zip(most(&without.0, up)) {
            assert!((a - b).abs() < 4e3, "{a} {b}");
        }
    }
    // (Its loads on giving feet are calculated with.)
    assert_eq!(without.0.failed[0].case, "wind (on feet that do not move)");
    let r = calculate(&site.input(&without.0)).unwrap();
    let gaps = open(Some(&r), &without.0, None).gaps;
    assert!(
        gaps.iter()
            .any(|p| p.cases.contains("wind (on feet that do not move)")),
        "{gaps:?}"
    );
}

/// The loads on feet that do not move follow from those of an end: what its
/// movements put on them taken off, here a structure in proportion.
#[test]
fn an_end_says_the_loads_on_firm_feet() {
    let site = Site::new();
    site.with(true, |x, out| {
        let names: Vec<String> = out.feet.iter().map(|f| f.id.clone()).collect();
        let moved = feet_moved(x.input, &names, x.options, x.budget).unwrap();
        let mut feet = vec![[0.0; 6]; 4];
        (feet[0][2], feet[2][0]) = (-0.004, 0.003);
        let firm = &out.cases[0].feet;
        let loads = (firm.iter().enumerate())
            .map(|(k, l)| FootLoad {
                force: std::array::from_fn(|i| {
                    l.force[i] - 0.004 * moved.loads[2][k][i] + 0.003 * moved.loads[12][k][i]
                }),
                moment: l.moment,
            })
            .collect();
        let end = End {
            solved: search::Solved {
                state: State::of(&[true; 4]),
                loads,
                feet,
            },
            members: BTreeMap::new(),
        };
        assert!(differ(&end.solved.loads[0], &firm[0]) > 1e3);
        for (a, b) in on_firm_feet(&moved, &end).iter().zip(firm) {
            assert!(differ(a, b) < 1e-3, "{a:?} {b:?}");
        }
    });
}

/// `f` with the search of the pyramid's load case and all it writes to.
fn searching(f: impl FnOnce(&Searching, &Slip, &mut SupportLoads, &mut OnGiving)) {
    let site = Site::new();
    site.with(true, |x, mut out| {
        let feet = out.feet.clone();
        let names: Vec<String> = feet.iter().map(|f| f.id.clone()).collect();
        let rigid = out.cases.clone();
        let mut done = OnGiving {
            names: names.clone(),
            cases: 1,
            ..OnGiving::default()
        };
        calc::with_law(&site.foundation, &site.ground, &feet, |law| {
            let s = Searching {
                x,
                law,
                feet: &feet,
                names: &names,
                rigid: &rigid,
                tell: None,
            };
            let slip = slips(x, &feet, &mut out).unwrap().remove(0);
            f(&s, &slip, &mut out, &mut done);
        })
        .unwrap();
    });
}

/// More combinations without a balance than are solved are said with the load
/// case, in what is open and in the report.
#[test]
fn combinations_nothing_was_found_for_are_said() {
    let site = Site::new();
    searching(|s, slip, out, done| {
        let moved = feet_moved(s.x.input, s.names, s.x.options, s.x.budget).unwrap();
        let search = (s.law.search(search::Structure {
            loads: &moved.loads,
            axial: &moved.axial,
        }))
        .unwrap()
        .unwrap();
        let case = search::Case {
            fixed: s.rigid[0].feet.clone(),
            slip: slip.feet.clone(),
            less: None,
            members: Vec::new(),
            solved: Vec::new(),
        };
        let mut state = State::of(&[true, false, true, true]);
        for others in [0, 3, 3] {
            state.soft.rotate_left(1);
            let worst = search::Worst {
                state: state.clone(),
                loads: None,
                others,
            };
            let ready = vec![s.ready(&search, slip, &case, &worst).unwrap()];
            let mut usage = Usages::default();
            s.solve(slip, &[(0, &case, &worst)], ready, out, &mut usage, done)
                .unwrap();
            assert!(out.failed.is_empty(), "{:?}", out.failed);
            assert_eq!(out.notes.is_empty(), others == 0);
        }
        assert_eq!(out.cases.len(), 4);
        site.says(out, &unsettled("wind", 3));
    });
}

/// A load case with results on giving feet, but none that ended as it is, is
/// not searched, and that is said; one without any has failed in its ends.
#[test]
fn a_case_without_an_end_to_start_from_is_said() {
    let site = Site::new();
    for there in [false, true] {
        searching(|s, slip, out, done| {
            if there {
                let mut one = out.cases[0].clone();
                one.solve = joined(&[ON_GIVING, "all soft", "bases held sideways"]);
                out.cases.push(one);
            }
            let ends = [vec![Vec::new()]];
            let mut usage = Usages::default();
            s.all(std::slice::from_ref(slip), &ends, out, &mut usage, done)
                .unwrap();
            assert_eq!(done.searched.unwrap().solves, 0);
            if there {
                site.says(out, &not_searched("wind"));
            } else {
                assert!(out.notes.is_empty());
            }
        });
    }
}
