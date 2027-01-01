// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The safe side, proven on the synthetic country**: each route a line
//! of its own (as a network holds them, towers shared by two routes in
//! both: twins), each line a project file opened by a session; a scoped
//! check takes what it reads as the server does (`Session::drawing_part`).
//! Each result is compared with the same check on the whole network:
//! every line solved whole, every wire a target.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use ohl_clearance::rules::{Rule, RuleSet};
use ohl_core::grid::Bounds;
use ohl_line::{Line, Point};
use ohl_session::Session;
use ohl_weather::WeatherCase;

use crate::bound::{SpanChord, chords_of};
use crate::clearance::{self, Outcome, RuleResult, WireId};
use crate::{Cases, Neighbourhood, WorkingSet};

/// The network of a synthetic country, every line opened by a session.
struct Net {
    dir: PathBuf,
    models: Vec<(String, Session)>,
    library: Arc<ohl_cables::Library>,
    cases: Arc<Cases>,
    margin: f64,
    /// Parts taken (sections asked, in all): what a scoped check read.
    asked: usize,
    /// Parts give the whole line instead (the whole network's reference).
    whole: bool,
    /// Per line, the type every structure of it is of ("tower"): what tells
    /// its version (none: not known) and its library. Empty: no types.
    typed: std::collections::BTreeMap<String, (Option<String>, Arc<crate::loads::StructureChecks>)>,
    /// A line whose wire library is empty: its sections never solve (the
    /// slow path forced: a neighbour that does not solve).
    unsolved: Option<String>,
}

impl Drop for Net {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn country(pylons: usize, seed: u64, tag: &str) -> (ohl_synth::Country, Net) {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        seed,
        ..Default::default()
    })
    .expect("a country");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-scope-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    let written = ohl_synth::project::write_line_projects(&country, &dir, "ana").expect("lines");
    let mut models = Vec::new();
    let mut margin: f64 = 0.0;
    for (code, path, _) in written {
        let s = Session::open(&path).expect("opens");
        margin = margin.max(crate::bound::max_margin(s.line()));
        models.push((code, s));
    }
    let library = Arc::new(
        ohl_cables::Library::load(&ohl_core::files::shipped_library("cables")).expect("wires"),
    );
    let net = Net {
        dir,
        models,
        library,
        cases: Arc::new(crate::default_cases().expect("cases")),
        margin,
        asked: 0,
        whole: false,
        typed: Default::default(),
        unsolved: None,
    };
    (country, net)
}

impl Net {
    fn line(&self, model: &str) -> &Line {
        self.models
            .iter()
            .find(|(c, _)| c == model)
            .map(|(_, s)| s.line())
            .expect("a model")
    }
}

impl Neighbourhood for Net {
    fn sections_in(&mut self, area: &Bounds) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (code, s) in &self.models {
            let line = s.line();
            for sec in &line.sections {
                let b = Bounds::of_points(
                    sec.points
                        .iter()
                        .filter_map(|p| line.structure(&p.structure).map(|s| &s.position)),
                );
                if b.is_some_and(|b| b.intersects(area)) {
                    out.push((code.clone(), sec.id.clone()));
                }
            }
        }
        out
    }

    fn structures_in(&mut self, area: &Bounds) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (code, s) in &self.models {
            for st in &s.line().structures {
                let p = [st.position[0], st.position[1]];
                if area.intersects(&Bounds::new(p, p)) {
                    out.push((code.clone(), st.id.clone()));
                }
            }
        }
        out
    }

    fn structure(&mut self, model: &str, id: &str) -> Option<(Point, Option<String>)> {
        self.line(model)
            .structure(id)
            .map(|s| (s.position, s.structure_type.clone()))
            .map(|(p, t)| (p, self.typed.get(model).map(|_| "tower".into()).or(t)))
    }

    fn structure_checks(
        &mut self,
        model: &str,
    ) -> Option<Result<Arc<crate::loads::StructureChecks>, String>> {
        let (_, checks) = self.typed.get(model)?;
        Some(match checks.types.get("tower") {
            Some(_) => Ok(checks.clone()),
            None => Err("the types are not read here".into()),
        })
    }

    fn type_versions(
        &mut self,
        model: &str,
        _id: &str,
        types: &[String],
    ) -> Option<BTreeSet<String>> {
        assert_eq!(types, ["tower"]);
        self.typed.get(model)?.0.clone().map(|v| [v].into())
    }

    fn sections_at(&mut self, model: &str, id: &str) -> Vec<String> {
        self.line(model)
            .sections
            .iter()
            .filter(|s| s.points.iter().any(|p| p.structure == id))
            .map(|s| s.id.clone())
            .collect()
    }

    fn chords(&mut self, model: &str, sections: &[String]) -> Vec<(String, Vec<SpanChord>)> {
        let line = self.line(model);
        sections
            .iter()
            .filter_map(|id| line.sections.iter().find(|s| &s.id == id))
            .map(|s| (s.id.clone(), chords_of(s, |id| line.structure(id))))
            .collect()
    }

    fn part(
        &mut self,
        model: &str,
        structures: &[String],
        sections: &[String],
    ) -> Result<Line, String> {
        self.asked += sections.len();
        let whole = self.whole;
        let s = self
            .models
            .iter_mut()
            .find(|(c, _)| c == model)
            .map(|(_, s)| s)
            .ok_or("no model")?;
        let mut part = if whole {
            s.line().clone()
        } else {
            s.drawing_part(structures, sections, &[], ohl_session::interest::SOLVE_NEAR)
        };
        if self.typed.contains_key(model) {
            for s in &mut part.structures {
                s.structure_type = Some("tower".into());
            }
        }
        Ok(part)
    }

    fn potentials(&mut self, model: &str) -> Vec<Option<ohl_line::electrical::Potential>> {
        crate::system_potentials(self.line(model))
    }

    fn library(&mut self, model: &str) -> Result<Arc<ohl_cables::Library>, String> {
        if self.unsolved.as_deref() == Some(model) {
            return Ok(Arc::new(ohl_cables::Library::default()));
        }
        Ok(self.library.clone())
    }

    fn cases(&mut self, _: &str) -> Result<Arc<Cases>, String> {
        Ok(self.cases.clone())
    }

    fn max_margin(&mut self) -> f64 {
        self.margin
    }
}

/// A working set: the sections of `model` with a point on a tower shared
/// with another line (and `extra` more of its sections), its jumpers
/// between them, their structures.
fn working_set(net: &Net, model: &str, extra: usize) -> WorkingSet {
    let line = net.line(model);
    let shared: BTreeSet<String> = line
        .structures
        .iter()
        .filter(|s| {
            net.models.iter().any(|(c, o)| {
                c != model
                    && o.line().structures.iter().any(|t| {
                        (t.position[0] - s.position[0]).hypot(t.position[1] - s.position[1]) < 0.5
                    })
            })
        })
        .map(|s| s.id.clone())
        .collect();
    let mut sections: Vec<String> = line
        .sections
        .iter()
        .filter(|s| s.points.iter().any(|p| shared.contains(&p.structure)))
        .map(|s| s.id.clone())
        .collect();
    sections.extend(
        line.sections
            .iter()
            .filter(|s| !sections.contains(&s.id))
            .take(extra)
            .map(|s| s.id.clone())
            .collect::<Vec<_>>(),
    );
    let set: BTreeSet<&String> = sections.iter().collect();
    let on = |p: Option<&ohl_line::SectionPoint>| {
        p.is_some_and(|p| {
            line.sections
                .iter()
                .any(|s| set.contains(&s.id) && s.points.contains(p))
        })
    };
    let jumpers = line
        .jumpers
        .iter()
        .filter(|j| on(j.from.point()) && on(j.to.point()))
        .map(|j| j.id.clone())
        .collect();
    let structures = line
        .structures
        .iter()
        .filter(|s| shared.contains(&s.id))
        .map(|s| s.id.clone())
        .collect();
    WorkingSet {
        model: model.to_owned(),
        sections,
        jumpers,
        structures,
    }
}

fn rules() -> Vec<Rule> {
    RuleSet::parse(
        r#"
        [[rule]]
        name = "other lines"
        target = "other_lines"
        vertical = { by_voltage = [[150, 5.0], [420, 7.0]] }
        radial = { by_voltage = [[150, 4.0], [420, 6.5]] }
        [[rule]]
        name = "phase to phase"
        target = "same_line"
        radial = "3 m"
        [[rule]]
        name = "ground"
        target = "ground"
        vertical = "6 m"
        "#,
    )
    .expect("rules")
    .rules
}

fn case(net: &Net, name: &str) -> WeatherCase {
    net.cases
        .weather
        .iter()
        .find(|c| c.name == name)
        .expect("the case")
        .clone()
}

/// The same check on the whole network: every line solved whole, its
/// wires the line's or other lines' targets.
fn whole_clearances(
    net: &mut Net,
    ws: &WorkingSet,
    rules: &[Rule],
    case: &WeatherCase,
    min_reach: f64,
) -> Vec<RuleResult> {
    let mut line = Vec::new();
    let mut others = Vec::new();
    for (code, s) in &net.models {
        let all: BTreeSet<String> = s.line().sections.iter().map(|x| x.id.clone()).collect();
        let solved = crate::solve_wires(s.line(), &net.library, case, &all, None);
        assert!(solved.failed.is_empty(), "{code}: {:?}", solved.failed);
        for w in solved.wires {
            let id = WireId::of(code, &w);
            if *code == ws.model {
                line.push((id, w));
            } else {
                others.push((id, w));
            }
        }
    }
    let sections: BTreeSet<&String> = ws.sections.iter().collect();
    let jumpers: BTreeSet<&String> = ws.jumpers.iter().collect();
    let checked = |id: &WireId| {
        id.model == ws.model
            && match id.section.strip_prefix("jumper:") {
                Some(j) => jumpers.contains(&j.to_owned()),
                None => sections.contains(&id.section),
            }
    };
    clearance::run_rules(rules, &case.name, &line, &others, &checked, min_reach).expect("runs")
}

type Found = BTreeMap<(String, WireId, Option<WireId>), ohl_clearance::WireResult>;

fn by_pair(results: &[RuleResult]) -> (Found, Vec<String>) {
    let mut out = BTreeMap::new();
    let mut not = Vec::new();
    for r in results {
        match &r.outcome {
            Outcome::Wires(w) => {
                for (a, x) in w {
                    out.insert((r.name.clone(), a.clone(), None), x.clone());
                }
            }
            Outcome::Pairs(p) => {
                for (a, b, x) in p {
                    out.insert((r.name.clone(), a.clone(), Some(b.clone())), x.clone());
                }
            }
            Outcome::NotChecked(why) => not.push(format!("{}: {why}", r.name)),
        }
    }
    (out, not)
}

/// The structures' local conditions, which a scoped check does not take:
/// said, NOT ON THE SAFE SIDE with a factor above 1; nothing where the
/// case has no wind or ice for the factor, or none is given (2026-12-22).
#[test]
fn local_conditions_left_out_are_said() {
    let (_, net) = country(40, 1, "local");
    let code = net.models[0].0.clone();
    let mut line = net.line(&code).clone();
    let (calm, wind) = (case(&net, "10 °C"), case(&net, "10 °C + 300 Pa wind"));
    assert_eq!(crate::local_note(&code, &line, &wind), None);
    line.structures[0].local.wind_clearance = Some(1.3);
    let said = crate::local_note(&code, &line, &wind).unwrap();
    assert!(
        said.contains("NOT ON THE SAFE SIDE") && said.contains("the largest 1.3"),
        "{said}"
    );
    assert_eq!(crate::local_note(&code, &line, &calm), None);
    line.structures[0].local.wind_clearance = Some(0.8);
    let said = crate::local_note(&code, &line, &wind).unwrap();
    assert!(!said.contains("NOT ON THE SAFE SIDE"), "{said}");
}

/// Clearances and crossings on working sets of several lines, scoped
/// against the whole network: the same pairs, the same distances to the
/// bit, the same violations — in two weather cases (still air, wind).
#[test]
fn scoped_clearances_equal_the_whole_networks() {
    let (_, mut net) = country(300, 1, "clearances");
    let rules = rules();
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let mut compared = 0;
    let mut violations = 0;
    let mut other_lines_used = 0;
    let mut checked_sets = 0;
    for code in &codes {
        let ws = working_set(&net, code, 4);
        if ws.structures.is_empty() {
            continue;
        }
        checked_sets += 1;
        for name in ["10 °C", "10 °C + 300 Pa wind"] {
            let case = case(&net, name);
            net.whole = false;
            let scoped = clearance::clearances(&mut net, &ws, &rules, &case).expect("scoped");
            assert!(
                scoped.not_all_checked.is_empty(),
                "{code} {name}: {:?}",
                scoped.not_all_checked
            );
            // (What the wires' solve leaves out, only.)
            let of_the_solve = [
                "rigid",
                "knee point",
                "before creep",
                "STRINGS WITHOUT A W",
                "the jumpers' loads on them are estimated",
            ];
            assert!(
                scoped
                    .notes
                    .iter()
                    .all(|n| of_the_solve.iter().any(|w| n.contains(w))),
                "{:?}",
                scoped.notes
            );
            let crate::Reach::Wires { metres } = scoped.reach else {
                panic!("a reach")
            };
            other_lines_used += scoped
                .pulled
                .used
                .iter()
                .filter(|n| n.model != *code)
                .count();
            let own: Vec<(WireId, ohl_clearance::Wire)> = Vec::new();
            let _ = own;
            let min = scoped_min_reach(&mut net, &ws, &case, metres);
            let whole = whole_clearances(&mut net, &ws, &rules, &case, min);
            let (a, not_a) = by_pair(&scoped.rules);
            let (b, not_b) = by_pair(&whole);
            assert_eq!(not_a, not_b);
            assert!(
                not_a.iter().any(|n| n.starts_with("ground: no ground")),
                "{not_a:?}"
            );
            assert_eq!(
                a.keys().collect::<Vec<_>>(),
                b.keys().collect::<Vec<_>>(),
                "{code} {name}: the same pairs"
            );
            for (k, x) in &a {
                assert_eq!(Some(x), b.get(k), "{code} {name}: {k:?}");
                violations += usize::from(x.violates());
            }
            compared += a.len();
        }
    }
    eprintln!(
        "clearances: {checked_sets} working sets, {compared} results equal, {violations} \
         violations, {other_lines_used} other lines' objects used"
    );
    assert!(checked_sets >= 3, "{checked_sets}");
    assert!(compared > 500, "{compared}");
    assert!(violations > 10, "{violations}");
    assert!(other_lines_used > 20, "{other_lines_used}");
}

/// The scoped run's own reach (the same on the whole network's run, so
/// that both look as far).
fn scoped_min_reach(net: &mut Net, ws: &WorkingSet, case: &WeatherCase, reach: f64) -> f64 {
    let lib = net.library.clone();
    let part = net
        .part(&ws.model, &[], &ws.sections)
        .expect("the working set's part");
    let sections: BTreeSet<String> = ws.sections.iter().cloned().collect();
    let jumpers: BTreeSet<String> = ws.jumpers.iter().cloned().collect();
    let wires = crate::solve_wires(&part, &lib, case, &sections, Some(&jumpers)).wires;
    let own: Vec<(WireId, ohl_clearance::Wire)> = wires
        .into_iter()
        .map(|w| (WireId::of(&ws.model, &w), w))
        .collect();
    clearance::search_reach(reach, &own)
}

/// The example line twice, 4 m apart, each a line of its own whose jumper
/// is INVENTED: stiff, 18 m long, two shapes without wind some 7 m apart.
fn two_shaped(tag: &str) -> Net {
    two_lines(tag, 4.0, |_, line| {
        let j = &mut line.jumpers[0];
        (j.sag, j.length) = (None, Some(18.0));
        j.bending_stiffness = Some(900.0);
        j.angle_from_deg = Some(-80.0);
    })
}

/// The example line twice, lines A and B, `apart` m from each other, each as
/// `change` makes it.
fn two_lines(tag: &str, apart: f64, change: impl Fn(&str, &mut Line)) -> Net {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-scope-{tag}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let models: Vec<(String, Session)> = [("A", 0.0), ("B", apart)]
        .into_iter()
        .map(|(code, dx)| {
            let mut line =
                Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json"))
                    .expect("the example");
            change(code, &mut line);
            for s in &mut line.structures {
                s.position[0] += dx;
                for p in &mut s.points {
                    p.position[0] += dx;
                }
                for p in &mut s.wires {
                    p.position[0] += dx;
                }
            }
            for p in &mut line.alignment_points {
                p.position[0] += dx;
            }
            let mut session = Session::open(&dir.join(format!("{code}.ohl"))).expect("a project");
            session.import(&line, "ana").expect("imports");
            (code.to_owned(), session)
        })
        .collect();
    let margin = models
        .iter()
        .map(|(_, s)| crate::bound::max_margin(s.line()))
        .fold(0.0, f64::max);
    Net {
        dir,
        models,
        library: Arc::new(
            ohl_cables::Library::load(&ohl_core::files::shipped_library("cables")).expect("wires"),
        ),
        cases: Arc::new(crate::default_cases().expect("cases")),
        margin,
        asked: 0,
        whole: false,
        typed: Default::default(),
        unsolved: None,
    }
}

/// Jumpers that can rest in two shapes without wind (2026-12-17): the
/// network's check looks at both, the working set's and the neighbours',
/// as the whole network's and the applications' does
/// ([`ohl_clearance::wires_both_shapes`]) — against another line's jumper
/// all four pairs —, and says so; in a wind what is left out is said, not
/// on the safe side.
#[test]
fn jumpers_of_two_still_shapes_are_checked_in_both_on_the_network() {
    let mut net = two_shaped("both-shapes");
    let rules = RuleSet::parse(
        "[[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = \"30 m\"\n\n\
         [[rule]]\nname = \"own\"\ntarget = \"same_line\"\nradial = \"30 m\"\n",
    )
    .expect("rules")
    .rules;
    let line = net.line("A");
    let ws = WorkingSet {
        model: "A".into(),
        sections: line.sections.iter().map(|s| s.id.clone()).collect(),
        jumpers: line.jumpers.iter().map(|j| j.id.clone()).collect(),
        structures: Vec::new(),
    };
    let jumper = format!("jumper:{}", ws.jumpers[0]);
    let still = case(&net, "10 °C");
    let scoped = clearance::clearances(&mut net, &ws, &rules, &still).expect("scoped");
    assert!(
        scoped.not_all_checked.is_empty(),
        "{:?}",
        scoped.not_all_checked
    );
    let crate::Reach::Wires { metres } = scoped.reach else {
        panic!("a reach")
    };
    let min = scoped_min_reach(&mut net, &ws, &still, metres);
    let (a, _) = by_pair(&scoped.rules);
    let (b, _) = by_pair(&whole_clearances(&mut net, &ws, &rules, &still, min));
    assert_eq!(a, b);
    // The four pairs of the two lines' jumpers, of different distances.
    let mut four: Vec<(bool, bool, f64)> = a
        .iter()
        .filter(|((rule, x, y), _)| {
            rule == "others"
                && x.section == jumper
                && y.as_ref().is_some_and(|y| y.section == jumper)
        })
        .map(|((_, x, y), r)| {
            let y = y.as_ref().expect("a pair");
            assert_eq!((x.model.as_str(), y.model.as_str()), ("A", "B"));
            assert_eq!(x.describe().ends_with(", other shape"), x.other_shape);
            let d = r.radial.expect("within reach").distance;
            (x.other_shape, y.other_shape, d)
        })
        .collect();
    four.sort_by(|x, y| x.2.total_cmp(&y.2));
    assert_eq!(four.len(), 4, "{four:?}");
    assert!(four[3].2 - four[0].2 > 0.1, "{four:?}");
    // This line's other wires too, never its two shapes against each
    // other.
    let own = |x: &WireId| x.section == jumper && x.other_shape;
    assert!(
        a.keys()
            .any(|(rule, x, y)| rule == "own" && (own(x) || y.as_ref().is_some_and(own)))
    );
    assert!(!a.keys().any(|(rule, x, y)| {
        rule == "own"
            && y.as_ref()
                .is_some_and(|y| y.section == x.section && x.section == jumper)
    }));
    // Said: this line's and, on its own, the neighbour's.
    let said = |r: &clearance::ClearanceResult, unsafe_side: bool| {
        r.notes
            .iter()
            .filter(|n| n.contains("1 jumper(s) can rest in two shapes without wind"))
            .filter(|n| n.starts_with("NOT ON THE SAFE SIDE") == unsafe_side)
            .filter(|n| !unsafe_side || n.contains("Left out: their positions in the wind"))
            .count()
    };
    assert_eq!((said(&scoped, false), said(&scoped, true)), (2, 0));
    assert!(scoped.notes.iter().any(|n| n.contains("(line B: ")));

    // In a wind: from the shape of lowest energy alone.
    let wind = case(&net, "10 °C + 300 Pa wind");
    let scoped = clearance::clearances(&mut net, &ws, &rules, &wind).expect("scoped");
    assert!(
        by_pair(&scoped.rules)
            .0
            .keys()
            .all(|(_, x, y)| { !x.other_shape && y.as_ref().is_none_or(|y| !y.other_shape) })
    );
    assert_eq!((said(&scoped, false), said(&scoped, true)), (0, 2));
}

/// What the solve of a line near leaves out is said with its name, as the
/// Wire clearances window says it; and its jumpers that do not solve are
/// named by the magnetic field, their field left out.
#[test]
fn a_line_near_says_what_its_solve_leaves_out() {
    let mut net = two_shaped("near-notes");
    let rules = RuleSet::parse(
        "[[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = \"30 m\"\n",
    )
    .expect("rules")
    .rules;
    let line = net.line("A");
    let ws = WorkingSet {
        model: "A".into(),
        sections: line.sections.iter().map(|s| s.id.clone()).collect(),
        jumpers: line.jumpers.iter().map(|j| j.id.clone()).collect(),
        structures: Vec::new(),
    };
    let still = case(&net, "10 °C");
    let r = clearance::clearances(&mut net, &ws, &rules, &still).expect("scoped");
    // (The example's strings have no wind area.)
    let words = format!(
        "line B: {}",
        ohl_clearance::solve_notes::NO_WIND_AREA_PREFIX
    );
    let said = r.notes.iter().filter(|n| n.starts_with(&words)).count();
    assert_eq!(said, 1, "{:?}", r.notes);

    let spec = crate::fields::FieldSpec {
        amps: Some(500.0),
        ..Default::default()
    };
    let jumper = format!("line B: jumper {}: ", ws.jumpers[0]);
    let named = |r: &crate::fields::FieldResult| {
        let of = |n: &&String| n.starts_with(&jumper) && n.ends_with("its field left out");
        r.not_all_checked.iter().filter(of).count()
    };
    let r = crate::fields::fields(&mut net, &ws, &still, &spec).expect("fields");
    assert_eq!(named(&r), 0, "{:?}", r.not_all_checked);
    // What line B's own run says is missing from its field is passed on with
    // its name (2027-01-01: two kinds of it before); what it says of any line,
    // the ground and the balanced currents, is said once, by line A.
    let none = crate::fields::FieldSpec::default();
    let r = crate::fields::fields(&mut net, &ws, &still, &none).expect("fields");
    let of_b: Vec<&String> = r
        .notes
        .iter()
        .filter(|n| n.starts_with("line B: "))
        .collect();
    let missing = "line B: NOT ON THE SAFE SIDE: circuit ";
    assert!(of_b.iter().any(|n| n.starts_with(missing)), "{of_b:?}");
    assert!(
        !of_b.iter().any(|n| ohl_electrical::of_every_line(&n[8..])),
        "{of_b:?}"
    );
    let said = r.notes.iter().filter(|n| n.contains("no terrain is given"));
    assert_eq!(said.count(), 1, "{:?}", r.notes);
    net.unsolved = Some("B".into());
    let r = crate::fields::fields(&mut net, &ws, &still, &spec).expect("fields");
    assert_eq!(named(&r), 1, "{:?}", r.not_all_checked);
}

/// A scoped run reads its reach's objects only, never a whole line: on a
/// working set of a few sections it asks far fewer sections than the
/// network holds.
#[test]
fn a_scoped_check_reads_only_its_reach() {
    let (_, mut net) = country(300, 1, "reads");
    let total: usize = net
        .models
        .iter()
        .map(|(_, s)| s.line().sections.len())
        .sum();
    let code = net
        .models
        .iter()
        .map(|(c, _)| c.clone())
        .find(|c| !working_set(&net, c, 0).structures.is_empty())
        .expect("a line with a shared tower");
    let ws = working_set(&net, &code, 0);
    let case = case(&net, "10 °C");
    net.asked = 0;
    let r = clearance::clearances(&mut net, &ws, &rules(), &case).expect("runs");
    assert!(!r.pulled.used.is_empty());
    assert!(
        net.asked * 3 < total,
        "asked {} of {total} sections",
        net.asked
    );
    // What it used is within its reach, what it read beyond is listed.
    assert!(r.pulled.used.is_subset(&r.pulled.read));
}

/// Lines A and B on the same towers, a load case breaking a wire of S1 in
/// both, line A's strung to hang by more than a tenth of its spans: that
/// whether its solve lost wire is not looked at is said with the line and the
/// case, once, on a tower S1 is on; not on another, nor of the unbroken case,
/// nor of line B's tight S1.
#[test]
fn a_broken_wire_in_a_slack_section_is_said_with_its_line() {
    let mut net = two_lines("broken-slack", 0.0, |code, line| {
        if code == "A" {
            line.sections[0].stringing = ohl_line::Stringing::tension(3500.0, 15.0);
        }
    });
    let cases = Arc::make_mut(&mut net.cases);
    let weather = cases.weather[0].name.clone();
    let named = |name: &str| ohl_loads::LoadCase {
        name: name.to_owned(),
        ..ohl_loads::LoadCase::from_weather(&weather)
    };
    let mut broken = named("S1 broken");
    broken.set_broken(vec![ohl_loads::BrokenWire {
        section: "S1".into(),
        span: ohl_loads::BrokenSpan::One(1),
        set: None,
        subconductors: None,
    }]);
    cases.loads = vec![named("whole"), broken];
    let ws = |structure: &str| WorkingSet {
        model: "A".into(),
        sections: Vec::new(),
        jumpers: Vec::new(),
        structures: vec![structure.to_owned()],
    };
    let budget = ohl_loads::default_budget();
    let mut on = |structure: &str| -> Vec<String> {
        let r = crate::loads::shared_tower_loads(&mut net, &ws(structure), &budget).expect("runs");
        let [tower] = &r.towers[..] else {
            panic!("{:?}", r.not_all_checked)
        };
        assert_eq!(tower.twins.len(), 1);
        assert_eq!(tower.cases.len(), 4, "{:?}", r.not_all_checked);
        let of = |n: &&String| n.contains(ohl_loads::broken_slack::MARK);
        tower.notes.iter().filter(of).cloned().collect()
    };
    let said = on("T2");
    assert_eq!(said.len(), 1, "{said:?}");
    let start = format!("line A, case S1 broken: {}", ohl_loads::broken_slack::MARK);
    assert!(said[0].starts_with(&start), "{said:?}");
    assert!(said[0].contains(" S1 (span "), "{said:?}");
    assert!(on("T7").is_empty());
}

/// Line A has points of its own at T2 (`sets`: the set, its place above the
/// tower's) and jumpers between them, `(from, to, length)`; line B has none.
fn with_jumpers(
    tag: &str,
    sets: &[(u32, [f64; 3])],
    jumpers: &[(&str, u32, u32, f64)],
    more: impl Fn(&mut ohl_line::Structure),
) -> Net {
    let mut net = two_lines(tag, 0.0, |code, line| {
        if code != "A" {
            return;
        }
        let t2 = line.structures.iter_mut().find(|s| s.id == "T2").unwrap();
        let at = t2.position;
        for (set, p) in sets {
            t2.wires.push(ohl_line::WirePoint {
                description: Default::default(),
                label: format!("W{set}"),
                position: [0, 1, 2].map(|k| at[k] + p[k]),
                set: Some(*set),
                weight: 0.0,
            });
        }
        more(t2);
        for (id, from, to, length) in jumpers {
            let mut j = line.jumpers[0].clone();
            let end = |set: u32| ohl_line::JumperEnd::Wire(ohl_line::SectionPoint::new("T2", set));
            (j.id, j.from, j.to) = ((*id).to_owned(), end(*from), end(*to));
            (j.length, j.sag) = (Some(*length), None);
            line.jumpers.push(j);
        }
    });
    let cases = Arc::make_mut(&mut net.cases);
    let of = ohl_loads::LoadCase::from_weather;
    cases.loads = vec![of("10 °C"), of(&cases.weather[0].name)];
    net
}

fn on_tower(structure: &str) -> WorkingSet {
    WorkingSet {
        model: "A".into(),
        sections: Vec::new(),
        jumpers: Vec::new(),
        structures: vec![structure.to_owned()],
    }
}

/// Line A's jumper J at T2 is shorter than its ends are apart, V hangs from one
/// above the other and does not solve: what the loads of the shared tower have
/// or miss of their own pull is said once each, with the line and the jumper
/// (2026-12-30: not said there); not on another tower, nor of line B.
#[test]
fn the_own_pull_of_a_jumper_on_a_shared_tower_is_said_with_its_line() {
    let sets = [
        (41, [-3.0, 2.0, 31.0]),
        (42, [0.0, 2.0, 31.0]),
        (43, [0.0, 2.0, 33.0]),
    ];
    let jumpers = [("J", 41, 42, 2.9), ("V", 42, 43, 2.002)];
    let mut net = with_jumpers("own-pull", &sets, &jumpers, |_| ());
    let budget = ohl_loads::default_budget();
    let mut on = |structure: &str| -> Vec<String> {
        let r = crate::loads::shared_tower_loads(&mut net, &on_tower(structure), &budget);
        let r = r.expect("runs");
        let [tower] = &r.towers[..] else {
            panic!("{:?}", r.not_all_checked)
        };
        let is =
            |n: &&String| (n.split_once(": ")).is_some_and(|n| ohl_loads::own_pull::is_note(n.1));
        tower.notes.iter().filter(is).cloned().collect()
    };
    let [beyond, missing] = &on("T2")[..] else {
        panic!("two notes: {:?}", on("T2"));
    };
    assert!(
        missing.starts_with("line A: NOT ON THE SAFE SIDE") && missing.contains("V (in \""),
        "{missing}"
    );
    assert!(
        beyond.starts_with("line A: NOT ON THE SAFE SIDE") && beyond.contains("J (in \""),
        "{beyond}"
    );
    assert!(on("T4").is_empty());
}

/// The string two jumpers of a line hang on alone is in the loads of a shared
/// tower once, as in the line's own: by hand, what each jumper brings with it
/// less the string's weight counted with both.
#[test]
fn the_string_of_two_jumpers_loads_a_shared_tower_once() {
    const WEIGHT: f64 = 500.0;
    let sets = [
        (4, [-3.0, 2.0, 30.0]),
        (5, [0.0, 2.0, 30.0]),
        (6, [4.0, 2.0, 30.0]),
    ];
    let hung = |t2: &mut ohl_line::Structure| {
        let string = format!(
            r#"{{"label": "S5", "top": "A5", "wire": "W5", "length": 1.0,
                "weight": {WEIGHT}, "stiffness": 5e7}}"#
        );
        t2.strings.push(serde_json::from_str(&string).unwrap());
        let [x, y, z] = t2.position;
        let mut top = t2.points[0].clone();
        (top.label, top.position) = ("A5".into(), [x, y + 2.0, z + 31.0]);
        t2.points.push(top);
    };
    let both = [("back", 5, 4, 3.6), ("ahead", 5, 6, 4.8)];
    let budget = ohl_loads::default_budget();
    let force = |tag: &str, jumpers: &[(&str, u32, u32, f64)]| {
        let mut net = with_jumpers(tag, &sets, jumpers, hung);
        let r = crate::loads::shared_tower_loads(&mut net, &on_tower("T2"), &budget).unwrap();
        assert_eq!(r.towers[0].twins.len(), 1);
        let case = (r.towers[0].cases.iter())
            .find(|c| c.line == "A" && c.case == "weather: 10 °C")
            .unwrap();
        let on = case.points.iter().find(|p| p.point == "A5").unwrap().force;
        // As the line's own loads have it.
        let cases = &net.cases.loads[..1];
        let line = net.line("A");
        let own =
            ohl_loads::structure_loads(line, &net.library, &net.cases.weather, cases, &budget);
        let own = own.unwrap().remove(0).loads.into_iter();
        let own = own.filter(|l| l.structure == "T2" && l.point == "A5");
        assert_eq!(vec![on], own.map(|l| l.force).collect::<Vec<_>>());
        on
    };
    let two = force("string-both", &both);
    let (back, ahead) = (
        force("string-back", &both[..1]),
        force("string-ahead", &both[1..]),
    );
    let once = back[2] + ahead[2] - two[2];
    assert!(
        (once + WEIGHT).abs() < 1.0,
        "{once}: {two:?} {back:?} {ahead:?}"
    );
}

/// The loads on shared towers, every line's sections on them under each
/// line's cases: scoped (each line's sections there, as solving them
/// alone reads them) equal to the whole network's (every line whole), to
/// the bit; and each case's loads equal to the country as one line, the
/// tower one structure carrying every route's wires.
#[test]
fn shared_tower_loads_equal_the_whole() {
    let (country, mut net) = country(300, 1, "loads");
    let budget = ohl_loads::default_budget();
    let cases = net.cases.clone();
    let known: Vec<String> = cases.loads.iter().map(|c| c.name.clone()).collect();
    let single = ohl_loads::structure_loads_each(
        &country.line,
        &net.library,
        &cases.weather,
        &cases.loads,
        &known,
        &budget,
    );
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let mut towers = 0;
    let mut points = 0;
    let mut worst: f64 = 0.0;
    for code in &codes {
        let mut ws = working_set(&net, code, 0);
        ws.structures.truncate(3);
        if ws.structures.is_empty() {
            continue;
        }
        net.whole = false;
        let scoped = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("scoped");
        assert!(
            scoped.not_all_checked.is_empty(),
            "{:?}",
            scoped.not_all_checked
        );
        net.whole = true;
        let whole = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("whole");
        net.whole = false;
        assert_eq!(
            scoped.towers, whole.towers,
            "{code}: scoped = whole network"
        );
        for t in &scoped.towers {
            assert!(
                !t.twins.is_empty(),
                "{code} {}: a shared tower",
                t.structure
            );
            towers += 1;
            for c in t.cases.iter().filter(|c| c.line == *code) {
                let k = cases
                    .loads
                    .iter()
                    .position(|x| x.name == c.case)
                    .expect("a case");
                let one = single[k].as_ref().expect("the country's case");
                for p in &c.points {
                    let at: Vec<&ohl_loads::AttachmentLoad> = one
                        .loads
                        .iter()
                        .filter(|a| a.structure == t.structure && a.point == p.point)
                        .collect();
                    assert_eq!(at.len(), 1, "{} {}", t.structure, p.point);
                    // In the line's axes: a tower of two routes has no
                    // one direction of the line in a single project (the
                    // structure's axes follow the route there), and its
                    // sections are solved with the nearest alignment's
                    // direction (another route's there): not the same
                    // model, so only near (measured: about 1 %) — a line's
                    // sections missing or counted twice would be off by
                    // far more.
                    for k in 0..3 {
                        let (x, y) = (p.force[k], at[0].force[k]);
                        let size = at[0].force.iter().map(|v| v.abs()).fold(1.0, f64::max);
                        let rel = (x - y).abs() / size;
                        worst = worst.max(rel);
                        assert!(
                            rel <= 5e-2,
                            "{code} {} {} {}: {x} against the single line's {y}",
                            t.structure,
                            c.case,
                            p.point
                        );
                    }
                    points += 1;
                }
            }
            assert!(!t.worst.is_empty());
        }
    }
    assert!(towers >= 3, "{towers}");
    assert!(points > 50, "{points}");
    eprintln!("loads: {towers} towers, {points} points, against one project at most {worst:.2e}");
}

/// The example line, one model, every structure on both of its routes:
/// the first with the projected area for the wind at an angle to a wire
/// (heavier), the other with the line's own (the cross-flow law); one weather
/// case with 1200 Pa from 45°.
fn two_sets(tag: &str) -> Net {
    let mut net = two_shaped(tag);
    let mut line = net.line("A").clone();
    let both: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes = both.clone();
    }
    // (The sections are drawn with the line's own, the milder.)
    line.routes[0].parameters = Some(line.parameters());
    line.solver.wind.law = ohl_weather::ObliqueLaw::CrossFlow;
    let mut session = Session::open(&net.dir.join("both.ohl")).expect("a project");
    session.import(&line, "ana").expect("imports");
    net.models = vec![("A".to_owned(), session)];
    let mut cases = (*net.cases).clone();
    let mut oblique =
        WeatherCase::still("oblique", ohl_core::units::Temperature::from_celsius(5.0));
    oblique.wind_pressure = ohl_core::units::Stress::from_pascals(1200.0);
    oblique.wind_direction = Some(ohl_weather::WindDirection::Angle(45.0));
    cases.weather.push(oblique);
    let mut load = cases.loads[0].clone();
    (load.name, load.weather) = ("oblique".to_owned(), "oblique".to_owned());
    cases.loads = vec![load];
    net.cases = Arc::new(cases);
    net
}

/// The sections of a model on routes of different parameters: the scoped
/// clearances and loads take each set, the worst kept and named
/// (2026-12-24; before, the first route's set alone, the milder here).
#[test]
fn sections_of_several_sets_are_checked_under_each() {
    let mut net = two_sets("sets");
    let line = net.line("A").clone();
    let milder = line.with_parameters(&line.parameters());
    let heavier = line.with_parameters(line.routes[0].parameters.as_ref().expect("a set"));
    let named = format!("under route {}'s parameters", line.routes[0].id);
    let ws = WorkingSet {
        model: "A".into(),
        sections: line.sections.iter().map(|s| s.id.clone()).collect(),
        jumpers: Vec::new(),
        structures: vec!["T2".into()],
    };
    let budget = ohl_loads::default_budget();
    let scoped = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("scoped");
    let cases = net.cases.clone();
    let known: Vec<String> = cases.loads.iter().map(|c| c.name.clone()).collect();
    let alone = |line: &Line| {
        let l = ohl_loads::structure_loads_each(
            line,
            &net.library,
            &cases.weather,
            &cases.loads,
            &known,
            &budget,
        )
        .remove(0)
        .expect("loads");
        l.loads
            .iter()
            .find(|l| l.structure == "T2" && l.point == "A1")
            .expect("the point")
            .factored[0]
            .abs()
    };
    let (mild, heavy) = (alone(&milder), alone(&heavier));
    assert!(heavy > 1.2 * mild, "{heavy} N against {mild} N");
    let tower = &scoped.towers[0];
    let worst = tower
        .worst
        .iter()
        .find(|w| w.point == "A1")
        .expect("the point");
    assert!(
        (worst.factored[0].abs() - heavy).abs() < 1.0,
        "{} N, not {heavy} N",
        worst.factored[0]
    );
    assert!(
        worst.governing[0].1.contains(&named),
        "{:?}",
        worst.governing
    );

    // And with each section under a set of its own (2026-12-25; before, only
    // said to be left out): S1's point as under the one, S2's as under the
    // other; four in all, each once.
    assert_eq!(tower.cases.len(), 4);
    let of = |line: &Line, point: &str| {
        let loads = ohl_loads::structure_loads_each(
            line,
            &net.library,
            &cases.weather,
            &cases.loads,
            &known,
            &budget,
        );
        let loads = loads[0].as_ref().expect("loads");
        let at = loads
            .loads
            .iter()
            .find(|l| l.structure == "T2" && l.point == point);
        at.expect("the point").factored[0]
    };
    for (first, second, words) in [
        (&milder, &heavier, [" (S1)", " (S2)"]),
        (&heavier, &milder, [" (S2)", " (S1)"]),
    ] {
        // (The line's own set, then the route's.)
        let found = (tower.cases.iter()).find(|c| {
            c.case
                .contains(&format!("the line's parameters{}", words[0]))
                && c.case
                    .contains(&format!("{}'s parameters{}", line.routes[0].id, words[1]))
        });
        let case = found.unwrap_or_else(|| panic!("{words:?}: {:?}", tower.cases));
        assert!(case.case.starts_with("oblique, under "), "{}", case.case);
        for (point, line) in [("A1", first), ("A11", second)] {
            let got = (case.points.iter()).find(|p| p.point == point).expect("it");
            let want = of(line, point);
            assert!(
                (got.factored[0] - want).abs() < 1.0,
                "{} {point}: {} N, not {want} N",
                case.case,
                got.factored[0]
            );
        }
    }

    // The clearances: each rule under each set, named; the lowest over both
    // the lower of the two.
    let case = case(&net, "oblique");
    let rules =
        RuleSet::parse("[[rule]]\nname = \"own\"\ntarget = \"same_line\"\nradial = \"30 m\"\n")
            .expect("rules")
            .rules;
    let scoped = clearance::clearances(&mut net, &ws, &rules, &case).expect("scoped");
    // (Of the sections: a jumper is compared with nothing below.)
    let section = |w: &clearance::WireId| !w.section.starts_with("jumper:");
    let lowest = |r: &RuleResult| match &r.outcome {
        Outcome::Pairs(p) => p
            .iter()
            .filter(|(a, b, _)| section(a) && section(b))
            .filter_map(|(_, _, x)| x.radial.as_ref())
            .map(|x| x.distance)
            .fold(f64::INFINITY, f64::min),
        Outcome::Wires(w) => w
            .iter()
            .filter_map(|(_, x)| x.radial.as_ref())
            .map(|x| x.distance)
            .fold(f64::INFINITY, f64::min),
        Outcome::NotChecked(why) => panic!("{why}"),
    };
    let under: Vec<(&str, f64)> = scoped
        .rules
        .iter()
        .map(|r| (r.name.as_str(), lowest(r)))
        .collect();
    assert_eq!(under[1].0, format!("own, {named}"));
    assert!((under[0].1 - under[1].1).abs() > 1e-6, "{under:?}");

    // And with each wire under a set of its own (2026-12-25; before, only
    // said to be left out): by the wires solved under each set, taken here one
    // by one.
    let own = "under the line's parameters";
    let wires = |line: &Line| {
        let shapes: Vec<_> = ohl_line::solve::solve_line(line, &net.library, &case)
            .into_iter()
            .map(|r| r.expect("solves"))
            .collect();
        ohl_clearance::wires_of(line, &shapes, &[])
    };
    let (of_line, of_route) = (wires(&milder), wires(&heavier));
    let place = |w: &ohl_clearance::Wire| line.sections.iter().position(|s| s.id == w.section);
    // (A point every tenth of the pieces of its polyline.)
    let dense = |w: &ohl_clearance::Wire| -> Vec<[f64; 3]> {
        (w.points.windows(2))
            .flat_map(|s| {
                (0..=10).map(|t| {
                    let t = f64::from(t) / 10.0;
                    [0, 1, 2].map(|k| s[0][k] + (s[1][k] - s[0][k]) * t)
                })
            })
            .collect()
    };
    let nearest = |first: &[ohl_clearance::Wire], second: &[ohl_clearance::Wire]| {
        let mut least = f64::INFINITY;
        for a in first {
            for b in second.iter().filter(|b| place(a) < place(b)) {
                let (on_a, on_b) = (dense(a), dense(b));
                for p in &on_a {
                    for q in &on_b {
                        let d = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
                        least = least.min(d - a.surface_radius - b.surface_radius);
                    }
                }
            }
        }
        least
    };
    assert_eq!(under.len(), 4, "{under:?}");
    for (first, second, words) in [
        (
            &of_line,
            &of_route,
            format!("the wire {own}, the other {named}"),
        ),
        (
            &of_route,
            &of_line,
            format!("the wire {named}, the other {own}"),
        ),
    ] {
        let found = under.iter().find(|u| u.0 == format!("own, {words}"));
        let found = found.unwrap_or_else(|| panic!("{words}: {under:?}")).1;
        let want = nearest(first, second);
        assert!(
            (found - want).abs() < 0.05,
            "{words}: {found} m, not {want} m"
        );
    }
    let least = |k: &[(&str, f64)]| k.iter().map(|x| x.1).fold(f64::INFINITY, f64::min);
    assert!(least(&under[2..]) < least(&under[..2]) - 0.05, "{under:?}");
    // The two that a jumper joins are said.
    assert!(
        (scoped.notes.iter()).any(|n| n.contains("Left out: the two joined")),
        "{:?}",
        scoped.notes
    );
}

#[test]
fn every_combination_of_the_sets_is_taken_up_to_a_limit() {
    use crate::loads::{MAX_SETS, set_combinations};
    assert_eq!(set_combinations(&[1, 1], &[1, 1]), [[0, 0]]);
    let all = set_combinations(&[2, 3], &[2, 3]);
    assert_eq!(all.len(), 6);
    assert_eq!(all[0], [0, 0]);
    assert_eq!(set_combinations(&[9, 9], &[9, 9]).len(), MAX_SETS);
    // Every section of a line under one set at a time first (2026-12-25), so
    // that none of these is lost where the others are many.
    let all = set_combinations(&[2, 3], &[60, 3]);
    assert_eq!(all.len(), MAX_SETS);
    assert!(all[..6].iter().all(|c| c[0] < 2), "{all:?}");
    assert!(all[6..].iter().all(|c| c[0] >= 2), "{all:?}");
}

/// A structure type of every point label `labels` with allowable loads
/// (Method 2): 50 kN each way, uplift 20 kN.
fn tower_type(labels: &BTreeSet<String>) -> crate::loads::StructureChecks {
    tower_of(labels, 50.0)
}

/// [`tower_type`] with `kn` allowed each way and 0.4 `kn` of uplift.
fn tower_of(labels: &BTreeSet<String>, kn: f64) -> crate::loads::StructureChecks {
    #[derive(serde::Deserialize)]
    struct Doc {
        capacity: ohl_structures::Capacity,
    }
    let ex = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    let loaded = ohl_structures::StructureLibrary::load_dir(&ex.join("Structures")).expect("types");
    let mut t = loaded.get("type-01").expect("type-01").clone();
    let mut text = String::new();
    for l in labels {
        text.push_str(&format!(
            "[[capacity.attachment]]\npoint = \"{l}\"\ntransverse = \"{kn} kN\"\n\
             longitudinal = \"{kn} kN\"\nvertical = \"{kn} kN\"\nuplift = \"{} kN\"\n",
            0.4 * kn
        ));
    }
    // (No point: a type without a capacity.)
    t.capacity =
        (!text.is_empty()).then(|| toml::from_str::<Doc>(&text).expect("capacity").capacity);
    t.id = "tower".into();
    let mut types = ohl_structures::StructureLibrary::default();
    types
        .insert(&PathBuf::from("tower.ohls"), t)
        .expect("a type");
    let mut checks = crate::loads::StructureChecks::default();
    checks.types = types;
    checks
}

/// **The usage of a shared tower on every line's loads** (2026-11-25): by
/// the same check as the line's own loads — on the line's own loads alone
/// it is that check's usage, to the bit; on every line's loads the
/// allowable loads (Method 2) are those of the points the loads add
/// (the Shared towers view's), by hand.
#[test]
fn shared_tower_usage_on_every_lines_loads() {
    let (_country, mut net) = country(150, 1, "usage");
    let budget = ohl_loads::default_budget();
    let cases = net.cases.clone();
    let known: Vec<String> = cases.loads.iter().map(|c| c.name.clone()).collect();
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let (mut towers, mut checked, mut alone) = (0, 0, 0);
    let mut most: f64 = 0.0;
    for code in &codes {
        let mut ws = working_set(&net, code, 0);
        ws.structures.truncate(2);
        if ws.structures.is_empty() {
            continue;
        }
        let scoped = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("scoped");
        for t in &scoped.towers {
            towers += 1;
            assert_eq!(t.combined.len(), t.cases.len());
            assert!(
                t.usage.is_none(),
                "the test's neighbourhood leaves it to its caller"
            );
            let sections = net.sections_at(code, &t.structure);
            let mut part = net
                .part(code, std::slice::from_ref(&t.structure), &sections)
                .expect("part");
            for s in &mut part.structures {
                s.structure_type = Some("tower".into());
            }
            let labels: BTreeSet<String> = t
                .combined
                .iter()
                .flat_map(|c| c.loads.loads.iter().map(|a| a.point.clone()))
                .filter(|p| !p.is_empty())
                .collect();
            let checks = tower_type(&labels);
            let u = crate::loads::tower_usage(
                &part,
                &t.structure,
                &checks,
                &net.library,
                &t.combined,
                &ohl_loads::capacity::Progress::default(),
            )
            .expect("not stopped");
            assert!(u.not_all_checked.is_empty(), "{:?}", u.not_all_checked);
            assert_eq!(u.cases.len(), t.cases.len());
            for ((line, case, s), c) in u.cases.iter().zip(&t.cases) {
                assert_eq!((line, case), (&c.line, &c.case));
                let phi = cases
                    .loads
                    .iter()
                    .find(|x| x.name == c.case)
                    .expect("a case")
                    .strength;
                let expected = c
                    .points
                    .iter()
                    .filter(|p| !p.point.is_empty())
                    .map(|p| {
                        let [x, y, z] = p.factored;
                        let v = if z >= 0.0 { z / 50e3 } else { -z / 20e3 };
                        (x.abs() / 50e3).max(y.abs() / 50e3).max(v) / phi
                    })
                    .fold(0.0, f64::max);
                let got = s.loads.as_ref().expect("Method 2").usage;
                assert!(
                    (got - expected).abs() <= 1e-9 * expected.max(1.0),
                    "{code} {} {line}'s {case}: {got} against {expected}",
                    t.structure
                );
                most = most.max(got);
                checked += 1;
            }
            // This line's case alone through the same path: its own check.
            let mut own = part.clone();
            own.structure_groups.clear();
            let solved = ohl_loads::structure_loads_each(
                &own,
                &net.library,
                &cases.weather,
                &cases.loads,
                &known,
                &budget,
            );
            let direct = ohl_loads::capacity::usage_with_sections(
                &own,
                &checks.types,
                &checks.sections,
                &net.library,
                &cases.weather,
                &solved
                    .iter()
                    .filter_map(|r| r.as_ref().ok().cloned())
                    .collect::<Vec<_>>(),
            );
            for (k, case) in cases.loads.iter().enumerate() {
                let Some(Ok(l)) = solved.get(k) else { continue };
                let weather = cases
                    .weather
                    .iter()
                    .find(|w| w.name == case.weather)
                    .cloned();
                let twins = [(code.clone(), t.structure.clone(), l)];
                let Some(c) = crate::loads::combine(&t.structure, code, &twins, case, weather)
                else {
                    continue;
                };
                let via = crate::loads::tower_usage(
                    &own,
                    &t.structure,
                    &checks,
                    &net.library,
                    std::slice::from_ref(&c),
                    &ohl_loads::capacity::Progress::default(),
                )
                .expect("not stopped");
                let Some(d) = direct
                    .iter()
                    .find(|u| u.case == case.name)
                    .and_then(|u| u.structures.iter().find(|s| s.structure == t.structure))
                else {
                    continue;
                };
                assert_eq!(
                    via.cases[0].2.loads, d.loads,
                    "{code} {} {}",
                    t.structure, case.name
                );
                alone += 1;
            }
        }
    }
    assert!(towers >= 2, "{towers}");
    assert!(checked > 20, "{checked}");
    assert!(alone > 5, "{alone}");
    eprintln!(
        "usage: {towers} towers, {checked} cases of every line's loads (largest {:.0} %), \
         {alone} alone equal to the line's own check",
        most * 100.0
    );
}

/// The field with the lines within the field distance, against the whole
/// network's (every line whole, added by size as the scoped check adds
/// them): what the distance leaves out is said NOT ON THE SAFE SIDE and
/// measured here.
#[test]
fn fields_with_the_lines_near() {
    let (_, mut net) = country(300, 1, "fields");
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let spec = crate::fields::FieldSpec {
        amps: Some(500.0),
        width: 30.0,
        step: 10.0,
        ..Default::default()
    };
    let mut worst_left_out: f64 = 0.0;
    let mut largest: f64 = 0.0;
    let mut sets = 0;
    for code in codes.iter().take(6) {
        let mut ws = working_set(&net, code, 2);
        if ws.structures.is_empty() {
            continue;
        }
        ws.sections.truncate(8);
        let case = case(&net, "40 °C");
        net.whole = false;
        let scoped = crate::fields::fields(&mut net, &ws, &case, &spec).expect("scoped");
        assert!(
            scoped
                .notes
                .iter()
                .any(|n| n.starts_with("NOT ON THE SAFE SIDE")),
            "{:?}",
            scoped.notes
        );
        assert!(
            scoped.not_all_checked.is_empty(),
            "{:?}",
            scoped.not_all_checked
        );
        // The whole network: the line whole at the same profiles, every
        // other line whole added by size.
        let sections: BTreeSet<String> = ws.sections.iter().cloned().collect();
        let own_line = net.line(code).clone();
        let stations = crate::fields::stations_of(&own_line, &sections);
        let (own, _, _) =
            crate::fields::line_field(&own_line, &net.library, &case, &spec, stations)
                .expect("own");
        let mut others = Vec::new();
        for (c, s) in &net.models {
            if c == code {
                continue;
            }
            let (_, w, _) =
                crate::fields::line_field(s.line(), &net.library, &case, &spec, Vec::new())
                    .expect("other");
            others.push(w);
        }
        let refs: Vec<&ohl_electrical::magnetic::Wires3d> = others.iter().collect();
        let (whole, max, _) = crate::fields::add_by_size(&own, &refs, None);
        assert_eq!(whole.len(), scoped.profiles.len());
        for (w, s) in whole.iter().zip(&scoped.profiles) {
            assert_eq!((&w.from, &w.to), (&s.from, &s.to));
            for (a, b) in w.points.iter().zip(&s.points) {
                assert_eq!(a.at, b.at);
                worst_left_out = worst_left_out.max(a.b_ut - b.b_ut);
            }
        }
        largest = largest.max(max);
        sets += 1;
    }
    assert!(sets >= 2, "{sets}");
    assert!(largest > 1.0, "{largest}");
    // What the field distance leaves out: below a thousandth of the
    // largest field here (measured, said in the theory).
    assert!(
        worst_left_out <= 1e-3 * largest,
        "left out {worst_left_out} µT of {largest} µT"
    );
    eprintln!("field: largest {largest:.3} µT, left out at most {worst_left_out:.6} µT");
}

/// The electric field with the lines near, solved together: every point
/// at least this line alone, the method said, the field distance said NOT
/// ON THE SAFE SIDE; measured.
#[test]
fn electric_field_with_the_lines_near() {
    let (_, mut net) = country(300, 1, "electric");
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let spec = crate::electric::ElectricSpec {
        width: 30.0,
        step: 5.0,
        ..Default::default()
    };
    let (mut together, mut sets) = (0, 0);
    let mut largest_gain: f64 = 0.0;
    for code in codes.iter().take(6) {
        let mut ws = working_set(&net, code, 2);
        if ws.structures.is_empty() {
            continue;
        }
        ws.sections.truncate(4);
        let case = case(&net, "40 °C");
        net.whole = false;
        let t = std::time::Instant::now();
        let r = crate::electric::electric_field(&mut net, &ws, &case, &spec).expect("electric");
        let secs = t.elapsed().as_secs_f64();
        assert!(
            r.notes
                .iter()
                .any(|n| n.starts_with("NOT ON THE SAFE SIDE")),
            "{:?}",
            r.notes
        );
        assert!(r.not_all_checked.is_empty(), "{:?}", r.not_all_checked);
        assert!(!r.profiles.is_empty());
        assert!(r.max_kv_m > 0.0);
        let with_others = r.taken_in.len() > 1;
        if with_others {
            together += 1;
            assert!(r.method.starts_with("solved together"), "{}", r.method);
            assert!(r.profiles.iter().all(|p| p.pieces > 0));
        }
        for p in &r.profiles {
            for q in &p.points {
                assert!(q.e_kv_m >= q.own_kv_m);
                assert_eq!(q.joint_kv_m.is_some(), with_others);
                if let Some(j) = q.joint_kv_m {
                    assert!(j.is_finite() && j > 0.0);
                    largest_gain = largest_gain.max(j - q.own_kv_m);
                }
            }
        }
        eprintln!(
            "electric: line {code}, {} profile(s), {} line(s) in, {} pieces at most, largest \
             {:.3} kV/m, {secs:.2} s ({})",
            r.profiles.len(),
            r.taken_in.len(),
            r.profiles.iter().map(|p| p.pieces).max().unwrap_or(0),
            r.max_kv_m,
            r.method
        );
        sets += 1;
    }
    assert!(sets >= 2, "{sets}");
    assert!(together >= 1, "{together}");
    eprintln!("electric: largest rise over this line alone {largest_gain:.4} kV/m");
}

/// Along a run (a volume's, 2026-11-25): each point takes its stretch's
/// system, centred on the run there — the same values, to the bit, as a
/// profile through those points centred there ([`crate::electric::joint_at`]);
/// the stretches as long as twice the distance where the pieces start to
/// grow, so a point lies among the shortest pieces as at a profile's
/// middle.
#[test]
fn electric_field_along_a_run() {
    let (_, mut net) = country(150, 1, "along");
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let case = case(&net, "40 °C");
    let distance = crate::reach::FIELD_DISTANCE;
    let mut runs = 0;
    for code in &codes {
        let mut ws = working_set(&net, code, 0);
        if ws.structures.is_empty() {
            continue;
        }
        ws.sections.truncate(2);
        let lines =
            crate::electric::joint_lines(&mut net, &ws, &case, distance, &[]).expect("lines");
        if lines.lines.is_empty() {
            continue;
        }
        // A straight run of 160 m from a structure of the working set.
        let line = net.line(code);
        let sec = line
            .sections
            .iter()
            .find(|s| s.id == ws.sections[0])
            .expect("a section");
        let a = line
            .structure(&sec.points[0].structure)
            .expect("a")
            .position;
        let b = line
            .structure(&sec.points[1].structure)
            .expect("b")
            .position;
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let length = len.min(160.0);
        let station = move |p: [f64; 2]| (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
        let place = move |t: f64| [a[0] + t * u[0], a[1] + t * u[1]];
        let along = crate::electric::JointAlong::new(&lines, &station, &place, length, distance);
        let stretch = crate::electric::stretch(&crate::electric::joint_settings(distance));
        assert!((stretch - 2.0 * 4.0 / 0.15).abs() < 1e-9, "{stretch}");
        let n = ((length / stretch).ceil() as usize).max(1);
        let ground = lines.ground.clone();
        let mut points = Vec::new();
        for k in 0..n {
            let t = length * (k as f64 + 0.5) / n as f64;
            let c = place(t);
            let side = [-u[1], u[0]];
            let at: Vec<[f64; 3]> = [-20.0, 0.0, 15.0]
                .iter()
                .map(|s| {
                    let x = c[0] + s * side[0];
                    let y = c[1] + s * side[1];
                    [x, y, ground(x, y) + 1.0]
                })
                .collect();
            let profile = crate::electric::joint_at(
                &lines,
                &[crate::electric::ProfileAt {
                    centre: c,
                    points: at.clone(),
                }],
                distance,
            );
            let p = profile[0].as_ref().expect("solved");
            let got = along.worst_kv_m(&at);
            assert_eq!(got, p.worst_kv_m, "{code} stretch {k}");
            points.extend(at);
        }
        assert!(along.failed().is_empty(), "{:?}", along.failed());
        let (systems, most) = along.solved();
        assert_eq!(systems, n);
        eprintln!(
            "along: line {code}, {length:.0} m, {systems} system(s) of at most {most} pieces, \
             {} points",
            points.len()
        );
        runs += 1;
        if runs >= 2 {
            break;
        }
    }
    assert!(runs >= 1, "{runs}");
}

/// **Timing never changes a result** (2026-11-25): every solve of a scoped
/// check has an iteration limit and no clock; and the slow path forced — a
/// neighbour line whose sections do not solve (here: its wire library
/// empty) — is said NOT ALL CHECKED with the line named, never a quietly
/// lower field.
#[test]
fn a_neighbour_not_solved_is_said_never_a_lower_field() {
    let budget = format!("{:?}", crate::solve_budget());
    assert!(
        budget.contains("time_limit: None") && budget.contains("max_iterations: Some(100)"),
        "{budget}"
    );
    let (_, mut net) = country(150, 1, "unsolved");
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let spec = crate::electric::ElectricSpec {
        width: 30.0,
        step: 5.0,
        ..Default::default()
    };
    let case = case(&net, "40 °C");
    let mut found = 0;
    for code in &codes {
        let mut ws = working_set(&net, code, 0);
        if ws.structures.is_empty() {
            continue;
        }
        ws.sections.truncate(2);
        let r = crate::electric::electric_field(&mut net, &ws, &case, &spec).expect("electric");
        let Some(other) = r
            .taken_in
            .iter()
            .skip(1)
            .find_map(|t| t.strip_prefix("line ").and_then(|t| t.split(':').next()))
            .map(str::to_owned)
        else {
            continue;
        };
        assert!(r.not_all_checked.is_empty(), "{:?}", r.not_all_checked);
        net.unsolved = Some(other.clone());
        let slow = crate::electric::electric_field(&mut net, &ws, &case, &spec).expect("electric");
        net.unsolved = None;
        assert!(
            slow.not_all_checked.iter().any(
                |t| t.starts_with(&format!("line {other}: section ")) && t.contains("left out")
            ),
            "{:?}",
            slow.not_all_checked
        );
        found += 1;
        break;
    }
    assert!(found > 0);
}

/// O17, Versions per route, phase W (decided 2026-12-10, question 17), the
/// network alike: one model of the whole country (routes in place of
/// lines, C2), a working set of one route's objects as a pick of whole
/// routes takes them — the scoped clearances read the other routes' wires
/// within the rules' reach, read-only, and equal the whole model's for the
/// route's wires, to the bit; pairs with another route's wires among
/// them (found, not missed).
#[test]
fn a_route_of_one_model_reads_the_other_routes_near() {
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 150,
        seed: 1,
        ..Default::default()
    })
    .expect("a country");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-scope-one-model-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("country.ohl");
    ohl_synth::project::write_project(&country, &path, "ana").expect("one model");
    let session = Session::open(&path).expect("opens");
    let margin = crate::bound::max_margin(session.line());
    let mut net = Net {
        dir,
        models: vec![("CH".to_owned(), session)],
        library: Arc::new(
            ohl_cables::Library::load(&ohl_core::files::shipped_library("cables")).expect("wires"),
        ),
        cases: Arc::new(crate::default_cases().expect("cases")),
        margin,
        asked: 0,
        whole: false,
        typed: Default::default(),
        unsolved: None,
    };
    let line = net.line("CH").clone();
    let (section_routes, jumper_routes) = line.wire_routes();
    let structure_routes = line.structure_routes();
    // The routes with a section on another route too (a junction): the
    // first two.
    let mut picked: Vec<String> = line
        .routes
        .iter()
        .map(|r| r.id.clone())
        .filter(|r| {
            section_routes
                .values()
                .any(|rs| rs.len() > 1 && rs.contains(r))
        })
        .collect();
    picked.truncate(2);
    assert!(!picked.is_empty(), "a route sharing a section");
    let rules = rules();
    let (mut compared, mut across) = (0, 0);
    for route in &picked {
        let on = |rs: &Vec<String>| rs.contains(route);
        let ws = WorkingSet {
            model: "CH".into(),
            sections: line
                .sections
                .iter()
                .filter(|s| section_routes.get(&s.id).is_some_and(on))
                .map(|s| s.id.clone())
                .collect(),
            jumpers: line
                .jumpers
                .iter()
                .filter(|j| jumper_routes.get(&j.id).is_some_and(on))
                .map(|j| j.id.clone())
                .collect(),
            structures: line
                .structures
                .iter()
                .filter(|s| structure_routes.get(&s.id).is_some_and(on))
                .map(|s| s.id.clone())
                .collect(),
        };
        let mine: BTreeSet<&str> = ws.sections.iter().map(String::as_str).collect();
        let case = case(&net, "10 °C + 300 Pa wind");
        let scoped = clearance::clearances(&mut net, &ws, &rules, &case).expect("scoped");
        assert!(
            scoped.not_all_checked.is_empty(),
            "{:?}",
            scoped.not_all_checked
        );
        let crate::Reach::Wires { metres } = scoped.reach else {
            panic!("a reach")
        };
        let min = scoped_min_reach(&mut net, &ws, &case, metres);
        let whole = whole_clearances(&mut net, &ws, &rules, &case, min);
        let (a, _) = by_pair(&scoped.rules);
        let (b, _) = by_pair(&whole);
        assert_eq!(
            a.keys().collect::<Vec<_>>(),
            b.keys().collect::<Vec<_>>(),
            "route {route}: the same pairs"
        );
        for (k, x) in &a {
            assert_eq!(Some(x), b.get(k), "route {route}: {k:?}");
        }
        compared += a.len();
        let other =
            |w: &WireId| !w.section.starts_with("jumper:") && !mine.contains(w.section.as_str());
        across += a
            .keys()
            .filter(|(_, x, y)| other(x) || y.as_ref().is_some_and(other))
            .count();
    }
    eprintln!(
        "one model: routes {picked:?}, {compared} results equal, {across} with another route's \
         wire"
    );
    assert!(compared > 50, "{compared}");
    assert!(across > 0, "a pair with another route's wire");
}

/// One string of one route names an assembly no library has (2026-12-24):
/// the network's clearances are checked as before wherever that section is
/// not read; where it is, they are said not all checked with the string, the
/// structure and the assembly named, and the rest is still found.
#[test]
fn one_missing_assembly_does_not_stop_the_network() {
    let (_, mut net) = country(300, 1, "assembly");
    let rules = rules();
    let case = case(&net, "10 °C");
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let sets: Vec<WorkingSet> = codes.iter().map(|c| working_set(&net, c, 4)).collect();
    let check = |net: &mut Net| -> Vec<(Found, Vec<String>)> {
        sets.iter()
            .map(|ws| {
                let r = clearance::clearances(net, ws, &rules, &case).expect("scoped");
                (by_pair(&r.rules).0, r.not_all_checked)
            })
            .collect()
    };
    let before = check(&mut net);
    assert!(before.iter().all(|b| b.1.is_empty()));
    let k = (0..codes.len())
        .find(|&k| sets[k].sections.len() > 1 && !before[k].0.is_empty())
        .expect("a route with several sections");
    // The first string found on a point of the route's sections.
    let line = net.line(&codes[k]);
    let (section, id, label) = (line.sections.iter())
        .filter(|s| sets[k].sections.contains(&s.id))
        .flat_map(|s| s.points.iter().map(move |p| (s, p)))
        .find_map(|(s, p)| {
            let structure = line.structure(&p.structure)?;
            let wire = structure.wire_at_set(p.set)?;
            let string = structure.strings_to(&wire.label).next()?;
            Some((s.id.clone(), structure.id.clone(), string.label.clone()))
        })
        .expect("a string");
    let mut structure = line.structure(&id).expect("its structure").clone();
    for x in structure.strings.iter_mut().filter(|x| x.label == label) {
        (x.weight, x.wind_area, x.stiffness) = (0.0, 0.0, None);
        x.insulator = Some("nowhere".into());
    }
    let value = serde_json::to_value(&structure).expect("written");
    let string = format!("string {label} ");
    net.models[k]
        .1
        .apply(
            "ana",
            ohl_session::Command::Put {
                kind: ohl_session::Kind::Structure,
                id: id.clone(),
                value,
                ord: None,
            },
        )
        .expect("the line is still edited");
    let after = check(&mut net);
    let mut same = 0;
    for (b, a) in before.iter().zip(&after) {
        if a.1.is_empty() {
            assert_eq!(b.0, a.0);
            same += 1;
            continue;
        }
        for said in &a.1 {
            for word in [section.as_str(), &string, &id, "\"nowhere\""] {
                assert!(said.contains(word), "{word}: {said}");
            }
        }
    }
    assert!(same > 0 && same < sets.len(), "{same} of {}", sets.len());
    assert!(!after[k].1.is_empty() && !after[k].0.is_empty());
}

/// **A shared tower as each line has it** (2026-12-26): two lines name one type
/// and hold two versions of it. It is checked as both, under the same loads:
/// the weaker's usage is kept whichever line asks, and named; a version without
/// a capacity and one not known are said.
#[test]
fn a_shared_tower_is_checked_as_each_line_has_it() {
    let (_country, mut net) = country(150, 1, "versions");
    let budget = ohl_loads::default_budget();
    // A tower of two lines, and the points loaded on it.
    let codes: Vec<String> = net.models.iter().map(|(c, _)| c.clone()).collect();
    let (ws, other, labels) = codes
        .iter()
        .find_map(|code| {
            let mut ws = working_set(&net, code, 0);
            ws.structures.truncate(1);
            let r = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("scoped");
            let t = r.towers.first().filter(|t| t.twins.len() == 1)?;
            let labels: BTreeSet<String> = (t.combined.iter())
                .flat_map(|c| c.loads.loads.iter().map(|a| a.point.clone()))
                .filter(|p| !p.is_empty())
                .collect();
            Some((ws, t.twins[0].model.clone(), labels))
        })
        .expect("a tower of two lines");
    let own = ws.model.clone();
    let strong = Arc::new(tower_of(&labels, 50.0));
    let weak = Arc::new(tower_of(&labels, 25.0));
    let bare = Arc::new(tower_of(&BTreeSet::new(), 50.0));
    let version = |v: &str| Some(v.to_owned());
    let mut run = |ours: (Option<String>, Arc<_>), theirs: (Option<String>, Arc<_>)| {
        net.typed = [(own.clone(), ours), (other.clone(), theirs)].into();
        let mut r = crate::loads::shared_tower_loads(&mut net, &ws, &budget).expect("scoped");
        (
            r.towers.remove(0).usage.expect("checked"),
            r.not_all_checked,
        )
    };
    let usages = |u: &crate::loads::TowerUsage| -> Vec<f64> {
        (u.cases.iter())
            .map(|c| c.2.loads.as_ref().map_or(0.0, |l| l.usage))
            .collect()
    };
    // One version in both lines: checked once.
    let (one, said) = run(
        (version("a"), strong.clone()),
        (version("a"), strong.clone()),
    );
    assert!(usages(&one).iter().any(|u| *u > 0.0));
    assert!((one.cases.iter()).all(|c| c.2.under.is_none()));
    let shared = |c: &crate::loads::TowerUsage, words: &str| {
        (c.cases.iter()).all(|c| {
            (c.2.notes.iter()).any(|n| n.starts_with("Shared tower: ") && n.contains(words))
        })
    };
    assert!(!shared(&one, ""));
    assert!(!said.iter().any(|n| n.contains("weaker")), "{said:?}");
    // The other line's half as strong: twice the usage, theirs kept.
    let (theirs, _) = run((version("a"), strong.clone()), (version("b"), weak.clone()));
    let twice: Vec<f64> = usages(&one).iter().map(|u| 2.0 * u).collect();
    let near = |a: &[f64], b: &[f64]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(a, b)| (a - b).abs() <= 1e-9 * b.max(1.0))
    };
    assert!(
        near(&usages(&theirs), &twice),
        "{:?} {twice:?}",
        usages(&theirs)
    );
    let whose = format!("line {other}'s version of its type");
    for (_, _, s) in theirs.cases.iter().filter(|c| c.2.loads.is_some()) {
        assert_eq!(s.under.as_deref(), Some(whose.as_str()));
        assert_eq!(s.structure, ws.structures[0]);
    }
    // The other way round, the same usage.
    let (ours, _) = run((version("b"), weak), (version("a"), strong.clone()));
    assert!(near(&usages(&ours), &twice));
    assert!(shared(&ours, "not larger"));
    // A version nobody can check does not pass by the other's usage.
    let (without, _) = run((version("a"), strong.clone()), (version("c"), bare));
    assert!(near(&usages(&without), &usages(&one)));
    let mut used = (without.cases.iter()).filter(|c| c.2.governing().is_some());
    assert!(used.all(|c| c.2.noted > 0));
    // One not known: not all checked, unless told the same.
    let (_, said) = run((version("a"), strong.clone()), (None, strong));
    assert!(
        !said.iter().any(|n| n.contains("is not checked")),
        "{said:?}"
    );
}

/// Twins of one type standing otherwise are not one tower.
#[test]
fn twins_standing_otherwise_are_told_apart() {
    let (_country, net) = country(150, 1, "otherwise");
    let line = net.line(&net.models[0].0);
    let a = (line.structures.iter())
        .find(|s| s.points.len() > 1)
        .expect("a structure with points");
    let otherwise = |change: &dyn Fn(&mut ohl_line::Structure)| {
        let mut b = a.clone();
        change(&mut b);
        crate::loads::stands_otherwise(a, &b)
    };
    // Moved or turned whole: in its own axes the same.
    assert_eq!(otherwise(&|_| ()), None);
    let moved = |b: &mut ohl_line::Structure| {
        b.position[0] += 0.3;
        b.points.iter_mut().for_each(|p| p.position[0] += 0.3);
    };
    assert_eq!(otherwise(&moved), None);
    assert_eq!(otherwise(&|b| b.points[0].position[2] += 0.05), None);
    let higher = otherwise(&|b| b.points[0].position[2] += 3.0).expect("told");
    assert!(higher.contains("3.00 m"), "{higher}");
    let less = otherwise(&|b| drop(b.points.remove(0))).expect("told");
    assert!(less.contains(&a.points[0].label), "{less}");
}

/// A section of one span strung with 1 N (2026-12-29) is not solved on the
/// network either, by its name, in the checks and in the fields: its wire,
/// many kilometres low, would widen the search beside every line near.
#[test]
fn a_wire_that_hangs_absurdly_low_is_none_on_the_network() {
    let net = two_shaped("hangs-low");
    let mut line = net.line("A").clone();
    let ohl_line::Stringing::Tension {
        horizontal_tension, ..
    } = &mut line.sections[0].stringing
    else {
        panic!("strung otherwise");
    };
    *horizontal_tension = 1.0;
    line.sections[0].points = net.line("A").sections[0].points[2..4].to_vec();
    line.sections[0].span_points.clear();
    let id = line.sections[0].id.clone();
    let still = WeatherCase::still("still", ohl_core::units::Temperature::from_celsius(5.0));
    let sections: BTreeSet<String> = line.sections.iter().map(|s| s.id.clone()).collect();
    let named = |failed: &[String]| {
        let said = |f: &&String| f.contains(&format!("section {id}: no usable solution"));
        assert_eq!(failed.iter().filter(said).count(), 1, "{failed:?}");
    };
    let checks = crate::solve_wires(&line, &net.library, &still, &sections, None);
    named(&checks.failed);
    assert!(!checks.wires.is_empty() && checks.wires.iter().all(|w| w.section != id));
    let (shapes, _, failed) = crate::fields::solved(&line, &net.library, &still);
    named(&failed);
    assert!(!shapes.is_empty() && shapes.iter().all(|s| s.section != id));
}

/// A jumper on a route with parameters of its own (2026-12-29; before, solved
/// under the line's): the wires of the network's checks and of its fields are
/// those of the line with these parameters.
#[test]
fn a_routes_jumper_hangs_under_its_parameters_on_the_network() {
    let net = two_shaped("route-jumper");
    let mut line = net.line("A").clone();
    line.jumpers[0].bending_stiffness = None;
    let mut p = line.parameters();
    p.defaults.jumper_stiffness_factor *= 0.3;
    line.routes[1].parameters = Some(p.clone());
    let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    for s in &mut line.structures {
        s.routes = vec![ids[1].clone()];
    }
    let still = WeatherCase::still("still", ohl_core::units::Temperature::from_celsius(5.0));
    let sections: BTreeSet<String> = line.sections.iter().map(|s| s.id.clone()).collect();
    let library = net.library.clone();
    let of = |line: &Line| {
        let wires = crate::solve_wires(line, &library, &still, &sections, None).wires;
        let fields = crate::fields::solved(line, &library, &still);
        (format!("{wires:?}"), format!("{fields:?}"))
    };
    let (got, right) = (of(&line), of(&line.with_parameters(&p)));
    let before = of(&line.with_parameters(&line.parameters()));
    assert_ne!(right.0, before.0);
    assert!(got.0 == right.0, "the wires of the checks");
    assert!(got.1 == right.1, "the wires of the fields");
}

/// The wires solved lie within the bounds those beside them are looked for by,
/// a jumper at a tower and one tapped on a span too; a jumper read brings the
/// sections at both of its ends (2026-12-30).
#[test]
fn what_is_read_beside_lies_within_its_bounds() {
    let net = two_lines("beside", 0.0, |_, line| {
        let of = |v: serde_json::Value| serde_json::from_value(v).unwrap();
        let point = serde_json::json!({"label": "E", "span": 1, "at": {"fraction": 0.97},
                                       "object": {"kind": "clamp"}});
        line.sections[0]
            .span_points
            .push(serde_json::from_value(point).unwrap());
        line.jumpers.push(of(serde_json::json!({
            "id": "J-tap", "cable": "acsr-drake-26-7", "length": 20.0, "temperature": 15.0,
            "from": {"tap": {"span": {"section": "S1", "point": "E"}}},
            "to": {"structure": "T3", "set": 2}
        })));
    });
    let line = net.line("A");
    let voltages = ohl_clearance::voltages_of(line).unwrap();
    let rules = rules();
    let case = case(&net, "10 °C");
    let beside = |sections: &[&str], jumpers: &[&str]| {
        crate::near::Beside::of(
            line,
            (&|s| sections.contains(&s), &|j| jumpers.contains(&j)),
            &|s| !sections.contains(&s),
            &rules,
            &[case.name.as_str()],
            &voltages,
        )
    };
    let all = beside(&["S1", "S2", "S3"], &["J-T3-branch", "J-tap"]);
    assert!(all.sections.is_empty() && all.jumpers.is_empty(), "{all:?}");
    let ids: std::collections::BTreeSet<String> =
        line.sections.iter().map(|s| s.id.clone()).collect();
    let solved = crate::solve_wires(line, &net.library, &case, &ids, None);
    assert!(solved.failed.is_empty(), "{:?}", solved.failed);
    for j in ["jumper:J-T3-branch", "jumper:J-tap"] {
        assert!(all.bounds.contains_key(j), "{j}");
        assert!(solved.wires.iter().any(|w| w.section == j), "{j}");
    }
    assert_eq!(crate::near::outside_bound(&solved.wires, &all.bounds), None);
    let mut far = solved.wires.clone();
    for w in far.iter_mut().filter(|w| w.section == "jumper:J-tap") {
        w.points[0][0] += 5000.0;
    }
    let said = crate::near::outside_words(&far, &all.bounds, "All.").unwrap();
    assert!(
        said.starts_with("NOT ON THE SAFE SIDE: the wire of jumper J-tap lies "),
        "{said}"
    );
    // The branch's jumper hangs at the main route's section too.
    let branch = beside(&["S3"], &[]);
    let of = |s: &[&str]| -> std::collections::BTreeSet<String> {
        s.iter().map(|s| (*s).to_owned()).collect()
    };
    assert_eq!(branch.sections, of(&["S1", "S2"]));
    assert_eq!(branch.jumpers, of(&["J-T3-branch", "J-tap"]));
    // Without a rule between the wires: what a jumper checked hangs from.
    let none = crate::near::Beside::of(
        line,
        (&|s| s == "S3", &|j| j == "J-T3-branch"),
        &|s| s != "S3",
        &[],
        &[],
        &voltages,
    );
    assert_eq!((none.reach, none.sections), (None, of(&["S1"])));
    assert!(none.jumpers.is_empty() && none.bounds.is_empty());
}
