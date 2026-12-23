// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The load cases of a design code at many placed structures
//! ([`ohl_structure_link::many_placed`], 2026-12-23), with the example
//! plugin (invented rules) and invented line values: a structure that cannot
//! be worked out has its own reason and stops no other, Stop keeps what is
//! done, a case takes the time measured. (That the results are the
//! application's own is tested there: `made_ui_tests`.)

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ohl_structure_link::SectionLibrary;
use ohl_structure_link::made_cases::{self, MadeCases, Offer};
use ohl_structure_link::many_placed::{ManyPlaced, ManyProgress, NO_DESIGN, Outcome, Place};
use ohl_structure_link::plugin_check::host;
use ohl_structure_loads::{
    EndPull, LinePoint, LineQuantity, LineValue, PlacedLink, PlacedValues, SpanSide,
    WireAttachment, WireEnd,
};
use ohl_structures::StructureType;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The example plugin's offer, when built.
fn offer() -> Option<Offer> {
    const NAME: &str = "structure-load-cases-example";
    let dir = root().join("plugins/examples").join(NAME);
    if !ohl_plugins::Manifest::load(&dir)
        .unwrap()
        .entry_path()
        .is_file()
    {
        assert!(
            ohl_core::env::var_os("OHL_REQUIRE_PLUGIN_TESTS").is_none(),
            "plugin not built: {NAME}"
        );
        eprintln!("skipping: {NAME} not built");
        return None;
    }
    let (mut offers, problems) = made_cases::offers(host().unwrap(), &[(NAME.into(), dir)]);
    assert!(problems.is_empty(), "{problems:?}");
    offers.pop()
}

/// Invented values of structure `id` with a wire to each side at the points
/// `labels` of its file, each pulling `pull` N in `cases` line cases.
fn values(file: &Path, id: &str, labels: &[&str], cases: usize, pull: f64) -> PlacedValues {
    let text = std::fs::read_to_string(file).unwrap();
    let t = <StructureType as ohl_structures::LibraryItem>::parse(file, &text).unwrap();
    let mut v = PlacedValues::pending(id, "invented line", &t.id, "");
    v.note = None;
    v.cases = (1..=cases).map(|k| format!("line case {k}")).collect();
    v.sources = vec![ohl_structure_loads::CaseSource::LoadCase; cases];
    for (n, label) in labels.iter().enumerate() {
        let set = n as u32 + 1;
        let p = t.points.iter().find(|p| p.label == *label).unwrap();
        let at = p.position().map(|x| x.si());
        v.values.points.push(LinePoint {
            label: (*label).into(),
            sets: vec![set],
            phases: vec![],
        });
        for (k, case) in v.cases.iter().enumerate() {
            let side = 400.0 + 25.0 * k as f64;
            for (quantity, value) in [
                (LineQuantity::Transverse, side),
                (LineQuantity::Longitudinal, 0.0),
                (LineQuantity::Vertical, 6000.0),
                (LineQuantity::PullBackTransverse, 0.0),
                (LineQuantity::PullBackLongitudinal, -pull),
                (LineQuantity::PullAheadTransverse, 0.0),
                (LineQuantity::PullAheadLongitudinal, pull),
            ] {
                v.values.values.push(LineValue {
                    case: case.clone(),
                    point: Some((*label).into()),
                    set: None,
                    quantity,
                    value,
                });
            }
        }
        for (side, way) in [(SpanSide::Back, -1.0), (SpanSide::Ahead, 1.0)] {
            v.wire_ends.push(WireEnd {
                section: format!("S{set}"),
                set,
                points: vec![(*label).into()],
                at,
                side,
                to: format!("next {way}"),
                direction: [0.0, way],
                wind_from_right: [-1.0, 0.0],
                span: 300.0,
                section_length: 1200.0,
                attachment: WireAttachment::Suspended,
                earth: false,
                system: Some("System 1".into()),
                circuit: String::new(),
                phase: "L1".into(),
                wire_type: "invented".into(),
                subconductors: 1,
                pulls: v
                    .cases
                    .iter()
                    .map(|c| EndPull {
                        case: c.clone(),
                        pull: [0.0, way * pull],
                    })
                    .collect(),
                no_pulls: None,
            });
        }
    }
    v
}

fn type_02() -> PathBuf {
    root().join("examples/synthetic-line/Structures/type-02.ohls")
}

fn place(id: &str, change: impl FnOnce(&mut PlacedValues)) -> Place {
    let mut v = values(&type_02(), id, &["A1", "A11"], 2, 20_000.0);
    change(&mut v);
    Place::new(&type_02(), v).unwrap()
}

/// One bad place each way among two good ones: the good ones are worked
/// out, each bad one says why; it counts as done, not as stopped.
#[test]
fn a_structure_that_fails_stops_no_other() {
    let Some(offer) = offer() else { return };
    let sections = SectionLibrary::default();
    let gone = Place::new(
        Path::new("not there.ohls"),
        values(&type_02(), "T3", &["A1"], 1, 1.0),
    )
    .unwrap();
    let outline = root().join("examples/synthetic-line/Structures/type-01.ohls");
    let of_outline = {
        let mut v = values(&type_02(), "T5", &["A1", "A11"], 2, 20_000.0);
        v.structure_type = "type-01".into();
        Place::new(&outline, v).unwrap()
    };
    let places = vec![
        place("T1", |_| {}),
        place("T2", |v| v.extension = Some("+9".into())),
        gone,
        place("T4", |v| {
            v.links.push(PlacedLink {
                label: "A1".into(),
                joint: Some("no such joint".into()),
                offset: [0.0; 3],
                unlinked: false,
            });
        }),
        of_outline,
        place("T6", |_| {}),
        place("T7", |v| v.wire_ends.clear()),
    ];
    let many = ManyPlaced::new(places, &sections, host().unwrap(), &offer);
    let good = many.ask(0, None).unwrap().made.unwrap();
    for (k, why) in [
        (1, "no extension \"+9\""),
        (2, "not there.ohls"),
        (6, made_cases::NO_WIRE_ENDS),
    ] {
        let e = many.ask(k, None).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    // (Those without cases of their own run with the first one's, under
    // their name, to see what the run says.)
    let made: Vec<MadeCases> = many
        .places()
        .iter()
        .map(|p| MadeCases {
            structure: p.structure().into(),
            ..good.clone()
        })
        .collect();
    let rows: Vec<(usize, &MadeCases)> = made.iter().enumerate().collect();
    let progress = ManyProgress::new(vec![1.0; rows.len()]);
    let out = many.run(&rows, 3, &progress, |_, run| run);
    let why = |k: usize| match &out[k] {
        Outcome::Failed(e) => e.clone(),
        o => panic!("{k}: {o:?}"),
    };
    assert!(why(1).contains("no extension \"+9\""), "{}", why(1));
    assert!(why(2).contains("not there.ohls"), "{}", why(2));
    assert!(why(3).contains("links point A1 linked to joint no such joint"));
    assert_eq!(why(4), NO_DESIGN);
    for k in [0, 5] {
        let run = out[k].done().unwrap();
        assert!(run.cases.iter().all(|c| c.usage().is_some()));
    }
    // T1 has its own cases; T6's were T1's: not those of T6 as sent.
    let old = |k: usize| {
        let notes = &out[k].done().unwrap().notes;
        notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE") && n.contains("made before the line"))
    };
    assert!(!old(0) && old(5));
    assert_eq!(progress.now().done, rows.len());

    // Another structure's cases are refused.
    let e = many.run(&[(5, &good)], 1, &ManyProgress::new(vec![1.0]), |_, _| ());
    assert_eq!(
        e,
        [Outcome::Failed(
            "the load cases are those of T1, not of T6".into()
        )]
    );
}

/// Stop after the second structure: what is done is kept, the others are
/// stopped, none is a failure.
#[test]
fn stop_keeps_what_is_done() {
    let Some(offer) = offer() else { return };
    let sections = SectionLibrary::default();
    let places = (1..=5).map(|k| place(&format!("T{k}"), |_| {})).collect();
    let many = ManyPlaced::new(places, &sections, host().unwrap(), &offer);
    let made: Vec<MadeCases> = (0..5)
        .map(|k| many.ask(k, None).unwrap().made.unwrap())
        .collect();
    let rows: Vec<(usize, &MadeCases)> = made.iter().enumerate().collect();
    let progress = ManyProgress::new(vec![1.0; 5]);
    assert_eq!(progress.now().left, None);
    let seen = AtomicUsize::new(0);
    let out = many.run(&rows, 1, &progress, |k, run| {
        if seen.fetch_add(1, Ordering::Relaxed) == 1 {
            progress.stop();
        }
        (k, run.cases.len())
    });
    assert!(progress.stopped());
    let done: Vec<usize> = out.iter().filter_map(|o| o.done()).map(|x| x.0).collect();
    assert_eq!(done, [0, 1], "{out:?}");
    assert!(out[2..].iter().all(|o| *o == Outcome::Stopped));
    let now = progress.now();
    assert_eq!((now.done, now.of), (2, 5));
    assert!((now.share - 0.4).abs() < 1e-12 && now.left.unwrap() > 0.0);
    // Nothing to run: nothing done.
    let none = ManyProgress::new(Vec::new());
    assert!(many.run(&[], 4, &none, |k, _| k).is_empty());
    assert_eq!((none.now().done, none.now().of), (0, 0));
}

/// The time and memory of a lattice at full design with some 70 cases
/// (`cargo nextest run … --run-ignored all`, or the test program under
/// `/usr/bin/time -l` for the memory).
#[test]
#[ignore = "a measurement"]
fn measure_a_full_lattice() {
    let Some(offer) = offer() else { return };
    let env = |n: &str| ohl_core::env::var(n).ok().and_then(|v| v.parse().ok());
    let (side, n) = (
        env("OHL_MANY_SIDE").unwrap_or(1),
        env("OHL_MANY_PLACES").unwrap_or(4),
    );
    let file = root().join("examples/tutorial-structures/tutorial-pylon.ohls");
    let sections = SectionLibrary::load(&file.with_file_name("Sections")).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let t = <StructureType as ohl_structures::LibraryItem>::parse(&file, &text).unwrap();
    let labels: Vec<&str> = t.points.iter().map(|p| p.label.as_str()).collect();
    let places = (0..n)
        .map(|k| {
            let v = values(
                &file,
                &format!("T{k}"),
                &labels,
                28,
                20_000.0 + 100.0 * k as f64,
            );
            Place::new(&file, v).unwrap()
        })
        .collect();
    let many = ManyPlaced::new(places, &sections, host().unwrap(), &offer);
    let start = std::time::Instant::now();
    let made: Vec<MadeCases> = (0..n)
        .map(|k| many.ask(k, None).unwrap().made.unwrap())
        .collect();
    let asked = start.elapsed();
    let time = many.measure(0, &made[0], 20).unwrap();
    let rows: Vec<(usize, &MadeCases)> = made.iter().enumerate().collect();
    let progress = ManyProgress::new(vec![1.0; n]);
    let out = many.run(&rows, side, &progress, |_, run| {
        let failed = run
            .cases
            .iter()
            .filter(|c| c.usage().is_none_or(f64::is_infinite))
            .count();
        (run.cases.len(), failed)
    });
    println!(
        "{} members, {} points; {n} structures, {side} at a time: cases (run, failed) {:?}; made \
         in {asked:?}; run in {:.2} s; measured {time:?}, so one structure {:?}",
        t.members.len(),
        labels.len(),
        out[0],
        progress.now().seconds,
        time.of(out[0].done().unwrap().0),
    );
}
