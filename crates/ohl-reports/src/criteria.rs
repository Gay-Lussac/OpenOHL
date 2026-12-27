// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The criteria report (roadmap O34): the line's criteria as one
//! document — the weather cases, the final conditions (creep and load),
//! the sections' states, the rule files (clearance, tension, string,
//! internal, lightning and ice-shedding rules, each file also as written),
//! the load cases and the settings (Criteria › Calculation options,
//! Default values, Bimetallic conductor model).

use std::path::{Path, PathBuf};

use ohl_clearance::rules::{RuleSet, Target};
use ohl_document::{Block, Column, Document, Judgement, Table};
use ohl_line::Line;
use ohl_weather::WeatherCase;

/// A file of the criteria: what it is, where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct CriteriaFile {
    /// What it holds, in words (`Clearance rules`, `Tension rules`).
    pub label: String,
    /// Where it is.
    pub path: PathBuf,
}

/// What the criteria report is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// Its weather cases (as loaded).
    pub weather: &'a [WeatherCase],
    /// Where the weather cases come from, in words.
    pub weather_source: &'a str,
    /// The rule files (those that do not exist are said).
    pub rule_files: &'a [CriteriaFile],
    /// The load case file, if any.
    pub load_cases: Option<&'a Path>,
}

/// A rule's target in words.
fn target_words(t: &Target) -> String {
    match t {
        Target::Ground => "the ground".into(),
        Target::Points { classes, roles } => {
            let mut parts = Vec::new();
            if !classes.is_empty() {
                parts.push(format!(
                    "classes {}",
                    classes
                        .iter()
                        .map(u8::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if !roles.is_empty() {
                parts.push(format!("roles {}", roles.join(", ")));
            }
            format!("points of {}", parts.join("; "))
        }
        Target::SameLine { include_same_phase } => {
            if *include_same_phase {
                "wires of this line (same phase too)".into()
            } else {
                "wires of this line".into()
            }
        }
        Target::OtherLines => "other lines' wires".into(),
    }
}

/// `items` joined, or `all`.
fn or_all(items: &[String]) -> String {
    if items.is_empty() {
        "all".into()
    } else {
        items.join(", ")
    }
}

/// A JSON value as `key = value` rows (nested keys joined by `.`).
fn flatten(prefix: &str, v: &serde_json::Value, out: &mut Vec<(String, String)>) {
    match v {
        serde_json::Value::Object(m) => {
            if m.is_empty() {
                out.push((prefix.to_owned(), "(none)".into()));
            }
            for (k, x) in m {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&key, x, out);
            }
        }
        serde_json::Value::Array(a) if a.iter().all(|x| !x.is_object()) => {
            out.push((
                prefix.to_owned(),
                a.iter().map(value_words).collect::<Vec<_>>().join(", "),
            ));
        }
        serde_json::Value::Array(a) => {
            for (k, x) in a.iter().enumerate() {
                flatten(&format!("{prefix}[{}]", k + 1), x, out);
            }
        }
        x => out.push((prefix.to_owned(), value_words(x))),
    }
}

/// A plain JSON value in words.
fn value_words(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => "(none)".into(),
        x => x.to_string(),
    }
}

/// The rule and load case files that could not be read, each with why.
fn not_read(inputs: &Inputs<'_>) -> Vec<String> {
    let why = |label: &str, path: &Path, read: &dyn Fn() -> Result<(), String>| {
        let why = if path.exists() {
            read().err()?
        } else {
            "no such file".to_owned()
        };
        Some(format!("{label} — {}: {why}", path.display()))
    };
    let rules = inputs.rule_files.iter().filter_map(|f| {
        why(&f.label, &f.path, &|| {
            RuleSet::load(&f.path)
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    });
    let loads = inputs.load_cases.and_then(|p| {
        why("Load cases", p, &|| {
            ohl_loads::LoadCases::load(p)
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    });
    rules.chain(loads).collect()
}

/// What of the criteria is not in it: the files that do not read, each a
/// note.
///
/// Expected cost: the rule and load case files read and parsed once.
pub fn not_safe(inputs: &Inputs<'_>) -> Vec<String> {
    (not_read(inputs).into_iter())
        .map(|f| {
            format!(
                "NOT CHECKED — {f}. Left out: what this file asks for, which is not in this \
                 report. Why it can be unsafe: a limit in it can be stricter than every one \
                 listed, and a check that takes it does not run. What makes it safe: correct the \
                 file and make the report again."
            )
        })
        .collect()
}

/// What it holds, in one line, with how many files do not read.
pub fn verdict(inputs: &Inputs<'_>) -> String {
    in_words(inputs, not_read(inputs).len())
}

fn in_words(inputs: &Inputs<'_>, not_read: usize) -> String {
    format!(
        "{} weather cases, {} rule files, {}{}",
        inputs.weather.len(),
        inputs.rule_files.len(),
        if inputs.load_cases.is_some() {
            "load cases"
        } else {
            "no load case file"
        },
        match not_read {
            0 => String::new(),
            n => format!("; NOT CHECKED: {n} file(s) that do not read"),
        }
    )
}

/// The criteria report of `inputs`.
///
/// Expected cost: the rule and load case files read and parsed twice.
pub fn document(inputs: &Inputs<'_>, title: &str, date: &str) -> Document {
    let line = inputs.line;
    let mut d = Document::new("Criteria report", title, date);
    d.h2("What it holds");
    d.list(vec![
        "The criteria the line is designed and checked by, as the program holds them now: the \
         weather cases, the final conditions, each section's state, the rule files, the load \
         cases and the settings. Each file is also given as written."
            .into(),
        "The values are as given (SI units unless a file states its own); nothing here is \
         computed."
            .into(),
    ]);
    let left_out = not_safe(inputs);
    let judged = match left_out.len() {
        0 => Judgement::ValuesOnly,
        _ => Judgement::NotAllChecked,
    };
    crate::head(&mut d, judged, in_words(inputs, left_out.len()), &left_out);

    // Weather cases.
    d.h2("Weather cases");
    d.note(format!("From {}.", inputs.weather_source));
    let mut t = Table::new(vec![
        Column::text("Weather case"),
        Column::text("Temperature, wind, ice"),
        Column::text("Tags"),
        Column::text("Description"),
    ]);
    for c in inputs.weather {
        t.row(vec![
            c.name.clone(),
            c.summary(),
            c.tags.join(", "),
            c.description.clone(),
        ]);
    }
    d.table(t);

    // Final conditions and the sections' states.
    d.h2("Final conditions (Criteria › Creep-Stretch)");
    let cs = &line.creep_stretch;
    d.list(vec![
        format!(
            "After creep: {}.",
            cs.creep_case.as_deref().unwrap_or("no weather case given")
        ),
        format!(
            "After load: {}.",
            if cs.load_cases.is_empty() {
                "no weather case given".into()
            } else {
                cs.load_cases.join(", ")
            }
        ),
        format!(
            "Hot stages: {}.",
            if cs.hot.is_empty() {
                "none".into()
            } else {
                cs.hot_text()
            }
        ),
    ]);
    let mut states: std::collections::BTreeMap<String, usize> = Default::default();
    for s in &line.sections {
        *states.entry(s.calculation.label()).or_default() += 1;
    }
    d.h3("The sections' states");
    let mut t = Table::new(vec![
        Column::text("State and method"),
        Column::num("Sections"),
    ]);
    for (label, n) in states {
        t.row(vec![label, n.to_string()]);
    }
    d.table(t);

    // Rule files.
    d.h2("Rules");
    if inputs.rule_files.is_empty() {
        d.para("No rule file.");
    }
    for f in inputs.rule_files {
        rule_file(&mut d, f);
    }

    // Load cases.
    d.h2("Load cases");
    match inputs.load_cases {
        None => d.para("No load case file."),
        Some(p) => load_cases(&mut d, p),
    }

    // Settings.
    d.h2("Settings");
    for (what, value) in [
        (
            "Calculation options",
            serde_json::to_value(line.solver).unwrap_or_default(),
        ),
        (
            "Default values",
            serde_json::to_value(line.defaults).unwrap_or_default(),
        ),
        (
            "Bimetallic conductor model",
            serde_json::to_value(line.bimetallic).unwrap_or_default(),
        ),
    ] {
        d.h3(what);
        let mut rows = Vec::new();
        flatten("", &value, &mut rows);
        let mut t = Table::new(vec![Column::text("Setting"), Column::text("Value")]);
        for (k, v) in rows {
            t.row(vec![k, v]);
        }
        d.table(t);
    }
    d
}

/// One rule file: its rules by kind, then the file as written.
fn rule_file(d: &mut Document, f: &CriteriaFile) {
    d.h3(format!("{} — {}", f.label, f.path.display()));
    if !f.path.exists() {
        d.para("No such file: none of these rules.");
        return;
    }
    let set = match RuleSet::load(&f.path) {
        Ok(s) => s,
        Err(e) => {
            d.para(format!("Not read: {e}"));
            return;
        }
    };
    if !set.rules.is_empty() {
        let mut t = Table::new(vec![
            Column::text("Clearance rule"),
            Column::text("To"),
            Column::text("Vertical"),
            Column::text("Radial"),
            Column::text("Weather cases"),
            Column::text("Calculation"),
        ]);
        for r in &set.rules {
            t.row(vec![
                r.name.clone(),
                target_words(&r.target),
                r.vertical
                    .as_ref()
                    .map_or(String::new(), ToString::to_string),
                r.radial.as_ref().map_or(String::new(), ToString::to_string),
                or_all(&r.cases),
                r.calculation
                    .map_or("each section's own".into(), |c| c.label()),
            ]);
        }
        d.table(t);
    }
    let names = |kind: &str, names: Vec<String>, d: &mut Document| {
        if !names.is_empty() {
            d.para(format!("{kind} ({}): {}.", names.len(), names.join("; ")));
        }
    };
    names(
        "Tension rules",
        set.tension_rules.iter().map(|r| r.name.clone()).collect(),
        d,
    );
    names(
        "String rules",
        set.string_rules.iter().map(|r| r.name.clone()).collect(),
        d,
    );
    names(
        "Internal clearance rules",
        set.internal_rules.iter().map(|r| r.name.clone()).collect(),
        d,
    );
    names(
        "Lightning rules",
        set.lightning_rules.iter().map(|r| r.name.clone()).collect(),
        d,
    );
    names(
        "Ice-shedding rules",
        set.ice_shedding_rules
            .iter()
            .map(|r| r.name.clone())
            .collect(),
        d,
    );
    names(
        "Limits of the departure angles",
        set.departure_limits
            .iter()
            .map(|l| l.name.clone())
            .collect(),
        d,
    );
    d.note("The file as written:");
    match std::fs::read_to_string(&f.path) {
        Ok(text) => d.blocks.push(Block::Pre(text)),
        Err(e) => d.para(format!("Not read: {e}")),
    }
}

/// The load case file: its cases, then the file as written.
fn load_cases(d: &mut Document, path: &Path) {
    d.note(format!("From {}.", path.display()));
    match ohl_loads::LoadCases::load(path) {
        Err(e) => d.para(format!("Not read: {e}")),
        Ok(set) => {
            let mut t = Table::new(vec![
                Column::text("Load case"),
                Column::text("Weather case"),
                Column::text("Wire condition"),
                Column::num("Vertical factor"),
                Column::num("Transverse factor"),
                Column::num("Longitudinal factor"),
                Column::num("Strength factor"),
                Column::text("Broken or removed wires"),
                Column::text("Description"),
            ]);
            for c in &set.cases {
                let gone = usize::from(c.broken.is_some()) + c.broken_also.len() + c.removed.len();
                t.row(vec![
                    c.name.clone(),
                    c.weather.clone(),
                    format!("{:?}", c.condition),
                    c.vertical.to_string(),
                    c.transverse.to_string(),
                    c.longitudinal.to_string(),
                    c.strength.to_string(),
                    if gone == 0 {
                        String::new()
                    } else {
                        gone.to_string()
                    },
                    c.description.clone(),
                ]);
            }
            d.table(t);
        }
    }
    d.note("The file as written:");
    match std::fs::read_to_string(path) {
        Ok(text) => d.blocks.push(Block::Pre(text)),
        Err(e) => d.para(format!("Not read: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, root};

    #[test]
    fn the_criteria_report_holds_every_criterion_given() {
        let (line, _, cases) = example();
        let ex = root().join("examples/synthetic-line");
        let files = vec![
            CriteriaFile {
                label: "Clearance rules".into(),
                path: ex.join("clearance-rules.ohlr"),
            },
            CriteriaFile {
                label: "Tension rules".into(),
                path: ex.join("tension-rules.ohlr"),
            },
            CriteriaFile {
                label: "String rules".into(),
                path: ex.join("no-such-rules.ohlr"),
            },
        ];
        let load_cases = ex.join("load-cases.ohllc");
        let inputs = Inputs {
            line: &line,
            weather: &cases,
            weather_source: "weather-cases.ohlwc",
            rule_files: &files,
            load_cases: Some(&load_cases),
        };
        let d = document(&inputs, "Example", "2026-12-12");
        let h = d.html();
        // The file that is not there: a note under the head line, which
        // counts it.
        let notes = not_safe(&inputs);
        assert!(notes.len() == 1 && notes[0].contains("no-such-rules.ohlr: no such file"));
        assert!(verdict(&inputs).contains("NOT CHECKED: 1 file(s)"));
        assert_eq!(d.judgement(), Judgement::NotAllChecked);
        let all = Inputs {
            rule_files: &files[..2],
            ..inputs
        };
        assert!(not_safe(&all).is_empty() && !verdict(&all).contains("NOT CHECKED"));
        let said = document(&all, "Example", "2026-12-12").judgement();
        assert_eq!(said, Judgement::ValuesOnly);
        // Files that are there and do not read (a drawing's, say).
        let other = ex.join("synthetic-line.ohl.json");
        let bad = Inputs {
            rule_files: &[CriteriaFile {
                label: "String rules".into(),
                path: other.clone(),
            }],
            load_cases: Some(&other),
            ..inputs
        };
        let notes = not_safe(&bad);
        assert!(notes.len() == 2 && notes.iter().all(|n| crate::warns(n)));
        assert!(notes[0].contains("String rules — ") && notes[1].contains("Load cases — "));
        for c in &cases {
            assert!(h.contains(&ohl_document::esc(&c.name)), "{}", c.name);
        }
        let rules = RuleSet::load(&ex.join("clearance-rules.ohlr")).unwrap();
        for r in &rules.rules {
            assert!(h.contains(&ohl_document::esc(&r.name)), "{}", r.name);
        }
        let tension = RuleSet::load(&ex.join("tension-rules.ohlr")).unwrap();
        assert!(!tension.tension_rules.is_empty());
        assert!(h.contains(&ohl_document::esc(&tension.tension_rules[0].name)));
        assert!(h.contains("No such file"));
        let loads = ohl_loads::LoadCases::load(&ex.join("load-cases.ohllc")).unwrap();
        assert!(h.contains(&ohl_document::esc(&loads.cases[0].name)));
        assert!(h.contains("Calculation options") && h.contains("Default values"));
        assert!(h.contains("Bimetallic conductor model"));
        assert!(!h.contains("http://") && !h.contains("https://"));
    }

    #[test]
    fn settings_are_flattened_to_rows() {
        let v = serde_json::json!({"a": {"b": 1, "c": [1, 2]}, "d": "x", "e": null});
        let mut rows = Vec::new();
        flatten("", &v, &mut rows);
        assert_eq!(
            rows,
            vec![
                ("a.b".to_owned(), "1".to_owned()),
                ("a.c".to_owned(), "1, 2".to_owned()),
                ("d".to_owned(), "x".to_owned()),
                ("e".to_owned(), "(none)".to_owned()),
            ]
        );
    }
}
