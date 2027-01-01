// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Regression tests of the sheets drawn with a template (2026-10-20):
//! the furniture inside the frame's padding, empty fields, the template's
//! words, the structures band row's format, the conductor-clearance label
//! clear of the structures, LiDAR dots, the corridor's sides and the
//! centreline.

use std::path::Path;
use std::sync::Arc;

use crate::furniture;
use crate::model::{Anchor, Color, Item, Layer};
use crate::template::SheetTemplate;
use crate::tests::{main_route, solved};
use crate::{
    ConductorClearance, ElevationPlace, Options, Revision, SheetFields, SheetInfo, curves,
    page_format, sheets,
};

fn examples() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// The example template's text.
fn example_text() -> String {
    std::fs::read_to_string(examples().join("sheet-templates/example-a1.ohlsheet")).unwrap()
}

/// A template from `text`, its images next to the example.
fn template(text: &str) -> Arc<SheetTemplate> {
    Arc::new(SheetTemplate::parse(text, Some(&examples().join("sheet-templates")), &[]).unwrap())
}

/// The options of the example sheets with template `t`: 1:1000 / 1:200,
/// the clearance line, the lines below the lowest conductor, the fields.
fn options(t: Arc<SheetTemplate>) -> Options {
    let (line, ..) = solved();
    let rules =
        ohl_clearance::RuleSet::load(&examples().join("synthetic-line/clearance-rules.ohlr"))
            .unwrap()
            .rules;
    let specs: Vec<ConductorClearance> = curves::conductor_clearances(&line, &rules)
        .0
        .into_iter()
        .map(|c| ConductorClearance {
            cases: Vec::new(),
            ..c
        })
        .collect();
    let mut fields = SheetFields::default();
    fields.values.insert("project_no".into(), "EX-1".into());
    fields
        .revisions
        .push(Revision::parse("A;2026-10-20;first issue;AB;CD"));
    Options {
        horizontal_scale: 1000.0,
        clearance: Some(7.0),
        fields,
        info: SheetInfo {
            line: "Synthetic".into(),
            date: "2026-10-20".into(),
            ..SheetInfo::default()
        },
        conductor_clearance: specs,
        ..Options::default()
    }
    .with_template(t)
}

/// The left and right ends of text `t` on paper (Helvetica's widths).
fn text_span(t: &crate::model::Text) -> (f64, f64) {
    let w = crate::pdf::text_width(&t.text, t.size, t.bold);
    match t.anchor {
        Anchor::Start => (t.at[0], t.at[0] + w),
        Anchor::Middle => (t.at[0] - w / 2.0, t.at[0] + w / 2.0),
        Anchor::End => (t.at[0] - w, t.at[0]),
    }
}

/// Regression (sheet defect 1): the title block, the revision table and
/// the legend lie inside the frame's padding — with the example template
/// and with a title block of 35/55/45/45 mm and 7 rows (180 mm, bottom
/// right, revisions and legend on it) — every text whole inside it (the
/// right-aligned values not cut by the frame), every line of theirs too.
#[test]
fn the_furniture_stays_inside_the_frame_padding() {
    let wide = example_text()
        .replace(
            "columns = [\"30 mm\", \"60 mm\", \"45 mm\", \"45 mm\"]",
            "columns = [\"35 mm\", \"55 mm\", \"45 mm\", \"45 mm\"]",
        )
        .replace(
            "rows = [\"20 mm\", \"8 mm\", \"8 mm\", \"8 mm\", \"8 mm\", \"8 mm\"]",
            "rows = [\"20 mm\", \"8 mm\", \"8 mm\", \"8 mm\", \"8 mm\", \"8 mm\", \"8 mm\"]",
        );
    assert_ne!(wide, example_text());
    for text in [example_text(), wide] {
        let t = template(&text);
        let o = options(t.clone());
        let page = t.page().unwrap();
        let d = main_route(&o);
        let s = sheets(&d, &o, &page);
        // A1 landscape, margins 20/10/10/10 mm, padding 6 mm.
        let inner = [26.0, 16.0, 841.0 - 30.0 - 12.0, 594.0 - 20.0 - 12.0];
        let (right, bottom) = (inner[0] + inner[2], inner[1] + inner[3]);
        for sheet in &s {
            let mut texts = 0;
            for (item, _) in sheet.drawing.flat() {
                match item {
                    Item::Text(x)
                        if matches!(
                            x.layer,
                            Layer::Title
                                | Layer::TitleFields
                                | Layer::Revisions
                                | Layer::Legend
                                | Layer::KeyMap
                        ) =>
                    {
                        texts += 1;
                        let (a, b) = text_span(x);
                        assert!(
                            a >= inner[0] - 1e-6 && b <= right + 1e-6,
                            "{:?} from {a:.1} to {b:.1} mm, the padding at {right:.1}",
                            x.text
                        );
                        assert!(x.at[1] <= bottom + 1e-6, "{:?} below", x.text);
                    }
                    Item::Path(p) if matches!(p.layer, Layer::Revisions | Layer::Legend) => {
                        for q in &p.points {
                            assert!(
                                q[0] >= inner[0] - 1e-6
                                    && q[0] <= right + 1e-6
                                    && q[1] <= bottom + 1e-6,
                                "{:?} at {q:?}",
                                p.layer
                            );
                        }
                    }
                    _ => {}
                }
            }
            assert!(texts > 20);
            let svg = sheet.svg();
            // The template's scales cell (`{scales}`).
            assert!(svg.contains("horizontal 1:1000 · vertical 1:200"));
        }
    }
}

/// A text that does not fit its cell is made smaller (to 40 %), a
/// revision cell's shortened with "…".
#[test]
fn texts_fit_their_cells() {
    // One line's height (3 mm): smaller, on one line.
    let (s, lines) = crate::furniture::fit_text("1:1000 / 1:200", 2.5, false, 10.0, 3.0);
    assert!((1.0..2.5).contains(&s), "{s}");
    assert_eq!(lines.len(), 1);
    let widest = lines
        .iter()
        .map(|l| crate::pdf::text_width(l, s, false))
        .fold(0.0, f64::max);
    assert!(widest <= 10.0 + 1e-9);
    let (s, t) =
        crate::furniture::fit_line("a very long description of a revision", 2.0, false, 12.0);
    assert!((s - 1.2).abs() < 1e-9 && t.ends_with('…'), "{s} {t}");
    assert!(crate::pdf::text_width(&t, s, false) <= 12.0);
    // Made smaller only, when that is enough.
    let (s, t) =
        crate::furniture::fit_line("a very long description of a revision", 2.0, false, 30.0);
    assert!(s < 2.0 && s > 1.2 && !t.ends_with('…'), "{s} {t}");
    assert_eq!(
        crate::furniture::fit_line("A", 2.0, false, 20.0),
        (2.0, "A".into())
    );
}

/// Regression (sheet defect 2): `{height_datum}` comes from the
/// coordinate system (a compound EPSG code's vertical part, a proj4
/// geoid); unknown, "unknown datum" or the template's `[if_empty]`; any
/// other field that comes out empty "–" (or the template's `"*"`), but a
/// station range's ends and the title lines may say nothing.
#[test]
fn empty_fields_leave_no_gap() {
    assert_eq!(crate::height_datum_of("EPSG:2056+5728"), "EPSG:5728");
    assert_eq!(
        crate::height_datum_of("+proj=somerc +geoidgrids=ch.gtx +units=m"),
        "geoid ch.gtx"
    );
    assert_eq!(crate::height_datum_of("EPSG:2056"), "");
    assert_eq!(crate::height_datum_of("local (invented)"), "");
    let head = "format = \"ohl-sheet-template\"\nversion = 1\n[title_block]\ncolumns = \
                [\"*\"]\nrows = [\"30 mm\"]\n[[title_block.cell]]\nat = [0, 0]\ntext = \
                \"H {height_datum}|C {crs}|D {drawn}|E {ends}|T {title3}\"\n[[field]]\nkey = \
                \"drawn\"\n";
    let svg = |t: &str, crs: &str| {
        let o = Options {
            info: SheetInfo {
                crs: crs.into(),
                ..SheetInfo::default()
            },
            ..Options::default()
        }
        .with_template(template(t));
        let d = main_route(&o);
        sheets(&d, &o, &page_format("A3").unwrap())[0].svg()
    };
    let s = svg(head, "");
    assert!(
        s.contains("H unknown datum|C unknown coordinate system|D –|E    (T1 – T3)|T <"),
        "{}",
        &s[s.find("H ").unwrap()..][..120]
    );
    let s = svg(head, "EPSG:2056+5728");
    assert!(s.contains("H EPSG:5728|C EPSG:2056+5728|"));
    // The project's height datum first (2026-10-21), over the coordinate
    // system's vertical part.
    let o = Options {
        info: SheetInfo {
            crs: "EPSG:2056+5728".into(),
            height_datum: "LN02 (EPSG:5728)".into(),
            ..SheetInfo::default()
        },
        ..Options::default()
    }
    .with_template(template(head));
    let s = sheets(&main_route(&o), &o, &page_format("A3").unwrap())[0].svg();
    assert!(s.contains("H LN02 (EPSG:5728)|C EPSG:2056+5728|"));
    let own = format!(
        "{head}[if_empty]\nheight_datum = \"sea level (not given)\"\n\"*\" = \"n/a\"\ntitle3 = \
         \"no title\"\n"
    );
    let s = svg(&own, "");
    assert!(s.contains("H sea level (not given)|C n/a|D n/a|E    (T1 – T3)|T no title<"));
    // A name neither computed nor declared is refused.
    let bad = SheetTemplate::parse(&format!("{head}[if_empty]\nnothing = \"x\""), None, &[]);
    assert!(bad.unwrap_err().contains("if_empty: no field \"nothing\""));
}

/// A value given for a field the project's info fills (a fields file's
/// `project`, a sheet's own `date` …) is kept where the project's info is
/// empty, and gives way to the info where that is given (decided
/// 2026-12-13); with neither, the field's own fallback as before.
#[test]
fn given_field_values_win_over_empty_project_info() {
    let head = "format = \"ohl-sheet-template\"\nversion = 1\n[title_block]\ncolumns = \
                [\"*\"]\nrows = [\"30 mm\"]\n[[title_block.cell]]\nat = [0, 0]\ntext = \
                \"P {project}|L {line}|D {date}|K {cases}|C {crs}|H {height_datum}|\"\n";
    let mut fields = SheetFields::default();
    for (k, v) in [
        ("project", "Example project"),
        ("line", "Line 7"),
        ("cases", "case 1"),
        ("crs", "local grid"),
        ("height_datum", "local datum"),
    ] {
        fields.values.insert(k.into(), v.into());
    }
    fields
        .per_sheet
        .entry("date".into())
        .or_default()
        .insert(1, "2026-01-02".into());
    let svg = |info: SheetInfo| {
        let o = Options {
            info,
            fields: fields.clone(),
            ..Options::default()
        }
        .with_template(template(head));
        sheets(&main_route(&o), &o, &page_format("A3").unwrap())[0].svg()
    };
    // No project info (a command-line run): the given values.
    let s = svg(SheetInfo::default());
    assert!(
        s.contains("P Example project|L Line 7|D 2026-01-02|K case 1|C local grid|H local datum|"),
        "{}",
        &s[s.find("P ").unwrap()..][..120]
    );
    // The project's info where given wins (it is the project's own).
    let s = svg(SheetInfo {
        project: "From the project".into(),
        crs: "EPSG:2056+5728".into(),
        ..SheetInfo::default()
    });
    assert!(s.contains(
        "P From the project|L Line 7|D 2026-01-02|K case 1|C EPSG:2056+5728|H local datum|"
    ));
    // Neither: the fallbacks as before (the crs's datum, today, "–").
    let o = Options {
        info: SheetInfo {
            crs: "EPSG:2056+5728".into(),
            ..SheetInfo::default()
        },
        ..Options::default()
    }
    .with_template(template(head));
    let s = sheets(&main_route(&o), &o, &page_format("A3").unwrap())[0].svg();
    assert!(
        s.contains(&format!(
            "P –|L –|D {}|K –|C EPSG:2056+5728|H EPSG:5728|",
            crate::today()
        )),
        "{}",
        &s[s.find("P ").unwrap()..][..120]
    );
}

/// `text` as an SVG holds it: escaped, but a leading `>` and a trailing
/// `<` (the element's ends) kept.
fn in_svg(text: &str) -> String {
    let core = text.trim_start_matches('>').trim_end_matches('<');
    format!(
        "{}{}{}",
        if text.starts_with('>') { ">" } else { "" },
        crate::model::escape(core),
        if text.ends_with('<') { "<" } else { "" }
    )
}

/// The revision table: the heading at the bottom, the newest revision at
/// the top, the oldest next to the heading.
#[test]
fn the_newest_revision_is_at_the_top() {
    let t = template(&example_text());
    let mut o = options(t);
    o.fields
        .revisions
        .push(Revision::parse("B;2026-11-02;second issue;AB;CD"));
    let mut d = main_route(&o);
    d.set_case("t");
    let svg = sheets(&d, &o, &page_format("A1").unwrap())[0].svg();
    let y_of = |text: &str| -> f64 {
        let end = svg.find(&format!(">{text}<")).expect(text);
        let start = svg[..end].rfind("<text").unwrap();
        let tag = &svg[start..end];
        let from = tag.find(" y=\"").unwrap() + 4;
        let to = from + tag[from..].find('"').unwrap();
        tag[from..to].parse().unwrap()
    };
    let (newest, oldest, heading) = (
        y_of("second issue"),
        y_of("first issue"),
        y_of("Description"),
    );
    assert!(newest < oldest, "{newest} {oldest}");
    assert!(oldest < heading, "{oldest} {heading}");
}

/// The scale bars' box in the bottom row grows with long bars: the bar
/// along the line ends before the bar up, which stays inside the box.
#[test]
fn long_scale_bars_get_room() {
    let t = template(&example_text());
    assert_eq!(t.scale_bar.place, "bottom");
    let o = options(t.clone());
    let (hl, vl) = furniture::scale_lengths(&t, &o);
    let (w, h) = furniture::scale_bars_size(&t, &o);
    let along = hl * 1000.0 / o.horizontal_scale;
    let up = vl * 1000.0 / o.vertical_scale;
    // As drawn in a box of w × h at its upper left corner (0, 0).
    let along_end = 4.0 + along;
    let up_x = w - 8.0;
    let up_top = h - 3.0 - up;
    assert!(along_end < up_x - 3.0, "{along_end} {up_x}");
    assert!(up_top >= 2.0, "{up_top}");
    // The lengths chosen: the box's 70 mm along; up as tall as its bar
    // (about 20 mm) needs.
    let mut chosen = (*t).clone();
    chosen.scale_bar.lengths.clear();
    let o2 = options(Arc::new(chosen.clone()));
    let (_, vl) = furniture::scale_lengths(&chosen, &o2);
    assert_eq!(
        furniture::scale_bars_size(&chosen, &o2),
        (70.0, (vl * 1000.0 / o2.vertical_scale + 6.0).max(16.0))
    );
}

/// Regression (sheet defect 3): every legend entry the export makes and
/// the panels' titles take the template's words (`[legend.labels]`, with
/// their placeholders; `[layout] plan_title`, `profile_title`); English
/// stays the default. Unknown entries and placeholders are refused.
#[test]
fn the_legend_and_titles_take_the_templates_words() {
    let t = template(&example_text());
    let o = options(t);
    let mut d = main_route(&o);
    d.set_case("t");
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let svg = s[0].svg();
    for text in [
        "Plan view",
        "Longitudinal profile",
        "centreline (axis of the line)",
        "load case t",
        "support",
        "ground on the centreline",
        "ground + 7 m (minimum clearance)",
        "match line<",
        "corridor ±25 m, near side (right): edge and ground",
        "corridor ±25 m, far side (left): edge and ground",
        "7.5 m under the lowest conductor of",
    ] {
        assert!(svg.contains(&in_svg(text)), "{text}");
    }
    for english in [
        ">Plan<",
        ">Profile<",
        "axis of the line<",
        "weather case",
        "ground on the axis",
        "match line (sheet",
        ">lowest conductor of",
    ] {
        assert!(!svg.contains(&in_svg(english)), "{english}");
    }
    // The built-in template: English.
    let o = Options {
        clearance: Some(7.0),
        ..Options::default()
    };
    let s = sheets(&main_route(&o), &o, &page_format("A1").unwrap());
    let svg = s[0].svg();
    assert!(svg.contains(">Plan<") && svg.contains(">Profile<"));
    let head = "format = \"ohl-sheet-template\"\nversion = 1\n";
    let err = |body: &str| SheetTemplate::parse(&format!("{head}{body}"), None, &[]).unwrap_err();
    assert!(err("[legend.labels]\nnothing = \"x\"").contains("no such entry"));
    assert!(err("[legend.labels]\naxis = \"{case}\"").contains("unknown field {case}"));
    assert!(err("[legend.labels]\nweather_case = \"{x}\"").contains("give {case}"));
}

/// Regression (sheet defect 4): the structures band row writes what its
/// `format` says — the type and extension where there are some, nothing
/// (no gap) where not, two lines at a line break.
#[test]
fn the_structures_band_row_has_a_format() {
    let m = crate::Mark {
        id: "T4".into(),
        station: 640.0,
        base: 500.0,
        top: 532.5,
        type_name: Some("D2 +3".into()),
        type_id: Some("D2".into()),
        extension: Some("+3".into()),
        ..crate::Mark::default()
    };
    let e = |f: &str, m: &crate::Mark| {
        crate::furniture::structure_entry(f, m, 1, &crate::format_station(m.station))
    };
    assert_eq!(e("{name} {type}", &m), ["T4 D2 +3"]);
    assert_eq!(
        e("{name}\n{type_id} ext. {extension}", &m),
        ["T4", "D2 ext. +3"]
    );
    assert_eq!(
        e("{name} ({station}, {height} m)", &m),
        ["T4 (0+640.0, 32.5 m)"]
    );
    let plain = crate::Mark {
        id: "T1".into(),
        ..crate::Mark::default()
    };
    assert_eq!(e("{name} {type}", &plain), ["T1"]);
    assert_eq!(e("{name}\n{type}", &plain), ["T1"]);
    // Drawn: the typed line's types in the row.
    let t = template(&example_text());
    let o = options(t);
    let mut d = main_route(&o);
    d.structures[1].type_name = Some("D2 +3".into());
    let svg = sheets(&d, &o, &page_format("A1").unwrap())[0].svg();
    assert!(svg.contains(">D2 +3<"));
    let err = SheetTemplate::parse(
        "format = \"ohl-sheet-template\"\nversion = 1\n[[band]]\nkind = \"stations\"\nformat = \
         \"{name}\"",
        None,
        &[],
    )
    .unwrap_err();
    assert!(err.contains("for the kind structures"));
    let err = SheetTemplate::parse(
        "format = \"ohl-sheet-template\"\nversion = 1\n[[band]]\nkind = \"structures\"\nformat = \
         \"{nothing}\"",
        None,
        &[],
    )
    .unwrap_err();
    assert!(err.contains("unknown field {nothing}"));
}

/// The boxes of the structures on a sheet: from the panel's top to the
/// bottom, the structure's width (its mast at level 1: 1 mm each side).
fn structure_columns(s: &crate::Sheet) -> Vec<f64> {
    s.drawing
        .flat()
        .iter()
        .filter_map(|(i, _)| match i {
            Item::Path(p) if p.layer == Layer::Structures && p.points.len() == 2 => {
                (p.points[0][0] == p.points[1][0]).then_some(p.points[0][0])
            }
            _ => None,
        })
        .collect()
}

/// Regression (sheet defect 5): the label of the line below the lowest
/// conductor lay over the tower in the middle of the sheet (T2); placed
/// `"auto"` it lies clear of every structure, `"middle"` keeps the old
/// place.
#[test]
fn the_conductor_clearance_label_keeps_clear_of_the_structures() {
    let label = |t: &str| {
        let o = options(template(t));
        let d = main_route(&o);
        let s = sheets(&d, &o, &page_format("A1").unwrap());
        let masts = structure_columns(&s[0]);
        assert!(!masts.is_empty());
        let texts: Vec<(f64, f64)> = s[0]
            .drawing
            .flat()
            .iter()
            .filter_map(|(i, _)| match i {
                Item::Text(x) if x.layer == Layer::ConductorClearance => Some(text_span(x)),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), 1);
        let (a, b) = texts[0];
        masts.iter().any(|x| *x > a - 1.0 && *x < b + 1.0)
    };
    let example = example_text();
    assert!(!label(&example), "auto: over a structure");
    let middle = example.replace("label_at = \"auto\"", "label_at = \"middle\"");
    assert!(label(&middle), "middle: the old place, over T2");
    assert!(
        SheetTemplate::parse(
            "format = \"ohl-sheet-template\"\nversion = 1\n[conductor_clearance]\nlabel_at = \
             \"left\"",
            None,
            &[]
        )
        .unwrap_err()
        .contains("give auto, middle, start or end")
    );
}

/// The LiDAR dots seen on a sheet: inside their clip region (the next
/// sheet's, faded beyond the match line, are clipped there).
fn seen_dots(s: &crate::Sheet) -> Vec<crate::model::Circle> {
    s.drawing
        .flat()
        .iter()
        .filter_map(|(i, clip)| match (i, clip) {
            (Item::Circle(c), Some(r))
                if c.layer == Layer::Lidar && crate::model::inside(c.centre, *r) =>
            {
                Some(c.clone())
            }
            _ => None,
        })
        .collect()
}

/// LiDAR points: kept within the corridor (beside the line, not beyond
/// its ends) and of the classes drawn; drawn as dots (one per class and
/// paper cell: what is drawn only), each class in its colour and in the
/// legend by its name; the export's classes over the template's; the
/// plan too when asked.
#[test]
fn lidar_points_are_drawn_within_the_corridor() {
    let text = example_text();
    let t = template(&text);
    let mut o = options(t);
    o.class_names = [
        (2, ("Ground".to_owned(), Some([1, 2, 3]))),
        (5, ("High vegetation".to_owned(), None)),
        (6, ("Building".to_owned(), None)),
        (7, ("Low noise".to_owned(), None)),
    ]
    .into();
    let mut d = main_route(&o);
    let points = vec![
        ([100.0, 10.0, 510.0], 5),   // in, a group style (3-5)
        ([100.0, 10.0, 510.0], 5),   // the same place: one dot
        ([100.0, 10.001, 510.0], 5), // within the same 0.2 mm cell
        ([200.0, -20.0, 505.0], 2),  // in
        ([200.0, 40.0, 505.0], 2),   // beyond the corridor (25 m)
        ([-30.0, 0.0, 505.0], 2),    // before the route's start
        ([300.0, 5.0, 520.0], 7),    // a class not drawn
        ([310.0, 5.0, 515.0], 6),    // in
    ];
    d.set_lidar(points.clone(), &o.lidar_class_list(), o.lidar_half_width());
    assert_eq!(o.lidar_half_width(), 25.0);
    assert_eq!(d.lidar.len(), 5, "{:?}", d.lidar);
    assert!(d.lidar.windows(2).all(|w| w[0].0[0] <= w[1].0[0]));
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let dots = seen_dots(&s[0]);
    assert_eq!(dots.len(), 3, "{dots:?}");
    // The template's colours (#2e8b57 the group 3-5, #b08850 ground).
    assert!(dots.iter().any(|c| c.fill == Some(Color(0x2e, 0x8b, 0x57))));
    assert!(dots.iter().any(|c| c.fill == Some(Color(0xb0, 0x88, 0x50))));
    let svg = s[0].svg();
    for t in [
        "LiDAR: vegetation (3-5)",
        "LiDAR: Ground (2)",
        "LiDAR: Building (6)",
    ] {
        assert!(svg.contains(t), "{t}");
    }
    // The export's classes over the template's; the plan too.
    let plan_too = template(&text.replace(
        "plan = false                  # seen from above",
        "plan = true",
    ));
    let o2 = Options {
        lidar_classes: Some(vec![2]),
        template: plan_too,
        ..o.clone()
    };
    let mut d2 = main_route(&o2);
    d2.set_lidar(points, &o2.lidar_class_list(), o2.lidar_half_width());
    assert_eq!(d2.lidar.len(), 1);
    let s = sheets(&d2, &o2, &page_format("A1").unwrap());
    assert_eq!(
        seen_dots(&s[0]).len(),
        2,
        "the profile's dot and the plan's"
    );
    assert!(!o2.template.lidar.styles.is_empty());
    assert_eq!(
        crate::template::class_codes("3-5, 7").unwrap(),
        [3, 4, 5, 7]
    );
    assert!(crate::template::class_codes("5-3").is_err());
}

/// The corridor's sides: the ground along both edges in the profile
/// (near: the right by default, the template may say left), each edge in
/// its own pen in the plan, the key map and the profile alike, both in
/// the legend; the ground on the axis always solid, left out only when
/// the template says so; the axis in the plan in the template's pen.
#[test]
fn the_corridor_sides_and_the_centreline() {
    let text = example_text().replace(
        "[layers]                      # pens by layer: width, colour, dash (any of them)",
        "[layers]\nOHL_GROUND = { width = \"0.4 mm\", colour = \"#6b3f12\", dash = \"2 2\" }",
    );
    let text = text.replace(
        "OHL_GROUND = { width = \"0.4 mm\", colour = \"#6b3f12\" }\n",
        "",
    );
    let o = options(template(&text));
    let d = main_route(&o);
    assert_eq!(
        d.corridor_ground.iter().map(|c| c.0).collect::<Vec<_>>(),
        [25.0, -25.0]
    );
    assert!(d.corridor_ground.iter().all(|c| !c.1.is_empty()));
    let near = Color(0x2a, 0x7f, 0x3f);
    let far = Color(0x7a, 0x3f, 0xa0);
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let flat = s[0].drawing.flat();
    let pens = |layer: Layer| -> Vec<Color> {
        flat.iter()
            .filter_map(|(i, _)| match i {
                Item::Path(p) if p.layer == layer => Some(p.pen.color),
                _ => None,
            })
            .collect()
    };
    for layer in [Layer::Corridor, Layer::GroundSide, Layer::KeyMap] {
        let p = pens(layer);
        assert!(
            p.contains(&near) && p.contains(&far),
            "{}: {p:?}",
            layer.name()
        );
    }
    // The plan: the near (right) edge below the axis on paper.
    let edge_y = |c: Color| {
        flat.iter()
            .find_map(|(i, _)| match i {
                Item::Path(p) if p.layer == Layer::Corridor && p.pen.color == c => {
                    Some(p.points[0][1])
                }
                _ => None,
            })
            .unwrap()
    };
    assert!(edge_y(near) > edge_y(far));
    // The ground on the axis: solid though its layer's pen is dashed.
    let ground: Vec<&crate::model::Path> = flat
        .iter()
        .filter_map(|(i, _)| match i {
            Item::Path(p) if p.layer == Layer::Ground => Some(p),
            _ => None,
        })
        .collect();
    assert!(!ground.is_empty() && ground.iter().all(|p| p.pen.dash.is_none()));
    // The axis in the template's pen (solid black).
    // (The last: the next sheet's, faded, is drawn first.)
    let axis = flat
        .iter()
        .filter_map(|(i, _)| match i {
            Item::Path(p) if p.layer == Layer::Centreline => Some(p.pen.clone()),
            _ => None,
        })
        .next_back()
        .unwrap();
    assert_eq!((axis.color, axis.dash), (Color::BLACK, None));
    // Near side left; no ground on the axis.
    let left = text
        .replace("near_side = \"right\"", "near_side = \"left\"")
        .replace(
            "ground = true                 # the ground",
            "ground = false                # the ground",
        );
    let o = options(template(&left));
    let d = main_route(&o);
    assert_eq!(
        d.corridor_ground.iter().map(|c| c.0).collect::<Vec<_>>(),
        [-25.0, 25.0]
    );
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let svg = s[0].svg();
    assert!(svg.contains("near side (left)"));
    assert!(
        !s[0]
            .drawing
            .flat()
            .iter()
            .any(|(i, _)| matches!(i, Item::Path(p) if p.layer == Layer::Ground))
    );
    // The built-in template: the axis as before (grey, dash-dot), one
    // corridor entry when no ground is drawn along it.
    let o = Options {
        corridor: Some(20.0),
        ..Options::default()
    };
    let mut d = main_route(&o);
    d.corridor_ground.clear();
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let axis = s[0]
        .drawing
        .flat()
        .iter()
        .find_map(|(i, _)| match i {
            Item::Path(p) if p.layer == Layer::Centreline => Some(p.pen.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(axis.color, Color(0x99, 0x99, 0x99));
    assert!(axis.dash.is_some());
    assert!(
        SheetTemplate::parse(
            "format = \"ohl-sheet-template\"\nversion = 1\n[corridor]\nnear_side = \"up\"",
            None,
            &[]
        )
        .unwrap_err()
        .contains("give right or left")
    );
}

/// A note over the key map is said.
#[test]
fn a_note_over_the_furniture_is_warned() {
    let text = example_text().replace("at = [\"4 mm\", \"-80 mm\"]", "at = [\"4 mm\", \"-40 mm\"]");
    let o = options(template(&text));
    let d = main_route(&o);
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    assert!(
        s[0].warnings
            .iter()
            .any(|w| w == "note 1 lies over the key map: move it in the template (its `at`)"),
        "{:?}",
        s[0].warnings
    );
    let o = options(template(&example_text()));
    let s = sheets(&main_route(&o), &o, &page_format("A1").unwrap());
    assert!(s[0].warnings.iter().all(|w| !w.starts_with("note ")));
}

/// What the points drawn are without stands on every sheet and on the
/// continuous drawing, whole, in red, in the strip over the panels where
/// nothing else is; without it a sheet is as before.
#[test]
fn what_a_sheet_is_without_is_said_on_top() {
    let said = |o: &Options| Options {
        not_all_checked: Some(format!(
            "NOT ALL CHECKED: without the LiDAR points of {} and 15 more",
            ["survey-2026_2600-1200_2056_5728-classified.laz"; 5].join(", ")
        )),
        ..o.clone()
    };
    let high = |t: &crate::model::Text| (t.at[1] - 0.72 * t.size, t.at[1] + 0.2 * t.size);
    let texts = |d: &crate::model::Drawing| -> Vec<crate::model::Text> {
        let flat = d.flat();
        let text = flat.iter().filter_map(|(i, _)| match i {
            Item::Text(t) => Some(t.clone()),
            _ => None,
        });
        text.collect()
    };
    // (The example's tables need an A1: on an A4 its panels lie over each
    // other.)
    for (t, pages) in [
        (SheetTemplate::builtin(), &["A4", "A1"][..]),
        (template(&example_text()).as_ref().clone(), &["A1"]),
    ] {
        let mut below = t.clone();
        below.layout.order = ["profile", "plan", "bands"].map(String::from).to_vec();
        for (t, plan, place) in [
            (&t, true, ElevationPlace::Above),
            (&t, false, ElevationPlace::Off),
            (&below, true, ElevationPlace::Above),
        ] {
            let mut o = options(Arc::new(t.clone()));
            o.plan = plan;
            o.elevations.place = place;
            let d = main_route(&o);
            for page in pages {
                let page = page_format(page).unwrap();
                let (before, with) = (sheets(&d, &o, &page), sheets(&d, &said(&o), &page));
                assert_eq!(before.len(), with.len());
                for (b, w) in before.iter().zip(&with) {
                    let n = b.drawing.items.len();
                    assert_eq!(b.drawing.items, w.drawing.items[..n]);
                    let mine = texts(&crate::model::Drawing {
                        items: w.drawing.items[n..].to_vec(),
                        ..w.drawing.clone()
                    });
                    let words: Vec<_> = mine.iter().map(|t| t.text.as_str()).collect();
                    assert_eq!(Some(words.join(" ")), said(&o).not_all_checked);
                    for t in &mine {
                        assert_eq!(t.color, crate::inset::WARN_COLOR);
                        assert!(t.size >= 1.0);
                        let (l, r) = text_span(t);
                        assert!(l > 0.0 && r < page.width, "{l:.1}–{r:.1} mm");
                        for u in texts(&b.drawing) {
                            let ((a0, a1), (b0, b1)) = (high(t), high(&u));
                            let (l1, r1) = text_span(&u);
                            assert!(
                                a1 <= b0 || b1 <= a0 || r <= l1 || r1 <= l,
                                "over \"{}\"",
                                u.text
                            );
                        }
                    }
                }
            }
            for made in [
                crate::drawing(&d, &said(&o)),
                crate::profile_model(&d, &said(&o)),
            ] {
                let all: Vec<_> = texts(&made).into_iter().map(|t| t.text).collect();
                assert!(
                    all.iter()
                        .any(|t| t.starts_with("NOT ALL CHECKED: without"))
                );
            }
        }
    }
}

/// A note `from = "drawing"` stands its `at` height under the drawing's
/// lowest row (the bands' station labels), whatever the frame: below every
/// band text and above the frame's bottom.
#[test]
fn a_note_from_the_drawing_stands_under_the_bands() {
    let mut text = example_text();
    text.push_str(
        "\n[[note]]\nfrom = \"drawing\"\nat = [\"4 mm\", \"3 mm\"]\nwidth = \"100 mm\"\nsize = \"2 mm\"\ntext = \"UNDER THE BANDS\"\n",
    );
    let o = options(template(&text));
    let s = sheets(&main_route(&o), &o, &page_format("A1").unwrap());
    let flat = s[0].drawing.flat();
    let note = flat
        .iter()
        .find_map(|(i, _)| match i {
            Item::Text(x) if x.text == "UNDER THE BANDS" => Some(x.at[1]),
            _ => None,
        })
        .expect("the note is drawn");
    let lowest_band = flat
        .iter()
        .filter_map(|(i, _)| match i {
            Item::Text(x) if x.layer == Layer::Bands => Some(x.at[1]),
            _ => None,
        })
        .fold(f64::MIN, f64::max);
    assert!(lowest_band > f64::MIN, "the example has bands");
    assert!(
        note > lowest_band,
        "the note at {note:.1} mm, the bands down to {lowest_band:.1} mm"
    );
    assert!(
        note < lowest_band + 20.0,
        "the note right under the bands, at {note:.1} mm"
    );
    assert!(
        SheetTemplate::parse(
            "format = \"ohl-sheet-template\"\nversion = 1\n[[note]]\nfrom = \"page\"\nat = [\"0 mm\", \"0 mm\"]\ntext = \"x\"",
            None,
            &[]
        )
        .is_err()
    );
}

/// The ground clearance band row: per span, the least distance from the
/// ground up to the one limit line (the lowest of the circuits' lines
/// below their lowest conductors), as found between the two lines'
/// vertices.
#[test]
fn the_ground_clearance_row_gives_the_reserve_to_the_limit() {
    let mut text = example_text();
    text.push_str(
        "\n[[band]]\nkind = \"ground_clearance\"\nheight = \"8 mm\"\nlabel = \"Reserve\"\ndecimals = 2\n",
    );
    let o = options(template(&text));
    let d = main_route(&o);
    let curves = crate::curves::curves(&d, &o.conductor_clearance, &[], "").0;
    let limit = crate::curves::envelope(&curves, "").expect("the example has ground rules");
    // The reserve over the whole route, by brute force every 10 cm.
    let ground = |s: f64| {
        d.ground.iter().find_map(|r| {
            r.windows(2).find_map(|w| {
                (s >= w[0][0] && s <= w[1][0])
                    .then(|| w[0][1] + (s - w[0][0]) / (w[1][0] - w[0][0]) * (w[1][1] - w[0][1]))
            })
        })
    };
    let lim = |s: f64| {
        limit.runs.iter().find_map(|r| {
            r.windows(2).find_map(|w| {
                (s >= w[0][0] && s <= w[1][0])
                    .then(|| w[0][1] + (s - w[0][0]) / (w[1][0] - w[0][0]) * (w[1][1] - w[0][1]))
            })
        })
    };
    let s = sheets(&d, &o, &page_format("A1").unwrap());
    let svg: String = s.iter().map(crate::Sheet::svg).collect();
    let mut found = 0;
    for w in d.stations.windows(2) {
        let (a, b) = (w[0].station, w[1].station);
        let n = ((b - a) * 10.0) as usize;
        let brute = (0..=n)
            .filter_map(|k| {
                let s = a + (b - a) * k as f64 / n as f64;
                Some(lim(s)? - ground(s)?)
            })
            .reduce(f64::min);
        if let Some(r) = brute
            && svg.contains(&format!(">{r:.2}<"))
        {
            found += 1;
        }
    }
    assert!(found > 0, "no reserve written");
}

/// The route, situation and phase plans take the template as the sheets
/// do (decided 2026-11-07): the example template's revision table (its
/// newest revision in the title block), legend box, key map and notes on
/// each plan's page; the route and situation plans with their scale bar
/// and north arrow.
#[test]
fn the_plans_take_the_templates_furniture() {
    let t = template(&example_text());
    let mut o = options(t);
    o.fields
        .revisions
        .push(Revision::parse("B;2026-11-07;second issue;AB;CD"));
    let mut d = main_route(&o);
    d.set_case("t");
    let page = page_format("A1").unwrap();
    let route = crate::plans::map_plan(
        &d,
        &o,
        &page,
        &crate::plans::MapPlan::new(crate::plans::MapKind::Route, Some(40.0)),
    );
    let phase = crate::plans::phase_plan(&d, &o, &page);
    assert!(!route.is_empty() && !phase.is_empty());
    for s in route.iter().chain(&phase) {
        let svg = s.svg();
        assert!(svg.contains(">second issue<"), "the revision table");
        assert!(svg.contains(">first issue<"));
        let layers: Vec<Layer> = s
            .drawing
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Path(p) => Some(p.layer),
                Item::Text(t) => Some(t.layer),
                _ => None,
            })
            .collect();
        // (The phase plan has no legend entries: no legend box.)
        for l in [Layer::Revisions, Layer::KeyMap] {
            assert!(layers.contains(&l), "{} missing", l.name());
        }
    }
    // The title block's revision: the newest of the table.
    let tb = route[0].svg();
    assert!(tb.contains(">B<"), "revision B in the title block");
    // The route plan's legend in the template's box (its title), its
    // scale bar written at its own scale.
    assert!(tb.contains(">Legend<"));
    assert!(tb.contains("1:10000"), "the plan's scale");
}

/// The panels' order (2026-11-10): `profile`, `plan`, `bands` puts the
/// plan between the profile and the band rows — the bands, which follow
/// the profile's stations, then stand under the plan, the station labels
/// under them. The other orders as before: the bands right under the
/// profile.
#[test]
fn the_plan_stands_between_the_profile_and_the_bands() {
    // Where the profile's and the plan's titles and the first band row
    // stand on the first sheet (y, mm from the top).
    let tops = |order: &str| {
        let text = example_text().replace(
            "order = [\"plan\", \"profile\", \"bands\"]",
            &format!("order = {order}"),
        );
        assert!(text.contains(&format!("order = {order}")));
        let o = options(template(&text));
        let d = main_route(&o);
        let sheet = &sheets(&d, &o, &page_format("A1").unwrap())[0];
        let flat = sheet.drawing.flat();
        let title = |t: &str| {
            flat.iter()
                .find_map(|(i, _)| match i {
                    Item::Text(x) if x.text == t => Some(x.at[1]),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no title {t}"))
        };
        let bands = flat
            .iter()
            .filter_map(|(i, _)| match i {
                Item::Path(p) if p.layer == Layer::Bands => {
                    p.points.iter().map(|q| q[1]).reduce(f64::min)
                }
                _ => None,
            })
            .fold(f64::INFINITY, f64::min);
        // The structures' elevations (the example template draws them
        // above the line): their lowest and highest point on paper.
        let elevations = flat
            .iter()
            .filter_map(|(i, _)| match i {
                Item::Path(p) if p.layer == Layer::Elevations => Some(&p.points),
                _ => None,
            })
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(q[1]), hi.max(q[1]))
            });
        assert!(elevations.0.is_finite(), "no elevation drawn");
        assert!(
            sheet.warnings.iter().all(|w| !w.contains("elevation")),
            "{:?}",
            sheet.warnings
        );
        (
            title("Longitudinal profile"),
            title("Plan view"),
            bands,
            elevations,
        )
    };
    // The plan between: the elevations stay at the top of the sheet, in a
    // strip of their own above the profile.
    let (profile, plan, bands, e) = tops(r#"["profile", "plan", "bands"]"#);
    assert!(profile < plan && plan < bands, "{profile} {plan} {bands}");
    assert!(e.1 < profile + 2.0, "{e:?} above the profile at {profile}");
    // The other orders: on the plan, as before.
    let (profile, plan, bands, e) = tops(r#"["profile", "bands", "plan"]"#);
    assert!(profile < bands && bands < plan, "{profile} {plan} {bands}");
    assert!(e.0 > plan, "{e:?} on the plan from {plan}");
    let (profile, plan, bands, e) = tops(r#"["plan", "profile", "bands"]"#);
    assert!(
        plan < profile && profile < bands,
        "{profile} {plan} {bands}"
    );
    assert!(
        e.0 > plan && e.1 < profile,
        "{e:?} on the plan {plan} to {profile}"
    );
}

/// The material lists of the structures (roadmap O26 item 4): off by
/// default (the sheets as before); shown by the template, each over its
/// structure's name inside the profile, the profile keeping room for the
/// longest; a structure not in the lists says "parts not known", on the
/// sheet and in the warnings; lists not made said; lists that cannot keep
/// clear of each other said.
#[test]
fn material_lists_over_the_structures() {
    use crate::materials::{Assembly, Materials, StructureMaterials};
    let plain = Options {
        horizontal_scale: 1000.0,
        ..Options::default()
    };
    let d = main_route(&plain);
    let page = page_format("A3").unwrap();
    let lists = |d: &crate::RouteDrawing, name: &str| -> Materials {
        d.structures
            .iter()
            .skip(1)
            .map(|m| {
                (
                    m.id.clone(),
                    StructureMaterials {
                        structure_type: Some("DA 400".into()),
                        extension: Some("+3".into()),
                        assemblies: vec![Assembly {
                            name: name.into(),
                            count: 3,
                            wires: vec!["L1".into(), "L2".into(), "L3".into()],
                        }],
                        problems: Vec::new(),
                        ..Default::default()
                    },
                )
            })
            .collect()
    };
    let shown = |o: &Options| -> Options {
        let mut t = (*o.template).clone();
        t.structure_materials.show = true;
        Options {
            template: Arc::new(t),
            ..o.clone()
        }
    };
    // Off: no list, the sheets as without lists made.
    let with_lists = Options {
        materials: Some(Arc::new(lists(&d, "I-123"))),
        ..plain.clone()
    };
    let a = sheets(&d, &plain, &page);
    let b = sheets(&d, &with_lists, &page);
    assert_eq!(a[0].svg(), b[0].svg());
    // Shown: over each name, inside the profile.
    let o = shown(&with_lists);
    let all = sheets(&d, &o, &page);
    let s = &all[0];
    let flat = s.drawing.flat();
    let texts_on = |layer: Layer| -> Vec<(String, [f64; 2])> {
        flat.iter()
            .filter_map(|(i, _)| match i {
                Item::Text(t) if t.layer == layer => Some((t.text.clone(), t.at)),
                _ => None,
            })
            .collect()
    };
    let lists_drawn = texts_on(Layer::Materials);
    let names = texts_on(Layer::Structures);
    let place = s.place.as_ref().unwrap();
    let top = place.profile.0.rect[1];
    let first = &d.structures[0].id;
    let mut seen = 0;
    for m in d
        .structures
        .iter()
        .filter(|m| s.from <= m.station && m.station <= s.to)
    {
        // Its name in the profile (the plan writes it too).
        let r = place.profile.0.rect;
        let Some((_, name_at)) = names
            .iter()
            .find(|(t, at)| t == &m.id && at[1] > r[1] && at[1] < r[1] + r[3])
        else {
            continue;
        };
        seen += 1;
        let x = place.left + (m.station - place.from) * place.h;
        // The list's lines: within 25 mm of the mast, over the name.
        let own: Vec<&(String, [f64; 2])> = lists_drawn
            .iter()
            .filter(|(_, at)| (at[0] - x).abs() < 25.0 && at[1] < name_at[1] - 2.0)
            .collect();
        let words: Vec<&str> = own.iter().map(|(t, _)| t.as_str()).collect();
        if &m.id == first {
            assert!(words.contains(&"parts not known"), "{words:?}");
        } else {
            assert!(
                words.contains(&"DA 400 +3") && words.contains(&"3 × I-123"),
                "{words:?}"
            );
        }
        assert!(own.iter().all(|(_, at)| at[1] > top), "inside the profile");
    }
    assert!(seen >= 2, "{seen}");
    assert!(
        all.iter()
            .flat_map(|s| &s.warnings)
            .any(|w| w.starts_with(&format!("material list of {first}: parts not known"))),
        "{:?}",
        all[0].warnings
    );
    // The full form: the wire points too.
    let mut t = (*o.template).clone();
    t.structure_materials.form = crate::materials::Form::Full;
    let full = Options {
        template: Arc::new(t),
        ..o.clone()
    };
    let svg = sheets(&d, &full, &page)[0].svg();
    assert!(svg.contains("3 × I-123: L1 L2 L3"));
    // Shown but not made: said.
    let missing = shown(&plain);
    let said = &sheets(&d, &missing, &page)[0].warnings;
    assert!(
        said.iter().any(|w| w.contains("not made for these sheets")),
        "{said:?}"
    );
    // Long lists of structures close on paper: said.
    let small = shown(&Options {
        horizontal_scale: 20000.0,
        materials: Some(Arc::new(lists(
            &d,
            "a long insulator assembly name 1234567890",
        ))),
        ..plain.clone()
    });
    let d = main_route(&small);
    let said: Vec<String> = sheets(&d, &small, &page)
        .into_iter()
        .flat_map(|s| s.warnings)
        .filter(|w| w.contains("lie over another text"))
        .collect();
    assert!(!said.is_empty());
}

/// A material list keeps clear of what is drawn of the structures — its
/// own and its neighbours' (review of 2026-12-13: a list at the panel's
/// right edge ran into its tower): on the example sheets with every
/// structure drawn as a tall lattice body, its top cut at the panel's top
/// so that each name lies over its own mast, no line of a list crosses a
/// line of a structure where it is drawn, and none is said to lie over
/// another.
#[test]
fn material_lists_keep_clear_of_the_structures_drawn() {
    use crate::materials::{Materials, StructureMaterials, crosses};
    let plain = Options {
        horizontal_scale: 1000.0,
        ..Options::default()
    };
    let mut d = main_route(&plain);
    for m in &mut d.structures {
        let (s, b, top) = (m.station, m.base, m.top + 60.0);
        let at = |k: f64| b + k * (top - b);
        let side = |dx: f64| vec![[s + 4.0 * dx, 0.0, b], [s + 1.5 * dx, 0.0, top]];
        let width = |k: f64| 4.0 - 2.5 * k;
        let mut members = vec![side(-1.0), side(1.0)];
        for k in 0..10 {
            let (k0, k1) = (k as f64 / 10.0, (k + 1) as f64 / 10.0);
            members.push(vec![
                [s - width(k0), 0.0, at(k0)],
                [s + width(k1), 0.0, at(k1)],
            ]);
        }
        m.members = members;
    }
    let lists: Materials = d
        .structures
        .iter()
        .map(|m| {
            (
                m.id.clone(),
                StructureMaterials {
                    structure_type: Some("type-02".into()),
                    extension: None,
                    assemblies: vec![crate::materials::Assembly {
                        name: "string suspension 3.500 m".into(),
                        count: 2,
                        wires: Vec::new(),
                    }],
                    problems: Vec::new(),
                    ..Default::default()
                },
            )
        })
        .collect();
    let mut t = (*plain.template).clone();
    t.structure_materials.show = true;
    let o = Options {
        template: Arc::new(t),
        materials: Some(Arc::new(lists)),
        ..plain
    };
    let all = sheets(&d, &o, &page_format("A3").unwrap());
    let mut lines = 0;
    for s in &all {
        let flat = s.drawing.flat();
        let members: Vec<(&crate::model::Path, Option<[f64; 4]>)> = flat
            .iter()
            .filter_map(|(i, clip)| match i {
                Item::Path(p) if p.layer == Layer::Members => Some((p, *clip)),
                _ => None,
            })
            .collect();
        assert!(!members.is_empty());
        for (i, _) in &flat {
            let Item::Text(x) = i else { continue };
            if x.layer != Layer::Materials {
                continue;
            }
            lines += 1;
            let w = crate::pdf::text_width(&x.text, x.size, false);
            let b = [
                x.at[0],
                x.at[1] - x.size,
                x.at[0] + w,
                x.at[1] + 0.3 * x.size,
            ];
            for (p, clip) in &members {
                // Where the path is drawn: inside its clip.
                let b = clip.map_or(b, |r| {
                    [
                        b[0].max(r[0]),
                        b[1].max(r[1]),
                        b[2].min(r[0] + r[2]),
                        b[3].min(r[1] + r[3]),
                    ]
                });
                if b[0] > b[2] || b[1] > b[3] {
                    continue;
                }
                assert!(
                    !crosses(b, std::slice::from_ref(&p.points)),
                    "sheet {}: \"{}\" at {:?} over {:?}",
                    s.number,
                    x.text,
                    x.at,
                    p.title
                );
            }
        }
        assert!(
            !s.warnings.iter().any(|w| w.contains("lie over")),
            "{:?}",
            s.warnings
        );
    }
    assert!(lines >= 2 * d.structures.len(), "{lines}");
}

/// Several station ranges of a route (roadmap O26 item 3): each its own
/// series of sheets in the one set, in station order, numbered on; the
/// route's notes said once; the end of a range held by its own last
/// sheet; the optimised paper over every range; ranges that overlap
/// refused.
#[test]
fn several_station_ranges_number_on() {
    let plain = Options {
        horizontal_scale: 1000.0,
        ..Options::default()
    };
    let d = main_route(&plain);
    let page = page_format("A4").unwrap();
    let one = |r: [f64; 2]| {
        crate::sheet_layout(
            &d,
            &Options {
                stations: Some(r),
                ..plain.clone()
            },
            &page,
        )
    };
    let (a, b) = ([0.0, 400.0], [600.0, 1100.0]);
    let (first, second) = (one(a), one(b));
    // Given in any order, either end first.
    let o = Options {
        stations: Some([1100.0, 600.0]),
        more_stations: vec![a],
        ..plain.clone()
    };
    let both = crate::sheet_layout(&d, &o, &page);
    assert_eq!(both.len(), first.len() + second.len());
    for (k, sl) in both.iter().enumerate() {
        assert_eq!(sl.number, k + 1);
        let (want, range) = if k < first.len() {
            (&first[k], 0)
        } else {
            (&second[k - first.len()], 1)
        };
        assert_eq!((sl.from, sl.to, sl.range), (want.from, want.to, range));
    }
    // The route's notes once, on the set's first sheet.
    for w in &second[0].warnings {
        if first[0].warnings.contains(w) {
            assert!(!both[first.len()].warnings.contains(w), "{w}");
        }
    }
    // The sheets drawn: numbered on, each range's last sheet holding its
    // end.
    let drawn = sheets(&d, &o, &page);
    assert_eq!(drawn.len(), both.len());
    let last_of_first = drawn[first.len() - 1].place.as_ref().unwrap();
    assert!(last_of_first.last && last_of_first.holds(last_of_first.to));
    assert!(first.len() == 1 || !drawn[0].place.as_ref().unwrap().last);
    // One sheet alone: the same as in the set.
    let alone = crate::sheet(&d, &o, &page, first.len() + 1).unwrap();
    assert_eq!(alone.svg(), drawn[first.len()].svg());
    // The optimised paper: one choice over both ranges.
    let opt = crate::paper::Optimise::from_names(&["A3".into(), "A4".into()], false).unwrap();
    let best = crate::paper::best(&d, &o, &opt).unwrap();
    assert!(best.layout.iter().any(|s| s.range == 1));
    assert_eq!(
        best.layout.iter().map(|s| s.number).collect::<Vec<_>>(),
        (1..=best.layout.len()).collect::<Vec<_>>()
    );
    // Overlapping ranges refused, touching ones not.
    assert!(crate::check_station_ranges(&[[0.0, 500.0], [400.0, 900.0]]).is_err());
    assert_eq!(
        crate::check_station_ranges(&[[900.0, 500.0], [0.0, 500.0]]),
        Ok(vec![[0.0, 500.0], [500.0, 900.0]])
    );
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-ranges-{}", std::process::id())),
    );
    let overlapping = Options {
        stations: Some([0.0, 500.0]),
        more_stations: vec![[400.0, 900.0]],
        ..plain
    };
    let e = crate::export::Export {
        page: Some(page),
        ..Default::default()
    };
    let refused =
        crate::export::write_route(&d, &overlapping, &e, &dir, &ohl_core::budget::Budget::new());
    assert!(refused.unwrap_err().contains("overlap"));
    let _ = std::fs::remove_dir_all(dir);
}

/// The title, notes and appendix pages of a set (roadmap O26 item 3):
/// off by default; the title page with the drawing list listing every
/// page in order; the notes over the template's and the project's
/// paragraphs; an appendix table continued over pages, an out-of-date
/// one said on every page it is on and in the warnings, one not made said
/// as not available; every page in the files, numbered 00, 01 …, A1 ….
#[test]
fn title_notes_and_appendix_pages() {
    use crate::inset::SheetTable;
    use crate::template::SetPagesChoice;
    use ohl_document::{Column, Table};
    let plain = Options {
        horizontal_scale: 1000.0,
        ..Options::default()
    };
    let d = main_route(&plain);
    let page = page_format("A3").unwrap();
    let drawn = sheets(&d, &plain, &page);
    // Off by default: no page.
    assert!(!crate::pages::wanted(&plain));
    assert_eq!(
        crate::pages::set_pages(&d, &plain, &drawn),
        Default::default()
    );
    // A long table, out of date, and one not made.
    let mut table = Table::new(vec![Column::text("Span"), Column::num("Distance (m)")]);
    for k in 0..150 {
        table.row(vec![
            format!("T{k}–T{}", k + 1),
            format!("{:.2}", 2.0 + k as f64 * 0.01),
        ]);
    }
    let report = SheetTable {
        title: "Check report \"pairs\"".into(),
        table,
        structures: None,
        merge: None,
        out_of_date: Some("T2 moved".into()),
        notes: None,
    };
    let mut tables = crate::inset::Tables::new();
    tables.insert("report:pairs".into(), Ok(report));
    let mut t = (*plain.template).clone();
    t.set_pages.notes = vec!["All heights above sea level.".into()];
    let mut fields = plain.fields.clone();
    fields
        .values
        .insert("project".into(), "Example project".into());
    fields.pages = SetPagesChoice {
        title_page: Some(true),
        notes: "Crossings are marked.\n\nSecond paragraph.".into(),
        appendix: vec!["report:pairs".into(), "heights".into()],
    };
    let o = Options {
        template: Arc::new(t),
        fields,
        tables: Arc::new(tables),
        ..plain.clone()
    };
    assert_eq!(
        crate::pages::notes(&o),
        [
            "All heights above sea level.",
            "Crossings are marked.",
            "Second paragraph."
        ]
    );
    let set = crate::pages::set_pages(&d, &o, &drawn);
    // The Sheet preview's pages, made from the sheets' layout without
    // drawing them: the export's pages exactly.
    assert_eq!(
        crate::pages::of_layout(&d, &o, &crate::sheet_layout(&d, &o, &page)),
        crate::pages::set_pages(&d.shown(o.plan_half_width), &o, &drawn)
    );
    let labels: Vec<&str> = set
        .front
        .iter()
        .chain(&set.back)
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(&labels[..2], ["0", "0.1"], "{labels:?}");
    assert!(
        labels.iter().filter(|l| l.starts_with('A')).count() >= 2,
        "{labels:?}"
    );
    let all_text = |p: &crate::pages::SetPage| p.drawing.svg();
    let title = all_text(&set.front[0]);
    // The drawing list: every page of the set, in order.
    for l in labels.iter().copied().chain(
        drawn
            .iter()
            .map(|s| s.number.to_string())
            .collect::<Vec<_>>()
            .iter()
            .map(String::as_str),
    ) {
        let shown = set
            .front
            .iter()
            .filter(|p| p.kind != crate::pages::PageKind::Notes)
            .any(|p| all_text(p).contains(&format!(">{l}<")));
        assert!(shown, "{l} not in the drawing list");
    }
    assert!(
        title.contains("Drawing list") && title.contains("Sheet 0 /"),
        "title block"
    );
    assert!(all_text(&set.front[1]).contains("Crossings are marked."));
    // The appendix: continued, out of date on every page, not available
    // said; all in the warnings.
    let a1 = all_text(&set.back[0]);
    assert!(a1.contains("continued on sheet A2"));
    for p in &set.back {
        let svg = all_text(p);
        if svg.contains("pairs") {
            assert!(svg.contains("OUT OF DATE: T2 moved"), "{}", p.label);
        }
    }
    let warnings: Vec<&String> = set.back.iter().flat_map(|p| &p.warnings).collect();
    assert!(warnings.iter().any(|w| w.contains("OUT OF DATE: T2 moved")));
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("NOT AVAILABLE: not made")),
        "{warnings:?}"
    );
    // Written: every page, numbered in the file names; one PDF.
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-set-pages-{}", std::process::id())),
    );
    let e = crate::export::Export {
        formats: vec![crate::export::Format::Svg, crate::export::Format::Pdf],
        page: Some(page),
        ..Default::default()
    };
    let written =
        crate::export::write_route(&d, &o, &e, &dir, &ohl_core::budget::Budget::new()).unwrap();
    let names: Vec<String> = written
        .files
        .iter()
        .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.contains(&"main-sheet-00.svg".to_owned()), "{names:?}");
    assert!(
        names.contains(&"main-sheet-00.1.svg".to_owned()),
        "{names:?}"
    );
    assert!(names.contains(&"main-sheet-01.svg".to_owned()), "{names:?}");
    assert!(names.contains(&"main-sheet-A1.svg".to_owned()), "{names:?}");
    let svgs = names.iter().filter(|n| n.ends_with(".svg")).count();
    assert_eq!(svgs, drawn.len() + set.front.len() + set.back.len());
    assert_eq!(written.sheets, drawn.len());
    let pdf = std::fs::read(dir.join("main.pdf")).unwrap();
    let pages = pdf
        .windows(b"/Type /Page /Parent".len())
        .filter(|w| *w == b"/Type /Page /Parent")
        .count();
    assert_eq!(pages, svgs, "the PDF holds every page");
    let _ = std::fs::remove_dir_all(dir);
    // Without a title page the notes are 0.1, no drawing list.
    let mut f = o.fields.clone();
    f.pages.title_page = Some(false);
    let no_title = Options {
        fields: f,
        ..o.clone()
    };
    let set = crate::pages::set_pages(&d, &no_title, &drawn);
    assert_eq!(set.front.first().map(|p| p.label.as_str()), Some("0.1"));
    assert!(
        set.front
            .iter()
            .all(|p| p.kind == crate::pages::PageKind::Notes)
    );
    // The fields file reads [pages].
    let read = crate::SheetFields::parse(
        "[pages]\ntitle_page = true\nnotes = \"A note.\"\nappendix = [\"bill\"]\n",
    )
    .unwrap();
    assert_eq!(read.pages.appendix, ["bill"]);
    assert_eq!(read.pages.title_page, Some(true));
}

/// A template's image is a file beside it: a name leading out of its
/// folder is refused, not read (and so never kept in a project).
#[test]
fn a_template_image_is_a_file_beside_it() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-template-beside-{}", std::process::id())),
    );
    std::fs::create_dir_all(dir.join("t/logos")).unwrap();
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"/>";
    for f in ["t/a.svg", "t/logos/a.svg", "outside.svg"] {
        std::fs::write(dir.join(f), svg).unwrap();
    }
    let with = |file: &str| {
        let text = example_text().replace(
            "file = \"example-logo.svg\"",
            &format!("file = {}", toml::Value::from(file)),
        );
        SheetTemplate::parse(&text, Some(&dir.join("t")), &[])
    };
    with("a.svg").unwrap();
    with("logos/a.svg").unwrap();
    let full = dir.join("outside.svg");
    for name in [
        "../outside.svg",
        full.to_str().unwrap(),
        "logos/../../outside.svg",
    ] {
        let e = with(name).unwrap_err();
        assert!(e.contains("beside the template"), "{name}: {e}");
    }
}

/// A structure's height is written with what is fixed to it (equipment is
/// not drawn) in every place that writes one: the band row, the field
/// `{height}`, the elevations' label. What is not known of it is warned about
/// where a height is written only.
#[test]
fn a_structures_height_counts_what_is_fixed_to_it() {
    let text = example_text();
    let mut o = options(template(&text));
    let mut d = main_route(&o);
    let t2 = |d: &crate::RouteDrawing| d.structures.iter().find(|m| m.id == "T2").unwrap().clone();
    let bare = t2(&d).height();
    let base = t2(&d).base;
    let asked = d.set_tops(None, |id| (id == "T2").then_some(base + 61.0));
    assert_eq!(asked.len(), d.structures.len());
    d.height_notes = vec!["a height not known".into()];
    let m = t2(&d);
    assert!((m.height() - 61.0).abs() < 1e-9 && bare < 40.0);
    assert!((m.drawn_top() - base - bare).abs() < 1e-9);
    assert_eq!(
        furniture::structure_entry("{name} {height}", &m, 1, ""),
        ["T2 61.0"]
    );
    let drawn = |o: &Options, d: &crate::RouteDrawing| {
        let all = sheets(d, o, &page_format("A1").unwrap());
        let said = |s: &crate::Sheet| s.warnings.iter().any(|w| w == "a height not known");
        let svg: String = all.iter().map(crate::Sheet::svg).collect();
        (svg, all.iter().any(said))
    };
    let (svg, said) = drawn(&o, &d);
    assert!(svg.contains(">61.0<") && said);
    // Lower than what is drawn: nothing changes.
    d.set_tops(None, |_| Some(base - 10.0));
    assert!((t2(&d).height() - bare).abs() < 1e-9);
    // No height written: no word.
    o.bands = false;
    o.elevations.place = ElevationPlace::Off;
    assert!(!o.writes_heights() && !drawn(&o, &d).1);
    o.elevations.place = ElevationPlace::Above;
    o.elevations.labels = crate::ElevationLabels::parse(&["height"]).unwrap();
    d.set_tops(None, |id| (id == "T2").then_some(base + 61.0));
    let (svg, said) = drawn(&o, &d);
    assert!(svg.contains(">61.0 m<") && said);
}
