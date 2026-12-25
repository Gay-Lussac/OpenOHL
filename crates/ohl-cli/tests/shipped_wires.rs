// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The shipped wires in the commands: beyond where their curves are known,
//! `ohl line` and `ohl sagtension` say so.

mod common;
use common::{ohl, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn a_shipped_wire_beyond_its_known_curves_is_said() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-shipped-wires-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let cables = root().join("libraries/cables").display().to_string();
    let line = dir.join("l.ohl.json").display().to_string();
    std::fs::write(
        &line,
        r#"{"format": "ohl-line", "version": 6, "name": "invented", "crs": "local",
 "structures": [
  {"id": "T1", "position": [0, 0, 0], "orientation_deg": -90,
   "wires": [{"label": "W1", "position": [0, 0, 60], "set": 1}]},
  {"id": "T2", "position": [300, 0, 0], "orientation_deg": -90,
   "wires": [{"label": "W1", "position": [300, 0, 60], "set": 1}]}
 ],
 "sections": [{"id": "S", "cable": "us-acsr-pelican", "bundle": 1,
  "points": [{"structure": "T1", "set": 1}, {"structure": "T2", "set": 1}],
  "stringing": {"kind": "tension", "horizontal_tension": 12000.0, "temperature": 15.0}}]}"#,
    )
    .unwrap();
    let heavy = ["--ice-thickness", "25", "--wind-pressure", "400"];
    let run = |more: &[&str]| {
        text(&ohl(
            &[&["line", &line, "--library", &cables], more].concat()
        ))
    };
    assert!(!run(&[]).contains("stress-strain"), "{}", run(&[]));
    assert!(run(&heavy).contains("stress-strain"), "{}", run(&heavy));

    let job = dir.join("job.toml").display().to_string();
    let write = |ice: &str| {
        std::fs::write(
            &job,
            format!(
                "cable = \"us-acsr-pelican\"\nlibrary = '{cables}'\nspans = [{{ span = \"300 m\" }}]\n\
                 [reference]\nweather = \"everyday\"\n\
                 [[weather]]\nname = \"everyday\"\ntemperature = \"15 °C\"\n\
                 [[weather]]\nname = \"ice\"\ntemperature = \"-5 °C\"\nice_thickness = \"{ice}\"\n\
                 wind_pressure = \"400 Pa\"\n\
                 [[criterion]]\nweather = \"everyday\"\nlimit = \"horizontal_ratio\"\nvalue = 0.2\n"
            ),
        )
        .unwrap();
        text(&ohl(&["sagtension", &job]))
    };
    let (light, heavy) = (write("1 mm"), write("30 mm"));
    assert!(
        !light.contains("max_strain") && !light.contains("beyond"),
        "{light}"
    );
    assert!(heavy.contains("stress-strain"), "{heavy}");
    std::fs::remove_dir_all(&dir).ok();
}
