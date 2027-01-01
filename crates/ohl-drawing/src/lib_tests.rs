// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use ohl_core::units::Temperature;
use ohl_line::AlignmentPoint;
use ohl_line::route::point_at;
use ohl_weather::WeatherCase;
use std::path::Path;

pub(crate) fn solved() -> (Line, Vec<SectionShape>, Vec<JumperShape>, Terrain) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line");
    let line = Line::load(&root.join("synthetic-line.ohl.json")).unwrap();
    let library = ohl_cables::Library::load(&root.join("../../libraries/cables")).unwrap();
    let case = WeatherCase::still("t", Temperature::from_celsius(15.0));
    let shapes: Vec<_> = ohl_line::solve::solve_line(&line, &library, &case)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let jumpers: Vec<_> = ohl_line::jumper::solve_jumpers(&line, &library, &case, &shapes)
        .into_iter()
        .map(Result::unwrap)
        .collect();
    let terrain = Terrain::load(&root.join("synthetic-survey.csv")).unwrap();
    (line, shapes, jumpers, terrain)
}

/// The main route of the synthetic line, drawn with `options`.
pub(crate) fn main_route(options: &Options) -> RouteDrawing {
    let (line, shapes, jumpers, terrain) = solved();
    let routes = line.alignment_views();
    build(
        &line,
        &routes[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        options,
    )
    .unwrap()
}

/// The wires not solved: named for the sheet, each with why for the
/// messages, and warned about on the first sheet and the continuous drawing.
#[test]
fn the_wires_not_drawn_are_warned_about() {
    let failed = |n: usize| -> Vec<(String, String)> {
        (0..n)
            .map(|k| (format!("S{k}"), "no balance".to_owned()))
            .collect()
    };
    assert_eq!(not_drawn("before", "hot", &[]), None);
    let (sheet, said) = not_drawn("before", "hot", &failed(2)).unwrap();
    assert_eq!(
        sheet,
        "NOT ALL DRAWN: before, wires not solved in hot: S0, S1"
    );
    assert!(
        said.starts_with(&sheet) && said.contains("S1: no balance"),
        "{said}"
    );
    let (many, _) = not_drawn("before", "hot", &failed(12)).unwrap();
    assert!(many.ends_with("S9 and 2 more"), "{many}");
    let o = Options::default();
    let mut d = main_route(&o);
    d.not_drawn = vec![said.clone()];
    assert!(warnings_of(&d, &o).contains(&said));
    let first = &sheets(&d, &o, &page_format("A1").unwrap())[0];
    assert!(first.warnings.contains(&said), "{:?}", first.warnings);
}

/// An existing line drawn with the project: what the project keeps
/// stays existing, what it does not (a structure moved, the wires on
/// it) goes to the template's `removed` role; without `removed`
/// nothing is split.
#[test]
fn existing_parts_the_project_removes_go_to_removal() {
    let t = template::SheetTemplate::parse(
        "format = \"ohl-sheet-template\"\nversion = 1\n\
             [roles.existing]\nremoved = \"removal\"\n[roles.removal]\ncolour = \"#ff8000\"\n",
        None,
        &[],
    )
    .unwrap();
    let o = Options {
        role: Some("project".into()),
        ..Options::default()
    }
    .with_template(Arc::new(t));
    let (line, shapes, jumpers, _) = solved();
    let mut d = main_route(&o);
    d.set_case("t");
    // The existing line: the whole line. The project: its second
    // structure 20 m away and its first section gone.
    d.add_version(
        &line,
        &shapes,
        &jumpers,
        "before",
        "existing",
        "{name}",
        40.0,
        ("t", None),
    );
    let mut project = line.clone();
    let moved = project.structures[1].id.clone();
    project.structures[1].position[0] += 20.0;
    let dropped = shapes[0].section.clone();
    let project_shapes: Vec<_> = shapes[1..].to_vec();
    let mut whole = d.clone();
    whole.split_removed(&Options::default(), &[]);
    assert_eq!(whole.versions.len(), 1, "no `removed`: drawn whole");
    d.split_removed(&o, &[("t", &project, &project_shapes, &jumpers)]);
    let role = |r: &str| d.versions.iter().find(|v| v.role == r).unwrap();
    let (kept, gone) = (role("existing"), role("removal"));
    assert_eq!(
        gone.structures
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [moved.as_str()]
    );
    assert!(kept.structures.iter().all(|m| m.id != moved));
    assert!(!kept.structures.is_empty());
    assert!(!kept.wires.is_empty());
    assert!(!gone.wires.is_empty());
    assert!(
        gone.wires
            .iter()
            .all(|w| w.label.contains(&format!(" {dropped} span")))
    );
    // The same line as existing: everything kept.
    let mut same = main_route(&o);
    same.add_version(
        &line,
        &shapes,
        &jumpers,
        "same",
        "existing",
        "{name}",
        40.0,
        ("t", None),
    );
    same.split_removed(&o, &[("t", &line, &shapes, &jumpers)]);
    assert_eq!(same.versions.len(), 1);
}

/// Isoclearance lines along the route on their own layer, cut at the
/// line width like the wires; alone in model space for DXF.
#[test]
fn isoclearance_lines_on_their_layer() {
    let o = Options::default();
    let mut d = main_route(&o);
    let line: Vec<Point> = (0..=20)
        .map(|k| {
            let p = point_at(&d.centreline, 10.0 * k as f64, 15.0);
            [p[0], p[1], 500.0]
        })
        .collect();
    d.set_isoclearance(&[(10.0, line)], 40.0);
    let iso = &d.isoclearance[0];
    assert_eq!(iso.label, "isoclearance 10 m");
    assert_eq!(iso.color, isoclearance_color(10.0, 40.0));
    assert!((iso.points[3][0] - 30.0).abs() < 1e-6 && (iso.points[3][1] - 15.0).abs() < 1e-6);
    let plan = crate::layout::plan_model(&d, &o);
    assert!(
        plan.items
            .iter()
            .any(|i| matches!(i, model::Item::Path(p) if p.layer == model::Layer::Isoclearance))
    );
    // 15 m off the centreline: beyond a line width of 10 m.
    assert!(d.shown(10.0).isoclearance.is_empty());
    assert_eq!(d.shown(20.0).isoclearance.len(), 1);
    let text = dxf::write(&isoclearance_model(
        &[(10.0, vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]])],
        40.0,
        2000.0,
    ));
    assert!(text.contains("OHL_ISOCLEARANCE"));
    assert_eq!(isoclearance_color(0.0, 40.0), "#d03030");
    assert_eq!(isoclearance_color(40.0, 40.0), "#2a9d8f");
}

#[test]
fn a_connection_beside_the_line_keeps_the_spans_along_it() {
    // A connection 80 m right of the main alignment between T1 and T2
    // (on the route because it gives it), a short span from T1 down to
    // it: T1–T2 stays a span of the profile, the span to the
    // connection is drawn too, projected.
    let (mut line, mut shapes, jumpers, _) = solved();
    let mut c = line.structure("T1").unwrap().clone();
    c.id = "C1".into();
    c.position = [150.0, -80.0, 490.0];
    c.points.clear();
    c.members.clear();
    c.routes = vec!["main".into()];
    line.structures.push(c);
    let s1 = line.sections.iter().find(|s| s.id == "S1").unwrap();
    let mut sc = s1.clone();
    sc.id = "SC".into();
    sc.points.truncate(2);
    sc.points[1].structure = "C1".into();
    line.sections.push(sc);
    let mut shape = shapes.iter().find(|s| s.section == "S1").unwrap().clone();
    shape.section = "SC".into();
    shape.spans.truncate(1);
    let from = shape.spans[0].points[0];
    shape.spans[0].points = (0..=20)
        .map(|k| {
            let t = f64::from(k) / 20.0;
            [
                from[0] + t * (150.0 - from[0]),
                from[1] + t * (-80.0 - from[1]),
                from[2] + t * (500.0 - from[2]) - 4.0 * t * (1.0 - t),
            ]
        })
        .collect();
    shapes.push(shape);
    let views = line.alignment_views();
    let main = &views[0];
    assert_eq!(main.structures[..3], ["T1", "C1", "T2"]);
    assert_eq!(main.away, ["C1"]);
    assert!(main.consecutive("T1", "T2") && !main.consecutive("T1", "C1"));
    let d = build(
        &line,
        main,
        &shapes,
        &jumpers,
        None,
        &[],
        &Options::default(),
    )
    .unwrap();
    // Every span of S1 along the route, T1–T2 too.
    let s1: Vec<&Trace> = d
        .wires
        .iter()
        .filter(|w| w.label.starts_with("S1"))
        .collect();
    assert_eq!(s1.len(), 4);
    assert!(
        s1.iter().any(|w| w.label.starts_with("S1 span 0 ")
            && w.points[0][0].abs() < 10.0
            && (w.points.last().unwrap()[0] - 310.0).abs() < 5.0),
        "{:?}",
        s1.iter()
            .map(|w| (w.label.clone(), w.points[0], *w.points.last().unwrap()))
            .collect::<Vec<_>>()
    );
    // The connection: at its station, 80 m right; its span ends there.
    let m = d.structures.iter().find(|m| m.id == "C1").unwrap();
    assert!((m.station - 150.0).abs() < 1e-6 && (m.offset - 80.0).abs() < 1e-6);
    let to_c: Vec<&Trace> = d
        .wires
        .iter()
        .filter(|w| w.label.starts_with("SC"))
        .collect();
    assert_eq!(to_c.len(), 1);
    let end = to_c[0].points.last().unwrap();
    assert!((end[0] - 150.0).abs() < 1e-6 && (end[1] - 80.0).abs() < 1e-6);
}

#[test]
fn a_crossing_line_under_a_span_keeps_the_span() {
    // Another line's structure 3 m beside the alignment under T1–T2,
    // none of its own spans along it: not on the alignment (decided
    // 2026-10-31: only structures at its points, or reached along it
    // by a span of the line); T1–T2 follow each other in the run and
    // are drawn, the structure too (within the line width).
    let (mut line, shapes, jumpers, _) = solved();
    let mut c = line.structure("T1").unwrap().clone();
    c.id = "X1".into();
    c.position = [150.0, -3.0, 480.0];
    c.points.clear();
    c.members.clear();
    line.structures.push(c);
    let views = line.alignment_views();
    let main = &views[0];
    assert_eq!(main.structures[..3], ["T1", "T2", "T3"]);
    assert!(main.away.is_empty());
    assert!(main.consecutive("T1", "T2") && main.along(&line, "T1", "T2"));
    let stations = main.stations(&line).unwrap();
    assert!((stations[0].ahead_span - 310.0).abs() < 1e-6);
    let d = build(
        &line,
        main,
        &shapes,
        &jumpers,
        None,
        &[],
        &Options::default(),
    )
    .unwrap();
    let s1: Vec<&Trace> = d
        .wires
        .iter()
        .filter(|w| w.label.starts_with("S1"))
        .collect();
    assert_eq!(s1.len(), 4);
    assert!(s1.iter().any(|w| w.label.starts_with("S1 span 0 ")));
    assert!(d.structures.iter().any(|m| m.id == "X1" && m.away));
}

#[test]
fn structures_and_spans_within_the_line_width_are_drawn() {
    // A crossing line's two structures 20 m and 60 m left of T1–T2 (not
    // on the route: no route of their own, beyond 5 m), a span between
    // them: the nearer drawn, not on the route's sags, the span cut at
    // the line width; T1–T2 still drawn.
    let (mut line, mut shapes, jumpers, _) = solved();
    for (id, y) in [("X1", 20.0), ("X2", 60.0)] {
        let mut c = line.structure("T1").unwrap().clone();
        c.id = id.into();
        c.position = [150.0, y, 490.0];
        c.points.clear();
        c.members.clear();
        line.structures.push(c);
    }
    let mut sc = line.sections.iter().find(|s| s.id == "S1").unwrap().clone();
    sc.id = "SX".into();
    sc.points.truncate(2);
    sc.points[0].structure = "X1".into();
    sc.points[1].structure = "X2".into();
    line.sections.push(sc);
    let mut shape = shapes.iter().find(|s| s.section == "S1").unwrap().clone();
    shape.section = "SX".into();
    shape.spans.truncate(1);
    shape.spans[0].points = (0..=20)
        .map(|k| [150.0, 20.0 + 2.0 * f64::from(k), 500.0])
        .collect();
    shapes.push(shape);
    let views = line.alignment_views();
    let main = &views[0];
    assert!(!main.structures.iter().any(|s| s.starts_with('X')));
    let o = Options::default();
    let d = build(&line, main, &shapes, &jumpers, None, &[], &o).unwrap();
    let x1 = d.structures.iter().find(|m| m.id == "X1").unwrap();
    assert!(x1.beside && x1.away && (x1.offset + 20.0).abs() < 1e-6);
    assert!(!d.structures.iter().any(|m| m.id == "X2"));
    let shown = d.shown(o.plan_half_width);
    let sx: Vec<&Trace> = shown
        .wires
        .iter()
        .filter(|w| w.label.starts_with("SX"))
        .collect();
    assert_eq!(sx.len(), 1);
    assert!(sx[0].points.iter().all(|p| p[1].abs() <= 40.0 + 1e-6));
    assert_eq!(
        shown
            .wires
            .iter()
            .filter(|w| w.label.starts_with("S1 "))
            .count(),
        4
    );
}

/// A square tower 4 m wide and 30 m tall at T2 (its four legs and a
/// crossarm 12 m across), in project coordinates.
fn tower(line: &Line, id: &str) -> Option<Vec<Vec<Point>>> {
    let p = line.structure(id)?.position;
    let at = |x: f64, y: f64, z: f64| [p[0] + x, p[1] + y, p[2] + z];
    let mut lines: Vec<Vec<Point>> = [(-2.0, -2.0), (2.0, -2.0), (2.0, 2.0), (-2.0, 2.0)]
        .iter()
        .map(|&(x, y)| vec![at(x, y, 0.0), at(0.3 * x, 0.3 * y, 30.0)])
        .collect();
    lines.push(vec![at(-6.0, 0.0, 30.0), at(6.0, 0.0, 30.0)]);
    Some(lines)
}

#[test]
fn members_replace_the_symbol_on_their_own_layer() {
    use crate::model::{Item, Layer};
    let (line, shapes, jumpers, terrain) = solved();
    let options = Options::default();
    let routes = line.alignment_views();
    let plain = build(
        &line,
        &routes[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &options,
    )
    .unwrap();
    // Level 1 everywhere (no members given): the drawings as before.
    let mut level1 = plain.clone();
    level1.set_members(|_| None);
    assert_eq!(level1, plain);
    assert!(!svg(&plain, &options).contains("OHL_MEMBERS"));
    // T2 with members: drawn on OHL_MEMBERS in the plan and the
    // profile, its symbol (the mast line and the plan square) gone;
    // the others unchanged.
    let mut d = plain.clone();
    d.set_members(|id| (id == "T2").then(|| tower(&line, id)).flatten());
    let t2 = d.structures.iter().find(|m| m.id == "T2").unwrap();
    assert_eq!(t2.members.len(), 5);
    // Along the route: a leg's foot 2 m from T2 at its height.
    let foot = t2.members[0][0];
    assert!((foot[2] - t2.base).abs() < 1e-9);
    assert!(((foot[0] - t2.station).hypot(foot[1] - t2.offset) - 8f64.sqrt()).abs() < 1e-6);
    let flat = |dr: &model::Drawing| -> Vec<model::Item> {
        let mut out = Vec::new();
        let mut stack: Vec<Item> = dr.items.clone();
        while let Some(i) = stack.pop() {
            match i {
                Item::Clip(c) => stack.extend(c.items),
                other => out.push(other),
            }
        }
        out
    };
    let paths = |dr: &model::Drawing, layer: Layer| {
        flat(dr)
            .into_iter()
            .filter(|i| matches!(i, Item::Path(p) if p.layer == layer))
            .count()
    };
    let before = drawing(&plain, &options);
    let after = drawing(&d, &options);
    // Five members in the plan and five in the profile.
    assert_eq!(paths(&before, Layer::Members), 0);
    assert_eq!(paths(&after, Layer::Members), 10);
    // T2's stick drawing (its mast and arm in the example) and its
    // symbols (the plan square, the profile mast) left out.
    let sticks = 2 * t2.sticks.len() + 2;
    assert_eq!(
        paths(&after, Layer::Structures),
        paths(&before, Layer::Structures) - sticks
    );
    let text = after.svg();
    assert_eq!(text.matches(r#"class="OHL_MEMBERS""#).count(), 10);
    // DXF: the layer in the table and the members' entities on it.
    let dxf = crate::dxf::write(&after);
    let pairs = crate::dxf::read_pairs(&dxf).unwrap();
    let on: usize = pairs
        .windows(2)
        .filter(|w| w[0].0 == 0 && w[1] == (8, "OHL_MEMBERS".to_owned()))
        .count();
    assert!(on >= 10, "{on} entities on OHL_MEMBERS");
    // The plan in project coordinates: the members' footprint.
    let plan = plan_model(&d, &options);
    let feet: Vec<[f64; 2]> = plan
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Path(p) if p.layer == Layer::Members => Some(p.points[0]),
            _ => None,
        })
        .collect();
    let p = line.structure("T2").unwrap().position;
    assert_eq!(feet.len(), 5);
    assert!((feet[0][0] - (p[0] - 2.0)).abs() < 1e-9 && (feet[0][1] - (p[1] - 2.0)).abs() < 1e-9);
}

/// A round pole at `id`: 700 mm at the ground, 300 mm at 27 m (a
/// square of four corners stands for its outline: corners on the
/// project axes), in project coordinates, closed.
fn pole(line: &Line, id: &str) -> Option<Vec<Vec<Point>>> {
    let p = line.structure(id)?.position;
    Some(
        [(0.0, 0.35), (27.0, 0.15)]
            .iter()
            .map(|&(z, r)| {
                [(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r), (r, 0.0)]
                    .iter()
                    .map(|&(x, y)| [p[0] + x, p[1] + y, p[2] + z])
                    .collect()
            })
            .collect(),
    )
}

/// Every item of a drawing, clips opened.
fn flat_items(dr: &model::Drawing) -> Vec<model::Item> {
    let mut out = Vec::new();
    let mut stack: Vec<model::Item> = dr.items.clone();
    while let Some(i) = stack.pop() {
        match i {
            model::Item::Clip(c) => stack.extend(c.items),
            other => out.push(other),
        }
    }
    out
}

fn paths_on(dr: &model::Drawing, layer: model::Layer) -> Vec<model::Path> {
    flat_items(dr)
        .into_iter()
        .filter_map(|i| match i {
            model::Item::Path(p) if p.layer == layer => Some(p),
            _ => None,
        })
        .collect()
}

#[test]
fn a_pole_is_drawn_with_its_outline() {
    use crate::model::Layer;
    let (line, shapes, jumpers, terrain) = solved();
    let options = Options::default();
    let routes = line.alignment_views();
    let plain = build(
        &line,
        &routes[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &options,
    )
    .unwrap();
    let mut d = plain.clone();
    d.set_poles(|id| (id == "T3").then(|| pole(&line, id)).flatten());
    let t3 = d.structures.iter().find(|m| m.id == "T3").unwrap();
    assert!(t3.has_body() && t3.members.is_empty());
    assert_eq!(t3.pole.len(), 2);
    let sheet = drawing(&d, &options);
    let on = paths_on(&sheet, Layer::Members);
    // The profile's silhouette (closed, 4 points: both sides at both
    // heights) and the plan's outline at the ground and the top.
    let profile: Vec<_> = on.iter().filter(|p| p.points.len() == 4).collect();
    assert_eq!(on.len(), 3);
    assert!(on.iter().all(|p| p.closed));
    // The silhouette's width at the ground: the outline's extent along
    // the route, at most 0.7 m, at 1:2000 (0.5 mm per m).
    let s = &profile
        .iter()
        .find(|p| p.title.as_deref() == Some("T3"))
        .unwrap();
    let wide = (s.points[0][0] - s.points[3][0]).abs();
    assert!(wide > 0.5 * 0.49 && wide <= 0.5 * 0.7 + 1e-9, "{wide}");
    // Its symbols gone (the profile mast and the plan square): two
    // structure paths fewer.
    let before = drawing(&plain, &options);
    assert_eq!(
        paths_on(&sheet, Layer::Structures).len(),
        paths_on(&before, Layer::Structures).len() - 2
    );
    // In project coordinates: the two outlines.
    let plan = plan_model(&d, &options);
    let rings: Vec<_> = plan
        .items
        .iter()
        .filter(|i| matches!(i, model::Item::Path(p) if p.layer == Layer::Members))
        .collect();
    assert_eq!(rings.len(), 2);
}

/// The elevations on the plan: every structure seen along the line at
/// the horizontal scale, standing perpendicular to the line from its
/// base 10 mm above it, a leader from where it stands; on their own
/// layer, overlaps and the profile warned about.
#[test]
fn elevations_stand_beside_the_line() {
    use crate::model::Layer;
    let (line, ..) = solved();
    let mut options = Options::default();
    let mut d = main_route(&options);
    d.set_members(|id| (id == "T2").then(|| tower(&line, id)).flatten());
    // Off by default: nothing on the layer.
    assert!(paths_on(&drawing(&d, &options), Layer::Elevations).is_empty());
    options.elevations.place = ElevationPlace::Above;
    let sheet = drawing(&d, &options);
    let on = paths_on(&sheet, Layer::Elevations);
    let t2: Vec<_> = on
        .iter()
        .filter(|p| p.title.as_deref() == Some("T2 elevation"))
        .collect();
    // Its four legs and the mast (members), and its strings.
    let strings = d
        .structures
        .iter()
        .find(|m| m.id == "T2")
        .unwrap()
        .strings
        .len();
    assert_eq!(t2.len(), 5 + strings);
    // The leg's foot 2 m right of the axis, 30 m up: at 1:2000 1 mm
    // across, 15 mm up from the base, which is 10 mm above the line.
    let m = d.structures.iter().find(|m| m.id == "T2").unwrap();
    let (_, f, warnings) = layout::continuous(&d, &options);
    assert!(warnings.is_empty(), "{warnings:?}");
    let base = [f.left + (m.station - f.s0) * f.h, f.plan_axis - 10.0];
    let ys: Vec<f64> = t2
        .iter()
        .flat_map(|p| p.points.iter().map(|q| q[1]))
        .collect();
    let lowest = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let highest = ys.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((lowest - base[1]).abs() < 0.5, "{lowest} {base:?}");
    assert!((lowest - highest - 15.0).abs() < 1e-6, "{lowest} {highest}");
    // Every structure has one; leaders dashed.
    for s in &d.structures {
        let title = format!("{} elevation", s.id);
        assert!(
            on.iter().any(|p| p.title.as_deref() == Some(&title)),
            "{title}"
        );
    }
    assert!(on.iter().any(|p| p.title.is_none() && p.pen.dash.is_some()));
    // In every format's layer: DXF and SVG.
    assert!(crate::dxf::write(&sheet).contains("OHL_ELEVATIONS"));
    assert!(sheet.svg().contains(r#"class="OHL_ELEVATIONS""#));
    // Below, far down: the plan panel grows to hold it (it reached
    // into the profile before), no warning.
    options.elevations = Elevations {
        place: ElevationPlace::Below,
        offset_mm: 25.0,
        rotation_deg: 90.0,
        ..Elevations::default()
    };
    let w = warnings_of(&d, &options);
    assert!(w.is_empty(), "{w:?}");
    let (_, f, _) = layout::continuous(&d, &options);
    assert!(
        f.plan_top + f.plan_h >= f.plan_axis + 25.0 + 15.0,
        "{}",
        f.plan_h
    );
    assert!(
        paths_on(&drawing(&d, &options), Layer::Elevations)
            .iter()
            .any(|p| p.title.as_deref() == Some("T2 elevation"))
    );
    // A structure 3 m from T2 (a connection beside it): their
    // elevations overlap, warned about (no warning above without it).
    options.elevations.place = ElevationPlace::Above;
    assert!(warnings_of(&d, &options).is_empty());
    let mut close = d.clone();
    let mut twin = m.clone();
    twin.id = "T2b".into();
    twin.station += 3.0;
    close.structures.push(twin);
    let w = warnings_of(&close, &options);
    assert!(w.iter().any(|w| w.contains("T2 and T2b overlap")), "{w:?}");
    // On sheets too.
    let s = sheets(&close, &options, &page_format("A3").unwrap());
    assert!(
        s.iter()
            .any(|s| s.warnings.iter().any(|w| w.contains("overlap")))
    );
    // Lying along the line (0°): its height along the route.
    options.elevations.rotation_deg = 0.0;
    let on = paths_on(&drawing(&d, &options), Layer::Elevations);
    let xs: Vec<f64> = on
        .iter()
        .filter(|p| p.title.as_deref() == Some("T2 elevation"))
        .flat_map(|p| p.points.iter().map(|q| q[0]))
        .collect();
    let span = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max)
        - xs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!((span - 15.0).abs() < 1e-6, "{span}");
}

/// The elevations as stick figures with their heights: a schematic
/// figure (mast, an arm out to each point, the strings) even where
/// members exist; the chain of heights base → arms → top on one side,
/// one line per arm on the other (its height, its vertical strings'
/// lengths, near-equal ones as one range), the texts of a column never
/// closer than their spacing.
#[test]
fn elevations_as_stick_figures_carry_their_heights() {
    let (line, ..) = solved();
    let mut options = Options::default();
    let mut d = main_route(&options);
    d.set_members(|id| (id == "T2").then(|| tower(&line, id)).flatten());
    // T2: arms at 20 and 28 m (two points each), a vertical string of
    // 3 m and one of 3.02 m at 28 m, a strain string (along the line)
    // at 20 m, the top at 32 m.
    let m = d.structures.iter_mut().find(|m| m.id == "T2").unwrap();
    let (st, off, base) = (m.station, m.offset, m.base);
    m.top = base + 32.0;
    m.attachments = vec![
        [st, off - 4.0, base + 20.0],
        [st, off + 4.0, base + 20.0],
        [st, off - 5.0, base + 28.0],
        [st, off + 5.0, base + 28.0],
        [st, off, base + 32.0],
    ];
    let string = |u: f64, z: f64, along: f64, drop: f64, length: f64| StringMark {
        label: String::new(),
        top: [st, off + u, base + z],
        bottom: [st + along, off + u, base + z - drop],
        length,
        suspension: along == 0.0,
    };
    m.strings = vec![
        string(-5.0, 28.0, 0.0, 3.0, 3.0),
        string(5.0, 28.0, 0.0, 3.02, 3.02),
        string(4.0, 20.0, 4.0, 0.3, 4.0),
    ];
    m.sticks.clear();
    options.elevations = Elevations {
        place: ElevationPlace::Above,
        labels: ElevationLabels::parse(&["dimensions", "arm_heights", "string_length"]).unwrap(),
        stick: true,
        ..Elevations::default()
    };
    let all = elevations(&d, &options);
    let e = all.iter().find(|e| e.id == "T2").unwrap();
    // Mast, 4 arms (the top point on the mast: none), 3 strings.
    assert_eq!(e.lines.len(), 1 + 4 + 3);
    let texts: Vec<&str> = e.labels.iter().map(|l| l.1.as_str()).collect();
    // The chain: 20 m to the first arm, 8 m between, 4 m to the top.
    for t in ["20.00 m", "8.00 m", "4.00 m"] {
        assert!(texts.contains(&t), "{t}: {texts:?}");
    }
    // One line per arm; the strain string not written.
    assert!(texts.contains(&"28.00 m, string 3.00–3.02 m"), "{texts:?}");
    assert!(texts.contains(&"20.00 m"), "{texts:?}");
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("4.00 m,") || t.contains("string 4"))
    );
    // A column's texts never closer than 1.2 × their size on paper.
    let plan_k = 1000.0
        / options
            .plan_offset_scale
            .unwrap_or(options.horizontal_scale);
    let mut ys: Vec<f64> = e
        .labels
        .iter()
        .filter(|l| l.2 == crate::model::Anchor::Start)
        .map(|l| l.0[1] * plan_k)
        .collect();
    ys.sort_by(f64::total_cmp);
    for w in ys.windows(2) {
        assert!(
            w[1] - w[0] >= 1.2 * options.elevations.text_size - 1e-9,
            "{ys:?}"
        );
    }
    // The chain and its 4 ticks, and a leader to the 28 m arm's line
    // (pushed down clear of the 32 m one, 2 mm above it on paper):
    // thin lines of their own.
    assert_eq!(e.dims.len(), 1 + 4 + 1);
    // Without the option: the members again.
    options.elevations.stick = false;
    let e = elevations(&d, &options)
        .into_iter()
        .find(|e| e.id == "T2")
        .unwrap();
    // (And its 3 strings.)
    assert_eq!(e.lines.len(), tower(&line, "T2").unwrap().len() + 3);
}

/// The stringing tension of each tension section: one stretch per
/// section's ends, each circuit's lowest and highest horizontal
/// tension (the earth wires last), written by the `stringing` band.
#[test]
fn the_stringing_band_writes_each_tension_section() {
    use crate::template::CasesSpec;
    let (line, shapes, ..) = solved();
    let options = Options::default();
    let mut d = main_route(&options);
    d.set_stringing(&line, &shapes, "10 °C");
    assert!(!d.stringing.is_empty());
    for s in &d.stringing {
        assert!(s.to > s.from);
        assert_eq!(s.case, "10 °C");
        for (_, lo, hi) in &s.tensions {
            assert!(*lo > 0.0 && hi >= lo, "{s:?}");
        }
        // The earth wires (no system) last.
        let earth: Vec<bool> = s.tensions.iter().map(|t| t.0.is_none()).collect();
        assert!(earth.windows(2).all(|w| !w[0] || w[1]), "{s:?}");
    }
    // A section's spans give the range.
    let sec = &line.sections[0];
    let shape = shapes.iter().find(|s| s.section == sec.id).unwrap();
    let hs: Vec<f64> = shape.spans.iter().map(|s| s.horizontal_tension).collect();
    let lo = hs.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(d.stringing.iter().any(|s| {
        s.tensions
            .iter()
            .any(|t| t.0 == sec.system && t.1 <= lo + 1e-9)
    }));
    // Drawn on a sheet by a stringing band: in kN.
    let mut t = SheetTemplate::builtin();
    t.bands.push(
        toml::from_str("kind = \"stringing\"\nheight = \"10 mm\"\nlabel = \"Stringing\"").unwrap(),
    );
    let o = Options {
        template: Arc::new(t),
        ..Options::default()
    };
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    assert!(
        s.iter().any(|x| x.svg().contains(" kN")),
        "no tension written"
    );
    // The cases by name or by temperature (still, no ice).
    let cases = vec![
        ("cold".to_owned(), -20.0, true),
        ("windy 10".to_owned(), 10.0, false),
        ("ten".to_owned(), 10.0, true),
    ];
    assert_eq!(CasesSpec::pick("cold", &cases), Some(0));
    assert_eq!(CasesSpec::pick("10 °C", &cases), Some(2));
    assert_eq!(CasesSpec::pick("10°C", &cases), Some(2));
    assert_eq!(CasesSpec::pick("80 °C", &cases), None);
}

/// The sag of each span per circuit: the largest of its wires'
/// (the solver's), written by a `sag` band row and, with
/// `[sag_labels]`, under each circuit's lowest wire at mid-span.
#[test]
fn the_sags_are_given_per_span_and_circuit() {
    let (line, shapes, ..) = solved();
    let mut d = main_route(&Options::default());
    d.set_sags(&line, &shapes);
    assert!(!d.sags.is_empty());
    for sp in &d.sags {
        assert!(sp.to > sp.from);
        for (circuit, sag, mid) in &sp.sags {
            // One of the circuit's spans' own sags (the largest there).
            let of_circuit = shapes
                .iter()
                .filter(|s| {
                    line.sections
                        .iter()
                        .find(|x| x.id == s.section)
                        .is_some_and(|x| &x.system == circuit)
                })
                .flat_map(|s| &s.spans)
                .any(|x| x.sag == *sag);
            assert!(*sag > 0.0 && of_circuit, "{sp:?}");
            assert!((mid[0] - 0.5 * (sp.from + sp.to)).abs() < 1e-9);
        }
    }
    let first = d.sags[0].sags[0].1;
    let mut t = SheetTemplate::builtin();
    t.bands
        .push(toml::from_str("kind = \"sag\"\nheight = \"8 mm\"\nlabel = \"Sag (m)\"").unwrap());
    t.sag_labels = toml::from_str("show = true\nlabel = \"f = {sag} m\"").unwrap();
    let o = Options {
        template: Arc::new(t),
        ..Options::default()
    };
    let svg: String = sheets(&d, &o, &page_format("A1").unwrap())
        .iter()
        .map(Sheet::svg)
        .collect();
    assert!(
        svg.contains(&format!(">{first:.2}<")),
        "the band row's value"
    );
    assert!(svg.contains(&format!(">f = {first:.2} m<")), "the label");
    // Not asked for: neither.
    let plain: String = sheets(&d, &Options::default(), &page_format("A1").unwrap())
        .iter()
        .map(Sheet::svg)
        .collect();
    assert!(!plain.contains(">f = "));
}

/// The stringing table: one row per tension section on the sheet and
/// circuit, from its first structure along the route to its last,
/// with the tension in kN; in the bottom row or above the title block;
/// too few rows: the last says how many are left out, and a warning.
#[test]
fn the_stringing_table_lists_the_sections_on_the_sheet() {
    let (line, shapes, ..) = solved();
    let mut d = main_route(&Options::default());
    d.set_stringing(&line, &shapes, "10 °C");
    for s in &d.stringing {
        let at = |id: &str| d.structures.iter().find(|m| m.id == id).unwrap().station;
        assert!(at(&s.from_structure) < at(&s.to_structure), "{s:?}");
    }
    let first = d.stringing[0].clone();
    // Without a phase column a row per circuit (its phases in one
    // cell), with one a row per phase.
    let rows: usize = d
        .stringing
        .iter()
        .map(|s| {
            let mut c: Vec<&Option<String>> = s.phases.iter().map(|p| &p.0).collect();
            c.dedup();
            c.len()
        })
        .sum();
    let phases: usize = d.stringing.iter().map(|s| s.phases.len()).sum();
    let table_with = |place: &str, n: usize, phase: bool| {
        let mut t = SheetTemplate::builtin();
        let extra = if phase {
            ", { title = \"Phase\", width = \"10 mm\", value = \"{st.phase}\" }"
        } else {
            ""
        };
        t.stringing_table = toml::from_str(&format!(
            "place = \"{place}\"\nrows = {n}\ncolumns = [{{ title = \"From\", width = \"20 mm\", \
             value = \"{{st.from}}\" }}, {{ title = \"To\", width = \"20 mm\", value = \
             \"{{st.to}}\" }}, {{ title = \"Tension\", width = \"30 mm\", value = \"{{st.tension}} \
             kN at {{st.case}}\" }}{extra}]"
        ))
        .unwrap();
        let o = Options {
            template: Arc::new(t),
            ..Options::default()
        };
        sheets(&d, &o, &page_format("A1").unwrap())
    };
    let table = |place: &str, n: usize| table_with(place, n, false);
    let texts = |s: &[Sheet]| {
        s.iter()
            .flat_map(|x| &x.drawing.items)
            .filter(|i| matches!(i, crate::model::Item::Text(t) if t.layer == crate::model::Layer::Stringing))
            .count()
    };
    // A row per phase: four columns each.
    assert!(texts(&table_with("bottom", 200, true)) >= 4 * (phases + 1));
    assert!(rows <= phases);
    for place in ["bottom", "above_title_block"] {
        let s = table(place, 40);
        let svg: String = s.iter().map(Sheet::svg).collect();
        assert!(
            svg.contains(&format!(">{}<", first.from_structure)),
            "{place}"
        );
        assert!(svg.contains(" kN at 10 °C<"), "{place}");
        assert!(
            s.iter()
                .all(|x| x.warnings.iter().all(|w| !w.contains("stringing table")))
        );
        let drawn = s
            .iter()
            .flat_map(|x| &x.drawing.items)
            .filter(|i| matches!(i, crate::model::Item::Text(t) if t.layer == crate::model::Layer::Stringing))
            .count();
        // A heading per column, a text per row and column.
        assert!(
            drawn >= 3 * (rows + 1),
            "{place}: {drawn} texts for {rows} rows"
        );
    }
    if rows > 1 {
        let s = table("bottom", 1);
        assert!(
            s.iter()
                .flat_map(|x| &x.warnings)
                .any(|w| w.contains("the stringing table holds 1 rows")),
            "no warning"
        );
        assert!(s.iter().any(|x| x.svg().contains("… +")));
    }
    let err = SheetTemplate::parse(
        "format = \"ohl-sheet-template\"\nversion = 1\n[stringing_table]\nplace =              \"bottom\"\ncolumns = [{ title = \"x\", width = \"9 mm\", value = \"{st.nothing}\" }]",
        None,
        &[],
    )
    .unwrap_err();
    assert!(err.contains("unknown field {st.nothing}"), "{err}");
}

fn warnings_of(d: &RouteDrawing, o: &Options) -> Vec<String> {
    super::warnings(d, o)
}

#[test]
fn stations_round_before_the_kilometre() {
    assert_eq!(format_station(1999.96), "2+000.0");
    assert_eq!(format_station(1250.04), "1+250.0");
    assert_eq!(format_station(12.3), "0+012.3");
}

#[test]
fn stations_and_scales_parse() {
    assert_eq!(parse_station("1+250.5"), Some(1250.5));
    assert_eq!(parse_station("310"), Some(310.0));
    assert_eq!(parse_station("-5"), Some(-5.0));
    assert_eq!(parse_station("x"), None);
    assert_eq!(parse_scale("1:2000"), Some(2000.0));
    assert_eq!(parse_scale("200"), Some(200.0));
    assert_eq!(parse_scale("1:0"), None);
}

#[test]
fn route_drawings_hold_their_spans_and_ground() {
    let (line, shapes, jumpers, terrain) = solved();
    let options = Options {
        side_offsets: vec![-10.0, 10.0],
        clearance: Some(7.0),
        ..Options::default()
    };
    let routes = line.alignment_views();
    let main = build(
        &line,
        &routes[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &options,
    )
    .unwrap();
    // Main route T1–T5: 4 spans each of S1 and S2, plus the jumper at T3.
    assert_eq!(
        main.wires
            .iter()
            .filter(|w| w.label.starts_with("S1"))
            .count(),
        4
    );
    assert_eq!(
        main.wires
            .iter()
            .filter(|w| w.label.starts_with("S2"))
            .count(),
        4
    );
    assert!(main.wires.iter().any(|w| w.label.starts_with("jumper")));
    // The branch leaving T3 (S3): drawn where it passes within the
    // line width, cut there when shown.
    let shown = main.shown(options.plan_half_width);
    let s3: Vec<&Trace> = shown
        .wires
        .iter()
        .filter(|w| w.label.starts_with("S3"))
        .collect();
    assert!(!s3.is_empty());
    assert!(s3.iter().all(|w| {
        w.points
            .iter()
            .all(|p| p[1].abs() <= options.plan_half_width + 1e-6)
    }));
    assert!(main.wires.iter().all(|w| w.xy.len() == w.points.len()));
    // Structures at their stations; T1 at 0.
    assert_eq!(main.structures.len(), 5);
    assert!(main.structures[0].station.abs() < 1e-9);
    // Ground covers the whole route, one run, on the surface.
    assert_eq!(main.ground.len(), 1);
    let run = &main.ground[0];
    assert!(run[0][0].abs() < 1e-6 && (run.last().unwrap()[0] - main.length).abs() < 1e-6);
    let centre = routes[0].centreline(&line);
    for p in run.iter().step_by(17) {
        let q = point_at(&centre, p[0], 0.0);
        assert!((terrain.height(q[0], q[1]).unwrap() - p[1]).abs() < 1e-6);
    }
    assert_eq!(main.sides.len(), 2);
    // Wires are above the ground everywhere at 15 °C (6.4 m minimum).
    let svg_text = svg(&main, &options);
    assert!(svg_text.starts_with("<svg") && svg_text.contains("ground + 7 m"));
    assert!(svg_text.contains("0+310.0")); // T2's station label
    let csv = profile_csv(&main, &options);
    assert!(csv.lines().count() > 500);
    // Branch route: S3, and the main route's wires only where they pass
    // within the line width (at the junction T3).
    let branch = build(
        &line,
        &routes[1],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &options,
    )
    .unwrap();
    let w = options.plan_half_width;
    assert!(
        branch
            .shown(w)
            .wires
            .iter()
            .filter(|t| !t.label.starts_with("jumper") && !t.label.starts_with("S3"))
            .all(|t| t.points.iter().all(|p| p[1].abs() <= w + 1e-6))
    );
    assert!(branch.wires.iter().any(|t| t.label.starts_with("S3")));
    assert_eq!(
        branch
            .wires
            .iter()
            .filter(|w| w.label.starts_with("S3"))
            .count(),
        2
    );
}

#[test]
fn sheets_split_at_structures() {
    let options = Options {
        clearance: Some(7.0),
        plan_offset_scale: Some(1000.0),
        title: vec!["Synthetic".into()],
        logos: vec![Logo {
            href: "data:image/svg+xml;base64,PHN2Zy8+".into(),
            width: 20.0,
        }],
        ..Options::default()
    };
    let d = main_route(&options);
    // A3 at 1:2000 holds 386 mm = 772 m: two spans per sheet (spans of
    // 310–330 m) — T1–T3 and T3–T5, the second starting at the match
    // structure T3. At 1:500 vertically the profile fits.
    let a3 = page_format("A3").unwrap();
    let fits = Options {
        vertical_scale: 500.0,
        ..options.clone()
    };
    let sheets = sheets(&d, &fits, &a3);
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].structures, ("T1".to_owned(), "T3".to_owned()));
    assert_eq!(sheets[1].structures, ("T3".to_owned(), "T5".to_owned()));
    assert!((sheets[0].to - sheets[1].from).abs() < 1e-9);
    assert!(
        sheets.iter().all(|s| s.warnings.is_empty()),
        "{:?}",
        sheets[0].warnings
    );
    let first = sheets[0].svg();
    assert!(first.contains(r#"width="420.0mm""#) && first.contains("Sheet 1 / 2"));
    assert!(first.contains("data:image/svg+xml;base64,PHN2Zy8+"));
    assert!(first.contains("plan across 1:1000"));
    // A1 holds the whole route.
    assert_eq!(
        super::sheets(&d, &fits, &page_format("a1").unwrap()).len(),
        1
    );
    // A4: one span per sheet; at 1:200 the profile (40 m → 200 mm) does
    // not fit the sheet's height — warned.
    let a4 = page_format("A4").unwrap();
    let s = super::sheets(&d, &options, &a4);
    assert_eq!(s.len(), 4);
    assert!(
        s[0].warnings.iter().any(|w| w.contains("height")),
        "{:?}",
        s[0].warnings
    );
    // 1:500 horizontally on A4 (131 m): every span is too long — warned,
    // still drawn.
    let big = Options {
        horizontal_scale: 500.0,
        ..fits.clone()
    };
    let s = super::sheets(&d, &big, &a4);
    assert_eq!(s.len(), 4);
    assert!(s[0].warnings[0].contains("longer than the sheet"));
    // A station range: the profile alone from 0+200 to 0+900 on A4
    // (526 m per sheet) starts and ends at the range, split at T3
    // (0+640).
    let range = Options {
        stations: Some([200.0, 900.0]),
        plan: false,
        ..fits
    };
    let s = super::sheets(&d, &range, &a4);
    assert_eq!(
        s.len(),
        2,
        "{:?}",
        s.iter().map(|s| &s.structures).collect::<Vec<_>>()
    );
    assert_eq!(s[0].structures.0, "0+200.0");
    assert_eq!(s[1].structures.1, "0+900.0");
    assert!((s[0].from - 200.0).abs() < 1e-9 && (s[1].to - 900.0).abs() < 1e-9);
    let svg = s[0].svg();
    assert!(!svg.contains(">Plan<") && svg.contains("Route main — Main route: profile"));
}

/// The main route of the synthetic line with an invented structure
/// `C1` on the route but away from its alignment, at `station` and
/// `offset` (more than 5 m: away), no points nor stick drawing.
fn main_with_away(station: f64, offset: f64) -> RouteDrawing {
    let (mut line, shapes, jumpers, terrain) = solved();
    let centre = line.alignment_views()[0].centreline(&line);
    let xy = point_at(&centre, station, offset);
    let mut c = line.structure("T1").unwrap().clone();
    c.id = "C1".into();
    c.position = [xy[0], xy[1], 490.0];
    c.points.clear();
    c.members.clear();
    c.routes = vec!["main".into()];
    line.structures.push(c);
    let views = line.alignment_views();
    assert_eq!(views[0].away, ["C1"]);
    build(
        &line,
        &views[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &Options::default(),
    )
    .unwrap()
}

fn ends(s: &[Sheet]) -> Vec<(&str, &str)> {
    s.iter()
        .map(|s| (s.structures.0.as_str(), s.structures.1.as_str()))
        .collect()
}

fn warnings(s: &[Sheet]) -> Vec<&Vec<String>> {
    s.iter().map(|s| &s.warnings).collect()
}

#[test]
fn sheets_never_end_at_or_near_a_connection_beside_the_line() {
    // Main route: T1 0, T2 310, T3 640, T4 940, T5 1260 m (T3 on the
    // alignment point P2; T2 and T4 on the alignment between its
    // points). A3 at 1:2000 holds (420 − 34) mm × 2 m/mm = 772 m; the
    // clearance of 2 mm on paper is 4 m. Profile at 1:500 so the
    // height fits.
    let o = Options {
        vertical_scale: 500.0,
        ..Options::default()
    };
    let a3 = page_format("A3").unwrap();
    let plain = sheets(&main_route(&o), &o, &a3);
    assert_eq!(ends(&plain), [("T1", "T3"), ("T3", "T5")]);

    // C1 at 0+700 beside the line is the last structure within 772 m
    // of T1, so a greedy break would fall at C1 — a match line through
    // the span T3–T4. A connection never ends a sheet, wherever it
    // stands beside the line: within the line width (±40 m, drawn)
    // left or right, or outside it. The break stays at T3 and the
    // sheets are those without C1.
    for offset in [10.0, 20.0, 39.9, -39.9, 60.0] {
        let s = sheets(&main_with_away(700.0, offset), &o, &a3);
        assert_eq!(ends(&s), [("T1", "T3"), ("T3", "T5")], "{offset}");
        assert!(
            s.iter().all(|s| s.warnings.is_empty()),
            "{offset}: {:?}",
            warnings(&s)
        );
        assert_eq!(
            s.iter().map(|s| (s.from, s.to)).collect::<Vec<_>>(),
            plain.iter().map(|s| (s.from, s.to)).collect::<Vec<_>>()
        );
    }

    // C1 20 m beside the line, 2 m past T3 (inside the 4 m): drawn
    // (within the line width), so a break at T3 would cut C1's
    // drawing; it moves back to T2 (the last free structure within
    // reach); from T2 (reach to 1082 m) T3 and C1 are skipped, T4
    // (940) fits; T4–T5 ends the route. No warnings: every sheet fits.
    let s = sheets(&main_with_away(642.0, 20.0), &o, &a3);
    assert_eq!(ends(&s), [("T1", "T2"), ("T2", "T4"), ("T4", "T5")]);
    assert!(
        s.iter().all(|s| s.warnings.is_empty()),
        "{:?}",
        warnings(&s)
    );
    let c1 = 642.0;
    for sheet in &s {
        for at in [sheet.from, sheet.to] {
            assert!((at - c1).abs() >= 4.0, "break at {at}");
        }
    }
    // 60 m beside it, outside the line width: not drawn, so it keeps
    // no break away: the sheets are those without C1.
    let s = sheets(&main_with_away(642.0, 60.0), &o, &a3);
    assert_eq!(ends(&s), [("T1", "T3"), ("T3", "T5")]);

    // No free break fits: A4 holds (297 − 34) × 2 = 526 m; C1 2 m
    // past T2 blocks T2 and T3 (640) lies beyond the reach. The sheet
    // runs on to T3 (640 m) and says so; the others are as before.
    let a4 = page_format("A4").unwrap();
    let s = sheets(&main_with_away(312.0, 20.0), &o, &a4);
    assert_eq!(ends(&s), [("T1", "T3"), ("T3", "T4"), ("T4", "T5")]);
    let w = &s[0].warnings;
    assert!(
        w.iter().any(|w| w.starts_with("no free sheet break")
            && w.contains("C1 stands beside the line, 20.0 m right of the alignment (not on it)")
            && w.contains("T2 is within 4.0 m of C1")
            && w.contains("runs on to T3 (640 m)")),
        "{w:?}"
    );
    assert!(!w.iter().any(|w| w.contains("is longer than")), "{w:?}");
    // (On A4 the profile is taller than the sheet: those are warned.)
    let others = |s: &Sheet| {
        s.warnings
            .iter()
            .filter(|w| !w.contains("of height"))
            .count()
    };
    assert!(s[1..].iter().all(|s| others(s) == 0), "{:?}", warnings(&s));

    // A station range keeps its ends even beside C1.
    let range = Options {
        stations: Some([100.0, 1100.0]),
        ..o.clone()
    };
    let s = sheets(&main_with_away(642.0, 20.0), &range, &a3);
    assert_eq!(s[0].structures.0, "0+100.0");
    assert_eq!(s.last().unwrap().structures.1, "1+100.0");
    assert!(
        s.iter()
            .all(|s| s.structures.1 != "T3" && s.structures.1 != "C1")
    );
}

/// The main route of the synthetic line with an invented free
/// alignment point `P9` (no structure) on its alignment at `station`
/// (on the straight between P1 and P2, or P2 and P3: the stations do
/// not change).
fn main_with_free_point(station: f64) -> RouteDrawing {
    let (mut line, shapes, jumpers, terrain) = solved();
    let centre = line.alignment_views()[0].centreline(&line);
    let xy = point_at(&centre, station, 0.0);
    line.alignment_points
        .push(AlignmentPoint::free("P9", [xy[0], xy[1], 500.0]));
    let points = &mut line.alignments[0].points;
    let p2 = points.iter().position(|p| p == "P2").unwrap();
    points.insert(if station < 640.0 { p2 } else { p2 + 1 }, "P9".into());
    let views = line.alignment_views();
    build(
        &line,
        &views[0],
        &shapes,
        &jumpers,
        Some(&terrain),
        &[],
        &Options::default(),
    )
    .unwrap()
}

#[test]
fn a_sheet_ends_at_a_structure_on_the_line_or_a_free_alignment_point() {
    let o = Options {
        vertical_scale: 500.0,
        ..Options::default()
    };
    let a3 = page_format("A3").unwrap();
    // The alignment's points: P1 (0, at T1, free), P2 (640, T3), P3
    // (the end, at T5, free). A free point at either end of the
    // structures is no break of its own: the sheets start at T1 and
    // end at T5.
    let d = main_route(&o);
    let points: Vec<(&str, Option<&str>)> = d
        .alignment
        .iter()
        .map(|p| (p.id.as_str(), p.structure.as_deref()))
        .collect();
    assert_eq!(points, [("P1", None), ("P2", Some("T3")), ("P3", None)]);
    // T3 stands on the alignment point P2: the first sheet ends there.
    assert_eq!(ends(&sheets(&d, &o, &a3)), [("T1", "T3"), ("T3", "T5")]);
    // A free alignment point (an angle point without a pylon) at 0+700
    // is the last place within the 772 m of T1, 60 m from T3 and
    // 240 m from T4: the sheet ends there, the next one starts there
    // (700 + 772 = 1472 m holds T5 at 1260).
    let s = sheets(&main_with_free_point(700.0), &o, &a3);
    assert_eq!(ends(&s), [("T1", "P9"), ("P9", "T5")]);
    assert!((s[0].to - 700.0).abs() < 1e-6, "{}", s[0].to);
    assert!(
        s.iter().all(|s| s.warnings.is_empty()),
        "{:?}",
        warnings(&s)
    );
    // 3 m past T3 it is within the 4 m of T3's drawing: no break there;
    // T3 ends the sheet (a free point blocks no structure).
    let s = sheets(&main_with_free_point(643.0), &o, &a3);
    assert_eq!(ends(&s), [("T1", "T3"), ("T3", "T5")]);
    // On A4 (526 m from T1) the free point at 0+500 ends the first
    // sheet instead of T2 (310); from it T4 (940) fits, then T5.
    let a4 = page_format("A4").unwrap();
    let s = sheets(&main_with_free_point(500.0), &o, &a4);
    assert_eq!(ends(&s), [("T1", "P9"), ("P9", "T4"), ("T4", "T5")]);
    // Its reason when blocked is named in a run-on warning: C1 20 m
    // beside the line at 0+312 blocks T2, the free point at 0+315
    // likewise; T3 lies beyond the 526 m.
    let mut d = main_with_free_point(315.0);
    let with_c1 = main_with_away(312.0, 20.0);
    d.structures = with_c1.structures;
    let s = sheets(&d, &o, &a4);
    assert_eq!(s[0].structures, ("T1".to_owned(), "T3".to_owned()));
    let w = &s[0].warnings;
    assert!(
        w.iter()
            .any(|w| w.contains("P9 is within 4.0 m of C1")
                && w.contains("T2 is within 4.0 m of C1")),
        "{w:?}"
    );
}

#[test]
fn the_line_width_decides_what_is_drawn() {
    // A connection beside the line is drawn within the line width
    // (±40 m by default), not outside it; the structures of the run
    // always are.
    let ids =
        |d: &RouteDrawing| -> Vec<String> { d.structures.iter().map(|m| m.id.clone()).collect() };
    // The synthetic example has no structure beside the line: every
    // structure is drawn; the other route's wires at the junction T3
    // only within ±40 m (its free alignment points P1 and P3 lie at
    // its first and last structure: no breaks of their own).
    let (line, shapes, jumpers, terrain) = solved();
    for route in line.alignment_views() {
        let o = Options::default();
        let d = build(&line, &route, &shapes, &jumpers, Some(&terrain), &[], &o).unwrap();
        let shown = d.shown(o.plan_half_width);
        assert_eq!(shown.structures, d.structures, "{}", route.id);
        assert!(
            shown
                .wires
                .iter()
                .flat_map(|w| &w.points)
                .all(|p| p[1].abs() <= o.plan_half_width + 1e-6),
            "{}",
            route.id
        );
    }
    let d = main_with_away(700.0, 39.9);
    assert!(ids(&d.shown(40.0)).contains(&"C1".to_owned()));
    assert!(!ids(&d.shown(30.0)).contains(&"C1".to_owned()));
    let d = main_with_away(700.0, -40.1);
    assert!(!ids(&d.shown(40.0)).contains(&"C1".to_owned()));
    // (Everything is kept in the drawing data itself.)
    assert!(ids(&d).contains(&"C1".to_owned()));
    assert_eq!(
        ids(&d.shown(0.5)),
        ["T1", "T2", "T3", "T4", "T5"].map(String::from)
    );
    // Wires are cut where they leave the width, the crossing
    // interpolated: a wire out to 60 m and back at width 40 gives two
    // runs ending at ±40 m, one across the width from −60 to +60 m
    // its part from −40 to +40 m.
    let trace = |pts: &[[f64; 3]]| Trace {
        label: "w".into(),
        color: "#000000".into(),
        points: pts.to_vec(),
        xy: pts.iter().map(|p| [p[0], p[1]]).collect(),
        ..Trace::default()
    };
    let w = trace(&[
        [0.0, 0.0, 10.0],
        [10.0, 20.0, 12.0],
        [20.0, 60.0, 16.0],
        [30.0, 20.0, 12.0],
        [40.0, 0.0, 10.0],
    ]);
    let runs = cut_trace(&w, 40.0);
    assert_eq!(runs.len(), 2);
    // 20 → 60 m between stations 10 and 20: 40 m at 15, z 14.
    assert_eq!(
        runs[0].points,
        [[0.0, 0.0, 10.0], [10.0, 20.0, 12.0], [15.0, 40.0, 14.0]]
    );
    assert_eq!(runs[0].xy.last(), Some(&[15.0, 40.0]));
    assert_eq!(
        runs[1].points,
        [[25.0, 40.0, 14.0], [30.0, 20.0, 12.0], [40.0, 0.0, 10.0]]
    );
    let across = cut_trace(&trace(&[[0.0, -60.0, 0.0], [12.0, 60.0, 12.0]]), 40.0);
    assert_eq!(across.len(), 1);
    assert_eq!(across[0].points, [[2.0, -40.0, 2.0], [10.0, 40.0, 10.0]]);
    assert!(cut_trace(&trace(&[[0.0, 50.0, 0.0], [1.0, 60.0, 0.0]]), 40.0).is_empty());
    assert_eq!(cut_trace(&w, 60.0), std::slice::from_ref(&w));
}

#[test]
fn the_break_clearance_is_a_setting() {
    let o = Options {
        vertical_scale: 500.0,
        ..Options::default()
    };
    let a3 = page_format("A3").unwrap();
    // C1 (beside the line, within the line width) 2 m past T3 (640).
    // At the default 2 mm on paper (4 m at 1:2000) T3 is blocked:
    // T1–T2, T2–T4, T4–T5.
    let d = main_with_away(642.0, 20.0);
    assert_eq!(o.break_clearance, BREAK_CLEARANCE_MM);
    assert_eq!(
        ends(&sheets(&d, &o, &a3)),
        [("T1", "T2"), ("T2", "T4"), ("T4", "T5")]
    );
    // At 0.5 mm (1 m) the 2 m between T3 and C1 are enough.
    let close = Options {
        break_clearance: 0.5,
        ..o.clone()
    };
    assert_eq!(ends(&sheets(&d, &close, &a3)), [("T1", "T3"), ("T3", "T5")]);
    // At 1.5 mm (3 m) not.
    let one = Options {
        break_clearance: 1.5,
        ..o.clone()
    };
    assert_eq!(
        ends(&sheets(&d, &one, &a3)),
        [("T1", "T2"), ("T2", "T4"), ("T4", "T5")]
    );
    // Checked: 0 to 20 mm.
    assert_eq!(check_break_clearance(0.0), Ok(0.0));
    assert_eq!(check_break_clearance(MAX_BREAK_CLEARANCE_MM), Ok(20.0));
    for bad in [-0.1, 20.5, f64::NAN, f64::INFINITY] {
        assert!(check_break_clearance(bad).is_err(), "{bad}");
    }
    // The export refuses an invalid one (before writing anything).
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-clearance-{}", std::process::id())),
    );
    let bad = Options {
        break_clearance: -1.0,
        ..o.clone()
    };
    let e = export::Export {
        page: Some(a3.clone()),
        ..Default::default()
    };
    let err =
        export::write_route(&d, &bad, &e, &dir, &ohl_core::budget::Budget::new()).unwrap_err();
    assert!(err.contains("0 to 20 mm"), "{err}");
    assert!(!dir.exists());
}

#[test]
fn the_sheet_layout_is_that_of_the_sheets() {
    let o = Options {
        vertical_scale: 500.0,
        ..Options::default()
    };
    let a4 = page_format("A4").unwrap();
    let d = main_with_away(312.0, 20.0);
    let layout = sheet_layout(&d, &o, &a4);
    let drawn = sheets(&d, &o, &a4);
    assert_eq!(layout.len(), drawn.len());
    for (l, s) in layout.iter().zip(&drawn) {
        assert_eq!(
            (l.number, l.from, l.to, &l.structures, &l.warnings),
            (s.number, s.from, s.to, &s.structures, &s.warnings)
        );
        assert!((l.reach - 526.0).abs() < 1e-9, "{}", l.reach);
    }
    assert!(layout[0].warnings[0].starts_with("no free sheet break"));
}

/// The sheets of the main route with `options` on `page`, with the
/// clearance line of 7 m and the five weather cases' worth of ground.
fn checked_sheets(options: &Options, page: &str) -> Vec<Sheet> {
    let d = main_route(options);
    sheets(&d, options, &page_format(page).unwrap())
}

/// The rectangle of the title block of a sheet `s` (left, top, width,
/// height): the bottom 32 mm inside the frame's padding (5 mm margins,
/// 5 mm padding).
fn title_block(s: &Sheet) -> [f64; 4] {
    let (w, h) = (s.drawing.width, s.drawing.height);
    [10.0, h - 10.0 - 32.0, w - 20.0, 32.0]
}

/// The ground cut under a deep valley: its lowest height rounded down to 0.1 m,
/// the text whole inside the profile's panel wherever the valley is.
#[test]
fn the_height_of_ground_cut_is_whole_at_either_edge() {
    use crate::model::Item;
    let o = Options {
        vertical_scale: 200.0,
        ..Options::default()
    };
    let d = main_route(&o);
    let a4 = page_format("A4").unwrap();
    let first = &sheets(&d, &o, &a4)[0];
    let (from, to) = (first.from, first.to);
    let low = 120.0412100743213;
    for at in [from, from + 5.0, (from + to) / 2.0, to - 5.0, to] {
        let mut d = d.clone();
        let mut k = 0;
        for q in d.ground.iter_mut().flatten() {
            if (q[0] - at).abs() < 15.0 {
                q[1] = low + (q[0] - at).abs();
                k += 1;
            }
        }
        d.ground.push(vec![[at, low], [at + 1e-3, low + 1e-3]]);
        assert!(k > 0, "ground at {at}");
        let sheet = &sheets(&d, &o, &a4)[0];
        let said: Vec<(crate::model::Text, [f64; 4])> = (sheet.drawing.flat().iter())
            .filter_map(|(i, clip)| match i {
                Item::Text(t) if t.text.starts_with("ground cut") => {
                    Some((t.clone(), clip.unwrap()))
                }
                _ => None,
            })
            .collect();
        let [(t, clip)] = &said[..] else {
            panic!("{at}: {said:?}");
        };
        assert_eq!(t.text, "ground cut, lowest 120.0 m");
        let half = pdf::text_width(&t.text, t.size, t.bold) / 2.0;
        let panel = (sheet.drawing.flat().iter())
            .filter_map(|(i, _)| match i {
                Item::Path(p) if p.layer == crate::model::Layer::Panels && p.closed => {
                    let x = |f: fn(f64, f64) -> f64, s| p.points.iter().map(|q| q[0]).fold(s, f);
                    Some([x(f64::min, f64::MAX), x(f64::max, f64::MIN)])
                }
                _ => None,
            })
            .next_back()
            .unwrap();
        for [a, b] in [panel, [clip[0], clip[0] + clip[2]]] {
            assert!(t.at[0] - half >= a && t.at[0] + half <= b, "{at}: {t:?}");
        }
    }
}

/// A number without a format: at most three decimals, none for a whole one;
/// one too small for them as it is.
#[test]
fn numbers_worked_out_are_written_rounded() {
    let n = |v| template::format_number(v, "");
    assert_eq!(n(0.1 + 0.2), "0.3");
    assert_eq!(n(2000.0 / 300.0), "6.667");
    assert_eq!(
        (n(2500.0), n(7.25), n(0.0)),
        ("2500".into(), "7.25".into(), "0".into())
    );
    assert_eq!(n(0.0004), "0.0004");
}

/// Regression (D1, D2, D3, D4, D11): the ground is seen on every sheet
/// at the default scales (A3, 1:2000 / 1:200, where the profile does
/// not fit in one height range) and at 1:50 (the datum stepped); the
/// profile panel takes the whole height down to the station labels;
/// the height labels stay inside the panel; nothing but the title
/// block's texts in the title block; every item not clipped on the
/// page.
#[test]
fn the_ground_is_seen_on_every_sheet() {
    use crate::model::{Item, Layer};
    for vscale in [200.0, 50.0] {
        let o = Options {
            clearance: Some(7.0),
            vertical_scale: vscale,
            ..Options::default()
        };
        let s = checked_sheets(&o, "A3");
        assert_eq!(s.len(), 2);
        for sheet in &s {
            let tb = title_block(sheet);
            let flat = sheet.drawing.flat();
            // The ground: at least half its points along the sheet
            // within their clip region.
            let (mut seen, mut all) = (0, 0);
            for (item, clip) in &flat {
                if let (Item::Path(p), Some(r)) = (item, clip)
                    && p.layer == Layer::Ground
                {
                    let along: Vec<&[f64; 2]> = p
                        .points
                        .iter()
                        .filter(|q| q[0] >= r[0] && q[0] <= r[0] + r[2])
                        .collect();
                    all += along.len();
                    seen += along.iter().filter(|q| model::inside(***q, *r)).count();
                }
            }
            // (At 1:50 a part whose wires would stand above the panel
            // keeps them, the ground cut and said.)
            let cut = flat
                .iter()
                .any(|(i, _)| matches!(i, Item::Text(t) if t.text.starts_with("ground cut")));
            assert!(
                all > 0 && (2 * seen > all || (vscale < 100.0 && cut)),
                "1:{vscale}: {seen} of {all}"
            );
            // The profile panel down to the labels above the title
            // block, its 5 mm padding above it (297 − 10 − 32 − 5 − 8
            // = 242 mm).
            let panels: Vec<&model::Path> = flat
                .iter()
                .filter_map(|(i, _)| match i {
                    Item::Path(p) if p.layer == Layer::Panels && p.closed => Some(p),
                    _ => None,
                })
                .collect();
            let profile = panels.last().unwrap();
            assert!((profile.points[2][1] - 242.0).abs() < 1e-6, "{profile:?}");
            let top = profile.points[0][1];
            for (item, clip) in &flat {
                match item {
                    Item::Text(t) if t.layer == Layer::Labels && t.anchor == model::Anchor::End => {
                        // Height labels at the left of the panel.
                        assert!(t.at[1] > top && t.at[1] < 242.0 + 1e-6, "{t:?}");
                    }
                    Item::Text(t) if !matches!(t.layer, Layer::Title | Layer::TitleFields) => {
                        assert!(!model::inside(t.at, tb), "{t:?} in the title block");
                    }
                    _ => {}
                }
                if clip.is_none() {
                    let points: Vec<[f64; 2]> = match item {
                        Item::Path(p) => p.points.clone(),
                        Item::Text(t) => vec![t.at],
                        Item::Circle(c) => vec![c.centre],
                        Item::Fill(f) => f.points.clone(),
                        Item::Image(i) => vec![i.at],
                        Item::Clip(_) => Vec::new(),
                    };
                    for q in points {
                        assert!(
                            model::inside(q, [0.0, 0.0, 420.0, 297.0]),
                            "{item:?} off the sheet"
                        );
                    }
                }
            }
        }
    }
    // At 1:50 the datum is stepped at a structure, warned.
    let o = Options {
        clearance: Some(7.0),
        vertical_scale: 50.0,
        ..Options::default()
    };
    let s = checked_sheets(&o, "A3");
    assert!(
        s[0].warnings
            .iter()
            .any(|w| w.starts_with("datum stepped at T2")),
        "{:?}",
        s[0].warnings
    );
    assert!(s[0].svg().contains("datum step at 0+310.0"));
    // At 1:500 everything fits: no warning, no step.
    let o = Options {
        vertical_scale: 500.0,
        ..o
    };
    let s = checked_sheets(&o, "A3");
    assert!(
        s.iter().all(|s| s.warnings.is_empty()),
        "{:?}",
        s[0].warnings
    );
    assert!(!s[0].svg().contains("datum step"));
}

/// The vertical scale at which every sheet has its whole profile: the first
/// usual one after the scale set, whether tops are cut or the datum is
/// stepped; none where none is needed any more or none is flat enough.
#[test]
fn the_vertical_scale_at_which_everything_fits() {
    let page = page_format("A3").unwrap();
    let at = |v: f64| Options {
        clearance: Some(7.0),
        vertical_scale: v,
        ..Options::default()
    };
    let d = main_route(&at(200.0));
    let high = |v: f64| sheet_layout(&d, &at(v), &page).iter().any(|s| s.too_high);
    let first = |v: f64| vertical_scale_that_fits(&at(v), |o| sheet_layout(&d, o, &page));
    assert!(high(50.0) && high(200.0));
    let fits = first(200.0).unwrap();
    assert!([250.0, 500.0].contains(&fits), "{fits}");
    assert!(!high(fits));
    if fits > 250.0 {
        assert!(high(250.0), "a larger drawing fitted already");
    }
    // The next usual one from any scale below, not one of the odd ones.
    assert_eq!((first(50.0), first(233.0)), (Some(fits), Some(fits)));
    assert_eq!(first(10_000.0), None);
    assert_eq!(vertical_scale_that_fits(&at(200.0), |_| Vec::new()), None);
}

/// Regression (D7, D8, D9, D10): the panels and what they hold end at
/// the match lines; a structure at a sheet's end is drawn whole on
/// both sheets; the elevations are drawn over the match lines; a
/// station range's ends are no structures in the title.
#[test]
fn sheets_end_at_their_match_lines() {
    use crate::model::{Item, Layer};
    let (line, ..) = solved();
    let mut o = Options {
        vertical_scale: 500.0,
        ..Options::default()
    };
    o.elevations.place = ElevationPlace::Above;
    let mut d = main_route(&o);
    d.set_members(|id| (id == "T3").then(|| tower(&line, id)).flatten());
    let s = sheets(&d, &o, &page_format("A3").unwrap());
    assert_eq!(ends(&s), [("T1", "T3"), ("T3", "T5")]);
    for sheet in &s {
        let flat = sheet.drawing.flat();
        let matches: Vec<f64> = flat
            .iter()
            .filter_map(|(i, _)| match i {
                Item::Path(p) if p.layer == Layer::Match => Some(p.points[0][0]),
                _ => None,
            })
            .collect();
        let (x0, x1) = (matches[0], matches[1]);
        // Wires and ground clipped at the match lines.
        for (item, clip) in &flat {
            if let (Item::Path(p), Some(r)) = (item, clip)
                && matches!(p.layer, Layer::Wires | Layer::Ground)
            {
                assert!(r[0] >= x0 - 1e-6 && r[0] + r[2] <= x1 + 1e-6, "{r:?}");
            }
        }
        // T3's members whole: its clip reaches 2 m (1 mm) and more
        // past the match line it stands on.
        let at = if sheet.number == 1 { x1 } else { x0 };
        let t3: Vec<[f64; 4]> = flat
            .iter()
            .filter_map(|(i, c)| match (i, c) {
                (Item::Path(p), Some(r)) if p.layer == Layer::Members => Some(*r),
                _ => None,
            })
            .collect();
        assert!(!t3.is_empty());
        assert!(
            t3.iter().all(|r| r[0] < at - 1.0 && r[0] + r[2] > at + 1.0),
            "{t3:?} at {at}"
        );
        // Elevations after the match lines.
        let last_match = sheet
            .drawing
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Path(p) if p.layer == Layer::Match))
            .unwrap();
        let first_elevation = sheet
            .drawing
            .items
            .iter()
            .position(|i| matches!(i, Item::Path(p) if p.layer == Layer::Elevations))
            .unwrap();
        assert!(first_elevation > last_match);
    }
    // A short station range: the panel 25 mm wide (50 m at 1:2000),
    // the title without structures.
    let range = Options {
        stations: Some([100.0, 150.0]),
        ..o
    };
    let s = sheets(&d, &range, &page_format("A3").unwrap());
    assert_eq!(s.len(), 1);
    let panel = s[0]
        .drawing
        .items
        .iter()
        .find_map(|i| match i {
            Item::Path(p) if p.layer == Layer::Panels => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    assert!((panel.points[1][0] - panel.points[0][0] - 25.0).abs() < 1e-6);
    let svg = s[0].svg();
    assert!(svg.contains("0+100.0 – 0+150.0<"), "the title");
    assert!(!svg.contains("(0+100.0"));
    // The heading: id and name apart.
    assert!(svg.contains("Route main — Main route: plan and profile"));
}

/// The example template with every option: its page (A1), title
/// block with its logo and the fields filled, revisions, notes, band
/// rows, legend, key map, scale bars, north arrows, the corridor,
/// elevations with labels, wires by kind, the line's versions in their
/// roles, lines below the lowest conductor, the next sheet faded; a
/// required field left empty refuses the export, naming it; DXF holds
/// the logo as outlines.
#[test]
fn the_example_template_draws_every_option() {
    use crate::model::{Item, Layer};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let t = std::sync::Arc::new(
        SheetTemplate::load(&root.join("sheet-templates/example-a1.ohlsheet")).unwrap(),
    );
    let page = t.page().unwrap();
    assert_eq!((page.width, page.height), (841.0, 594.0));
    let (line, shapes, jumpers, _) = solved();
    let rules = ohl_clearance::RuleSet::load(&root.join("synthetic-line/clearance-rules.ohlr"))
        .unwrap()
        .rules;
    let (specs, _) = curves::conductor_clearances(&line, &rules);
    // (Its rule names "max temperature"; drawn here: one case, the
    // largest sag of those drawn.)
    let specs: Vec<ConductorClearance> = specs
        .into_iter()
        .map(|c| ConductorClearance {
            cases: Vec::new(),
            ..c
        })
        .collect();
    let mut fields = SheetFields::default();
    fields.values.insert("project_no".into(), "EX-1".into());
    fields
        .per_sheet
        .insert("remarks".into(), [(1, "remark one".to_owned())].into());
    fields
        .revisions
        .push(Revision::parse("A;2026-10-20;first issue;AB;CD"));
    let o = Options {
        horizontal_scale: 1000.0,
        clearance: Some(7.0),
        fields,
        info: SheetInfo {
            line: "Synthetic".into(),
            date: "2026-10-20".into(),
            ..SheetInfo::default()
        },
        role: Some("project".into()),
        conductor_clearance: specs,
        ..Options::default()
    }
    .with_template(t.clone());
    assert_eq!(o.corridor, Some(25.0));
    assert_eq!(o.elevations.place, ElevationPlace::Above);
    assert!(o.elevations.labels.string_length);
    let mut d = main_route(&o);
    d.set_case("t");
    // The crossing line, as another line in the role "other".
    let crossing = Line::load(&root.join("synthetic-line/crossing-line.ohl.json")).unwrap();
    let library = ohl_cables::Library::load(&root.join("../libraries/cables")).unwrap();
    let case = WeatherCase::still("t", Temperature::from_celsius(15.0));
    let cs: Vec<_> = ohl_line::solve::solve_line(&crossing, &library, &case)
        .into_iter()
        .filter_map(Result::ok)
        .collect();
    d.add_version(
        &crossing,
        &cs,
        &[],
        "crossing",
        "other",
        "{name} {voltage}",
        40.0,
        ("t", None),
    );
    // The line itself as it stood before (the same), "existing".
    d.add_version(
        &line,
        &shapes,
        &jumpers,
        "as built",
        "existing",
        "{name}",
        40.0,
        ("t", None),
    );
    assert_eq!(d.versions[0].label, "crossing 110 kV");
    assert!(!d.versions[0].wires.is_empty());
    let s = sheets(&d, &o, &page);
    assert!(!s.is_empty());
    let first = &s[0];
    let flat = first.drawing.flat();
    let on = |layer: Layer| {
        flat.iter()
            .filter(|(i, _)| match i {
                Item::Path(p) => p.layer == layer,
                Item::Text(t) => t.layer == layer,
                Item::Circle(c) => c.layer == layer,
                Item::Fill(f) => f.layer == layer,
                Item::Image(i) => i.layer == layer,
                Item::Clip(_) => false,
            })
            .count()
    };
    for layer in [
        Layer::Corridor,
        Layer::Versions,
        Layer::ConductorClearance,
        Layer::Bands,
        Layer::Legend,
        Layer::KeyMap,
        Layer::Revisions,
        Layer::TitleFields,
        Layer::Elevations,
        Layer::Logo,
    ] {
        assert!(on(layer) > 0, "nothing on {}", layer.name());
    }
    let svg = first.svg();
    for text in [
        "EX-1-main-001",
        "first issue",
        "remark one",
        "corridor ±25 m",
        "Heights above",
        "20.10.2026",
        "crossing 110 kV: other line",
        "new — high voltage 220 kV",
        "7.5 m below the lowest conductor (Ground at maximum temperature",
        "3.50 m",
    ] {
        assert!(svg.contains(&escape(text)), "{text}");
    }
    // North arrows on the plan, the key map's too.
    assert!(svg.matches(">N</text>").count() >= 2);
    // The next sheet faded beyond the match line (a colour at 30 %).
    let faded = style::faded(Color::hex_or_black("#c00000"), 0.3);
    assert!(svg.contains(&faded.hex()));
    // A required field left empty: refused, named.
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-drawing-template-{}", std::process::id())),
    );
    let e = export::Export {
        formats: vec![export::Format::Dxf],
        page: Some(page.clone()),
        dpi: 50.0,
        ..Default::default()
    };
    let empty = Options {
        fields: SheetFields::default(),
        ..o.clone()
    };
    let err =
        export::write_route(&d, &empty, &e, &dir, &ohl_core::budget::Budget::new()).unwrap_err();
    assert!(err.contains("Project number (project_no)"), "{err}");
    // DXF: the SVG logo as outlines.
    let w = export::write_route(&d, &o, &e, &dir, &ohl_core::budget::Budget::new()).unwrap();
    let sheet = std::fs::read_to_string(&w.files[0]).unwrap();
    assert!(sheet.contains("OHL_TITLE_IMAGE\n"), "no logo outlines");
    assert!(
        w.warnings.iter().all(|x| !x.contains("logo image")),
        "{:?}",
        w.warnings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

use crate::model::{Color, escape};

#[test]
fn page_formats_and_base64() {
    assert_eq!(page_format("A1").unwrap().width, 841.0);
    assert_eq!(page_format("1000x600").unwrap().height, 600.0);
    assert!(page_format("B7").is_none());
    assert_eq!(base64(b"Man"), "TWFu");
    assert_eq!(base64(b"Ma"), "TWE=");
    assert_eq!(base64(b"M"), "TQ==");
    for t in [&b"Man"[..], b"Ma", b"M", b"", b"any carnal pleasure."] {
        assert_eq!(unbase64(&base64(t)).unwrap(), t);
    }
    assert!(unbase64("T!==").is_none());
    let p = page_format("A3").unwrap().portrait();
    assert_eq!((p.width, p.height), (297.0, 420.0));
}

#[test]
fn stations_format() {
    assert_eq!(format_station(0.0), "0+000.0");
    assert_eq!(format_station(1250.58), "1+250.6");
    assert_eq!(nice_step(1300.0, 13.0), 100.0);
}

/// Items worked side by side come out as one after another, in their
/// order, at every count around the parts' sizes (2026-12-19).
#[test]
fn items_worked_side_by_side_are_those_worked_one_after_another() {
    for n in [0, 1, 15, 31, 32, 33, 64, 257, 1_000, 12_345] {
        let items: Vec<u64> = (0..n).map(|k| k * 7_919 % 1_013).collect();
        let f = |v: &u64| (*v as f64).sqrt().to_bits() ^ v;
        let one: Vec<u64> = items.iter().map(f).collect();
        assert_eq!(crate::par_map(&items, f), one, "{n} items");
    }
}
