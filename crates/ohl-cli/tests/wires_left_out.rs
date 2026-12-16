// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Every command that reads a wire library says the wire types it left
//! out, each once and on the standard error: its standard output, and
//! what it writes, are the ones without the faulty file.

use std::path::{Path, PathBuf};

mod common;
use common::{example, ohl, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const FAULTY: &str = "[[cable]]\nid = \"faulty-1\"\nname = \"Faulty\"\n";

/// How the faulty wire type is said.
const SAID: &str = "faulty.ohlw: wire type faulty-1 left out: does not read: ";

/// A folder `tag` with the shipped example wires, beside it one with a
/// faulty file too.
fn folders(tag: &str) -> (PathBuf, String, String) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-wires-{tag}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    for name in ["good", "faulty"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::copy(
            root().join("libraries/cables/acsr-examples.ohlw"),
            dir.join(name).join("acsr-examples.ohlw"),
        )
        .unwrap();
    }
    std::fs::write(dir.join("faulty/faulty.ohlw"), FAULTY).unwrap();
    let path = |name: &str| dir.join(name).display().to_string();
    let (good, faulty) = (path("good"), path("faulty"));
    (dir, good, faulty)
}

fn ex(name: &str) -> String {
    example(name).display().to_string()
}

/// The lines of a run's standard error on wires left out.
fn said(out: &std::process::Output) -> Vec<String> {
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .filter(|l| l.starts_with("warning: wire library:"))
        .map(str::to_owned)
        .collect()
}

/// The run says the faulty wire type once, not on its standard output.
fn says_once(out: &std::process::Output) {
    let said = said(out);
    assert_eq!(said.len(), 1, "{}", text(out));
    assert!(said[0].contains(SAID), "{said:?}");
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("faulty-1"),
        "{}",
        text(out)
    );
}

#[test]
fn commands_say_the_wire_types_left_out() {
    let (dir, good, faulty) = folders("commands");
    let line = ex("synthetic-line.ohl.json");
    let typed = ex("synthetic-line-typed.ohl.json");
    let (weather, structures) = (ex("weather-cases.ohlwc"), ex("Structures"));
    let internal = dir.join("internal.ohlr");
    std::fs::write(
        &internal,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"invented 0.5 m\"\ncases = [\"everyday\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    let internal = internal.display().to_string();
    let (tension, ambient) = (ex("tension-rules.ohlr"), ex("thermal-ambient.ohlta"));
    let cost = ex("unit-costs.ohlcost");
    // Each command, and whether its standard output says no time.
    let commands: [(Vec<&str>, bool); 6] = [
        (vec!["bom", &typed, "--cost", &cost], true),
        (
            vec![
                "thermal",
                "ampacity",
                "--wire-type",
                "acsr-drake-26-7",
                "--ambient",
                &ambient,
                "--max-temp",
                "75",
            ],
            true,
        ),
        (
            vec![
                "tensions",
                &line,
                "--weather",
                &weather,
                "--rules",
                &tension,
            ],
            false,
        ),
        (
            vec![
                "clearance",
                "row",
                &line,
                "--weather",
                &weather,
                "--half-width",
                "30",
            ],
            false,
        ),
        (
            vec![
                "internal",
                &typed,
                "--structures",
                &structures,
                "--weather",
                &weather,
                "--rules",
                &internal,
            ],
            false,
        ),
        // Reads its wires twice: for the report, for its check.
        (
            vec![
                "report",
                "internal",
                &typed,
                "--structures",
                &structures,
                "--weather",
                &weather,
                "--rules",
                &internal,
            ],
            false,
        ),
    ];
    for (command, same) in commands {
        let run = |library: &str| {
            let mut args = command.clone();
            args.extend(["--library", library]);
            ohl(&args)
        };
        let (with, without) = (run(&faulty), run(&good));
        assert_eq!(with.status.code(), without.status.code(), "{command:?}");
        assert!(
            matches!(with.status.code(), Some(0 | 1)),
            "{command:?}: {}",
            text(&with)
        );
        assert!(said(&without).is_empty(), "{command:?}: {}", text(&without));
        says_once(&with);
        if same {
            assert_eq!(with.stdout, without.stdout, "{command:?}");
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// A project: `apply --solve` with the library given, and the impact of a
/// change with the project's own library.
#[test]
fn projects_say_the_wire_types_left_out() {
    let (dir, good, faulty) = folders("projects");
    let read = |p: &Path| std::fs::read_to_string(p).unwrap();
    let line = ohl_line::Line::from_json(&read(&example("synthetic-line.ohl.json"))).unwrap();
    let project = dir.join("p.ohl");
    let mut s = ohl_session::Session::open(&project).unwrap();
    s.import(&line, "tester").unwrap();
    s.keep_library_files(
        "tester",
        &[
            (
                "cables".into(),
                "acsr-examples.ohlw".into(),
                Some(read(&Path::new(&good).join("acsr-examples.ohlw"))),
            ),
            ("cables".into(), "faulty.ohlw".into(), Some(FAULTY.into())),
        ],
    )
    .unwrap();
    s.commit("tester", "start").unwrap();
    drop(s);
    let project = project.display().to_string();
    let command = r#"{"op": "set_wind_factor", "section": "S1", "spans": [1, 2], "factor": 1.3}"#;
    let out = ohl(&[
        "project",
        "apply",
        &project,
        "--user",
        "tester",
        command,
        "--solve",
        "--library",
        &faulty,
    ]);
    assert!(out.status.success(), "{}", text(&out));
    says_once(&out);
    // The project's own wires are those solved with, not the shipped ones
    // a state without any would take; said once for both states.
    let out = ohl(&["project", "diff", &project, "--impact"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("engineering impact"), "{}", text(&out));
    says_once(&out);
    std::fs::remove_dir_all(&dir).ok();
}
