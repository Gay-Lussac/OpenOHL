// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The reference state of the structures on the command line (plan of
//! 2026-11-15, phase 5b): `ohl line --solve-reference` solves and saves
//! one; `ohl tensions` on the saved line takes the structures as
//! deflected there (said), `--structure-reference ignore` the structures
//! as drawn (said, the line's own results); an edited line's state is out
//! of date and not used (said).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn ex() -> PathBuf {
    root().join("examples/synthetic-line")
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// `ohl tensions` on `line` with the example's weather, rules and types.
fn tensions(line: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("tensions")
        .arg(line)
        .arg("--weather")
        .arg(ex().join("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(ex().join("tension-rules.ohlr"))
        .arg("--structures")
        .arg(ex().join("Structures"))
        .args(extra)
        .output()
        .unwrap()
}

/// The table's rows.
fn rows(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.ends_with("pass") || l.ends_with("FAIL"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn solved_saved_used_ignored_and_stale() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-reference-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("with-reference.ohl.json");
    let solve = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("line")
        .arg(ex().join("synthetic-line-typed.ohl.json"))
        .arg("--weather")
        .arg(ex().join("weather-cases.ohlwc"))
        .arg("--case")
        .arg("everyday")
        .arg("--structures")
        .arg(ex().join("Structures"))
        .arg("--solve-reference")
        .arg("high wind")
        .arg("--save-reference")
        .arg(&saved)
        .output()
        .unwrap();
    let said = text(&solve);
    assert!(solve.status.success(), "{said}");
    for s in [
        "reference case \"high wind\" solved at calculation level 3",
        "T6: largest move",
        "T1 as drawn: ",
        "structures as deflected in case \"high wind\" (calculation level 3)",
    ] {
        assert!(said.contains(s), "{s}: {said}");
    }
    let file = std::fs::read_to_string(&saved).unwrap();
    assert!(file.contains("\"version\": 22"), "{}", &file[..200]);

    // Used by default, said; ignored on asking, said; the rows differ.
    let used = tensions(&saved, &[]);
    let used_text = text(&used);
    assert!(
        used_text.contains("structures as deflected in case \"high wind\""),
        "{used_text}"
    );
    let ignored = tensions(&saved, &["--structure-reference", "ignore"]);
    let ignored_text = text(&ignored);
    assert!(
        ignored_text.contains("structures as drawn (ignored by --structure-reference ignore)"),
        "{ignored_text}"
    );
    let plain = tensions(&ex().join("synthetic-line-typed.ohl.json"), &[]);
    assert_eq!(rows(&ignored_text), rows(&text(&plain)));
    assert_ne!(rows(&used_text), rows(&ignored_text), "{used_text}");

    // An edited line: out of date, not used, said.
    let mut v: serde_json::Value = serde_json::from_str(&file).unwrap();
    let o = &mut v["structures"][1]["orientation_deg"];
    *o = serde_json::json!(o.as_f64().unwrap_or(0.0) + 1.0);
    let edited = dir.join("edited.ohl.json");
    std::fs::write(&edited, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let stale = tensions(&edited, &[]);
    let stale_text = text(&stale);
    assert!(
        stale_text.contains("out of date (the line changed since it was solved)"),
        "{stale_text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reference of each section's own case on the command line (decided
/// 2026-12-06): the sections' own conditions saved with the line (a
/// display case, a display temperature), `ohl line PROJECT
/// --solve-reference "each section's own case" --keep-reference USER`
/// keeps the state in the project by one logged command; read again, the
/// state is current (its conditions formed from the line as solved).
#[test]
fn each_sections_own_case_solved_and_kept_in_a_project() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-each-section-keep-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The example line with its sections' own conditions.
    let mut v: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(ex().join("synthetic-line-typed.ohl.json")).unwrap(),
    )
    .unwrap();
    v["sections"][0]["display_cases"] = serde_json::json!(["high wind"]);
    v["sections"][1]["display_temperature_c"] = serde_json::json!(26.5);
    v["sections"][2]["display_cases"] = serde_json::json!(["max temperature"]);
    v["sections"][2]["display_temperature_c"] = serde_json::json!(60.0);
    let line = dir.join("own.ohl.json");
    std::fs::write(&line, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let project = dir.join("p.ohl");
    let import = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["project", "import"])
        .arg(&line)
        .arg("--into")
        .arg(&project)
        .args(["--user", "ana"])
        .output()
        .unwrap();
    assert!(import.status.success(), "{}", text(&import));
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("line")
            .arg(&project)
            .arg("--weather")
            .arg(ex().join("weather-cases.ohlwc"))
            .arg("--case")
            .arg("everyday")
            .arg("--structures")
            .arg(ex().join("Structures"))
            .args(extra)
            .output()
            .unwrap()
    };
    let solve = run(&[
        "--solve-reference",
        "each section's own case",
        "--keep-reference",
        "ana",
    ]);
    let said = text(&solve);
    assert!(solve.status.success(), "{said}");
    for s in [
        "reference each section's own case (3 different cases) solved at calculation level 3",
        "reference state kept in ",
        "as ana; undo it like any edit",
        "structures as deflected in each section's own case (3 different cases)",
    ] {
        assert!(said.contains(s), "{s}: {said}");
    }
    // In the project: the state with each section's conditions.
    let s = ohl_session::Session::open_read_only(&project).unwrap();
    let kept = s.export();
    let r = kept.reference.as_ref().expect("kept");
    assert!(r.each_section);
    let state = r.state.as_ref().unwrap();
    assert_eq!(state.sections["S1"], "high wind");
    assert_eq!(state.sections["S2"], "still air at 26.5 °C");
    assert_eq!(state.sections["S3"], "max temperature at 60 °C");
    assert_eq!(kept.sections[1].display_temperature_c, Some(26.5));
    drop(s);
    // Read again: current, used.
    let again = run(&[]);
    let again_text = text(&again);
    assert!(again.status.success(), "{again_text}");
    assert!(
        again_text
            .contains("structures as deflected in each section's own case (3 different cases)"),
        "{again_text}"
    );
    assert!(!again_text.contains("out of date"), "{again_text}");
    // A section without conditions: refused, listed, nothing kept.
    v["sections"][1]
        .as_object_mut()
        .unwrap()
        .remove("display_temperature_c");
    let bare = dir.join("bare.ohl.json");
    std::fs::write(&bare, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let refused = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("line")
        .arg(&bare)
        .arg("--weather")
        .arg(ex().join("weather-cases.ohlwc"))
        .arg("--structures")
        .arg(ex().join("Structures"))
        .args(["--solve-reference", "each section's own case"])
        .output()
        .unwrap();
    let refused_text = text(&refused);
    assert!(!refused.status.success(), "{refused_text}");
    assert!(refused_text.contains("S2"), "{refused_text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Foot movements on the command line (decided 2026-11-16): set with `ohl
/// structures feet` (version 23), listed; `ohl tensions` takes the
/// structures moved by them alone (no reference case: said) and
/// `--structure-reference ignore` the structures as drawn (the line's own
/// rows).
#[test]
fn foot_movements_set_listed_and_used() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-foot-movements-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = ex().join("synthetic-line-typed.ohl.json");
    let saved = dir.join("with-feet.ohl.json");
    let set = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["structures", "feet"])
        .arg(&line)
        .args([
            "--structure",
            "T2",
            "--foot",
            "L0B:0,0,-20",
            "--source",
            "survey",
        ])
        .args(["--date", "2026-05-12", "--out"])
        .arg(&saved)
        .output()
        .unwrap();
    let said = text(&set);
    assert!(set.status.success(), "{said}");
    assert!(said.contains("T2: 1 foot (survey, 2026-05-12)"), "{said}");
    assert!(
        said.contains("L0B: across 0.0 mm, ahead 0.0 mm, up -20.0 mm"),
        "{said}"
    );
    let file = std::fs::read_to_string(&saved).unwrap();
    assert!(file.contains("\"version\": 23"), "{}", &file[..200]);
    let listed = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["structures", "feet"])
        .arg(&saved)
        .output()
        .unwrap();
    assert!(text(&listed).contains("T2: 1 foot"), "{}", text(&listed));
    // A bad value refused at once.
    let bad = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["structures", "feet"])
        .arg(&line)
        .args(["--structure", "T2", "--foot", "L0B:0,0"])
        .arg("--out")
        .arg(dir.join("bad.ohl.json"))
        .output()
        .unwrap();
    assert!(!bad.status.success());

    let used = tensions(&saved, &[]);
    let used_text = text(&used);
    assert!(
        used_text.contains("structures moved by their measured foot movements alone"),
        "{used_text}"
    );
    let ignored = tensions(&saved, &["--structure-reference", "ignore"]);
    let plain = tensions(&line, &[]);
    assert_eq!(rows(&text(&ignored)), rows(&text(&plain)));
    assert_ne!(rows(&used_text), rows(&text(&plain)), "{used_text}");
    let _ = std::fs::remove_dir_all(&dir);
}
