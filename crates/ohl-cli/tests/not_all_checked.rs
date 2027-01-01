// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What a check did not look at is said and is no "everything kept"
//! (2026-12-24): a survey that ends before the line does, a rule whose
//! weather case is not in the file, a surface that is not there, heights
//! that stand for "no data", ground across the line that the terrain does
//! not reach, point rules without points. Each of these runs ended before
//! with the status 0 and without a word, or with one that no script reads.
//! Every line here is invented.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

mod common;
use common::{ohl_in, root};

/// A folder of a test, removed at its end.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ohl-not-all-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    /// `ohl` run in the folder with the shipped cables: its exit status and
    /// everything it says.
    fn run(&self, args: &[&str]) -> (i32, String) {
        run(&self.0, args)
    }
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let cables = root().join("libraries/cables");
    let mut all: Vec<&str> = args.to_vec();
    all.extend(["--library", cables.to_str().unwrap()]);
    let out = ohl_in(dir, &all);
    (
        out.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// A line of level spans at 30 m along x: one section per entry of
/// `sections` (its structures' stations), with a wire at each of `across`.
fn line(sections: &[&[f64]], across: &[f64]) -> String {
    let (mut structures, mut all) = (Vec::new(), Vec::new());
    for (k, stations) in sections.iter().enumerate() {
        let id = |i: usize| format!("{}{}", ["T", "U"][k], i + 1);
        for (i, x) in stations.iter().enumerate() {
            let wires: Vec<Value> = across
                .iter()
                .enumerate()
                .map(|(w, y)| json!({"label": format!("W{w}"), "position": [x, y, 30.0], "set": w + 1}))
                .collect();
            structures.push(json!({
                "id": id(i), "position": [x, 0.0, 0.0], "orientation_deg": -90.0, "wires": wires
            }));
        }
        for w in 0..across.len() {
            let points: Vec<Value> = (0..stations.len())
                .map(|i| json!({"structure": id(i), "set": w + 1}))
                .collect();
            let name = ["S", "R"][k];
            all.push(json!({
                "id": if across.len() == 1 { format!("{name}1") } else { format!("{name}{}", w + 1) },
                "cable": "acsr-drake-26-7", "bundle": 1, "points": points,
                "circuit_name": "C", "phase_label": format!("L{}", w + 1), "system": "s",
                "stringing": {"kind": "tension", "horizontal_tension": 25000.0, "temperature": 10.0}
            }));
        }
    }
    json!({
        "format": "ohl-line", "version": 6, "name": "invented", "crs": "local",
        "structures": structures, "sections": all,
        "systems": [{
            "id": "s", "name": "380", "kind": "ac", "voltage_kv": 380.0, "frequency_hz": 50.0,
            "phases": [
                {"label": "L1", "angle_deg": 0.0},
                {"label": "L2", "angle_deg": -120.0},
                {"label": "L3", "angle_deg": 120.0}
            ]
        }]
    })
    .to_string()
}

/// A line of [`line`] with an alignment from its first structure to T2.
fn with_route(line: &str) -> String {
    let mut line: Value = serde_json::from_str(line).unwrap();
    line["routes"] = json!([{"id": "main", "name": "main"}]);
    line["alignment_points"] = json!([
        {"id": "P1", "position": [0.0, 0.0, 0.0], "structure": "T1"},
        {"id": "P2", "position": [300.0, 0.0, 0.0], "structure": "T2"}
    ]);
    line["alignments"] =
        json!([{"id": "main", "name": "main", "route": "main", "points": ["P1", "P2"]}]);
    line.to_string()
}

/// Survey points every 20 m over x and y, of the heights `z` gives.
fn survey(x: (i32, i32), y: (i32, i32), z: impl Fn(f64, f64) -> f64) -> String {
    let mut out = String::from("x,y,z\n");
    for i in (x.0..=x.1).step_by(20) {
        for j in (y.0..=y.1).step_by(20) {
            let (px, py) = (f64::from(i), f64::from(j));
            out.push_str(&format!("{px},{py},{}\n", z(px, py)));
        }
    }
    out
}

const CASES: &str = "format = \"ohl-weather-cases\"\nversion = 1\nname = \"t\"\n\
    [[case]]\nname = \"still\"\ntemperature = \"10 °C\"\n";

fn rules(rules: &str) -> String {
    format!("format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n{rules}")
}

const GROUND_8: &str = "[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"8 m\"\n";

/// Two sections, the survey only under the first: the second's spans were
/// passed over without a word (`zones`: "0 spans below a rule", status 0;
/// `thermal`: its limit "above" the highest temperature tried).
#[test]
fn spans_beyond_the_survey_are_not_checked() {
    let d = Dir::new("gap");
    d.write(
        "l.ohl.json",
        &line(&[&[0.0, 300.0, 600.0], &[2000.0, 2300.0, 2600.0]], &[0.0]),
    );
    d.write("g.csv", &survey((-20, 640), (-60, 60), |_, _| 0.0));
    d.write("w.ohlwc", CASES);
    d.write("r.ohlr", &rules(GROUND_8));
    let zones = |r: &str| {
        d.run(&[
            "zones",
            "l.ohl.json",
            "--rules",
            r,
            "--measure",
            "vertical",
            "--weather",
            "w.ohlwc",
            "--terrain",
            "g.csv",
            "--csv",
            "z.csv",
        ])
    };
    let (code, text) = zones("r.ohlr");
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("NOT CHECKED"), "{text}");
    assert!(text.contains("NOT ON THE SAFE SIDE"), "{text}");
    assert!(
        text.contains("R1 span 1") && text.contains("R1 span 2"),
        "{text}"
    );
    let csv = std::fs::read_to_string(d.0.join("z.csv")).unwrap();
    assert_eq!(csv.matches("not checked").count(), 2, "{csv}");
    // What is broken goes first.
    d.write("high.ohlr", &rules(&GROUND_8.replace("8 m", "28 m")));
    let (code, text) = zones("high.ohlr");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("NOT CHECKED"), "{text}");
    // One case (`ohl line`), and the thermal limit.
    let (code, text) = d.run(&[
        "line",
        "l.ohl.json",
        "--terrain",
        "g.csv",
        "--clearance",
        "8",
    ]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("NOT CHECKED"), "{text}");
    let (code, text) = d.run(&[
        "thermal",
        "clearance-limit",
        "l.ohl.json",
        "--terrain",
        "g.csv",
        "--clearance",
        "8",
    ]);
    assert_eq!(code, 3, "{text}");
    let row = text
        .lines()
        .find(|l| l.trim_start().starts_with("R1") && !l.contains("span"))
        .unwrap();
    assert!(row.to_lowercase().contains("not checked"), "{text}");
    // A survey under the whole line: everything checked, status 0.
    d.write("g.csv", &survey((-20, 2640), (-60, 60), |_, _| 0.0));
    let (code, text) = zones("r.ohlr");
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("NOT CHECKED"), "{text}");
}

/// A rule bound to a weather case that the file does not have.
#[test]
fn a_rule_without_its_weather_case_is_not_checked() {
    let d = Dir::new("case");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0, 600.0]], &[0.0]));
    d.write("g.csv", &survey((-20, 640), (-60, 60), |_, _| 0.0));
    d.write("w.ohlwc", CASES);
    let sag = "[[rule]]\nname = \"Ground max sag\"\ntarget = \"ground\"\nvertical = \"28 m\"\n\
               cases = [\"80 C*\"]\n";
    d.write("r.ohlr", &rules(&format!("{GROUND_8}{sag}")));
    for args in [
        &[
            "zones",
            "l.ohl.json",
            "--measure",
            "vertical",
            "--weather",
            "w.ohlwc",
        ][..],
        &["line", "l.ohl.json", "--weather", "w.ohlwc"],
        &["thermal", "clearance-limit", "l.ohl.json"],
    ] {
        let mut args = args.to_vec();
        args.extend(["--rules", "r.ohlr", "--terrain", "g.csv"]);
        let (code, text) = d.run(&args);
        assert_eq!(code, 3, "{args:?}: {text}");
        assert!(
            text.contains("NOT CHECKED") && text.contains("Ground max sag"),
            "{args:?}: {text}"
        );
    }
    d.write(
        "t.ohlr",
        &rules("[[tension_rule]]\nname = \"Hot\"\ncases = [\"80 C*\"]\nfactor = 0.4\n"),
    );
    let (code, text) = d.run(&[
        "tensions",
        "l.ohl.json",
        "--weather",
        "w.ohlwc",
        "--rules",
        "t.ohlr",
    ]);
    assert_eq!(code, 3, "{text}");
    assert!(
        text.contains("NOT CHECKED") && text.contains("Hot"),
        "{text}"
    );
}

/// A surface a rule names and the line does not have.
#[test]
fn a_rule_without_its_surface_is_not_checked() {
    let d = Dir::new("surface");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0, 600.0]], &[0.0]));
    d.write("g.csv", &survey((-20, 640), (-60, 60), |_, _| 0.0));
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules(&GROUND_8.replace("target", "surface = \"road\"\ntarget")),
    );
    let (code, text) = d.run(&[
        "line",
        "l.ohl.json",
        "--weather",
        "w.ohlwc",
        "--rules",
        "r.ohlr",
        "--terrain",
        "g.csv",
    ]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains("road"), "{text}");
}

/// Points of -9999 m ("no data") made a pit 10 km deep: the wire above it
/// was "18.55 m" clear, status 0. They are no ground: counted, and the
/// spans over the hole are not checked.
#[test]
fn a_no_data_height_is_no_ground() {
    let d = Dir::new("nodata");
    d.write("l.ohl.json", &line(&[&[0.0, 400.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    d.write("r.ohlr", &rules(GROUND_8));
    // A hill of 24 m stands there, which the survey does not have.
    let ground = |hill: f64| {
        survey((-20, 440), (-60, 60), move |x, _| {
            if (150.0..=250.0).contains(&x) {
                hill
            } else {
                0.0
            }
        })
    };
    let zones = || {
        d.run(&[
            "zones",
            "l.ohl.json",
            "--rules",
            "r.ohlr",
            "--measure",
            "vertical",
            "--weather",
            "w.ohlwc",
            "--terrain",
            "g.csv",
        ])
    };
    d.write("g.csv", &ground(-9999.0));
    let (code, text) = zones();
    assert_eq!(code, 3, "{text}");
    assert!(
        text.contains("NOT CHECKED") && text.contains("35 "),
        "{text}"
    );
    d.write("g.csv", &ground(24.0));
    let (code, text) = zones();
    assert_eq!(code, 1, "{text}");
}

/// The field 1 m above the ground, where the terrain ends 60 m beside the
/// line: calculated there as over the ground at the structures' feet, and
/// said to be (before: not a word).
#[test]
fn a_field_beyond_the_terrain_says_so() {
    const BEYOND: &str = "NOT ON THE SAFE SIDE: the terrain has no ground at";
    let d = Dir::new("field");
    d.write("l.ohl.json", &line(&[&[0.0, 400.0]], &[9.0, 0.0, -9.0]));
    let field = |terrain: &str, width: &str| {
        d.write("g.csv", terrain);
        d.run(&[
            "electrical",
            "electric",
            "l.ohl.json",
            "--terrain",
            "g.csv",
            "--width",
            width,
        ])
    };
    let flat = |_: f64, _: f64| 0.0;
    // The terrain lies somewhere else altogether.
    let (_, text) = field(&survey((4980, 5440), (-60, 60), flat), "50");
    assert!(text.contains(BEYOND), "{text}");
    // It ends at 60 m, the profile at 100 m.
    let (_, text) = field(&survey((-20, 440), (-60, 60), flat), "100");
    assert!(text.contains(BEYOND), "{text}");
    // It reaches as far.
    let (_, text) = field(&survey((-20, 440), (-120, 120), flat), "100");
    assert!(!text.contains(BEYOND), "{text}");
}

/// The rolling sphere touches the ground some 45 m beside the line: a
/// terrain 30 m wide does not hold that ground, and the check says so.
#[test]
fn a_sphere_beyond_the_terrain_says_so() {
    let d = Dir::new("sphere");
    let ex = root().join("examples/lightning");
    let model = ex.join("shielded-line.ohl.json");
    let weather = ex.join("weather-cases.ohlwc");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&model).unwrap()).unwrap();
    let feet: Vec<[f64; 3]> = v["structures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let p = &s["position"];
            [0, 1, 2].map(|k| p[k].as_f64().unwrap())
        })
        .collect();
    d.write(
        "r.ohlr",
        &rules(
            "[[lightning_rule]]\nname = \"sphere\"\ncases = [\"max temperature\"]\n\
             method = \"sphere\"\nstriking_distance = 45.0\n",
        ),
    );
    let check = |half: f64| {
        // Ground points beside the line's spans, on a grid.
        let step = (half / 20.0).max(10.0);
        let low = |k: usize| feet.iter().map(|p| p[k]).fold(f64::MAX, f64::min) - half;
        let high = |k: usize| feet.iter().map(|p| p[k]).fold(f64::MIN, f64::max) + half;
        let mut csv = String::from("x,y,z\n");
        let mut x = low(0);
        while x <= high(0) {
            let mut y = low(1);
            while y <= high(1) {
                let near = feet.windows(2).any(|s| {
                    let (a, b) = (s[0], s[1]);
                    let u = [b[0] - a[0], b[1] - a[1]];
                    let t = ((x - a[0]) * u[0] + (y - a[1]) * u[1]) / (u[0] * u[0] + u[1] * u[1]);
                    let t = t.clamp(0.0, 1.0);
                    (x - a[0] - t * u[0]).hypot(y - a[1] - t * u[1]) <= half
                });
                if near {
                    csv.push_str(&format!("{x},{y},{}\n", feet[0][2]));
                }
                y += step;
            }
            x += step;
        }
        d.write("g.csv", &csv);
        d.run(&[
            "lightning",
            model.to_str().unwrap(),
            "--weather",
            weather.to_str().unwrap(),
            "--rules",
            "r.ohlr",
            "--terrain",
            "g.csv",
        ])
    };
    let (_, text) = check(30.0);
    assert!(text.contains("the sphere comes in lower"), "{text}");
    // (The margin is looked for with spheres up to some 300 m.)
    let (_, text) = check(700.0);
    assert!(!text.contains("the sphere comes in lower"), "{text}");
}

/// A rule of points (vegetation) with a survey that has none of them and
/// no point cloud: the thermal limit left the rule out, unsaid.
#[test]
fn a_point_rule_without_points_is_not_checked() {
    let d = Dir::new("points");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0, 600.0]], &[0.0]));
    d.write("g.csv", &survey((-20, 640), (-60, 60), |_, _| 0.0));
    d.write("w.ohlwc", CASES);
    let trees =
        "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\nradial = \"7 m\"\n";
    d.write("r.ohlr", &rules(&format!("{GROUND_8}{trees}")));
    for args in [
        &["thermal", "clearance-limit", "l.ohl.json"][..],
        &["line", "l.ohl.json", "--weather", "w.ohlwc"],
    ] {
        let mut args = args.to_vec();
        args.extend(["--rules", "r.ohlr", "--terrain", "g.csv"]);
        let (code, text) = d.run(&args);
        assert_eq!(code, 3, "{args:?}: {text}");
        assert!(
            text.contains("NOT CHECKED") && text.contains("Trees"),
            "{args:?}: {text}"
        );
    }
}

/// Two choices that make a field smaller say so in its results
/// (2026-12-24: the notes of the runs were the same word for word).
#[test]
fn a_field_s_choices_not_on_the_safe_side_are_said() {
    let d = Dir::new("choices");
    let model = common::example("synthetic-line.ohl.json");
    let field = |kind: &str, extra: &[&str]| {
        let mut args = vec!["electrical", kind, model.to_str().unwrap(), "--width", "20"];
        args.extend(extra);
        let (code, text) = d.run(&args);
        assert_eq!(code, 0, "{text}");
        text
    };
    let amps = ["--current", "Example 1=1000"];
    let two_d = [&amps[..], &["--two-d"]].concat();
    let mean = "at the span's mean height";
    let jumpers = "jumper(s) are left out";
    let text = field("magnetic", &two_d);
    assert!(!text.contains(mean) && !text.contains(jumpers), "{text}");
    let text = field("magnetic", &[&two_d[..], &["--mean-heights"]].concat());
    assert!(text.contains(mean), "{text}");
    assert!(!field("magnetic", &amps).contains(jumpers));
    let text = field("magnetic", &[&amps[..], &["--no-jumpers"]].concat());
    assert!(text.contains(jumpers), "{text}");
    assert!(!field("electric", &["--plane"]).contains(jumpers));
    let text = field("electric", &["--plane", "--no-jumpers"]);
    assert!(text.contains(jumpers), "{text}");
}

/// A bank beside the line (z = y for y > 0) 16.1 m from a wire 22.8 m up
/// at mid-span (22.8 / √2), 18 m required; the survey ends 5 m beside the
/// wire, where the ground is still 18.5 m away: "18.48 m", status 0. The
/// ground is not known as far out as the rule needs it.
#[test]
fn ground_that_ends_beside_the_wires_is_said() {
    let d = Dir::new("beside");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules("[[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nradial = \"18 m\"\n"),
    );
    let bank = |ys: &[i32]| {
        let mut out = String::from("x,y,z\n");
        for x in (-40..=340).step_by(20) {
            for &y in ys {
                out.push_str(&format!("{x},{y},{}\n", y.max(0)));
            }
        }
        out
    };
    let weather = ["--weather", "w.ohlwc", "--rules", "r.ohlr"];
    let runs = |ground: &str| {
        d.write("g.csv", ground);
        [
            &["line", "l.ohl.json"][..],
            &["zones", "l.ohl.json", "--measure", "radial"],
            &[
                "thermal",
                "clearance-limit",
                "l.ohl.json",
                "--max-temp",
                "20",
            ],
        ]
        .map(|a| {
            let mut args = a.to_vec();
            args.extend(&weather);
            args.extend(["--terrain", "g.csv"]);
            if a[0] == "thermal" {
                args.extend(["--case", "still"]);
            }
            d.run(&args)
        })
    };
    // The whole bank: below the rule.
    for (code, text) in runs(&bank(&[-40, -20, 0, 5, 20, 40])) {
        assert!(
            code == 1 && (text.contains("16.11") || text.contains("below")),
            "{text}"
        );
        assert!(!text.contains("ground ends"), "{text}");
    }
    for (code, text) in runs(&bank(&[-40, -20, 0, 5])) {
        assert_eq!(code, 3, "{text}");
        assert!(
            text.contains(
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Ground\": the ground ends nearer to 1 \
                 span than the 18."
            ) && text.contains("S1 span 1 (5.0 m beside it)"),
            "{text}"
        );
    }
    // Ground as far as needed, no bank: all checked.
    for (code, text) in runs(&survey((-40, 340), (-60, 60), |_, _| 0.0)) {
        assert_eq!(code, 0, "{text}");
    }
}

/// A span of 900 m in a storm swings 60.8 m from its chord: a tree 7.1 m
/// beside the wire there and a bank 8.1 m from it, 12.6 m required (5 m and
/// 0.02 m/kV at 380 kV), lie beyond the 60 m of the point cloud that were
/// read: "0 wires below", status 0, for the tree. Now read as far as the
/// rules look from the wires where they swing.
#[test]
fn points_and_ground_are_read_as_far_as_the_wires_swing() {
    let d = Dir::new("swing");
    d.write("l.ohl.json", &line(&[&[0.0, 900.0]], &[0.0]));
    d.write(
        "w.ohlwc",
        &format!(
            "{CASES}[[case]]\nname = \"storm\"\ntemperature = \"10 °C\"\n\
             wind_pressure = \"1200 Pa\"\n"
        ),
    );
    let rule = |name: &str, target: &str| {
        rules(&format!(
            "[[rule]]\nname = \"{name}\"\ntarget = \"{target}\"\n\
             radial = {{ base = \"5 m\", per_kv = 0.02 }}\n"
        ))
    };
    d.write("trees.ohlr", &(rule("Trees", "points") + "classes = [5]\n"));
    d.write("ground.ohlr", &rule("Ground", "ground"));
    let mut cloud = vec![point(450.0, 68.0, 1.3, 5)];
    for i in -2..=92 {
        for j in -50..=50 {
            let y = 2.0 * f64::from(j);
            let z = if y >= 66.0 { -5.0 } else { -90.0 };
            cloud.push(point(10.0 * f64::from(i), y, z, 2));
        }
    }
    let las = d.0.join("c.las");
    ohl_lidar::classify::write_las(&las, &cloud, &ohl_core::budget::Budget::new()).unwrap();
    let (code, text) = run_bare(&d.0, &["pointcloud", "import", "c.las", "--into", "c.ohl"]);
    assert_eq!(code, 0, "{text}");
    let check = |args: &[&str], case: &str| {
        let mut all = args.to_vec();
        all.extend(["--weather", "w.ohlwc", "--case", case]);
        d.run(&all)
    };
    let of_line =
        |rules: &'static str| ["line", "l.ohl.json", "--rules", rules, "--lidar", "c.las"];
    let (code, text) = check(&of_line("trees.ohlr"), "storm");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("radial 7.13 m (1 below)"), "{text}");
    assert!(
        text.contains(
            "read within 80.0 m of the spans' chords, as far as the check looks (--corridor 60 m)"
        ),
        "{text}"
    );
    let (code, text) = check(&of_line("ground.ohlr"), "storm");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("radial 8.10 m"), "{text}");
    // In still air the 60 m do: read once.
    let (_, text) = check(&of_line("ground.ohlr"), "still");
    assert!(!text.contains("read within"), "{text}");
    assert_eq!(text.matches("\npoints: ").count(), 1, "{text}");
    // `ohl zones`, the ground from the project's cloud.
    let zones = |rules: &'static str| {
        [
            "zones",
            "l.ohl.json",
            "--measure",
            "radial",
            "--rules",
            rules,
            "--cloud",
            "c.ohl",
        ]
    };
    let (code, text) = check(&zones("ground.ohlr"), "storm");
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("8.10") && text.contains("ground: read within"),
        "{text}"
    );
    let (code, text) = check(&zones("trees.ohlr"), "storm");
    assert_eq!(code, 1, "{text}");
    // The thermal limit, whose base case has the wind.
    let mut args = vec!["thermal", "clearance-limit"];
    args.extend(&of_line("ground.ohlr")[1..]);
    args.extend(["--max-temp", "20"]);
    let (code, text) = check(&args, "storm");
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("read within"), "{text}");
}

/// A point cloud that ends 8 m beside a line in still air, 12 m required to
/// trees: what stands farther out was not scanned, and "nothing within
/// reach" with status 0. With points as far as the rule looks: all checked;
/// a pond of 14 m there is said too (no points either).
#[test]
fn points_that_end_beside_the_wires_are_said() {
    let d = Dir::new("scan");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules(
            "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\n\
             radial = \"12 m\"\n",
        ),
    );
    // A point every 3 m, a tree far below the wires; a single noise point.
    let scan = |there: &dyn Fn(f64, f64) -> bool| {
        let mut cloud = vec![point(150.0, 0.0, 1.0, 5), point(150.0, -11.0, 1.0, 7)];
        for i in -20..=120 {
            for j in -25..=25 {
                let (x, y) = (3.0 * f64::from(i), 3.0 * f64::from(j));
                if there(x, y) {
                    cloud.push(point(x, y, 0.0, 2));
                }
            }
        }
        let budget = ohl_core::budget::Budget::new();
        ohl_lidar::classify::write_las(&d.0.join("c.las"), &cloud, &budget).unwrap();
        let _ = std::fs::remove_file(d.0.join("c.ohl"));
        let import = ["pointcloud", "import", "c.las", "--into", "c.ohl"];
        let (code, text) = run_bare(&d.0, &import);
        assert_eq!(code, 0, "{text}");
        let copc = ["pointcloud", "export", "c.ohl", "--out", "c.copc.laz"];
        let (code, text) = run_bare(&d.0, &copc);
        assert_eq!(code, 0, "{text}");
        let rules = ["--rules", "r.ohlr", "--weather", "w.ohlwc"];
        let zones = ["zones", "l.ohl.json", "--measure", "radial", "--cloud"];
        let limit = [
            "thermal",
            "clearance-limit",
            "l.ohl.json",
            "--case",
            "still",
        ];
        let run = |args: &[&str]| d.run(&[args, &rules].concat());
        [
            run(&["line", "l.ohl.json", "--lidar", "c.las"]),
            run(&["line", "l.ohl.json", "--pointcloud", "c.ohl"]),
            run(&["line", "l.ohl.json", "--pointcloud", "c.copc.laz"]),
            run(&[&zones[..], &["c.ohl"]].concat()),
            run(&[&limit[..], &["--max-temp", "20", "--lidar", "c.las"]].concat()),
        ]
    };
    for (code, text) in scan(&|_, _| true) {
        assert_eq!(code, 0, "{text}");
        assert!(!text.contains("without any point"), "{text}");
    }
    let pond = |x: f64, y: f64| (x - 100.0).abs() < 7.0 && (y - 16.0).abs() < 7.0;
    for (code, text) in scan(&|x, y| !pond(x, y)) {
        assert_eq!(code, 3, "{text}");
        assert!(
            text.contains("without any point nearer to 1 span"),
            "{text}"
        );
    }
    for (code, text) in scan(&|_, y| y > -8.0) {
        assert_eq!(code, 3, "{text}");
        assert!(
            text.contains(
                "NOT CHECKED, NOT ON THE SAFE SIDE: rule \"Trees\": the point cloud has places \
                 without any point nearer to 1 span than the 12."
            ),
            "{text}"
        );
        // The last points lie 6 m beside the wire: at most that, and at
        // most a cell less.
        let there = text.split("S1 span 1 (").nth(1).unwrap();
        let there: f64 = there.split(" m beside it").next().unwrap().parse().unwrap();
        assert!(there <= 9.0 && there > 3.0, "{there} {text}");
    }
    // The tree check.
    let (code, text) = d.run(&[
        "lidar",
        "vegetation",
        "l.ohl.json",
        "--pointcloud",
        "c.ohl",
        "--weather",
        "w.ohlwc",
        "--case",
        "still",
        "--clearance",
        "5",
    ]);
    assert_eq!(code, 3, "{text}");
    assert!(
        text.contains("without any point nearer to 1 span than the 5."),
        "{text}"
    );
}

/// A command that computes with a project's points while another program
/// imports into it, half of the files in: refused, naming the file not in
/// (before 2026-12-28: "all checked", a tree in the second file left out);
/// the same command afterwards finds the tree. What does not read the points
/// runs.
#[test]
fn a_cloud_being_imported_into_is_not_checked() {
    let d = Dir::new("importing");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules(
            "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\n\
             radial = \"12 m\"\n",
        ),
    );
    let budget = ohl_core::budget::Budget::new();
    let mut ground = vec![point(150.0, 0.0, 1.0, 5)];
    for i in -20..=120 {
        for j in -25..=25 {
            ground.push(point(3.0 * f64::from(i), 3.0 * f64::from(j), 0.0, 2));
        }
    }
    let tiles = ["a.las", "b.las"].map(|n| d.0.join(n));
    ohl_lidar::classify::write_las(&tiles[0], &ground, &budget).unwrap();
    let tree = [point(150.0, 3.0, 25.0, 5)];
    ohl_lidar::classify::write_las(&tiles[1], &tree, &budget).unwrap();
    let rules = ["--rules", "r.ohlr", "--weather", "w.ohlwc"];
    let zones = [
        "zones",
        "l.ohl.json",
        "--measure",
        "radial",
        "--cloud",
        "c.ohl",
    ];
    let checks = || {
        [
            d.run(&[&["line", "l.ohl.json", "--pointcloud", "c.ohl"], &rules[..]].concat()),
            d.run(&[&zones[..], &rules].concat()),
        ]
    };
    let mut during = Vec::new();
    ohl_pointcloud::Store::open(&d.0.join("c.ohl"))
        .unwrap()
        .import_tiles("c", &tiles, "", None, 64.0, 0.001, &budget, |k, _, _| {
            if k == 0 {
                during.extend(checks());
                let copy = ["pointcloud", "export", "c.ohl", "--out", "c.laz"];
                during.push(run_bare(&d.0, &copy));
                let (code, text) = run_bare(&d.0, &["pointcloud", "info", "c.ohl"]);
                assert_eq!(code, 0, "{text}");
                assert!(
                    text.contains("NOT WHOLE") && text.contains("b.las"),
                    "{text}"
                );
            }
        })
        .unwrap();
    assert_eq!(during.len(), 3);
    for (code, text) in &during {
        assert_ne!(*code, 0, "{text}");
        assert!(text.contains("b.las of an import not in yet"), "{text}");
    }
    assert!(during[..2].iter().all(|(_, t)| t.contains("NOT CHECKED")));
    assert!(!d.0.join("c.laz").exists());
    for (code, text) in checks() {
        assert_eq!(code, 1, "{text}");
        assert!(!text.contains("not in yet"), "{text}");
    }
}

/// Files of an import cut off that are lost: only `--yes` goes on without
/// them; then every result on the points says so, by name, status 3 and never
/// "all checked", until they are imported.
#[test]
fn lost_files_are_named_with_every_result_until_they_are_in() {
    let d = Dir::new("lost-files");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules(
            "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\n\
             radial = \"12 m\"\n",
        ),
    );
    let budget = ohl_core::budget::Budget::new();
    let mut ground = vec![point(150.0, 0.0, 1.0, 5)];
    for i in -20..=120 {
        for j in -25..=25 {
            ground.push(point(3.0 * f64::from(i), 3.0 * f64::from(j), 0.0, 2));
        }
    }
    ohl_lidar::classify::write_las(&d.0.join("a.las"), &ground, &budget).unwrap();
    let tree = [point(150.0, 3.0, 25.0, 5)];
    ohl_lidar::classify::write_las(&d.0.join("b.las"), &tree, &budget).unwrap();
    let import = |file: &str| run_bare(&d.0, &["pointcloud", "import", file, "--into", "c.ohl"]);
    let (code, text) = import("a.las");
    assert_eq!(code, 0, "{text}");
    let lost = std::path::absolute(d.0.join("b.las")).unwrap();
    ohl_project_file::open(&d.0.join("c.ohl"))
        .unwrap()
        .execute(
            "INSERT INTO pointcloud_importing (cloud, path, began)
             SELECT id, ?1, datetime('now', '-4 hours') FROM pointcloud",
            [lost.display().to_string()],
        )
        .unwrap();
    let rules = ["--rules", "r.ohlr", "--weather", "w.ohlwc"];
    let still = ["--case", "still"];
    let results = || {
        let run = |args: &[&str]| d.run(args);
        let zones = ["zones", "l.ohl.json", "--measure", "radial", "--cloud"];
        let limit = [
            "thermal",
            "clearance-limit",
            "l.ohl.json",
            "--max-temp",
            "20",
        ];
        let cloud = ["--pointcloud", "c.ohl"];
        [
            run(&[&["line", "l.ohl.json"], &cloud[..], &rules].concat()),
            run(&[&zones[..], &["c.ohl"], &rules].concat()),
            run(&[&limit[..], &still, &cloud, &rules].concat()),
            run(&[
                &["lidar", "vegetation", "l.ohl.json", "--clearance", "5"],
                &cloud[..],
                &["--weather", "w.ohlwc"],
                &still,
            ]
            .concat()),
        ]
    };
    for (code, text) in results() {
        assert_ne!(code, 0, "{text}");
        assert!(text.contains("b.las of an import not in yet"), "{text}");
    }
    // Asked without --yes: named, nothing done.
    let without = ["pointcloud", "without", "c.ohl"];
    let (code, text) = run_bare(&d.0, &without);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("b.las") && text.contains("nothing changed"),
        "{text}"
    );
    assert_ne!(results()[0].0, 0);
    let (code, text) = run_bare(&d.0, &[&without[..], &["--yes"]].concat());
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("b.las") && text.contains("gone on without"),
        "{text}"
    );
    for (code, text) in results() {
        assert_eq!(code, 3, "{text}");
        assert!(
            text.contains("NOT ON THE SAFE SIDE: the LiDAR points of 1 file(s)"),
            "{text}"
        );
        assert!(text.contains("missing: b.las."), "{text}");
        assert!(!text.contains("all checked"), "{text}");
    }
    // A sheet is passed on without what the command said: it says it itself.
    let sheet = |out: &str, page: &[&str]| {
        d.write(
            "drawn.ohl.json",
            &with_route(&line(&[&[0.0, 300.0]], &[0.0])),
        );
        let drawing = ["drawing", "drawn.ohl.json", "--format", "svg", "--out", out];
        let model = ["--weather", "w.ohlwc", "--pointcloud", "c.ohl"];
        let (code, text) = d.run(&[&drawing[..], &model, &still, page].concat());
        assert_eq!(code, 0, "{text}");
        let files = std::fs::read_dir(d.0.join(out)).unwrap();
        let svg = files.map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap());
        (text, svg.collect::<Vec<_>>())
    };
    let short = "NOT ALL CHECKED: without the LiDAR points of b.las";
    for (out, page) in [("whole", &[][..]), ("sheets", &["--page", "A3"])] {
        let (text, svg) = sheet(out, page);
        assert!(text.contains("missing: b.las."), "{text}");
        assert!(!svg.is_empty() && svg.iter().all(|s| s.contains(short)));
    }
    for args in [
        &["info", "c.ohl"][..],
        &["export", "c.ohl", "--out", "c.laz"],
    ] {
        let (code, text) = run_bare(&d.0, &[&["pointcloud"], args].concat());
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("missing: b.las."), "{text}");
    }
    // The file exported is opened by others: a text beside it says so.
    let beside = d.0.join("c.laz.NOT-ALL-POINTS.txt");
    assert!(std::fs::read_to_string(&beside).unwrap().contains("b.las"));
    // The comparison of two versions too.
    let compared = |says: bool| {
        let (code, text) = run_bare(&d.0, &["project", "diff", "c.ohl"]);
        assert_eq!(code, 0, "{text}");
        assert_eq!(text.contains("missing: b.las."), says, "{text}");
    };
    for args in [
        &["project", "import", "l.ohl.json", "--into", "c.ohl"][..],
        &["project", "commit", "c.ohl", "--message", "start"],
    ] {
        let (code, text) = run_bare(&d.0, &[args, &["--user", "tester"]].concat());
        assert_eq!(code, 0, "{text}");
    }
    compared(true);
    // They are found again: the tree is, too.
    let (code, text) = import("b.las");
    assert_eq!(code, 0, "{text}");
    let found = results();
    for (code, text) in [&found[0], &found[1], &found[3]] {
        assert_eq!(*code, 1, "{text}");
        assert!(!text.contains("missing: "), "{text}");
    }
    compared(false);
    let export = ["pointcloud", "export", "c.ohl", "--out", "c.laz"];
    let (code, text) = run_bare(&d.0, &export);
    assert!(code == 0 && !text.contains("missing: "), "{text}");
    assert!(!beside.exists());
    let (text, svg) = sheet("found", &["--page", "A3"]);
    assert!(!text.contains("missing: "), "{text}");
    assert!(!svg.is_empty() && svg.iter().all(|s| !s.contains("NOT ALL CHECKED")));
}

/// `ohl clearance galloping` and `row` too: 1 with a pair or a wire not
/// kept, 0 with all kept, 3 with no pair to compare, 2 for an error (0, 0, 0
/// and 1 before).
#[test]
fn galloping_and_the_right_of_way_end_with_a_status() {
    let d = Dir::new("swing");
    let two = line(&[&[0.0, 300.0]], &[4.0, -4.0]);
    d.write("two.ohl.json", &with_route(&two));
    d.write("no-route.ohl.json", &two);
    d.write("one.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    let weather = ["--weather", "w.ohlwc"];
    let gallop = |line: &str, required: &str| {
        d.write(
            "g.ohlg",
            &format!(
                "format = \"ohl-galloping\"\nversion = 1\nname = \"t\"\nrequired = \"{required}\"\n\
                 [[method]]\nname = \"loop\"\nloops = 1\nmajor = {{ sag = 1.0 }}\n\
                 minor = {{ major = 0.4 }}\n"
            ),
        );
        d.run(
            &[
                &["clearance", "galloping", line, "--params", "g.ohlg"],
                &weather[..],
            ]
            .concat(),
        )
    };
    // Two level wires 8 m apart, a sag of about 7 m: ellipses about 3 m wide.
    for (line, required, status) in [
        ("two.ohl.json", "1 m", 0),
        ("two.ohl.json", "7 m", 1),
        ("one.ohl.json", "1 m", 3),
        ("gone.ohl.json", "1 m", 2),
    ] {
        let (code, text) = gallop(line, required);
        assert_eq!(code, status, "{text}");
        assert_eq!(text.contains("no two wires"), status == 3, "{text}");
        assert_eq!(text.contains("NOT ALL CHECKED"), status == 3, "{text}");
    }
    for (line, width, status) in [
        ("two.ohl.json", "10", 0),
        ("two.ohl.json", "3", 1),
        // (No centreline to measure from.)
        ("no-route.ohl.json", "10", 3),
        ("gone.ohl.json", "10", 2),
    ] {
        let half = ["--half-width", width];
        let (code, text) = d.run(&[&["clearance", "row", line], &weather[..], &half].concat());
        assert_eq!(code, status, "{text}");
    }
}

/// `ohl lidar vegetation` ends as the clearance commands do: 1 with a tree
/// too near, whatever else is left out; 3 with none, where the falling trees
/// have no ground to stand on, the cloud no point of the classes, or a
/// section no solution; 2 for an error. Each ended with 0 before, an error
/// with 1.
#[test]
fn the_tree_check_ends_with_a_status() {
    let d = Dir::new("trees");
    d.write("l.ohl.json", &line(&[&[0.0, 300.0]], &[0.0]));
    d.write("w.ohlwc", CASES);
    let budget = ohl_core::budget::Budget::new();
    let ground: Vec<_> = (-20..=120)
        .flat_map(|i| (-25..=25).map(move |j| [3.0 * f64::from(i), 3.0 * f64::from(j)]))
        .map(|[x, y]| point(x, y, 0.0, 2))
        .collect();
    let trees = |line: &str, points: &[ohl_lidar::LidarPoint], more: &[&str]| {
        ohl_lidar::classify::write_las(&d.0.join("c.las"), points, &budget).unwrap();
        let check = ["lidar", "vegetation", line, "--lidar", "c.las"];
        let still = ["--weather", "w.ohlwc", "--case", "still"];
        d.run(&[&check[..], &still, &["--clearance", "5"], more].concat())
    };
    let with = |tree: ohl_lidar::LidarPoint| [&ground[..], &[tree]].concat();
    let (low, near) = (point(150.0, 0.0, 1.0, 5), point(150.0, 3.0, 25.0, 5));
    let marked = "NOT CHECKED, NOT ON THE SAFE SIDE: ";
    let (code, text) = trees("l.ohl.json", &with(low), &["--fall-in"]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("NOT CHECKED"), "{text}");
    let (code, text) = trees("l.ohl.json", &with(near), &["--fall-in"]);
    assert_eq!(code, 1, "{text}");
    // No ground: the falling trees are left out, only where asked for.
    let (code, text) = trees("l.ohl.json", &[low], &["--fall-in"]);
    assert_eq!(code, 3, "{text}");
    assert!(text.contains(&format!("{marked}trees that could fall")));
    assert!(text.contains("; NOT ALL CHECKED: see the"), "{text}");
    assert_eq!(trees("l.ohl.json", &[near], &["--fall-in"]).0, 1);
    // No point of the class.
    let (code, text) = trees("l.ohl.json", &ground, &[]);
    assert_eq!(code, 3, "{text}");
    assert!(
        text.contains(&format!("{marked}no vegetation points")),
        "{text}"
    );
    // The points counted, held or not: the same status in batches.
    for held in ["0", "1"] {
        let held = ["--held-points", held];
        let (code, text) = trees("l.ohl.json", &ground, &held);
        assert_eq!(code, 3, "{text}");
        assert!(
            text.contains(&format!("{marked}no vegetation points")),
            "{text}"
        );
        for (tree, status) in [(low, 0), (near, 1)] {
            let two = [&with(low)[..], &[tree]].concat();
            let (code, text) = trees("l.ohl.json", &two, &held);
            assert_eq!(code, status, "{text}");
            assert!(!text.contains("NOT CHECKED"), "{text}");
        }
    }
    // A section without a solution: strung with 1 N.
    let bad = line(&[&[0.0, 300.0], &[2000.0, 2300.0]], &[0.0]);
    let mut bad: Value = serde_json::from_str(&bad).unwrap();
    bad["sections"][1]["stringing"]["horizontal_tension"] = json!(1.0);
    d.write("bad.ohl.json", &bad.to_string());
    trees("l.ohl.json", &with(low), &[]);
    let cables = root().join("libraries/cables").display().to_string();
    let out = common::ohl_watched(
        &d.0,
        &[
            "lidar",
            "vegetation",
            "bad.ohl.json",
            "--lidar",
            "c.las",
            "--weather",
            "w.ohlwc",
            "--library",
            &cables,
        ],
    );
    let (code, text) = (out.status.code(), common::text(&out));
    assert_eq!(code, Some(3), "{text}");
    assert!(
        text.contains(&format!("{marked}case \"still\"")) && text.contains("section R1 not solved"),
        "{text}"
    );
    assert_eq!(trees("gone.ohl.json", &with(low), &[]).0, 2);
}

/// 1 N typed for 1000 N (2026-12-29): the section's wire hangs many
/// kilometres low, and the checks on points looked as far beside the whole
/// line, until the computer had no memory left. The section is named with
/// why, and the other one is checked as without it.
#[test]
fn a_section_strung_with_one_newton_widens_no_search() {
    let d = Dir::new("one-newton");
    let two = line(&[&[0.0, 300.0], &[2000.0, 2300.0]], &[0.0]);
    let mut bad: Value = serde_json::from_str(&two).unwrap();
    bad["sections"][1]["stringing"]["horizontal_tension"] = json!(1.0);
    d.write("bad.ohl.json", &bad.to_string());
    d.write("w.ohlwc", CASES);
    d.write(
        "r.ohlr",
        &rules(
            "[[rule]]\nname = \"Trees\"\ntarget = \"points\"\nclasses = [5]\n\
             radial = \"12 m\"\n",
        ),
    );
    // Ground every 3 m along the first section, a tree beside its wire.
    let mut cloud = vec![point(150.0, 3.0, 25.0, 5)];
    for i in -20..=120 {
        for j in -25..=25 {
            cloud.push(point(3.0 * f64::from(i), 3.0 * f64::from(j), 0.0, 2));
        }
    }
    let budget = ohl_core::budget::Budget::new();
    ohl_lidar::classify::write_las(&d.0.join("c.las"), &cloud, &budget).unwrap();
    let import = ["pointcloud", "import", "c.las", "--into", "c.ohl"];
    assert_eq!(run_bare(&d.0, &import).0, 0);
    let cables = root().join("libraries/cables").display().to_string();
    let of = ["bad.ohl.json", "--weather", "w.ohlwc", "--library", &cables];
    let rules = ["--rules", "r.ohlr"];
    for (args, found) in [
        (
            [&["lidar", "vegetation"], &of[..], &["--lidar", "c.las"]].concat(),
            "S1 span 0",
        ),
        (
            [&["line"], &of[..], &rules, &["--lidar", "c.las"]].concat(),
            "S1",
        ),
        (
            [&["line"], &of[..], &rules, &["--pointcloud", "c.ohl"]].concat(),
            "S1",
        ),
        (
            [
                &["zones"],
                &of[..],
                &rules,
                &["--measure", "radial", "--cloud", "c.ohl"],
            ]
            .concat(),
            "S1",
        ),
        (
            [
                &["thermal", "clearance-limit"],
                &of[..],
                &rules,
                &["--case", "still", "--max-temp", "20", "--lidar", "c.las"],
            ]
            .concat(),
            "S1",
        ),
    ] {
        let out = common::ohl_watched(&d.0, &args);
        let said = common::text(&out);
        assert_ne!(out.status.code(), None, "{args:?}: {said}");
        let named = |l: &str| l.contains("R1") && l.contains("no usable solution");
        assert!(said.lines().any(named), "{args:?}: {said}");
        assert!(said.contains(found), "{args:?}: {said}");
    }
}

/// A rule for the vehicles on a road (80 coded points) of a voltage that no
/// wire has checks none of them: said as unchecked, and that the rule does
/// not apply; one of the wires' 220 kV checks them.
#[test]
fn a_rule_of_a_voltage_no_wire_has_does_not_apply() {
    let d = Dir::new("voltage");
    let ex = |name: &str| common::example(name).to_str().unwrap().to_owned();
    let (model, survey, codes, weather) = (
        ex("synthetic-line.ohl.json"),
        ex("synthetic-survey.csv"),
        ex("survey-codes.ohlc"),
        ex("weather-cases.ohlwc"),
    );
    let runs = |kv: u32| {
        d.write(
            "r.ohlr",
            &rules(&format!(
                "[[rule]]\nname = \"Vehicles\"\ntarget = \"points\"\nclasses = [11]\n\
                 radial = \"1 m\"\nvoltages = [{kv}]\n\
                 [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nradial = \"1 m\"\n"
            )),
        );
        [
            &["line", &model, "--weather", &weather, "--lidar-classes"][..],
            &["thermal", "clearance-limit", &model, "--lidar-classes"],
            &[
                "zones",
                &model,
                "--measure",
                "radial",
                "--weather",
                &weather,
                "--lidar-classes",
            ],
        ]
        .map(|a| {
            let mut args = a.to_vec();
            args.extend([&codes, "--rules", "r.ohlr", "--terrain", &survey]);
            d.run(&args).1
        })
    };
    let left = "NOT ON THE SAFE SIDE: 80 coded survey point(s) that stay ground";
    let [line, thermal, zones] = runs(110);
    for text in [&line, &thermal, &zones] {
        assert!(text.contains(left), "{text}");
        assert!(!text.contains("of the point rules' classes"), "{text}");
        assert!(!text.contains("NOT CHECKED: no points"), "{text}");
    }
    assert!(
        line.contains("does not apply: \"Vehicles\": no wire of 110 kV"),
        "{line}"
    );
    assert!(
        zones.contains("no wire of 110 kV: 1 rule row not used"),
        "{zones}"
    );
    for text in runs(220) {
        assert!(!text.contains(left), "{text}");
        assert!(!text.contains("no wire of"), "{text}");
    }
}

/// `ohl` run in `dir`: its exit status and everything it says.
fn run_bare(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = ohl_in(dir, args);
    (out.status.code().unwrap(), common::text(&out))
}

fn point(x: f64, y: f64, z: f64, class: u8) -> ohl_lidar::LidarPoint {
    ohl_lidar::LidarPoint {
        x,
        y,
        z,
        class,
        intensity: 0,
        return_number: 1,
        number_of_returns: 1,
    }
}

/// A string whose assembly no library holds: its section does not solve and
/// a note says NOT CHECKED, so no command ends with the status 0 (2026-12-29:
/// each counts its notes, not only the list of what its rules did not
/// check). `ohl line` ends with an error: a section it was to solve did not.
#[test]
fn a_note_not_checked_is_no_status_0() {
    let d = Dir::new("notes");
    let mut l: Value =
        serde_json::from_str(&line(&[&[0.0, 300.0], &[2000.0, 2300.0]], &[0.0])).unwrap();
    d.write("whole.ohl.json", &l.to_string());
    let dead_end = &mut l["structures"][2];
    dead_end["points"] = json!([{"label": "A", "position": [1995.0, 0.0, 30.0]}]);
    dead_end["strings"] = json!([{
        "label": "S", "top": "A", "wire": "W0", "length": 5.0, "angle_deg": 90.0,
        "direction_deg": 0.0, "insulator": "nobody-s"
    }]);
    d.write("l.ohl.json", &l.to_string());
    d.write("g.csv", &survey((-20, 2340), (-60, 60), |_, _| 0.0));
    d.write("w.ohlwc", CASES);
    d.write("r.ohlr", &rules(GROUND_8));
    let ground = ["--rules", "r.ohlr", "--terrain", "g.csv"];
    let ambient = root().join("examples/synthetic-line/thermal-ambient.ohlta");
    let ambient = ["--ambient", ambient.to_str().unwrap()];
    let check = [
        &["thermal", "clearance-check", "--current", "300"],
        &ambient[..],
    ]
    .concat();
    let commands: [&[&str]; 4] = [
        &["line"],
        &["zones", "--measure", "vertical", "--weather", "w.ohlwc"],
        &["thermal", "clearance-limit"],
        &check,
    ];
    let mut wrong = Vec::new();
    for command in commands {
        let end = |file| {
            let n = if command[0] == "thermal" { 2 } else { 1 };
            d.run(&[&command[..n], &[file], &command[n..], &ground].concat())
        };
        let (code, text) = end("whole.ohl.json");
        assert_eq!(code, 0, "{command:?}: {text}");
        let (code, text) = end("l.ohl.json");
        let is = if command == ["line"] { 2 } else { 3 };
        if code != is || (is == 3 && !text.contains("NOT CHECKED")) {
            wrong.push(format!("{command:?}: status {code}\n{text}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
