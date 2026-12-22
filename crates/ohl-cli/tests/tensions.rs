// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl tensions` on the example line with the example's tension rules
//! (invented factors): a row per span, case and rule, the largest usage
//! first, the CSV written; exit status 1 when a span is above its allowed
//! tension; a rule file without tension rules refused.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn ohl_tensions_writes_every_span_and_says_which_fail() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-tensions-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let csv = dir.join("t.csv");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("tensions")
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(ex.join("tension-rules.ohlr"))
        .arg("--csv")
        .arg(&csv)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // The everyday horizontal rule (invented 0.18 RTS) is exceeded on the
    // example's first section: exit status 1.
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("FAIL") && text.contains("pass"), "{text}");
    let table = std::fs::read_to_string(&csv).unwrap();
    let rows: Vec<&str> = table.lines().skip(1).collect();
    assert!(!rows.is_empty());
    // The largest usage first.
    let usage = |r: &str| r.split(',').nth(12).unwrap().parse::<f64>().unwrap();
    assert!(rows.windows(2).all(|w| usage(w[0]) >= usage(w[1])));
    // Only the cases the rules name.
    assert!(rows.iter().all(|r| !r.contains("high wind")));
    // A rule file without tension rules: refused (status 2).
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("tensions")
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(ex.join("clearance-rules.ohlr"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no [[tension_rule]]"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A CSV row's fields (quoted ones whole).
fn fields(row: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in row.chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// A rule's calculation (decided 2026-11-01): the same rule by each
/// section's own calculation and by the ruling span, side by side in one
/// file — each case solved once per calculation, the rows naming it, the
/// tensions not all the same.
#[test]
fn a_tension_rule_takes_its_own_calculation() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-tensions-calc-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("rules.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[tension_rule]]\nname = \"own\"\ncases = [\"everyday\"]\nfactor = 0.9\n\n\
         [[tension_rule]]\nname = \"rs\"\ncases = [\"everyday\"]\ncalculation = \"initial-rs\"\nfactor = 0.9\n",
    )
    .unwrap();
    let csv = dir.join("t.csv");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("tensions")
        .arg(ex.join("synthetic-line.ohl.json"))
        .arg("--weather")
        .arg(ex.join("weather-cases.ohlwc"))
        .arg("--rules")
        .arg(&rules)
        .arg("--csv")
        .arg(&csv)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    let table = std::fs::read_to_string(&csv).unwrap();
    let of = |rule: &str| -> Vec<(String, f64)> {
        table
            .lines()
            .skip(1)
            .map(fields)
            .filter(|f| f[0] == rule)
            .map(|f| (f[1].clone(), f[8].parse().unwrap()))
            .collect()
    };
    let (own, rs) = (of("own"), of("rs"));
    assert_eq!(own.len(), rs.len());
    assert!(own.iter().all(|r| r.0 == "everyday"), "{own:?}");
    assert!(rs.iter().all(|r| r.0 == "everyday, Initial RS"), "{rs:?}");
    assert!(
        own.iter().zip(&rs).any(|(a, b)| (a.1 - b.1).abs() > 1.0),
        "{table}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--sag-to-limits` on a copy of the example line (invented factors):
/// each section in the blocks gets the largest stringing tension the
/// rules allow, so the check that follows passes (exit status 0) with a
/// span at its limit; nothing is written without `--write`; with it the
/// line file holds the tensions found and checks the same again.
#[test]
fn ohl_tensions_sags_to_the_limits_and_writes_them_back() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-sag-to-limits-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let line = dir.join("line.ohl.json");
    let before = std::fs::read_to_string(ex.join("synthetic-line.ohl.json")).unwrap();
    std::fs::write(&line, &before).unwrap();
    let run = |extra: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("tensions")
            .arg(&line)
            .arg("--weather")
            .arg(ex.join("weather-cases.ohlwc"))
            .arg("--rules")
            .arg(ex.join("tension-rules.ohlr"))
            .args(extra)
            .output()
            .unwrap()
    };
    // Not written: the file as it was, the stringings printed.
    let out = run(&["--sag-to-limits", "--sections", "S1"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Sag to limits:") && text.contains("not written (give --write)"));
    assert!(text.contains("check the clearances"), "{text}");
    assert!(text.contains("governed by \"Everyday horizontal"), "{text}");
    assert!(!text.contains("\n  S3 "), "only the section asked: {text}");
    assert_eq!(std::fs::read_to_string(&line).unwrap(), before);
    // Written: every section in the blocks; the check passes at the limit.
    let out = run(&["--sag-to-limits", "--write"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("written: 2 stringings"), "{text}");
    assert!(text.contains("clipped in: only a section in the blocks is sagged"));
    assert!(
        text.contains("100.0 pass") && !text.contains("FAIL"),
        "{text}"
    );
    let after = std::fs::read_to_string(&line).unwrap();
    assert_ne!(after, before);
    // The file as written checks the same without sagging again.
    let again = run(&[]);
    assert_eq!(again.status.code(), Some(0));
    // --write needs --sag-to-limits.
    assert_eq!(run(&["--write"]).status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Use local conditions (the rule file's `[check] local = true`,
/// 2026-12-22) on the invented example line: a wire ice factor 2.25 at
/// its first structure raises the tensions there, and the output says
/// they were taken; without it the case as written, said not on the safe
/// side. The factor at every structure: 45 N/m of ice in place of the
/// case's 20, the tensions those of a case of 45 N/m.
/// `--sag-to-limits` takes them too and writes only the stringing.
#[test]
fn ohl_tensions_takes_the_local_conditions_the_rule_file_asks() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-tensions-local-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut line: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ex.join("synthetic-line.ohl.json")).unwrap())
            .unwrap();
    line["structures"][0]["local"] = serde_json::json!({ "wire_ice": 2.25 });
    let first = line["structures"][0]["id"].as_str().unwrap().to_owned();
    let file = dir.join("line.ohl.json");
    std::fs::write(&file, line.to_string()).unwrap();
    let weather = |name: &str, load: u32| {
        let p = dir.join(name);
        std::fs::write(
            &p,
            format!(
                "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"iced\"\n\
                 temperature = \"0 °C\"\nice_load = \"{load} N/m\"\n"
            ),
        )
        .unwrap();
        p
    };
    let (ice20, ice45) = (weather("20.ohlwc", 20), weather("45.ohlwc", 45));
    let rules = |name: &str, check: &str| {
        let p = dir.join(name);
        std::fs::write(
            &p,
            format!(
                "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n{check}\
                 [[tension_rule]]\nname = \"invented 0.5\"\ncases = [\"iced\"]\nfactor = 0.5\n"
            ),
        )
        .unwrap();
        p
    };
    let (plain, local) = (
        rules("plain.ohlr", ""),
        rules("local.ohlr", "[check]\nlocal = true\n"),
    );
    let csv = dir.join("t.csv");
    // The tension of the first span of the sections at the structure.
    let run = |weather: &std::path::Path, rules: &std::path::Path, extra: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .arg("tensions")
            .arg(&file)
            .arg("--weather")
            .arg(weather)
            .arg("--rules")
            .arg(rules)
            .arg("--csv")
            .arg(&csv)
            .args(extra)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let t: Vec<(String, f64)> = std::fs::read_to_string(&csv)
            .unwrap()
            .lines()
            .skip(1)
            .map(fields)
            .filter(|f| f[4] == first || f[5] == first)
            .map(|f| (f[2].clone(), f[8].parse().unwrap()))
            .collect();
        assert!(!t.is_empty(), "{text}");
        (text, t)
    };
    let (said_plain, base) = run(&ice20, &plain, &[]);
    let (said, taken) = run(&ice20, &local, &[]);
    assert!(said_plain.contains("NOT ON THE SAFE SIDE (local conditions not taken)"));
    assert!(
        said.contains("local conditions taken (wind for strength, wire ice): 1 structure(s)"),
        "{said}"
    );
    let key = |t: &[(String, f64)]| {
        let mut t = t.to_vec();
        t.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        t
    };
    let (base, taken) = (key(&base), key(&taken));
    assert!(
        base.iter()
            .zip(&taken)
            .all(|(a, b)| a.0 == b.0 && b.1 > a.1 * 1.05),
        "{base:?} {taken:?}"
    );
    // The factor at every structure: the case at 45 N/m itself. Without
    // the line's jumper, which takes the case's ice as written.
    line["jumpers"] = serde_json::json!([]);
    for s in line["structures"].as_array_mut().unwrap() {
        s["local"] = serde_json::json!({ "wire_ice": 2.25 });
    }
    std::fs::write(&file, line.to_string()).unwrap();
    let all = key(&run(&ice20, &local, &[]).1);
    let heavier = key(&run(&ice45, &plain, &[]).1);
    for (a, b) in all.iter().zip(&heavier) {
        assert!((a.1 - b.1).abs() < 1e-6 * b.1, "{a:?} {b:?}");
    }
    // Sagged to the limits with the local ice: the check after it at the
    // limit, only the stringing written, the structures' factors kept as
    // they were and none put on the spans.
    let (said, _) = run(&ice20, &local, &["--sag-to-limits", "--write"]);
    assert!(
        said.contains("written:") && !said.contains("FAIL"),
        "{said}"
    );
    let after: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(after["structures"][0]["local"]["wire_ice"], 2.25);
    assert!(
        after["sections"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("ice_factors").is_none()),
        "{after}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
