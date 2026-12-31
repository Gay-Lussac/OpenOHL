// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project that keeps terrain surfaces, none chosen for the checks: every
//! command that needs a ground says that none is chosen and what it takes
//! instead, in the words of OHL-Design; not where one is given or chosen.

use std::path::{Path, PathBuf};

mod common;
use common::{example, ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const SAID: &str = "NOT ON THE SAFE SIDE: no ground is chosen for this run, though the project \
                    keeps the terrain surface \"survey\"";

fn text(p: &Path) -> String {
    p.display().to_string()
}

/// The example line as a project keeping its survey as the surface
/// "survey"; `cloud`: with its LiDAR points.
fn project(dir: &Path, cloud: bool) -> PathBuf {
    let file = dir.join(if cloud { "cloud.ohl" } else { "bare.ohl" });
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let into = text(&file);
    let survey = text(&example("synthetic-survey.csv"));
    let import = |args: &[&str]| {
        let out = ohl(args);
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    import(&[
        "surface", "import", &survey, "--into", &into, "--user", "tester", "--name", "survey",
    ]);
    if cloud {
        let las = text(&example("synthetic-lidar.las"));
        import(&["pointcloud", "import", &las, "--into", &into]);
    }
    file
}

#[test]
fn a_run_without_a_chosen_ground_says_so() {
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
        let runs: [(&str, Vec<&str>); 6] = [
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
            ("staking", vec!["staking", &f]),
            ("heights", vec!["report", "heights", &f, "--html", &page]),
            ("summary", vec!["report", "summary", &f, "--html", &page]),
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
        for (what, args) in &runs {
            let t = said(args);
            assert!(t.contains(SAID), "{what}, cloud {cloud}: {t}");
            // (These two never take the points.)
            let of_points = cloud && !matches!(*what, "staking" | "heights" | "summary");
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
