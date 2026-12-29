// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The Tables page's row cache: the rows shown are the rows built, and
//! are built again when the line, a solution or the settings change; a
//! benchmark of the page's frames (ignored by default).

use eframe::egui;

use super::*;

/// One frame of table `kind` drawn headless; how long the page took.
fn frame(
    ctx: &egui::Context,
    page: &mut TablePage,
    kind: TableKind,
    model: &Model,
    palette: &mut crate::color_tool::Palette,
    preview: &mut crate::preview3d::Preview,
) -> std::time::Duration {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600.0, 1000.0),
        )),
        ..Default::default()
    };
    let mut took = std::time::Duration::ZERO;
    let mut out = ctx.run_ui(input, |ui| {
        let mut tools = TableTools {
            palette,
            rs: None,
            preview,
        };
        let t = std::time::Instant::now();
        let _ = page.ui(ui, kind, model, 0, &Selection::None, &mut tools);
        took = t.elapsed();
    });
    // No renderer: the textures are not uploaded.
    out.textures_delta.clear();
    took
}

fn cells(rows: &[Row]) -> Vec<(String, Vec<String>)> {
    rows.iter()
        .map(|r| (r.key.clone(), r.cells.clone()))
        .collect()
}

/// The rows kept are those built; an edit of the line, a weather case
/// solved again and another weather case shown build them again.
#[test]
fn cached_rows_follow_the_model() {
    let mut model = crate::tests::synthetic();
    let ctx = egui::Context::default();
    let mut palette = crate::color_tool::Palette::default();
    let mut preview = crate::preview3d::Preview::default();
    for kind in TableKind::ALL {
        let mut page = TablePage::default();
        frame(&ctx, &mut page, kind, &model, &mut palette, &mut preview);
        assert_eq!(
            cells(&page.cached_rows(kind, &model, 0)),
            cells(&kind.rows(&model, 0)),
            "{kind:?}"
        );
    }
    let mut page = TablePage::default();
    let kind = TableKind::Structures;
    let first = page.cached_rows(kind, &model, 0);
    // Nothing changed: the same rows, not built again.
    assert!(Arc::ptr_eq(&first, &page.cached_rows(kind, &model, 0)));
    // The line changed.
    model.line.structures[0].position[2] += 1.0;
    model.line_version += 1;
    let moved = page.cached_rows(kind, &model, 0);
    assert!(!Arc::ptr_eq(&first, &moved));
    assert_eq!(cells(&moved), cells(&kind.rows(&model, 0)));
    // A weather case solved again (the line as it was): sections' results.
    let kind = TableKind::Sections;
    let before = page.cached_rows(kind, &model, 0);
    let case = model.cases[0].case.clone();
    model.cases[0] = crate::model::Solved::new(&model.line, &model.library, case).into();
    assert!(!Arc::ptr_eq(&before, &page.cached_rows(kind, &model, 0)));
    // Another case.
    let again = page.cached_rows(kind, &model, 0);
    if model.cases.len() > 1 {
        assert!(!Arc::ptr_eq(&again, &page.cached_rows(kind, &model, 1)));
        assert_eq!(
            cells(&page.cached_rows(kind, &model, 1)),
            cells(&kind.rows(&model, 1))
        );
    }
}

/// The page's frames per table on the synthetic example (median of 60;
/// release build: `cargo test --release -p ohl-app --bin ohl-design
/// tables_frame_benchmark -- --ignored --nocapture`).
#[test]
#[ignore]
fn tables_frame_benchmark() {
    let model = crate::tests::synthetic();
    let ctx = egui::Context::default();
    let mut palette = crate::color_tool::Palette::default();
    let mut preview = crate::preview3d::Preview::default();
    println!("table | rows | median frame | slowest");
    for kind in TableKind::ALL {
        let mut page = TablePage::default();
        for _ in 0..5 {
            frame(&ctx, &mut page, kind, &model, &mut palette, &mut preview);
        }
        let mut t: Vec<std::time::Duration> = (0..60)
            .map(|_| frame(&ctx, &mut page, kind, &model, &mut palette, &mut preview))
            .collect();
        t.sort();
        println!(
            "{} | {} | {:.3} ms | {:.3} ms",
            kind.title(),
            kind.rows(&model, 0).len(),
            t[30].as_secs_f64() * 1e3,
            t[59].as_secs_f64() * 1e3
        );
    }
}

/// An invented line of 20 routes, each with parameters of its own, and `n`
/// jumpers: one at each tower, from a section ending there to one starting.
fn with_jumpers(n: usize) -> ohl_line::Line {
    let mut line = ohl_line::Line::clone(&crate::tests::synthetic().line);
    let point = |k: usize, set: u32| ohl_line::SectionPoint::new(format!("T{k}"), set);
    let tower = line.structures[2].clone();
    line.structures = (0..=n)
        .map(|k| {
            let mut s = tower.clone();
            s.id = format!("T{k}");
            s.routes = vec![format!("R{}", k * 20 / (n + 1))];
            s
        })
        .collect();
    let section = line.sections[0].clone();
    line.sections = (0..n)
        .map(|k| {
            let mut s = section.clone();
            s.id = format!("S{k}");
            s.points = vec![point(k, 2), point(k + 1, 1)];
            s
        })
        .collect();
    let mut jumper = line.jumpers[0].clone();
    (jumper.stiffness_factor, jumper.angle_from_deg) = (None, None);
    line.jumpers = (1..=n)
        .map(|k| {
            let mut j = jumper.clone();
            j.id = format!("J{k}");
            j.from = ohl_line::JumperEnd::Wire(point(k, 1));
            j.to = ohl_line::JumperEnd::Wire(point(k, 2));
            j
        })
        .collect();
    let own = line.parameters();
    line.routes = (0..20)
        .map(|r| {
            let mut route = ohl_line::Route::new(&format!("R{r}"), &format!("R{r}"));
            let mut p = own.clone();
            p.defaults.jumper_exit_angle_deg += f64::from(r);
            route.parameters = (r > 0).then_some(p);
            route
        })
        .collect();
    line
}

/// `line` with half of its routes under a library set of their own, that reads
/// the jumpers' wire type as `other`.
fn with_wire_libraries(line: &ohl_line::Line, other: &str) -> ohl_line::Line {
    use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
    let mut line = line.clone();
    let own = line.jumpers[0].cable.clone();
    line.route_libraries = Arc::new(RouteLibraries {
        sets: vec![RouteLibrary {
            routes: (0..10).map(|r| format!("R{r}")).collect(),
            entries: [("cables".to_owned(), [(own, other.to_owned())].into())].into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    });
    line
}

/// The stiffness in each row of the Jumpers table is of the wire type its
/// route's library set reads for the jumper.
#[test]
fn a_jumpers_row_is_of_its_routes_wire_type() {
    let other = "us-acsr-hawk";
    let mut m = crate::tests::synthetic();
    m.line = with_wire_libraries(&with_jumpers(40), other).into();
    let rows = TableKind::Jumpers.rows(&m, 0);
    let ei = TableKind::Jumpers.column("EI N·m²");
    let mut of_other = 0;
    for (row, j) in rows.iter().zip(&m.line.jumpers) {
        let wire = m.line.jumper_wire(&j.id).unwrap();
        of_other += usize::from(wire == other);
        let cable = m.library.get(&wire).unwrap();
        let (own, _) = m.jumper_defaults(j);
        let right = ohl_line::jumper::jumper_bending_stiffness(j, cable, &own);
        assert_eq!(row.cells[ei], format!("{right:.1}"), "{}", j.id);
    }
    assert!(of_other > 10 && of_other < 30, "{of_other}");
}

/// The numbers of jumpers in the environment variable `name`, else `or`.
fn sizes(name: &str, or: &str) -> Vec<usize> {
    let given = std::env::var(name).unwrap_or_else(|_| or.to_owned());
    given
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect()
}

/// How long the Jumpers table's rows take on a line with parameters per route,
/// and the parts that look a jumper up: `cargo test --profile bench-fast
/// -p ohl-app --bin ohl-design jumpers_table_rows -- --ignored --nocapture`
/// (JUMPERS: how many, 5000,15000,45000; LIBRARIES: how many where half of the
/// routes have a wire library of their own, 15000).
#[test]
#[ignore = "measurement: run optimised with --ignored --nocapture"]
fn jumpers_table_rows() {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    for n in sizes("LIBRARIES", "15000") {
        let mut m = crate::tests::synthetic();
        m.line = with_wire_libraries(&with_jumpers(n), "us-acsr-hawk").into();
        let t = std::time::Instant::now();
        std::hint::black_box(m.line.route_wires());
        let once = ms(t);
        let t = std::time::Instant::now();
        assert_eq!(TableKind::Jumpers.rows(&m, 0).len(), n);
        println!(
            "{n} jumpers, wire libraries per route: the rows {:.0} ms; the line's wires once {once:.1} ms",
            ms(t)
        );
    }
    for n in sizes("JUMPERS", "5000,15000,45000") {
        let mut m = crate::tests::synthetic();
        m.line = with_jumpers(n).into();
        let t = std::time::Instant::now();
        std::hint::black_box(m.jumper_defaults(&m.line.jumpers[0]));
        let sets = ms(t);
        let t = std::time::Instant::now();
        assert_eq!(TableKind::Jumpers.rows(&m, 0).len(), n);
        let rows = ms(t);
        let defaults = || {
            let t = std::time::Instant::now();
            for j in &m.line.jumpers {
                std::hint::black_box(m.jumper_defaults(j));
            }
            ms(t)
        };
        let (within, outside) = (m.line_indexed(defaults), defaults());
        let t = std::time::Instant::now();
        for j in &m.line.jumpers {
            std::hint::black_box(m.line.jumper_wire(&j.id));
        }
        println!(
            "{n} jumpers: the rows {rows:.0} ms; of them the routes' values {within:.1} ms (outside \
             the lookups {outside:.0} ms), the wires {:.0} ms; the sets made once {sets:.1} ms",
            ms(t)
        );
    }
}
