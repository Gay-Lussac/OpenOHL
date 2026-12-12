// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tables against their help (the help review's batch D6, decided
//! 2026-12-06: "Unless it's very critical go ahead with recommendations"):
//! every table's **Title table: user guide ↗** opens its own section of
//! the manual (a heading of the page) and its **theory ↗** its theory;
//! every column, as its header shows it, is named in bold in that
//! section. With `OHL_RENDER_PNG` naming a folder (and a GPU) each table
//! is rendered as a user sees it (`<key>.png`, its window alone) with the
//! controls it shows, read from its accessibility tree
//! (`<key>-controls.txt`: role and label), to count them against the page
//! (`OHL_RENDER_ONLY` a comma list of keys). Made as `USER=tester`.

use super::*;

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use crate::app::Tab;
use crate::tables::TableKind;

/// mdBook's anchor of heading text `h`: lower case, spaces as `-`,
/// punctuation dropped.
fn anchor_of(h: &str) -> String {
    h.trim_start_matches('#')
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

fn page_text(page: &str) -> String {
    std::fs::read_to_string(root().join(format!("docs/{page}.md"))).unwrap()
}

/// The section of `page` under the heading whose anchor is `anchor`, to
/// the next heading of its level or higher; `None`: no such heading.
fn section(page: &str, anchor: &str) -> Option<String> {
    let text = page_text(page);
    let mut out: Option<(usize, String)> = None;
    let mut fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        let level = if fence {
            0
        } else {
            line.chars().take_while(|c| *c == '#').count()
        };
        let heading = level > 0 && line[level..].starts_with(' ');
        match &mut out {
            Some((l, _)) if heading && level <= *l => break,
            Some((_, s)) => {
                s.push_str(line);
                s.push('\n');
            }
            None if heading && anchor_of(line) == anchor => {
                out = Some((level, String::new()));
            }
            None => {}
        }
    }
    out.map(|o| o.1)
}

fn harness(model: model::Model) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h
}

fn open_table(h: &mut Harness<'_, App>, kind: TableKind) {
    h.state_mut().ready().unwrap().open_page = Some((Tab::Table(kind), None));
    h.run();
    h.run();
}

/// Every table's **Title table: user guide ↗** opens its page at its own
/// section (a heading of that page), and its **theory ↗** a heading of its
/// theory page, said in the status line.
#[test]
fn each_table_opens_its_own_section_and_theory() {
    let mut h = harness(synthetic_project("d6-table-guides"));
    for kind in TableKind::ALL {
        let g = kind.guide();
        for (page, anchor) in [Some(g.guide), g.theory].into_iter().flatten() {
            assert!(
                section(page, anchor).is_some(),
                "{}: #{anchor} not a heading of {page}",
                kind.title()
            );
        }
        open_table(&mut h, kind);
        let title = kind.guide_title();
        let label = format!("{title}: user guide ↗");
        h.get_by_label(&label).scroll_to_me();
        h.run();
        h.get_by_label(&label).click_accesskit();
        h.run();
        let said = crate::help::guide_outcome(&h.ctx, &title)
            .expect("clicked")
            .unwrap_or_else(|e| panic!("{title}: {e}"));
        let (page, anchor) = g.guide;
        assert!(
            said.contains(page.rsplit('/').next().unwrap()) && said.contains(anchor),
            "{title}: {said}"
        );
        if let Some((page, _)) = g.theory {
            h.get_by_label("theory ↗").click_accesskit();
            h.run();
            let (said, error) = h
                .state_mut()
                .ready()
                .unwrap()
                .status
                .take()
                .expect("what was opened");
            assert!(!error, "{title}: {said}");
            assert!(
                said.contains(page.rsplit('/').next().unwrap()),
                "{title}: {said}"
            );
        } else {
            assert!(h.query_by_label("theory ↗").is_none(), "{title}");
        }
    }
}

/// Every column of every table, as its header shows it (first line), is
/// named in bold in the section its user guide opens.
#[test]
fn every_column_is_named_in_its_section() {
    let mut missing = Vec::new();
    for kind in TableKind::ALL {
        let (page, anchor) = kind.guide().guide;
        let text = section(page, anchor).unwrap_or_default();
        for c in kind.columns() {
            let shown = crate::style::column_header(c.0, c.3);
            let name = shown.lines().next().unwrap_or_default().trim();
            if !text.contains(&format!("**{name}**")) {
                missing.push(format!("{}: {name}", kind.title()));
            }
        }
    }
    assert!(missing.is_empty(), "not on the page: {missing:#?}");
}

/// The roles of the controls a user works.
const CONTROLS: [Role; 7] = [
    Role::Button,
    Role::CheckBox,
    Role::ComboBox,
    Role::TextInput,
    Role::SpinButton,
    Role::Tab,
    Role::Link,
];

/// The controls inside `rect`, top to bottom, as `role: label` lines.
fn controls(h: &Harness<'_, App>, rect: egui::Rect) -> String {
    let mut found: Vec<(f32, f32, String)> = Vec::new();
    for role in CONTROLS {
        for n in h.query_all_by_role(role) {
            let r = n.rect();
            if !rect.expand(2.0).contains_rect(r) {
                continue;
            }
            let a = n.accesskit_node();
            let label = a.label().unwrap_or_default();
            let value = a.value().map(|v| format!(" = {v}")).unwrap_or_default();
            found.push((r.top(), r.left(), format!("{role:?}: {label}{value}")));
        }
    }
    found.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
    found.into_iter().map(|f| f.2 + "\n").collect()
}

/// The example project with something in every table: span points with a
/// marker ball and a spread, an interphase spacer, the strings in the
/// library and shapes on the suspension assembly.
fn rich_project(name: &str) -> model::Model {
    synthetic_project_with(name, |l| {
        let (a, b) = (l.sections[0].id.clone(), l.sections[1].id.clone());
        for s in &mut l.sections[..2] {
            s.span_points.push(ohl_line::SpanPoint {
                label: "M".into(),
                span: 0,
                at: ohl_line::SpanPlace::at_fraction(0.5),
                description: String::new(),
                object: None,
            });
        }
        let s = &mut l.sections[0];
        for (label, f) in [("B", 0.3), ("W1", 0.6), ("W2", 0.7)] {
            s.span_points.push(ohl_line::SpanPoint {
                label: label.into(),
                span: 1,
                at: ohl_line::SpanPlace::at_fraction(f),
                description: String::new(),
                object: (label == "B").then(|| {
                    ohl_line::LineObject::body(60.0, ohl_line::Shape::Sphere { diameter: 0.6 })
                }),
            });
        }
        s.spreads.push(ohl_line::SpreadObject {
            label: "W".into(),
            from: "W1".into(),
            to: "W2".into(),
            load: 10.0,
            ..Default::default()
        });
        let end = |section: &str| ohl_line::SpanPointRef {
            section: section.into(),
            point: "M".into(),
        };
        l.spacers.push(ohl_line::Spacer {
            id: "SP1".into(),
            a: end(&a),
            b: end(&b),
            weight: 100.0,
            compression: Some(10_000.0),
            ..Default::default()
        });
    })
}

/// Shapes on the suspension assembly in use (String shapes table): a clamp,
/// a grading ring and an arcing horn, typed and applied.
fn with_shapes(h: &mut Harness<'_, App>) {
    let k = TableKind::StringShapes;
    let id = {
        let r = h.state_mut().ready().unwrap();
        let i = TableKind::Insulators;
        i.rows(&r.model, r.case)
            .into_iter()
            .find(|x| x.cells[i.column("kind")] == "suspension" && x.cells[i.column("used")] != "0")
            .map(|x| x.key)
    };
    let Some(id) = id else { return };
    {
        let r = h.state_mut().ready().unwrap();
        for cells in [
            [
                ("shape", "clamp"),
                ("kind", "box"),
                ("state", "electrified"),
                ("at", "1"),
                ("width", "0.15"),
                ("depth", "0.3"),
                ("length", "0.1"),
            ]
            .as_slice(),
            &[
                ("shape", "grading ring"),
                ("kind", "torus"),
                ("state", "electrified"),
                ("at", "0.95"),
                ("diameter", "0.5"),
                ("tube", "0.06"),
            ],
            &[
                ("shape", "horn"),
                ("kind", "cylinder"),
                ("state", "grounded"),
                ("at", "0.1 m"),
                ("diameter", "0.03"),
                ("length", "0.4"),
                ("offset across", "0.2"),
            ],
        ] {
            let mut row = k.new_row(&r.model, r.case, &[]);
            row[k.column("library label")] = id.clone();
            for (c, v) in cells {
                row[k.column(c)] = (*v).into();
            }
            r.tables.entry(k).or_default().added.push(row);
        }
    }
    super::objects::apply_table(h, k, false).unwrap();
}

/// Every table as a PNG and its controls in `OHL_RENDER_PNG` (made as
/// `USER=tester`).
#[test]
fn tables_rendered_for_review() {
    let Some(dir) =
        ohl_core::env::var_os("OHL_RENDER_PNG").filter(|_| ohl_render::headless_device().is_ok())
    else {
        return;
    };
    assert_eq!(crate::files::user(), "tester", "made with USER=tester");
    let dir = PathBuf::from(dir);
    let only = ohl_core::env::var_os("OHL_RENDER_ONLY").map(|s| s.to_string_lossy().into_owned());
    let size = egui::vec2(1400.0, 760.0);
    for kind in TableKind::ALL {
        let key = kind.key();
        if only
            .as_deref()
            .is_some_and(|o| !o.split(',').any(|x| x == key))
        {
            continue;
        }
        let model = rich_project(&format!("d6-shots-{key}"));
        let mut h = Harness::builder()
            .with_size(size)
            .wgpu()
            .build_eframe(|cc| App::with_model(model, cc.wgpu_render_state.clone()));
        h.run();
        h.state_mut().ready().unwrap().catalogue_strings();
        h.run();
        if kind == TableKind::StringShapes {
            with_shapes(&mut h);
        }
        open_table(&mut h, kind);
        h.run_steps(8);
        h.event(egui::Event::PointerGone);
        h.run_steps(2);
        let image = h.render().unwrap();
        let ppp = image.width() as f32 / size.x;
        // Where a table's window opens (`viewer::open_page`).
        let rect = egui::Rect::from_min_size(egui::pos2(140.0, 110.0), egui::vec2(1250.0, 560.0));
        let image = super::tool_shots::crop(&image, rect, ppp);
        crate::write_png(
            &dir.join(format!("{key}.png")),
            image.width(),
            image.height(),
            image.as_raw(),
        )
        .unwrap();
        std::fs::write(dir.join(format!("{key}-controls.txt")), controls(&h, rect)).unwrap();
        // A section's ⤴ clicked: the whole section selected, the table
        // closed to show the views (2026-12-12).
        if kind == TableKind::Sections {
            h.get_all_by_label("⤴").next().unwrap().click();
            h.run();
            let dock = h.state_mut().dock();
            let tab = dock.find_tab(&Tab::Table(kind)).unwrap();
            dock.remove_tab(tab);
            h.run_steps(8);
            h.event(egui::Event::PointerGone);
            h.run_steps(2);
            let image = h.render().unwrap();
            crate::write_png(
                &dir.join("sections-go-to.png"),
                image.width(),
                image.height(),
                image.as_raw(),
            )
            .unwrap();
        }
        // The Structures table's Columns menu open, Type unticked
        // (shown again after the picture).
        if kind == TableKind::Structures {
            let tick = |n: &egui_kittest::Node<'_>| {
                n.accesskit_node().role() == egui::accesskit::Role::CheckBox
            };
            h.get_by_label("Columns").click();
            h.run();
            h.query_all_by_label("Type")
                .find(tick)
                .expect("a tick Type")
                .click();
            h.run_steps(4);
            h.event(egui::Event::PointerGone);
            h.run_steps(2);
            let image = h.render().unwrap();
            let menu = h
                .query_all_by_label("Show all")
                .next()
                .map(|n| n.rect())
                .expect("the menu open");
            let around = rect.union(egui::Rect::from_min_size(
                menu.min - egui::vec2(10.0, 10.0),
                egui::vec2(220.0, (size.y - menu.top()).max(0.0)),
            ));
            let image = super::tool_shots::crop(&image, around, ppp);
            crate::write_png(
                &dir.join("structures-columns.png"),
                image.width(),
                image.height(),
                image.as_raw(),
            )
            .unwrap();
            h.get_by_label("Show all").click();
            h.key_press(egui::Key::Escape);
            h.run();
        }
        // The Structures table's Paste… box, two rows pasted in it.
        if kind == TableKind::Structures {
            let r = h.state_mut().ready().unwrap();
            let t2 = r.model.line.structure("T2").unwrap().position;
            let page = r.tables.get_mut(&kind).unwrap();
            page.paste = Some(format!(
                "id\tE (m)\tN\nT2\t{:.3}\t{:.3}\nT90\t{:.3}\t{:.3}\n",
                t2[0] + 2.0,
                t2[1],
                t2[0] + 40.0,
                t2[1] + 30.0
            ));
            h.run_steps(4);
            h.event(egui::Event::PointerGone);
            h.run_steps(2);
            let image = h.render().unwrap();
            let image = super::tool_shots::crop(&image, rect, ppp);
            crate::write_png(
                &dir.join("structures-paste.png"),
                image.width(),
                image.height(),
                image.as_raw(),
            )
            .unwrap();
        }
    }
}

/// Rows copied from a spreadsheet pasted into the Structures table: an
/// existing row's cell and a new row wait for Apply, which makes one
/// command; what Copy gives pastes back to no change.
#[test]
fn rows_pasted_into_the_structures_table_wait_for_apply() {
    let mut h = harness(rich_project("table-paste"));
    open_table(&mut h, TableKind::Structures);
    let (t2, before) = {
        let r = h.state_mut().ready().unwrap();
        (
            r.model.line.structure("T2").unwrap().position,
            r.model.line.structures.len(),
        )
    };
    {
        let r = h.state_mut().ready().unwrap();
        r.tables.get_mut(&TableKind::Structures).unwrap().paste = Some(format!(
            "id\tE (m)\tN\tz\nT2\t{:.3}\t\t\nT90\t{:.3}\t{:.3}\t{:.3}\n",
            t2[0] + 2.0,
            t2[0] + 40.0,
            t2[1] + 30.0,
            t2[2]
        ));
    }
    h.run();
    h.get_by_label("Put in the table").click();
    h.run();
    {
        let r = h.state_mut().ready().unwrap();
        let page = &r.tables[&TableKind::Structures];
        assert!(page.paste.is_none());
        assert_eq!(page.pending(), 2, "{:?}", page.message);
        let (m, error) = page.message.clone().unwrap();
        assert!(
            !error && m.starts_with("1 cell of existing rows and 1 new row pasted"),
            "{m}"
        );
        assert_eq!(page.added[0][0], "T90");
        // Nothing applied yet.
        assert_eq!(r.model.line.structures.len(), before);
    }
    h.get_by_label("Apply 2 changes").click();
    h.run();
    let r = h.state_mut().ready().unwrap();
    assert_eq!(r.model.line.structures.len(), before + 1);
    assert!((r.model.line.structure("T2").unwrap().position[0] - t2[0] - 2.0).abs() < 1e-9);
    let t90 = r.model.line.structure("T90").unwrap().position;
    assert!((t90[0] - t2[0] - 40.0).abs() < 1e-6 && (t90[1] - t2[1] - 30.0).abs() < 1e-6);
}
