// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

/// [`Displayed::of`] as it was made until 2026-11-10: every section
/// of the line asked.
fn displayed_before(model: &Model, shown: usize) -> Displayed {
    let line = model.shown(shown);
    let mut ids: BTreeSet<&str> = model.line.sections.iter().map(|s| s.id.as_str()).collect();
    let display = model.display_cases();
    ids.extend(display.keys().map(String::as_str));
    let sections = ids
        .into_iter()
        .filter_map(|id| {
            let own = model.section_cases(id, shown);
            (own != line).then(|| (id.to_owned(), own))
        })
        .collect();
    Displayed { line, sections }
}

/// What is displayed is what asking every section gave: the line's
/// cases, sections' own (used, and kept but not used), a check
/// result's case on its sections (a section of the line, one with
/// display cases only, one unknown).
#[test]
fn displayed_is_what_every_section_gave() {
    let mut m = crate::tests::synthetic();
    let same = |m: &Model, what: &str| {
        for shown in [0, 1] {
            assert_eq!(
                Displayed::of(m, shown),
                displayed_before(m, shown),
                "{what}"
            );
        }
        Displayed::of(m, 0)
    };
    assert!(same(&m, "the case shown").sections.is_empty());
    m.shown_cases = vec![1, 2, 99];
    assert!(same(&m, "two cases shown").sections.is_empty());
    let (a, b) = (m.line.sections[0].id.clone(), m.line.sections[1].id.clone());
    // (Saved with the line by name since 2026-12-06: a name not among
    // the cases is not drawn.)
    let first = m.cases[0].case.name.clone();
    m.line.sections[0].display_cases = vec![first];
    m.line.sections[1].display_cases = vec!["no such case".into()];
    m.line_version += 1;
    assert!(same(&m, "own cases kept, not used").sections.is_empty());
    m.cases_shown = crate::model::CasesShown::PerSection;
    // Until the case "Each section's own case" is first solved: its
    // sections in the line's cases (2026-12-09).
    assert!(same(&m, "own cases, not solved yet").sections.is_empty());
    m.own.solved.ready = true;
    let d = same(&m, "own cases used");
    assert_eq!(d.sections.keys().collect::<Vec<_>>(), [&a]);
    for (cases_shown, sections) in [
        (
            crate::model::CasesShown::AllSections,
            vec![b.clone(), "gone".into(), "nowhere".into()],
        ),
        (
            crate::model::CasesShown::PerSection,
            vec![b.clone(), "gone".into(), "nowhere".into()],
        ),
        (crate::model::CasesShown::PerSection, Vec::new()),
    ] {
        m.cases_shown = cases_shown;
        for case in [Some(0), Some(2), Some(99), None] {
            m.result_case = Some(crate::result_case::ResultCase::new(
                crate::result_case::From::Clearances,
                crate::selection::Selection::None,
                sections.clone(),
                case,
                String::new(),
                [0.0; 3],
            ));
            let d = same(&m, "a check result's case");
            if case == Some(0) && !sections.is_empty() {
                assert_eq!(d.sections[&b][0], 0);
                assert!(!d.sections.contains_key("nowhere"));
            }
        }
    }
}

/// The key of the lines made is the same from frame to frame and
/// another when a case displayed is solved again (its serial), when
/// the line changes, when other cases are displayed — without the
/// solutions' points being gone through (2026-11-10).
#[test]
fn the_key_follows_the_solutions_serials() {
    let mut m = crate::tests::synthetic();
    let settings = Settings::default();
    let of = |m: &Model, shown: usize| key(m, &Displayed::of(m, shown), &[], &[], &[], &settings);
    let first = of(&m, 0);
    assert_eq!(of(&m, 0), first);
    // Another case displayed.
    m.shown_cases = vec![1];
    assert_ne!(of(&m, 0), first);
    m.shown_cases = vec![0];
    assert_eq!(of(&m, 0), first);
    // Case 1 solved again: case 0's lines are as they were.
    let case = m.cases[1].case.clone();
    m.cases[1] = Solved::new(&m.line, &m.library, case).into();
    assert_eq!(of(&m, 0), first);
    // Case 0 solved again: made again (the same lines).
    let case = m.cases[0].case.clone();
    m.cases[0] = Solved::new(&m.line, &m.library, case).into();
    let again = of(&m, 0);
    assert_ne!(again, first);
    assert_eq!(of(&m, 0), again);
    m.line_version += 1;
    assert_ne!(of(&m, 0), again);
    // From the axis: the solutions do not count.
    let axis = Settings {
        from: From::Axis,
        ..Settings::default()
    };
    let of_axis = |m: &Model| key(m, &Displayed::of(m, 0), &[], &[], &[], &axis);
    let before = of_axis(&m);
    let case = m.cases[0].case.clone();
    m.cases[0] = Solved::new(&m.line, &m.library, case).into();
    assert_eq!(of_axis(&m), before);
}

fn flat(z: f64) -> Terrain {
    Terrain::from_xyz(
        &[
            [-500.0, -500.0, z],
            [500.0, -500.0, z],
            [500.0, 500.0, z],
            [-500.0, 500.0, z],
        ],
        None,
    )
    .unwrap()
}

/// One span from `a` to `b` holding `wires`.
fn span(a: [f64; 2], b: [f64; 2], wires: &[Seg]) -> Graph {
    Graph::path(vec![a, b], vec![wires.to_vec()], Vec::new())
}

/// The axis as its own graph (each leg holding its chord).
fn axis_graph(axis: &[[f64; 2]]) -> Graph {
    let spans = axis.windows(2).map(|w| vec![[w[0], w[1]]]).collect();
    Graph::path(axis.to_vec(), spans, Vec::new())
}

/// The outline round every span of `g`.
fn all(g: &Graph, d: f64) -> Vec<Piece> {
    let edges: Vec<usize> = (0..g.edges.len()).collect();
    outline(g, &edges, d)
}

/// No two segments of `line` cross (a closed line's first and last
/// meet at its start).
fn assert_simple(line: &[[f64; 2]], what: &str) {
    let n = line.len();
    let closed = line[0] == line[n - 1];
    for i in 0..n - 1 {
        for j in i + 2..n - 1 {
            if closed && i == 0 && j == n - 2 {
                continue;
            }
            let c = crossing([line[i], line[i + 1]], [line[j], line[j + 1]]);
            assert!(c.is_none(), "{what}: {i} × {j}");
        }
    }
}

/// The nearest of `sources` to `p`, m.
fn nearest(sources: &[Seg], p: [f64; 2]) -> f64 {
    sources
        .iter()
        .map(|s| point_segment(p, *s))
        .fold(f64::INFINITY, f64::min)
}

/// The points of `piece` of tag `tag`.
fn tagged(piece: &Piece, tag: u32) -> Vec<[f64; 2]> {
    piece
        .points
        .iter()
        .zip(&piece.tags)
        .filter(|(_, t)| **t == tag)
        .map(|(p, _)| *p)
        .collect()
}

/// Hand check: a straight span along x from 0 to 300 m, its wire 5 m
/// left of the axis (y = 5); 10 m away: the left line (tag 0) at
/// y = 5 + 10 = 15, the right one (tag 1: the left of the span back)
/// at y = 5 − 10 = −5 (the outermost conductor on the right is the
/// same wire), every 2 m: 151 points each; round each end a half
/// circle of 10 m about the wire's end (x < 0 and x > 300), so the
/// line is closed, every point 10 m from the wire. With a second
/// wire 5 m right of the axis, ±15 m. On flat ground at 400 m, the
/// lines at 400 m.
#[test]
fn a_straight_span_gives_a_closed_line_at_the_distance_from_its_wire() {
    let wire = [[[0.0, 5.0], [300.0, 5.0]]];
    let g = span([0.0, 0.0], [300.0, 0.0], &wire);
    let pieces = all(&g, 10.0);
    assert_eq!(pieces.len(), 1);
    let line = &pieces[0];
    assert!(line.closed && line.points[0] == *line.points.last().unwrap());
    assert_simple(&line.points, "span");
    for (tag, y) in [(0, 15.0), (1, -5.0)] {
        let side = tagged(line, tag);
        assert_eq!(side.len(), 151, "tag {tag}");
        for p in &side {
            assert!((p[1] - y).abs() < 1e-9, "{tag}: {p:?}");
        }
    }
    let ends = tagged(line, NO_SIDE);
    assert!(ends.iter().any(|p| p[0] < -9.99) && ends.iter().any(|p| p[0] > 309.99));
    for p in &line.points {
        assert!((nearest(&wire, *p) - 10.0).abs() < 1e-9, "{p:?}");
    }
    let axis3 = [[0.0, 0.0, 400.0], [300.0, 0.0, 400.0]];
    let draped = drape(&line.points, Some(&flat(400.0)), &axis3);
    assert_eq!(draped.len(), 1);
    assert!(draped[0].iter().all(|p| (p[2] - 400.0).abs() < 1e-9));
    let wires = [[[0.0, 5.0], [300.0, 5.0]], [[0.0, -5.0], [300.0, -5.0]]];
    let line = &all(&span([0.0, 0.0], [300.0, 0.0], &wires), 10.0)[0];
    assert!(tagged(line, 0).iter().all(|p| (p[1] - 15.0).abs() < 1e-9));
    assert!(tagged(line, 1).iter().all(|p| (p[1] + 15.0).abs() < 1e-9));
}

/// From the axis: ±d, round the ends.
#[test]
fn from_the_axis_the_lines_are_at_the_distance() {
    let line = &all(&axis_graph(&[[0.0, 0.0], [100.0, 0.0]]), 7.5)[0];
    assert!(tagged(line, 0).iter().all(|p| (p[1] - 7.5).abs() < 1e-9));
    assert!(tagged(line, 1).iter().all(|p| (p[1] + 7.5).abs() < 1e-9));
    let axis = [[[0.0, 0.0], [100.0, 0.0]]];
    assert!(
        line.points
            .iter()
            .all(|p| (nearest(&axis, *p) - 7.5).abs() < 1e-9)
    );
}

/// A sharp angle (a 120° turn to the left): the line, closed round
/// both ends, crosses itself nowhere; every point is `d` from the
/// source (on the band's edge, none nearer); the outer corner round
/// about the angle point, the inner one where the two sides meet.
#[test]
fn an_angle_gives_no_self_intersection() {
    let axis = [[0.0, 0.0], [200.0, 0.0], [100.0, 173.205]];
    let src: Vec<Seg> = axis.windows(2).map(|w| [w[0], w[1]]).collect();
    let d = 20.0;
    let pieces = all(&axis_graph(&axis), d);
    assert_eq!(pieces.len(), 1);
    let line = &pieces[0];
    assert!(line.closed);
    assert_simple(&line.points, "angle");
    for p in &line.points {
        let near = nearest(&src, *p);
        assert!((near - d).abs() < 1e-6, "{p:?} at {near}");
    }
    // The inner side (the left: tags 0 and 2): the loop cut off where
    // the two lines cross, d from both legs: on the bisector of the
    // 60° between them, d / sin 30° = 40 m from the angle point,
    // i.e. x = 200 − 20·√3 = 165.36, y = 20.
    let x = 200.0 - 20.0 * 3f64.sqrt();
    assert!(
        line.points
            .iter()
            .any(|p| (p[0] - x).abs() < 1e-3 && (p[1] - 20.0).abs() < 1e-6),
        "{:?}",
        line.points
    );
    // The outer side: 120° in steps of 5° about the angle point, 23
    // points between the two legs' ends, and those ends.
    let around = line
        .points
        .iter()
        .filter(|p| {
            ((p[0] - 200.0).hypot(p[1]) - d).abs() < 1e-6 && p[1] < 0.0 || {
                ((p[0] - 200.0).hypot(p[1]) - d).abs() < 1e-6 && p[0] > 200.0
            }
        })
        .count();
    assert!(around >= 25, "{around}");
}

/// Blowout: the wire swung out 3.2 m mid-span moves the lines by as
/// much there.
#[test]
fn the_lines_follow_the_blowout_of_the_outermost_conductor() {
    let still = [[[0.0, 5.0], [150.0, 5.0]], [[150.0, 5.0], [300.0, 5.0]]];
    // Swung to the left: 5 m at the clamps, 8.2 m in the middle.
    let blown = [[[0.0, 5.0], [150.0, 8.2]], [[150.0, 8.2], [300.0, 5.0]]];
    let at_mid = |src: &[Seg], tag| {
        let pieces = all(&span([0.0, 0.0], [300.0, 0.0], src), 10.0);
        tagged(&pieces[0], tag)
            .into_iter()
            .find(|q| (q[0] - 150.0).abs() < 1e-9)
            .unwrap()[1]
    };
    assert!((at_mid(&still, 0) - 15.0).abs() < 1e-9);
    assert!((at_mid(&still, 1) + 5.0).abs() < 1e-9);
    // 8.2 + 10.
    assert!((at_mid(&blown, 0) - 18.2).abs() < 1e-9);
    // The right side: the same wire, blown away from it: 8.2 − 10 =
    // −1.8; the bands of the two pieces, meeting at an angle of
    // 2 × 1.2°, reach 2.5 mm beyond it there.
    assert!((at_mid(&blown, 1) + 1.8).abs() < 0.005);
}

/// Two spans at an angle structure (a 30° turn to the right) with a
/// wire 6 m each side of the axis: no self-intersection, every point
/// 10 m from the nearest wire.
#[test]
fn an_angle_structure_with_wires() {
    let a = [0.0, 0.0];
    let b = [250.0, 0.0];
    let t = 30f64.to_radians();
    let c = [b[0] + 250.0 * t.cos(), -250.0 * t.sin()];
    // Wires along each span, ±6 m off its chord, meeting on the
    // bisector at the structure.
    let off = |p: [f64; 2], n: [f64; 2], o: f64| [p[0] + n[0] * o, p[1] + n[1] * o];
    let n1 = [0.0, 1.0];
    let n2 = [t.sin(), t.cos()];
    let bis = {
        let s = [n1[0] + n2[0], n1[1] + n2[1]];
        let l = s[0].hypot(s[1]);
        [s[0] / l, s[1] / l]
    };
    let k = 6.0 / 15f64.to_radians().cos();
    let mut spans = vec![Vec::new(), Vec::new()];
    for o in [-6.0f64, 6.0] {
        let at_b = off(b, bis, k * o.signum());
        spans[0].push([off(a, n1, o), at_b]);
        spans[1].push([at_b, off(c, n2, o)]);
    }
    let all_wires: Vec<Seg> = spans.iter().flatten().copied().collect();
    let g = Graph::path(vec![a, b, c], spans, Vec::new());
    let pieces = all(&g, 10.0);
    assert_eq!(pieces.len(), 1);
    assert_simple(&pieces[0].points, "angle structure");
    for p in &pieces[0].points {
        let near = nearest(&all_wires, *p);
        assert!((near - 10.0).abs() < 1e-6, "{p:?} at {near}");
    }
}

/// A span holding nothing: the parts on either side each closed
/// round their ends.
#[test]
fn a_span_without_wires_parts_the_line() {
    let w = |y0: f64, x0: f64, x1: f64| [[x0, y0], [x1, y0]];
    let g = Graph::path(
        vec![[0.0, 0.0], [100.0, 0.0], [200.0, 0.0], [300.0, 0.0]],
        vec![
            vec![w(5.0, 0.0, 100.0)],
            Vec::new(),
            vec![w(5.0, 200.0, 300.0)],
        ],
        Vec::new(),
    );
    let pieces = all(&g, 10.0);
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|p| p.closed));
}

/// A tap: three spans from one structure at (0, 0) — west, east and
/// north, 100 m each, their chords the sources — 10 m away: one
/// closed line round all three, no gap; the two inner corners cut
/// where the sides meet, at (±10, 10); the south side straight
/// through at y = −10; every point 10 m from the nearest span; round
/// ends 10 m beyond each end.
#[test]
fn a_tap_gives_one_closed_line_without_gaps() {
    let o = [0.0, 0.0];
    let ends = [[-100.0, 0.0], [100.0, 0.0], [0.0, 100.0]];
    let mut g = Graph {
        nodes: vec![o, ends[0], ends[1], ends[2]],
        joints: vec![Vec::new(); 4],
        ..Graph::default()
    };
    for (k, e) in ends.iter().enumerate() {
        g.edges.push(Edge {
            a: 0,
            b: k + 1,
            sources: vec![[o, *e]],
            ..Edge::default()
        });
    }
    let src: Vec<Seg> = ends.iter().map(|e| [o, *e]).collect();
    let pieces = all(&g, 10.0);
    assert_eq!(pieces.len(), 1, "{pieces:?}");
    let line = &pieces[0];
    assert!(line.closed);
    assert_simple(&line.points, "tap");
    for p in &line.points {
        assert!((nearest(&src, *p) - 10.0).abs() < 1e-6, "{p:?}");
    }
    for x in [-10.0, 10.0] {
        assert!(
            line.points
                .iter()
                .any(|p| (p[0] - x).abs() < 1e-6 && (p[1] - 10.0).abs() < 1e-6),
            "inner corner at ({x}, 10)"
        );
    }
    assert!(
        line.points
            .iter()
            .any(|p| p[0].abs() < 1e-6 && (p[1] + 10.0).abs() < 1e-9)
    );
    for (e, beyond) in ends.iter().zip([[-110.0, 0.0], [110.0, 0.0], [0.0, 110.0]]) {
        let _ = e;
        assert!(
            line.points
                .iter()
                .any(|p| (p[0] - beyond[0]).hypot(p[1] - beyond[1]) < 0.5),
            "round the end at {beyond:?}"
        );
    }
}

/// The round end at a structure with a wide arm (a gantry): two wires
/// ending 8 m either side of the span's axis, 3 m away: the line goes
/// round the end at 3 m beyond the wires' ends (straight across
/// between them, the outline of their hull), right up to the gantry,
/// closed.
#[test]
fn the_line_closes_round_a_wide_end() {
    let wires = [[[0.0, 8.0], [200.0, 8.0]], [[0.0, -8.0], [200.0, -8.0]]];
    let g = span([0.0, 0.0], [200.0, 0.0], &wires);
    let line = &all(&g, 3.0)[0];
    assert!(line.closed);
    let ahead: Vec<[f64; 2]> = tagged(line, NO_SIDE)
        .into_iter()
        .filter(|p| p[0] > 200.0)
        .collect();
    // Straight across the end, 3 m beyond it, from one wire's end to
    // the other's.
    let across = line
        .points
        .windows(2)
        .any(|w| w.iter().all(|p| (p[0] - 203.0).abs() < 0.05) && w[0][1] > 7.9 && w[1][1] < -7.9);
    assert!(across, "{ahead:?}");
    for p in &line.points {
        assert!(nearest(&wires, *p) > 3.0 - 1e-9, "{p:?}");
    }
}

/// Two routes side by side, 12 m apart, not joined, 10 m away: one
/// envelope over both — a single closed line, no point of it within
/// 10 m of either route's wires (the lines between them gone) — or
/// each its own: two closed lines, each crossing into the other's
/// band. The routes as `groups` makes them: one group of every span
/// drawn, or one per route; a route left out not drawn; a span on no
/// route always drawn.
#[test]
fn the_envelope_over_two_routes_side_by_side() {
    let mut g = Graph {
        nodes: vec![
            [0.0, 0.0],
            [200.0, 0.0],
            [0.0, 12.0],
            [200.0, 12.0],
            [0.0, -50.0],
            [100.0, -50.0],
        ],
        joints: vec![Vec::new(); 6],
        ..Graph::default()
    };
    for (k, (a, b, route)) in [(0, 1, "r1"), (2, 3, "r2"), (4, 5, "")]
        .into_iter()
        .enumerate()
    {
        g.edges.push(Edge {
            a,
            b,
            sources: vec![[g.nodes[a], g.nodes[b]]],
            routes: if route.is_empty() {
                Vec::new()
            } else {
                vec![route.to_owned()]
            },
            along: Some((format!("a{k}"), true)),
        });
    }
    let both: Vec<Seg> = vec![g.edges[0].sources[0], g.edges[1].sources[0]];
    let envelope = outline(&g, &[0, 1], 10.0);
    assert_eq!(envelope.len(), 1, "{envelope:?}");
    assert!(envelope[0].closed);
    assert_simple(&envelope[0].points, "envelope");
    for p in &envelope[0].points {
        let near = nearest(&both, *p);
        assert!(near > 10.0 - 0.02 - 1e-6, "{p:?} at {near}");
    }
    // Outside: y = −10 and y = 22.
    assert!(
        envelope[0]
            .points
            .iter()
            .any(|p| (p[1] + 10.0).abs() < 1e-9)
    );
    assert!(
        envelope[0]
            .points
            .iter()
            .any(|p| (p[1] - 22.0).abs() < 1e-9)
    );
    assert!(
        !envelope[0]
            .points
            .iter()
            .any(|p| (p[1] - 2.0).abs() < 1e-6 && p[0] > 20.0 && p[0] < 180.0)
    );
    for e in [0, 1] {
        let own = outline(&g, &[e], 10.0);
        assert_eq!(own.len(), 1);
        assert!(own[0].closed);
        let other = [g.edges[1 - e].sources[0]];
        assert!(own[0].points.iter().any(|p| nearest(&other, *p) < 5.0));
    }
    // Grouped by the settings.
    let mut s = Settings::default();
    assert_eq!(groups(&g, &s), vec![(String::new(), vec![0, 1, 2])]);
    s.route_lines = RouteLines::Each;
    assert_eq!(
        groups(&g, &s),
        vec![
            ("r1".into(), vec![0]),
            ("r2".into(), vec![1]),
            (String::new(), vec![2])
        ]
    );
    s.hidden_routes.insert("r2".into());
    assert_eq!(
        groups(&g, &s),
        vec![("r1".into(), vec![0]), (String::new(), vec![2])]
    );
}

/// Draped on a TIN: every point's height is the surface's there; a
/// point at each edge crossed (flat between them); broken where it
/// leaves the surface.
#[test]
fn the_lines_take_the_heights_of_the_tin() {
    let mut pts = Vec::new();
    for i in -4..=16 {
        for j in -4..=4 {
            let (x, y) = (f64::from(i) * 25.0, f64::from(j) * 25.0);
            let bump = if (i + j) % 3 == 0 { 2.0 } else { 0.0 };
            pts.push([x, y, 100.0 + 0.1 * x + 0.3 * y.abs() + bump]);
        }
    }
    let g = Terrain::from_xyz(&pts, None).unwrap();
    let plan = [[0.0, 15.0], [123.0, 17.0], [250.0, 15.0]];
    let runs = drape(&plan, Some(&g), &[]);
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    assert!(run.len() > 20, "{}", run.len());
    for p in run {
        let z = g.height(p[0], p[1]).unwrap();
        assert!((p[2] - z).abs() < 1e-6, "{p:?} {z}");
    }
    for w in run.windows(2) {
        let m = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
        let z = g.height(m[0], m[1]).unwrap();
        assert!((z - (w[0][2] + w[1][2]) / 2.0).abs() < 1e-6);
    }
    let runs = drape(&[[0.0, 15.0], [600.0, 15.0]], Some(&g), &[]);
    assert_eq!(runs.len(), 1);
    assert!(runs[0].last().unwrap()[0] <= 400.0 + 1e-6);
}

/// Without a ground surface: the alignment's heights, linear between
/// its points, every 2 m.
#[test]
fn without_ground_the_alignments_heights() {
    let axis = [[0.0, 0.0, 400.0], [100.0, 0.0, 420.0]];
    let runs = drape(&[[0.0, 10.0], [100.0, 10.0]], None, &axis);
    assert_eq!(runs[0].len(), 51);
    for p in &runs[0] {
        assert!((p[2] - (400.0 + 0.2 * p[0])).abs() < 1e-9);
    }
}

/// The cases displayed (decided 2026-10-22): the line's for every
/// section and the jumpers, a section's own where it has them; each
/// case once, in order.
#[test]
fn the_cases_displayed() {
    let mut d = Displayed::all(&[2, 0]);
    assert_eq!(d.cases(), vec![0, 2]);
    assert!(d.counts(Some("S1"), 2) && d.counts(None, 0));
    assert!(!d.counts(Some("S1"), 1));
    d.sections.insert("S2".into(), vec![1, 3]);
    assert_eq!(d.cases(), vec![0, 1, 2, 3]);
    assert!(d.counts(Some("S2"), 3) && !d.counts(Some("S2"), 2));
    assert!(d.counts(Some("S1"), 2) && !d.counts(None, 1));
}
