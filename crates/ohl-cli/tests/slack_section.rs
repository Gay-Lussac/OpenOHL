// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The string and tension checks and the structure loads of a section whose
//! solve lost some of its wire (2026-12-29): NOT CHECKED, with the way out,
//! and no pass. S1 of the INVENTED example, strung with 2 000 N.

mod common;
use common::{example, ohl_in, root, text};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

#[test]
fn its_strings_tensions_and_loads_are_not_checked() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-slack-section-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let mut line = ohl_line::Line::load(&example("synthetic-line.ohl.json")).unwrap();
    line.sections[0].stringing = ohl_line::Stringing::tension(2000.0, 15.0);
    let file = |blocks| {
        let mut line = line.clone();
        line.solver.blocks = blocks;
        std::fs::write(dir.join("l.ohl.json"), line.to_json()).unwrap();
    };
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write(
        "w.ohlwc",
        "[[case]]\nname = \"still\"\ntemperature = \"15 °C\"\n",
    );
    write(
        "r.ohlr",
        "[[tension_rule]]\nname = \"half\"\nfactor = 0.9\n\n\
         [[string_rule]]\nname = \"swing\"\nmax_swing_deg = 89.0\n",
    );
    let cables = root().join("libraries/cables").display().to_string();
    let run = |check: &str| {
        let mut args = vec![
            check,
            "l.ohl.json",
            "--weather",
            "w.ohlwc",
            "--library",
            &cables,
        ];
        args.extend(["--rules", "r.ohlr"]);
        let out = ohl_in(&dir, &args);
        (out.status.code(), text(&out))
    };
    for check in ["tensions", "strings"] {
        file(ohl_line::InTheBlocks::Sheaves);
        let (status, said) = run(check);
        assert_ne!(status, Some(0), "{check}: {said}");
        let named = |l: &str| {
            l.contains("NOT CHECKED")
                && l.contains("section S1 not solved")
                && l.contains("Simplified (equal H) solves it")
        };
        assert!(said.lines().any(named), "{check}: {said}");
        file(ohl_line::InTheBlocks::EqualH);
        let (_, said) = run(check);
        assert!(!said.contains("not solved"), "{check}: {said}");
    }
}
