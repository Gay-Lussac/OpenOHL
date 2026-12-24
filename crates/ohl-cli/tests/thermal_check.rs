// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl thermal clearance-check` (2026-11-04) as a user types it: the
//! current given, the temperature per section in the hottest ambient case,
//! pass or fail per section; the clearance-limit search's options still
//! read after the arguments were shared.

use std::process::Command;

mod common;
use common::root;

// Its exit status and what it says.
fn thermal(args: &[&str]) -> (Option<i32>, String) {
    let ex = root().join("examples/synthetic-line");
    let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
        .current_dir(&ex)
        .arg("thermal")
        .args(args)
        .args([
            "synthetic-line.ohl.json",
            "--terrain",
            "synthetic-survey.csv",
            "--clearance",
            "5",
            "--weather",
            "weather-cases.ohlwc",
            "--case",
            "max temperature",
            "--ambient",
            "thermal-ambient.ohlta",
            "--method",
            "cigre601",
        ])
        .arg("--library")
        .arg(root().join("libraries/cables"))
        .output()
        .unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn clearance_check_from_the_command_line() {
    let (status, text) = thermal(&["clearance-check", "--current", "1500"]);
    assert_eq!(status, Some(1), "{text}");
    assert!(
        text.contains("clearance at the current of 3 sections"),
        "{text}"
    );
    assert!(text.contains("FAIL"), "{text}");
    assert!(text.contains("1500 A"), "{text}");
    let (status, text) = thermal(&["clearance-check", "--current", "100"]);
    assert_eq!(status, Some(0), "{text}");
    assert!(text.contains("3 pass, 0 fail"), "{text}");
    // Without a current (the example's systems give none): refused.
    let (status, text) = thermal(&["clearance-check"]);
    assert_eq!(status, Some(2), "{text}");
    assert!(text.contains("--current"), "{text}");
    // The search still takes its options.
    let (status, text) = thermal(&["clearance-limit", "--max-temp", "100", "--step", "20"]);
    assert_eq!(status, Some(0), "{text}");
    assert!(text.contains("(0–100 °C"), "{text}");
}
