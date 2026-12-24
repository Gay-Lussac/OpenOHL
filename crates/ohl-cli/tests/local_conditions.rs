// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structures' local conditions in the check commands (2026-12-22):
//! a command that leaves them out says so, NOT ON THE SAFE SIDE where a
//! factor above 1 is; nothing where no structure gives any, or where the
//! weather cases have no wind and no ice for them to act on. With `--local`,
//! or its rule file's `[check] local = true`, it takes them: its result is
//! that of the heavier weather case.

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
        // 0: kept, 1: a check failed, 3: not all checked; an error says
        // "error".
        assert!(
            out.status.code().is_some_and(|c| c <= 1 || c == 3) && !text.contains("error:"),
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

/// A command's output without what differs between two equal runs: the
/// local conditions' own words, the weather case in words, the times.
fn result(text: &str) -> Vec<String> {
    let timed = |l: &str| {
        l.split_whitespace().any(|w| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            ["ms", "µs", "ns", "s"]
                .iter()
                .any(|u| w.strip_suffix(u).is_some_and(|n| n.parse::<f64>().is_ok()))
        })
    };
    text.lines()
        .filter(|l| !l.contains("local conditions") && !l.contains(" Pa") && !timed(l))
        .map(|l| match l.rfind('(') {
            Some(k) if l.ends_with(" s)") => l[..k].to_owned(),
            _ => l.to_owned(),
        })
        .collect()
}

/// A row of a file, the wind the weather case is written with left out (a
/// column naming the case, the same for both).
fn case_named(row: &str) -> String {
    row.replace(",both,450,", ",both,300,")
}

/// Every structure with the same factors, 2.25 on the wire ice and 1.5 on
/// the wind: taken with `--local`, the result of a command is that of the
/// weather case with 45 N/m of ice in place of 20 and 450 Pa in place of
/// 300; and not that of the case as written.
#[test]
fn a_command_taking_them_gives_the_heavier_case_s_result() {
    let b = Bench::new("taken");
    let ex = root().join("examples/synthetic-line");
    let weather = |name: &str, ice: u32, wind: u32| {
        std::fs::write(
            b.dir.join(name),
            format!(
                "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"both\"\n\
                 temperature = \"0 °C\"\nice_load = \"{ice} N/m\"\nwind_pressure = \"{wind} Pa\"\n\
                 [[case]]\nname = \"bare\"\ntemperature = \"0 °C\"\n"
            ),
        )
        .unwrap();
    };
    weather("heavy.ohlwc", 45, 450);
    weather("cases.ohlwc", 20, 300);
    let copy = |from: &str, to: &str, a: &str| {
        let t = std::fs::read_to_string(ex.join(from)).unwrap();
        assert!(t.contains(a), "{from}: {a}");
        std::fs::write(b.dir.join(to), t.replace(a, "both")).unwrap();
    };
    copy("ice-shedding-rules.ohlr", "shed.ohlr", "glaze ice");
    copy("galloping-example.ohlg", "gallop.ohlg", "glaze*");
    std::fs::write(
        b.dir.join("internal.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"invented\"\n\
         [[internal_rule]]\nname = \"r\"\ncases = [\"both\"]\ndistance = \"0.5 m\"\n",
    )
    .unwrap();
    // (9 m: some wires are below it, the wire report lists only those.)
    let rules_text = RULES.replacen("7 m", "9 m", 1);
    std::fs::write(b.dir.join("rules.ohlr"), &rules_text).unwrap();
    std::fs::write(
        b.dir.join("asks.ohlr"),
        rules_text.replacen("[[rule]]", "[check]\nlocal = true\n[[rule]]", 1),
    )
    .unwrap();
    // The same line with the factors at every structure, and without.
    let lines = |file: &str| {
        let mut line: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(ex.join(file)).unwrap()).unwrap();
        let plain = b.dir.join(format!("plain-{file}"));
        std::fs::write(&plain, line.to_string()).unwrap();
        for s in line["structures"].as_array_mut().unwrap() {
            s["local"] = serde_json::json!({
                "wire_ice": 2.25, "wind_static": 1.5, "wind_clearance": 1.5
            });
        }
        let local = b.dir.join(format!("local-{file}"));
        std::fs::write(&local, line.to_string()).unwrap();
        (plain, local)
    };
    let (untyped, typed) = (
        lines("synthetic-line.ohl.json"),
        lines("synthetic-line-typed.ohl.json"),
    );
    let path = |p: &str| ex.join(p).to_string_lossy().into_owned();
    let (survey, cloud, types) = (
        path("synthetic-survey.csv"),
        path("synthetic-lidar.las"),
        path("Structures"),
    );
    let out = ["--csv", "out.csv"];
    let rules = ["--rules", "rules.ohlr"];
    let ground = ["--terrain", survey.as_str()];
    let commands: Vec<(Vec<&str>, Vec<&str>)> = vec![
        (
            vec!["tensions"],
            [&["--rules", "tension.ohlr"][..], &out].concat(),
        ),
        (vec!["strings"], [&rules[..], &out].concat()),
        (
            vec!["lightning"], // (The wires' heights in its cross-sections: the example has no
            // shielding wire, every phase is exposed in either case.)
            [&rules[..], &ground, &["--json", "out.csv"]].concat(),
        ),
        (
            vec!["ice-shedding"],
            [&["--rules", "shed.ohlr"][..], &out].concat(),
        ),
        (
            vec!["internal"],
            [
                &["--rules", "internal.ohlr", "--structures", &types][..],
                &out,
            ]
            .concat(),
        ),
        (vec!["safety-volume"], vec!["--distance", "3", "--out", "v"]),
        (
            vec!["clearance", "galloping"],
            [&["--params", "gallop.ohlg"][..], &out].concat(),
        ),
        (
            vec!["clearance", "row"],
            [&["--half-width", "20"][..], &out].concat(),
        ),
        (
            vec!["lidar", "vegetation"],
            [&["--lidar", cloud.as_str()][..], &out].concat(),
        ),
        (
            vec!["zones"],
            [
                &rules[..],
                &ground,
                &out,
                &["--measure", "vertical", "--no-cloud"],
            ]
            .concat(),
        ),
        (
            vec!["line"],
            [&rules[..], &ground, &["--clearance-csv", "out.csv"]].concat(),
        ),
        (
            vec!["report", "wires"],
            [&rules[..], &ground, &out].concat(),
        ),
        (vec!["report", "summary"], out.to_vec()),
    ];
    std::fs::write(
        b.dir.join("tension.ohlr"),
        "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"t\"\n\
         [[tension_rule]]\nname = \"invented 0.5\"\ncases = [\"both\"]\nfactor = 0.5\n",
    )
    .unwrap();
    for (command, args) in &commands {
        let (plain, local) = if command == &["internal"] {
            &typed
        } else {
            &untyped
        };
        // What it finds: the file it writes, else what it prints.
        let run = |line: &Path, cases: &str, extra: &[&str]| {
            let csv = b.dir.join("out.csv");
            std::fs::remove_file(&csv).ok();
            let args = [&args[..], extra].concat();
            std::fs::copy(b.dir.join(cases), b.dir.join("cases.ohlwc")).unwrap();
            let said = b.run(command, line, "both", &args);
            let found = match std::fs::read_to_string(&csv) {
                Ok(t) => t.lines().map(case_named).collect(),
                Err(_) => result(&said),
            };
            assert!(!found.is_empty(), "{command:?}: {said}");
            (said, found)
        };
        std::fs::copy(b.dir.join("cases.ohlwc"), b.dir.join("light.ohlwc")).unwrap();
        let (_, heavy) = run(plain, "heavy.ohlwc", &[]);
        let (said_not, light) = run(local, "light.ohlwc", &[]);
        let (said, taken) = run(local, "light.ohlwc", &["--local"]);
        assert!(said_not.contains(NOT_SAFE), "{command:?}: {said_not}");
        assert!(
            said.contains("local conditions taken"),
            "{command:?}: {said}"
        );
        assert_eq!(taken, heavy, "{command:?}");
        assert_ne!(light, heavy, "{command:?}");
        // By the rule file instead.
        if args.contains(&"rules.ohlr") {
            let args: Vec<&str> = args
                .iter()
                .map(|a| if *a == "rules.ohlr" { "asks.ohlr" } else { a })
                .collect();
            std::fs::remove_file(b.dir.join("out.csv")).ok();
            let said = b.run(command, local, "both", &args);
            assert!(
                said.contains("local conditions taken"),
                "{command:?}: {said}"
            );
            let found = match std::fs::read_to_string(b.dir.join("out.csv")) {
                Ok(t) => t.lines().map(case_named).collect(),
                Err(_) => result(&said),
            };
            assert_eq!(found, heavy, "{command:?} by its rule file");
        }
    }
}
