// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;
use crate::tests::{example, survey};
use ohl_clearance::positions::{PositionOptions, solve_positions};
use ohl_clearance::vegetation::Rectangle;
use ohl_clearance::work_sites::span_names;

/// The example line checked against three invented points: one 3 m under a
/// wire, one 2 m beside it at the same height, and a tree beside the span
/// that reaches it when it falls.
struct Case {
    line: Line,
    ground: Terrain,
    positions: Arc<Positions>,
    params: VegetationParams,
    findings: Vec<Finding>,
    sites: WorkSites,
    names: Vec<SpanName>,
}

fn case(change: impl FnOnce(&mut VegetationParams)) -> Case {
    let (line, library, weather) = example();
    let ground = survey();
    let windy: Vec<_> = (weather.into_iter())
        .filter(|w| w.name == "everyday" || w.name == "high wind")
        .collect();
    assert_eq!(windy.len(), 2);
    let options = PositionOptions {
        swing_arc: true,
        jumpers: false,
        ..PositionOptions::default()
    };
    let positions = solve_positions(
        &line,
        &library,
        &windy,
        options,
        &ohl_core::budget::Budget::new(),
    )
    .unwrap();
    let positions = Arc::new(positions);
    let mut params = VegetationParams {
        fall_in: true,
        growth_per_year: 0.3,
        years: 2.0,
        keep_all: true,
        // (The example's survey is coarser than a scan's ground.)
        max_base_ground_distance: None,
        ..VegetationParams::default()
    };
    change(&mut params);
    let mut check = VegetationCheck::with_positions(Arc::clone(&positions), &[5], params.clone());
    let wire = &positions.spans[0].wire.points;
    let (a, b, m) = (wire[0], wire[wire.len() - 1], wire[wire.len() / 2]);
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let side = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
    let at = |s: f64, z: f64| [m[0] + s * side[0], m[1] + s * side[1], z];
    check.visit(Some(&ground), m[0], m[1], m[2] - 3.0, 5);
    let p = at(2.0, m[2]);
    check.visit(Some(&ground), p[0], p[1], p[2], 5);
    // A tree too far to grow in, long enough to reach the wire.
    let foot = at(14.0, 0.0);
    let g = ground.height(foot[0], foot[1]).unwrap();
    let wire_height = m[2] - g;
    check.visit(
        Some(&ground),
        foot[0],
        foot[1],
        g + wire_height.hypot(14.0) + 2.0,
        5,
    );
    let found = check.finish_found().1;
    let findings: Vec<Finding> = (0..found.count()).map(|i| found.at(i)).collect();
    let names = span_names(&positions, &line);
    Case {
        sites: work_sites::work_sites(&findings, 5.0),
        line,
        ground,
        positions,
        params,
        findings,
        names,
    }
}

impl Case {
    fn drawn(&self) -> Vec<Option<TreeCut>> {
        drawn(
            &self.findings,
            &self.sites,
            &self.names,
            &self.positions,
            &self.params,
            Some(&self.ground),
        )
    }

    fn inputs<'a>(&'a self, drawn: &'a [Option<TreeCut>]) -> Inputs<'a> {
        Inputs {
            line: &self.line,
            findings: &self.findings,
            sites: &self.sites,
            names: &self.names,
            drawn,
            questionable: &[],
            questionable_points: 0,
            params: &self.params,
            has_ground: true,
            points: 3,
            cases: &[],
            classes: &[],
            notes: &[],
            source: "Checks › Vegetation",
            stale: None,
            unchecked: &[],
            sections: 1,
        }
    }
}

/// Every finding once, the margins the check's own; each site drawn at its
/// worst point, the drawing's own numbers giving the same margin: with the
/// falling trees, and without them.
#[test]
fn each_site_is_drawn_at_the_checks_own_margin() {
    for falling in [true, false] {
        let c = case(|p| p.fall_in = falling);
        let cuts = c.drawn();
        // The two points under and beside the wire; the tree apart.
        let n = if falling { 2 } else { 1 };
        assert_eq!(c.sites.sites.len(), n, "{:?}", c.findings);
        assert_eq!(cuts.len(), n);
        for (cut, s) in cuts.iter().zip(&c.sites.sites) {
            let cut = cut.as_ref().expect("a drawing");
            let worst = s.worst(&c.findings);
            assert!((cut.margin - worst).abs() < 1e-9, "{} {worst}", cut.margin);
            assert!(!cut.ground.is_empty());
            let own = match cut.zone {
                Zone::Radial { found, required } if !falling => found - required,
                Zone::Fall {
                    tree,
                    allowance,
                    rests,
                } if falling => {
                    assert!(!rests);
                    let (u, z) = (cut.across() - tree.root, cut.wire[2] - tree.base[2]);
                    u.hypot(z) - cut.outer - tree.length - allowance
                }
                other => panic!("{other:?}"),
            };
            assert!((own - worst).abs() < 0.01, "{own} {worst}");
        }
        let made = report(&c.inputs(&cuts), "Example", "2026-12-26");
        assert_eq!(made.document.judgement(), Judgement::Over);
        assert_eq!(made.table.rows.len(), n);
        assert_eq!(made.others.len(), 1, "without the points");
        let html = made.document.html();
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            let name = format!("trees-{falling}.html");
            std::fs::write(std::path::Path::new(&dir).join(name), &html).unwrap();
        }
        assert_eq!(html.matches("<svg ").count(), n);
        assert!(html.contains("Questionable trees"), "always there");
        let words = "Not drawn: other wires, other vegetation points.";
        assert_eq!(html.matches(words).count(), n);
        assert!(!html.contains("http"), "no external resources");
    }
}

/// By a rectangle: the point is inside the one drawn, by the margin.
#[test]
fn a_rectangle_is_drawn_as_it_was_checked() {
    use ohl_clearance::rules::Requirement;
    let c = case(|p| {
        p.fall_in = false;
        p.rectangle = Some(Rectangle {
            across: Requirement::Fixed(4.0),
            up: Requirement::Fixed(5.0),
        });
    });
    let cuts = c.drawn();
    let cut = cuts[0].as_ref().unwrap();
    let Zone::Rectangle { across, up } = cut.zone else {
        panic!("{:?}", cut.zone)
    };
    assert_eq!((across, up), (4.6, 5.6));
    let gap = |d: f64, asked: f64| d - cut.outer - asked;
    let own = gap(cut.across(), across).max(gap((cut.wire[2] - cut.point[2]).abs(), up));
    assert!((own - cut.margin).abs() < 0.05, "{own} {}", cut.margin);
}

/// The trees whose fall was not checked stand with the result: listed, in
/// the verdict, and never a pass; nor is a run without falling trees or one
/// out of date.
#[test]
fn what_was_not_checked_is_never_a_pass() {
    let mut c = case(|_| {});
    c.findings.clear();
    c.sites = WorkSites::default();
    let made = report(&c.inputs(&[]), "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::Holds);
    let trees = [Questionable {
        point: [1.0, 2.0, 3.0],
        class: 5,
        near: c.names[0].clone(),
        distance: 7.0,
        why: "no ground below it".into(),
    }];
    let with = Inputs {
        questionable: &trees,
        questionable_points: 4,
        ..c.inputs(&[])
    };
    let made = report(&with, "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
    assert!(made.verdict.contains("4 questionable, fall NOT CHECKED"));
    let html = made.document.html();
    assert!(html.contains("the 1 nearest to a wire listed"));
    assert!(html.contains("no ground below it"));
    let stale = Inputs {
        stale: Some("the line"),
        ..c.inputs(&[])
    };
    let made = report(&stale, "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
    let no_ground = Inputs {
        has_ground: false,
        ..c.inputs(&[])
    };
    let made = report(&no_ground, "Example", "2026-12-26");
    assert_eq!(made.document.judgement(), Judgement::NotAllChecked);
    assert!(made.not_safe[0].starts_with("NOT CHECKED: trees that could fall"));
}

/// The table "points" as it was made before 2026-12-28: every row held as
/// text.
fn points_held(inp: &Inputs<'_>) -> Table {
    let mut t = Table::new(vec![
        Column::num("Site"),
        Column::text("Finding"),
        Column::text("Span"),
        Column::text("Class"),
        Column::num("x"),
        Column::num("y"),
        Column::num("z"),
        Column::num("Grow-in margin (m)"),
        Column::num("Fall-in margin (m)"),
    ]);
    for (k, s) in inp.sites.sites.iter().enumerate() {
        for f in s.findings.iter().filter_map(|&i| inp.findings.get(i)) {
            let name = inp.names.get(f.span as usize);
            t.row_flagged(
                vec![
                    (k + 1).to_string(),
                    f.kind().into(),
                    name.map_or_else(String::new, SpanName::words),
                    inp.class(f.class),
                    fmt(f.point[0], 2),
                    fmt(f.point[1], 2),
                    fmt(f.point[2], 2),
                    margin(f.grow),
                    margin(f.fall),
                ],
                true,
            );
        }
    }
    t
}

/// Every point of every site is written from the run's list when it is
/// read, letter for letter as when all of them were held as text: the
/// cells, the flags, the columns left out and the CSV; and so are the
/// layers. Findings of every kind in many sites, one of no known span,
/// a class with a name of two words and a comma, and none at all.
#[test]
fn the_points_are_written_as_when_they_were_held() {
    let mut c = case(|_| {});
    let classes = vec![(5u8, "High, \"dense\" trees".to_owned())];
    let kinds = [
        (Some(-0.004), None),
        (None, Some(-3.25)),
        (Some(-12.5), Some(-0.0049)),
    ];
    c.findings = (0..400usize)
        .map(|k| Finding {
            point: [
                2_600_000.0 + 40.0 * (k % 37) as f64 + 0.007 * k as f64,
                1_200_000.0 + 0.3 * (k % 7) as f64,
                500.0 + 0.111 * k as f64,
            ],
            class: if k % 5 == 0 { 4 } else { 5 },
            span: if k % 11 == 0 { 9999 } else { 0 },
            grow: kinds[k % 3].0,
            fall: kinds[k % 3].1,
        })
        .collect();
    c.sites = work_sites::work_sites(&c.findings, 5.0);
    assert!(c.sites.sites.len() > 20);
    let trees = [Questionable {
        point: [1.0, 2.0, 3.0],
        class: 5,
        near: c.names[0].clone(),
        distance: 7.0,
        why: "no ground below it".into(),
    }];
    let same = |c: &Case| {
        let inp = Inputs {
            classes: &classes,
            questionable: &trees,
            questionable_points: 1,
            ..c.inputs(&[])
        };
        let kept = Kept {
            findings: Arc::new(c.findings.clone()),
            sites: Arc::new(c.sites.clone()),
            names: Arc::new(c.names.clone()),
            classes: classes.clone(),
            unchecked: Vec::new(),
        };
        let page = report(&inp, "Example", "2026-12-28");
        let made = page.clone().with_points(kept, &trees);
        assert_eq!(made.document, page.document);
        assert_eq!(made.others[0].0, "points");
        assert_eq!(made.others[1].0, "questionable trees");
        let (points, held) = (&made.others[0].1, points_held(&inp));
        assert_eq!(points.len(), c.findings.len());
        let mut csv = Vec::new();
        points.csv_to(&mut csv).unwrap();
        assert_eq!(String::from_utf8(csv).unwrap(), held.csv());
        for left in [&[][..], &["Span"], &["Site", "x", "Fall-in margin (m)"]] {
            let left = left.iter().map(|n| (*n).to_owned()).collect();
            let (read, held) = (points.reading(&left), held.without(&left));
            assert_eq!(read.columns, held.columns.iter().collect::<Vec<_>>());
            assert_eq!(read.flag_column, held.wants_flag_column());
            assert_eq!(read.len(), held.rows.len());
            for (k, (cells, flag)) in held.rows.iter().enumerate() {
                assert_eq!(read.flag(k), *flag);
                let own: Vec<_> = (0..cells.len()).filter_map(|j| read.cell(k, j)).collect();
                assert_eq!(&own, cells);
            }
        }
        let tuples = [(trees[0].point, trees[0].class, trees[0].why.clone())];
        let layers = gis::vegetation_layers(&gis::Vegetation {
            findings: &c.findings,
            sites: &c.sites,
            names: &c.names,
            questionable: &tuples,
            unchecked: &[],
        });
        let layers: Vec<_> = layers.iter().map(|l| gis::held(&**l)).collect();
        assert_eq!(layers[0].flagged, vec![true; c.findings.len()]);
        assert_eq!(made.layers.unwrap().get(), layers);
    };
    same(&c);
    c.findings.clear();
    c.sites = WorkSites::default();
    same(&c);
}

/// A run ended early (2026-12-29): the sections not checked first in the
/// headline, in a table and a layer of their own; it never holds, and "none
/// found" is said of the others only.
#[test]
fn a_run_ended_early_names_the_sections_it_left_out() {
    let mut c = case(|_| {});
    c.findings.clear();
    c.sites = WorkSites::default();
    let section = c.line.sections[0].id.clone();
    let left = gis::Unchecked::of(&c.line, &[(section.clone(), 3), ("gone".into(), 0)]);
    assert!(left[0].along.len() > 1 && left[1].along.is_empty());
    let note = [format!(
        "NOT ALL CHECKED, NOT ON THE SAFE SIDE: stopped: {section}"
    )];
    let inp = Inputs {
        unchecked: &left,
        sections: 5,
        notes: &note,
        ..c.inputs(&[])
    };
    let made = report(&inp, "Example", "2026-12-29");
    assert!(
        made.verdict
            .starts_with("NOT ALL CHECKED: 2 of 5 sections NOT CHECKED. Of the others: "),
        "{}",
        made.verdict
    );
    assert!(made.not_safe.contains(&note[0]));
    let page = made.document.html();
    for words in [
        ohl_document::Judgement::NotAllChecked.words(),
        "Sections not checked",
        "None in the sections checked.",
        section.as_str(),
    ] {
        assert!(page.contains(words), "{words}");
    }
    for words in ["None: no finding", "None: every vegetation point"] {
        assert!(!page.contains(words), "{words}");
    }
    let table = |r: &Report| (r.others.iter()).position(|o| o.0 == "sections not checked");
    assert_eq!(table(&made), Some(1));
    let whole = report(&c.inputs(&[]), "Example", "2026-12-29");
    assert!(table(&whole).is_none() && !whole.verdict.contains("NOT ALL CHECKED"));
    // The layer before the others: the one with places in the line.
    let layers = gis::vegetation_layers(&gis::Vegetation {
        findings: &c.findings,
        sites: &c.sites,
        names: &c.names,
        questionable: &[],
        unchecked: &left,
    });
    let first = gis::held(&*layers[0]);
    assert_eq!(first.layer.name, "sections_not_checked");
    assert_eq!((first.layer.features.len(), layers.len()), (1, 5));
    assert_eq!(first.flagged, [true]);
}
