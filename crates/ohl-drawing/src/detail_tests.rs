// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plan detail insets (roadmap O26 item 5) on the example line's main
//! route (0 0 → T3 at 640 0, bending 10° left, → T5), A3 at 1:2000 from
//! station 300: a window of the true plan around a structure or a point
//! at its own scale, turned as the sheet or north up, with its frame,
//! title, scale and north arrow and its mark on the sheet's plan; on the
//! sheet holding its place, following a structure; NOT AVAILABLE when its
//! place is gone; drawn by every writer.

use crate::annotation::{Shape, SheetAnnotation, SheetPoint};
use crate::detail::{Detail, Target, Turned};
use crate::model::{Item, Layer};
use crate::template::PlanView;
use crate::tests::main_route;
use crate::{Options, RouteDrawing, Sheet, page_format, sheets};

/// The inset's box on the paper (80 × 60 mm).
const BOX: [[f64; 2]; 2] = [[250.0, 160.0], [330.0, 220.0]];

/// A detail inset `id` showing `text`, its place at `along` / `offset`
/// in the main route's plan, its box [`BOX`].
fn detail(id: &str, text: &str, along: f64, offset: f64) -> SheetAnnotation {
    let paper = |at: [f64; 2]| SheetPoint::Paper {
        route: "main".into(),
        along,
        at,
    };
    SheetAnnotation {
        id: id.into(),
        shape: Shape::Detail,
        points: vec![
            paper(BOX[0]),
            paper(BOX[1]),
            SheetPoint::Plan {
                route: "main".into(),
                along,
                offset,
            },
        ],
        text: text.into(),
        size: None,
    }
}

/// The options: A3 at 1:2000 from 300 m, the plan `view`, the insets.
fn options(view: PlanView, list: Vec<SheetAnnotation>) -> Options {
    Options {
        horizontal_scale: 2000.0,
        stations: Some([300.0, 1260.0]),
        plan_view: Some(view),
        annotations: list.into(),
        ..Options::default()
    }
}

/// The route and its sheets.
fn drawn(view: PlanView, list: Vec<SheetAnnotation>) -> (RouteDrawing, Vec<Sheet>) {
    let o = options(view, list);
    let d = main_route(&o);
    let s = sheets(&d, &o, &page_format("A3").unwrap());
    (d, s)
}

/// Every item of a sheet, inside clip regions too, with its clip.
fn flat(s: &Sheet) -> Vec<(&Item, Option<[f64; 4]>)> {
    s.drawing.flat()
}

/// The texts of a sheet on `layer`.
fn texts_on(s: &Sheet, layer: Layer) -> Vec<String> {
    flat(s)
        .into_iter()
        .filter_map(|(i, _)| match i {
            Item::Text(t) if t.layer == layer => Some(t.text.clone()),
            _ => None,
        })
        .collect()
}

/// The sheet holding station `s`.
fn holding(sheets: &[Sheet], s: f64) -> &Sheet {
    sheets
        .iter()
        .find(|x| x.place.as_ref().unwrap().holds(s))
        .unwrap()
}

/// The window's clip region (under the title row) of the inset of box
/// [`BOX`].
fn window(s: &Sheet) -> [f64; 4] {
    s.drawing
        .items
        .iter()
        .find_map(|i| match i {
            Item::Clip(c) if (c.rect[0] - BOX[0][0]).abs() < 1e-9 => Some(c.rect),
            _ => None,
        })
        .expect("the window")
}

#[test]
fn a_detail_reads_and_writes_its_text() {
    let d = Detail::parse("at=structure:T3; scale=1:200; label=A; turn=north").unwrap();
    assert_eq!(d.target, Target::Structure("T3".into()));
    assert_eq!(
        (d.scale, d.label.as_str(), d.turned),
        (200.0, "A", Turned::North)
    );
    assert_eq!(d.key(), "at=structure:T3;scale=200;label=A;turn=north");
    assert_eq!(Detail::parse(&d.key()).unwrap(), d);
    let p = Detail::parse("at=point").unwrap();
    assert_eq!(
        (p.scale, p.turned, p.name()),
        (500.0, Turned::Sheet, "Detail".into())
    );
    assert_eq!(p.key(), "at=point;scale=500");
    // Keys of later versions read past; a label keeps no separator.
    assert!(Detail::parse("at=point;colour=red").is_ok());
    let mut l = Detail::new(Target::Point);
    l.label = "B; east\nsecond line".into();
    assert_eq!(Detail::parse(&l.key()).unwrap().label, "B, east");
    for bad in [
        "",
        "scale=500",
        "at=tower",
        "at=structure:",
        "at=point;scale=0",
        "at=point;turn=up",
        "x",
    ] {
        assert!(Detail::parse(bad).is_err(), "{bad}");
    }
}

/// At structure T3 on the true plan: the window shows T3 at its middle
/// at 1:500, turned as the sheet (its mark an upright rectangle a quarter
/// of the window's size, 1:2000 against 1:500), with its title, scale,
/// north arrow and white ground; on the sheet holding T3 only.
#[test]
fn a_detail_shows_its_structure_at_its_own_scale() {
    let (d, s) = drawn(
        PlanView::True,
        vec![detail(
            "d1",
            "at=structure:T3;scale=500;label=A",
            640.0,
            0.0,
        )],
    );
    let t3 = d.structures.iter().find(|m| m.id == "T3").unwrap();
    let sheet = holding(&s, t3.station);
    for other in s.iter().filter(|x| x.number != sheet.number) {
        assert!(texts_on(other, Layer::Detail).is_empty());
    }
    let words = texts_on(sheet, Layer::Detail);
    assert!(
        words.contains(&"Detail A: structure T3".to_owned()),
        "{words:?}"
    );
    assert!(words.contains(&"1:500".to_owned()));
    assert!(words.contains(&"N".to_owned()));
    assert!(words.contains(&"A".to_owned()), "the mark's label");
    assert!(
        !sheet.warnings.iter().any(|w| w.contains("Detail")),
        "{:?}",
        sheet.warnings
    );
    // The window: T3's name at its middle, up and right of it.
    let w = window(sheet);
    assert_eq!(w[2], 80.0);
    let mid = [w[0] + 0.5 * w[2], w[1] + 0.5 * w[3]];
    let name = flat(sheet)
        .into_iter()
        .find_map(|(i, clip)| match i {
            Item::Text(t) if t.text == "T3" && clip == Some(w) => Some(t.at),
            _ => None,
        })
        .expect("T3's name in the window");
    assert!((name[0] - mid[0] - 1.8).abs() < 1e-6 && (name[1] - mid[1] + 1.8).abs() < 1e-6);
    // The white ground as large as the box, under the rest.
    assert!(sheet.drawing.items.iter().any(|i| matches!(
        i,
        Item::Fill(f) if f.layer == Layer::Detail && f.points[0] == BOX[0] && f.points[2] == BOX[1]
    )));
    // The mark: the window's outline at the sheet's scale, turned alike.
    let mark = flat(sheet)
        .into_iter()
        .find_map(|(i, _)| match i {
            Item::Path(p) if p.layer == Layer::Detail && p.pen.dash.is_some() => {
                Some(p.points.clone())
            }
            _ => None,
        })
        .expect("the mark");
    let (xs, ys): (Vec<f64>, Vec<f64>) = mark.iter().map(|p| (p[0], p[1])).unzip();
    let span = |v: &[f64]| {
        v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - v.iter().copied().fold(f64::INFINITY, f64::min)
    };
    assert!((span(&xs) - 0.25 * w[2]).abs() < 1e-6, "{}", span(&xs));
    assert!((span(&ys) - 0.25 * w[3]).abs() < 1e-6);
    let at = sheet
        .place
        .as_ref()
        .unwrap()
        .turn
        .as_ref()
        .unwrap()
        .turn
        .paper(t3.xy);
    let cx = 0.5
        * (xs.iter().copied().fold(f64::INFINITY, f64::min)
            + xs.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    assert!((cx - at[0]).abs() < 1e-6);
}

/// North up: the arrow points up the paper; on the straightened plan the
/// inset is drawn alike (the window is the true plan's) and marked
/// along the straightened axis.
#[test]
fn a_detail_turns_north_up_and_on_a_straightened_sheet() {
    let list = vec![detail("d1", "at=point;scale=250;turn=north", 500.0, 12.0)];
    for view in [PlanView::True, PlanView::Straightened] {
        let (_, s) = drawn(view, list.clone());
        let sheet = holding(&s, 500.0);
        let arrow = flat(sheet)
            .into_iter()
            .find_map(|(i, _)| match i {
                Item::Path(p)
                    if p.layer == Layer::Detail && p.title.as_deref() == Some("north") =>
                {
                    Some(p.points.clone())
                }
                _ => None,
            })
            .expect("the north arrow");
        // Its tip (the first point) straight above its base.
        let base = [
            0.5 * (arrow[1][0] + arrow[2][0]),
            0.5 * (arrow[1][1] + arrow[2][1]),
        ];
        assert!(
            (arrow[0][0] - base[0]).abs() < 1e-9 && arrow[0][1] < base[1],
            "{view:?}"
        );
        assert!(texts_on(sheet, Layer::Detail).contains(&"Detail: the point picked".to_owned()));
        assert!(texts_on(sheet, Layer::Detail).contains(&"1:250".to_owned()));
        // The mark around the point, in the plan panel.
        let place = sheet.place.as_ref().unwrap();
        let p = place
            .to_paper(&SheetPoint::Plan {
                route: "main".into(),
                along: 500.0,
                offset: 12.0,
            })
            .unwrap();
        let mark = flat(sheet)
            .into_iter()
            .find_map(|(i, clip)| match i {
                Item::Path(x) if x.layer == Layer::Detail && x.pen.dash.is_some() => {
                    Some((x.points.clone(), clip))
                }
                _ => None,
            })
            .expect("the mark");
        assert_eq!(mark.1, place.plan.as_ref().map(|(p, ..)| p.rect));
        let (lo, hi) = mark.0.iter().fold(
            ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
            |(lo, hi), q| {
                (
                    [lo[0].min(q[0]), lo[1].min(q[1])],
                    [hi[0].max(q[0]), hi[1].max(q[1])],
                )
            },
        );
        assert!(
            p[0] > lo[0] && p[0] < hi[0] && p[1] > lo[1] && p[1] < hi[1],
            "{view:?}"
        );
        assert!(sheet.warnings.is_empty() || !sheet.warnings.iter().any(|w| w.contains("Detail")));
    }
}

/// A structure no longer on the route, a point beyond its ends, a text
/// that does not read: NOT AVAILABLE in the box and in the warnings, the
/// frame and title still drawn; a structure moved: the inset follows it
/// to the sheet holding it now.
#[test]
fn a_detail_says_not_available_and_follows_its_structure() {
    let (d, s) = drawn(
        PlanView::True,
        vec![
            detail("gone", "at=structure:T99;label=G", 640.0, 0.0),
            detail("far", "at=point", 1_000_000.0, 0.0),
            // Kept at 400 m, but showing T5: drawn where T5 stands.
            detail("t5", "at=structure:T5;label=F", 400.0, 0.0),
        ],
    );
    let gone = holding(&s, 640.0);
    assert!(texts_on(gone, Layer::Detail).contains(&"NOT AVAILABLE".to_owned()));
    assert!(texts_on(gone, Layer::Detail).contains(&"Detail G: structure T99".to_owned()));
    assert!(
        gone.warnings
            .iter()
            .any(|w| w.contains("Detail G (gone): NOT AVAILABLE") && w.contains("T99")),
        "{:?}",
        gone.warnings
    );
    // Beyond the route's ends: on no sheet, said.
    assert!(
        s.iter()
            .any(|x| x.warnings.iter().any(|w| w.contains("far")))
    );
    let t5 = d.structures.iter().find(|m| m.id == "T5").unwrap().station;
    let on = holding(&s, t5);
    assert!(texts_on(on, Layer::Detail).contains(&"Detail F: structure T5".to_owned()));
    let kept_on = holding(&s, 400.0);
    if kept_on.number != on.number {
        assert!(!texts_on(kept_on, Layer::Detail).contains(&"Detail F: structure T5".to_owned()));
    }
    // A text that does not read.
    let (_, s) = drawn(PlanView::True, vec![detail("bad", "at=tower", 640.0, 0.0)]);
    let w = &holding(&s, 640.0).warnings;
    assert!(
        w.iter()
            .any(|w| w.contains("NOT AVAILABLE") && w.contains("does not read")),
        "{w:?}"
    );
}

/// Every writer draws the inset: SVG, PDF, PNG, DXF R12 (its white
/// ground left out and said) and R2010.
#[test]
fn every_writer_draws_a_detail() {
    let (_, s) = drawn(
        PlanView::True,
        vec![detail("d1", "at=structure:T3;label=A", 640.0, 0.0)],
    );
    let sheet = holding(&s, 640.0);
    let title = "Detail A: structure T3";
    assert!(sheet.svg().contains(title));
    for v in [crate::dxf::DxfVersion::R12, crate::dxf::DxfVersion::R2010] {
        let x = crate::dxf::write_dxf(&sheet.drawing, v, "sheet");
        assert!(x.text.contains(title) && x.text.contains("OHL_DETAIL"));
        assert_eq!(x.fills_left_out > 0, v == crate::dxf::DxfVersion::R12);
    }
    let pdf = crate::pdf::write(&[&sheet.drawing], "detail");
    assert!(crate::annotation_tests::pdf_text(&pdf).contains(&format!("({title})")));
    let (png, _) = crate::png::render(&sheet.drawing, 30.0).unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
}
