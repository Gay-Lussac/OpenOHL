// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: View › Working on — the routes worked on (O17, Versions per
//! route, phase W, decided 2026-12-10): what the lists leave out, a
//! clearance to a route not worked on still found (decision 17), the
//! structure loads on a shared tower carrying every route's wires
//! (decision 18), each result on the routes worked on equal to the whole
//! line's for their objects, to the bit; and the benchmark on the
//! synthetic country (ignored: `OHL_BENCH_FILE`).

use std::collections::BTreeSet;

use super::*;
use crate::selection::Selection;
use crate::tables::TableKind;

fn routes(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// Ticking routes: one is kept, every route is "all" (nothing left
/// out), an unknown route is dropped; the tables keep to the routes and
/// count the rows they leave out; the words say the counts.
#[test]
fn the_routes_worked_on_and_what_they_leave_out() {
    let mut model = synthetic();
    let all = TableKind::Structures.rows(&model, 0).len();
    assert_eq!(
        crate::model::left_out_words(&model),
        "Every route worked on: nothing left out"
    );
    model.set_work_routes(routes(&["branch", "no such route"]));
    assert_eq!(model.one_work_route(), Some("branch"));
    assert_eq!(model.work_routes_words().as_deref(), Some("route branch"));
    let (rows, left_out) = TableKind::Structures.rows_counted(&model, 0);
    assert!(!rows.is_empty() && left_out > 0);
    assert_eq!(rows.len() + left_out, all);
    let words = crate::model::left_out_words(&model);
    assert!(
        words.starts_with(&format!("Route branch: {} of {all} structures", rows.len())),
        "{words}"
    );
    // Every route ticked: the whole line again.
    model.set_work_routes(routes(&["branch", "main"]));
    assert!(model.working_on().is_none());
    let (rows, left_out) = TableKind::Structures.rows_counted(&model, 0);
    assert_eq!((rows.len(), left_out), (all, 0));
    // Remembered: the routes and the hide tick; an older build's one route
    // read.
    model.set_work_routes(routes(&["main"]));
    model.hide_other_routes = true;
    let prefs = model.view_prefs();
    assert_eq!(prefs.work_routes, ["main"]);
    assert!(prefs.hide_other_routes && prefs.work_route.is_none());
    let old: crate::model::ViewPrefs = serde_json::from_str(r#"{"work_route": "branch"}"#).unwrap();
    assert_eq!(old.work_route.as_deref(), Some("branch"));
    assert!(old.work_routes.is_empty());
}

/// The example line with its branch section starting at T6 (not at the
/// junction T3) and no jumper: the branch then has a section of its own
/// and the main route sections the branch does not (the example's every
/// section touches T3, on both routes).
fn split_at_junction() -> model::Model {
    let ex = root().join("examples/synthetic-line");
    let mut line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ex.join("synthetic-line.ohl.json")).unwrap())
            .unwrap();
    let s3 = line["sections"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["id"] == "S3")
        .unwrap();
    s3["points"].as_array_mut().unwrap().remove(0);
    line["jumpers"] = serde_json::json!([]);
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-working-on-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("split.ohl.json");
    std::fs::write(&file, serde_json::to_string(&line).unwrap()).unwrap();
    solved_all(
        model::load(
            Sources {
                file,
                library: Some(root().join("libraries/cables")),
                terrain: Some(ex.join("synthetic-survey.csv")),
                weather: Some(ex.join("weather-cases.ohlwc")),
                point_budget: 1000,
                corridor: 60.0,
                ..Sources::default()
            },
            &|_| {},
        )
        .unwrap(),
    )
}

/// Whether a finding's wire is one of the routes worked on.
fn checked(worked: &crate::clearance::Worked, sections: &[String], s: &Selection) -> bool {
    match s {
        Selection::Jumper(j) => worked.jumpers.contains(j),
        Selection::Span { section, .. } => sections.contains(section),
        _ => false,
    }
}

/// Decision 17 ("checks needing what is near read the routes not chosen
/// within each check's reach, read-only"): on the main route alone, the wire
/// clearances between its wires and the branch's are found — the
/// branch's sections within the rule's reach solved as targets, their
/// findings with each other not reported — and the findings are those of
/// the whole line with a wire of the main route, to the bit. Without them
/// read (as before phase W), the pairs with the branch were missed.
#[test]
fn a_clearance_to_a_route_not_worked_on_is_still_found() {
    let mut m = split_at_junction();
    // A distance the main route's wires and the branch's (from T6 on) come
    // within.
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"between routes\"\ntarget = \"same_line\"\nradial = 400.0\n",
    )
    .unwrap()
    .rules;
    let input = |m: &model::Model| crate::clearance::Input {
        solved: None,
        ..super::clearances::clearance_input(m, rules.clone())
    };
    let whole = crate::clearance::run(&input(&m)).unwrap();
    m.set_work_routes(routes(&["main"]));
    let scope = m.scope().unwrap();
    let sections: Vec<String> = m
        .line
        .sections
        .iter()
        .filter(|s| scope.sections.contains(&s.id))
        .map(|s| s.id.clone())
        .collect();
    assert!(sections.len() < m.line.sections.len());
    let worked = crate::clearance::Worked::of(&m, &|_| true).unwrap();
    let on_main = crate::clearance::run(&crate::clearance::Input {
        sections: sections.clone(),
        worked: Some(worked.clone()),
        ..input(&m)
    })
    .unwrap();
    let ours = |f: &crate::clearance::Finding| {
        checked(&worked, &sections, &f.wire)
            || f.other
                .as_ref()
                .is_some_and(|o| checked(&worked, &sections, o))
    };
    let expected: Vec<String> = whole
        .findings
        .iter()
        .filter(|f| ours(f))
        .map(|f| format!("{f:?}"))
        .collect();
    let got: Vec<String> = on_main.findings.iter().map(|f| format!("{f:?}")).collect();
    assert_eq!(got, expected);
    // A pair with a wire of the branch (not worked on) among them.
    let across = |f: &&crate::clearance::Finding| {
        !checked(&worked, &sections, &f.wire)
            || f.other
                .as_ref()
                .is_some_and(|o| !checked(&worked, &sections, o))
    };
    let n = on_main.findings.iter().filter(across).count();
    assert!(n > 0, "{:?}", on_main.findings);
    assert!(
        on_main
            .neighbours
            .iter()
            .any(|t| t.starts_with("Working on route main:")
                && t.contains("read as targets")
                && t.contains("route branch")),
        "{:?}",
        on_main.neighbours
    );
    // Only the main route's sections, nothing read around them: those pairs
    // missed (not on the safe side — what phase W reads them for).
    let alone = crate::clearance::run(&crate::clearance::Input {
        sections: sections.clone(),
        ..input(&m)
    })
    .unwrap();
    assert_eq!(alone.findings.iter().filter(across).count(), 0);
}

/// The load cases of the example, every structure computed in each.
fn loads_inputs(model: &model::Model, line: ohl_line::Line) -> crate::loads::Inputs {
    let path = root().join("examples/synthetic-line/load-cases.ohllc");
    let cases = ohl_loads::LoadCases::load(&path).map(|s| s.cases);
    crate::loads::Inputs {
        line,
        library: model.library.clone(),
        types: Default::default(),
        weather: model.cases.iter().map(|c| c.case.clone()).collect(),
        sections: model.section_library(),
        known: cases
            .as_ref()
            .map(|c| c.iter().map(|c| c.name.clone()).collect())
            .unwrap_or_default(),
        cases,
        local: false,
        level: ohl_line::solve::flexible::CalculationLevel::Rigid,
        plan: None,
    }
}

/// Decision 18 ("a tower shared with a route not chosen carries that
/// route's sections' loads"): on the branch alone, the structure loads
/// are computed on the part of the line its structures read — the
/// junction T3 with the main route's sections too — and equal the whole
/// line's for the branch's structures, to the bit; at levels 3 and 4 the
/// whole line, said.
#[test]
fn structure_loads_on_the_routes_worked_on_equal_the_whole_lines() {
    let mut model = synthetic();
    let (whole, _) = crate::loads::compute(&loads_inputs(&model, model.line.clone()));
    let whole = whole.unwrap();
    model.set_work_routes(routes(&["branch"]));
    let on = model.scope().unwrap().structures;
    assert!(on.contains("T3"), "the junction");
    let (part, words) = crate::loads_plan::worked_part(
        &model.line,
        &on,
        ohl_line::solve::flexible::CalculationLevel::Rigid,
        "route branch",
    );
    let part = part.expect("a part at level 2");
    // The junction carries the main route's sections: they are in the part.
    let at_t3: Vec<&str> = model
        .line
        .sections
        .iter()
        .filter(|s| s.points.iter().any(|p| p.structure == "T3"))
        .map(|s| s.id.as_str())
        .collect();
    assert!(at_t3.len() >= 2);
    assert!(
        at_t3
            .iter()
            .all(|id| part.sections.iter().any(|s| s.id == *id))
    );
    assert!(
        words.starts_with("Working on route branch: the loads of their"),
        "{words}"
    );
    let (worked, _) = crate::loads::compute(&loads_inputs(&model, part));
    let worked = worked.unwrap();
    assert_eq!(worked.len(), whole.len());
    let mut compared = 0;
    for (a, b) in whole.iter().zip(&worked) {
        assert_eq!(a.case.name, b.case.name);
        let keep = |l: &&ohl_loads::AttachmentLoad| on.contains(&l.structure);
        let x: Vec<String> = a
            .loads
            .iter()
            .filter(keep)
            .map(|l| format!("{l:?}"))
            .collect();
        let y: Vec<String> = b
            .loads
            .iter()
            .filter(keep)
            .map(|l| format!("{l:?}"))
            .collect();
        assert!(!x.is_empty());
        assert_eq!(x, y, "load case {}", a.case.name);
        let missing = |c: &ohl_loads::CaseLoads| -> Vec<String> {
            c.missing
                .iter()
                .filter(|m| on.contains(&m.structure))
                .map(|m| format!("{m:?}"))
                .collect()
        };
        assert_eq!(missing(a), missing(b));
        compared += x.len();
    }
    assert!(compared > 0);
    // Flexible structures: the whole line, said.
    let (none, words) = crate::loads_plan::worked_part(
        &model.line,
        &on,
        ohl_line::solve::flexible::CalculationLevel::Linear,
        "route branch",
    );
    assert!(none.is_none());
    assert!(words.contains("solved on the whole line"), "{words}");
    // A route whose structures carry fewer sections: a part smaller than
    // the line (the example's every section hangs on the junction).
    let mut split = split_at_junction();
    split.set_work_routes(routes(&["main"]));
    let on = split.scope().unwrap().structures;
    let (part, words) = crate::loads_plan::worked_part(
        &split.line,
        &on,
        ohl_line::solve::flexible::CalculationLevel::Rigid,
        "route main",
    );
    let part = part.unwrap();
    assert!(part.sections.len() < split.line.sections.len(), "{words}");
    let (a, _) = crate::loads::compute(&loads_inputs(&split, split.line.clone()));
    let (b, _) = crate::loads::compute(&loads_inputs(&split, part));
    for (a, b) in a.unwrap().iter().zip(&b.unwrap()) {
        let keep = |l: &&ohl_loads::AttachmentLoad| on.contains(&l.structure);
        let x: Vec<String> = a
            .loads
            .iter()
            .filter(keep)
            .map(|l| format!("{l:?}"))
            .collect();
        let y: Vec<String> = b
            .loads
            .iter()
            .filter(keep)
            .map(|l| format!("{l:?}"))
            .collect();
        assert!(!x.is_empty());
        assert_eq!(x, y, "load case {}", a.case.name);
    }
}

/// A digest of rows' text (key, selection, cells, defaults shown).
fn digest_rows(rows: &[crate::tables::Row]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for r in rows {
        (&r.key, format!("{:?}", r.select), &r.cells, &r.defaulted).hash(&mut h);
    }
    h.finish()
}

/// A digest of the 3D view's primitives (their debug text).
fn digest_prims(prims: &[crate::scene::Prim]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in prims {
        format!("{p:?}").hash(&mut h);
    }
    h.finish()
}

/// The median of `reps` runs of `f`, ms.
fn median_ms(reps: usize, mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..reps)
        .map(|_| {
            let s = std::time::Instant::now();
            f();
            s.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// The benchmark of phase W (docs/development/performance.md): on a
/// project of the synthetic country (`ohl synth country`, one model of
/// every route), one route worked on against every route, in pairs (all,
/// one, one, all) in one sitting — the scope, the tables' rows, the 3D
/// view's structures and wires, the wire clearances (one rule, one
/// weather case) and the structure loads (one load case, level 2); the
/// results on the route equal to the whole line's for its objects (to the
/// bit). One JSON line per measure on stdout. A missing file is written
/// first: `OHL_BENCH_PYLONS` (12 000), `OHL_BENCH_EXTENT` (by default the
/// density of 12 000 pylons). `OHL_BENCH_CALC=0` measures the lists and
/// views only, `=one` the calculations on the one route only (on the whole
/// line of 12 000 pylons they take more than an hour); `OHL_BENCH_VIEWS=0`
/// leaves the views out; `OHL_BENCH_REPS` runs per figure (5).
///
/// ```bash
/// OHL_BENCH_FILE=/path/to/copy/country.ohl cargo test --release -p ohl-app \
///   working_on_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark: OHL_BENCH_FILE"]
fn working_on_benchmark() {
    let Some(file) = ohl_core::env::var_os("OHL_BENCH_FILE") else {
        eprintln!("OHL_BENCH_FILE not set");
        return;
    };
    let reps: usize = ohl_core::env::var("OHL_BENCH_REPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    // No file yet: the synthetic country of OHL_BENCH_PYLONS (12 000 by
    // default) written there, as `ohl synth country` writes it.
    if !std::path::Path::new(&file).exists() {
        let pylons = ohl_core::env::var("OHL_BENCH_PYLONS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(12_000);
        // The same density as 12 000 pylons: sides scaled by the root.
        let extent_scale = ohl_core::env::var("OHL_BENCH_EXTENT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| (pylons as f64 / 12_000.0).sqrt().clamp(0.1, 10.0));
        let country = ohl_synth::country(&ohl_synth::Settings {
            pylons,
            extent_scale,
            ..Default::default()
        })
        .expect("a country");
        let s = ohl_synth::project::write_project(&country, std::path::Path::new(&file), "synth")
            .expect("written");
        println!(
            "{}",
            serde_json::json!({"measure": "written", "pylons": pylons, "seconds": s})
        );
    }
    let t = std::time::Instant::now();
    // Each step of the opening with the seconds since it began (where
    // the opening's time goes).
    let mut m = model::load(
        model::Sources {
            file: std::path::PathBuf::from(file),
            library: Some(root().join("libraries/cables")),
            point_budget: 0,
            corridor: 60.0,
            ..Default::default()
        },
        &|step| eprintln!("open {:.1} s: {step}", t.elapsed().as_secs_f64()),
    )
    .expect("the project");
    let open_s = t.elapsed().as_secs_f64();
    let t = std::time::Instant::now();
    m.ensure_solved(0);
    let solve_s = t.elapsed().as_secs_f64();
    // The route of median size with a section shared with another route.
    let routes = m.routes_of();
    let mut sizes: Vec<(usize, String)> = m
        .line
        .routes
        .iter()
        .filter(|r| {
            routes
                .sections
                .values()
                .any(|rs| rs.len() > 1 && rs.contains(&r.id))
        })
        .map(|r| {
            let n = routes
                .structures
                .values()
                .filter(|rs| rs.contains(&r.id))
                .count();
            (n, r.id.clone())
        })
        .collect();
    sizes.sort();
    let route = sizes[sizes.len() / 2].1.clone();
    println!(
        "{}",
        serde_json::json!({"measure": "setup", "open_s": open_s, "solve_case_s": solve_s,
            "structures": m.line.structures.len(), "sections": m.line.sections.len(),
            "routes": m.line.routes.len(), "route": route, "route_structures": sizes[sizes.len() / 2].0})
    );
    let rules = ohl_clearance::RuleSet::parse(
        "[[rule]]\nname = \"phase to phase\"\ntarget = \"same_line\"\nradial = \"3 m\"\n",
    )
    .unwrap()
    .rules;
    let case = m.cases[0].case.clone();
    let clearance_input = |m: &model::Model| {
        let worked = crate::clearance::Worked::of(m, &|_| true);
        let sections = m.scope().map_or_else(Vec::new, |s| {
            m.line
                .sections
                .iter()
                .filter(|x| s.sections.contains(&x.id))
                .map(|x| x.id.clone())
                .collect()
        });
        crate::clearance::Input {
            solved: None,
            sections,
            worked,
            ..crate::clearance::Input::one_case(m, &case, Vec::new(), Vec::new(), rules.clone())
        }
    };
    // The example's first load case on the model's first weather case (the
    // country's cases have other names).
    let mut load_cases =
        ohl_loads::LoadCases::load(&root().join("examples/synthetic-line/load-cases.ohllc"))
            .unwrap()
            .cases;
    load_cases[0].weather = m.cases[0].case.name.clone();
    let loads_input = |m: &model::Model| {
        let line = match m.scope() {
            Some(s) => crate::loads_plan::worked_part(
                &m.line,
                &s.structures,
                ohl_line::solve::flexible::CalculationLevel::Rigid,
                "the route",
            )
            .0
            .unwrap(),
            None => m.line.clone(),
        };
        crate::loads::Inputs {
            plan: None,
            cases: Ok(load_cases[..1].to_vec()),
            known: load_cases.iter().map(|c| c.name.clone()).collect(),
            ..loads_inputs(m, line)
        }
    };
    // OHL_BENCH_CALC=0: the lists and views only; =one: the calculations
    // on the one route only (on the whole line they take hours at 12 000
    // pylons: the desktop solves every section of the line, wind position
    // by wind position).
    let calc_env = ohl_core::env::var("OHL_BENCH_CALC").unwrap_or_default();
    let calc_whole = calc_env != "0" && calc_env != "one";
    let mut kept: Vec<(
        Vec<crate::clearance::Finding>,
        Vec<ohl_loads::AttachmentLoad>,
    )> = Vec::new();
    for (round, one) in [false, true, true, false].into_iter().enumerate() {
        m.work_routes.clear();
        if one {
            m.set_work_routes(routes_of_one(&route));
        }
        let which = if one { "one route" } else { "every route" };
        let scope_ms = median_ms(reps, || drop(m.scope()));
        let mut rows = serde_json::Map::new();
        for kind in [
            TableKind::Structures,
            TableKind::Sections,
            TableKind::Strings,
            TableKind::Jumpers,
        ] {
            let mut n = (0, 0, 0);
            let ms = median_ms(reps, || {
                n = {
                    let (r, left) = kind.rows_counted(&m, 0);
                    (r.len(), left, digest_rows(&r))
                }
            });
            // (The digest of the rows' text: the same rows before and
            // after a change of the code, compared between two builds.)
            rows.insert(
                kind.title().to_owned(),
                serde_json::json!({"ms": ms, "rows": n.0, "left_out": n.1,
                    "digest": format!("{:016x}", n.2)}),
            );
        }
        // The 3D view's structures and wires made again (once each: the
        // wires' styles, made each time, take minutes on a large line;
        // OHL_BENCH_VIEWS=0 leaves them out).
        let mut view = serde_json::Map::new();
        let views = ohl_core::env::var("OHL_BENCH_VIEWS").map_or(true, |v| v != "0");
        for hide in [false, true].into_iter().filter(|_| views) {
            m.hide_other_routes = hide;
            for layer in [crate::scene::Layer::Structures, crate::scene::Layer::Wires] {
                let mut n = (0, 0);
                let ms = median_ms(1, || {
                    let p = crate::scene::prims(&m, layer, 0);
                    n = (p.len(), digest_prims(&p));
                });
                view.insert(
                    format!("{layer:?}{}", if hide { " hidden" } else { "" }),
                    serde_json::json!({"ms": ms, "prims": n.0, "digest": format!("{:016x}", n.1)}),
                );
            }
        }
        m.hide_other_routes = false;
        // The wires' styles made from the line (each drawing of the wires
        // made them before question 27), and the plan drawn headless: its
        // first frame (the whole line fitted) and the next.
        if views {
            let coloring = m.section_display.coloring;
            let ms = median_ms(1, || {
                drop(crate::wire_style::Styles::new(&m.line, coloring));
            });
            view.insert("Styles".into(), serde_json::json!({"ms": ms}));
            let ctx = eframe::egui::Context::default();
            let mut plan = crate::plan::PlanView::default();
            let visible: std::collections::HashSet<crate::scene::Layer> =
                crate::scene::Layer::ALL.into_iter().collect();
            let snaps = crate::selection::Snaps::default();
            for frame in ["Plan first frame", "Plan next frame"] {
                let input = eframe::egui::RawInput {
                    screen_rect: Some(eframe::egui::Rect::from_min_size(
                        eframe::egui::Pos2::ZERO,
                        eframe::egui::vec2(1600.0, 1000.0),
                    )),
                    ..Default::default()
                };
                let mut ms = 0.0;
                let mut out = ctx.run_ui(input, |ui| {
                    let mut selection = Selection::None;
                    let t = std::time::Instant::now();
                    let _ = plan.ui(
                        ui,
                        &m,
                        0,
                        &mut selection,
                        &snaps,
                        &visible,
                        None,
                        (
                            eframe::egui::PointerButton::Primary,
                            eframe::egui::PointerButton::Secondary,
                        ),
                    );
                    ms = t.elapsed().as_secs_f64() * 1e3;
                });
                out.textures_delta.clear();
                view.insert(frame.into(), serde_json::json!({"ms": ms}));
            }
        }
        let calc = calc_env != "0" && (one || calc_whole);
        if !calc {
            println!(
                "{}",
                serde_json::json!({"measure": "round", "round": round, "working_on": which,
                    "scope_ms": scope_ms, "rows": rows, "view": view})
            );
            continue;
        }
        let input = clearance_input(&m);
        let t = std::time::Instant::now();
        let rep = crate::clearance::run(&input).expect("clearances");
        let clear_s = t.elapsed().as_secs_f64();
        eprintln!("round {round} ({which}): clearances {clear_s:.1} s");
        let t = std::time::Instant::now();
        let inputs = loads_input(&m);
        let part_s = t.elapsed().as_secs_f64();
        let part = (inputs.line.structures.len(), inputs.line.sections.len());
        let (loads, _) = crate::loads::compute(&inputs);
        let loads_s = t.elapsed().as_secs_f64();
        let loads = loads.expect("loads");
        let load_rows: Vec<ohl_loads::AttachmentLoad> =
            loads.iter().flat_map(|c| c.loads.iter().cloned()).collect();
        println!(
            "{}",
            serde_json::json!({"measure": "round", "round": round, "working_on": which,
                "scope_ms": scope_ms, "rows": rows, "view": view,
                "clearances_s": clear_s, "findings": rep.findings.len(),
                "clearance_neighbours": rep.neighbours,
                "loads_s": loads_s, "loads_part_s": part_s, "loads_part": [part.0, part.1],
                "load_rows": load_rows.len()})
        );
        kept.push((rep.findings, load_rows));
    }
    if !calc_whole {
        return;
    }
    // The route's results: the whole line's for its objects, to the bit.
    m.set_work_routes(routes_of_one(&route));
    let worked = crate::clearance::Worked::of(&m, &|_| true).unwrap();
    let scope = m.scope().unwrap();
    let sections: Vec<String> = scope.sections.iter().cloned().collect();
    let (whole, one) = (&kept[0], &kept[1]);
    let whole_findings: Vec<String> = whole
        .0
        .iter()
        .filter(|f| {
            checked(&worked, &sections, &f.wire)
                || f.other
                    .as_ref()
                    .is_some_and(|o| checked(&worked, &sections, o))
        })
        .map(|f| format!("{f:?}"))
        .collect();
    let one_findings: Vec<String> = one.0.iter().map(|f| format!("{f:?}")).collect();
    assert_eq!(
        whole_findings, one_findings,
        "clearances: the route's findings"
    );
    let loads = |c: &[ohl_loads::AttachmentLoad]| -> Vec<String> {
        c.iter()
            .filter(|l| scope.structures.contains(&l.structure))
            .map(|l| format!("{l:?}"))
            .collect()
    };
    assert!(!loads(&one.1).is_empty(), "loads computed");
    assert_eq!(loads(&whole.1), loads(&one.1), "loads: the route's");
    println!(
        "{}",
        serde_json::json!({"measure": "equal", "findings": one_findings.len(),
            "load_rows": loads(&one.1).len()})
    );
}

fn routes_of_one(route: &str) -> BTreeSet<String> {
    [route.to_owned()].into()
}

/// The user guide's pictures of View › Working on (`OHL_RENDER_PNG`, a
/// GPU, `USER=tester`): the menu with the main route ticked; the plan and the
/// Structures table before (every route) and after (the branch), and the
/// other routes hidden.
#[test]
fn working_on_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = std::path::PathBuf::from(dir);
    let size = egui::vec2(1400.0, 900.0);
    // The branch's section from T6 on (the example's every section touches
    // the junction T3, so on both routes): the main route worked on leaves
    // it out.
    let model = synthetic_project_with("working-on-shots", |line| {
        if let Some(s) = line.sections.iter_mut().find(|s| s.id == "S3") {
            s.points.remove(0);
        }
        line.jumpers.clear();
    });
    let mut h = Harness::builder()
        .with_size(size)
        .wgpu()
        .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
    h.run();
    let shot = |h: &mut Harness<'_, App>, name: &str| {
        h.run_steps(6);
        let image = h.render().unwrap();
        crate::write_png(
            &dir.join(format!("{name}.png")),
            image.width(),
            image.height(),
            image.as_raw(),
        )
        .unwrap();
    };
    let page = |h: &mut Harness<'_, App>, tab: crate::app::Tab| {
        h.state_mut().ready().unwrap().open_page = Some((tab, None));
        h.run();
        h.run();
    };
    let close = |h: &mut Harness<'_, App>, tab: crate::app::Tab| {
        h.state_mut().close_tab(tab);
        h.run();
    };
    let table = crate::app::Tab::Table(TableKind::Structures);
    page(&mut h, crate::app::Tab::Plan);
    shot(&mut h, "working-on-plan-before");
    page(&mut h, table);
    shot(&mut h, "working-on-table-before");
    close(&mut h, table);
    // The menu: None, then the main route ticked.
    h.get_by_label("View").click();
    h.run();
    h.get_by_label_contains("Working on").hover();
    h.run();
    h.get_by_label("None").click();
    h.run();
    h.get_by_label_contains("(main)").click();
    h.run();
    shot(&mut h, "working-on-menu");
    h.key_press(egui::Key::Escape);
    h.event(egui::Event::PointerGone);
    h.run();
    assert_eq!(
        h.state_mut().ready().unwrap().model.one_work_route(),
        Some("main")
    );
    page(&mut h, crate::app::Tab::Plan);
    shot(&mut h, "working-on-plan-after");
    // A span of the branch selected: its properties say it is not
    // calculated; the status bar as after the first opening of a large
    // project.
    {
        let r = h.state_mut().ready().unwrap();
        r.select(Selection::Span {
            section: "S3".into(),
            span: 0,
        });
        r.model.routes_chosen_for_you =
            Some("Working on route main of 2: View › Working on".into());
        for k in 0..r.model.cases.len() {
            r.model.cases[k] = crate::model::Solved::pending(r.model.cases[k].case.clone());
        }
        let shown = r.case;
        r.model.ensure_drawn(shown);
    }
    page(&mut h, crate::app::Tab::Plan);
    shot(&mut h, "working-on-not-calculated");
    {
        let r = h.state_mut().ready().unwrap();
        r.select(Selection::None);
        r.model.routes_chosen_for_you = None;
    }
    {
        let r = h.state_mut().ready().unwrap();
        r.model.hide_other_routes = true;
        r.refresh_views();
    }
    shot(&mut h, "working-on-plan-hidden");
    {
        let r = h.state_mut().ready().unwrap();
        r.model.hide_other_routes = false;
        r.refresh_views();
    }
    page(&mut h, table);
    shot(&mut h, "working-on-table-after");
}
