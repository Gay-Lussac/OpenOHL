// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl bom` on the typed example line: the text lists the wire lengths
//! per section; `--wires-csv` writes one row per section and jumper, then
//! the totals per wire type and role; `--csv` keeps its columns; with a
//! cost file's `[order]` the order lengths and `--drums-csv`.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn ohl_bom_writes_the_wire_lengths_per_section() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-bom-wires-{}", std::process::id())),
    );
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
    // (Under the rows the notes, each beginning with `# `.)
    let (notes, rows): (Vec<&str>, Vec<&str>) =
        lines.partition(|l| l.starts_with("# ") || l.starts_with("\"# "));
    assert!(table.ends_with(&format!("{}\n", notes.join("\n"))) && notes.len() == 2);
    let kinds: Vec<&str> = (rows.iter())
        .map(|l| l.split(',').next().unwrap())
        .collect();
    // S1, S2, S3; the jumper; conductor and jumper totals.
    assert_eq!(
        kinds,
        ["section", "section", "section", "jumper", "total", "total"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn ohl_bom_header() -> &'static str {
    "kind,id,from_structure,to_structure,cable,role,spans,wires,length_per_wire_m,length_m,\
temperature_c,method,estimate,order_length_per_wire_m,order_length_m,jumper_overlap_m,pieces,\
piece_length_m"
}

/// A cost file with `[order]` (version 2, 2026-12-02; `jumper_overlap`
/// version 3): the order lengths, the jumper's two halves
/// in the text and the wires CSV, the drum proposal in the text and
/// `--drums-csv`; the `--csv` columns as before.
#[test]
fn ohl_bom_writes_the_order_lengths_and_the_drums() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-bom-drums-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let cost = std::fs::read_to_string(ex.join("unit-costs.ohlcost"))
        .unwrap()
        .replace("version = 1\n", "version = 3\n")
        + "\n[order]\ntail = \"15 m\"\nallowance_percent = 1.0\njumper_overlap = \"1 m\"\n\n\
           [[order.cable]]\nid = \"acsr-drake-26-7\"\nmax_length = \"2000 m\"\n";
    let cost_path = dir.join("costs.ohlcost");
    std::fs::write(&cost_path, cost).unwrap();
    let (csv, wires, drums) = (
        dir.join("bom.csv"),
        dir.join("wires.csv"),
        dir.join("drums.csv"),
    );
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .arg("bom")
        .arg(ex.join("synthetic-line-typed.ohl.json"))
        .arg("--cost")
        .arg(&cost_path)
        .arg("--csv")
        .arg(&csv)
        .arg("--wires-csv")
        .arg(&wires)
        .arg("--drums-csv")
        .arg(&drums)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(text.contains("order total m"), "{text}");
    assert!(text.contains("Drum proposal"), "{text}");
    assert!(text.contains("(cost file), by the order lengths"), "{text}");
    let bom = std::fs::read_to_string(&csv).unwrap();
    assert!(bom.starts_with("category,item,quantity,unit,unit_price,amount,currency\n"));
    let table = std::fs::read_to_string(&wires).unwrap();
    let s1 = table.lines().find(|l| l.starts_with("section,")).unwrap();
    let cells: Vec<&str> = s1.split(',').collect();
    let cut: f64 = cells[8].parse().unwrap();
    let order: f64 = cells[13].parse().unwrap();
    assert!((order - (cut * 1.01 + 30.0)).abs() < 1e-9, "{s1}");
    // The jumper in two overlapping halves (version 3, 2026-12-02).
    let j = table.lines().find(|l| l.starts_with("jumper,")).unwrap();
    let cells: Vec<&str> = j.split(',').collect();
    let (cut, order): (f64, f64) = (cells[8].parse().unwrap(), cells[13].parse().unwrap());
    assert!((order - (cut * 1.01 + 1.0)).abs() < 1e-9, "{j}");
    assert_eq!((cells[15], cells[16]), ("1", "2"), "{j}");
    assert!(text.contains("2 × "), "{text}");
    let drums = std::fs::read_to_string(&drums).unwrap();
    assert!(drums.starts_with("drum,cable,max_length_m,"), "{drums}");
    assert!(drums.lines().count() > 1, "{drums}");
    assert!(drums.lines().any(|l| l.contains(",overlap,")), "{drums}");
    let _ = std::fs::remove_dir_all(&dir);
}
