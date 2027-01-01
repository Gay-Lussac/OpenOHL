// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project that keeps terrain surfaces, none chosen for the checks: every
//! command that needs a ground takes the only one and names it; of several
//! it takes none, says so and what it takes instead, in the words of
//! OHL-Design; not where one is given or chosen, nor the LiDAR points on
//! purpose.

use std::path::{Path, PathBuf};

mod common;
use common::{example, ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const SAID: &str = "NOT ON THE SAFE SIDE: no ground is chosen for this run, though the project \
                    keeps 2 terrain surfaces";
const ONLY: &str = "surface survey, the only one the project keeps (none is chosen for the checks)";

fn text(p: &Path) -> String {
    p.display().to_string()
}

/// The example's survey into the project `file` as the surface `name`.
fn keep(file: &Path, name: &str) {
    let survey = text(&example("synthetic-survey.csv"));
    done(&[
        "surface",
        "import",
        &survey,
        "--into",
        &text(file),
        "--user",
        "tester",
        "--name",
        name,
    ]);
}

/// `ohl` run with these arguments, without an error.
fn done(args: &[&str]) {
    let out = ohl(args);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The example line as a project keeping its survey as the surface
/// "survey", with a change not committed; `cloud`: with its LiDAR points.
fn project(dir: &Path, cloud: bool) -> PathBuf {
    let file = dir.join(if cloud { "cloud.ohl" } else { "bare.ohl" });
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    let mut s = ohl_session::Session::open(&file).unwrap();
    s.import(&line, "tester").unwrap();
    s.commit("tester", "start").unwrap();
    drop(s);
    let into = text(&file);
    let change = r#"{"op": "set_wind_factor", "section": "S1", "spans": [1, 2], "factor": 1.3}"#;
    done(&["project", "apply", &into, "--user", "tester", change]);
    keep(&file, "survey");
    if cloud {
        let las = text(&example("synthetic-lidar.las"));
        done(&["pointcloud", "import", &las, "--into", &into]);
    }
    file
}

#[test]
fn a_run_takes_the_only_surface_and_says_where_none_of_several_is_chosen() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-no-ground-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("ground.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
         cases = [\"max temperature\"]\n\n[wind]\nsteps = false\n",
    )
    .unwrap();
    let shield = dir.join("shield.ohlr");
    std::fs::write(
        &shield,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[lightning_rule]]\nname = \"rule\"\ncases = [\"max temperature\"]\n\
         method = \"angle\"\nouter_angle = 30.0\ninner_angle = 45.0\n",
    )
    .unwrap();
    let weather = text(&example("weather-cases.ohlwc"));
    let cables = text(&root().join("libraries/cables"));
    let page = text(&dir.join("page.html"));
    for cloud in [false, true] {
        let file = project(&dir, cloud);
        let f = text(&file);
        let runs: [(&str, Vec<&str>); 9] = [
            (
                "zones",
                vec![
                    "zones",
                    &f,
                    "--rules",
                    rules.to_str().unwrap(),
                    "--weather",
                    &weather,
                ],
            ),
            (
                "lightning",
                vec![
                    "lightning",
                    &f,
                    "--rules",
                    shield.to_str().unwrap(),
                    "--weather",
                    &weather,
                    "--case",
                    "max temperature",
                ],
            ),
            ("gradient", vec!["electrical", "gradient", &f]),
            ("parameters", vec!["electrical", "parameters", &f]),
            ("staking", vec!["staking", &f]),
            ("heights", vec!["report", "heights", &f, "--html", &page]),
            ("summary", vec!["report", "summary", &f, "--html", &page]),
            (
                "clearances",
                vec![
                    "report",
                    "clearances",
                    &f,
                    "--rules",
                    rules.to_str().unwrap(),
                    "--weather",
                    &weather,
                    "--html",
                    &page,
                ],
            ),
            ("impact", vec!["project", "diff", &f, "--impact"]),
        ];
        let said = |args: &[&str]| {
            let mut all = args.to_vec();
            if !matches!(args[0], "staking") {
                all.extend(["--library", &cables]);
            }
            let out = ohl(&all);
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        };
        // The only one: taken, and named on a line of its own.
        for (what, args) in &runs {
            let t = said(args);
            let named = |l: &str| l.trim_start().starts_with("ground: ") && l.contains(ONLY);
            assert_eq!(t.lines().filter(|l| named(l)).count(), 1, "{what}: {t}");
            assert!(!t.contains("no ground is chosen"), "{what}: {t}");
        }
        // One of two: nobody's choice.
        keep(&file, "older");
        for (what, args) in &runs {
            let t = said(args);
            assert!(t.contains(SAID), "{what}, cloud {cloud}: {t}");
            assert!(!t.contains(ONLY), "{what}, cloud {cloud}: {t}");
            // (These never take the points.)
            let takes_points = !matches!(*what, "staking" | "heights" | "summary" | "impact");
            let of_points = cloud && takes_points;
            assert_eq!(
                t.contains("made from the LiDAR points is taken instead"),
                of_points,
                "{what}, cloud {cloud}: {t}"
            );
            // The surface given.
            let mut given = args.clone();
            given.extend(["--surface", "survey"]);
            let t = said(&given);
            assert!(!t.contains("no ground is chosen"), "{what} given: {t}");
            // The LiDAR points on purpose: nothing red; without any, no run.
            if takes_points {
                let mut points = args.clone();
                points.push("--lidar-ground");
                let t = said(&points);
                assert!(!t.contains("no ground is chosen"), "{what} points: {t}");
                let (made, none) = (t.contains("LiDAR ground"), t.contains("--lidar-ground: "));
                assert_eq!((made, none), (cloud, !cloud), "{what} points: {t}");
            }
        }
        ohl_session::Session::open(&file)
            .unwrap()
            .set_setting("app.check_surface", Some("survey"))
            .unwrap();
        for (what, args) in &runs {
            let t = said(args);
            assert!(!t.contains("no ground is chosen"), "{what} chosen: {t}");
        }
    }
}
