// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl parts` (roadmap O31): the bill of parts of the typed example line
//! from the parts library next to it, and from a project holding it; a
//! route's bill; the CSV and the exchange file.

use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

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
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-parts-{}", std::process::id())),
    );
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

    // Compared with a branch (its own parts library: the same) and
    // with a revision: nothing changed, every structure existing.
    let (ok, text) = ohl(&[
        "project".as_ref(),
        "branch".as_ref(),
        project.as_os_str(),
        "as-built".as_ref(),
        "--user".as_ref(),
        "tester".as_ref(),
    ]);
    assert!(ok, "{text}");
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        project.as_os_str(),
        "--against".as_ref(),
        "as-built".as_ref(),
    ]);
    assert!(ok, "{text}");
    assert!(text.contains("compared with branch as-built in "), "{text}");
    assert!(
        text.contains("0 new, 7 existing, 0 moved, 0 type changed, 0 removed"),
        "{text}"
    );
    // Its own parts library; the structure types are next to the
    // project, not in it: the planned line's, said.
    assert!(!text.contains("keeps no parts library"), "{text}");
    assert!(
        text.contains(
            "branch as-built: keeps no structure types of its own: the planned line's used"
        ),
        "{text}"
    );
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        project.as_os_str(),
        "--against".as_ref(),
        "no-such-line".as_ref(),
    ]);
    assert!(!ok && text.contains("--against no-such-line: "), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `ohl parts --against` a tag of a project whose route holds a release of its
/// own of a structure type (2026-12-31; before, the tag's line took the
/// model's): nothing to order, nothing to take down.
#[test]
fn ohl_parts_against_a_tag_with_a_routes_own_types() {
    use ohl_session::{Command as Do, Kind, Session};
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-parts-tag-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.join("p.ohl");
    let line = ohl_line::Line::load(&ex.join("synthetic-line-typed.ohl.json")).unwrap();
    let mut s = Session::open(&project).unwrap();
    s.import(&line, "tester").unwrap();
    let mut files = vec![("parts", ex.join("parts.ohlparts"))];
    for e in std::fs::read_dir(ex.join("Structures")).unwrap() {
        let e = e.unwrap().path();
        if e.extension().is_some_and(|x| x == "ohls") {
            files.push(("structures", e));
        }
    }
    for (kind, file) in files {
        let name = file.file_name().unwrap().to_str().unwrap();
        let id = format!("{kind}/{name}");
        let value = serde_json::json!({
            "id": id, "kind": kind, "name": name,
            "text": std::fs::read_to_string(&file).unwrap(),
        });
        let put = Do::Put {
            kind: Kind::Library,
            id,
            value,
            ord: None,
        };
        s.apply("tester", put).unwrap();
    }
    let text = std::fs::read_to_string(ex.join("Structures/type-05.ohls")).unwrap();
    let at = text.find("[[string]]").unwrap();
    let end = at + text[at..].find("\n\n").unwrap();
    let second = text[at..end].replace("\"S1\"", "\"S2\"");
    let entry = ohl_session::country::RouteEntry {
        kind: "structures".into(),
        file: "type-05.ohls".into(),
        entry: "type-05".into(),
        version: "0123456789abcdef".into(),
        // (A second string beside the first one: INVENTED.)
        text: format!("{}\n\n{second}{}", &text[..end], &text[end..]),
        routes: vec!["branch".into()],
    };
    let entries = [(entry.id(), Some(entry.clone()))];
    s.library_pins_update_with("tester", &[], &entries, &Default::default(), "pinned")
        .unwrap()
        .unwrap();
    s.commit("tester", "as tagged").unwrap();
    s.tag("tester", "issued", None, "").unwrap();
    // A branch with a file of its own, its route on another release: one
    // string there.
    s.create_line("tester", "variant", "main").unwrap();
    s.select_line("variant").unwrap();
    let other = ohl_session::country::RouteEntry {
        version: "fedcba9876543210".into(),
        text: text.clone(),
        ..entry.clone()
    };
    let entries = [(entry.id(), None), (other.id(), Some(other))];
    s.library_pins_update_with("tester", &[], &entries, &Default::default(), "pinned")
        .unwrap()
        .unwrap();
    let files = s.library_files("structures").unwrap();
    let (name, file) = files.iter().find(|(n, _)| n != "type-05.ohls").unwrap();
    let file = format!("{file}\n# the variant's\n");
    s.put_library_file("tester", "structures", name, &file)
        .unwrap();
    s.select_line("main").unwrap();
    drop(s);
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        project.as_os_str(),
        "--against".as_ref(),
        "issued".as_ref(),
        "--per-structure".as_ref(),
    ]);
    assert!(ok, "{text}");
    assert!(
        text.contains("insulator string suspension 3.500 m × 2"),
        "{text}"
    );
    assert!(
        text.contains("0 new, 7 existing, 0 moved, 0 type changed, 0 removed"),
        "{text}"
    );
    for word in ["order", "dismantle"] {
        let line = text.lines().find(|l| l.trim_start().starts_with(word));
        assert!(line.is_none(), "{line:?}\n{text}");
    }
    assert!(!text.contains("library release"), "{text}");
    // With the branch: T6 of another release, whose parts the library does not
    // list: another type, taken down and ordered whole with the string more.
    let (ok, text) = ohl(&[
        "parts".as_ref(),
        project.as_os_str(),
        "--against".as_ref(),
        "variant".as_ref(),
    ]);
    assert!(ok, "{text}");
    assert!(
        text.contains("0 new, 6 existing, 0 moved, 1 type changed, 0 removed"),
        "{text}"
    );
    let changed = text.split("keep:").next().unwrap();
    let (order, dismantle) = changed.split_once("dismantle:").unwrap();
    for (part, n) in [(order, 2), (dismantle, 1)] {
        let shackles = format!("EX-SHACKLE-120                {n}  pcs");
        assert!(part.contains(&shackles), "{n}: {text}");
    }
    // Drawn beside the line (2026-12-31; before, "type not in the structure
    // library").
    let out = dir.join("sheets");
    // (The line itself does not solve at T6: its two invented strings are one
    // on the other.)
    let (_, text) = ohl(&[
        "drawing".as_ref(),
        project.as_os_str(),
        "--route".as_ref(),
        "branch".as_ref(),
        "--format".as_ref(),
        "svg".as_ref(),
        "--version".as_ref(),
        "variant=existing".as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    for said in [
        "version variant: its own library files: structure types",
        "version variant (existing): 7 structures",
    ] {
        assert!(text.contains(said), "{text}");
    }
}

/// `ohl parts --against` a line file: T3's type changed in the plan, T4
/// numbered T4-old as built (matched by place, said); the statuses, a
/// status kept, the CSVs and the exchange file with the comparison.
#[test]
fn ohl_parts_against_a_line_file() {
    let ex = root().join("examples/synthetic-line");
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-parts-against-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let text = std::fs::read_to_string(ex.join("synthetic-line-typed.ohl.json")).unwrap();
    let planned = dir.join("planned.ohl.json");
    let built = dir.join("built.ohl.json");
    assert!(text.contains("\"type\": \"type-03\""));
    std::fs::write(
        &planned,
        text.replacen("\"type\": \"type-03\"", "\"type\": \"type-02\"", 1),
    )
    .unwrap();
    std::fs::write(&built, text.replace("\"T4\"", "\"T4-old\"")).unwrap();
    let (structures, parts) = (ex.join("Structures"), ex.join("parts.ohlparts"));
    let (csv, totals, statuses, json) = (
        dir.join("rows.csv"),
        dir.join("totals.csv"),
        dir.join("statuses.csv"),
        dir.join("bill.json"),
    );
    let base: Vec<&std::ffi::OsStr> = vec![
        "parts".as_ref(),
        planned.as_os_str(),
        "--structures".as_ref(),
        structures.as_os_str(),
        "--parts".as_ref(),
        parts.as_os_str(),
        "--against".as_ref(),
        built.as_os_str(),
    ];
    let mut args = base.clone();
    args.extend::<[&std::ffi::OsStr; 9]>([
        "--per-structure".as_ref(),
        "--csv".as_ref(),
        csv.as_os_str(),
        "--totals-csv".as_ref(),
        totals.as_os_str(),
        "--statuses-csv".as_ref(),
        statuses.as_os_str(),
        "--json".as_ref(),
        json.as_os_str(),
    ]);
    let (ok, out) = ohl(&args);
    assert!(ok, "{out}");
    assert!(
        out.contains("0 new, 6 existing, 0 moved, 1 type changed, 0 removed"),
        "{out}"
    );
    assert!(
        out.contains("T3: type changed: type-03 ➡ type-02\n"),
        "{out}"
    );
    assert!(out.contains("T4: existing (was T4-old)\n"), "{out}");
    assert!(
        out.contains("note: T4: matched by place with T4-old of "),
        "{out}"
    );
    let rows = std::fs::read_to_string(&csv).unwrap();
    assert!(rows.contains("\nT3,,type_changed,dismantle,"), "{rows}");
    assert!(rows.contains("\nT3,,type_changed,order,"), "{rows}");
    let totals = std::fs::read_to_string(&totals).unwrap();
    assert!(totals.contains("\norder,EX-BODY-02,"), "{totals}");
    assert!(totals.contains("\ndismantle,EX-BODY-03,"), "{totals}");
    let statuses = std::fs::read_to_string(&statuses).unwrap();
    assert!(
        statuses.contains("\nT4,T4-old,existing,place,0.00,"),
        "{statuses}"
    );
    let exchange: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    assert_eq!(exchange["version"], 2);
    assert_eq!(
        exchange["compared"]["structures"].as_array().unwrap().len(),
        7
    );
    // One status kept: only T3's rows.
    let mut args = base.clone();
    args.extend::<[&std::ffi::OsStr; 2]>(["--status".as_ref(), "type-changed".as_ref()]);
    let (ok, out) = ohl(&args);
    assert!(ok, "{out}");
    assert!(
        out.contains("0 new, 0 existing, 0 moved, 1 type changed, 0 removed"),
        "{out}"
    );
    let mut args = base.clone();
    args.extend::<[&std::ffi::OsStr; 2]>(["--status".as_ref(), "gone".as_ref()]);
    let (ok, out) = ohl(&args);
    assert!(!ok && out.contains("--status gone: give new"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}
