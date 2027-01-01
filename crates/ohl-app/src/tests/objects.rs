// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: objects added, edited and deleted with the tools and the tables,
//! libraries saved, alignment points.

use super::*;

/// Right-clicks `target` with `tool` held (as a view reports it).
pub(super) fn use_tool(
    h: &mut Harness<'_, App>,
    tool: crate::tools::Tool,
    target: Selection,
    at: Option<[f64; 3]>,
) {
    let r = h.state_mut().ready().unwrap();
    r.hotbar.hold(tool);
    r.use_tool(crate::selection::Use {
        target,
        at,
        on: None,
    });
    h.run();
}

pub(super) fn string_at(structure: &str, set: u32) -> Selection {
    Selection::Attachment {
        structure: structure.into(),
        set,
    }
}

/// Add a structure on the ground, a string on it, string a wire to it from
/// T5, change the section's tension and the string, then delete the
/// string with the Delete tool (the section goes with it, after the
/// confirmation): each step is one session command, solved at once.
#[test]
fn structures_strings_and_wires_are_added_edited_and_deleted() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let model = synthetic_project("tools");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let enter = |h: &mut Harness<'_, App>| press(h, egui::Key::Enter, egui::Modifiers::NONE);
    // Add structure: 150 m beyond T5, on the line's axis.
    let (t4, t5) = {
        let r = harness.state_mut().ready().unwrap();
        let l = &r.model.line;
        (
            l.structure("T4").unwrap().position,
            l.structure("T5").unwrap().position,
        )
    };
    let at = [2.0 * t5[0] - t4[0], 2.0 * t5[1] - t4[1], t5[2]];
    use_tool(&mut harness, Tool::AddStructure, Selection::None, Some(at));
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Structure(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert_eq!(f.id, "T8");
        f.structure_type = None;
        f.on_ground = false;
    }
    harness.get_by_label("Add structure");
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        assert_eq!(r.model.line.structure("T8").unwrap().position, at);
        assert_eq!(r.selection, Selection::Structure("T8".into()));
    }
    // Add string: T5's set 1 copied in its own axes (an I-string: its top,
    // its wire point, its weight).
    let t5_string =
        crate::editors::StringForm::of(&harness.state_mut().ready().unwrap().model, "T5", 1)
            .unwrap();
    let t5_top = t5_string
        .points
        .iter()
        .find(|p| p.label == t5_string.strings[0].top)
        .unwrap()
        .at;
    let t5_wire = t5_string.wires[0].at;
    use_tool(
        &mut harness,
        Tool::AddString,
        Selection::Structure("T8".into()),
        None,
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert_eq!(f.set, 1);
        let top = f.strings[0].top.clone();
        f.points.iter_mut().find(|p| p.label == top).unwrap().at = t5_top;
        f.wires[0].at = t5_wire;
        f.strings[0].weight = t5_string.strings[0].weight;
    }
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let a = r
            .model
            .line
            .wire_point(&ohl_line::SectionPoint::new("T8", 1))
            .unwrap();
        assert!((a.position[2] - (at[2] + t5_wire[2])).abs() < 1e-9);
    }
    // String wire: T5 1:1 → T8 1:1, Enter: the section window, like S1.
    harness
        .state_mut()
        .ready()
        .unwrap()
        .select(Selection::Span {
            section: "S1".into(),
            span: 0,
        });
    use_tool(&mut harness, Tool::StringWire, string_at("T5", 1), None);
    use_tool(&mut harness, Tool::StringWire, string_at("T8", 1), None);
    assert_eq!(harness.state_mut().ready().unwrap().view3d.draft.len(), 2);
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Section(f)) = &r.editor else {
            panic!("{:?}", r.editor);
        };
        assert!(f.new);
        assert_eq!(f.id, "S4");
        assert_eq!(f.cable, "acsr-drake-26-7");
        assert!(r.chain.is_empty() && r.view3d.draft.is_empty());
    }
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        // (The cases not drawn are solved again when wanted.)
        for k in 0..r.model.cases.len() {
            r.model.ensure_solved(k);
        }
        for c in &r.model.cases {
            assert!(
                c.shapes.iter().any(|s| s.section == "S4"),
                "{}",
                c.case.name
            );
            assert!(c.failed.is_empty(), "{:?}", c.failed);
        }
        assert_solved_fully(&r.model);
    }
    // Edit the section: a higher tension, less sag.
    let sag = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.cases[0]
            .shapes
            .iter()
            .find(|s| s.section == "S4")
            .unwrap()
            .spans[0]
            .sag
    };
    let before = sag(&mut harness);
    use_tool(
        &mut harness,
        Tool::Edit,
        Selection::Span {
            section: "S4".into(),
            span: 0,
        },
        None,
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Section(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        let ohl_line::Stringing::Tension {
            horizontal_tension, ..
        } = &mut f.stringing
        else {
            panic!("{:?}", f.stringing);
        };
        *horizontal_tension *= 1.5;
    }
    enter(&mut harness);
    assert!(sag(&mut harness) < before * 0.8);
    // Edit the string: 1 m shorter.
    use_tool(&mut harness, Tool::Edit, string_at("T8", 1), None);
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        f.wires[0].at[2] += 1.0;
    }
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let a = r
            .model
            .line
            .wire_point(&ohl_line::SectionPoint::new("T8", 1))
            .unwrap();
        assert!((a.position[2] - (at[2] + t5_wire[2] + 1.0)).abs() < 1e-9);
        assert_solved_fully(&r.model);
    }
    // Delete the string: S4 goes with it, after the confirmation.
    use_tool(&mut harness, Tool::Delete, string_at("T8", 1), None);
    {
        let r = harness.state_mut().ready().unwrap();
        let (impacts, _) = r.confirm.as_ref().unwrap();
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].sections, vec!["S4"]);
    }
    harness.get_by_label("Delete all").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.confirm.is_none());
        assert!(r.model.line.structure("T8").unwrap().wires.is_empty());
        assert!(r.model.line.sections.iter().all(|s| s.id != "S4"));
    }
    // Undo brings both back.
    press(&mut harness, egui::Key::Z, egui::Modifiers::COMMAND);
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.line.sections.iter().any(|s| s.id == "S4"));
    assert_solved_fully(&r.model);
}

/// A section's points picked again: one more structure in the middle;
/// unstressed lengths for the old spans become a tension.
#[test]
fn a_section_is_strung_again_through_other_points() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let model = synthetic_project("restring");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // S3 (T3 2:1 → T6 → T7) without T6.
    use_tool(
        &mut harness,
        Tool::Edit,
        Selection::Span {
            section: "S3".into(),
            span: 0,
        },
        None,
    );
    harness.get_by_label("Pick points again").click();
    harness.run();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none());
        assert_eq!(r.restring.as_deref(), Some("S3"));
        assert_eq!(r.hotbar.tool(), Tool::StringWire);
    }
    use_tool(&mut harness, Tool::StringWire, string_at("T3", 2), None);
    use_tool(&mut harness, Tool::StringWire, string_at("T7", 1), None);
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Section(f)) = &r.editor else {
            panic!("{:?}", r.editor);
        };
        assert!(!f.new);
        assert_eq!(f.points.len(), 2);
    }
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    let r = harness.state_mut().ready().unwrap();
    assert!(r.editor.is_none(), "{:?}", r.status);
    let s3 = r.model.line.sections.iter().find(|s| s.id == "S3").unwrap();
    assert_eq!(s3.points.len(), 2);
    assert_solved_fully(&r.model);
}

/// A section sagged to a sag in the ruling span, clipped in (lengths of
/// that condition, which it remembers), then back in the blocks.
#[test]
fn a_section_is_sagged_clipped_in_and_back_in_the_blocks() {
    use crate::editors::Form;
    use crate::tools::Tool;
    use ohl_line::Stringing;
    let model = synthetic_project("clip");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let s2 = Selection::Span {
        section: "S2".into(),
        span: 0,
    };
    let sag = Stringing::Sag {
        condition: ohl_line::StrungAt::Initial,
        sag: 7.5,
        temperature: 15.0,
        span: None,
    };
    let edit = |h: &mut Harness<'_, App>,
                change: &dyn Fn(&mut crate::editors::SectionForm, &model::Model)| {
        use_tool(h, Tool::Edit, s2.clone(), None);
        {
            let r = h.state_mut().ready().unwrap();
            let Some(Form::Section(mut f)) = r.editor.clone() else {
                panic!("{:?}", r.editor);
            };
            change(&mut f, &r.model);
            r.editor = Some(Form::Section(f));
        }
        press(h, egui::Key::Enter, egui::Modifiers::NONE);
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        r.model
            .line
            .sections
            .iter()
            .find(|s| s.id == "S2")
            .unwrap()
            .stringing
            .clone()
    };
    let st = edit(&mut harness, &|f, _| f.stringing = sag.clone());
    assert_eq!(st, sag);
    let st = edit(&mut harness, &|f, m| f.clip_in(m).unwrap());
    let Stringing::UnstressedLengths {
        lengths, sagged, ..
    } = &st
    else {
        panic!("{st:?}");
    };
    assert_eq!(lengths.len(), 4);
    assert_eq!(sagged.as_deref(), Some(&sag));
    // The same shape at stringing as in the blocks, solved fully.
    assert_solved_fully(&harness.state_mut().ready().unwrap().model);
    let st = edit(&mut harness, &|f, m| f.stringing = f.unclipped(m, 0));
    assert_eq!(st, sag);
}

/// Criteria › Weather cases opens its page in a floating window; a saved
/// change reaches the model (solved again in the new cases).
#[test]
fn a_saved_library_reaches_the_model() {
    use crate::library::{LibraryKind, PageAction};
    let mut model = synthetic_project("library");
    let dir = model.sources.file.parent().unwrap().to_path_buf();
    let weather = dir.join("cases.ohlwc");
    std::fs::write(
        &weather,
        "format = \"ohl-weather-cases\"\nversion = 1\n\n[[case]]\nname = \"cold\"\ntemperature = \"-10 °C\"\n",
    )
    .unwrap();
    model.sources.weather = Some(weather.clone());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    crate::tests::line_menu(&mut harness, "Criteria");
    harness.run();
    harness.get_by_label("Weather cases library").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .libraries
            .contains_key(&LibraryKind::WeatherCases)
    );
    harness.get_by_label("Save");
    // A second case written, as the page saves it.
    std::fs::write(
        &weather,
        "format = \"ohl-weather-cases\"\nversion = 1\n\n[[case]]\nname = \"cold\"\ntemperature = \"-10 °C\"\n\n[[case]]\nname = \"hot\"\ntemperature = \"60 °C\"\n",
    )
    .unwrap();
    let r = harness.state_mut().ready().unwrap();
    r.library_saved(LibraryKind::WeatherCases, PageAction::Saved(weather));
    assert_eq!(r.model.cases.len(), 2, "{:?}", r.status);
    assert_eq!(r.model.cases[1].case.name, "hot");
    assert_solved_fully(&r.model);
}

/// "Use for the model" with a browsed wire file: one without the line's
/// cables does not load — the model keeps its wires; a good one is used.
#[test]
fn a_browsed_library_is_used_for_the_model_only_when_it_loads() {
    use crate::library::{LibraryKind, PageAction};
    let model = synthetic_project("use-library");
    let dir = model.sources.file.parent().unwrap().to_path_buf();
    let before = model.sources.library.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let r = harness.state_mut().ready().unwrap();
    let theirs = dir.join("theirs.ohlw");
    std::fs::write(&theirs, LibraryKind::Cables.template("theirs")).unwrap();
    r.library_saved(LibraryKind::Cables, PageAction::UseForModel(theirs));
    assert!(r.status.as_ref().unwrap().1, "{:?}", r.status);
    assert_eq!(r.model.sources.library, before, "kept");
    let good = dir.join("good.ohlw");
    std::fs::copy(root().join("libraries/cables/acsr-examples.ohlw"), &good).unwrap();
    r.library_saved(LibraryKind::Cables, PageAction::UseForModel(good.clone()));
    assert!(!r.status.as_ref().unwrap().1, "{:?}", r.status);
    assert_eq!(r.model.sources.library, Some(good));
    assert_solved_fully(&r.model);
}

/// Sets a cell of an existing row of `kind`.
pub(super) fn set_cell(
    h: &mut Harness<'_, App>,
    kind: crate::tables::TableKind,
    key: &str,
    col: &str,
    text: &str,
) {
    let c = kind.column(col);
    let r = h.state_mut().ready().unwrap();
    let rows = kind.rows(&r.model, r.case);
    let original = rows.iter().find(|x| x.key == key).unwrap().cells[c].clone();
    r.tables
        .entry(kind)
        .or_default()
        .set(key, c, text, &original);
}

/// Apply (deletions confirmed when `confirm`); the error if it failed.
pub(super) fn apply_table(
    h: &mut Harness<'_, App>,
    kind: crate::tables::TableKind,
    confirm: bool,
) -> Result<(), String> {
    let r = h.state_mut().ready().unwrap();
    let mut page = r.tables.remove(&kind).unwrap_or_default();
    let prepared = page.prepare(kind, &r.model, r.case, confirm);
    r.tables.insert(kind, page);
    match prepared? {
        Some(c) => {
            r.apply_table(kind, c);
            match &r.tables[&kind].message {
                Some((m, true)) => Err(m.clone()),
                _ => Ok(()),
            }
        }
        None => Err("needs a confirmation".into()),
    }
}

/// Every table edits the line in one command (one undo), renames keep what
/// refers to them, a cell that does not read blocks Apply.
#[test]
fn tables_edit_the_line_in_one_command_each() {
    use crate::tables::TableKind;
    let model = synthetic_project("tables");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    // Opened from the menu.
    // Project › Structures.
    crate::tests::line_menu(&mut harness, "Structures");
    harness.get_by_label("Structures table").click();
    harness.run();
    harness.run();
    assert!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .tables
            .contains_key(&TableKind::Structures)
    );
    let (t2, t4) = {
        let r = harness.state_mut().ready().unwrap();
        (
            r.model.line.structure("T2").unwrap().position,
            r.model.line.structure("T4").unwrap().position,
        )
    };
    set_cell(
        &mut harness,
        TableKind::Structures,
        "T2",
        "E",
        &format!("{}", t2[0] + 2.0),
    );
    set_cell(
        &mut harness,
        TableKind::Structures,
        "T4",
        "z",
        &format!("{}", t4[2] + 1.0),
    );
    harness.run();
    harness.get_by_label("Apply 2 changes");
    set_cell(&mut harness, TableKind::Structures, "T4", "N", "north");
    let err = apply_table(&mut harness, TableKind::Structures, false).unwrap_err();
    assert!(err.contains("not a number"), "{err}");
    set_cell(
        &mut harness,
        TableKind::Structures,
        "T4",
        "N",
        &format!("{:.3}", t4[1]),
    );
    apply_table(&mut harness, TableKind::Structures, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.tables[&TableKind::Structures].pending(), 0);
        assert!((r.model.line.structure("T2").unwrap().position[0] - t2[0] - 2.0).abs() < 1e-9);
        assert!((r.model.line.structure("T4").unwrap().position[2] - t4[2] - 1.0).abs() < 1e-9);
        assert_solved_fully(&r.model);
    }
    press(&mut harness, egui::Key::Z, egui::Modifiers::COMMAND);
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.line.structure("T2").unwrap().position, t2);
        assert_eq!(
            r.model.line.structure("T4").unwrap().position,
            t4,
            "one undo"
        );
    }
    // Renamed and moved at once: the sections follow.
    set_cell(&mut harness, TableKind::Structures, "T3", "id", "Y3");
    set_cell(
        &mut harness,
        TableKind::Structures,
        "T3",
        "orientation °",
        "5",
    );
    apply_table(&mut harness, TableKind::Structures, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.line.structures[2].id, "Y3");
        assert_eq!(r.model.line.structures[2].orientation_deg, 5.0);
        assert!(
            r.model.line.sections[0]
                .points
                .iter()
                .any(|p| p.structure == "Y3")
        );
        assert_solved_fully(&r.model);
    }
    // Sections: condition by sag, with its value; a string's weight; a
    // jumper's sag; a system's voltage and phases.
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S1",
        "condition",
        "sag, span 2",
    );
    set_cell(&mut harness, TableKind::Sections, "S1", "value", "8");
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    assert_eq!(
        harness.state_mut().ready().unwrap().model.line.sections[0].stringing,
        ohl_line::Stringing::Sag {
            condition: ohl_line::StrungAt::Initial,
            sag: 8.0,
            temperature: 15.0,
            span: Some(1)
        }
    );
    set_cell(
        &mut harness,
        TableKind::Strings,
        "Y3\tS2",
        "weight N",
        "1234",
    );
    apply_table(&mut harness, TableKind::Strings, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let a = r.model.line.structure("Y3").unwrap().string("S2").unwrap();
        assert_eq!(a.weight, 1234.0);
        assert_eq!(r.model.line.sections[2].points[0].set, 2);
    }
    set_cell(
        &mut harness,
        TableKind::Jumpers,
        "J-T3-branch",
        "sag m",
        "2",
    );
    apply_table(&mut harness, TableKind::Jumpers, false).unwrap();
    assert_eq!(
        harness.state_mut().ready().unwrap().model.line.jumpers[0].sag,
        Some(2.0)
    );
    let id = harness.state_mut().ready().unwrap().model.line.systems[0]
        .id
        .clone();
    set_cell(&mut harness, TableKind::Systems, &id, "kV", "230");
    set_cell(&mut harness, TableKind::Systems, &id, "id", "sys-230");
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    assert_eq!(r.model.line.systems[0].voltage_kv, 230.0, "{:?}", r.status);
    assert_eq!(r.model.line.systems[0].id, "sys-230");
    assert!(
        r.model
            .line
            .sections
            .iter()
            .any(|s| s.system.as_deref() == Some("sys-230"))
    );
    assert_solved_fully(&r.model);
}

/// Rows added and deleted; a deletion taking sections waits for its
/// confirmation.
#[test]
fn table_rows_are_added_and_deleted() {
    use crate::tables::TableKind;
    let model = synthetic_project("table-rows");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let add = |h: &mut Harness<'_, App>, kind: TableKind, cells: &[(&str, &str)]| {
        let r = h.state_mut().ready().unwrap();
        let mut row = kind.new_row(&r.model, r.case, &[]);
        for (col, text) in cells {
            row[kind.column(col)] = (*text).to_owned();
        }
        r.tables.entry(kind).or_default().added.push(row);
    };
    let t5 = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .structure("T5")
        .unwrap()
        .position;
    add(
        &mut harness,
        TableKind::Structures,
        &[
            ("id", "T8"),
            ("E", &format!("{}", t5[0] + 200.0)),
            ("N", &format!("{}", t5[1])),
            ("z", &format!("{}", t5[2])),
        ],
    );
    apply_table(&mut harness, TableKind::Structures, false).unwrap();
    // A string on it (the strings table changes strings; points and wire
    // points come with the string editor).
    use_tool(
        &mut harness,
        crate::tools::Tool::AddString,
        Selection::Structure("T8".into()),
        None,
    );
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    add(
        &mut harness,
        TableKind::Sections,
        &[("id", "S4"), ("points", "T5 1:1, T8 1:1"), ("value", "20")],
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(
            r.model.line.sections.iter().any(|s| s.id == "S4"),
            "{:?}",
            r.status
        );
        assert_solved_fully(&r.model);
    }
    // Deleting T8 takes S4: listed first, then applied.
    harness
        .state_mut()
        .ready()
        .unwrap()
        .tables
        .get_mut(&TableKind::Structures)
        .unwrap()
        .deleted
        .insert("T8".into());
    assert!(apply_table(&mut harness, TableKind::Structures, false).is_err());
    {
        let r = harness.state_mut().ready().unwrap();
        let takes = r.tables[&TableKind::Structures].confirm.clone().unwrap();
        assert!(takes.iter().any(|t| t.contains("S4")), "{takes:?}");
        assert!(r.model.line.structure("T8").is_some(), "not yet");
    }
    apply_table(&mut harness, TableKind::Structures, true).unwrap();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.line.structure("T8").is_none());
    assert!(r.model.line.sections.iter().all(|s| s.id != "S4"));
}

/// A target largest sag in the section's display weather case: the
/// condition giving it is found; the display case is per section.
#[test]
fn sections_get_a_target_sag_in_their_display_case() {
    use crate::tables::TableKind;
    let model = synthetic_project("table-target");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let hot = {
        let r = harness.state_mut().ready().unwrap();
        r.model
            .cases
            .iter()
            .position(|c| c.case.name == "max temperature")
            .unwrap()
    };
    // Two display cases: drawn in both, the first reported.
    set_cell(
        &mut harness,
        TableKind::Sections,
        "S1",
        "display cases",
        "max temperature; glaze ice",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    // The first display case is the section's own conditions, drawn from
    // the case "Each section's own case" (decided 2026-12-06), solved in
    // the background.
    let own_current = |h: &mut Harness<'_, App>| {
        let t = std::time::Instant::now();
        loop {
            h.step();
            if h.state_mut().ready().unwrap().model.own_solve().is_some() {
                return;
            }
            assert!(t.elapsed().as_secs() < 120, "not solved in 120 s");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    own_current(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        let ice = r
            .model
            .cases
            .iter()
            .position(|c| c.case.name == "glaze ice")
            .unwrap();
        let own = crate::own_case::OWN_CASE;
        assert_eq!(r.model.section_cases("S1", 0), vec![own, ice]);
        assert_eq!(r.model.section_case("S1", 0), own);
        assert_eq!(
            r.model.weather_of(own, "S1").unwrap().name,
            "max temperature"
        );
        let _ = hot;
        assert_eq!(r.model.section_cases("S3", 0), vec![0]);
        let shown = r.model.shapes_shown(0);
        assert_eq!(shown.iter().filter(|x| x.section == "S1").count(), 2);
        let rows = TableKind::Sections.rows(&r.model, 0);
        assert!(rows[0].cells[TableKind::Sections.column("max sag m")].contains(" / "));
    }
    set_cell(&mut harness, TableKind::Sections, "S1", "max sag m", "12");
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    own_current(&mut harness);
    let r = harness.state_mut().ready().unwrap();
    let sag = r
        .model
        .shape("S1", 0)
        .unwrap()
        .spans
        .iter()
        .map(|s| s.sag)
        .fold(0.0, f64::max);
    assert!((sag - 12.0).abs() < 0.01, "{sag}");
    assert_eq!(r.model.shape("S1", 0).unwrap().section, "S1");
    let rows = TableKind::Sections.rows(&r.model, 0);
    assert_eq!(
        rows[0].cells[TableKind::Sections.column("display cases")],
        "max temperature; glaze ice"
    );
}

/// Alignment points: moved, detached, added between two, a row deleted —
/// one command; a row deleted takes its point off that alignment only (a
/// shared point stays on the other), the point going with its last row.
#[test]
fn alignment_points_are_edited_in_their_table() {
    use crate::tables::TableKind;
    let model = synthetic_project("table-alignment");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (n, p0, key0, key1) = {
        let r = harness.state_mut().ready().unwrap();
        let rows = TableKind::AlignmentPoints.rows(&r.model, 0);
        let mine: Vec<&crate::tables::Row> = rows.iter().filter(|x| x.cells[0] == "main").collect();
        (
            mine.len(),
            mine[0].cells.clone(),
            mine[0].key.clone(),
            mine[1].key.clone(),
        )
    };
    assert!(n >= 2, "{n}");
    let e = p0[3].parse::<f64>().unwrap() + 3.0;
    set_cell(
        &mut harness,
        TableKind::AlignmentPoints,
        &key0,
        "E",
        &format!("{e}"),
    );
    set_cell(
        &mut harness,
        TableKind::AlignmentPoints,
        &key0,
        "structure",
        "",
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let mut row = TableKind::AlignmentPoints.new_row(&r.model, 0, &[]);
        row[0] = "main".into();
        row[1] = "1.5".into();
        row[3] = format!("{e}");
        row[4] = p0[4].clone();
        let page = r.tables.entry(TableKind::AlignmentPoints).or_default();
        page.added.push(row);
        page.deleted.insert(key1.clone());
    }
    // The point's row on main deleted: off main, still on the branch
    // (nothing to confirm).
    let p1 = key1.split_once('\t').unwrap().1.to_owned();
    let shared = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .line
        .point_alignments(&p1)
        .len();
    apply_table(&mut harness, TableKind::AlignmentPoints, false).unwrap();
    {
        let r = harness.state_mut().ready().unwrap();
        let line = &r.model.line;
        assert!(line.alignment_point(&p1).is_some(), "the point stays");
        let on = line.point_alignments(&p1);
        assert!(!on.contains(&"main".to_owned()), "{on:?}");
        assert_eq!(on.len(), shared - 1);
    }
    let r = harness.state_mut().ready().unwrap();
    let rows = TableKind::AlignmentPoints.rows(&r.model, 0);
    let mine: Vec<&crate::tables::Row> = rows.iter().filter(|x| x.cells[0] == "main").collect();
    assert_eq!(mine.len(), n, "one added, one deleted");
    assert_eq!(mine[0].cells[6], "", "detached");
    assert!((mine[0].cells[3].parse::<f64>().unwrap() - e).abs() < 1e-6);
    assert!(
        (mine[1].cells[3].parse::<f64>().unwrap() - e).abs() < 1e-6,
        "the new one second"
    );
    // Its last rows deleted: the point goes.
    let keys: Vec<String> = rows
        .iter()
        .filter(|x| x.key.split_once('\t').is_some_and(|(_, p)| p == p1))
        .map(|x| x.key.clone())
        .collect();
    assert!(!keys.is_empty());
    r.tables
        .entry(TableKind::AlignmentPoints)
        .or_default()
        .deleted
        .extend(keys);
    apply_table(&mut harness, TableKind::AlignmentPoints, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.line.alignment_point(&p1).is_none());
}

/// Weather cases: changed, added (between two), deleted — written to the
/// case file (comments kept), the model solved again.
#[test]
fn the_weather_case_table_writes_its_file() {
    use crate::tables::TableKind;
    let mut model = synthetic_project("weather-table");
    let path = model.sources.file.parent().unwrap().join("cases.ohlwc");
    // With a group of two of its cases (2026-10-25): kept by the table,
    // its cases renamed with them.
    let text = std::fs::read_to_string(root().join("examples/synthetic-line/weather-cases.ohlwc"))
        .unwrap()
        + "\n[[group]]\nname = \"ice\"\ndescription = \"both ices\"\ncases = [\"glaze ice\", \"rime ice + wind\"]\n";
    std::fs::write(&path, text).unwrap();
    model.sources.weather = Some(path.clone());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let kind = TableKind::WeatherCases;
    let n = harness.state_mut().ready().unwrap().model.cases.len();
    {
        // The air density factor's default shown, dimmed.
        let r = harness.state_mut().ready().unwrap();
        let rows = kind.rows(&r.model, 0);
        let q = kind.column("Air density factor\nPa/(m/s)²");
        assert_eq!(rows[0].cells[q], "0.613");
        assert!(rows[0].defaulted[q]);
    }
    set_cell(&mut harness, kind, "2", "Ice thickness\nmm", "20");
    set_cell(
        &mut harness,
        kind,
        "2",
        "Tags\n ",
        "clearance, loads, heavy",
    );
    set_cell(&mut harness, kind, "2", "Ambient temp\n°C", "-5");
    // A velocity typed: the pressure is Q·V² (Q 0.613, then 0.6).
    set_cell(&mut harness, kind, "1", "Wind velocity\nm/s", "40");
    set_cell(
        &mut harness,
        kind,
        "3",
        "Air density factor\nPa/(m/s)²",
        "0.6",
    );
    set_cell(&mut harness, kind, "3", "Wind velocity\nm/s", "20");
    set_cell(&mut harness, kind, "3", "Name\n ", "rime ice and wind");
    // The least ice load a local factor leaves (file version 3).
    set_cell(&mut harness, kind, "3", "Least local ice\nN/m", "15");
    set_cell(&mut harness, kind, "0", "Wire temp\n°C", "warm");
    assert!(apply_table(&mut harness, kind, false).is_err());
    set_cell(&mut harness, kind, "0", "Wire temp\n°C", "10.0");
    {
        let r = harness.state_mut().ready().unwrap();
        let mut row = kind.new_row(&r.model, 0, &[]);
        row[kind.column("#\n ")] = "1.5".into();
        row[kind.column("Name\n ")] = "cold".into();
        row[kind.column("Wire temp\n°C")] = "-20".into();
        let page = r.tables.entry(kind).or_default();
        page.added.push(row);
        page.deleted.insert("4".into());
    }
    apply_table(&mut harness, kind, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    let names: Vec<&str> = r.model.cases.iter().map(|c| c.case.name.as_str()).collect();
    assert_eq!(names.len(), n, "{names:?}");
    assert_eq!(names[1], "cold");
    let glaze = r
        .model
        .cases
        .iter()
        .find(|c| c.case.name == "glaze ice")
        .unwrap();
    assert!((glaze.case.ice_thickness.si() - 0.02).abs() < 1e-12);
    assert_eq!(glaze.case.tags, vec!["clearance", "loads", "heavy"]);
    assert_eq!(
        glaze.case.ambient_temperature.map(|t| t.celsius()),
        Some(-5.0)
    );
    let case = |name: &str| {
        &r.model
            .cases
            .iter()
            .find(|c| c.case.name == name)
            .unwrap()
            .case
    };
    let high = case("max temperature");
    assert!(
        (high.wind_pressure.si() - 0.613 * 1600.0).abs() < 1e-6,
        "{}",
        high.wind_pressure.si()
    );
    assert!((high.wind_velocity() - 40.0).abs() < 1e-9);
    let rime = case("rime ice and wind");
    assert_eq!(rime.air_density_factor, Some(0.6));
    assert_eq!(rime.ice_load_min.map(|l| l.si()), Some(15.0));
    assert!(
        (rime.wind_pressure.si() - 240.0).abs() < 1e-6,
        "{}",
        rime.wind_pressure.si()
    );
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.contains("version = 3"), "{written}");
    assert!(
        written.starts_with("# Example weather cases"),
        "comments kept"
    );
    let groups = ohl_weather::WeatherCases::parse(&written).unwrap().groups;
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].cases, vec!["glaze ice", "rime ice and wind"]);
    assert_solved_fully(&r.model);
}

/// A structure's local conditions (decided 2026-11-03) typed in the
/// Structures table: the factors as typed, the structure ice in mm, the
/// snow in kN/m² (kept in SI), a negative factor refused; emptied, not
/// given. A section's local ice typed beside its local winds. Weather case
/// groups already on a structure (from its file) are kept by a table edit
/// though the table no longer shows them.
#[test]
fn structures_take_local_conditions_and_sections_local_ice() {
    use crate::tables::TableKind;
    let mut model = synthetic_project("structure-local");
    model
        .line
        .structures
        .iter_mut()
        .find(|s| s.id == "T2")
        .unwrap()
        .weather_groups = vec!["internal".into()];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let kind = TableKind::Structures;
    assert!(
        !crate::tables::TableKind::Structures
            .columns()
            .iter()
            .any(|c| c.0 == "weather groups")
    );
    set_cell(&mut harness, kind, "T2", "wind static", "-1");
    let e = apply_table(&mut harness, kind, false).unwrap_err();
    assert!(e.contains("wind_static") && e.contains("0 or more"), "{e}");
    for (col, v) in [
        ("wind static", "1.5"),
        ("wind clearance", "0.8"),
        ("wire ice", "2"),
        ("structure ice mm", "10"),
        ("snow s_k kN/m²", "2.5"),
        ("snow h0 m", "1200"),
        ("wind study Pa", "450"),
    ] {
        set_cell(&mut harness, kind, "T2", col, v);
    }
    apply_table(&mut harness, kind, false).unwrap();
    let s1 = {
        let r = harness.state_mut().ready().unwrap();
        let t2 = r.model.line.structure("T2").unwrap();
        assert_eq!(
            t2.local,
            ohl_line::local::LocalConditions {
                wind_static: Some(1.5),
                wind_clearance: Some(0.8),
                wire_ice: Some(2.0),
                structure_ice: Some(0.01),
                snow_ground: Some(2500.0),
                snow_altitude: Some(1200.0),
                wind_study: Some(450.0),
            }
        );
        assert_eq!(t2.weather_groups, vec!["internal"]);
        let rows = kind.rows(&r.model, r.case);
        let row = rows.iter().find(|x| x.key == "T2").unwrap();
        assert_eq!(row.cells[kind.column("structure ice mm")], "10.0");
        r.model.line.sections[0].id.clone()
    };
    set_cell(&mut harness, kind, "T2", "wind static", "");
    apply_table(&mut harness, kind, false).unwrap();
    assert_eq!(
        harness
            .state_mut()
            .ready()
            .unwrap()
            .model
            .line
            .structure("T2")
            .unwrap()
            .local
            .wind_static,
        None
    );
    set_cell(
        &mut harness,
        TableKind::Sections,
        &s1,
        "local ice",
        "2–3: 1.5",
    );
    apply_table(&mut harness, TableKind::Sections, false).unwrap();
    let r = harness.state_mut().ready().unwrap();
    let sec = &r.model.line.sections[0];
    assert_eq!(sec.ice_factor(1), 1.5);
    assert_eq!(sec.ice_factor(0), 1.0);
    let rows = TableKind::Sections.rows(&r.model, r.case);
    let row = rows.iter().find(|x| x.key == s1).unwrap();
    assert_eq!(
        row.cells[TableKind::Sections.column("local ice")],
        "2–3: 1.5"
    );
}

/// The soil resistivity measured at a structure (decided 2026-10-27):
/// typed in the Structures table, kept on the structure; 0 or less
/// refused; emptied, not measured.
#[test]
fn structures_take_an_soil_resistivity_ohm_m() {
    use crate::tables::TableKind;
    let model = synthetic_project("structure-soil");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let kind = TableKind::Structures;
    set_cell(&mut harness, kind, "T2", "soil ρ Ω·m", "-3");
    let e = apply_table(&mut harness, kind, false).unwrap_err();
    assert!(e.contains("more than 0"), "{e}");
    set_cell(&mut harness, kind, "T2", "soil ρ Ω·m", "12.5");
    apply_table(&mut harness, kind, false).unwrap();
    let line = &harness.state_mut().ready().unwrap().model.line;
    assert_eq!(
        line.structure("T2").unwrap().soil_resistivity_ohm_m,
        Some(12.5)
    );
    assert_eq!(line.structure("T3").unwrap().soil_resistivity_ohm_m, None);
    assert!(line.to_json().contains("\"soil_resistivity_ohm_m\": 12.5"));
    set_cell(&mut harness, kind, "T2", "soil ρ Ω·m", "");
    apply_table(&mut harness, kind, false).unwrap();
    let line = &harness.state_mut().ready().unwrap().model.line;
    assert_eq!(line.structure("T2").unwrap().soil_resistivity_ohm_m, None);
}

/// Alignment points with the tools: added on the ground (into the nearest
/// segment; a route following its structures gets points under them
/// first), moved in the Edit window, deleted.
#[test]
fn alignment_points_are_added_edited_and_deleted_with_the_tools() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let model = synthetic_project("alignment-tools");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (t1, t2) = {
        let r = harness.state_mut().ready().unwrap();
        let l = &r.model.line;
        (
            l.structure("T1").unwrap().position,
            l.structure("T2").unwrap().position,
        )
    };
    // Between T1 and T2, 5 m aside: nothing to snap to, the coordinates
    // given in its window.
    let at = [0.5 * (t1[0] + t2[0]), 0.5 * (t1[1] + t2[1]) + 5.0, t1[2]];
    use_tool(&mut harness, Tool::AddAlignment, Selection::None, Some(at));
    {
        let r = harness.state_mut().ready().unwrap();
        let d = r.coord_dialog.as_mut().expect("asked");
        assert_eq!(d.purpose, crate::alignment_tools::CoordFor::AddAlignment);
        assert!(!d.connect, "not connected unless ticked");
        d.text = at.map(|v| format!("{v}"));
        d.connect = true;
    }
    harness.run();
    harness.get_by_label("Add the point").click();
    harness.run();
    let id = {
        let r = harness.state_mut().ready().unwrap();
        let Selection::AlignmentPoint { id } = r.selection.clone() else {
            panic!("{:?} {:?}", r.selection, r.status);
        };
        id
    };
    let route = "main".to_owned();
    let points = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.line.alignment_by_id("main").unwrap().points.clone()
    };
    let before = points(&mut harness);
    assert_eq!(before[1], id, "between the first two");
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(r.model.line.alignment_point(&id).unwrap().position, at);
    }
    // Moved 2 m east in its window.
    use_tool(
        &mut harness,
        Tool::Edit,
        Selection::AlignmentPoint { id: id.clone() },
        None,
    );
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Alignment(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert_eq!(f.orders, [(route.clone(), 2)]);
        f.position[0] += 2.0;
    }
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    {
        let r = harness.state_mut().ready().unwrap();
        assert_eq!(
            r.model.line.alignment_point(&id).unwrap().position[0],
            at[0] + 2.0
        );
    }
    // Deleted: off the alignment, the others in order.
    use_tool(
        &mut harness,
        Tool::Delete,
        Selection::AlignmentPoint { id: id.clone() },
        None,
    );
    let mut kept = before.clone();
    kept.remove(1);
    assert_eq!(points(&mut harness), kept);
    // A shared point (on the branch too): the Delete tool asks which
    // alignments; off the branch only, it stays on this one.
    let shared = points(&mut harness).into_iter().find(|p| {
        harness
            .state_mut()
            .ready()
            .unwrap()
            .model
            .line
            .point_alignments(p)
            .len()
            > 1
    });
    {
        let p = shared.expect("a point on the branch too");
        use_tool(
            &mut harness,
            Tool::Delete,
            Selection::AlignmentPoint { id: p.clone() },
            None,
        );
        {
            let r = harness.state_mut().ready().unwrap();
            let (id, ticks) = r.point_delete.as_mut().expect("asked which alignments");
            assert_eq!(*id, p);
            // Only the other alignments ticked.
            for (a, on) in ticks.iter_mut() {
                *on = *a != route;
            }
        }
        harness.run();
        harness.get_by_label("Take it off the ticked ones").click();
        harness.run();
        let r = harness.state_mut().ready().unwrap();
        assert!(r.point_delete.is_none());
        assert_eq!(r.model.line.point_alignments(&p), vec![route.clone()]);
    }
    // Down to none: the alignment stays (a shared point: "Delete from
    // all", then the confirmation of what goes with it).
    while let Some(first) = points(&mut harness).first().cloned() {
        use_tool(
            &mut harness,
            Tool::Delete,
            Selection::AlignmentPoint { id: first.clone() },
            None,
        );
        if harness.state_mut().ready().unwrap().point_delete.is_some() {
            harness.get_by_label("Delete from all").click();
            harness.run();
        }
        let asked = harness.state_mut().ready().unwrap().confirm.is_some();
        if asked {
            harness.get_by_label("Delete all").click();
            harness.run();
        }
        let r = harness.state_mut().ready().unwrap();
        assert!(r.model.line.alignment_point(&first).is_none());
    }
    let r = harness.state_mut().ready().unwrap();
    assert!(r.model.line.alignment_by_id(&route).is_some());
}

/// An editor window opened with the pointer near the bottom of the screen
/// (a section's: a tall window) is moved back onto the screen once its
/// size is known: its Apply can be clicked (2026-10-25; before, it hung
/// below the edge).
#[test]
fn a_tall_editor_window_is_kept_on_the_screen() {
    let model = synthetic_project("editor-on-screen");
    let section = model.line.sections[0].id.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    h.run();
    h.hover_at(egui::pos2(500.0, 880.0));
    h.run();
    use_tool(
        &mut h,
        crate::tools::Tool::Edit,
        Selection::Span { section, span: 0 },
        None,
    );
    h.run();
    let apply = h.get_by_label("Apply");
    let r = apply.rect();
    assert!(r.max.y <= 900.0, "Apply at {r:?}");
}

/// The systems table (decided 2026-11-11): beside the nominal voltage the
/// **highest operating voltage** (optional, at least the nominal) and the
/// **insulation level** (high unless given, the default shown as such),
/// each typed in one undoable command and saying in its help what uses
/// it; the Electric field takes the highest operating voltage where
/// given. A plugin's own column of the same name is another column and
/// another value.
#[test]
fn a_systems_highest_voltage_and_insulation_are_typed_in_its_table() {
    use crate::tables::{PluginColumn, TableKind};
    use ohl_electrical::electric::VoltageSource;
    use ohl_line::electrical::InsulationLevel;
    let model = synthetic_project("system-voltages");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (id, nominal) = {
        let s = &harness.state_mut().ready().unwrap().model.line.systems[0];
        (s.id.clone(), s.voltage_kv)
    };
    // The two columns stand beside the nominal voltage; their help says
    // what uses them.
    let columns = TableKind::Systems.columns();
    let kv = TableKind::Systems.column("kV");
    assert_eq!(TableKind::Systems.column("max kV"), kv + 1);
    assert_eq!(TableKind::Systems.column("insulation"), kv + 2);
    assert!(columns[kv + 1].3.contains("electric field") && columns[kv + 1].3.contains("empty"));
    assert!(columns[kv + 2].3.contains("plugin") && columns[kv + 2].3.contains("high"));
    let system =
        |h: &mut Harness<'_, App>| h.state_mut().ready().unwrap().model.line.systems[0].clone();
    let row = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        TableKind::Systems
            .rows(&r.model, r.case)
            .into_iter()
            .find(|x| x.key == id)
            .unwrap()
    };
    // Not given: empty, and the insulation high as the default.
    let before = row(&mut harness);
    assert_eq!(before.cells[kv + 1], "");
    assert_eq!(before.cells[kv + 2], "high");
    assert!(before.defaulted[kv + 2] && !before.defaulted[kv + 1]);
    let source = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let c = ohl_electrical::magnetic::circuits(&r.model.line)
            .into_iter()
            .find(|c| c.system == r.model.line.systems[0].id)
            .unwrap();
        r.electric_field.voltage_used(&r.model, &c).unwrap()
    };
    assert_eq!(source(&mut harness).source, VoltageSource::Nominal);
    // The highest operating voltage typed: one command, undone in one.
    let highest = nominal + 25.0;
    set_cell(
        &mut harness,
        TableKind::Systems,
        &id,
        "max kV",
        &highest.to_string(),
    );
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    assert_eq!(system(&mut harness).highest_voltage_kv, Some(highest));
    assert_eq!(system(&mut harness).insulation_level, None);
    let used = source(&mut harness);
    assert_eq!((used.kv, used.source), (highest, VoltageSource::Highest));
    harness.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(system(&mut harness).highest_voltage_kv, None);
    assert_eq!(source(&mut harness).source, VoltageSource::Nominal);
    // Below the nominal: refused, with the reason.
    set_cell(
        &mut harness,
        TableKind::Systems,
        &id,
        "max kV",
        &(nominal - 1.0).to_string(),
    );
    let e = apply_table(&mut harness, TableKind::Systems, false).unwrap_err();
    assert!(
        e.contains("highest operating voltage") && e.contains("at least the nominal"),
        "{e}"
    );
    set_cell(
        &mut harness,
        TableKind::Systems,
        &id,
        "max kV",
        &highest.to_string(),
    );
    // The insulation level: low, then high given explicitly, then none.
    set_cell(&mut harness, TableKind::Systems, &id, "insulation", "low");
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    let s = system(&mut harness);
    assert_eq!(s.highest_voltage_kv, Some(highest));
    assert_eq!(s.insulation_level, Some(InsulationLevel::Low));
    let shown = row(&mut harness);
    assert_eq!(shown.cells[kv + 2], "low");
    assert!(!shown.defaulted[kv + 2]);
    harness.state_mut().ready().unwrap().model.undo().unwrap();
    assert_eq!(system(&mut harness).insulation_level, None);
    assert_eq!(system(&mut harness).highest_voltage_kv, None);
    // (The default shown is "high": typing it there changes nothing. Over
    // "low" it is kept as given.)
    set_cell(&mut harness, TableKind::Systems, &id, "insulation", "low");
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    set_cell(&mut harness, TableKind::Systems, &id, "insulation", "high");
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    assert_eq!(
        system(&mut harness).insulation_level,
        Some(InsulationLevel::High)
    );
    assert!(!row(&mut harness).defaulted[kv + 2]);
    set_cell(&mut harness, TableKind::Systems, &id, "insulation", "");
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    assert_eq!(system(&mut harness).insulation_level, None);
    assert_eq!(system(&mut harness).insulation(), InsulationLevel::High);
    set_cell(
        &mut harness,
        TableKind::Systems,
        &id,
        "insulation",
        "medium",
    );
    let e = apply_table(&mut harness, TableKind::Systems, false).unwrap_err();
    assert!(e.contains("not high or low"), "{e}");
    harness
        .state_mut()
        .ready()
        .unwrap()
        .tables
        .remove(&TableKind::Systems);
    // A plugin's column of the same name on the same table: another
    // column (after the table's own), kept under `plugin.column`.
    let own = columns.len();
    {
        let r = harness.state_mut().ready().unwrap();
        r.model.plugin_columns = vec![PluginColumn {
            table: "systems".into(),
            key: "example.insulation_level".into(),
            title: "insulation level".into(),
            help: String::new(),
            values: vec!["low".into(), "high".into()],
            default: Some("high".into()),
            plugin: "example 0.1.0".into(),
            in_use: true,
        }];
        let rows = TableKind::Systems.rows(&r.model, r.case);
        let x = rows.iter().find(|x| x.key == id).unwrap();
        assert_eq!(x.cells.len(), own + 1);
        let original = x.cells[own].clone();
        r.tables
            .entry(TableKind::Systems)
            .or_default()
            .set(&id, own, "low", &original);
    }
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    let s = system(&mut harness);
    assert_eq!(
        s.fields.get("example.insulation_level").map(String::as_str),
        Some("low")
    );
    assert_eq!(s.insulation_level, None, "the line's own is untouched");
    harness
        .state_mut()
        .ready()
        .unwrap()
        .tables
        .remove(&TableKind::Systems);
    set_cell(&mut harness, TableKind::Systems, &id, "insulation", "low");
    set_cell(
        &mut harness,
        TableKind::Systems,
        &id,
        "max kV",
        &highest.to_string(),
    );
    apply_table(&mut harness, TableKind::Systems, false).unwrap();
    let s = system(&mut harness);
    assert_eq!(s.insulation_level, Some(InsulationLevel::Low));
    assert_eq!(
        s.fields.get("example.insulation_level").map(String::as_str),
        Some("low")
    );
    // Both written, apart, and read back the same.
    let line = harness.state_mut().ready().unwrap().model.line.clone();
    let text = line.to_json();
    assert!(text.contains("\"insulation_level\": \"low\""));
    assert!(text.contains("\"example.insulation_level\": \"low\""));
    assert!(text.contains("\"highest_voltage_kv\""));
    let back = ohl_line::Line::from_json(&text).unwrap();
    assert_eq!(back.systems[0], line.systems[0]);
}

/// Add post insulator (2026-11-14): a click on T7 opens an upright post on
/// its point, at the next free set; given a cantilever rating and an exit
/// angle and applied, the line holds the post; opened again with Edit and
/// applied unchanged, it is still a post with its values (before, Apply in
/// the strings window made it an ordinary string). The braced shape makes
/// a hinged post with its brace.
#[test]
fn a_post_insulator_is_added_and_kept() {
    use crate::editors::{Form, Preset};
    use crate::tools::Tool;
    let model = synthetic_project("post");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let enter = |h: &mut Harness<'_, App>| press(h, egui::Key::Enter, egui::Modifiers::NONE);
    use_tool(
        &mut harness,
        Tool::AddPost,
        Selection::Structure("T7".into()),
        None,
    );
    let set = {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        let p = &mut f.strings[0].post;
        assert!(p.post && !p.hinged);
        p.cantilever_load = Some(8000.0);
        p.exit_angle_deg = Some(-10.0);
        p.ice_diameter = Some(0.22);
        f.set
    };
    harness.get_by_label_contains("Add post insulator to T7");
    enter(&mut harness);
    let check = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let line = r.model.stored_line().unwrap();
        let t7 = line.structure("T7").unwrap();
        let w = t7.wire_at_set(set).unwrap().label.clone();
        let p = t7.strings.iter().find(|x| x.wire == w).unwrap();
        assert!(p.post && !p.hinged);
        assert_eq!(p.cantilever_load, Some(8000.0));
        assert_eq!(p.exit_angle_deg, Some(-10.0));
        assert_eq!(p.ice_diameter, Some(0.22));
    };
    check(&mut harness);
    // Opened again with Edit and applied: still a post with its values.
    use_tool(&mut harness, Tool::Edit, string_at("T7", set), None);
    {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::String(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert!(f.strings.iter().any(|x| x.post.post));
        // Touched, so Apply makes a change.
        f.strings[0].weight = 300.0;
    }
    enter(&mut harness);
    check(&mut harness);
    // The braced shape: a hinged post and its brace.
    use_tool(
        &mut harness,
        Tool::AddPost,
        Selection::Structure("T7".into()),
        None,
    );
    let set = {
        let r = harness.state_mut().ready().unwrap();
        let mut editor = r.editor.take();
        let Some(Form::String(f)) = &mut editor else {
            panic!("{editor:?}");
        };
        let top = f
            .points
            .iter()
            .find(|p| p.label == f.strings[0].top)
            .unwrap()
            .at;
        f.preset(Preset::BracedPost, top, &r.model);
        let set = f.set;
        r.editor = editor;
        set
    };
    enter(&mut harness);
    {
        let r = harness.state_mut().ready().unwrap();
        assert!(r.editor.is_none(), "{:?}", r.status);
        let line = r.model.stored_line().unwrap();
        let t7 = line.structure("T7").unwrap();
        let w = t7.wire_at_set(set).unwrap().label.clone();
        let at: Vec<_> = t7.strings.iter().filter(|x| x.wire == w).collect();
        assert_eq!(at.len(), 2);
        assert!(at.iter().any(|x| x.post && x.hinged));
        assert!(at.iter().any(|x| !x.post));
    }
}

/// Add post insulator on the ground (2026-11-14): a post support — a new
/// structure without a type, a point on top of its 2.5 m pedestal, an
/// upright 1.5 m post on it, its wire point with set 1 — made in one step.
#[test]
fn a_post_support_on_the_ground() {
    use crate::editors::Form;
    use crate::tools::Tool;
    let model = synthetic_project("post-support");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (t4, t5) = {
        let r = harness.state_mut().ready().unwrap();
        let l = &r.model.line;
        (
            l.structure("T4").unwrap().position,
            l.structure("T5").unwrap().position,
        )
    };
    let at = [2.0 * t5[0] - t4[0], 2.0 * t5[1] - t4[1], t5[2]];
    use_tool(&mut harness, Tool::AddPost, Selection::None, Some(at));
    let id = {
        let r = harness.state_mut().ready().unwrap();
        let Some(Form::Structure(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        assert!(f.structure_type.is_none() && f.post_support.is_some());
        f.on_ground = false;
        f.id.clone()
    };
    harness.get_by_label("Add post support");
    press(&mut harness, egui::Key::Enter, egui::Modifiers::NONE);
    let r = harness.state_mut().ready().unwrap();
    assert!(r.editor.is_none(), "{:?}", r.status);
    let line = r.model.stored_line().unwrap();
    line.validate().unwrap();
    let s = line.structure(&id).unwrap();
    assert!(s.structure_type.is_none());
    let w = s.wire_at_set(1).expect("its wire point, set 1");
    let post = s.strings.iter().find(|x| x.wire == w.label).unwrap();
    assert!(post.post && !post.hinged);
    let base = s.point(&post.top).unwrap().position;
    assert!((base[2] - (at[2] + 2.5)).abs() < 1e-9);
    assert!((w.position[2] - (at[2] + 4.0)).abs() < 1e-9);
}

/// Stations shown and typed in the Span objects table (roadmap O35): with
/// a start station and an equation on the main alignment, a span point
/// typed at a station is kept as the distance along the alignment and
/// shown as the station typed; a station in a gap of the equations is
/// refused and nothing changes.
#[test]
fn span_points_are_placed_by_the_stations_shown() {
    use crate::tables::TableKind;
    let model = synthetic_project("table-stations");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    set_cell(
        &mut harness,
        TableKind::Alignments,
        "main",
        "start station",
        "10000",
    );
    set_cell(
        &mut harness,
        TableKind::Alignments,
        "main",
        "station equations",
        "10200 = 10300",
    );
    apply_table(&mut harness, TableKind::Alignments, false).unwrap();
    // L1 on S1's second span (T2–T3, 310 to 640 m from the main
    // alignment's first point): at the station 10 500, 400 m along.
    let key = "S1\tp\t0";
    let at = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        let s = r.model.line.sections.iter().find(|s| s.id == "S1").unwrap();
        let rows = TableKind::SpanObjects.rows(&r.model, r.case);
        let c = TableKind::SpanObjects.column("at");
        (
            s.span_points[0].at,
            rows.iter().find(|x| x.key == key).unwrap().cells[c].clone(),
        )
    };
    set_cell(
        &mut harness,
        TableKind::SpanObjects,
        key,
        "at",
        "st. 10500 m",
    );
    apply_table(&mut harness, TableKind::SpanObjects, false).unwrap();
    let (place, shown) = at(&mut harness);
    assert_eq!(place.station(), Some(400.0), "{place:?}");
    assert_eq!(shown, "st. 10500 m");
    // In the gap (10 200 to 10 300): refused, nothing changes.
    set_cell(
        &mut harness,
        TableKind::SpanObjects,
        key,
        "at",
        "st. 10250 m",
    );
    let e = apply_table(&mut harness, TableKind::SpanObjects, false).unwrap_err();
    assert!(e.contains("gap"), "{e}");
    assert_eq!(at(&mut harness).0.station(), Some(400.0));
}

/// Each object's window opens its own section of the manual (help pages'
/// pattern § 1, help review batch D4): opened by Edit, the Edit tool's
/// subsection of that object, where its every field is explained; a new
/// object's window, its tool's section. Every section is a heading of its
/// page.
#[test]
fn each_object_window_opens_its_own_section() {
    use crate::editors::EDIT_GUIDE;
    use crate::tools::Tool;
    let model = synthetic_project("object-window-guides");
    let jumper = model.line.jumpers[0].id.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let owned = |(page, anchor): (&str, &str)| (page.to_owned(), anchor.to_owned());
    let span = Selection::Span {
        section: "S1".into(),
        span: 0,
    };
    let point = Selection::AlignmentPoint { id: "P2".into() };
    let t7 = || Selection::Structure("T7".into());
    let cases: [(Tool, Selection, (String, String)); 6] = [
        (Tool::Edit, string_at("T2", 1), owned(EDIT_GUIDE[0])),
        (Tool::Edit, span, owned(EDIT_GUIDE[1])),
        (Tool::Edit, Selection::Jumper(jumper), owned(EDIT_GUIDE[2])),
        (Tool::Edit, point, owned(EDIT_GUIDE[3])),
        (
            Tool::AddString,
            t7(),
            crate::tool_ui::guide(Tool::AddString),
        ),
        (Tool::AddPost, t7(), crate::tool_ui::guide(Tool::AddPost)),
    ];
    for (tool, target, want) in cases {
        let what = format!("{tool:?} on {target:?}");
        use_tool(&mut harness, tool, target, None);
        let r = harness.state_mut().ready().unwrap();
        let form = r
            .editor
            .take()
            .unwrap_or_else(|| panic!("{what}: no window ({:?})", r.status));
        assert_eq!(form.guide(), want, "{what}");
        harness.run();
    }
    for (page, anchor) in EDIT_GUIDE {
        let text = std::fs::read_to_string(root().join(format!("docs/{page}.md"))).unwrap();
        assert!(
            ohl_ui::tool_window::has_heading(&text, anchor),
            "{page}: no heading for {anchor}"
        );
    }
}

/// Add on span: while its window is open, what it would add is drawn where
/// it goes — in the 3D view, the plan and the profile, on the wire as
/// solved (nothing solved again, nothing added) — and the window says
/// where: along the wire and horizontally from each end, the station, the
/// height above the ground; it follows the place typed, the regular
/// places, a spread's stretch; closed, nothing is drawn (decided
/// 2026-12-11).
#[test]
fn on_span_shows_where_it_goes_before_it_is_added() {
    use crate::editors::Form;
    use crate::span_tool::SpanWhat;
    use crate::tools::Tool;
    let model = synthetic_project_on_ground("on-span-ghost");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 950.0))
        .build_eframe(|_| App::with_model(model, None));
    harness.run();
    let (line, points) = {
        let r = harness.state_mut().ready().unwrap();
        let points = r.model.shape("S1", r.case).unwrap().spans[1].points.clone();
        (r.model.line.clone(), points)
    };
    let on = crate::scene::at_fraction(&points, 0.4).unwrap();
    use_tool(
        &mut harness,
        Tool::OnSpan,
        Selection::Span {
            section: "S1".into(),
            span: 1,
        },
        Some(on),
    );
    let form = |h: &mut Harness<'_, App>| match &h.state_mut().ready().unwrap().editor {
        Some(Form::Span(f)) => f.clone(),
        e => panic!("{e:?}"),
    };
    let ghost = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        assert_eq!(r.view3d.ghost, r.plan.ghost);
        assert_eq!(r.view3d.ghost, r.profile.ghost);
        r.view3d.ghost.clone()
    };
    let close = |a: [f64; 3], b: [f64; 3]| ohl_core::geometry::vec3::dist(a, b) < 1e-9;
    let f = form(&mut harness);
    let g = ghost(&mut harness);
    let want = crate::scene::at_fraction(&points, f.from / f.horizontal).unwrap();
    assert_eq!(g.points.len(), 1);
    assert!(close(g.points[0], want), "{g:?}");
    assert!(g.stretch.is_empty());
    // A line down to the ground under it.
    let ground = harness
        .state_mut()
        .ready()
        .unwrap()
        .model
        .ground_at(want[0], want[1])
        .expect("the synthetic line's ground");
    assert_eq!(g.drops, vec![[want, [want[0], want[1], ground]]]);
    // Where, read off the wire.
    let info = {
        let r = harness.state_mut().ready().unwrap();
        f.place_info(&r.model, r.case, f.from).unwrap()
    };
    let whole: f64 = points
        .windows(2)
        .map(|w| ohl_core::geometry::vec3::dist(w[0], w[1]))
        .sum();
    assert!(
        (info.along[0] + info.along[1] - whole).abs() < 1e-6,
        "{info:?}"
    );
    assert!(
        info.along[0] > info.horizontal[0],
        "the wire is longer than its plan"
    );
    assert!((info.horizontal[0] - f.from).abs() < 1e-9);
    assert!((info.horizontal[0] + info.horizontal[1] - f.horizontal).abs() < 1e-9);
    assert!((info.above_ground.unwrap() - (want[2] - ground)).abs() < 1e-9);
    assert!(info.station.is_some(), "T2 and T3 stand on one alignment");
    harness.run();
    harness.get_by_label_contains("Display only: on the wire as solved now");
    harness.get_by_label_contains("m along the wire from T2");
    // Another place typed: drawn there.
    {
        let r = harness.state_mut().ready().unwrap();
        if let Some(Form::Span(f)) = &mut r.editor {
            f.from = 10.0;
        }
    }
    harness.run();
    let f = form(&mut harness);
    let g = ghost(&mut harness);
    let want = crate::scene::at_fraction(&points, 10.0 / f.horizontal).unwrap();
    assert!(close(g.points[0], want));
    // Regular places: each drawn.
    {
        let r = harness.state_mut().ready().unwrap();
        if let Some(Form::Span(f)) = &mut r.editor {
            f.regular = true;
            f.to = 100.0;
            f.spacing = 30.0;
        }
    }
    harness.run();
    let f = form(&mut harness);
    assert_eq!(f.distances().len(), 4);
    assert_eq!(ghost(&mut harness).points.len(), 4);
    // A spread: its stretch and its two ends.
    {
        let r = harness.state_mut().ready().unwrap();
        if let Some(Form::Span(f)) = &mut r.editor {
            f.regular = false;
            f.what = SpanWhat::Spread;
        }
    }
    harness.run();
    let g = ghost(&mut harness);
    assert_eq!(g.points.len(), 2);
    assert!(g.stretch.len() > 2, "{g:?}");
    // Nothing added, nothing solved again while choosing; closed: nothing
    // drawn.
    assert_eq!(harness.state_mut().ready().unwrap().model.line, line);
    press(&mut harness, egui::Key::Escape, egui::Modifiers::NONE);
    let r = harness.state_mut().ready().unwrap();
    assert!(r.editor.is_none());
    assert!(r.view3d.ghost.is_empty() && r.plan.ghost.is_empty() && r.profile.ghost.is_empty());
    assert_eq!(r.model.line, line);
}

/// A span point's object takes a constant force across and along the
/// line (roadmap O22 item 7): its window shows both fields (in the
/// advanced part, with their (?)), Apply writes them on the object as
/// one change, one undo takes them back.
#[test]
fn a_span_points_object_takes_forces_across_and_along() {
    use crate::editors::Form;
    use crate::span_tool::SpanWhat;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 900.0))
        .build_eframe(|_| App::with_model(synthetic_project("span-forces"), None));
    h.run();
    let point = Selection::SpanPoint {
        section: "S1".into(),
        label: "L1".into(),
    };
    use_tool(&mut h, crate::tools::Tool::Edit, point, None);
    let object = |h: &mut Harness<'_, App>| {
        let r = h.state_mut().ready().unwrap();
        r.model.line.sections[0]
            .span_points
            .iter()
            .find(|p| p.label == "L1")
            .unwrap()
            .object
            .clone()
    };
    let before = object(&mut h);
    {
        let r = h.state_mut().ready().unwrap();
        let Some(Form::Span(f)) = &mut r.editor else {
            panic!("{:?}", r.editor);
        };
        f.what = SpanWhat::Load;
        f.advanced = true;
        f.object.force_across = 400.0;
        f.object.force_along = -120.0;
    }
    h.run();
    h.get_by_label("force across");
    h.get_by_label("force along");
    super::session_edits::press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let r = h.state_mut().ready().unwrap();
    assert!(r.editor.is_none(), "{:?}", r.status);
    let o = object(&mut h).unwrap();
    assert_eq!((o.force_across, o.force_along), (400.0, -120.0));
    assert_eq!(o.force_text(), "across 400 N, along -120 N");
    // Opened again: the advanced part shown (it has forces).
    let r = h.state_mut().ready().unwrap();
    let f = crate::span_tool::SpanForm::edit_point(&r.model, r.case, "S1", false, "L1").unwrap();
    assert!(f.advanced);
    r.model.undo().unwrap();
    assert_eq!(object(&mut h), before);
}

/// An editor window stays on the screen with Apply and Cancel in sight: on
/// a small screen what is above them scrolls, and a window that grows later
/// is moved back (2026-12-31: Apply of Add structure was below the screen
/// once its list of points was open).
#[test]
fn apply_stays_in_sight_when_the_window_grows() {
    use crate::tools::Tool;
    for size in [egui::vec2(1500.0, 950.0), egui::vec2(1100.0, 560.0)] {
        let model = synthetic_project("apply-in-sight");
        let mut h = Harness::builder()
            .with_size(size)
            .build_eframe(|_| App::with_model(model, None));
        h.run();
        let screen = h.ctx.content_rect();
        let low = egui::pos2(0.6 * size.x, 0.8 * size.y);
        h.input_mut().events.push(egui::Event::PointerMoved(low));
        h.run();
        let in_sight = |h: &Harness<'_, App>, title: &str| {
            for label in ["Apply", "Cancel"] {
                let button = h.query_all_by_label(label).last().unwrap().rect();
                assert!(
                    screen.contains_rect(button),
                    "{title}, {label}: {button:?} on {screen:?}"
                );
            }
        };
        let section = Selection::Span {
            section: "S1".into(),
            span: 0,
        };
        use_tool(&mut h, Tool::Edit, section, None);
        in_sight(&h, "Section S1");
        h.get_by_label("Sagging").click();
        h.run();
        in_sight(&h, "Section S1, Sagging open");
        let point = {
            let r = h.state_mut().ready().unwrap();
            r.editor = None;
            r.model.line.alignment_points[0].clone()
        };
        h.run();
        let at = Some(point.position);
        use_tool(&mut h, Tool::AddStructure, Selection::None, at);
        in_sight(&h, "Add structure");
    }
}
