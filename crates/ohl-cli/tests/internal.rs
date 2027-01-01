// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl internal` on the typed example line with an INVENTED rule (a
//! distance no real code is taken from): the structures of type-02 (level
//! 3, members without profiles: to their centre lines) checked against
//! their members, T6 against its hollow pole (the example's wire point
//! sits on the pole's axis at its top: in its hole, the wires through
//! its wall — failing), every structure without a body
//! listed as not checked; the smallest margin first; a rule file without
//! internal rules refused.

use std::path::Path;
use std::process::Command;

mod common;
use common::example;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn ohl_internal_checks_the_structures_with_a_body() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-internal-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("internal.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    let csv = dir.join("i.csv");
    let run = |rules: &Path| {
        Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("internal")
            .arg(example("synthetic-line-typed.ohl.json"))
            .arg("--structures")
            .arg(example("Structures"))
            .arg("--weather")
            .arg(example("weather-cases.ohlwc"))
            .arg("--rules")
            .arg(rules)
            .arg("--csv")
            .arg(&csv)
            .output()
            .unwrap()
    };
    let out = run(&rules);
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{text}\n{err}");
    assert!(
        text.contains("NOT CHECKED, NOT ON THE SAFE SIDE: T1:"),
        "{text}"
    );
    assert!(
        !text.contains("NOT CHECKED, NOT ON THE SAFE SIDE: T2:"),
        "{text}"
    );
    let table = std::fs::read_to_string(&csv).unwrap();
    // (Then a row for each structure and each note of what is not checked.)
    let checked = |r: &&str| !r.contains(",not checked,");
    let rows: Vec<&str> = table.lines().skip(1).filter(checked).collect();
    let row = |r: &str| r.starts_with("not checked: ") && r.contains(",T1,");
    assert!(table.lines().any(row), "{table}");
    assert!(!rows.is_empty(), "{text}");
    // Only the level-3 structures, the case the rule names.
    let at = |r: &str, s: &str| r.contains(&format!(",{s},"));
    assert!(
        rows.iter()
            .all(|r| at(r, "T2") || at(r, "T4") || at(r, "T6")),
        "{table}"
    );
    assert!(
        text.contains("members measured to their centre lines"),
        "{text}"
    );
    assert!(rows.iter().all(|r| r.contains(",everyday,")));
    // The smallest margin first; the lattice towers' wires clear of their
    // members, T6's wire point in its pole's hole (0.17 m from its inner
    // wall), its wires through the wall (below 0).
    let margin = |r: &str| r.split(',').nth(7).unwrap().parse::<f64>().unwrap();
    assert!(rows.windows(2).all(|w| margin(w[0]) <= margin(w[1])));
    let distance = |r: &str| r.split(',').nth(5).unwrap().parse::<f64>().unwrap();
    for r in &rows {
        if at(r, "T6") {
            assert!(r.contains(",pole,") && r.contains(",fail,"), "{r}");
            assert!(distance(r) < 0.5, "{r}");
            if r.contains(" span ") {
                assert!(distance(r) <= 0.0, "{r}");
            }
        } else {
            assert!(distance(r) > 0.0 && r.contains(",centre line,"), "{r}");
        }
    }
    // The insulation condition (2026-11-11). The example's system gives no
    // level: it is high. A rule for high insulation checks it, its rows
    // naming the condition; a rule for low insulation alone takes none of
    // its parts, and the circuit is said not checked.
    let conditioned = |level: &str| {
        let file = dir.join(format!("internal-{level}.ohlr"));
        std::fs::write(
            &file,
            format!(
                "format = \"ohl-clearance-rules\"\nversion = 2\nname = \"invented\"\n\
                 [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\n\
                 insulation = \"{level}\"\ndistance = \"0.5 m\"\n"
            ),
        )
        .unwrap();
        let out = run(&file);
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            std::fs::read_to_string(&csv).unwrap(),
        )
    };
    let (said, high) = conditioned("high");
    assert!(!said.contains("no internal rule"), "{said}");
    let high_rows: Vec<&str> = high.lines().skip(1).filter(checked).collect();
    assert_eq!(high_rows.len(), rows.len());
    assert!(
        high_rows
            .iter()
            .all(|r| r.starts_with("invented 0.5 m (insulation high),")),
        "{high}"
    );
    let (said, low) = conditioned("low");
    assert_eq!(low.lines().filter(checked).count(), 1, "{low}");
    let row = "not checked: no internal rule for Example 1 (insulation high)";
    assert!(low.contains(row), "{low}");
    assert!(
        said.contains(
            "NOT CHECKED, NOT ON THE SAFE SIDE: no internal rule for Example 1 (insulation high)"
        ),
        "{said}"
    );
    // A rule file without internal rules: refused (status 2).
    let out = run(&example("clearance-rules.ohlr"));
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no [[internal_rule]]"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The volumes on the strings: T2 of the typed example given its own
/// string S1 labelled with the example's INVENTED single string with
/// volumes (examples/synthetic-line/Insulators), its corona ring
/// overridden as insulated (left out) and its tower-side horn as a longer
/// one (INVENTED); `ohl internal --insulators …` reports a row per
/// electrified shape, the line-side horn 1.15 m from the tower-side one.
#[test]
fn ohl_internal_reports_the_volumes_on_the_strings() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-internal-shapes-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap(),
    )
    .unwrap();
    let t2 = line["structures"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["id"] == "T2")
        .unwrap();
    // Its own wire point W1 (set 1: it replaces the type's, placed again
    // from the string) and string S1.
    let at = t2["position"].clone();
    t2["wires"] = serde_json::json!([{
        "label": "W1", "set": 1,
        "position": [at[0], at[1], at[2].as_f64().unwrap() + 26.5]
    }]);
    t2["strings"] = serde_json::json!([{
        "label": "S1", "top": "A1", "wire": "W1", "length": 3.5, "weight": 900.0,
        "insulator": "invented-i-volumes",
        "shapes": [{"name": "corona ring", "kind": "sphere", "state": "insulated",
                    "at_fraction": 1.0, "diameter": 0.3},
                   {"name": "tower-side horn", "kind": "cylinder", "state": "grounded",
                    "at": 1.0, "diameter": 0.02, "length": 2.0, "offset_across": 0.25}]
    }]);
    let file = dir.join("typed-with-volumes.ohl.json");
    std::fs::write(&file, serde_json::to_string_pretty(&line).unwrap()).unwrap();
    let rules = dir.join("internal.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    let csv = dir.join("i.csv");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("internal")
        .arg(&file)
        .arg("--structures")
        .arg(example("Structures"))
        .arg("--insulators")
        .arg(example("Insulators"))
        .arg("--weather")
        .arg(example("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(&rules)
        .arg("--csv")
        .arg(&csv)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.code().is_some_and(|c| c <= 1), "{text}\n{err}");
    let table = std::fs::read_to_string(&csv).unwrap();
    let row = |part: &str| {
        table
            .lines()
            .find(|r| r.contains(&format!(",T2,{part},")))
            .unwrap_or_else(|| panic!("{part} not in\n{table}"))
    };
    // The line-side horn (3.15 m to 3.45 m below the top) nearest the
    // tower-side horn as overridden (down to 2 m, the same offset).
    let horn = row("string S1 line-side horn");
    assert!(horn.contains(",shape string S1 tower-side horn,"), "{horn}");
    assert!(
        horn.contains(",1.150,") && horn.contains(",surface,"),
        "{horn}"
    );
    row("string S1 clamp");
    assert!(!table.contains("corona ring"), "{table}");
    assert!(text.contains("string S1 line-side horn"), "{text}");
    assert!(text.contains("shape string S1 tower-side horn"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A line saved with a string of T2's own that lost the horn its type gives
/// it (before 2026-12-27): said NOT ON THE SAFE SIDE; the type's own string:
/// nothing said of it.
#[test]
fn ohl_internal_says_a_string_without_its_types_shapes() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-internal-lost-{}", std::process::id())),
    );
    let types = dir.join("Structures");
    std::fs::create_dir_all(&types).unwrap();
    for e in std::fs::read_dir(example("Structures")).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, types.join(p.file_name().unwrap())).unwrap();
    }
    let p = types.join("type-02.ohls");
    let string =
        "label = \"S1\"\ntop = \"A1\"\nwire = \"W1\"\nlength = \"3.500 m\"\nweight = \"900.0 N\"\n";
    let horn = "[[string.shape]]\nname = \"horn\"\nkind = \"sphere\"\nstate = \"electrified\"\n\
                at_fraction = 1.0\ndiameter = \"0.3 m\"\n";
    let text = std::fs::read_to_string(&p).unwrap();
    assert_eq!(text.matches(string).count(), 1);
    std::fs::write(&p, text.replacen(string, &format!("{string}{horn}"), 1)).unwrap();
    let text = std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rules = dir.join("internal.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    let run = |line: &serde_json::Value| {
        let file = dir.join("line.ohl.json");
        std::fs::write(&file, line.to_string()).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("internal")
            .arg(&file)
            .arg("--structures")
            .arg(&types)
            .arg("--weather")
            .arg(example("weather-cases.ohlwc"))
            .arg("--rules")
            .arg(&rules)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.code().is_some_and(|c| c <= 1), "{text}\n{err}");
        text
    };
    let lost = "NOT ON THE SAFE SIDE: T2: 1 string(s) of its own without the shapes structure \
                type type-02 gives them: S1 (horn)";
    let text = run(&line);
    assert!(
        !text.contains("without the shapes structure type"),
        "{text}"
    );
    let t2 = line["structures"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["id"] == "T2")
        .unwrap();
    let at = t2["position"].clone();
    t2["wires"] = serde_json::json!([{
        "label": "W1", "set": 1,
        "position": [at[0], at[1], at[2].as_f64().unwrap() + 26.5]
    }]);
    t2["strings"] = serde_json::json!([
        {"label": "S1", "top": "A1", "wire": "W1", "length": 3.5, "weight": 900.0}
    ]);
    let text = run(&line);
    assert!(text.contains(lost), "{text}");
}

/// A type with equipment: the command and its report measure to its box and
/// name it, and say once what is not known of it, with the structures of the
/// type. Without equipment nothing is said of it.
#[test]
fn ohl_internal_measures_to_the_equipment() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-internal-equipment-{}", std::process::id())),
    );
    let types = dir.join("Structures");
    std::fs::create_dir_all(&types).unwrap();
    for e in std::fs::read_dir(example("Structures")).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, types.join(p.file_name().unwrap())).unwrap();
    }
    let rules = dir.join("internal.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    // A jumper between the suspension strings of T2, its load estimated.
    let line = std::fs::read_to_string(example("synthetic-line-typed.ohl.json")).unwrap();
    let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
    for end in ["from", "to"] {
        line["jumpers"][0][end]["structure"] = "T2".into();
    }
    line["jumpers"][0]["from"]["set"] = 11.into();
    // (It joins them: one phase.)
    line["sections"][1]["phase_label"] = line["sections"][0]["phase_label"].clone();
    let file = dir.join("l.ohl.json");
    std::fs::write(&file, line.to_string()).unwrap();
    let run = |command: &[&str], out: &str| {
        let out = dir.join(out);
        let done = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(command)
            .arg(&file)
            .arg("--structures")
            .arg(&types)
            .arg("--library")
            .arg(example("../../libraries/cables"))
            .arg("--weather")
            .arg(example("weather-cases.ohlwc"))
            .arg("--rules")
            .arg(&rules)
            .arg(if command.len() == 1 {
                "--csv"
            } else {
                "--html"
            })
            .arg(&out)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&done.stdout).into_owned();
        let err = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.code().is_some_and(|c| c != 2), "{text}\n{err}");
        (text, std::fs::read_to_string(&out).unwrap())
    };
    let check = || run(&["internal"], "i.csv");
    let report = || run(&["report", "internal"], "r.html").1;
    let (text, table) = check();
    assert!(!text.contains("equipment "), "{text}");
    assert!(!report().contains("equipment "));

    let p = types.join("type-02.ohls");
    let own = std::fs::read_to_string(&p).unwrap();
    let version = own.lines().find(|l| l.starts_with("version = ")).unwrap();
    let own = own.replacen(version, "version = 44", 1);
    // Just below the wire points, 26.5 m up: nearer to the wires than any
    // member is.
    let piece = "[[equipment]]\nlabel = \"Antenna\"\nat = [\"6 m\", \"3 m\", \"25 m\"]\n\
                 size = [\"1 m\", \"2 m\", \"1 m\"]\n";
    std::fs::write(&p, format!("{own}\n{piece}")).unwrap();
    let said = "NOT ON THE SAFE SIDE: the equipment on 2 structure(s) is measured to as earthed \
                solids, as the members are: type type-02 (Antenna) on T2, T4. Left out: ";
    let (with, boxed) = check();
    assert_eq!(with.matches(said).count(), 1, "{with}");
    // Beside the note on the clamps whose jumpers are only estimated.
    let jumpers = "the jumpers' loads on them are estimated";
    assert_eq!(text.matches(jumpers).count(), 1, "{text}");
    assert_eq!(with.matches(jumpers).count(), 1, "{with}");
    // A row less far than before, to the box's surface; never one farther.
    let rows = |t: &str| -> std::collections::BTreeMap<String, (f64, String)> {
        (t.lines().skip(1))
            .filter(|l| !l.contains(",not checked,"))
            .map(|l| {
                let c: Vec<&str> = l.split(',').collect();
                (
                    c[..4].join(","),
                    (c[5].parse().unwrap(), format!("{},{}", c[4], c[8])),
                )
            })
            .collect()
    };
    let (before, after) = (rows(&table), rows(&boxed));
    assert!(before.keys().eq(after.keys()));
    let mut nearer = 0;
    for (k, (d, to)) in &after {
        assert!(*d <= before[k].0, "{k}");
        if to == "equipment Antenna,surface" {
            assert!(*d < before[k].0, "{k}");
            nearer += 1;
        } else {
            assert_eq!((d, to), (&before[k].0, &before[k].1), "{k}");
        }
    }
    assert!(nearer > 0, "{boxed}");
    let page = report();
    assert!(page.contains("the equipment on 2 structure(s) is measured to"));
    assert!(page.contains("equipment Antenna"));
    assert!(page.contains("loads on them are estimated"));
}
