// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Example plugin: the load cases of a placed structure
//! (`structure-load-cases`) by **invented rules — not a design code, for no
//! design**. It shows what a design-code plugin gets and gives:
//!
//! - **1.1** in every line case, every wire pulling, and a wind of
//!   500 Pa on the body along and against the sum of the wires' "from the
//!   right" (the pressure holds the body's shape);
//! - **1.2** in the first line case, each wire alone not pulling; at a
//!   strain structure only half of it stays away;
//! - **X** beyond the rules, a group that can be switched off: each wire
//!   pulling alone at right angles to its own direction.
//!
//! The first line case is in 1.1 and is not to be run beside it; the others
//! stay.
//!
//! One option: 0.7 of the wind on a lattice's wall in the lee. One factor,
//! 1.2, on everything.
//!
//! Build with `cargo build --release --target wasm32-wasip2`.

wit_bindgen::generate!({
    inline: r#"
        package local:structure-load-cases-example;
        world example {
            include ohl:plugin/code-plugin@0.1.0;
            export ohl:plugin/structure-load-cases@0.1.0;
        }
    "#,
    path: "../../../crates/ohl-plugins/wit",
    world: "local:structure-load-cases-example/example",
    generate_all,
});

use exports::ohl::plugin::structure_load_cases::{
    BodyWind, Choice, Entries, Held, LoadCase, Made, Offered, PlacedStructure, Proposal, SetState,
    WirePull,
};

const FACTOR: f64 = 1.2;
const PRESSURE: f64 = 500.0;
const ALONE: &str = "alone";
const LEE: &str = "lee";

struct Example;

impl Guest for Example {
    fn describe() -> CodeInfo {
        CodeInfo {
            name: "structure-load-cases-example".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "Load cases of a placed structure by invented rules (not a code)".into(),
            parameters_template: "# no parameters\n".into(),
        }
    }

    fn generate(_parameters: String) -> Result<Generated, String> {
        Ok(Generated {
            weather_cases: "format = \"ohl-weather-cases\"\nversion = 1\n".into(),
            load_cases: "format = \"ohl-load-cases\"\nversion = 1\n".into(),
            notes: Vec::new(),
            clearance_presets: Vec::new(),
        })
    }
}

fn choice(id: &str, name: &str, what: &str) -> Choice {
    Choice {
        id: id.into(),
        name: name.into(),
        what: what.into(),
    }
}

/// Every wire set strung (those of stage `sets`, none: all), in `case`.
fn states(s: &PlacedStructure, sets: Option<&[u32]>, case: &str) -> Vec<SetState> {
    let mut all: Vec<u32> = s.ends.iter().map(|e| e.set).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter()
        .filter(|x| sets.is_none_or(|of| of.contains(x)))
        .map(|set| SetState {
            set,
            line_case: case.into(),
        })
        .collect()
}

/// The pulls of the wires in `states`, by what `share` gives for each.
fn pulls(
    s: &PlacedStructure,
    states: &[SetState],
    share: impl Fn(usize) -> (f64, Option<(f64, f64)>),
) -> Vec<WirePull> {
    let mut out = Vec::new();
    for (i, e) in s.ends.iter().enumerate() {
        let (share, direction) = share(i);
        let strung = states
            .iter()
            .any(|x| x.set == e.set && e.pulls.iter().any(|p| p.line_case == x.line_case));
        if strung && share > 0.0 {
            out.push(WirePull {
                end: i as u32,
                share,
                direction,
            });
        }
    }
    out
}

/// The way the wind from the right blows on most of the wires.
fn from_right(s: &PlacedStructure) -> (f64, f64) {
    let (x, y) = s.ends.iter().fold((0.0, 0.0), |a, e| {
        (a.0 + e.wind_from_right.0, a.1 + e.wind_from_right.1)
    });
    let l = f64::hypot(x, y);
    if l > 1e-9 {
        (x / l, y / l)
    } else {
        (-1.0, 0.0)
    }
}

impl exports::ohl::plugin::structure_load_cases::Guest for Example {
    fn offer() -> Offered {
        Offered {
            code: "Example rules (invented)".into(),
            kinds: vec![
                choice(
                    "suspension",
                    "Suspension",
                    "A wire broken pulls whole (1.2)",
                ),
                choice(
                    "strain",
                    "Strain",
                    "Half of a broken wire's pull stays (1.2)",
                ),
            ],
            groups: vec![choice(
                ALONE,
                "One wire alone",
                "Beyond the rules: each wire alone, across itself",
            )],
            options: vec![choice(
                LEE,
                "Lee wall 0.7",
                "1.1 allows 0.7 of the wind on a lattice's wall in the lee, it does not ask for it",
            )],
        }
    }

    fn propose(s: PlacedStructure) -> Result<Proposal, String> {
        let held = s.ends.iter().filter(|e| e.held != Held::Suspended).count();
        let (kind, reason) = if held > 0 {
            ("strain", format!("{held} wire end(s) are dead-ended here"))
        } else {
            ("suspension", "every wire passes on a suspension".into())
        };
        let top = s
            .ends
            .iter()
            .filter(|e| e.earth)
            .max_by(|a, b| a.at.2.total_cmp(&b.at.2));
        Ok(Proposal {
            kind: kind.into(),
            reason,
            top_earth_sets: top.map(|e| e.set).into_iter().collect(),
        })
    }

    fn generate(s: PlacedStructure, entries: Entries) -> Result<Made, String> {
        let first = s
            .line_cases
            .first()
            .ok_or("the line gives no load case to take the wires' pulls from")?;
        let make = |name: String, clause: &str, sentence: String, states, pulls| LoadCase {
            name,
            clause: clause.into(),
            groups: Vec::new(),
            sentence,
            stage: None,
            twin_of: None,
            states,
            pulls,
            winds: Vec::new(),
            points: Vec::new(),
            factor: FACTOR,
            factor_from: "1.0 (invented)".into(),
            notes: Vec::new(),
        };
        let mut cases: Vec<LoadCase> = Vec::new();
        let lee = if entries.options.iter().any(|o| o == LEE) {
            0.7
        } else {
            1.0
        };
        let (x, y) = from_right(&s);
        let stages = std::iter::once((None, None)).chain(
            entries
                .stages
                .iter()
                .map(|t| (Some(t.name.clone()), Some(t.sets.as_slice()))),
        );
        for (stage, sets) in stages {
            for line_case in &s.line_cases {
                let strung = states(&s, sets, line_case);
                if strung.is_empty() {
                    continue;
                }
                for (side, towards) in [("right", (x, y)), ("left", (-x, -y))] {
                    let of = stage.as_ref().map_or(String::new(), |t| format!(", {t}"));
                    let mut c = make(
                        format!("1.1 {line_case}, wind from the {side}{of}"),
                        "1.1",
                        format!("Every wire pulls as in {line_case}; wind on the body."),
                        strung.clone(),
                        pulls(&s, &strung, |_| (1.0, None)),
                    );
                    c.stage.clone_from(&stage);
                    c.winds.push(BodyWind {
                        towards,
                        pressure: PRESSURE,
                        includes_shape: true,
                        lee,
                        above: None,
                    });
                    cases.push(c);
                }
            }
        }
        let loose = if entries.kind == "strain" { 0.5 } else { 0.0 };
        for (i, e) in s.ends.iter().enumerate() {
            let strung = states(&s, None, first);
            let (set, to) = (e.set, &e.to);
            cases.push(make(
                format!("1.2 set {set} to {to} broken"),
                "1.2",
                format!("The wire of set {set} to {to} pulls with {loose} of its pull."),
                strung.clone(),
                pulls(&s, &strung, |j| (if j == i { loose } else { 1.0 }, None)),
            ));
            if !entries.groups_off.iter().any(|g| g == ALONE) {
                let across = (e.direction.1, -e.direction.0);
                let mut c = make(
                    format!("X set {set} to {to} alone, across"),
                    "X",
                    format!("Only the wire of set {set} to {to} pulls, across its direction."),
                    strung.clone(),
                    pulls(&s, &strung, |j| {
                        (if j == i { 1.0 } else { 0.0 }, Some(across))
                    }),
                );
                c.groups.push(ALONE.into());
                cases.push(c);
            }
        }
        Ok(Made {
            cases,
            notes: vec!["Invented rules: for no design.".into()],
            replaces: vec![first.clone()],
        })
    }
}

export!(Example);
