// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl parts` (roadmap O31): the bill of parts of the typed example line
//! from the parts library next to it, and from a project holding it; a
//! route's bill; the CSV and the exchange file.

use std::process::Command;

mod common;
use common::root;

fn ohl(args: &[&std::ffi::OsStr]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .args(args)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
fn ohl_parts_from_the_library_next_to_the_line_and_in_a_project() {
    let ex = root().join("examples/synthetic-line");
    let dir = std::env::temp_dir().join(format!("ohl-parts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let line = ex.join("synthetic-line-typed.ohl.json");
    let (csv, totals, json) = (
        dir.join("rows.csv"),
        dir.join("totals.csv"),
        dir.join("bill.json"),
    );
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        line.as_os_str(),
        "--csv".as_ref(),
        csv.as_os_str(),
        "--totals-csv".as_ref(),
        totals.as_os_str(),
        "--json".as_ref(),
        json.as_os_str(),
    ]);
    assert!(ok, "{text}");
    assert!(
        text.contains("(next to the line): parts.ohlparts"),
        "{text}"
    );
    assert!(text.contains("EX-BODY-02"), "{text}");
    assert!(
        text.contains("note: T7: structure type type-06 not in the parts library"),
        "{text}"
    );
    let rows = std::fs::read_to_string(&csv).unwrap();
    assert!(rows.starts_with("structure,routes,structure_type,extension,source,via,part,"));
    let totals = std::fs::read_to_string(&totals).unwrap();
    assert!(totals.contains("\nEX-EARTH-ROD,"), "{totals}");
    let exchange: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(exchange["format"], "ohl-parts-bill");
    assert_eq!(exchange["scope"], "line");

    // A route: only its structures.
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        line.as_os_str(),
        "--route".as_ref(),
        "branch".as_ref(),
        "--per-structure".as_ref(),
    ]);
    assert!(ok, "{text}");
    assert!(!text.contains("\nT1:"), "{text}");
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        line.as_os_str(),
        "--route".as_ref(),
        "nowhere".as_ref(),
    ]);
    assert!(
        !ok && text.contains("--route nowhere: no such route"),
        "{text}"
    );

    // A project holding the library: its own, not the files next to it.
    let project = dir.join("p.ohl");
    let (ok, text) = ohl(&[
        "project".as_ref(),
        "import".as_ref(),
        line.as_os_str(),
        "--into".as_ref(),
        project.as_os_str(),
        "--user".as_ref(),
        "tester".as_ref(),
    ]);
    assert!(ok, "{text}");
    // The library file put into the project as a command (kind `parts`).
    let name = "parts.ohlparts";
    let put = serde_json::json!({
        "op": "put", "kind": "library", "id": format!("parts/{name}"),
        "value": {
            "id": format!("parts/{name}"), "kind": "parts", "name": name,
            "text": std::fs::read_to_string(ex.join(name)).unwrap(),
        },
    });
    let op = dir.join("put.json");
    std::fs::write(&op, put.to_string()).unwrap();
    let at = format!("@{}", op.display());
    let (ok, text) = ohl(&[
        "project".as_ref(),
        "apply".as_ref(),
        project.as_os_str(),
        "--user".as_ref(),
        "tester".as_ref(),
        at.as_ref(),
    ]);
    assert!(ok, "{text}");
    for f in ["Structures", "Insulators"] {
        let to = dir.join(f);
        std::fs::create_dir_all(&to).unwrap();
        for e in std::fs::read_dir(ex.join(f)).unwrap() {
            let e = e.unwrap().path();
            std::fs::copy(&e, to.join(e.file_name().unwrap())).unwrap();
        }
    }
    let (ok, text) = ohl(&["parts".as_ref(), project.as_os_str()]);
    assert!(ok, "{text}");
    assert!(
        text.contains("parts: the project's: parts.ohlparts"),
        "{text}"
    );
    assert!(text.contains("EX-BODY-03"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}
