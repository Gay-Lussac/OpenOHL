// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the lists and the 3D view's wires made with their lookups (O17
//! phase W's question 27, decided 2026-12-10: an object found by its id,
//! the sections' ends, the solved shapes by section, the wires' styles
//! kept per version of the line) are those made by searching the line as
//! before (`crate::kept::with_searches`), bit for bit — every table's
//! rows, their order and what they select, the rows left out, the wires
//! drawn and their styles — on the example line and on a generated
//! country, with every route and with routes chosen.

use std::collections::BTreeSet;

use super::*;
use crate::scene::Layer;
use crate::tables::{Row, TableKind};

/// A table's rows as text: key, selection, cells, defaults shown.
fn text(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|r| format!("{} {:?} {:?} {:?}", r.key, r.select, r.cells, r.defaulted))
        .collect()
}

/// Every table, in the first `cases` weather cases: the same rows as
/// searched, and the same count left out; the time each table took both
/// ways on stderr.
fn same_rows(m: &model::Model, cases: usize, at: &str) -> usize {
    let mut n = 0;
    for kind in TableKind::ALL {
        for case in 0..m.cases.len().max(1).min(cases) {
            let t = std::time::Instant::now();
            let (a, left_a) = kind.rows_counted(m, case);
            let fast = t.elapsed();
            let (b, left_b) = crate::kept::with_searches(|| kind.rows_counted(m, case));
            eprintln!(
                "{at}: {kind:?} case {case}: {fast:.1?}, searched {:.1?}",
                t.elapsed() - fast
            );
            assert_eq!(left_a, left_b, "{at}: {kind:?} case {case}: left out");
            assert_eq!(text(&a), text(&b), "{at}: {kind:?} case {case}");
            n += a.len();
        }
    }
    n
}

/// The 3D view's wires (the cases shown and the others, the other routes
/// faded and hidden) in the first `cases` weather cases: the same as
/// searched; the styles kept the same as made now.
fn same_wires(m: &mut model::Model, cases: usize, at: &str) {
    for hide in [false, true] {
        m.hide_other_routes = hide;
        for layer in [Layer::Wires, Layer::OtherCases] {
            for case in 0..m.cases.len().min(cases) {
                let t = std::time::Instant::now();
                let a = crate::scene::prims(m, layer, case);
                let fast = t.elapsed();
                let b = crate::kept::with_searches(|| crate::scene::prims(m, layer, case));
                eprintln!(
                    "{at}: {layer:?} case {case} hidden {hide}: {fast:.1?}, searched {:.1?}",
                    t.elapsed() - fast
                );
                assert!(
                    a == b,
                    "{at}: {layer:?} case {case} hidden {hide}: {} and {} prims",
                    a.len(),
                    b.len()
                );
            }
        }
    }
    m.hide_other_routes = false;
    for coloring in [
        crate::wire_style::Coloring::Circuits,
        crate::wire_style::Coloring::Systems,
    ] {
        let kept = m.wire_styles(&m.line, coloring);
        let made = crate::wire_style::Styles::new(&m.line, coloring);
        for s in &m.line.sections {
            assert_eq!(
                kept.section(&s.id),
                made.section(&s.id),
                "{at}: {coloring:?} {}",
                s.id
            );
        }
        for j in &m.line.jumpers {
            assert_eq!(
                kept.jumper(&j.id),
                made.jumper(&j.id),
                "{at}: {coloring:?} {}",
                j.id
            );
        }
        assert_eq!(
            format!("{:?}", kept.directions(&m.line)),
            format!("{:?}", made.directions(&m.line)),
            "{at}: {coloring:?}"
        );
    }
}

/// The dead ends found from the sections' ends are the line's own, for
/// every wire point and string of every structure.
fn same_dead_ends(line: &ohl_line::Line, at: &str) {
    let ends = crate::tables::dead_end_sets(line);
    for s in &line.structures {
        let wires = s
            .wires
            .iter()
            .map(|w| w.label.as_str())
            .chain(s.strings.iter().map(|x| x.wire.as_str()))
            .chain(["no such wire point"]);
        for w in wires {
            assert_eq!(
                crate::tables::is_dead_end(&ends, s, w),
                line.is_dead_end(s, w),
                "{at}: {} {w}",
                s.id
            );
        }
    }
}

fn routes(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// The example line: every route, each route alone; the sections each in
/// their own cases; after an edit (the styles kept made again).
#[test]
fn lists_and_wires_equal_the_searched_on_the_example_line() {
    let mut m = synthetic();
    same_dead_ends(&m.line, "example");
    let mut rows = 0;
    for chosen in [&[][..], &["main"], &["branch"]] {
        m.set_work_routes(routes(chosen));
        let at = format!("example, routes {chosen:?}");
        rows += same_rows(&m, usize::MAX, &at);
        same_wires(&mut m, usize::MAX, &at);
    }
    assert!(rows > 500, "{rows} rows");
    // Each section in its own cases (the case "Each section's own case").
    m.set_work_routes(routes(&[]));
    m.cases_shown = model::CasesShown::PerSection;
    same_rows(&m, usize::MAX, "example, each section's own case");
    same_wires(&mut m, usize::MAX, "example, each section's own case");
    m.cases_shown = model::CasesShown::AllSections;
    // The line changed: the styles kept follow it.
    let id = m.line.sections[0].id.clone();
    let before = m
        .wire_styles(&m.line, m.section_display.coloring)
        .section(&id);
    let s = m.line.sections[0].clone();
    m.line.sections[0].color = Some("#123456".into());
    m.line_version += 1;
    let after = m
        .wire_styles(&m.line, m.section_display.coloring)
        .section(&id);
    assert_ne!(before, after);
    assert_eq!(after.color, [0x12, 0x34, 0x56]);
    same_wires(&mut m, usize::MAX, "example, a colour changed");
    m.line.sections[0] = s;
    m.line_version += 1;
}

/// A generated country of several routes (lines sharing towers, jumpers,
/// taps): every route, one route, two routes.
#[test]
fn lists_and_wires_equal_the_searched_on_a_country() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-lookups-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("country.ohl");
    std::fs::remove_file(&file).ok();
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons: 300,
        ..Default::default()
    })
    .expect("a country");
    ohl_synth::project::write_project(&country, &file, "synth").expect("written");
    let mut m = model::load(
        model::Sources {
            file: file.clone(),
            library: Some(root().join("libraries/cables")),
            point_budget: 0,
            corridor: 60.0,
            ..Default::default()
        },
        &|_| {},
    )
    .expect("the country");
    m.ensure_solved(0);
    assert!(m.line.routes.len() >= 2, "{} routes", m.line.routes.len());
    same_dead_ends(&m.line, "country");
    let ids: Vec<String> = m.line.routes.iter().map(|r| r.id.clone()).collect();
    for chosen in [
        vec![],
        vec![ids[0].clone()],
        vec![ids[0].clone(), ids[1].clone()],
    ] {
        m.set_work_routes(chosen.iter().cloned().collect());
        let at = format!("country, routes {chosen:?}");
        let rows = same_rows(&m, 1, &at);
        assert!(rows > 100, "{at}: {rows} rows");
        // (Searched, the wires take seconds a case: the first case, with
        // one route chosen — faded and hidden others.)
        if chosen.len() == 1 {
            same_wires(&mut m, 1, &at);
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}
