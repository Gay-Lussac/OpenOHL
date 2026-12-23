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
        assert!(said.contains("no norm plugin"), "{said}");
        let r: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(
            r["foundation"],
            match foundation {
                "block" => "block-1.6",
                "pole-in-ground" => "pole-2.4",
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
    for (name, on_ground) in [("pad-with-tie-beams", false), ("closed-frame", true)] {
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
        assert!(said.contains("strength of the frame's beams"), "{said}");
        let r: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        let frame = r["frame"].as_array().unwrap();
        assert_eq!(frame.len(), 1 + usize::from(on_ground));
        for m in frame {
            assert!(m["missing"].as_array().is_none_or(Vec::is_empty), "{m}");
            for c in m["cases"].as_array().unwrap() {
                assert!(c["open"].is_null(), "{c}");
            }
        }
        assert_eq!(frame[0]["kind"], "forces");
        assert_eq!(frame[0]["cases"][0]["beams"].as_array().unwrap().len(), 4);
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
