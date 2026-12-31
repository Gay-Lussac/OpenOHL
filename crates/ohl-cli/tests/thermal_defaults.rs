// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The default values of the thermal rating (emissivity, solar absorptivity,
//! roughness) a route has of its own rate the sections on it, on the command
//! line as in OHL-Design (2026-12-31). Before, every section took the line's,
//! and the currents of `ohl electrical magnetic --thermal` the program's, also
//! where the line gives others: not on the safe side for a brighter wire that
//! keeps its heat.

use std::path::{Path, PathBuf};

mod common;
use common::{example, root};
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
use ohl_line::{Defaults, Line};

/// A wire that keeps its heat: hotter at a current, and rated lower, than one
/// of the program's values.
fn hotter(d: &mut Defaults) {
    d.thermal_emissivity = 0.3;
    d.thermal_absorptivity = 0.9;
}

/// The example's wire types without the emissivity and the absorptivity they
/// give, in `dir`.
fn library(dir: &Path) -> PathBuf {
    let path = dir.join("wires.ohlw");
    let shipped = root().join("libraries/cables/acsr-examples.ohlw");
    let text = std::fs::read_to_string(shipped).unwrap();
    let (gives, keeps): (Vec<&str>, Vec<&str>) = (text.lines())
        .partition(|l| l.starts_with("emissivity") || l.starts_with("solar_absorptivity"));
    assert_eq!(gives.len(), 2);
    std::fs::write(&path, keeps.join("\n")).unwrap();
    path
}

/// The example line, its towers on `on`, `line`'s default values and `main`'s own on route "main".
fn file(dir: &Path, name: &str, on: &[&str], line: bool, main: Option<bool>) -> PathBuf {
    let mut l = Line::load(&example("synthetic-line.ohl.json")).unwrap();
    for s in &mut l.structures {
        s.routes = on.iter().map(|r| (*r).to_owned()).collect();
    }
    if line {
        hotter(&mut l.defaults);
    }
    if let Some(hot) = main {
        let mut p = l.parameters();
        p.defaults = Defaults::default();
        if hot {
            hotter(&mut p.defaults);
        }
        let route = l.routes.iter_mut().find(|r| r.id == "main").unwrap();
        route.parameters = Some(p);
    }
    let path = dir.join(format!("{name}.ohl.json"));
    std::fs::write(&path, l.to_json()).unwrap();
    path
}

/// The values of the columns of `csv` whose name `of` takes, a row after the
/// other.
fn values(csv: &Path, of: &dyn Fn(&str) -> bool) -> Vec<f64> {
    let table = std::fs::read_to_string(csv).unwrap();
    let mut rows = table.lines().map(|l| l.split(',').collect::<Vec<_>>());
    let head = rows.next().unwrap();
    let take: Vec<usize> = (0..head.len()).filter(|k| of(head[*k])).collect();
    assert!(!take.is_empty(), "{head:?}");
    rows.flat_map(|r| {
        take.iter()
            .map(|k| r[*k].trim_start_matches("at least ").parse())
            .collect::<Vec<_>>()
    })
    .filter_map(Result::ok)
    .collect()
}

/// Of `file`: the temperatures at a current, the ampacities at the limits
/// (`ohl thermal`, then the report), and the circuits' ratings as currents.
fn rated(file: &Path, library: &Path) -> [Vec<f64>; 4] {
    let csv = file.with_extension("csv");
    let rules = file.with_extension("ohlr");
    let five = "[[rule]]\nname = \"ground\"\ntarget = \"ground\"\nvertical = 5.0\n";
    std::fs::write(&rules, five).unwrap();
    let run = |args: &str| {
        let ambient = example("thermal-ambient.ohlta");
        let survey = example("synthetic-survey.csv");
        let args: Vec<String> = args
            .split_whitespace()
            .map(|a| match a {
                "LINE" => file.display().to_string(),
                "WIRES" => library.display().to_string(),
                "RULES" => rules.display().to_string(),
                "OUT" => csv.display().to_string(),
                "AMBIENT" => ambient.display().to_string(),
                "GROUND" => survey.display().to_string(),
                a => a.replace('_', " "),
            })
            .collect();
        let (_, out, err) = common::ohl_status(&args);
        assert!(!err.contains("error:"), "{args:?}: {out}{err}");
        out
    };
    let ampacity = |c: &str| c.starts_with("ampacity_a") || c.ends_with("at the limit (A)");
    run(
        "thermal clearance-check LINE --library WIRES --terrain GROUND --clearance 5 --current 900 \
         --ambient AMBIENT --csv OUT",
    );
    let heat = values(&csv, &|c| c == "temperature_c");
    run(
        "thermal clearance-limit LINE --library WIRES --terrain GROUND --clearance 5 \
         --ambient AMBIENT --csv OUT",
    );
    let limit = values(&csv, &ampacity);
    run(
        "report thermal-limit LINE --library WIRES --terrain GROUND --rules RULES \
         --ambient AMBIENT --csv OUT",
    );
    let report = values(&csv, &ampacity);
    let said = run(
        "electrical magnetic LINE --library WIRES --two-d --profile T1:T2@0.5 --max-temp 80 \
         --ambient-case summer_still_air --thermal AMBIENT",
    );
    let amps = (said.lines())
        .filter(|l| l.contains("(thermal rating"))
        .map(|l| {
            let of = l.split(" A ").next().unwrap();
            of.split_whitespace().next_back().unwrap().parse().unwrap()
        })
        .collect();
    [heat, limit, report, amps]
}

#[test]
fn a_routes_own_default_values_rate_its_sections() {
    let dir = temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-thermal-defaults-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let both = ["main", "branch"];
    let wires = library(&dir);
    let cool = rated(&file(&dir, "cool", &both, false, None), &wires);
    let hot = rated(&file(&dir, "hot", &both, true, None), &wires);
    let mut wrong = Vec::new();
    // (Alone on its route; with the other route, which takes the line's.)
    for (name, on, line, main) in [
        ("route-hot", &both[..1], false, true),
        ("route-cool", &both[..1], true, false),
        ("shared-hot", &both[..], false, true),
        ("shared-cool", &both[..], true, false),
    ] {
        let got = rated(&file(&dir, name, on, line, Some(main)), &wires);
        let what = ["temperature", "limit", "report", "magnetic"];
        for (k, what) in what.into_iter().enumerate() {
            let (cool, hot) = (&cool[k], &hot[k]);
            assert!(!cool.is_empty() && cool.len() == hot.len(), "{what}");
            assert_ne!(cool, hot, "{what}: the values make no difference");
            // Alone: its own; shared: the worse of the two.
            let want = if on.len() == 1 && !main { cool } else { hot };
            println!("{name}, {what}: {:?} wants {want:?}", got[k]);
            if &got[k] != want {
                wrong.push(format!("{name}, {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
