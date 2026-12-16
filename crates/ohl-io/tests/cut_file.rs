// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The jumpers' cut lengths kept on disk (2026-12-16), from one run to the
//! next: every result the same to the last bit with the file, without it and
//! with a damaged one. In a test program of its own: what is kept is the
//! process's, and its counts are read here.

use std::path::Path;

use ohl_core::units::{Stress, Temperature};
use ohl_io::cut_file;
use ohl_line::Line;
use ohl_line::jumper::{cuts_kept, solve_jumpers};
use ohl_line::solve::{forget_solves, solve_line};
use ohl_weather::WeatherCase;

#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// The example line with more jumpers: another sag each, one that cannot
/// be had.
fn line(root: &Path) -> Line {
    let mut line =
        Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
    let first = line.jumpers[0].clone();
    for (k, sag) in [0.5, 1.0, 2.2, 3.1, 1e-4].into_iter().enumerate() {
        let mut j = first.clone();
        j.id = format!("J{k}");
        j.sag = Some(sag);
        line.jumpers.push(j);
    }
    line
}

#[test]
fn results_are_the_same_with_the_file_without_it_and_with_a_damaged_one() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-io-cuts-{}", std::process::id())),
    );
    let path = dir.join("kept").join("cuts.bin");
    let line = line(&root);
    let still = |t: f64| WeatherCase::still("still", Temperature::from_celsius(t));
    let windy = WeatherCase {
        wind_pressure: Stress::from_si(600.0),
        ..still(5.0)
    };
    let cases = [still(15.0), windy];
    // As a program started anew: nothing in memory (and the file asked for
    // again, `with`); every number as it is.
    let run = |with: bool| {
        forget_solves();
        if with {
            cut_file::begin(Some(&path));
        }
        cases.each_ref().map(|case| {
            let shapes: Vec<_> = solve_line(&line, &lib, case)
                .into_iter()
                .map(Result::unwrap)
                .collect();
            format!("{:?}", solve_jumpers(&line, &lib, case, &shapes))
        })
    };
    let without = run(false);
    assert_eq!(without[0].matches("Err(").count(), 1);
    // The first run makes the lengths and keeps them (its folder made).
    assert!(run(true) == without, "made");
    assert_eq!(cuts_kept().known, 0);
    assert_eq!(cut_file::in_use(), Some(path.as_path()));
    assert!(!path.exists());
    cut_file::save();
    let bytes = std::fs::read(&path).unwrap();
    // The second takes them all: none made but the one that fails.
    assert!(run(true) == without, "taken");
    let kept = cuts_kept();
    assert_eq!(kept.known, 5, "{kept:?}");
    assert_eq!(kept.misses, 2, "the one that fails, in each case: {kept:?}");
    cut_file::save();
    assert_eq!(std::fs::read(&path).unwrap(), bytes, "nothing new");
    // Damaged or cut off: made again, and the file mended.
    for at in [3, bytes.len() / 2, bytes.len() - 1] {
        let mut damaged = bytes.clone();
        damaged[at] ^= 1;
        std::fs::write(&path, &damaged).unwrap();
        assert!(run(true) == without, "damaged at {at}");
        assert_eq!(cuts_kept().known, 0);
        std::fs::write(&path, &bytes[..at]).unwrap();
        assert!(run(true) == without, "cut off at {at}");
        assert_eq!(cuts_kept().known, 0);
        cut_file::save();
        assert!(run(true) == without, "mended");
        assert_eq!(cuts_kept().known, 5);
    }
}
