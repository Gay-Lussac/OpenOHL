// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line` with clearance rules: a string without a weight or a wind
//! area is said, of this line and of the other lines it is checked against.

use std::path::{Path, PathBuf};

mod common;
use common::{example, ohl, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const WEIGHT: &str = "STRINGS WITHOUT A WEIGHT, NOT ON THE SAFE SIDE";
const WIND_AREA: &str = "STRINGS WITHOUT A WIND AREA, NOT ON THE SAFE SIDE";

/// The example line called `name`, moved by `dx` m along x, every string
/// with a weight and a wind area, or with neither.
fn line_file(dir: &Path, name: &str, dx: f64, values: bool) -> PathBuf {
    let text = std::fs::read_to_string(example("synthetic-line.ohl.json")).unwrap();
    let mut d: serde_json::Value = serde_json::from_str(&text).unwrap();
    d["name"] = name.into();
    let shift = |p: &mut serde_json::Value| p[0] = (p[0].as_f64().unwrap() + dx).into();
    for p in d["alignment_points"].as_array_mut().into_iter().flatten() {
        if p["position"].is_array() {
            shift(&mut p["position"]);
        }
    }
    for s in d["structures"].as_array_mut().unwrap() {
        shift(&mut s["position"]);
        for k in ["points", "wires"] {
            for p in s[k].as_array_mut().into_iter().flatten() {
                shift(&mut p["position"]);
            }
        }
        for x in s["strings"].as_array_mut().into_iter().flatten() {
            let x = x.as_object_mut().unwrap();
            for k in ["insulator", "weight", "wind_area"] {
                x.remove(k);
            }
            if values {
                x.insert("weight".into(), 900.0.into());
                x.insert("wind_area".into(), 0.9.into());
            }
        }
    }
    let path = dir.join(format!("{name}.ohl.json"));
    std::fs::write(&path, d.to_string()).unwrap();
    path
}

#[test]
fn strings_without_values_of_this_and_of_the_other_line_are_said() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-string-notes-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let rules = dir.join("rules.ohlr");
    std::fs::write(
        &rules,
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"test\"\n\n\
         [[rule]]\nname = \"others\"\ntarget = \"other_lines\"\nradial = \"3 m\"\n",
    )
    .unwrap();
    let cables = root().join("libraries/cables");
    // What is said, as (this line's, the other line's) notes on `what`.
    let run = |own: bool, other: bool| {
        let own = line_file(&dir, "own", 0.0, own);
        let other = line_file(&dir, "beside", 30.0, other);
        let args = [
            "line".as_ref(),
            own.as_os_str(),
            "--library".as_ref(),
            cables.as_os_str(),
            "--rules".as_ref(),
            rules.as_os_str(),
            "--other-line".as_ref(),
            other.as_os_str(),
        ];
        let done = ohl(&args);
        let out = text(&done);
        // (0: the clearances kept, 1: some not; 2 would be an error.)
        assert!(done.status.code().is_some_and(|c| c <= 1), "{out}");
        let said = |start: String| out.lines().any(|l| l.starts_with(&start));
        [WEIGHT, WIND_AREA].map(|w| {
            (
                said(format!("note: {w}")),
                said(format!("note: beside: {w}")),
            )
        })
    };
    assert_eq!(run(true, true), [(false, false); 2]);
    assert_eq!(run(true, false), [(false, true); 2]);
    assert_eq!(run(false, true), [(true, false); 2]);
    std::fs::remove_dir_all(&dir).ok();
}
