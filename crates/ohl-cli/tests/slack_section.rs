// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The string and tension checks and the structure loads of a section whose
//! solve lost some of its wire (2026-12-29): NOT CHECKED, with the way out,
//! and no pass; the line parameters, the fields, the shielding, the ice
//! shedding and an edit of a project have it as not solved too (2026-12-30).
//! S1 of the INVENTED example, strung with 2 000 N.

mod common;
use common::{example, ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn its_strings_tensions_and_loads_are_not_checked() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-section-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let file = |blocks| {
        let mut line = line.clone();
        line.solver.blocks = blocks;
        std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
    };
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write(
        "w.ohlwc",
        "[[case]]\nname = \"still\"\ntemperature = \"15 °C\"\n",
    );
    write(
        "r.ohlr",
        "[[tension_rule]]\nname = \"half\"\nfactor = 0.9\n\n\
         [[string_rule]]\nname = \"swing\"\nmax_swing_deg = 89.0\n",
    );
    let cables = root().join("libraries/cables").display().to_string();
    let run = |check: &str| {
        let mut args = vec![
            check,
            "l.ohl.json",
            "--weather",
            "w.ohlwc",
            "--library",
            &cables,
        ];
        args.extend(["--rules", "r.ohlr"]);
        let out = ohl_in(&dir, &args);
        (out.status.code(), text(&out))
    };
    for check in ["tensions", "strings"] {
        file(ohl_line::InTheBlocks::Sheaves);
        let (status, said) = run(check);
        assert_ne!(status, Some(0), "{check}: {said}");
        let named = |l: &str| {
            l.contains("NOT CHECKED")
                && l.contains("section S1 not solved")
                && l.contains("Simplified (equal H) solves it")
        };
        assert!(said.lines().any(named), "{check}: {said}");
        file(ohl_line::InTheBlocks::EqualH);
        let (_, said) = run(check);
        assert!(!said.contains("not solved"), "{check}: {said}");
    }
}

/// `args` run on the example's line `file`, its first section strung slack,
/// with the sheaves and with the simplified model: the exit status and the
/// lines that name S1 as not solved.
fn both(dir: &std::path::Path, file: &std::path::Path, args: &[&str]) -> [(i32, String); 2] {
    let mut line = ohl_line::Line::load(file).unwrap();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    [
        ohl_line::InTheBlocks::Sheaves,
        ohl_line::InTheBlocks::EqualH,
    ]
    .map(|blocks| {
        line.solver.blocks = blocks;
        std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
        let out = ohl_in(dir, args);
        let said = text(&out);
        let named = (said.lines())
            .filter(|l| l.contains("S1") && l.contains(" of wire are missing in it"))
            .collect::<Vec<_>>()
            .join("\n");
        (out.status.code().unwrap(), named)
    })
}

#[test]
fn its_field_its_shielding_and_its_ice_jump_are_not_checked() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-others-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let cables = root().join("libraries/cables").display().to_string();
    let weather = example("weather-cases.ohlwc").display().to_string();
    let line = example("synthetic-line.ohl.json");
    let shielded = root().join("examples/lightning/shielded-line.ohl.json");
    std::fs::write(
        dir.join("r.ohlr"),
        "[[ice_shedding_rule]]\nname = \"jump\"\ncases = [\"glaze ice\"]\n\
         distance = \"0.01 m\"\n\n[[lightning_rule]]\nname = \"rule\"\n\
         cases = [\"max temperature\"]\nmethod = \"angle\"\nouter_angle = 89.0\n\
         inner_angle = 89.0\n",
    )
    .unwrap();
    let checks: [(&str, &std::path::Path, &[&str], i32); 5] = [
        ("parameters", &line, &["electrical", "parameters"], 0),
        (
            "magnetic",
            &line,
            &[
                "electrical",
                "magnetic",
                "--two-d",
                "--current",
                "*=1",
                "--limit",
                "1000",
            ],
            3,
        ),
        (
            "electric",
            &line,
            &["electrical", "electric", "--two-d", "--limit", "1000"],
            3,
        ),
        (
            "lightning",
            &shielded,
            &["lightning", "--rules", "r.ohlr"],
            3,
        ),
        ("ice", &line, &["ice-shedding", "--rules", "r.ohlr"], 3),
    ];
    for (name, file, args, status) in checks {
        let mut args = args.to_vec();
        let at = if args[0] == "electrical" { 2 } else { 1 };
        args.insert(at, "l.ohl.json");
        args.extend(["--library", &cables]);
        if at == 1 {
            args.extend(["--weather", &weather]);
        }
        let [(slack, named), (simplified, none)] = both(&dir, file, &args);
        assert_eq!(slack, status, "{name}: {named}");
        assert!(named.contains("Simplified (equal H) solves it"), "{name}");
        // (So slack, its wire lies in the ground: no charge there, not all
        // checked either.)
        let then = if name == "electric" { 3 } else { 0 };
        assert_eq!((simplified, none.as_str()), (then, ""), "{name}");
    }
}

/// The line parameters without it are NOT ALL CHECKED, in the words of the
/// window, printed and in the CSV; with it they say nothing of it.
#[test]
fn the_line_parameters_say_that_they_are_short_of_it() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-parameters-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let cables = root().join("libraries/cables").display().to_string();
    let mut line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    for (blocks, left_out) in [
        (ohl_line::InTheBlocks::Sheaves, true),
        (ohl_line::InTheBlocks::EqualH, false),
    ] {
        line.solver.blocks = blocks;
        std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
        let given = ["--library", &cables, "--csv", "p.csv"];
        let args = [&["electrical", "parameters", "l.ohl.json"][..], &given].concat();
        let said = text(&ohl_in(&dir, &args));
        let written = std::fs::read_to_string(dir.join("p.csv")).unwrap();
        for (what, text) in [("printed", said), ("CSV", written)] {
            let words = "NOT ALL CHECKED: wires are missing from the line parameters: 1 section";
            let n = text.lines().filter(|l| l.contains(words)).count();
            assert_eq!(n, usize::from(left_out), "{what}: {text}");
            assert!(!text.contains(": not solved, left out"), "{what}: {text}");
        }
    }
}

/// The lines printed at calculation level 3 name it, with no change of its
/// tension and sag (2026-12-30: those of too little wire were printed).
#[test]
fn it_has_no_tension_at_calculation_level_three() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-level-{}", std::process::id())),
    );
    let types = dir.join("Structures");
    std::fs::create_dir_all(&types).unwrap();
    for f in std::fs::read_dir(example("Structures")).unwrap() {
        let f = f.unwrap();
        if f.path().is_file() {
            std::fs::copy(f.path(), types.join(f.file_name())).unwrap();
        }
    }
    let mut line = ohl_line::Line::load(&example("synthetic-line-typed.ohl.json")).unwrap();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let wind = "[[case]]\nname = \"wind\"\ntemperature = \"15 °C\"\nwind_pressure = \"600 Pa\"\n";
    std::fs::write(dir.join("w.ohlwc"), wind).unwrap();
    let args = "line l.ohl.json --weather w.ohlwc --calculation-level 3";
    let args: Vec<&str> = args.split(' ').collect();
    for blocks in [
        ohl_line::InTheBlocks::Sheaves,
        ohl_line::InTheBlocks::EqualH,
    ] {
        line.solver.blocks = blocks;
        std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
        let said = text(&ohl_in(&dir, &args));
        let (_, level) = said.split_once("largest H change").expect(&said);
        let lost = blocks == ohl_line::InTheBlocks::Sheaves;
        assert_ne!(
            level.lines().any(|l| l.starts_with("    S1 ")),
            lost,
            "{said}"
        );
        let named = "    section S1 not solved: no usable solution";
        assert_eq!(said.contains(named), lost, "{said}");
        let note = "The structures' deflection with section S1 short of wire";
        assert_eq!(said.contains(note), lost, "{said}");
    }
}

/// `ohl project apply --solve` names it.
#[test]
fn an_edit_that_makes_it_so_says_it() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-edit-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = example("synthetic-line.ohl.json");
    let args = [
        "project",
        "import",
        file.to_str().unwrap(),
        "--into",
        "p.ohl",
    ];
    let made = ohl_in(&dir, &[&args[..], &["--user", "ana"]].concat());
    assert!(made.status.success(), "{}", text(&made));
    let mut s1 = ohl_line::Line::load(&file).unwrap().sections.swap_remove(0);
    s1.stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let command = serde_json::json!({
        "op": "put", "kind": "section", "id": "S1", "value": s1, "ord": null
    });
    let command = command.to_string();
    let args = [
        "project", "apply", "p.ohl", "--user", "ana", &command, "--solve",
    ];
    let said = text(&ohl_in(&dir, &args));
    assert!(said.contains("; 1 sections fail to solve"), "{said}");
    assert!(
        said.contains("  section S1 not solved: no usable solution"),
        "{said}"
    );
}
