// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The annotations drawn by hand on the sheets (roadmap O26 item 1): read
//! as kept, placed and found back on a sheet, drawn on the sheets that
//! show them — again when the sheet set is made with another station
//! range —, said when no sheet shows them, and held by every output.

use std::sync::Arc;

use crate::annotation::{self, Place, Shape, SheetAnnotation, SheetPoint};
use crate::model::{Item, Layer};
use crate::tests::main_route;
use crate::{Options, page_format, sheets};

/// The options of the test sheets: A4 at 1:1000 (several sheets), with
/// `list`.
fn options(list: Vec<SheetAnnotation>) -> Options {
    Options {
        horizontal_scale: 1000.0,
        annotations: Arc::new(list),
        ..Options::default()
    }
}

fn point(on: Place, along: f64, a: f64, b: f64) -> SheetPoint {
    let route = "main".to_owned();
    match on {
        Place::Plan => SheetPoint::Plan {
            route,
            along,
            offset: a,
        },
        Place::Profile => SheetPoint::Profile {
            route,
            along,
            height: a,
        },
        Place::Paper => SheetPoint::Paper {
            route,
            along,
            at: [a, b],
        },
    }
}

fn annotation(id: &str, shape: Shape, points: Vec<SheetPoint>, text: &str) -> SheetAnnotation {
    SheetAnnotation {
        id: id.into(),
        shape,
        points,
        text: text.into(),
        size: None,
    }
}

/// Every annotation item of a sheet, clipped ones too.
fn annotation_items(s: &crate::Sheet) -> Vec<Item> {
    s.drawing
        .flat()
        .into_iter()
        .filter(|(i, _)| match i {
            Item::Path(p) => p.layer == Layer::Annotation,
            Item::Text(t) => t.layer == Layer::Annotation,
            _ => false,
        })
        .map(|(i, _)| i.clone())
        .collect()
}

fn texts(s: &crate::Sheet) -> Vec<String> {
    annotation_items(s)
        .into_iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(t.text),
            _ => None,
        })
        .collect()
}

/// An annotation as the session keeps it (its JSON, with the fields only
/// the session reads) reads here.
#[test]
fn an_annotation_reads_as_kept() {
    let kept = r#"{"id":"ben-3","kind":"sheet","tool":"arrow","anchors":[
        {"on":"profile","route":"main","along":120.5,"height":31.0},
        {"on":"profile","route":"main","along":150.0,"height":12.0}],
        "text":"look here","author":"ben","time":"2026-12-13T09:00:00Z","size":3.5}"#;
    let a: SheetAnnotation = serde_json::from_str(kept).unwrap();
    assert_eq!(a.shape, Shape::Arrow);
    assert_eq!(a.place(), Some(Place::Profile));
    assert_eq!(a.route(), "main");
    assert_eq!(a.text_size(), 3.5);
    assert_eq!(a.points[0].along(), 120.5);
}

/// A point placed on a sheet's plan, profile or paper is found back at
/// the same place on the paper; the place under a click is the panel's.
#[test]
fn points_are_placed_and_found_back() {
    let o = options(Vec::new());
    let d = main_route(&o);
    let all = sheets(&d, &o, &page_format("A4").unwrap());
    assert!(all.len() >= 2, "{}", all.len());
    let place = all[1].place.as_ref().unwrap();
    let (plan, ..) = place.plan.as_ref().unwrap();
    let profile = &place.profile.0;
    let mid = |r: [f64; 4]| [r[0] + 0.5 * r[2], r[1] + 0.5 * r[3]];
    for (mm, on) in [
        (mid(plan.rect), Place::Plan),
        (mid(profile.rect), Place::Profile),
        ([5.0, 5.0], Place::Paper),
    ] {
        assert_eq!(place.place_at(mm), on);
        let p = place.locate(mm).unwrap();
        assert_eq!(p.place(), on);
        let back = place.to_paper(&p).unwrap();
        assert!((back[0] - mm[0]).abs() < 1e-9 && (back[1] - mm[1]).abs() < 1e-9);
        // Within the sheet's stretch; on the paper its middle.
        assert!(place.holds(p.along()), "{p:?}");
    }
    // Another route's point is not on this sheet.
    let other = SheetPoint::Profile {
        route: "branch".into(),
        along: place.from,
        height: 0.0,
    };
    assert!(place.to_paper(&other).is_none());
}

/// Each annotation is drawn on the sheets that show its stretch: a line
/// in the profile across a match line on both sheets, each its part
/// clipped to the panel; a text on the paper on the one sheet holding its
/// distance — again on the sheet holding it when the sheet set is made
/// with a station range; one outside the stations drawn is said.
#[test]
fn annotations_stay_on_their_sheets_when_the_set_is_made_again() {
    let o = options(Vec::new());
    let d = main_route(&o);
    let page = page_format("A4").unwrap();
    let plain = sheets(&d, &o, &page);
    let break_at = plain[0].to;
    let second_mid = 0.5 * (plain[1].from + plain[1].to);
    let list = vec![
        annotation(
            "a1",
            Shape::Line,
            vec![
                point(Place::Profile, break_at - 30.0, 20.0, 0.0),
                point(Place::Profile, break_at + 30.0, 20.0, 0.0),
            ],
            "",
        ),
        annotation(
            "a2",
            Shape::Text,
            vec![point(Place::Paper, second_mid, 40.0, 30.0)],
            "Paper note",
        ),
        annotation(
            "a3",
            Shape::Cloud,
            vec![
                point(Place::Plan, second_mid - 10.0, -8.0, 0.0),
                point(Place::Plan, second_mid + 10.0, 8.0, 0.0),
            ],
            "",
        ),
    ];
    let o = options(list.clone());
    let all = sheets(&d, &o, &page);
    let ids_on = |s: &crate::Sheet| -> Vec<&str> {
        let place = s.place.as_ref().unwrap();
        list.iter()
            .filter(|a| place.shows(a))
            .map(|a| a.id.as_str())
            .collect()
    };
    assert_eq!(ids_on(&all[0]), ["a1"]);
    assert_eq!(ids_on(&all[1]), ["a1", "a2", "a3"]);
    // Drawn: the line clipped on both, the text on the second only.
    for s in &all[..2] {
        let clipped = s.drawing.items.iter().any(|i| match i {
            Item::Clip(c) => c
                .items
                .iter()
                .any(|j| matches!(j, Item::Path(p) if p.layer == Layer::Annotation)),
            _ => false,
        });
        assert!(clipped, "sheet {}", s.number);
    }
    assert!(texts(&all[0]).is_empty());
    assert_eq!(texts(&all[1]), ["Paper note"]);
    assert!(
        all.iter()
            .all(|s| s.warnings.iter().all(|w| !w.contains("annotation")))
    );
    // The set made again from within the first sheet: the paper note goes
    // to the sheet holding its distance, whatever its number.
    let from = plain[0].from + 0.5 * (plain[0].to - plain[0].from);
    let ranged = Options {
        stations: Some([d.station_at(from), d.station_at(d.length)]),
        ..o.clone()
    };
    let again = sheets(&d, &ranged, &page);
    let holding: Vec<usize> = again
        .iter()
        .filter(|s| texts(s).iter().any(|t| t == "Paper note"))
        .map(|s| s.number)
        .collect();
    assert_eq!(holding.len(), 1, "{holding:?}");
    let s = &again[holding[0] - 1];
    assert!(s.from <= second_mid && second_mid < s.to);
    // A range leaving the paper note out: said on the first sheet.
    let short = Options {
        stations: Some([d.station_at(plain[0].from), d.station_at(plain[0].to)]),
        ..o.clone()
    };
    let cut = sheets(&d, &short, &page);
    let said: Vec<&String> = cut
        .iter()
        .flat_map(|s| &s.warnings)
        .filter(|w| w.contains("on no sheet"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("a2") && said[0].contains("a3"),
        "{}",
        said[0]
    );
}

/// The shapes: an arrow's head at its second point and its text at its
/// first; a dimension measuring what its ends span (the height in the
/// profile when it stands upright), its text in place of it when given;
/// a cloud closed around its rectangle; a text's lines.
#[test]
fn the_shapes_are_drawn_as_said() {
    let o = options(Vec::new());
    let d = main_route(&o);
    let all = sheets(&d, &o, &page_format("A4").unwrap());
    let place = all[0].place.as_ref().unwrap();
    let s = place.from + 50.0;
    let upright = annotation(
        "d",
        Shape::Dimension,
        vec![
            point(Place::Profile, s, 10.0, 0.0),
            point(Place::Profile, s, 22.5, 0.0),
        ],
        "",
    );
    assert_eq!(annotation::measured(&upright, place).unwrap(), "12.50 m");
    let flat = annotation(
        "f",
        Shape::Dimension,
        vec![
            point(Place::Profile, s, 10.0, 0.0),
            point(Place::Profile, s + 40.0, 11.0, 0.0),
        ],
        "",
    );
    assert_eq!(annotation::measured(&flat, place).unwrap(), "40.0 m");
    let on_paper = annotation(
        "p",
        Shape::Dimension,
        vec![
            point(Place::Paper, s, 10.0, 10.0),
            point(Place::Paper, s, 40.0, 50.0),
        ],
        "",
    );
    assert_eq!(annotation::measured(&on_paper, place).unwrap(), "50 mm");
    let list = vec![
        upright,
        annotation(
            "a",
            Shape::Arrow,
            vec![
                point(Place::Paper, s, 20.0, 20.0),
                point(Place::Paper, s, 60.0, 20.0),
            ],
            "tail",
        ),
        annotation(
            "c",
            Shape::Cloud,
            vec![
                point(Place::Paper, s, 100.0, 100.0),
                point(Place::Paper, s, 120.0, 110.0),
            ],
            "",
        ),
        annotation(
            "t",
            Shape::Text,
            vec![point(Place::Paper, s, 30.0, 150.0)],
            "one\ntwo",
        ),
        annotation(
            "g",
            Shape::Dimension,
            vec![
                point(Place::Paper, s, 10.0, 60.0),
                point(Place::Paper, s, 40.0, 60.0),
            ],
            "given",
        ),
    ];
    let o = options(list);
    let all = sheets(&d, &o, &page_format("A4").unwrap());
    let items = annotation_items(&all[0]);
    let t = texts(&all[0]);
    assert_eq!(t, ["12.50 m", "tail", "one", "two", "given"]);
    // The arrow's text ends before its tail (the head to the right).
    let tail = items
        .iter()
        .find_map(|i| match i {
            Item::Text(t) if t.text == "tail" => Some(t.clone()),
            _ => None,
        })
        .unwrap();
    assert!(tail.at[0] < 20.0);
    // The cloud: one closed path around its rectangle, bulging out.
    let cloud = items
        .iter()
        .find_map(|i| match i {
            Item::Path(p) if p.closed => Some(p.clone()),
            _ => None,
        })
        .unwrap();
    let (x0, x1) = cloud
        .points
        .iter()
        .fold((f64::MAX, f64::MIN), |r, p| (r.0.min(p[0]), r.1.max(p[0])));
    assert!(
        x0 < 100.0 && x0 > 97.0 && x1 > 120.0 && x1 < 123.0,
        "{x0} {x1}"
    );
    // The text's lines one under the other, in the annotations' colour.
    let find_text = |w: &str| {
        items
            .iter()
            .find_map(|i| match i {
                Item::Text(t) if t.text == w => Some(t.clone()),
                _ => None,
            })
            .unwrap()
    };
    let (one, two) = (find_text("one"), find_text("two"));
    assert!((two.at[1] - one.at[1] - 1.3 * annotation::TEXT_SIZE).abs() < 1e-9);
    assert_eq!(one.color, annotation::COLOR);
}

/// A click finds an annotation near its lines, inside its cloud or its
/// text; moved by a drag it keeps its place and its sheet.
#[test]
fn annotations_are_hit_and_moved() {
    let o = options(Vec::new());
    let d = main_route(&o);
    let all = sheets(&d, &o, &page_format("A4").unwrap());
    let place = all[0].place.as_ref().unwrap();
    let s = place.from + 50.0;
    let line = annotation(
        "l",
        Shape::Line,
        vec![
            point(Place::Paper, s, 10.0, 10.0),
            point(Place::Paper, s, 50.0, 10.0),
        ],
        "",
    );
    assert!(annotation::hit(&line, place, [30.0, 10.8], 1.0));
    assert!(!annotation::hit(&line, place, [30.0, 13.0], 1.0));
    let text = annotation(
        "t",
        Shape::Text,
        vec![point(Place::Paper, s, 10.0, 40.0)],
        "A longer note",
    );
    assert!(annotation::hit(&text, place, [20.0, 39.0], 0.5));
    assert!(!annotation::hit(&text, place, [20.0, 45.0], 0.5));
    let moved = annotation::moved(&line, place, [5.0, -2.0]).unwrap();
    assert_eq!(moved.points[0], point(Place::Paper, s, 15.0, 8.0));
    // In the profile: moved by its paper's distance, still in the profile.
    let p = place.profile.0.rect;
    let at = place
        .point(Place::Profile, [p[0] + 20.0, p[1] + 20.0])
        .unwrap();
    let up = annotation("u", Shape::Text, vec![at.clone()], "x");
    let moved = annotation::moved(&up, place, [0.0, -10.0]).unwrap();
    let (
        SheetPoint::Profile { height: h0, .. },
        SheetPoint::Profile {
            height: h1, along, ..
        },
    ) = (&at, &moved.points[0])
    else {
        panic!("{moved:?}");
    };
    // 10 mm at 1:200: 2 m higher.
    assert!((h1 - h0 - 2.0).abs() < 1e-9, "{h0} {h1}");
    assert!((along - at.along()).abs() < 1e-9);
}

/// The PDF's streams inflated, as text.
pub(crate) fn pdf_text(pdf: &[u8]) -> String {
    let mut out = String::new();
    let mut k = 0;
    while let Some(i) = find(&pdf[k..], b"stream\n") {
        let start = k + i + 7;
        let Some(end) = find(&pdf[start..], b"endstream") else {
            break;
        };
        if let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..start + end]) {
            out.push_str(&String::from_utf8_lossy(&data));
        }
        k = start + end;
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// SVG, PDF, DXF and PNG hold the annotations as the preview draws them
/// (the same drawing model).
#[test]
fn every_output_holds_the_annotations() {
    let base = options(Vec::new());
    let d = main_route(&base);
    let page = page_format("A4").unwrap();
    let s = sheets(&d, &base, &page)[0].from + 40.0;
    let o = options(vec![
        annotation(
            "a",
            Shape::Arrow,
            vec![
                point(Place::Paper, s, 60.0, 40.0),
                point(Place::Paper, s, 120.0, 70.0),
            ],
            "Check here",
        ),
        annotation(
            "c",
            Shape::Cloud,
            vec![
                point(Place::Paper, s, 150.0, 40.0),
                point(Place::Paper, s, 190.0, 70.0),
            ],
            "",
        ),
    ]);
    let with = sheets(&d, &o, &page).remove(0);
    let without = sheets(&d, &base, &page).remove(0);
    assert!(with.svg().contains("Check here"));
    let dxf = crate::dxf::write(&with.drawing);
    assert!(dxf.contains("OHL_ANNOTATION") && dxf.contains("Check here"));
    let pdf = crate::pdf::write(&[&with.drawing], "test");
    assert!(pdf_text(&pdf).contains("(Check here)"));
    let (a, ..) = crate::png::render(&with.drawing, 72.0).unwrap();
    let (b, ..) = crate::png::render(&without.drawing, 72.0).unwrap();
    assert_ne!(a, b);
}

/// A paper annotation placed on a larger paper falls outside a smaller
/// one: said in the sheet's warnings (partly or wholly), never silently
/// cut; on the paper it was placed on, nothing said.
#[test]
fn annotations_off_a_smaller_paper_are_said() {
    let base = options(Vec::new());
    let d = main_route(&base);
    let a3 = page_format("A3").unwrap();
    let s = sheets(&d, &base, &a3)[0].from + 10.0;
    let list = vec![
        annotation(
            "near",
            Shape::Text,
            vec![point(Place::Paper, s, 20.0, 30.0)],
            "Kept",
        ),
        annotation(
            "part",
            Shape::Cloud,
            vec![
                point(Place::Paper, s, 250.0, 150.0),
                point(Place::Paper, s, 330.0, 190.0),
            ],
            "",
        ),
        annotation(
            "far",
            Shape::Text,
            vec![point(Place::Paper, s, 380.0, 250.0)],
            "Far",
        ),
    ];
    let o = options(list);
    let on_a3 = sheets(&d, &o, &a3).remove(0);
    assert!(
        !on_a3
            .warnings
            .iter()
            .any(|w| w.contains("outside the paper")),
        "{:?}",
        on_a3.warnings
    );
    let on_a4 = sheets(&d, &o, &page_format("A4").unwrap());
    let first = on_a4
        .iter()
        .find(|x| x.place.as_ref().unwrap().holds(s))
        .unwrap();
    let said: Vec<&String> = first
        .warnings
        .iter()
        .filter(|w| w.contains("outside the paper"))
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("Cloud part runs partly outside the paper (297 × 210 mm"));
    assert!(said[1].starts_with("Text far lies wholly outside"));
}

/// A leader (roadmap O26 part 3): its text on the paper, its line from the
/// text's side facing its head to a point of the profile, an arrow head
/// there; drawn on the one sheet holding its head — again on the sheet
/// holding it when the set is made with a station range, the text at the
/// same place on the paper; its text dragged alone keeps the head, its
/// head dragged takes the text's sheet with it; held by every output.
#[test]
fn a_leader_goes_with_the_point_it_shows() {
    let base = options(Vec::new());
    let d = main_route(&base);
    let page = page_format("A4").unwrap();
    let plain = sheets(&d, &base, &page);
    let along = 0.5 * (plain[1].from + plain[1].to);
    let leader = annotation(
        "ld",
        Shape::Leader,
        vec![
            point(Place::Paper, along, 30.0, 25.0),
            point(Place::Profile, along, 20.0, 0.0),
        ],
        "Crossing\nroad 12",
    );
    assert_eq!(leader.target_place(), Some(Place::Profile));
    let o = options(vec![leader.clone()]);
    let all = sheets(&d, &o, &page);
    let on: Vec<usize> = all
        .iter()
        .filter(|s| texts(s).iter().any(|t| t == "Crossing"))
        .map(|s| s.number)
        .collect();
    assert_eq!(on, [2]);
    assert_eq!(texts(&all[1]), ["Crossing", "road 12"]);
    // The line from the text's right side (the head lies right of it),
    // not clipped: from the paper into the profile.
    let place = all[1].place.as_ref().unwrap();
    let head = place.to_paper(&leader.points[1]).unwrap();
    assert!(head[0] > 30.0, "{head:?}");
    let tail = annotation::leader_tail(&leader, [30.0, 25.0], head);
    let b = annotation::text_box(&leader, [30.0, 25.0]);
    assert!((tail[0] - b[2] - 1.0).abs() < 1e-9, "{tail:?} {b:?}");
    let line = all[1].drawing.items.iter().any(|i| {
        matches!(i, Item::Path(p) if p.layer == Layer::Annotation && p.points == vec![tail, head])
    });
    assert!(line, "the leader's line, unclipped");
    // A head left of the text: the line leaves its left side.
    let left = annotation::leader_tail(&leader, [30.0, 25.0], [5.0, 60.0]);
    assert!((left[0] - 29.0).abs() < 1e-9, "{left:?}");
    assert!(annotation::hit(&leader, place, [35.0, 24.0], 0.5));
    let mid = [0.5 * (tail[0] + head[0]), 0.5 * (tail[1] + head[1])];
    assert!(annotation::hit(&leader, place, mid, 0.5));
    // Made again from within the first sheet: on the sheet holding its
    // head, at the same place on the paper.
    let from = plain[0].from + 0.5 * (plain[0].to - plain[0].from);
    let ranged = Options {
        stations: Some([d.station_at(from), d.station_at(d.length)]),
        ..o.clone()
    };
    let again = sheets(&d, &ranged, &page);
    let holding: Vec<&crate::Sheet> = again
        .iter()
        .filter(|s| texts(s).iter().any(|t| t == "Crossing"))
        .collect();
    assert_eq!(holding.len(), 1);
    assert!(holding[0].from <= along && along < holding[0].to);
    let at = holding[0]
        .drawing
        .flat()
        .into_iter()
        .find_map(|(i, _)| match i {
            Item::Text(t) if t.text == "Crossing" => Some(t.at),
            _ => None,
        });
    assert_eq!(at, Some([30.0, 25.0]));
    // The text dragged alone: the head stays; the head dragged along the
    // profile onto the next sheet: the text's sheet follows it.
    let text_moved = annotation::moved_point(&leader, place, [10.0, 5.0], 0).unwrap();
    assert_eq!(text_moved.points[1], leader.points[1]);
    assert_eq!(text_moved.points[0], point(Place::Paper, along, 40.0, 30.0));
    let dx = (plain[1].to - along + 20.0) * place.h;
    let head_moved = annotation::moved_point(&leader, place, [dx, 0.0], 1).unwrap();
    let new_along = head_moved.points[1].along();
    assert!(new_along > plain[1].to, "{new_along}");
    assert!((head_moved.points[0].along() - new_along).abs() < 1e-9);
    assert!(!place.shows(&head_moved));
    // Every output holds it.
    let s = &all[1];
    assert!(s.svg().contains("Crossing"));
    let dxf = crate::dxf::write(&s.drawing);
    assert!(dxf.contains("OHL_ANNOTATION") && dxf.contains("road 12"));
    assert!(pdf_text(&crate::pdf::write(&[&s.drawing], "test")).contains("(Crossing)"));
    // A leader to the plan on profile-only sheets: on no sheet, said.
    let to_plan = annotation(
        "lp",
        Shape::Leader,
        vec![
            point(Place::Paper, along, 30.0, 25.0),
            point(Place::Plan, along, 5.0, 0.0),
        ],
        "Gate",
    );
    let profile_only = Options {
        plan: false,
        ..options(vec![to_plan])
    };
    let said: Vec<String> = sheets(&d, &profile_only, &page)
        .into_iter()
        .flat_map(|s| s.warnings)
        .filter(|w| w.contains("on no sheet"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("lp"));
}
