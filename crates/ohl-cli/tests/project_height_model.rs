// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project import-height-model`: what would be kept is said and nothing
//! written with --dry-run; imported, the project holds the heights of the
//! files; files far from the line, none at all and a wrong distance refused.

mod common;
use common::{ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn a_height_model_is_imported_without_the_window() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-project-height-model-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("heights")).unwrap();
    std::fs::create_dir_all(dir.join("away")).unwrap();
    let file = dir.join("line.ohl");
    let line =
        ohl_line::Line::load(&root().join("examples/synthetic-line/synthetic-line.ohl.json"))
            .unwrap();
    ohl_session::Session::open(&file)
        .unwrap()
        .import(&line, "tester")
        .unwrap();
    // A slope of 300 × 300 samples 10 m apart around the line, and the same
    // 200 km to the east.
    let slope = |name: &str, x: f64| {
        let mut t = format!(
            "ncols 300\nnrows 300\nxllcorner {x}\nyllcorner -1500\ncellsize 10\n\
             NODATA_value -9999\n"
        );
        for r in 0..300 {
            let row: Vec<String> = (0..300).map(|c| format!("{}", 400 + r + c / 10)).collect();
            t += &row.join(" ");
            t.push('\n');
        }
        std::fs::write(dir.join(name), t).unwrap();
    };
    slope("heights/a.asc", -1000.0);
    slope("away/b.asc", 200_000.0);
    let run = |args: &[&str]| {
        let mut all = vec!["project", "import-height-model", "line.ohl"];
        all.extend(args);
        let out = ohl_in(&dir, &all);
        (out.status.success(), text(&out))
    };
    let kept = || {
        ohl_background::height::HeightStore::read_only(&file)
            .unwrap()
            .map(|s| (s.model().unwrap().unwrap(), s.index().unwrap().len()))
    };
    let (ok, t) = run(&["heights", "--dry-run"]);
    assert!(
        ok && t.contains("nothing written") && t.contains("estimate:"),
        "{t}"
    );
    assert!(kept().is_none(), "--dry-run writes nothing");
    for (args, why) in [
        (&["away", "--far", "20"][..], "near the line"),
        (&["nothing-here"][..], "no height files"),
        (&["heights", "--near=-1"][..], "kilometres"),
    ] {
        let (ok, t) = run(args);
        assert!(!ok && t.contains(why), "{args:?}: {t}");
        assert!(kept().is_none(), "{args:?}");
    }
    let (ok, t) = run(&["heights"]);
    assert!(ok && t.contains("imported:"), "{t}");
    let (m, tiles) = kept().expect("kept");
    assert_eq!((m.cols, m.rows, m.spacing), (300, 300, 10.0));
    assert!(m.lo >= 399.0 && m.hi <= 729.0 + 1.0, "{} to {}", m.lo, m.hi);
    assert!(tiles >= 4, "{tiles} tiles");
}
