// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: a branch shown beside is drawn as when it is the line worked on
//! (2027-01-01): its structures with its own poles, models, cross-sections,
//! equipment and legs, its strings to its own clamps, and never with the
//! line worked on's bodies drawn deflected.

use super::*;
use crate::own_types::DrawnWith;

/// The branch "phase 1" of main.
fn branched(m: &mut model::Model) {
    let op = ohl_server::Op::CreateLine {
        name: "phase 1".into(),
        from: "main".into(),
    };
    m.project_op("phase", op).unwrap();
}

/// A library file: its kind, its name, its text.
type File = (&'static str, &'static str, String);

/// A project holding the example's structure files and `files`, main worked
/// on, its branch "phase 1" holding `own` instead.
fn with_own_file(name: &str, files: &[File], own: &[File]) -> model::Model {
    let ex = root().join("examples/synthetic-line/Structures");
    let m = typed_project(name);
    let sources = m.sources.clone();
    drop(m);
    let mut s = ohl_session::Session::open(&sources.file).unwrap();
    for e in std::fs::read_dir(&ex).unwrap() {
        let file = e.unwrap().file_name().into_string().unwrap();
        let kind = match file.rsplit_once('.').map(|x| x.1) {
            Some("ohls") => "structures",
            Some("ohlp") => "poles",
            Some("ohlfe") => "femodels",
            _ => continue,
        };
        let text = std::fs::read_to_string(ex.join(&file)).unwrap();
        s.put_library_file("tester", kind, &file, &text).unwrap();
    }
    for (kind, file, text) in files {
        s.put_library_file("tester", kind, file, text).unwrap();
    }
    drop(s);
    let mut m = model::load(sources, &|_| {}).unwrap();
    branched(&mut m);
    // The same libraries: nothing of its own.
    m.show_line("phase 1").unwrap();
    assert!(m.other_lines[0].own_types.is_none());
    m.other_lines.clear();
    switch(&mut m, "phase 1");
    for (kind, file, text) in own {
        (m.editing.as_mut().unwrap().session)
            .put_library_file("tester", kind, file, text)
            .unwrap();
    }
    switch(&mut m, "main");
    m
}

/// What the structures of a line are drawn with: where and what.
fn drawn(
    with: DrawnWith<'_>,
    line: &ohl_line::Line,
    cases: &[crate::off_thread::Shared<model::Solved>],
) -> Vec<String> {
    let mut out = Vec::new();
    crate::scene::structures(&mut out, with, line, cases, 0, Some([1, 2, 3]));
    out.iter()
        .map(|p| format!("{:?} {:?}", p.anchor, p.points))
        .collect()
}

/// The structures of the branch beside, and of the line worked on.
fn beside_and_main(m: &model::Model) -> (Vec<String>, Vec<String>) {
    let o = &m.other_lines[0];
    let own = o.own_types.as_ref();
    (
        drawn(DrawnWith::branch(m, own), &o.line, &o.cases),
        drawn(DrawnWith::worked_on(m), &m.line, &m.cases),
    )
}

/// The branch beside solved in case `k` in the background, as the
/// application does (exit clause: a minute).
fn solve_beside(m: &mut model::Model, k: usize) {
    m.ensure_solved(k);
    let ctx = egui::Context::default();
    let start = std::time::Instant::now();
    while !m.other_lines[0].cases[k].ready {
        m.want_others(&[k], &ctx);
        m.poll_others();
        assert!(start.elapsed().as_secs() < 60, "not solved in a minute");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// **A branch beside is drawn with its own poles, structure models,
/// cross-sections and equipment** (before, with those of the line worked on),
/// and its structures of them are said to differ.
#[test]
fn a_branch_beside_is_drawn_with_its_own_poles_and_models() {
    let ex = root().join("examples/synthetic-line/Structures");
    let read = |f: &str| std::fs::read_to_string(ex.join(f)).unwrap();
    let changed = |text: &str, pairs: &[(&str, &str)]| {
        pairs.iter().fold(text.to_owned(), |t, (a, b)| {
            assert!(t.contains(a), "{a}");
            t.replace(a, b)
        })
    };
    let taller = changed(
        &read("steel-pole-30m.ohlp"),
        &[
            ("length = \"30 m\"", "length = \"34 m\""),
            (
                "ground_diameter = \"700 mm\"",
                "ground_diameter = \"1100 mm\"",
            ),
        ],
    );
    let kind = read("type-05.ohls");
    let version = kind.lines().find(|l| l.starts_with("version = ")).unwrap();
    let equipped = format!(
        "{}\n[[equipment]]\nlabel = \"Antenna\"\nat = [\"3 m\", \"0 m\", \"12 m\"]\n\
         weight = \"1.5 kN\"\nsize = [\"1 m\", \"2 m\", \"4 m\"]\n",
        kind.replacen(version, "version = 44", 1)
    );
    let (pole_file, t05) = ("steel-pole-30m.ohlp", "type-05.ohls");
    // type-02 drawn from a model beside it, and that model of a profile of
    // the library.
    let t02 = read("type-02.ohls");
    let (head, members) = t02.split_once("[[member]]").unwrap();
    let named = || {
        let head = changed(
            head,
            &[(
                "kind = \"other\"",
                "kind = \"other\"\nmodel = \"type-02-model.ohlfe\"",
            )],
        );
        ("structures", "type-02.ohls", head)
    };
    assert!(members.contains("[[member]]"));
    let model = read("type-02-model.ohlfe");
    let fe = |text: String| ("femodels", "type-02-model.ohlfe", text);
    let wider = changed(&model, &[("\"-2.330 m\"", "\"-2.530 m\"")]);
    let of_profile = || {
        let leg = ("section = \"leg\"", "section = \"EA-61x7\"");
        fe(changed(&model, &[leg]))
    };
    let profiles = root().join("libraries/sections/example-sections.ohlsec");
    let profiles = std::fs::read_to_string(profiles).unwrap();
    let larger = changed(&profiles, &[("h = \"61 mm\"", "h = \"91 mm\"")]);
    let sections = |text: &str| ("sections", "example-sections.ohlsec", text.to_owned());
    // (what the branch holds of its own, the files of both, its own, the type
    // whose structures differ for it)
    type Case = (&'static str, Vec<File>, File, &'static str);
    let cases: [Case; 5] = [
        ("pole", vec![], ("poles", pole_file, taller), "type-05"),
        ("model", vec![named()], fe(wider), "type-02"),
        (
            "cross-section",
            vec![named(), of_profile(), sections(&profiles)],
            sections(&larger),
            "type-02",
        ),
        (
            "equipment",
            vec![],
            ("structures", t05, equipped),
            "type-05",
        ),
        // Another text, the same type.
        (
            "words",
            vec![],
            ("structures", t05, kind.replace("e.g. T6", "e.g. another")),
            "",
        ),
    ];
    for (name, files, own, differ) in cases {
        let mut m = with_own_file(&format!("own-{name}"), &files, &[own]);
        m.show_line("phase 1").unwrap();
        let o = &m.other_lines[0];
        let of_type: std::collections::BTreeSet<String> = (o.line.structures.iter())
            .filter(|s| s.structure_type.as_deref() == Some(differ))
            .map(|s| s.id.clone())
            .collect();
        assert_eq!(of_type.is_empty(), differ.is_empty(), "{name}");
        assert_eq!(o.differs.structures, of_type, "{name}");
        assert!(o.differs.sections.is_empty(), "{name}");
        // Compared again after an edit of the line worked on: as before.
        let again = crate::own_types::differences(
            &m.line,
            &o.line,
            &o.cables_changed,
            o.own_types.as_ref(),
            m.types.as_ref().map(|t| &t.0),
        );
        assert_eq!(again, o.differs, "{name}");
        solve_beside(&mut m, 0);
        // Drawn beside as when it is the line worked on.
        let (beside, main) = beside_and_main(&m);
        assert_eq!(beside != main, !differ.is_empty(), "{name}");
        // The layer draws what differs, no more.
        let layer = crate::scene::prims(&m, crate::scene::Layer::OtherLines, 0);
        assert_eq!(layer.is_empty(), differ.is_empty(), "{name}");
        m.other_lines.clear();
        switch(&mut m, "phase 1");
        let worked_on = drawn(DrawnWith::worked_on(&m), &m.line, &m.cases);
        assert_eq!(beside.len(), worked_on.len(), "{name}");
        assert!(beside == worked_on, "{name}");
    }
}

/// Legs chosen one by one on the branch only: its tower drawn on them, of a
/// type both share and of one the branch has a model of its own of.
#[test]
fn a_branch_beside_is_drawn_on_its_own_legs() {
    let ex = root().join("examples/synthetic-line/Structures");
    let t02 = std::fs::read_to_string(ex.join("type-02.ohls")).unwrap();
    let set = "[[leg_extension]]\nname = \"+1.0\"\ndz = \"1 m\"\n\n[[node]]";
    let version = t02.lines().find(|l| l.starts_with("version = ")).unwrap();
    let t02 = (t02.replacen(version, "version = 40", 1)).replacen("[[node]]", set, 1);
    let file = |text: &str| ("structures", "type-02.ohls", text.to_owned());
    let wider = t02.replace("\"-2.330 m\"", "\"-2.530 m\"");
    assert_ne!(wider, t02);
    for (name, own) in [("shared", vec![]), ("own", vec![file(&wider)])] {
        let mut m = with_own_file(&format!("own-legs-{name}"), &[file(&t02)], &own);
        switch(&mut m, "phase 1");
        let mut s = m.stored_line().unwrap().structure("T2").unwrap().clone();
        s.legs = [("A".to_owned(), "+1.0".to_owned())].into();
        m.apply(
            "legs",
            ohl_session::Command::Put {
                kind: ohl_session::Kind::Structure,
                id: "T2".into(),
                value: serde_json::to_value(&s).unwrap(),
                ord: None,
            },
        )
        .unwrap();
        switch(&mut m, "main");
        m.show_line("phase 1").unwrap();
        assert!(m.other_lines[0].differs.structures.contains("T2"));
        assert_eq!(m.other_lines[0].own_types.is_some(), !own.is_empty());
        solve_beside(&mut m, 0);
        let (beside, main) = beside_and_main(&m);
        assert!(beside != main, "{name}");
        m.other_lines.clear();
        switch(&mut m, "phase 1");
        let worked_on = drawn(DrawnWith::worked_on(&m), &m.line, &m.cases);
        assert!(beside == worked_on, "{name}");
        // (Its leg is there: the lowest point 1 m under the others' feet.)
        let low = |m: &model::Model, id: &str| {
            let s = m.line.structure(id).unwrap();
            crate::scene::placed_members(&m.bodies, &m.type_versions(), s)
                .iter()
                .flat_map(|(_, p)| p.iter().map(|q| q[2]))
                .fold(f64::INFINITY, f64::min)
                - s.position[2]
        };
        let lower = low(&m, "T4") - low(&m, "T2");
        assert!((lower - 1.0).abs() < 1e-9, "{name}: {lower}");
    }
}

/// **A branch's strings are drawn to its own clamps** (before, to those of
/// the line worked on, without a word), and as given while the branch is not
/// solved in the case shown.
#[test]
fn a_branchs_strings_are_drawn_to_its_own_clamps() {
    let mut m = typed_project("branch-strings");
    branched(&mut m);
    switch(&mut m, "phase 1");
    let p = m.line.structure("T2").unwrap().position;
    m.apply(
        "shift",
        ohl_session::Command::MoveStructure {
            id: "T2".into(),
            position: [p[0] + 3.0, p[1], p[2]],
        },
    )
    .unwrap();
    switch(&mut m, "main");
    m.show_line("phase 1").unwrap();
    // The ends of the lines drawn of the branch, whole or what differs.
    let ends = |m: &model::Model| -> Vec<[f64; 3]> {
        (crate::scene::prims(m, crate::scene::Layer::OtherLines, 0).iter())
            .filter(|p| !p.filled)
            .flat_map(|p| p.points.iter().copied())
            .collect()
    };
    let has = |ends: &[[f64; 3]], q: [f64; 3]| {
        (ends.iter()).any(|x| (0..3).all(|k| (x[k] - q[k]).abs() < 1e-6))
    };
    // The bottoms of T2's strings in `cases`, of `line`.
    let clamps = |line: &ohl_line::Line, solved: &model::Solved| -> Vec<[f64; 3]> {
        (solved.shapes.iter())
            .flat_map(|s| {
                let sec = line.section_by_id(&s.section).unwrap();
                let at = sec.points.iter().zip(&s.strings);
                at.filter(|(p, _)| p.structure == "T2")
                    .flat_map(|(_, x)| x.iter().map(|x| x.bottom))
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    m.ensure_solved(0);
    let theirs = clamps(&m.line, &m.cases[0]);
    assert!(!theirs.is_empty());
    // Not solved yet: as the branch gives them.
    let before = ends(&m);
    let t2 = m.other_lines[0].line.structure("T2").unwrap().clone();
    for x in &t2.strings {
        assert!(has(&before, t2.wire(&x.wire).unwrap().position));
    }
    solve_beside(&mut m, 0);
    let o = &m.other_lines[0];
    let own = clamps(&o.line, &o.cases[0]);
    assert_eq!(own.len(), theirs.len());
    for whole in [false, true] {
        m.other_lines_whole = whole;
        let now = ends(&m);
        for (own, theirs) in own.iter().zip(&theirs) {
            assert!(has(&now, *own), "{own:?} ({whole})");
            assert!(!has(&now, *theirs), "{theirs:?} ({whole})");
            assert!(!has(&before, *theirs), "{theirs:?} (not solved)");
        }
    }
    let (beside, main) = beside_and_main(&m);
    assert!(beside != main);
    m.other_lines.clear();
    switch(&mut m, "phase 1");
    let worked_on = drawn(DrawnWith::worked_on(&m), &m.line, &m.cases);
    assert!(beside == worked_on);
}

/// **Each section drawn in its own case**: that case is solved for the line
/// worked on alone, so a branch beside is drawn in the case shown for the whole
/// line, its wires and its strings, and it is said (before 2027-01-01 nothing
/// was drawn of such a section, without a word).
#[test]
fn a_branch_beside_is_drawn_where_sections_have_a_case_of_their_own() {
    let mut m = typed_project("branch-own-case");
    for (id, t) in [("S1", 21.0), ("S2", 26.5)] {
        m.set_display(id, Vec::new(), Some(t)).unwrap();
    }
    branched(&mut m);
    switch(&mut m, "phase 1");
    let p = m.line.structure("T2").unwrap().position;
    m.apply(
        "shift",
        ohl_session::Command::MoveStructure {
            id: "T2".into(),
            position: [p[0] + 3.0, p[1], p[2]],
        },
    )
    .unwrap();
    switch(&mut m, "main");
    m.show_line("phase 1").unwrap();
    solve_beside(&mut m, 0);
    let wires = |m: &model::Model| -> Vec<Vec<[f64; 3]>> {
        (crate::scene::prims(m, crate::scene::Layer::OtherLines, 0).into_iter())
            .filter(|p| !p.filled)
            .map(|p| p.points)
            .collect()
    };
    let as_whole = wires(&m);
    assert_eq!(crate::own_case::beside_note(&m), None);
    // Each in its own case, solved for the line worked on.
    m.cases_shown = model::CasesShown::PerSection;
    let ctx = egui::Context::default();
    let start = std::time::Instant::now();
    while m.own.solve.is_none() {
        m.want_own(&ctx);
        m.poll_own();
        assert!(start.elapsed().as_secs() < 60, "not solved in a minute");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!m.own_stand_in());
    assert_eq!(m.section_cases("S1", 0), [crate::own_case::OWN_CASE]);
    assert_eq!(m.section_cases_beside("S1", 0), [0]);
    let now = wires(&m);
    for shape in &m.other_lines[0].cases[0].shapes {
        if shape.section == "S1" || shape.section == "S2" {
            for span in &shape.spans {
                assert!(now.contains(&span.points), "{}", shape.section);
            }
        }
    }
    assert!(now == as_whole);
    let name = m.case_name(0);
    let note = crate::structure_reference::solving_note(&m).unwrap();
    assert!(
        note.contains("Of the lines beside") && note.contains(&format!("\"{name}\"")),
        "{note}"
    );
    // No line beside: nothing to say.
    m.other_lines.clear();
    assert_eq!(crate::own_case::beside_note(&m), None);
}

/// **The line worked on drawn deflected** (its reference state in use) does
/// not draw a branch's structures of the same names deflected: a branch is
/// drawn with its structures as drawn ([`model::OTHER_LINE_AS_DRAWN`]).
#[test]
fn a_branch_beside_is_not_drawn_deflected() {
    let mut m = typed_project("branch-deflected");
    branched(&mut m);
    m.show_line("phase 1").unwrap();
    solve_beside(&mut m, 0);
    let (before, main) = beside_and_main(&m);
    assert!(before == main);
    let t2 = m.line.structure("T2").unwrap().clone();
    let body = crate::scene::drawn_body(&m.bodies, &m.type_versions(), &t2).unwrap();
    let joints = (body.made().members.iter())
        .flat_map(|x| x.points.iter().map(|p| (*p, [0.05 * p[2], 0.0, 0.0])))
        .collect();
    let bent = body
        .made()
        .deflected(&ohl_structures_fe::drawn::BodyDeflection {
            joints,
            pole: Vec::new(),
        });
    m.bodies = std::sync::Arc::new(m.bodies.with_placed([("T2".to_owned(), bent)].into()));
    let (beside, deflected) = beside_and_main(&m);
    assert!(deflected != main, "the line worked on is drawn deflected");
    assert!(beside == before, "the branch as drawn");
}
