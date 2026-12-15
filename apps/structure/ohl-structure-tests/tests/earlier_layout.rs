// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The earlier layout at the joints a run leaves (O44 L34, decision 16),
//! end to end from the command line (`ohl-structure-layout run`), on an
//! invented joint: a leg in two pieces of other sections and a diagonal
//! with six bolts, which a run lays onto a plate, pulled back. Run again
//! with a longest pull-back of 1 mm the diagonal no longer fits and the
//! joint is left. By default
//! the earlier plate and values stay in the file and the result says so;
//! with `--take-out-left` they are taken out, said. Either way the share
//! of joints whole reads of the joints the layout can lay out, the others
//! counted apart (decision 28).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use ohl_structure_link::{BoltArea, LayoutRecord, LayoutSettings, RunAsk, lay_out};
use ohl_structures::{LibraryItem, StructureType};
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

const TOWER: &str = r#"format = "ohl-structure"
version = 18
id = "earlier-example"
name = "Earlier layout example"
kind = "lattice"

[[node]]
id = "N1"
point = ["0 m", "0 m", "0 m"]
support = "fixed"

[[node]]
id = "N2"
point = ["0 m", "0 m", "3 m"]

[[node]]
id = "N3"
point = ["0 m", "0 m", "6 m"]
support = "fixed"

[[node]]
id = "N4"
point = ["2.5 m", "0 m", "0 m"]
support = "fixed"

[[member]]
id = "L1"
nodes = ["N1", "N2"]
section = "EA-61x7"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "L2"
nodes = ["N2", "N3"]
section = "UA-83x52x6"
orientation = "x+y+"
design = { class = "leg" }

[[member]]
id = "D1"
nodes = ["N4", "N2"]
section = "EA-61x7"
orientation = "y-z+"
design = { class = "bracing", bolts = { diameter = "16 mm", count = 6 } }
"#;

fn sections() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/sections/example-sections.ohlsec")
}

fn parse(text: &str) -> StructureType {
    StructureType::parse(Path::new("e.ohls"), text).unwrap()
}

/// `ohl-structure-layout`, built with the tests.
fn layout_tool() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().parent().unwrap().to_path_buf();
    let mut build = Command::new(env!("CARGO"));
    build.args([
        "build",
        "-q",
        "-p",
        "ohl-structure-export",
        "--bin",
        "ohl-structure-layout",
    ]);
    if dir.file_name().is_some_and(|n| n == "release") {
        build.arg("--release");
    }
    if let Some(target) = dir.parent() {
        build.env("CARGO_TARGET_DIR", target);
    }
    assert!(build.status().expect("cargo runs").success());
    let tool = dir.join(format!(
        "ohl-structure-layout{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(tool.is_file(), "{}", tool.display());
    tool
}

#[test]
fn the_command_line_keeps_the_earlier_layout_and_takes_it_out_when_asked() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-earlier-layout-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    // The earlier layout: a run with the default settings.
    let lib = ohl_sections::SectionLibrary::load(&sections()).unwrap();
    let bolts = Default::default();
    let before = LayoutSettings {
        bolt: Some(BoltArea::picked(None, 0.016, None)),
        ..LayoutSettings::default()
    };
    let earlier = lay_out(
        TOWER,
        &RunAsk {
            library: &lib,
            bolts: &bolts,
            settings: &before,
            preset_fields: BTreeMap::new(),
            joints: None,
            replace_hand: false,
        },
    )
    .unwrap();
    let t0 = parse(&earlier.text);
    assert_eq!(t0.plates.len(), 1, "{}", earlier.text);
    assert!(LayoutRecord::of(&t0).joints.contains("N2"));
    let laid = dir.join("laid.ohls");
    std::fs::write(&laid, &earlier.text).unwrap();
    let tool = layout_tool();
    let go = |flag: Option<&str>, out: &Path| -> String {
        let mut c = Command::new(&tool);
        c.arg("run").arg(&laid).arg("--sections").arg(sections());
        c.args(["--pull-back", "1", "--threads", "1", "--notes", "-o"])
            .arg(out);
        if let Some(f) = flag {
            c.arg(f);
        }
        let o = c.output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    // By default: kept, said, the plate still in the file.
    let kept = dir.join("kept.ohls");
    let said = go(None, &kept);
    assert!(
        said.contains(
            "1 joint(s) this run leaves had an earlier layout: 1 plate(s) and the layout's \
             values at 1 member end(s) kept in the file (--take-out-left takes them out)"
        ),
        "{said}"
    );
    assert!(said.contains("    N2: plate "), "{said}");
    assert!(
        said.contains("note: an earlier layout kept at 1 joint(s)"),
        "{said}"
    );
    // (Decision 28) Four joints asked: N2 left, the three others with
    // nothing to lay out, counted apart.
    assert!(
        said.contains(
            "4 joints asked, 0 of the 1 joint(s) the layout can lay out laid out whole (0.0 %), \
             1 left for a person to check; 3 more with nothing to lay out, counted apart"
        ),
        "{said}"
    );
    let tk = parse(&std::fs::read_to_string(&kept).unwrap());
    assert_eq!(tk.plates.len(), 1);
    assert!(tk.connection("D1", "N2").is_some_and(|c| c.onto.is_some()));
    // Asked: taken out, said.
    let out = dir.join("out.ohls");
    let said = go(Some("--take-out-left"), &out);
    assert!(
        said.contains(
            "1 joint(s) this run leaves had an earlier layout: 1 plate(s) and the layout's \
             values at 1 member end(s) taken out (--take-out-left)"
        ),
        "{said}"
    );
    assert!(
        said.contains("note: the earlier layout taken out at 1 joint(s)"),
        "{said}"
    );
    let to = parse(&std::fs::read_to_string(&out).unwrap());
    assert!(to.plates.is_empty());
    assert!(to.connection("D1", "N2").is_none());
    let rec = LayoutRecord::of(&to);
    assert!(!rec.joints.contains("N2") && rec.hand.contains_key("N2"));
    assert!(rec.made.is_empty() && rec.ends.is_empty());
    // `left` on the result: the same share.
    let o = Command::new(&tool).arg("left").arg(&out).output().unwrap();
    assert!(o.status.success());
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(
        said.contains("0 of the 1 joint(s) the layout can lay out laid out whole (0.0 %), 1 left"),
        "{said}"
    );
    std::fs::remove_dir_all(dir).ok();
}
