// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wind at any direction (decided 2026-11-15: "the current cases need
//! to be identical"): the example lines solved in every weather case and
//! load case without a direction — and an old (version 4) load case file
//! with the structure bodies' angles in the old convention — give the same
//! output, bit for bit, as the program before the change. The digests
//! below were taken from the program before the change (2026-11-15) with
//! these very inputs: the points, spans, structure loads and usage CSVs
//! (every number as written, to the last digit).
//!
//! Every value here is INVENTED (the example's own invented cases).
//!
//! To take the digests of another program (e.g. the one before a change):
//! `OHL_REGRESSION_BIN=/path/to/ohl OHL_REGRESSION_PRINT=1 cargo test -p
//! ohl-cli --test wind_direction_identical -- --nocapture`.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The example's weather cases (a copy: the test keeps its own inputs).
const WEATHER: &str = r#"format = "ohl-weather-cases"
version = 1
name = "Synthetic example cases"

[[case]]
name = "everyday"
temperature = "10 °C"

[[case]]
name = "max temperature"
temperature = "80 °C"

[[case]]
name = "glaze ice"
temperature = "-5 °C"
ice_thickness = "12.7 mm"
ice_density = "913 kg/m³"

[[case]]
name = "rime ice + wind"
temperature = "-5 °C"
ice_load = "20 N/m"
ice_density = "500 kg/m³"
wind_pressure = "200 Pa"

[[case]]
name = "high wind"
temperature = "15 °C"
wind_pressure = "600 Pa"

[[case]]
name = "high wind from the left"
temperature = "15 °C"
wind_pressure = "600 Pa"
wind_from = "left"
"#;

/// Load cases of versions 1 and 4: factors, the wires' side, the bodies'
/// directions in the old convention (0° from the right, 90° from ahead).
const LOAD_CASES: &str = r#"format = "ohl-load-cases"
version = 4

[[case]]
name = "everyday"
weather = "everyday"

[[case]]
name = "wind"
weather = "high wind"
transverse = 1.4

[[case]]
name = "ice"
weather = "glaze ice"
condition = "creep"
vertical = 1.3
strength = 0.9

[[case]]
name = "wind left"
weather = "high wind"
wind_from = "left"
transverse = 1.4

[[case]]
name = "body 30"
weather = "high wind"
transverse = 1.3
longitudinal = 1.1
[case.structure]
direction = 30

[[case]]
name = "body 137.25"
weather = "rime ice + wind"
[case.structure]
direction = 137.25
wind_factor = 1.2

[[case]]
name = "body 0.1, wires from the left"
weather = "high wind from the left"
[case.structure]
direction = 0.1

[[case]]
name = "body ahead"
weather = "high wind"
[case.structure]
direction = "ahead"
"#;

/// FNV-1a, 64 bits.
fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The digest of every CSV of `ohl line` on `line` with the cases above.
fn digest(line: &str, tag: &str) -> u64 {
    let bin = std::env::var("OHL_REGRESSION_BIN").unwrap_or(env!("CARGO_BIN_EXE_ohl").into());
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-wind-identical-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let (w, lc) = (dir.join("w.ohlwc"), dir.join("lc.ohllc"));
    std::fs::write(&w, WEATHER).unwrap();
    std::fs::write(&lc, LOAD_CASES).unwrap();
    let files = ["points.csv", "spans.csv", "loads.csv", "usage.csv"];
    let out = Command::new(bin)
        .current_dir(root())
        .arg("line")
        .arg(root().join("examples/synthetic-line").join(line))
        .arg("--weather")
        .arg(&w)
        .arg("--load-cases")
        .arg(&lc)
        .arg("--csv")
        .arg(dir.join(files[0]))
        .arg("--spans-csv")
        .arg(dir.join(files[1]))
        .arg("--loads-csv")
        .arg(dir.join(files[2]))
        .arg("--usage-csv")
        .arg(dir.join(files[3]))
        .output()
        .unwrap();
    // (Until 2026-12-31 the invented branch jumper was too short in the high
    // wind from the left, an error since that day; its sag at 15 °C is 3.5 m
    // now, 1.5 m before.)
    assert!(
        out.status.success(),
        "{:?} {} {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut h = 0xcbf2_9ce4_8422_2325;
    for f in files {
        let text = std::fs::read(dir.join(f)).unwrap();
        assert!(!text.is_empty(), "{f}");
        h = fnv(&text, h);
    }
    let _ = std::fs::remove_dir_all(&dir);
    if std::env::var("OHL_REGRESSION_PRINT").is_ok() {
        println!("{line}: {h:#018x}");
    }
    h
}

/// 2026-12-07: the example line names its creep case (`everyday`), so
/// its load case *ice* (glaze ice after creep) is solved: the loads CSV
/// gains its 13 rows and the usage CSV's 7 ice rows their values instead
/// of "not solved" — the points and spans CSVs the same byte for byte,
/// every other row the same: a new digest (before: 0x7931_8a05_edbf_e400).
/// 2026-12-31: the branch jumper J-T3-branch with a sag of 3.5 m at 15 °C (1.5 m
/// before: too short in the high wind from the left); compared field by
/// field: its larger weight only, up to 36 N in the loads of T3, 4 N in the
/// tensions, 4 mm in the points and 0.9 m in T3's weight span: a new digest
/// (before: 0x62a1_b720_74a4_cf7a).
#[test]
fn the_example_line_gives_the_same_results_as_before() {
    assert_eq!(
        digest("synthetic-line.ohl.json", "plain"),
        0xb793_b852_7970_255f
    );
}

/// 2026-11-18: ASCE 10-97 moved into its bundled plugin — every number
/// the same (the CSVs compared column by column), only the usage CSV's
/// notes now name the plugin's method ("… — method asce10-97 of the
/// plugin asce10"): a new digest (before: 0x0e5e_5589_c259_806e).
/// 2026-11-24: the wind bands' "NOT ON THE SAFE SIDE" label in the loads
/// CSV says why and what makes it safe (its field now quoted: it holds a
/// comma); with those words taken out the files hash to the digest before
/// (0x99b0_4263_1f60_c370) — every number the same.
/// 2026-12-07: the typed example names its creep case too: the ice case's
/// 13 load rows added and its 7 usage rows computed (before: not solved),
/// every other row the same: a new digest (before: 0x63eb_65a4_b38f_afc8).
/// 2026-12-21: what the structure check left out is said in the usage
/// CSV's columns `notes` and `incomplete` (T2, T4 and T6 in every case:
/// members beyond KL/r 200, no wind on a body without library profiles,
/// the generic pole check); compared field by field, every number of the
/// four files the same: a new digest (before: 0xd013_aa4b_406e_1d0c).
/// 2026-12-22: a member beyond a limit of the code fails, and the example
/// tower type-02 has the buckling lengths that hold its long members at
/// their middle; compared field by field: points, spans and loads the same,
/// in the usage CSV only the rows of T2 and T4 (their usage by the model,
/// what governs, the notes): a new digest (before: 0x5766_1652_86a2_f19a).
/// 2026-12-24: ASCE 10-97 with its own modulus of elasticity (200 GPa), and
/// what a pole's bending adds at every height; compared field by field:
/// points, spans and loads the same, in the usage CSV only the usage of T2
/// and T4 by the model (5 % higher in every case: 31.2 to 32.7 % in *wind*)
/// and of the pole T6 in two cases (10.7 to 10.8 %, 9.0 to 8.8 %): a new
/// digest (before: 0x0002_92ce_fbbf_12de).
/// 2026-12-26: the members of the example tower type-02 say that what their
/// own weight's bending adds is not known (its sections give no modulus);
/// compared field by field: every number of the four files the same, only
/// `notes` and `incomplete` of the usage CSV in the 16 rows of T2 and T4: a
/// new digest (before: 0x3cac_2f2d_1b06_1ac3).
/// 2026-12-31: the longer branch jumper, as above: up to 45 N in the loads of
/// T3, 5 N in the tensions, 5 mm in the points, 1 % in T3's usage (250.8 to
/// 251.8 % in *ice*): a new digest (before: 0x593a_af29_1ee1_7f3d).
#[test]
fn the_typed_example_line_gives_the_same_results_as_before() {
    assert_eq!(
        digest("synthetic-line-typed.ohl.json", "typed"),
        0xc74d_9b14_e6b0_d6e0
    );
}
