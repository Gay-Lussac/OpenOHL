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

/// Every glyph of the texts the application draws is in its fonts
/// (question 23: a menu button's down-pointing triangle drew a box): every
/// string literal of the application's and the shared UI crate's code —
/// comments left out — against egui's proportional fonts (the monospace
/// ones have more).
#[test]
fn every_glyph_of_the_texts_is_in_the_fonts() {
    let ctx = egui::Context::default();
    // One frame loads the fonts; no renderer: the textures are not uploaded.
    let mut out = ctx.run_ui(Default::default(), |_| {});
    out.textures_delta.clear();
    let font = egui::FontId::proportional(14.0);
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
            for c in s.chars().filter(|c| !c.is_ascii()) {
                if !ctx.fonts_mut(|f| f.has_glyph(&font, c)) {
                    missing.push(format!("{}:{line}: {c:?} in {s:?}", p.display()));
                }
            }
        }
    }
    assert!(files.len() > 100, "{}", files.len());
    assert!(missing.is_empty(), "glyphs the fonts lack: {missing:#?}");
    // The scan finds a literal's glyphs (U+25BE, not in the fonts).
    let found = literals("let a = 'x'; // \"no\"\nlet b = r#\"x\"#; f(\"A \\u{25be} \u{25be}\");");
    assert_eq!(
        found,
        vec![(2, "x".to_owned()), (2, "A u{25be} \u{25be}".to_owned())]
    );
    assert!(!ctx.fonts_mut(|f| f.has_glyph(&font, '\u{25be}')));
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
