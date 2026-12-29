// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl structures fe` says a bolt's strength that is not its grade's
//! (2026-12-25), as OHL-Structure's results do: on an invented structure
//! whose bolts of 5.6 are written with 800 MPa; with the grade's strength
//! nothing is said.

use std::process::Command;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

fn fe(name: &str, ultimate: &str) -> String {
    let text = format!(
        r#"id = "P"
name = "a member with its bolts (invented)"
kind = "lattice"
[analysis]
nonlinear = false
self_weight = false
capacity = "simple"
[[material]]
id = "steel"
elasticity = "210 GPa"
yield = "355 MPa"
[[section]]
id = "s"
material = "steel"
area = "10 cm2"
iy = "200 cm4"
iz = "200 cm4"
[[node]]
id = "N1"
point = [0, 0, 0]
support = "fixed"
[[node]]
id = "N2"
point = [0, 0, 4]
[[member]]
id = "C"
nodes = ["N1", "N2"]
section = "s"
kind = "frame"
design = {{ bolts = {{ diameter = "16 mm", count = 2, grade = "5.6", ultimate = "{ultimate}" }} }}
[[load]]
node = "N2"
force = ["10 kN", "0 kN", "0 kN"]
"#
    );
    let d = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-strengths-{}-{name}", std::process::id())),
    );
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("p.ohls");
    std::fs::write(&p, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(["structures".as_ref(), "fe".as_ref(), p.as_os_str()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.code().is_some_and(|c| c != 2),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    text
}

#[test]
fn a_strength_that_is_not_its_grades_is_said() {
    let text = fe("above", "800 MPa");
    assert_eq!(
        text.matches(
            "NOT ON THE SAFE SIDE: bolts of grade 5.6 written with an ultimate strength of \
             800 MPa, the grade's is 500 MPa"
        )
        .count(),
        1,
        "{text}"
    );
    assert!(text.contains("1 member(s) (C)"), "{text}");
    let text = fe("own", "500 MPa");
    assert!(!text.contains("ultimate strength"), "{text}");
}
