// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What routes pinned to releases of their own cost, on a synthetic country
//! (`OHL_BENCH_PYLONS`, 12 000 by default): every other route on heavier
//! wires and on another version of the structure type, against the same
//! country with one library set — the structure loads with each shared tower
//! and each section under every version, the sections' temperatures under
//! each version of their wire, and the shared towers' types looked up.
//!
//! ```bash
//! cargo test --profile bench-fast -p ohl-reports --test each_version_speed \
//!   -- --ignored --nocapture
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use ohl_line::Line;
use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
use ohl_loads::parameter_sets::{load_variants, loads_note};
use ohl_loads::route_types::{every_version, of_several_types, reading_types};
use ohl_session::country;

const FILE: &str = "acsr-examples.ohlw";
const TYPE: &str = "tower";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn heavier(text: &str) -> String {
    text.lines()
        .map(
            |l| match l.trim_start().strip_prefix("mass_per_length = \"") {
                Some(rest) => {
                    let (num, unit) = rest.split_once(' ').expect("a value and a unit");
                    let v: f64 = num.parse().expect("a number");
                    format!("mass_per_length = \"{} {unit}", v * 1.25)
                }
                None => l.to_owned(),
            },
        )
        .collect::<Vec<_>>()
        .join("\n")
}

/// `one` with every other route on a release of its own: `union` gains its
/// wires.
fn two_sets(one: &Line, union: &mut ohl_cables::Library) -> Line {
    let text = std::fs::read_to_string(root().join("libraries/cables").join(FILE)).unwrap();
    let used: BTreeSet<&str> = (one.sections.iter().map(|s| s.cable.as_str()))
        .chain(one.jumpers.iter().map(|j| j.cable.as_str()))
        .collect();
    let mut wires = BTreeMap::new();
    for id in used {
        let text = heavier(&country::only_entry(FILE, &text, id).unwrap());
        let e = country::RouteEntry {
            kind: "cables".into(),
            file: FILE.into(),
            entry: id.into(),
            version: country::entries(FILE, &text).unwrap()[0].version.clone(),
            text,
            routes: Vec::new(),
        };
        let (name, renamed) = e.engine_file().unwrap();
        union.add_toml(Path::new(&name), &renamed).unwrap();
        wires.insert(id.to_owned(), e.qualified());
    }
    let types = [(TYPE.to_owned(), format!("{TYPE}__another1"))].into();
    let sets = vec![RouteLibrary {
        routes: one.routes.iter().step_by(2).map(|r| r.id.clone()).collect(),
        entries: [
            ("cables".to_owned(), wires),
            ("structures".to_owned(), types),
        ]
        .into(),
        words: String::new(),
    }];
    let mut two = one.clone();
    two.route_libraries = Arc::new(RouteLibraries {
        sets: sets.clone(),
        ..RouteLibraries::default()
    });
    // The shared towers as each set has them (the synthetic towers carry
    // their points themselves: the same under both).
    let mut resolved: BTreeMap<usize, BTreeMap<String, ohl_line::Structure>> = BTreeMap::new();
    for (k, of) in two.structures_of_several_versions(&two.structure_routes()) {
        for set in of {
            let s = two.structures[k].clone();
            resolved.entry(set).or_default().insert(s.id.clone(), s);
        }
    }
    two.route_libraries = Arc::new(RouteLibraries {
        sets,
        resolved,
        ..RouteLibraries::default()
    });
    two
}

#[test]
#[ignore = "a benchmark: run optimised with --ignored --nocapture"]
fn bench_each_version_on_a_country() {
    let pylons: usize = std::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let mut one = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        ..Default::default()
    })
    .unwrap()
    .line;
    for s in &mut one.structures {
        s.structure_type = Some(TYPE.into());
    }
    let mut cables = ohl_cables::Library::load(&root().join("libraries/cables")).unwrap();
    let two = two_sets(&one, &mut cables);
    let case = ohl_weather::WeatherCases::load(
        &root().join("examples/synthetic-line/weather-cases.ohlwc"),
    )
    .unwrap()
    .cases[0]
        .clone();
    let shared = of_several_types(&two);
    println!(
        "{pylons} pylons, {} routes, {} sections ({} on routes of both wires), {} towers of both \
         types",
        one.routes.len(),
        one.sections.len(),
        two.parameter_sets().several().len(),
        shared.len()
    );
    let secs = |t: Instant| t.elapsed().as_secs_f64();

    // The structure loads, one load case: the line, then under each set.
    let mut lc = ohl_loads::default_load_cases().cases;
    lc.truncate(1);
    lc[0].weather = case.name.clone();
    let budget = ohl_loads::default_budget();
    let loads = |l: &Line| {
        ohl_loads::structure_loads(l, &cables, std::slice::from_ref(&case), &lc, &budget).unwrap()
    };
    let t = Instant::now();
    let a = loads(&one);
    println!("loads, one set: {:.1} s ({} case)", secs(t), a.len());
    // (Parts of two sets are put together at a tower of one type only: the
    // wires' releases alone, too.)
    let mut wires = two.clone();
    let mut sets = two.route_libraries.sets.clone();
    for set in &mut sets {
        set.entries.remove("structures");
    }
    wires.route_libraries = Arc::new(RouteLibraries {
        sets,
        ..RouteLibraries::default()
    });
    for (what, line) in [("wires and types", &two), ("wires alone", &wires)] {
        let t = Instant::now();
        let base = loads(line);
        println!(
            "loads, two sets of {what}, the line itself: {:.1} s",
            secs(t)
        );
        let t = Instant::now();
        let variants = load_variants(line);
        println!(
            "  the line under each other set made: {:.2} s ({} of them; towers {:?})",
            secs(t),
            variants.len(),
            variants.iter().map(|v| v.2.len()).collect::<Vec<_>>()
        );
        let t = Instant::now();
        let again: Vec<_> = variants.iter().map(|(_, l, _)| loads(l)).collect();
        println!("  loads under them: {:.1} s", secs(t));
        let t = Instant::now();
        let runs: Vec<ohl_loads::each_set::Run> = (variants.iter().zip(&again))
            .map(|((words, _, at), l)| ohl_loads::each_set::Run {
                words,
                at,
                loads: l.iter().collect(),
            })
            .collect();
        let states = ohl_loads::each_set::states(line, &base.iter().collect::<Vec<_>>(), &runs);
        println!(
            "  every combination at a tower: {:.2} s ({} sets of loads)",
            secs(t),
            states.loads.len()
        );
        let t = Instant::now();
        std::hint::black_box(loads_note(line, false));
        println!("  the note: {:.2} s", secs(t));
    }

    // The types looked up.
    let t = Instant::now();
    std::hint::black_box(reading_types(&two));
    println!("types, the readers' line: {:.0} ms", secs(t) * 1e3);
    let some: Vec<_> = shared.iter().take(20).collect();
    let t = Instant::now();
    for (id, _) in &some {
        assert_eq!(every_version(&two, id).len(), 2);
    }
    let each = secs(t) / some.len().max(1) as f64;
    println!(
        "types, every version of one tower: {:.0} ms (all {}: {:.0} s)",
        each * 1e3,
        shared.len(),
        each * shared.len() as f64
    );

    // The wires' temperatures.
    let ambient = [ohl_thermal::Ambient::still("still, 35 °C", 35.0)];
    for (what, l) in [("one set", &one), ("two sets", &two)] {
        let t = Instant::now();
        let heats = ohl_thermal::sections::section_temperatures(
            l,
            &cables,
            ohl_thermal::Method::default(),
            &ambient,
            ohl_thermal::sections::Current::Given(600.0),
            None,
        );
        let failed = heats.iter().filter(|h| h.hottest().is_none()).count();
        println!(
            "temperatures, one ambient, {what}: {:.2} s ({} sections, {failed} without)",
            secs(t),
            heats.len()
        );
    }
}
