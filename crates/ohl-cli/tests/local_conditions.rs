// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures' local conditions in the check commands (2026-12-22):
//! a command that leaves them out says so, NOT ON THE SAFE SIDE where a
//! factor above 1 is; nothing where no structure gives any, or where the
//! weather cases have no wind and no ice for them to act on.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::root;
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

/// An invented rule of each check with a rule file.
const RULES: &str = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
    [[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
    [[string_rule]]\nname = \"strings\"\nmax_swing_deg = 60.0\n\
    [[lightning_rule]]\nname = \"shield\"\nmethod = \"angle\"\nouter_angle = 30.0\n\
    inner_angle = 45.0\n";

struct Bench {
    dir: PathBuf,
}

impl Bench {
    fn new(name: &str) -> Self {
        let dir = temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-local-{name}-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("rules.ohlr"), RULES).unwrap();
        std::fs::write(
            dir.join("cases.ohlwc"),
            "format = \"ohl-weather-cases\"\nversion = 1\n\
             [[case]]\nname = \"calm\"\ntemperature = \"40 °C\"\n\
             [[case]]\nname = \"wind\"\ntemperature = \"5 °C\"\nwind_pressure = \"300 Pa\"\n\
             [[case]]\nname = \"iced\"\ntemperature = \"0 °C\"\nice_load = \"20 N/m\"\n",
        )
        .unwrap();
        Self { dir }
    }

    /// The example line with `local` at its first structure.
    fn line(&self, local: Option<serde_json::Value>) -> PathBuf {
        let ex = root().join("examples/synthetic-line/synthetic-line.ohl.json");
        let mut line: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(ex).unwrap()).unwrap();
        if let Some(l) = local {
            line["structures"][0]["local"] = l;
        }
        let p = self.dir.join("line.ohl.json");
        std::fs::write(&p, line.to_string()).unwrap();
        p
    }

    /// What `ohl command line args` prints in `case`.
    fn run(&self, command: &[&str], line: &Path, case: &str, args: &[&str]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_ohl"))
            .args(command)
            .arg(line)
            .arg("--weather")
            .arg(self.dir.join("cases.ohlwc"))
            .args(["--case", case])
            .args(args)
            .current_dir(&self.dir)
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        // 0: kept, 1: a check failed; an error says "error".
        assert!(
            out.status.code().is_some_and(|c| c <= 1) && !text.contains("error:"),
            "{command:?}: {text}"
        );
        text
    }
}

/// The commands: their name, the wind they take, what they need more.
const COMMANDS: [(&[&str], &str, &[&str]); 7] = [
    (&["strings"], "strength", &["--rules", "rules.ohlr"]),
    (&["lightning"], "clearances", &["--rules", "rules.ohlr"]),
    (
        &["safety-volume"],
        "clearances",
        &["--distance", "3", "--out", "v"],
    ),
    (&["clearance", "row"], "clearances", &["--half-width", "20"]),
    (&["electrical", "parameters"], "clearances", &[]),
    (&["line"], "strength", &[]),
    (&["line"], "clearances", &["--rules", "rules.ohlr"]),
];

const NOT_SAFE: &str = "NOT ON THE SAFE SIDE (local conditions not taken)";
const NOT_TAKEN: &str = "local conditions not taken";

#[test]
fn a_command_leaving_the_local_conditions_out_says_so() {
    let b = Bench::new("said");
    // More wind for strength only: said by the commands taking that wind,
    // in the case with wind.
    let line = b.line(Some(serde_json::json!({ "wind_static": 1.4 })));
    for (command, purpose, args) in COMMANDS {
        let strength = purpose == "strength" || command == ["line"];
        let said = b.run(command, &line, "wind", args);
        assert_eq!(said.contains(NOT_SAFE), strength, "{command:?}: {said}");
        assert!(!strength || said.contains("the largest 1.4"), "{said}");
        let said = b.run(command, &line, "iced", args);
        assert!(!said.contains(NOT_TAKEN), "{command:?}: {said}");
    }
    // More ice: said by every one in the iced case, not in the calm one.
    let line = b.line(Some(serde_json::json!({ "wire_ice": 2.0 })));
    for (command, purpose, args) in COMMANDS {
        let said = b.run(command, &line, "iced", args);
        assert!(
            said.contains(NOT_SAFE) && said.contains(&format!("(wind for {purpose}, wire ice)")),
            "{command:?}: {said}"
        );
        let said = b.run(command, &line, "calm", args);
        assert!(!said.contains(NOT_TAKEN), "{command:?}: {said}");
    }
    // Less than the case: left out is on the safe side, said.
    let line = b.line(Some(serde_json::json!({ "wire_ice": 0.5 })));
    // None: nothing said.
    for (command, _, args) in COMMANDS {
        let said = b.run(command, &line, "iced", args);
        assert!(
            said.contains(NOT_TAKEN) && !said.contains(NOT_SAFE),
            "{command:?}: {said}"
        );
    }
    let line = b.line(None);
    for (command, _, args) in COMMANDS {
        let said = b.run(command, &line, "iced", args);
        assert!(!said.contains("local conditions"), "{command:?}: {said}");
    }
}
