// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! What the jumpers' cuts keep and share (2026-12-16: the cut's last solve
//! taken for the case, the end sections solved once for all the jumpers
//! cut at them, the line's own solve among them) changes no result. In a
//! test program of its own: what is kept is the process's.

use ohl_core::units::{Length, Stress, Temperature};
use ohl_line::Line;
use ohl_line::jumper::{solve_jumpers, solve_one_jumper_afresh, with_threads};
use ohl_line::solve::{SectionShape, forget_solves, solve_line};
use ohl_synth::{Settings, country};
use ohl_weather::WeatherCase;

fn cables() -> ohl_cables::Library {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ohl_cables::Library::load(&root.join("libraries/cables")).unwrap()
}

/// The sections solved, and every jumper's result as text (`Debug`: every
/// number bit for bit, an error as it is said).
fn jumpers(line: &Line, lib: &ohl_cables::Library, case: &WeatherCase) -> Vec<String> {
    let shapes = sections(line, lib, case);
    solve_jumpers(line, lib, case, &shapes)
        .iter()
        .map(|r| format!("{r:?}"))
        .collect()
}

fn sections(line: &Line, lib: &ohl_cables::Library, case: &WeatherCase) -> Vec<SectionShape> {
    solve_line(line, lib, case)
        .into_iter()
        .filter_map(Result::ok)
        .collect()
}

/// Every jumper of a small branching country (some with a sag that cannot
/// be had: they fail) gives the same result bit for bit, the same words
/// where it fails, as solved with nothing kept or shared: in the still air
/// it is cut in (the line's own sections and the cut's last solve serve),
/// in other weather, from scratch and with everything kept, on one thread
/// and on all.
#[test]
fn jumpers_are_those_solved_afresh() {
    let lib = cables();
    let mut line = country(&Settings {
        pylons: 24,
        branching: 0.9,
        seed: 3,
        ..Settings::default()
    })
    .unwrap()
    .line;
    let by_sag: Vec<usize> = (0..line.jumpers.len())
        .filter(|&k| line.jumpers[k].length.is_none() && line.jumpers[k].sag.is_some())
        .collect();
    assert!(by_sag.len() > 12, "{} jumpers cut", by_sag.len());
    // Less sag than taut, more than 20 chords of wire give.
    line.jumpers[by_sag[3]].sag = Some(1e-4);
    line.jumpers[by_sag[11]].sag = Some(500.0);
    // One cut at another temperature than the others, one a little deeper.
    let t = line.jumpers[by_sag[0]].temperature;
    line.jumpers[by_sag[5]].temperature = t + 7.0;
    *line.jumpers[by_sag[8]].sag.as_mut().unwrap() += 0.1;
    let still = |t: f64| WeatherCase::still("still", Temperature::from_celsius(t));
    let windy = WeatherCase {
        wind_pressure: Stress::from_si(600.0),
        ..still(t)
    };
    let iced = WeatherCase {
        ice_thickness: Length::from_si(0.02),
        ..still(-5.0)
    };
    for case in [still(t), still(t + 50.0), windy, iced] {
        let what = case.summary();
        // As before: one after the other, each cut made again.
        forget_solves();
        let shapes = sections(&line, &lib, &case);
        let afresh: Vec<String> = line
            .jumpers
            .iter()
            .map(|j| {
                let r = solve_one_jumper_afresh(&line, &lib, &case, &shapes, j);
                format!("{r:?}")
            })
            .collect();
        let failed = afresh.iter().filter(|r| r.starts_with("Err")).count();
        assert!((2..10).contains(&failed), "{what}: {failed} failed");
        for (threads, scratch) in [(None, true), (None, false), (Some(1), true)] {
            if scratch {
                forget_solves();
            }
            let ours = match threads {
                Some(n) => with_threads(n, || jumpers(&line, &lib, &case)),
                None => jumpers(&line, &lib, &case),
            };
            for (k, (a, b)) in ours.iter().zip(&afresh).enumerate() {
                assert!(
                    a == b,
                    "{what}, threads {threads:?}, from scratch {scratch}: jumper {}:\n{a}\n{b}",
                    line.jumpers[k].id
                );
            }
        }
    }
}
