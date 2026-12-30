// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The program from the structure's file to the report, with the examples.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "../../../../tools/test_temp_dirs.rs"]
mod test_temp_dirs;
use test_temp_dirs::removed_at_end;

/// An invented wood pole, 10 m high, pulled at its top; it needs no plugin.
const POLE: &str = r#"format = "ohl-structure"
version = 23
id = "p"
name = "p"
kind = "pole"
[[point]]
label = "A1"
point = ["1 m", "0 m", "10 m"]
[pole]
material = "wood"
wall = "solid"
fibre_stress = "40 MPa"
density = "600 kg/m3"
elasticity = "9 GPa"
[[pole.outline]]
z = "0 m"
diameter = "300 mm"
[[pole.outline]]
z = "10 m"
diameter = "250 mm"
[[load_case]]
name = "top"
[[load_case.structure.point]]
value = "4000 N"
direction = "x"
points = ["A1"]
[[load_case.structure.point]]
value = "3000 N"
direction = "-z"
points = ["A1"]
"#;

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../examples")
        .join(name)
}

fn folder(name: &str) -> PathBuf {
    let name = format!("ohl-foundation-{name}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    removed_at_end(dir)
}

fn run(args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ohl-foundation"))
        .args(args)
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)
}

#[test]
fn a_pole_from_its_structure_to_the_report() {
    let dir = folder("pole");
    let (loads, json, html) = (
        dir.join("loads.json"),
        dir.join("results.json"),
        dir.join("report.html"),
    );
    let pole = dir.join("pole.ohls");
    std::fs::write(&pole, POLE).unwrap();
    let o = run(&[
        "loads".as_ref(),
        pole.as_ref(),
        "-o".as_ref(),
        loads.as_ref(),
    ]);
    assert!(o.status.success(), "{}", text(&o));
    for (foundation, ground) in [
        ("pole-in-ground", "gravel"),
        ("pole-in-ground", "clay"),
        ("block", "gravel"),
        ("block", "clay"),
        ("block-with-anchor-bolts", "gravel"),
    ] {
        let f = example(&format!("foundations/{foundation}.ohlfo"));
        let g = example(&format!("foundations/{ground}.ohlgr"));
        let o = run(&["check".as_ref(), f.as_ref(), g.as_ref(), loads.as_ref()]);
        assert!(o.status.success(), "{}", text(&o));
        let o = run(&[
            "calculate".as_ref(),
            "--foundation".as_ref(),
            f.as_ref(),
            "--ground".as_ref(),
            g.as_ref(),
            "--loads".as_ref(),
            loads.as_ref(),
            "--rotation-limit".as_ref(),
            "0.004".as_ref(),
            "-o".as_ref(),
            json.as_ref(),
            "-r".as_ref(),
            html.as_ref(),
        ]);
        let said = text(&o);
        assert!(o.status.success(), "{said}");
        assert!(said.contains("governs:"), "{said}");
        assert!(said.contains("Calculated, no design code:"), "{said}");
        let r: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(
            r["foundation"],
            match foundation {
                "block" => "block-1.6",
                "pole-in-ground" => "pole-3.4",
                _ => "block-1.8-bolts",
            }
        );
        // The pole bends with the stiffness its structure gave the loads.
        let bends = (r["feet"][0]["methods"].as_array().unwrap().iter())
            .find(|m| m["id"] == "bending-pole");
        assert_eq!(bends.is_some(), foundation == "pole-in-ground");
        if let Some(m) = bends {
            assert!(m["cases"][0]["head"]["moment_per_lean"].is_number(), "{m}");
        }
        let html = std::fs::read_to_string(&html).unwrap();
        assert!(html.contains("</html>"));
        // The steel defined inside it, counted.
        let steel = foundation == "block-with-anchor-bolts";
        assert_eq!(html.contains("The steel inside and what"), steel);
        assert_eq!(html.contains("No clash found."), steel);
    }
}

/// The report of the governing load cases only: shorter, what governs and its
/// loads in it, said; the results the same.
/// The slope as a whole, asked for on a bank that gets steeper below: F in the
/// terminal, the results and the report; without the option none of it.
#[test]
fn the_slope_as_a_whole_of_a_bank() {
    let dir = folder("slope");
    let [loads, json, html, pole] =
        ["loads.json", "results.json", "report.html", "pole.ohls"].map(|f| dir.join(f));
    std::fs::write(&pole, POLE).unwrap();
    let o = run(&[
        "loads".as_ref(),
        pole.as_ref(),
        "-o".as_ref(),
        loads.as_ref(),
    ]);
    assert!(o.status.success(), "{}", text(&o));
    let f = example("foundations/block.ohlfo");
    let g = example("foundations/stream-bank.ohlgr");
    let of = |more: &[&str]| {
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "calculate".as_ref(),
            "--foundation".as_ref(),
            f.as_ref(),
            "--ground".as_ref(),
            g.as_ref(),
            "--loads".as_ref(),
            loads.as_ref(),
            "-o".as_ref(),
            json.as_ref(),
            "-r".as_ref(),
            html.as_ref(),
        ];
        args.extend(more.iter().map(std::ffi::OsStr::new));
        let o = run(&args);
        assert!(o.status.success(), "{}", text(&o));
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        let results: serde_json::Value = serde_json::from_str(&read(&json)).unwrap();
        (text(&o), results, read(&html))
    };
    let (said, results, report) = of(&[]);
    assert!(results.get("slope").is_none() && !report.contains("<h2>The slope as a whole"));
    assert!(said.contains("as a whole is not calculated"), "{said}");
    let (said, results, report) = of(&["--slope", "--slope-minutes", "20"]);
    assert!(said.contains("The slope as a whole: F = "), "{said}");
    assert!(!said.contains("as a whole is not calculated"), "{said}");
    let lowest = &results["slope"]["feet"][0]["cases"][0]["body"]["factor"];
    assert!(
        lowest.as_f64().is_some_and(|f| f > 0.5 && f < 5.0),
        "{lowest}"
    );
    // The bank in front of the block slides first: that counts.
    let beside = &results["slope"]["feet"][0]["beside"]["body"]["factor"];
    assert!(beside.as_f64() < lowest.as_f64(), "{beside} {lowest}");
    let first = format!("F = {:.2} at its lowest, ", beside.as_f64().unwrap());
    assert!(
        said.contains(&first) && said.contains(" with foot "),
        "{said}"
    );
    assert!(report.contains("The slope as a whole") && report.contains("<polyline"));
}

#[test]
fn a_report_of_the_governing_load_cases() {
    let dir = folder("governing");
    let pole = dir.join("pole.ohls");
    let (structure, _) = POLE.split_once("[[load_case]]").unwrap();
    let cases: String = (1..=6)
        .map(|k| {
            format!(
                "[[load_case]]\nname = \"wind-{k}\"\n[[load_case.structure.point]]\nvalue = \
                 \"{} N\"\ndirection = \"x\"\npoints = [\"A1\"]\n",
                100 * k
            )
        })
        .collect();
    std::fs::write(&pole, structure.to_owned() + &cases).unwrap();
    let report = |name: &str, more: &[&str]| {
        let (html, json) = (
            dir.join(format!("{name}.html")),
            dir.join(format!("{name}.json")),
        );
        let (foundation, ground) = (
            example("foundations/pole-in-ground.ohlfo"),
            example("foundations/gravel.ohlgr"),
        );
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "calculate".as_ref(),
            "--foundation".as_ref(),
            foundation.as_ref(),
            "--ground".as_ref(),
            ground.as_ref(),
            "--structure".as_ref(),
            pole.as_ref(),
            "-o".as_ref(),
            json.as_ref(),
            "-r".as_ref(),
            html.as_ref(),
        ];
        args.extend(more.iter().map(std::ffi::OsStr::new));
        let o = run(&args);
        assert!(o.status.success(), "{}", text(&o));
        [html, json].map(|f| std::fs::read_to_string(f).unwrap())
    };
    let [full, all] = report("full", &[]);
    let [short, same] = report("short", &["--governing-only"]);
    assert_eq!(all, same);
    assert!(full.len() > short.len());
    assert!(!full.contains("Governing load cases only"));
    assert!(short.contains("Governing load cases only"));
    assert!(short.contains("for all 6 load cases"));
    assert!(short.contains("wind-6") && short.contains("(governs)"));
    assert!(full.contains("wind-3"));
    if let Some(at) = short.find("wind-3") {
        let (from, to) = (at.saturating_sub(400), (at + 200).min(short.len()));
        panic!("{}", String::from_utf8_lossy(&short.as_bytes()[from..to]));
    }
}

#[test]
fn a_tower_on_four_footings() {
    let dir = folder("tower");
    let (loads, json, html) = (
        dir.join("loads.json"),
        dir.join("results.json"),
        dir.join("report.html"),
    );
    let tower = example("tutorial-structures/tutorial-pylon.ohls");
    let o = run(&[
        "loads".as_ref(),
        tower.as_ref(),
        "-o".as_ref(),
        loads.as_ref(),
    ]);
    assert!(o.status.success(), "{}", text(&o));
    let (f, g) = (
        example("foundations/pad-footing.ohlfo"),
        example("foundations/gravel.ohlgr"),
    );
    let o = run(&[
        "calculate".as_ref(),
        "--foundation".as_ref(),
        f.as_ref(),
        "--ground".as_ref(),
        g.as_ref(),
        "--loads".as_ref(),
        loads.as_ref(),
        "-o".as_ref(),
        json.as_ref(),
        "-r".as_ref(),
        html.as_ref(),
    ]);
    let said = text(&o);
    assert!(o.status.success(), "{said}");
    let read = |p: &Path| std::fs::read_to_string(p).unwrap();
    let r: serde_json::Value = serde_json::from_str(&read(&json)).unwrap();
    let cases = serde_json::from_str::<serde_json::Value>(&read(&loads)).unwrap();
    let cases = cases["cases"].as_array().unwrap().len();
    let feet = r["feet"].as_array().unwrap();
    assert_eq!(feet.len(), 4);
    // Every foot by every method in every case, and all of them together.
    let all = |m: &serde_json::Value| m["cases"].as_array().unwrap().len() == cases;
    for f in feet {
        assert!(f["methods"].as_array().unwrap().iter().all(all));
    }
    assert!(all(&r["whole"]));
    assert!(said.contains("The structure as a whole"), "{said}");
    assert!(read(&html).contains("The structure with all its feet"));
}

#[test]
fn a_tower_on_raked_micropiles() {
    let dir = folder("piles");
    let (loads, json) = (dir.join("loads.json"), dir.join("results.json"));
    let tower = example("tutorial-structures/tutorial-pylon.ohls");
    let o = run(&[
        "loads".as_ref(),
        tower.as_ref(),
        "-o".as_ref(),
        loads.as_ref(),
    ]);
    assert!(o.status.success(), "{}", text(&o));
    let (f, g) = (
        example("foundations/pad-on-micropiles.ohlfo"),
        example("foundations/clay-over-gravel.ohlgr"),
    );
    let o = run(&[
        "calculate".as_ref(),
        "--foundation".as_ref(),
        f.as_ref(),
        "--ground".as_ref(),
        g.as_ref(),
        "--loads".as_ref(),
        loads.as_ref(),
        "-o".as_ref(),
        json.as_ref(),
    ]);
    let said = text(&o);
    assert!(o.status.success(), "{said}");
    let r: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    for f in r["feet"].as_array().unwrap() {
        for m in f["methods"].as_array().unwrap() {
            assert!(m["missing"].as_array().is_none_or(Vec::is_empty), "{m}");
            for c in m["cases"].as_array().unwrap() {
                // (Without a limit on the tilt none has a ratio.)
                let moves = m["kind"] == "rotation" && c["open"].is_null();
                assert!(
                    moves || c["ratio"].is_number() || c["no_resistance"] == true,
                    "{c}"
                );
            }
        }
    }
    assert!(said.contains("Piles: steel and grout"), "{said}");

    // The same foundation that names its micropiles: the same numbers, and
    // that they are invented said first.
    let named = example("foundations/pad-on-named-micropiles.ohlfo");
    let (json, html) = (dir.join("named.json"), dir.join("named.html"));
    let ask = |more: &[&std::ffi::OsStr]| {
        let args: [&std::ffi::OsStr; 11] = [
            "calculate".as_ref(),
            "--foundation".as_ref(),
            named.as_ref(),
            "--ground".as_ref(),
            g.as_ref(),
            "--loads".as_ref(),
            loads.as_ref(),
            "-o".as_ref(),
            json.as_ref(),
            "-r".as_ref(),
            html.as_ref(),
        ];
        run(&[&args[..], more].concat())
    };
    let o = ask(&[]);
    let said = text(&o);
    assert!(o.status.success(), "{said}");
    let n: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(n["feet"], r["feet"]);
    let first = n["notes"][0].as_str().unwrap();
    assert!(first.starts_with("FOR NO REAL FOUNDATION"), "{first}");
    assert!(
        said.contains("micropiles, row 1: micropile example-pile-180 (example-parts.ohlfparts)"),
        "{said}"
    );
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(page.contains("Values taken") && page.contains("example-pile-180"));
    assert!(page.contains("FOR NO REAL FOUNDATION") && page.contains("for no real foundation"));
    // Typical and assumed ones are said as well, those of a data sheet not.
    let shipped = example("foundations/FoundationParts/example-parts.ohlfparts");
    let shipped = std::fs::read_to_string(shipped).unwrap();
    for (origin, words) in [
        ("typical", Some("typical value, to be confirmed")),
        ("assumed", Some("assumed, to be confirmed")),
        ("maker", None),
    ] {
        let other = dir.join(format!("{origin}.ohlfparts"));
        let with = shipped.replace("origin = \"example\"", &format!("origin = \"{origin}\""));
        std::fs::write(&other, with).unwrap();
        let o = ask(&["--parts".as_ref(), other.as_ref()]);
        assert!(o.status.success(), "{}", text(&o));
        for file in [&json, &html] {
            let file = std::fs::read_to_string(file).unwrap();
            assert!(!file.contains("FOR NO REAL FOUNDATION"), "{origin}");
            assert_eq!(file.contains("that nobody has confirmed"), words.is_some());
            assert!(words.is_none_or(|w| file.contains(w)), "{origin}");
        }
    }
    // Another library, without it: nothing is calculated.
    let none = dir.join("none.ohlfparts");
    std::fs::write(&none, "").unwrap();
    let o = ask(&["--parts".as_ref(), none.as_ref()]);
    assert!(!o.status.success() && text(&o).contains("nothing taken"));
}

#[test]
fn a_library_is_listed_and_checked() {
    let dir = folder("parts");
    let shipped = example("foundations/FoundationParts");
    let o = run(&["parts".as_ref(), shipped.as_ref()]);
    let said = text(&o);
    assert!(o.status.success(), "{said}");
    assert!(said.contains("example-hollow-bar-52") && said.contains("6 entries in 1 file(s)"));
    // The same ids in two files.
    let again = dir.join("again.ohlfparts");
    std::fs::copy(shipped.join("example-parts.ohlfparts"), &again).unwrap();
    let o = run(&["parts".as_ref(), shipped.as_ref(), again.as_ref()]);
    assert!(!o.status.success() && text(&o).contains("2 files have an entry"));
    let o = run(&["check".as_ref(), again.as_ref()]);
    assert!(o.status.success() && text(&o).contains("library of foundation parts, 6 entries"));
}

/// The examples with beams under the tutorial pylon: pads tied above their
/// undersides, and a closed frame on the ground.
#[test]
fn a_tower_on_a_frame_of_beams() {
    let dir = folder("frame");
    let (loads, json, html) = (
        dir.join("loads.json"),
        dir.join("results.json"),
        dir.join("report.html"),
    );
    let tower = example("tutorial-structures/tutorial-pylon.ohls");
    let o = run(&[
        "loads".as_ref(),
        tower.as_ref(),
        "-o".as_ref(),
        loads.as_ref(),
    ]);
    assert!(o.status.success(), "{}", text(&o));
    let g = example("foundations/gravel.ohlgr");
    for (name, on_ground) in [
        ("pad-with-tie-beams", false),
        ("tie-beams-with-bars", false),
        ("closed-frame", true),
        ("closed-frame-with-bars", true),
        ("paired-feet", true),
    ] {
        let f = example(&format!("foundations/{name}.ohlfo"));
        let o = run(&[
            "calculate".as_ref(),
            "--foundation".as_ref(),
            f.as_ref(),
            "--ground".as_ref(),
            g.as_ref(),
            "--loads".as_ref(),
            loads.as_ref(),
            "-o".as_ref(),
            json.as_ref(),
            "-r".as_ref(),
            html.as_ref(),
        ]);
        let said = text(&o);
        assert!(o.status.success(), "{said}");
        assert!(said.contains("Forces in the frame's beams"), "{said}");
        let r: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        let frame = r["frame"].as_array().unwrap();
        // (With bars, the stresses in them, and no note that nothing is known of them.)
        let more = name.ends_with("bars");
        assert!(
            more != said.contains("strength of the frame's beams"),
            "{said}"
        );
        // (Each pair as one body beside it, in four ways.)
        let pairs = if name == "paired-feet" { 4 } else { 0 };
        assert!(more || frame.len() == 1 + usize::from(on_ground) + pairs);
        for m in frame {
            assert!(m["missing"].as_array().is_none_or(Vec::is_empty), "{m}");
            for c in m["cases"].as_array().unwrap() {
                assert!(c["open"].is_null(), "{c}");
            }
        }
        // (An example stands: every footing has an answer, under what holds it.)
        for m in (r["feet"].as_array().unwrap().iter())
            .flat_map(|f| f["methods"].as_array().unwrap())
            .chain(frame)
        {
            for c in m["cases"].as_array().unwrap() {
                let ratio = c["ratio"].as_f64();
                assert!(c["open"].is_null() && ratio.is_none_or(|r| r < 0.95), "{c}");
            }
        }
        assert_eq!(frame[0]["kind"], "forces");
        let beams = if pairs > 0 { 2 } else { 4 };
        assert_eq!(
            frame[0]["cases"][0]["beams"].as_array().unwrap().len(),
            beams
        );
        let html = std::fs::read_to_string(&html).unwrap();
        assert!(html.contains("Which loads are used where"));
    }
}

#[test]
fn a_typo_and_a_strange_file_are_refused() {
    let dir = folder("typo");
    let bad = dir.join("bad.ohlgr");
    let good = std::fs::read_to_string(example("foundations/gravel.ohlgr")).unwrap();
    std::fs::write(&bad, good.replace("friction_angle", "friction")).unwrap();
    let o = run(&["check".as_ref(), bad.as_ref()]);
    assert!(!o.status.success());
    assert!(text(&o).contains("friction"), "{}", text(&o));
    let other = dir.join("a.txt");
    std::fs::write(&other, "").unwrap();
    assert!(!run(&["check".as_ref(), other.as_ref()]).status.success());
}
