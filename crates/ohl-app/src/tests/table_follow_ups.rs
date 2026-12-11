// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tables' follow-ups of the help review (questions 19, 22 and 23,
//! decided 2026-12-07: "go ahead with recommendations"): the Sections
//! table's **Value** with its unit in each cell, a target the line's solve
//! misses said after Apply, and every glyph of the texts drawn in the
//! fonts.

use super::*;

use crate::tables::TableKind;

/// The Sections table's **Value** (question 19): its header without a
/// unit, the unit in each cell; typed with the condition's unit or none it
/// reads, with the other unit it is refused.
#[test]
fn the_sections_value_shows_its_unit() {
    use super::objects::{apply_table, set_cell};
    let model = synthetic_project("sections-value-unit");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let kind = TableKind::Sections;
    let col = kind.column("value");
    let help = kind.columns()[col].3;
    assert_eq!(crate::style::column_header("value", help), "Value");
    {
        let r = h.state_mut().ready().unwrap();
        let rows = kind.rows(&r.model, r.case);
        assert!(rows.iter().any(|x| x.cells[col].ends_with(" kN")));
        for row in rows {
            let v = &row.cells[col];
            let condition = &row.cells[kind.column("condition")];
            if condition.starts_with("tension") {
                assert!(v.ends_with(" kN"), "{v}");
            } else if condition.starts_with("sag") || condition.starts_with("catenary") {
                assert!(v.ends_with(" m"), "{v}");
            }
        }
    }
    set_cell(&mut h, kind, "S1", "condition", "sag, span 2");
    set_cell(&mut h, kind, "S1", "value", "8 kN");
    let e = apply_table(&mut h, kind, false).unwrap_err();
    assert!(e.contains("is given in m"), "{e}");
    set_cell(&mut h, kind, "S1", "condition", "sag, span 2");
    set_cell(&mut h, kind, "S1", "value", "8 m");
    apply_table(&mut h, kind, false).unwrap();
    let r = h.state_mut().ready().unwrap();
    assert!(matches!(
        r.model.line.sections[0].stringing,
        ohl_line::Stringing::Sag { sag, .. } if sag == 8.0
    ));
    let rows = kind.rows(&r.model, r.case);
    assert_eq!(rows[0].cells[col], "8.000 m");
}

/// A target typed in the Sections table is reached for the section alone
/// (question 22): after Apply the value the line's solve reaches is said
/// when it differs from the target by more than the table's rounding (H
/// 0.01 kN, a sag 1 mm) — at the boundary nothing is said.
#[test]
fn a_target_the_lines_solve_misses_is_said() {
    use crate::tables::{TargetTyped, targets_reached};
    let mut m = synthetic();
    m.ensure_solved(0);
    let section = m.line.sections[0].id.clone();
    let shape = m
        .solved(0)
        .unwrap()
        .shapes
        .iter()
        .find(|x| x.section == section)
        .unwrap();
    let h = (shape.spans[0].horizontal_tension / 10.0).round() / 100.0;
    let sag = (shape.spans.iter().map(|s| s.sag).fold(0.0, f64::max) * 1000.0).round() / 1000.0;
    let t = |sag: bool, target: f64| TargetTyped {
        section: section.clone(),
        sag,
        target,
        case: 0,
    };
    // Within the rounding: nothing said.
    assert!(
        targets_reached(
            &mut m,
            &[
                t(false, h),
                t(true, sag),
                t(false, h + 0.004),
                t(true, sag - 0.0004)
            ]
        )
        .is_empty()
    );
    // Beyond it: the value reached, the target, why.
    let said = targets_reached(&mut m, &[t(false, h + 0.01), t(true, sag + 0.001)]);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].starts_with(&format!(
            "section {section}: H {h:.2} kN in the line's solve"
        )),
        "{said:?}"
    );
    assert!(said[1].contains(&format!("max sag {sag:.3} m")), "{said:?}");
    assert!(
        said.iter()
            .all(|s| s.contains("reached for the section alone"))
    );
}

/// No text the application draws uses a glyph its fonts lack (question
/// 23: a menu button's ▾, U+25BE, drew a box — egui's fonts have it only
/// in their monospace one): every string literal of the application's and
/// the shared UI crate's code, comments left out. egui's `has_glyph`
/// cannot decide it for every character (it answers no for arrows its
/// fallback fonts draw), so the glyphs seen missing in a rendered window
/// are listed here.
#[test]
fn no_text_uses_a_glyph_the_fonts_lack() {
    const LACKING: [char; 1] = ['\u{25be}'];
    let mut files = Vec::new();
    let mut dirs = vec![
        root().join("crates/ohl-app/src"),
        root().join("crates/ohl-ui/src"),
    ];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                files.push(p);
            }
        }
    }
    let mut missing = Vec::new();
    for p in &files {
        let text = std::fs::read_to_string(p).unwrap();
        for (line, s) in literals(&text) {
            if s.chars().any(|c| LACKING.contains(&c)) {
                missing.push(format!("{}:{line}: {s:?}", p.display()));
            }
        }
    }
    assert!(files.len() > 100, "{}", files.len());
    assert!(missing.is_empty(), "glyphs the fonts lack: {missing:#?}");
    // The scan finds a literal's glyphs, not a comment's.
    let found = literals("let a = 'x'; // \"no\"\nlet b = r#\"x\"#; f(\"A \\u{25be} \u{25be}\");");
    assert_eq!(
        found,
        vec![(2, "x".to_owned()), (2, "A u{25be} \u{25be}".to_owned())]
    );
}

/// The string literals of Rust source `text` and the line each starts on:
/// comments, character literals and lifetimes skipped, raw strings read
/// (escapes kept as their letters: they are ASCII).
fn literals(text: &str) -> Vec<(usize, String)> {
    let c: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    let ident = |x: char| x.is_alphanumeric() || x == '_';
    while i < c.len() {
        match c[i] {
            '\n' => line += 1,
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                let mut depth = 0;
                while i < c.len() {
                    if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                        depth += 1;
                        i += 1;
                    } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                        depth -= 1;
                        i += 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    } else if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                continue;
            }
            '\'' => {
                // A character literal ('x', '\n', '\u{..}'); else a
                // lifetime.
                if c.get(i + 1) == Some(&'\\') {
                    i += 2;
                    while i < c.len() && c[i] != '\'' {
                        i += 1;
                    }
                } else if c.get(i + 2) == Some(&'\'') {
                    i += 2;
                }
            }
            'r' if (i == 0 || !ident(c[i - 1])) && matches!(c.get(i + 1), Some('"' | '#')) => {
                let mut j = i + 1;
                let mut hashes = 0;
                while c.get(j) == Some(&'#') {
                    hashes += 1;
                    j += 1;
                }
                if c.get(j) == Some(&'"') {
                    let start = line;
                    let mut s = String::new();
                    j += 1;
                    while j < c.len() {
                        if c[j] == '"' && (1..=hashes).all(|k| c.get(j + k) == Some(&'#')) {
                            j += hashes;
                            break;
                        }
                        if c[j] == '\n' {
                            line += 1;
                        }
                        s.push(c[j]);
                        j += 1;
                    }
                    out.push((start, s));
                    i = j + 1;
                    continue;
                }
            }
            '"' => {
                let start = line;
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' {
                        i += 1;
                    }
                    match c.get(i) {
                        Some('\n') => line += 1,
                        Some(&x) => s.push(x),
                        None => {}
                    }
                    i += 1;
                }
                out.push((start, s));
            }
            _ => {}
        }
        i += 1;
    }
    out
}

/// Presses or releases the primary button at `at`.
fn button(h: &mut Harness<'_, App>, at: egui::Pos2, pressed: bool) {
    h.input_mut().events.extend([
        egui::Event::PointerMoved(at),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    h.step();
}

/// The headers "Id" and "Type" of the Structures table: their rects.
fn id_and_type(h: &Harness<'_, App>) -> (egui::Rect, egui::Rect) {
    let types: Vec<egui::Rect> = h.query_all_by_label("Type").map(|n| n.rect()).collect();
    h.query_all_by_label("Id")
        .map(|n| n.rect())
        .find_map(|id| {
            let t = types
                .iter()
                .find(|t| (t.center().y - id.center().y).abs() < 2.0 && t.left() > id.right())?;
            Some((id, *t))
        })
        .expect("the headers Id and Type")
}

/// A column's width changed by hand (decided 2026-12-11: "change the
/// width of the columns as you would be able to do in excel", "it's just a
/// visual thing"): the border at the right of its header dragged widens
/// it (the columns after it move, the rows' cells as wide), not below the
/// least width; double-clicked, its own width again; remembered for the
/// table while the app runs (a table opened anew has it).
#[test]
fn a_column_is_widened_by_dragging_its_border() {
    let model = synthetic_project("column-widths");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let kind = TableKind::Structures;
    h.state_mut()
        .dock()
        .push_to_focused_leaf(crate::app::Tab::Table(kind));
    h.run();
    let (id, ty) = id_and_type(&h);
    let own = kind.columns()[kind.column("id")].1;
    assert!((id.width() - own).abs() < 1.0, "{}", id.width());
    let widths = |h: &Harness<'_, App>| crate::tables::column_widths(&h.ctx, kind);
    // Dragged 60 px to the right.
    let at = egui::pos2(id.right() + 1.0, id.center().y);
    button(&mut h, at, true);
    for k in 1..=3 {
        h.input_mut().events.push(egui::Event::PointerMoved(
            at + egui::vec2(20.0 * k as f32, 0.0),
        ));
        h.step();
    }
    button(&mut h, at + egui::vec2(60.0, 0.0), false);
    h.run();
    let w = widths(&h)["id"];
    assert!((w - (own + 60.0)).abs() < 1.0, "{w}");
    let (id2, ty2) = id_and_type(&h);
    assert!((id2.width() - w).abs() < 1.0, "{}", id2.width());
    assert!((ty2.left() - ty.left() - 60.0).abs() < 1.0);
    // Opened anew (the page forgotten): the width kept.
    h.state_mut().ready().unwrap().tables.remove(&kind);
    h.run();
    h.run();
    assert!((id_and_type(&h).0.width() - w).abs() < 1.0);
    // Dragged far to the left: the least width.
    let at = egui::pos2(id2.right() + 1.0, id2.center().y);
    button(&mut h, at, true);
    h.input_mut()
        .events
        .push(egui::Event::PointerMoved(at - egui::vec2(400.0, 0.0)));
    h.step();
    button(&mut h, at - egui::vec2(400.0, 0.0), false);
    h.run();
    assert_eq!(widths(&h)["id"], crate::tables::MIN_COLUMN_WIDTH);
    // Double-clicked: its own width.
    let (id3, _) = id_and_type(&h);
    let at = egui::pos2(id3.right() + 1.0, id3.center().y);
    // (Both clicks in one frame: the harness's frames are further apart
    // than a double-click.)
    h.input_mut().events.push(egui::Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run();
    assert!(!widths(&h).contains_key("id"), "{:?}", widths(&h));
    assert!((id_and_type(&h).0.width() - own).abs() < 1.0);
}

/// A column hidden by hand (decided 2026-12-11, the tables' "copy, columns
/// and paste"): untick it in the table's **Columns** menu — the menu stays
/// open, its header and its cells go, **Copy** leaves it out, the values
/// stay; remembered for the table (a table opened anew has it hidden);
/// **Show all** brings every column back. The first column (the row's
/// name) cannot be hidden.
#[test]
fn a_column_is_hidden_in_the_columns_menu() {
    let model = synthetic_project("columns-hidden");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    let kind = TableKind::Structures;
    h.state_mut()
        .dock()
        .push_to_focused_leaf(crate::app::Tab::Table(kind));
    h.run();
    let headers = |h: &Harness<'_, App>, name: &str| {
        h.query_all_by_label(name)
            .filter(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
            .count()
    };
    let copied = |h: &mut Harness<'_, App>| {
        h.get_by_label("Copy").click();
        h.step();
        let text = h
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t.clone()),
                _ => None,
            })
            .expect("copied");
        h.run();
        text
    };
    assert_eq!(headers(&h, "Type"), 1);
    let n = h.state_mut().ready().unwrap().model.line.structures.len();
    let before = copied(&mut h);
    assert!(before.lines().next().unwrap().contains("type"));
    assert_eq!(before.lines().count(), 1 + n);
    h.get_by_label("Columns").click();
    h.run();
    let tick =
        |n: &egui_kittest::Node<'_>| n.accesskit_node().role() == egui::accesskit::Role::CheckBox;
    // The first column: always shown.
    let id = h.query_all_by_label("Id").find(tick).expect("a tick Id");
    assert!(id.accesskit_node().is_disabled());
    h.query_all_by_label("Type")
        .find(tick)
        .expect("a tick Type")
        .click();
    h.run();
    // The menu stays open; the header gone, said beside the menu.
    h.get_by_label("Show all");
    assert_eq!(headers(&h, "Type"), 0);
    h.get_by_label("1 hidden");
    assert!(crate::tables::hidden_columns(&h.ctx, kind).contains("type"));
    // Closed (Escape): Copy leaves it out.
    h.key_press(egui::Key::Escape);
    h.run();
    let text = copied(&mut h);
    let names: Vec<&str> = text.lines().next().unwrap().split('\t').collect();
    assert!(
        !names.contains(&"type") && names.contains(&"id"),
        "{names:?}"
    );
    // Every row copied.
    assert_eq!(text.lines().count(), 1 + n);
    // Opened anew: still hidden.
    h.state_mut().ready().unwrap().tables.remove(&kind);
    h.run();
    h.run();
    assert_eq!(headers(&h, "Type"), 0);
    // Show all: back.
    h.get_by_label("Columns").click();
    h.run();
    h.get_by_label("Show all").click();
    h.run();
    assert_eq!(headers(&h, "Type"), 1);
    assert!(crate::tables::hidden_columns(&h.ctx, kind).is_empty());
}
