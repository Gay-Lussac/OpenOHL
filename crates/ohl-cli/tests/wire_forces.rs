// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line` says the force in every phase spacer, and calls a jumper that
//! would pull harder than its wire holds an error (2026-12-31). The line is
//! INVENTED: two wires of one span, the rear one half behind the front one,
//! and a jumper between two fixed points.

mod common;
use common::{ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The line; its jumper `length` m between points 4 m apart.
fn line(length: f64) -> String {
    let tower = |id: &str, x: f64, more: &str| {
        format!(
            r#"{{"id": "{id}", "position": [{x}, 0, 0], "orientation_deg": -90, "wires": [
                {{"label": "A", "position": [{x}, -1.5, 30], "set": 1}},
                {{"label": "B", "position": [{x}, 1.5, 30], "set": 2}}{more}]}}"#
        )
    };
    let section = |id: &str, set: u32, wind: f64| {
        format!(
            r#"{{"id": "{id}", "cable": "acsr-drake-26-7", "bundle": 1, "wind_factors": [{{"span": 0, "factor": {wind}}}],
                "points": [{{"structure": "T1", "set": {set}}}, {{"structure": "T2", "set": {set}}}],
                "span_points": [{{"label": "M", "span": 0, "at": {{"fraction": 0.5}},
                  "object": {{"kind": "clamp", "clamp_for": "spacer", "weight": 20}}}}],
                "stringing": {{"kind": "tension", "horizontal_tension": 20000,
                               "temperature": 15}}}}"#
        )
    };
    format!(
        r#"{{"format": "ohl-line", "version": 6, "name": "forces", "crs": "local",
          "structures": [{}, {}], "sections": [{}, {}],
          "spacers": [{{"id": "SP1", "a": {{"section": "S1", "point": "M"}},
            "b": {{"section": "S2", "point": "M"}}, "weight": 100, "compression": 10000}}],
          "jumpers": [{{"id": "J", "cable": "acsr-drake-26-7", "length": {length},
            "temperature": 15, "from": {{"structure": "T2", "set": 8}},
            "to": {{"structure": "T2", "set": 9}}}}]}}"#,
        tower("T1", 0.0, ""),
        tower(
            "T2",
            250.0,
            r#", {"label": "C", "position": [250, 8, 25], "set": 8},
                 {"label": "D", "position": [254, 8, 25], "set": 9}"#
        ),
        section("S1", 1, 1.0),
        section("S2", 2, 0.5),
    )
}

#[test]
fn the_spacers_force_is_said_and_a_jumper_no_wire_holds_is_an_error() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-wire-forces-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("w.ohlwc"),
        "[[case]]\nname = \"wind\"\ntemperature = \"15 °C\"\nwind_pressure = \"200 Pa\"\n",
    )
    .unwrap();
    let cables = root().join("libraries/cables").display().to_string();
    let run = |length: f64| {
        std::fs::write(dir.join("l.ohl.json"), line(length)).unwrap();
        let args = ["line", "l.ohl.json", "--weather", "w.ohlwc", "--library"];
        let out = ohl_in(&dir, &[&args[..], &[&cables]].concat());
        (out.status.code(), text(&out))
    };
    let (status, said) = run(4.5);
    assert_eq!(status, Some(0), "{said}");
    let spacer = said.lines().find(|l| l.contains("spacer SP1: "));
    let spacer = spacer.unwrap_or_else(|| panic!("{said}"));
    assert!(
        spacer.contains(" N of tension") || spacer.contains(" N of compression"),
        "{said}"
    );
    assert!(!said.contains("rated strength"), "{said}");
    let (status, said) = run(3.9);
    assert_eq!(status, Some(2), "{said}");
    let named = |l: &str| l.contains("J ") && l.contains("error: ") && l.contains("rated strength");
    assert!(said.lines().any(named), "{said}");
}
