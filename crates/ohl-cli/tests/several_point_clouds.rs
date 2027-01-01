// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A project with several point clouds: a command that is not told which one
//! to read, or is told one that is not there, refuses, names those there are
//! and how to name one.

use std::path::Path;

mod common;
use common::{example, ohl, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn text(p: &Path) -> String {
    p.display().to_string()
}

#[test]
fn a_command_names_the_clouds_to_choose_from() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-several-clouds-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("two.ohl");
    let line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    let f = text(&file);
    let las = text(&example("synthetic-lidar.las"));
    for name in ["scan-1", "scan-2"] {
        let out = ohl(&["pointcloud", "import", &las, "--into", &f, "--name", name]);
        assert!(out.status.success());
    }
    let rules = text(&example("clearance-rules.ohlr"));
    let weather = text(&example("weather-cases.ohlwc"));
    let cables = text(&root().join("libraries/cables"));
    let checked = [
        "--library",
        &cables,
        "--weather",
        &weather,
        "--rules",
        &rules,
    ];
    let drawn = text(&dir.join("sheets"));
    let las_out = text(&dir.join("x.las"));
    // (`cloud`: how the command is told the cloud.)
    let runs: [(&str, Vec<&str>, &str); 6] = [
        (
            "line",
            [&["line", &f][..], &checked].concat(),
            "--pointcloud",
        ),
        (
            "zones",
            [&["zones", &f, "--measure", "vertical"][..], &checked].concat(),
            "--cloud",
        ),
        (
            "drawing",
            [&["drawing", &f, "--out", &drawn][..], &checked].concat(),
            "--pointcloud",
        ),
        (
            "gradient",
            vec!["electrical", "gradient", &f, "--library", &cables],
            "",
        ),
        // (The points as the ground on purpose: whose, is not guessed.)
        (
            "gradient on the points",
            vec![
                "electrical",
                "gradient",
                &f,
                "--library",
                &cables,
                "--lidar-ground",
            ],
            "",
        ),
        (
            "export",
            vec!["pointcloud", "export", &f, "--out", &las_out],
            "--name",
        ),
    ];
    let wrong = format!("{f}#nosuch");
    for (what, args, cloud) in &runs {
        // Not told: the project's own file.
        let mut none = args.clone();
        if *cloud == "--pointcloud" {
            none.extend([*cloud, &f]);
        }
        let mut other = args.clone();
        match *cloud {
            "" => {}
            "--name" => other.extend([*cloud, "nosuch"]),
            _ => other.extend([*cloud, &wrong]),
        }
        for (asked, args) in [("none", &none), ("nosuch", &other)] {
            let out = ohl(args);
            let said = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success(), "{what}, {asked}");
            for part in ["\"scan-1\", \"scan-2\"", "FILE.ohl#NAME"] {
                assert!(said.contains(part), "{what}, {asked}: {said}");
            }
            if asked == "nosuch" && !cloud.is_empty() {
                assert!(said.contains("no point cloud \"nosuch\""), "{what}: {said}");
            }
        }
    }
}
