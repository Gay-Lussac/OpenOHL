// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl line` with the jumpers' cut lengths kept on disk
//! (`--jumper-cuts-file`, 2026-12-16): the same output with the file, without
//! it, with a damaged one, and where it cannot be written.

mod common;
use common::{example, ohl, ok};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn the_kept_lengths_change_no_output() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-cli-cuts-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("cache").join("cuts.bin");
    let line = example("synthetic-line.ohl.json");
    let run = |cuts: &str| {
        let out = ok(&ohl(&[
            "line",
            line.to_str().unwrap(),
            "--temperature",
            "40",
            "--jumper-cuts-file",
            cuts,
        ]));
        // (The line saying how long it took.)
        out.lines()
            .filter(|l| !(l.starts_with("solved") && l.contains(" of ")))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let without = run("off");
    assert!(without.iter().any(|l| l.contains("J-T3-branch")));
    let named = file.to_str().unwrap();
    assert_eq!(run(named), without, "made and kept");
    let kept = std::fs::read(&file).expect("written, its folder made");
    assert_eq!(run(named), without, "taken from the file");
    assert_eq!(
        std::fs::read(&file).unwrap(),
        kept,
        "nothing new: as it was"
    );
    // Damaged: worked out again, quietly, and a sound file written.
    let mut damaged = kept.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 0x10;
    std::fs::write(&file, &damaged).unwrap();
    assert_eq!(run(named), without, "damaged");
    assert_eq!(std::fs::read(&file).unwrap(), kept, "mended");
    // Where no file can be: in a file's place for a folder.
    let nowhere = file.join("cuts.bin");
    assert_eq!(run(nowhere.to_str().unwrap()), without, "cannot be written");
    // Nothing half written is left beside it.
    let beside = std::fs::read_dir(file.parent().unwrap()).unwrap().count();
    assert_eq!(beside, 1);
}
