// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The true plan (roadmap O26 item 5) on the example line's main route
//! (0 0 → T3 at 640 0, bending 10° left, → T5 at 1250.581 107.662), A3
//! at 1:2000 from station 300 (the first sheet over the bend): each sheet turned along its chord at one scale, the
//! structures, wires and drawings where they stand on the ground, the
//! station ticks, the note on a bend, what is cut said, annotations in
//! it placed and read back, and the straightened plan as before.

use std::sync::{Arc, Mutex};

use ohl_background::dxf::Polyline;

use crate::model::{Item, Layer};
use crate::template::{PlanView, SheetTemplate};
use crate::tests::main_route;
use crate::true_plan::Turn;
use crate::{Options, Sheet, page_format, sheets};

/// The options of the sheets: A3 at 1:2000 from 300 m, the plan `view`.
fn options(view: Option<PlanView>) -> Options {
    Options {
        horizontal_scale: 2000.0,
        stations: Some([300.0, 1260.0]),
        plan_view: view,
        ..Options::default()
    }
}

/// The route's sheets in the plan `view`.
fn sheets_of(view: Option<PlanView>) -> (crate::RouteDrawing, Vec<Sheet>) {
    let o = options(view);
    let d = main_route(&o);
    let s = sheets(&d, &o, &page_format("A3").unwrap());
    (d, s)
}

/// Every item of a sheet, inside clip regions too.
fn items(s: &Sheet) -> Vec<&Item> {
    s.drawing.flat().into_iter().map(|(i, _)| i).collect()
}

/// The texts of a sheet.
fn texts(s: &Sheet) -> Vec<String> {
    items(s)
        .into_iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_turn_keeps_lengths_and_angles_and_goes_back() {
    let t = Turn {
        origin: [100.0, 50.0],
        along: [0.6, 0.8],
        centre: [150.0, 80.0],
        k: 2.0,
    };
    let (p, q) = ([130.0, 20.0], [-40.0, 77.0]);
    let (a, b) = (t.paper(p), t.paper(q));
    let ground = (q[0] - p[0]).hypot(q[1] - p[1]);
    assert!(((b[0] - a[0]).hypot(b[1] - a[1]) - 2.0 * ground).abs() < 1e-9);
    for r in [p, q] {
        let back = t.ground(t.paper(r));
        assert!((back[0] - r[0]).abs() < 1e-9 && (back[1] - r[1]).abs() < 1e-9);
    }
    // The direction along the paper runs to the right; right of it down.
    let ahead = t.paper([100.0 + 0.6, 50.0 + 0.8]);
    assert!((ahead[0] - 152.0).abs() < 1e-9 && (ahead[1] - 80.0).abs() < 1e-9);
    let right = t.paper([100.0 + 0.8, 50.0 - 0.6]);
    assert!((right[0] - 150.0).abs() < 1e-9 && (right[1] - 82.0).abs() < 1e-9);
    // Heading east, north is up on the paper.
    let east = Turn {
        along: [1.0, 0.0],
        ..t
    };
    assert_eq!(east.north(), [0.0, -1.0]);
}

/// Each sheet turned along its chord at the horizontal scale both ways:
/// its ends on one line along the paper, the structures of the stretch
/// where they stand on the ground (their symbol's middle), ground
/// lengths true on paper; the straightened plan without a turn.
#[test]
fn each_sheet_is_turned_along_its_chord() {
    let (d, turned) = sheets_of(Some(PlanView::True));
    let (_, straight) = sheets_of(None);
    assert_eq!(turned.len(), straight.len(), "the same sheets");
    assert!(
        straight
            .iter()
            .all(|s| s.place.as_ref().unwrap().turn.is_none())
    );
    for s in &turned {
        let place = s.place.as_ref().unwrap();
        let t = place.turn.as_ref().expect("turned");
        let (a, b) = (t.at(s.from, 0.0), t.at(s.to, 0.0));
        assert!((a[1] - b[1]).abs() < 1e-6, "the chord along the paper");
        // The chord's middle at the panel's middle.
        let (rect, ..) = place.plan.as_ref().unwrap();
        assert!((0.5 * (a[0] + b[0]) - (rect.rect[0] + 0.5 * rect.rect[2])).abs() < 1e-6);
        // At 1:2000 a metre is half a millimetre, both ways.
        assert!((t.turn.k - 0.5).abs() < 1e-12);
        let symbols: Vec<[f64; 2]> = items(s)
            .into_iter()
            .filter_map(|i| match i {
                Item::Path(p)
                    if p.layer == Layer::Structures && p.closed && p.points.len() == 4 =>
                {
                    Some([p.points[0][0] + 1.0, p.points[0][1] + 1.0])
                }
                _ => None,
            })
            .collect();
        for m in d
            .structures
            .iter()
            .filter(|m| m.station >= s.from - 1e-6 && m.station <= s.to + 1e-6)
        {
            let want = t.turn.paper(m.xy);
            assert!(
                symbols
                    .iter()
                    .any(|c| (c[0] - want[0]).abs() < 1e-6 && (c[1] - want[1]).abs() < 1e-6),
                "{} at {want:?} on sheet {}: {symbols:?}",
                m.id,
                s.number
            );
        }
    }
}

/// The sheet over the bend at T3 says how far a station stands apart in
/// plan and profile; a straight one does not; the straightened plan
/// never; every true plan sheet has its station ticks and one north
/// arrow.
#[test]
fn a_bend_is_said_and_the_stations_ticked() {
    let (d, turned) = sheets_of(Some(PlanView::True));
    let t3 = d.structures.iter().find(|m| m.id == "T3").unwrap().station;
    let over = |s: &Sheet| s.from < t3 - 1.0 && s.to > t3 + 1.0;
    let note = |s: &Sheet| {
        texts(s)
            .iter()
            .any(|t| t.starts_with("True plan: on this bend"))
    };
    assert!(turned.iter().any(over), "a sheet over the bend");
    for s in &turned {
        assert_eq!(note(s), over(s), "sheet {} {}–{}", s.number, s.from, s.to);
        let arrows = items(s)
            .into_iter()
            .filter(|i| matches!(i, Item::Path(p) if p.title.as_deref() == Some("north")))
            .count();
        assert_eq!(arrows, 1, "one north arrow on sheet {}", s.number);
        let shown = texts(s);
        // The grid's step (half a millimetre a metre).
        let step = crate::nice_step((s.to - s.from).max(1.0), ((s.to - s.from) / 80.0).max(1.0));
        let ticks: Vec<String> = d
            .station_ticks(s.from, s.to, step)
            .iter()
            .map(|x| d.station_text(*x))
            .collect();
        assert!(
            ticks
                .iter()
                .any(|t| shown.iter().filter(|x| *x == t).count() >= 2),
            "a station both in the plan and under the profile on sheet {}",
            s.number
        );
    }
    let (_, straight) = sheets_of(None);
    assert!(!straight.iter().any(note));
}

/// What leaves a narrow true plan is cut at its edge and said: at the
/// bend the axis bulges past a panel 3 m wide either side; the
/// straightened plan cuts nothing there.
#[test]
fn what_the_true_plan_cuts_is_said() {
    let narrow = |view| {
        let o = Options {
            plan_half_width: 3.0,
            ..options(view)
        };
        let d = main_route(&o);
        sheets(&d, &o, &page_format("A3").unwrap())
            .into_iter()
            .flat_map(|s| s.warnings)
            .collect::<Vec<String>>()
    };
    let turned = narrow(Some(PlanView::True));
    assert!(
        turned
            .iter()
            .any(|w| w.starts_with("the true plan cuts") && w.contains("wire")),
        "{turned:?}"
    );
    assert!(!narrow(None).iter().any(|w| w.contains("true plan")));
    // The whole route at the default line width: the sheets end at T3 (each
    // straight), nothing cut across; the crossarms at a bend reaching a
    // little past the match line are no cut (the next sheet goes on).
    let o = Options {
        stations: None,
        ..options(Some(PlanView::True))
    };
    let d = main_route(&o);
    let all: Vec<String> = sheets(&d, &o, &page_format("A3").unwrap())
        .into_iter()
        .flat_map(|s| s.warnings)
        .collect();
    assert!(!all.iter().any(|w| w.contains("true plan")), "{all:?}");
}

/// An annotation's point clicked in the true plan is kept by its station
/// and offset and drawn back where it was clicked; a dimension measures
/// on the ground.
#[test]
fn annotations_in_the_true_plan_go_back_where_they_were_placed() {
    use crate::annotation::{Place, Shape, SheetAnnotation, SheetPoint, measured};
    let (_, turned) = sheets_of(Some(PlanView::True));
    let place = turned[0].place.as_ref().unwrap();
    let (panel, ..) = place.plan.as_ref().unwrap();
    let mm = [
        panel.rect[0] + 40.0,
        panel.rect[1] + 0.5 * panel.rect[3] + 7.0,
    ];
    let p = place.point(Place::Plan, mm).unwrap();
    let back = place.to_paper(&p).unwrap();
    assert!(
        (back[0] - mm[0]).abs() < 1e-6 && (back[1] - mm[1]).abs() < 1e-6,
        "{back:?}"
    );
    let q = place
        .point(Place::Plan, [mm[0] + 30.0, mm[1] + 40.0])
        .unwrap();
    let a = SheetAnnotation {
        id: "a1".into(),
        shape: Shape::Dimension,
        points: vec![p, q],
        text: String::new(),
        size: None,
    };
    // 50 mm on paper at 1:2000.
    assert_eq!(measured(&a, place).as_deref(), Some("100.0 m"));
    assert!(matches!(a.points[0], SheetPoint::Plan { .. }));
}

/// The project's drawings under the true plan stand where they are on
/// the ground (turned), as their straightened copy under the
/// straightened plan; the orthophoto is read at each pixel's ground
/// point through the turn.
#[test]
fn backgrounds_are_turned_not_warped() {
    struct Seen(Mutex<Vec<[f64; 2]>>);
    impl crate::background::PhotoSource for Seen {
        fn sample(&self, points: &[[f64; 2]], _: f64, out: &mut [Option<[u8; 3]>]) {
            self.0.lock().unwrap().extend_from_slice(points);
            out.fill(Some([90, 120, 150]));
        }
    }
    let template = Arc::new(
        SheetTemplate::parse(
            &format!(
                "{}\n[plan_background]\ndrawings = true\northophoto = true\ndpi = 50\n",
                crate::template::BUILTIN
            ),
            None,
            &[],
        )
        .unwrap(),
    );
    let o = Options {
        plan_view: Some(PlanView::True),
        ..options(None)
    }
    .with_template(template);
    let mut d = main_route(&o);
    let survey = ohl_background::Drawing {
        lines: vec![Polyline {
            layer: 0,
            color: [200, 0, 0],
            points: vec![[100.0, -20.0, 0.0], [500.0, -20.0, 0.0]],
            closed: false,
        }],
        ..Default::default()
    };
    d.add_background_drawing("survey", &survey, 60.0);
    let seen = Arc::new(Seen(Mutex::new(Vec::new())));
    d.set_photo("photo", Some(seen.clone()));
    let s = &sheets(&d, &o, &page_format("A3").unwrap())[0];
    let t = s.place.as_ref().unwrap().turn.as_ref().unwrap();
    let want = [t.turn.paper([100.0, -20.0]), t.turn.paper([500.0, -20.0])];
    let line = items(s)
        .into_iter()
        .find_map(|i| match i {
            Item::Path(p) if p.layer == Layer::BackgroundDrawings => Some(p.points.clone()),
            _ => None,
        })
        .expect("the drawing's line");
    // Every point on the turned line (cut where it enters the panel at
    // the sheet's start), its end where it ends on the ground.
    let (a, b) = (want[0], want[1]);
    let last = line.last().unwrap();
    assert!(line.len() >= 2 && (last[0] - b[0]).abs() < 1e-6 && (last[1] - b[1]).abs() < 1e-6);
    for p in &line {
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        assert!(
            cross.abs() < 1e-6 * (b[0] - a[0]).hypot(b[1] - a[1]),
            "{p:?}"
        );
    }
    // The photo: its first pixel's ground point through the turn.
    let (panel, ..) = s.place.as_ref().unwrap().plan.clone().unwrap();
    let image = items(s)
        .into_iter()
        .find_map(|i| match i {
            Item::Image(m) if m.layer == Layer::BackgroundPhoto => Some(m.clone()),
            _ => None,
        })
        .expect("the photo");
    assert_eq!(image.at, [panel.rect[0], panel.rect[1]]);
    let [w, h] = image.pixels.unwrap();
    let first = t.turn.ground([
        panel.rect[0] + 0.5 * panel.rect[2] / f64::from(w),
        panel.rect[1] + 0.5 * panel.rect[3] / f64::from(h),
    ]);
    let points = seen.0.lock().unwrap();
    assert!(
        points
            .iter()
            .any(|p| (p[0] - first[0]).abs() < 1e-6 && (p[1] - first[1]).abs() < 1e-6)
    );
}

/// The template's `[layout] plan_view` reads `"straightened"` and
/// `"true"`, refuses anything else; the options' choice wins over it.
#[test]
fn the_template_chooses_the_plan_view() {
    let with = |v: &str| {
        SheetTemplate::parse(
            &format!(
                "{}\n",
                crate::template::BUILTIN.replace(
                    "plan_view = \"straightened\"",
                    &format!("plan_view = \"{v}\"")
                )
            ),
            None,
            &[],
        )
    };
    assert_eq!(with("true").unwrap().layout.plan_view, PlanView::True);
    assert_eq!(
        with("straightened").unwrap().layout.plan_view,
        PlanView::Straightened
    );
    let e = format!("{:?}", with("curved").unwrap_err());
    assert!(
        e.contains("give \\\"straightened\\\" or \\\"true\\\"") || e.contains("straightened"),
        "{e}"
    );
    let o = Options::default().with_template(Arc::new(with("true").unwrap()));
    assert_eq!(o.plan_view(), PlanView::True);
    let o = Options {
        plan_view: Some(PlanView::Straightened),
        ..o
    };
    assert_eq!(o.plan_view(), PlanView::Straightened);
}

/// Every writer takes the true plan's sheets: DXF R12 and R2010, PDF,
/// SVG, PNG hold the bend's note.
#[test]
fn every_writer_draws_the_true_plan() {
    let (d, turned) = sheets_of(Some(PlanView::True));
    let t3 = d.structures.iter().find(|m| m.id == "T3").unwrap().station;
    let s = turned
        .iter()
        .find(|s| s.from < t3 - 1.0 && s.to > t3 + 1.0)
        .unwrap();
    let note = "True plan: on this bend";
    assert!(s.svg().contains(note));
    for v in [crate::dxf::DxfVersion::R12, crate::dxf::DxfVersion::R2010] {
        assert!(
            crate::dxf::write_dxf(&s.drawing, v, "sheet")
                .text
                .contains(note)
        );
    }
    let pdf = crate::pdf::write(&[&s.drawing], "true plan");
    assert!(pdf.starts_with(b"%PDF"));
    let (png, _) = crate::png::render(&s.drawing, 30.0).unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
}
