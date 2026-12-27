// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tables placed on the sheets (roadmap O26 item 2): a table of the line
//! continued over the next sheets and cut on the last, said; one of the
//! sheet's structures on every sheet with its own rows, merged; out of
//! date and not available said on the sheet; held by every output.

use std::collections::BTreeMap;
use std::sync::Arc;

use ohl_document::{Column, Table};

use crate::annotation::{Shape, SheetAnnotation, SheetPoint};
use crate::inset::{SheetTable, Tables};
use crate::model::{Item, Layer};
use crate::tests::main_route;
use crate::{Options, page_format, sheets};

fn options(list: Vec<SheetAnnotation>, tables: Tables) -> Options {
    Options {
        horizontal_scale: 1000.0,
        annotations: Arc::new(list),
        tables: Arc::new(tables),
        ..Options::default()
    }
}

/// A table on the paper of the sheet holding `along`, from (x, y) mm,
/// `w` × `h` mm.
fn table(id: &str, source: &str, along: f64, at: [f64; 4]) -> SheetAnnotation {
    let p = |x: f64, y: f64| SheetPoint::Paper {
        route: "main".into(),
        along,
        at: [x, y],
    };
    SheetAnnotation {
        id: id.into(),
        shape: Shape::Table,
        points: vec![p(at[0], at[1]), p(at[0] + at[2], at[1] + at[3])],
        text: source.into(),
        size: None,
    }
}

/// A report's table of `n` rows: `row 1` … `row n` and a number.
fn report(n: usize, out_of_date: Option<&str>) -> SheetTable {
    let mut t = Table::new(vec![Column::text("Pair"), Column::num("Distance (m)")]);
    for k in 1..=n {
        t.row(vec![
            format!("row {k}"),
            format!("{:.2}", 3.0 + k as f64 / 10.0),
        ]);
    }
    SheetTable {
        title: "Phase distances \"r1\"".into(),
        table: t,
        structures: None,
        merge: None,
        out_of_date: out_of_date.map(str::to_owned),
        notes: None,
    }
}

/// The texts of the tables' layer on a sheet.
fn texts(s: &crate::Sheet) -> Vec<String> {
    s.drawing
        .flat()
        .into_iter()
        .filter_map(|(i, _)| match i {
            Item::Text(t) if t.layer == Layer::Tables => Some(t.text.clone()),
            _ => None,
        })
        .collect()
}

/// The rows `row k` a sheet shows, by k.
fn rows(s: &crate::Sheet) -> Vec<usize> {
    texts(s)
        .iter()
        .filter_map(|t| t.strip_prefix("row ")?.parse().ok())
        .collect()
}

/// A report's 60 rows placed on the first sheet in room for 10: the rows
/// follow each other over the next sheets (each says where they go on),
/// the last sheet cuts the rest, said in the table and its warnings; a
/// continued table is shown (picked) there too.
#[test]
fn a_long_table_continues_on_the_next_sheets() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let first = sheets(&d, &base, &page);
    let n = first.len();
    assert!(n >= 2 && 9 * n < 60, "{n}");
    let along = first[0].from + 10.0;
    // 10 rows of 3.4 mm, the title and the heading: 12 × 3.4 = 40.8 mm.
    let a = table("t", "report:r1", along, [20.0, 20.0, 90.0, 41.0]);
    let o = options(
        vec![a.clone()],
        BTreeMap::from([("report:r1".to_owned(), Ok(report(60, None)))]),
    );
    let all = sheets(&d, &o, &page);
    // 9 rows a sheet (one line kept for "continued").
    let mut next = 1;
    for (k, s) in all.iter().enumerate() {
        let r = rows(s);
        assert_eq!(r, (next..next + 9).collect::<Vec<_>>(), "sheet {}", k + 1);
        next += 9;
        let t = texts(s);
        if k + 1 < n {
            assert!(
                t.contains(&format!("continued on sheet {}", k + 2)),
                "{t:?}"
            );
        }
        if k > 0 {
            assert!(t.iter().any(|x| x.ends_with("(continued)")), "{t:?}");
            let place = s.place.as_ref().unwrap();
            assert_eq!(place.continued, ["t"]);
            assert!(place.shows(&a));
        }
    }
    let last = all.last().unwrap();
    let left = 60 - 9 * n;
    assert!(
        texts(last).contains(&format!(
            "… {left} more rows left out: make the table taller"
        )),
        "{:?}",
        texts(last)
    );
    assert!(
        last.warnings
            .iter()
            .any(|w| w.contains(&format!("{left} rows left out"))),
        "{:?}",
        last.warnings
    );
    // Short enough: all of it on its sheet, nothing on the next.
    let o = options(
        vec![a],
        BTreeMap::from([("report:r1".to_owned(), Ok(report(10, None)))]),
    );
    let all = sheets(&d, &o, &page);
    assert_eq!(rows(&all[0]), (1..=10).collect::<Vec<_>>());
    assert!(texts(&all[1]).is_empty(), "{:?}", texts(&all[1]));
    assert!(all[1].place.as_ref().unwrap().continued.is_empty());
}

/// How many of its notes warn is under a table's title, on every sheet it goes
/// on to; its caption alone is not.
#[test]
fn what_a_table_warns_of_is_under_its_title() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let along = sheets(&d, &base, &page)[0].from + 10.0;
    let said = |words: &str, counted: bool| {
        let mut r = report(60, None);
        r.table.caption = words.into();
        r.notes = counted.then(|| words.into());
        let a = table("t", "report:r1", along, [20.0, 20.0, 120.0, 60.0]);
        let o = options(vec![a], BTreeMap::from([("report:r1".to_owned(), Ok(r))]));
        let all = sheets(&d, &o, &page);
        [0, 1].map(|k| texts(&all[k]).iter().any(|t| t.contains(words)))
    };
    assert_eq!(said("2 notes say NOT ON THE SAFE SIDE", true), [true, true]);
    assert_eq!(said("NOT ALL COUNTED: 2 notes", true), [true, true]);
    assert_eq!(said("counted by hand", false), [false, false]);
}

/// A table of a report saved before the line changed says so on the
/// sheet and in its warnings; a source not made says why; neither is
/// drawn silently.
#[test]
fn out_of_date_and_missing_tables_are_said_on_the_sheet() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let along = sheets(&d, &base, &page)[0].from + 10.0;
    let o = options(
        vec![
            table("t", "report:r1", along, [20.0, 20.0, 120.0, 60.0]),
            table("m", "report:gone", along, [150.0, 20.0, 80.0, 40.0]),
            table("u", "colours", along, [150.0, 70.0, 80.0, 30.0]),
        ],
        BTreeMap::from([
            (
                "report:r1".to_owned(),
                Ok(report(3, Some("changed since: 2 structure changed"))),
            ),
            (
                "report:gone".to_owned(),
                Err("no report \"gone\" on this line".to_owned()),
            ),
        ]),
    );
    let s = sheets(&d, &o, &page).remove(0);
    let t = texts(&s).join("\n");
    assert!(
        t.contains("OUT OF DATE: changed since: 2 structure changed"),
        "{t}"
    );
    assert!(
        t.contains("NOT AVAILABLE: no report \"gone\" on this line"),
        "{t}"
    );
    assert!(
        t.contains("NOT AVAILABLE: unknown source \"colours\""),
        "{t}"
    );
    for w in [
        "t (Check report \"r1\") out of date",
        "m (Check report \"gone\") not available",
    ] {
        assert!(
            s.warnings.iter().any(|x| x.contains(w)),
            "{w}: {:?}",
            s.warnings
        );
    }
}

/// A bill of the sheet's structures is drawn on every sheet with the
/// rows of the structures the sheet holds, alike rows merged (their
/// counts added, their structures listed).
#[test]
fn a_table_of_the_sheets_structures_is_on_every_sheet() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let ids: Vec<String> = d.structures.iter().map(|m| m.id.clone()).collect();
    let mut t = Table::new(vec![
        Column::text("Item"),
        Column::num("Count"),
        Column::text("Structures"),
    ]);
    let mut of = Vec::new();
    for id in &ids {
        // Every structure one "string X" and its own type.
        t.row(vec!["string X".into(), "2".into(), id.clone()]);
        t.row(vec![format!("type of {id}"), "1".into(), id.clone()]);
        of.extend([id.clone(), id.clone()]);
    }
    let bom = SheetTable {
        title: "Bill of materials".into(),
        table: t,
        structures: Some(of),
        merge: Some((1, 2)),
        out_of_date: None,
        notes: None,
    };
    let o = options(
        vec![table("b", "bom", 0.0, [20.0, 20.0, 120.0, 80.0])],
        BTreeMap::from([("bom".to_owned(), Ok(bom))]),
    );
    let all = sheets(&d, &o, &page);
    let mut seen = Vec::new();
    for s in &all {
        let t = texts(s);
        let held: Vec<&String> = ids
            .iter()
            .filter(|id| t.contains(&format!("type of {id}")))
            .collect();
        assert!(!held.is_empty(), "sheet {}: {t:?}", s.number);
        // The first row, of the strings: 2 per structure held, listed
        // (the texts column by column, each under its heading).
        let under = |h: &str| &t[t.iter().position(|x| x == h).unwrap() + 1];
        assert_eq!(under("Item"), "string X", "{t:?}");
        assert_eq!(under("Count"), &(2 * held.len()).to_string(), "{t:?}");
        let list: Vec<&str> = held.iter().map(|s| s.as_str()).collect();
        assert_eq!(under("Structures"), &list.join(", "));
        seen.extend(held.into_iter().cloned());
    }
    // Each structure on one sheet only (a match line's on the sheet it
    // starts).
    assert_eq!(seen, ids);
}

/// SVG, PDF, DXF and PNG hold the table as the preview draws it.
#[test]
fn every_output_holds_the_table() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let along = sheets(&d, &base, &page)[0].from + 10.0;
    let o = options(
        vec![table("t", "report:r1", along, [20.0, 20.0, 90.0, 40.0])],
        BTreeMap::from([("report:r1".to_owned(), Ok(report(3, None)))]),
    );
    let with = sheets(&d, &o, &page).remove(0);
    let without = sheets(&d, &base, &page).remove(0);
    assert!(with.svg().contains("row 2"));
    let dxf = crate::dxf::write(&with.drawing);
    assert!(dxf.contains("OHL_TABLES") && dxf.contains("row 2"));
    let pdf = crate::pdf::write(&[&with.drawing], "test");
    let mut found = false;
    let mut k = 0;
    while let Some(i) = find(&pdf[k..], b"stream\n") {
        let start = k + i + 7;
        let Some(end) = find(&pdf[start..], b"endstream") else {
            break;
        };
        if let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..start + end]) {
            found |= String::from_utf8_lossy(&data).contains("(row 2)");
        }
        k = start + end;
    }
    assert!(found, "the PDF holds the rows");
    let (a, ..) = crate::png::render(&with.drawing, 72.0).unwrap();
    let (b, ..) = crate::png::render(&without.drawing, 72.0).unwrap();
    assert_ne!(a, b);
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// A table lies on a white ground (part 2's question 1, 2026-12-13): a
/// filled rectangle as large as its frame under its texts and rules, in
/// SVG, PDF and PNG; DXF R12 cannot fill — left out there and said in the
/// file and the export's warnings.
#[test]
fn tables_lie_on_a_white_ground() {
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let along = sheets(&d, &base, &page)[0].from + 10.0;
    let o = options(
        vec![table("t", "report:r1", along, [20.0, 20.0, 90.0, 40.0])],
        BTreeMap::from([("report:r1".to_owned(), Ok(report(3, None)))]),
    );
    let with = sheets(&d, &o, &page).remove(0);
    let items = &with.drawing.items;
    let ground = items
        .iter()
        .position(|i| matches!(i, Item::Fill(f) if f.layer == Layer::Tables))
        .expect("a ground under the table");
    let Item::Fill(f) = &items[ground] else {
        unreachable!()
    };
    assert_eq!(f.color, crate::inset::GROUND);
    // As wide as the box placed, from its top; under every text of the
    // table (drawn before them).
    let xs: Vec<f64> = f.points.iter().map(|p| p[0]).collect();
    assert_eq!((xs[0], xs[1]), (20.0, 110.0), "{:?}", f.points);
    assert_eq!(f.points[0][1], 20.0);
    let first_text = items
        .iter()
        .position(|i| matches!(i, Item::Text(t) if t.layer == Layer::Tables))
        .unwrap();
    assert!(ground < first_text);
    // SVG and PDF fill it; the PNG differs from the sheet without it.
    assert!(with.svg().contains(r##"fill="#ffffff" stroke="none"/>"##));
    let pdf = crate::pdf::write(&[&with.drawing], "test");
    let mut filled = false;
    let mut k = 0;
    while let Some(i) = find(&pdf[k..], b"stream\n") {
        let start = k + i + 7;
        let Some(end) = find(&pdf[start..], b"endstream") else {
            break;
        };
        if let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..start + end]) {
            filled |= String::from_utf8_lossy(&data).contains("1.000 1.000 1.000 rg 56.693");
        }
        k = start + end;
    }
    assert!(
        filled,
        "the PDF fills the ground (its first corner at 20 mm)"
    );
    let mut bare = with.drawing.clone();
    bare.items.retain(|i| !matches!(i, Item::Fill(_)));
    let (a, ..) = crate::png::render(&with.drawing, 72.0).unwrap();
    let (b, ..) = crate::png::render(&bare, 72.0).unwrap();
    assert_ne!(a, b, "the ground hides what lies under the table");
    // DXF R12: left out, said in the file.
    let r12 = crate::dxf::write_dxf(&with.drawing, crate::dxf::DxfVersion::R12, "s");
    assert_eq!(r12.fills_left_out, 1);
    assert!(
        r12.text.contains(
            "999\n1 filled area(s) (the white ground of tables and detail insets) not written: R12 cannot fill"
        )
    );
    assert!(!r12.text.contains("HATCH"));
}

/// A cell that says something is not on the safe side or not checked is red
/// and has a bar at its left, on a sheet and in what the table says of
/// itself; a DXF of either version is what it was but for the colour of
/// these texts (2026-12-27).
#[test]
fn what_warns_in_a_table_is_red_with_a_bar() {
    use crate::dxf::{DxfVersion, write_dxf};
    use crate::inset::WARN_COLOR;
    let page = page_format("A4").unwrap();
    let base = options(Vec::new(), Tables::new());
    let d = main_route(&base);
    let along = sheets(&d, &base, &page)[0].from + 10.0;
    // The same table with `said` in a cell and in what it says of itself.
    let sheet = |said: &str| {
        let mut t = Table::new(vec![Column::text("Pair"), Column::text("Result")]);
        t.row(vec!["L1 – L2".into(), "3.10 m".into()]);
        t.row(vec!["L2 – L3".into(), format!("{said}: no swing")]);
        let t = SheetTable {
            title: "Distances".into(),
            table: t,
            structures: None,
            merge: None,
            out_of_date: Some(format!("{said}: the wind")),
            notes: None,
        };
        let o = options(
            vec![table("t", "report:r1", along, [20.0, 20.0, 120.0, 40.0])],
            BTreeMap::from([("report:r1".to_owned(), Ok(t))]),
        );
        sheets(&d, &o, &page).remove(0).drawing
    };
    let bars = |d: &crate::model::Drawing| -> Vec<crate::model::Fill> {
        let fills = d.flat().into_iter().filter_map(|(i, _)| match i {
            Item::Fill(f) if f.color == WARN_COLOR => Some(f.clone()),
            _ => None,
        });
        fills.collect()
    };
    let red = |d: &crate::model::Drawing| -> Vec<String> {
        let texts = d.flat().into_iter().filter_map(|(i, _)| match i {
            Item::Text(t) if t.color == WARN_COLOR && !t.text.starts_with("OUT") => {
                Some(t.text.clone())
            }
            _ => None,
        });
        texts.collect()
    };
    for said in ["NOT CHECKED", "NOT ALL CHECKED", "NOT ON THE SAFE SIDE"] {
        let with = sheet(said);
        assert_eq!(red(&with), [format!("{said}: no swing")]);
        let b = bars(&with);
        assert_eq!(b.len(), 2, "{b:?}");
        assert!(b.iter().all(|f| f.paper));
        assert!(with.svg().contains(&WARN_COLOR.hex()));
        // The DXF without the bars, and with the cell's text as it was: all
        // lines but those of its colour (62, 420) are the same.
        let mut before = with.clone();
        before
            .items
            .retain(|i| !matches!(i, Item::Fill(f) if f.color == WARN_COLOR));
        for i in &mut before.items {
            if let Item::Text(t) = i
                && t.text.ends_with(": no swing")
            {
                t.color = crate::model::Color::BLACK;
            }
        }
        for v in DxfVersion::ALL {
            let [new, old] = [&with, &before].map(|d| write_dxf(d, v, "s"));
            assert_eq!(new.fills_left_out, old.fills_left_out);
            assert_ne!(new.text, old.text);
            let plain = |t: &str| -> Vec<String> {
                let lines: Vec<&str> = t.lines().collect();
                let pairs = lines
                    .chunks(2)
                    .filter(|p| !matches!(p[0].trim(), "62" | "420"));
                pairs.map(|p| p.join(" ")).collect()
            };
            assert_eq!(plain(&new.text), plain(&old.text), "{v}");
        }
    }
    // Nothing of it: no bar, no red.
    let none = sheet("checked");
    assert!(bars(&none).is_empty() && red(&none).is_empty());
}
