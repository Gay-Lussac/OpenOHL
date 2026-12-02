// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl bom` on the typed example line: the text lists the wire lengths
//! per section; `--wires-csv` writes one row per section and jumper, then
//! the totals per wire type and role; `--csv` keeps its columns.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn ohl_bom_writes_the_wire_lengths_per_section() {
    let ex = root().join("examples/synthetic-line");
    let dir = std::env::temp_dir().join(format!("ohl-bom-wires-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (csv, wires) = (dir.join("bom.csv"), dir.join("wires.csv"));
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("bom")
        .arg(ex.join("synthetic-line-typed.ohl.json"))
        .arg("--cost")
        .arg(ex.join("unit-costs.ohlcost"))
        .arg("--csv")
        .arg(&csv)
        .arg("--wires-csv")
        .arg(&wires)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("Wire lengths per section"), "{text}");
    assert!(
        text.contains("Wire totals per wire type and role"),
        "{text}"
    );
    let bom = std::fs::read_to_string(&csv).unwrap();
    assert!(bom.starts_with("category,item,quantity,unit,unit_price,amount,currency\n"));
    let table = std::fs::read_to_string(&wires).unwrap();
    let mut lines = table.lines();
    assert_eq!(lines.next(), Some(ohl_bom_header()));
    let kinds: Vec<&str> = lines.map(|l| l.split(',').next().unwrap()).collect();
    // S1, S2, S3; the jumper; conductor and jumper totals.
    assert_eq!(
        kinds,
        ["section", "section", "section", "jumper", "total", "total"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn ohl_bom_header() -> &'static str {
    "kind,id,from_structure,to_structure,cable,role,spans,wires,length_per_wire_m,length_m,\
temperature_c,method,estimate"
}
