// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl structure analyse|report` end to end: both programs built (`ohl`
//! of `ohl-cli`, `ohl-structure-report` of `ohl-structure-export`; the
//! first never depends on the second's crates), `ohl` finding the tool
//! next to it and asking it in JSON, on the example structure type-02
//! (its own cases: the model's `[[load]]` tables as case "model"). The
//! answers are those of the tool run on its own; without the tool, `ohl`
//! says where it looked and how to build it.

use std::path::{Path, PathBuf};
use std::process::Command;
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The folder of the programs built with the tests (`target/<profile>`):
/// the test runs in `target/<profile>/deps`.
fn bin_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    exe.parent().unwrap().parent().unwrap().to_path_buf()
}

/// Builds both programs (nothing to do when they are up to date) and
/// gives their paths.
fn programs() -> (PathBuf, PathBuf) {
    let dir = bin_dir();
    let mut build = Command::new(env!("CARGO"));
    build.args([
        "build",
        "-q",
        "-p",
        "ohl-cli",
        "--bin",
        "ohl",
        "-p",
        "ohl-structure-export",
        "--bin",
        "ohl-structure-report",
    ]);
    if dir.file_name().is_some_and(|n| n == "release") {
        build.arg("--release");
    }
    if let Some(target) = dir.parent() {
        build.env("CARGO_TARGET_DIR", target);
    }
    let status = build.status().expect("cargo runs");
    assert!(status.success(), "building ohl and ohl-structure-report");
    let exe = |name: &str| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let (ohl, tool) = (exe("ohl"), exe("ohl-structure-report"));
    assert!(ohl.is_file() && tool.is_file(), "{}", dir.display());
    (ohl, tool)
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples/synthetic-line/Structures/type-02.ohls")
}

fn scratch(tag: &str) -> PathBuf {
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-structure-cli-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The small example that is complete in itself passes by both codes, every
/// case and the climbing load, with the end code 0 (2026-12-26); with one
/// member's holes not given it does not.
#[test]
fn the_small_example_passes() {
    let (ohl, _) = programs();
    let run = |file: &Path| {
        let out = Command::new(&ohl)
            .args(["structures", "analyse"])
            .arg(file)
            .env_remove("OHL_STRUCTURE_REPORT")
            .output()
            .unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/passing-structure");
    let (code, words) = run(&folder.join("earth-wire-peak.ohls"));
    assert_eq!(code, Some(0), "{words}");
    assert!(words.contains("The run: passes"), "{words}");
    for case in ["wind across", "ice", "broken earth wire"] {
        assert!(words.contains(&format!("  {case}: passes")), "{words}");
    }
    let dir = scratch("peak");
    std::fs::create_dir_all(dir.join("Sections")).unwrap();
    let sections = "Sections/peak-sections.ohlsec";
    std::fs::copy(folder.join(sections), dir.join(sections)).unwrap();
    let text = std::fs::read_to_string(folder.join("earth-wire-peak.ohls")).unwrap();
    let file = dir.join("earth-wire-peak.ohls");
    let analysis = "[analysis]\n";
    assert!(text.contains(analysis));
    std::fs::write(
        &file,
        text.replace(analysis, "[analysis]\ncapacity = \"sia263-2013\"\n"),
    )
    .unwrap();
    let (code, words) = run(&file);
    assert_eq!(code, Some(0), "{words}");
    assert!(words.contains("sia263-2013"), "{words}");
    std::fs::write(&file, text.replacen("holes = 1, ", "", 1)).unwrap();
    let (code, words) = run(&file);
    assert_eq!(code, Some(2), "{words}");
    assert!(
        words.contains("two gauge lines in a wide leg not checked"),
        "{words}"
    );
}

#[test]
fn ohl_asks_the_structure_side_for_a_structures_results() {
    let (ohl, tool) = programs();
    // The example: its members are trusses of sections without a modulus, so
    // what their own weight's bending adds is not known — no pass, end code
    // 2 (2026-12-25; before, 0).
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(example())
        .args(["--case", "model"])
        .env_remove("OHL_STRUCTURE_REPORT")
        .output()
        .unwrap();
    let words = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{words}");
    assert!(words.contains("The run: NOT ON THE SAFE SIDE"), "{words}");
    assert!(
        words.contains("is not known (no section modulus"),
        "{words}"
    );
    // A copy whose sections give a modulus, as the remark asks (invented, so
    // large that the bending adds less than 1 %) and whose bolts the holes in
    // one section (2026-12-26): it passes, end code 0.
    let copy_dir = scratch("copies");
    let given = std::fs::read_to_string(example())
        .unwrap()
        .replace(
            "\ni_min = ",
            "\nwy = \"100 cm3\"\nwz = \"100 cm3\"\ni_min = ",
        )
        .replace("bolts = { ", "bolts = { holes = 1, ");
    let file = copy_dir.join("moduli").join("type-02.ohls");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, &given).unwrap();
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(&file)
        .args(["--case", "model"])
        .env_remove("OHL_STRUCTURE_REPORT")
        .output()
        .unwrap();
    let words = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{words}");
    assert!(words.contains("The run: passes"), "{words}");
    // That copy with one member's bolts taken out: its connection is not
    // checked, so no pass.
    let file = copy_dir.join("type-02.ohls");
    let text = given;
    let from = text.find("bolts = {").unwrap();
    let to = from + text[from..].find("}, ").unwrap() + 3;
    std::fs::write(&file, format!("{}{}", &text[..from], &text[to..])).unwrap();
    // The JSON reply, through ohl.
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(&file)
        .args(["--case", "model", "--json"])
        .env_remove("OHL_STRUCTURE_REPORT")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // It ran, but no pass: a part is not on the safe side (no bolts given),
    // end code 2 (2026-12-21; before, 0).
    assert_eq!(
        out.status.code(),
        Some(2),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let reply: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reply["state"]["state"], "NOT ON THE SAFE SIDE");
    assert_eq!(reply["checks"][0]["state"], reply["state"]);
    assert!(!reply["state"]["why"].as_array().unwrap().is_empty());
    assert_eq!(reply["format"], "ohl-structure-reply");
    assert_eq!(reply["version"], 1);
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["structure"], "type-02");
    assert_eq!(reply["cases"].as_array().unwrap().len(), 1);
    assert_eq!(reply["cases"][0]["name"], "model");
    assert_eq!(reply["checks"][0]["check"], "members");
    assert!(reply["files"].is_null());
    // The same request to the tool on its own: the same answer.
    let request = serde_json::json!({
        "format": "ohl-structure-request", "version": 1, "action": "analyse",
        "structure": file, "cases": ["model"],
    });
    let direct = {
        use std::io::Write as _;
        let mut child = Command::new(&tool)
            .args(["--request", "-"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(request.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    };
    assert!(direct.status.success());
    let direct: serde_json::Value = serde_json::from_slice(&direct.stdout).unwrap();
    assert_eq!(direct, reply);

    // In words, through ohl.
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(&file)
        .output()
        .unwrap();
    let words = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{words}");
    assert!(words.contains("The run: NOT ON THE SAFE SIDE"), "{words}");
    assert!(words.starts_with("type-02 — as written"), "{words}");
    assert!(words.contains("members: "), "{words}");

    // A report: the files written where asked, named in the reply.
    let dir = scratch("report");
    let html = dir.join("type-02-report.html");
    let out = Command::new(&ohl)
        .args(["structure", "report"])
        .arg(&file)
        .args(["--case", "model", "-o"])
        .arg(&html)
        .output()
        .unwrap();
    let words = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{words}");
    let csv = dir.join("type-02-report.members.csv");
    assert!(words.contains(&format!("→ {}, {}", html.display(), csv.display())));
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(page.contains("type-02"), "{page}");
    assert!(
        page.contains("in these cases: <span class=\"notsafe\">NOT ON THE SAFE SIDE"),
        "{page}"
    );
    assert!(
        std::fs::read_to_string(&csv)
            .unwrap()
            .starts_with("case,member,")
    );

    // A case not in the table: the tool's error, said by ohl.
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(&file)
        .args(["--case", "nothing"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("no case \"nothing\""), "{err}");

    // OHL_STRUCTURE_REPORT naming no file: said.
    let out = Command::new(&ohl)
        .args(["structure", "analyse"])
        .arg(&file)
        .env("OHL_STRUCTURE_REPORT", dir.join("missing-tool"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("OHL_STRUCTURE_REPORT names") && err.contains("cargo build"),
        "{err}"
    );

    // ohl alone in a folder, nothing on the PATH: not found, where it
    // looked and how to build it.
    let alone = scratch("alone").join("bin");
    std::fs::create_dir_all(&alone).unwrap();
    let copy = alone.join(ohl.file_name().unwrap());
    std::fs::copy(&ohl, &copy).unwrap();
    let out = Command::new(&copy)
        .args(["structure", "analyse"])
        .arg(&file)
        .env_remove("OHL_STRUCTURE_REPORT")
        .env("PATH", "")
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("was not found") && err.contains(&alone.display().to_string()),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&copy_dir);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(alone.parent().unwrap());
}

/// A pole that buckles has a usage without limit (2026-12-21; before, the
/// reply said none, `ohl` printed "—" and ended with 0, as for a pole
/// without a check): it fails in words, in the reply and in the end code.
#[test]
fn a_pole_that_buckles_fails() {
    let (ohl, _) = programs();
    let dir = scratch("buckled");
    let file = dir.join("p.ohls");
    std::fs::write(
        &file,
        "format = \"ohl-structure\"\nversion = 3\nid = \"p\"\nname = \"p\"\n\
         kind = \"other\"\n[[point]]\nlabel = \"A1\"\npoint = [\"0 m\", \"0 m\", \"24 m\"]\n\
         [pole]\nmaterial = \"steel\"\nwall = \"8 mm\"\nshape = \"polygon\"\nsides = 12\nyield = \"355 MPa\"\n\
         bend_radius = \"30 mm\"\nelasticity = \"210 GPa\"\ndensity = \"7850 kg/m3\"\n\
         [[pole.outline]]\nz = \"0 m\"\ndiameter = \"600 mm\"\n\
         [[pole.outline]]\nz = \"24 m\"\ndiameter = \"300 mm\"\n\
         [[load_case]]\nname = \"heavy\"\n[[load_case.load]]\nvalue = \"10000 kN\"\n\
         direction = \"down\"\npoints = [\"A1\"]\n\
         [[load_case.load]]\nvalue = \"1 kN\"\ndirection = \"x\"\npoints = [\"A1\"]\n",
    )
    .unwrap();
    let run = |json: bool| {
        let mut c = Command::new(&ohl);
        c.args(["structure", "analyse"]).arg(&file);
        if json {
            c.arg("--json");
        }
        let out = c.env_remove("OHL_STRUCTURE_REPORT").output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert_eq!(out.status.code(), Some(2), "{text}");
        text
    };
    let reply: serde_json::Value = serde_json::from_str(&run(true)).unwrap();
    assert_eq!(reply["state"]["state"], "fails", "{reply}");
    assert_eq!(reply["checks"][0]["state"]["no_limit"], true, "{reply}");
    assert_eq!(reply["cases"][0]["pole"]["no_limit"], true, "{reply}");
    let words = run(false);
    assert!(words.contains("no limit (over)"), "{words}");
    assert!(words.contains("The run: fails"), "{words}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The example plugin (invented rules), when built.
fn plugin() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/examples/structure-load-cases-example");
    if (ohl_plugins::Manifest::load(&dir).unwrap().entry_path()).is_file() {
        return Some(dir);
    }
    assert!(
        ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
        "plugin not built"
    );
    None
}

/// The files of a folder with one ending, by name.
fn files(dir: &Path, ending: &str) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.ends_with(ending) {
            out.insert(name, std::fs::read_to_string(f.path()).unwrap());
        }
    }
    out
}

/// The load cases by a design code of every structure of a line, from the
/// command line: nothing is confirmed by the program; the cases go beside
/// the structure files, or into a project as one command; no pass while a
/// structure is not checked.
#[test]
fn made_cases_of_a_line_are_proposed_confirmed_and_run() {
    let Some(plugin) = plugin() else { return };
    let (ohl, _) = programs();
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/synthetic-line");
    let dir = scratch("made-cases");
    std::fs::create_dir_all(dir.join("Structures")).unwrap();
    for f in std::fs::read_dir(from.join("Structures"))
        .unwrap()
        .flatten()
    {
        std::fs::copy(f.path(), dir.join("Structures").join(f.file_name())).unwrap();
    }
    let line = dir.join("a.ohl.json");
    for (f, to) in [
        ("synthetic-line-typed.ohl.json", "a.ohl.json"),
        ("load-cases.ohllc", "load-cases.ohllc"),
        ("weather-cases.ohlwc", "weather-cases.ohlwc"),
    ] {
        std::fs::copy(from.join(f), dir.join(to)).unwrap();
    }
    let run = |file: &Path, args: &[&str]| {
        let out = Command::new(&ohl)
            .args(["structure", "made-cases"])
            .arg(file)
            .arg("--plugin")
            .arg(&plugin)
            .args(args)
            .env_remove("OHL_STRUCTURE_REPORT")
            .output()
            .unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let kinds = dir.join("kinds.toml");
    let k = kinds.to_str().unwrap();
    let (code, out, err) = run(&line, &["--propose", k]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("Of 7 structures: 7 not confirmed: NOT ALL CHECKED"));
    let text = std::fs::read_to_string(&kinds).unwrap();
    assert_eq!(text.matches("confirmed = false").count(), 7, "{text}");
    assert!(!text.lines().any(|l| l == "confirmed = true"));
    // Handed back as it is: nothing is created; asked to run: no pass.
    let made = |d: &Path| files(d, ".made-cases.toml");
    let (code, out, _) = run(&line, &["--confirm", k, "--run"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("nothing to create") && made(&dir.join("Structures")).is_empty());

    // The user confirms all but the last.
    let last = text.rfind("confirmed = false").unwrap();
    let confirmed = text[..last].replace("confirmed = false", "confirmed = true") + &text[last..];
    std::fs::write(&kinds, &confirmed).unwrap();
    let (csv, html) = (dir.join("t.csv"), dir.join("t.html"));
    let write = [
        "--csv",
        csv.to_str().unwrap(),
        "--report",
        html.to_str().unwrap(),
    ];
    let (code, out, err) = run(&line, &[&["--confirm", k, "--run"][..], &write].concat());
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains("3 structures"), "{err}");
    let beside = made(&dir.join("Structures"));
    assert_eq!(beside.len(), 6, "{out}");
    for text in beside.values() {
        let m = ohl_structure_link::made_cases::MadeCases::parse(text).unwrap();
        assert!(m.kind_words().is_none());
    }
    let table = std::fs::read_to_string(&csv).unwrap();
    assert!(table.starts_with("Structure,Structure type,Kind,Kind proposed,Why,Confirmed,"));
    assert_eq!(table.lines().count(), 8, "{table}");
    let page = std::fs::read_to_string(&html).unwrap();
    let open = page.find("class=\"notsafe\">").unwrap();
    assert!(open < page.find("<h2>Results").unwrap() && page.contains("not run"));
    // Read again without a word: what was confirmed still is, and the
    // table says the same.
    let (_, _, err) = run(&line, &["--run", "--csv", csv.to_str().unwrap()]);
    assert!(err.contains("3 structures"), "{err}");
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), table);

    // A project keeping its libraries: the same files, one command.
    let project = dir.join("p.ohl");
    let mut s = ohl_session::Session::open(&project).unwrap();
    s.import(&ohl_line::Line::load(&line).unwrap(), "tester")
        .unwrap();
    for (kind, d, end) in [
        ("structures", from.join("Structures"), ".ohls"),
        ("poles", from.join("Structures"), ".ohlp"),
        ("femodels", from.join("Structures"), ".ohlfe"),
        ("weather", from.clone(), ".ohlwc"),
        ("loadcases", from.clone(), ".ohllc"),
    ] {
        for (name, text) in files(&d, end) {
            s.put_library_file("tester", kind, &name, &text).unwrap();
        }
    }
    drop(s);
    let (code, _, err) = run(&project, &["--confirm", k]);
    assert!(code == 1 && err.contains("--user"), "{err}");
    let (code, out, err) = run(&project, &["--confirm", k, "--user", "tester"]);
    assert_eq!(code, 0, "{out}{err}");
    let mut s = ohl_session::Session::open(&project).unwrap();
    let kept: std::collections::BTreeMap<_, _> =
        s.library_files("loads").unwrap().into_iter().collect();
    assert_eq!(kept, beside);
    s.undo("tester").unwrap();
    assert!(s.library_files("loads").unwrap().is_empty());

    // What cannot be: a kind the plugin does not have, a structure that is
    // not there, a plugin without load cases.
    std::fs::write(
        &kinds,
        text.replacen("kind = \"strain\"", "kind = \"other\"", 1),
    )
    .unwrap();
    let (code, _, err) = run(&line, &["--confirm", k]);
    assert!(code == 1 && err.contains("no kind \"other\""), "{err}");
    let (code, _, err) = run(&line, &["--structure", "T99"]);
    assert!(code == 1 && err.contains("T99"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
