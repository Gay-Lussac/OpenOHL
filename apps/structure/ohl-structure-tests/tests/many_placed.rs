// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The load cases of a design code at many placed structures
//! ([`ohl_structure_link::many_placed`], 2026-12-23), with the example
//! plugin (invented rules) and invented line values: a structure that cannot
//! be worked out has its own reason and stops no other, Stop keeps what is
//! done, a case takes the time measured. (That the results are the
//! application's own is tested there: `made_ui_tests`.)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ohl_structure_link::SectionLibrary;
use ohl_structure_link::line_cases::{Chosen, LineRow, LineSummary, Ran, read_rows, run_rows};
use ohl_structure_link::line_report::LineReport;
use ohl_structure_link::made_cases::{self, Confirmation, MadeCases, Offer};
use ohl_structure_link::many_placed::{ManyPlaced, ManyProgress, NO_DESIGN, Outcome, Place};
use ohl_structure_link::plugin_check::host;
use ohl_structure_loads::{
    EndPull, LinePoint, LineQuantity, LineValue, PlacedLink, PlacedValues, SpanSide,
    WireAttachment, WireEnd, made_cases_path,
};
use ohl_structures::StructureType;
#[path = "../../../../tools/test_temp_dirs.rs"]
mod temp_dirs;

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
            ..LinePoint::default()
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
        notes.iter().any(|n| {
            n.starts_with("NOT ON THE SAFE SIDE") && n.contains("another state of the line")
        })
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

/// The table of a line in a folder of its own: `n` copies of type-02 (the
/// cases are written beside it).
struct Table {
    dir: PathBuf,
    sections: SectionLibrary,
    offer: Offer,
}

impl Table {
    fn new(name: &str) -> Option<Self> {
        let offer = offer()?;
        let dir = temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-line-cases-{name}-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(type_02(), dir.join("type-02.ohls")).unwrap();
        Some(Self {
            dir,
            sections: SectionLibrary::default(),
            offer,
        })
    }

    fn many(&self, n: usize, change: impl Fn(&mut PlacedValues)) -> ManyPlaced<'_> {
        let file = self.dir.join("type-02.ohls");
        let places = (1..=n)
            .map(|k| {
                let mut v = values(&file, &format!("T{k}"), &["A1", "A11"], 2, 20_000.0);
                change(&mut v);
                Place::new(&file, v).unwrap()
            })
            .collect();
        ManyPlaced::new(places, &self.sections, host().unwrap(), &self.offer)
    }

    /// Writes the cases of every row that Create writes.
    fn create(rows: &[LineRow]) -> usize {
        let mut n = 0;
        for r in rows.iter().filter(|r| r.to_create()) {
            let to = ohl_structure_loads::made_cases_path(&r.file, &r.structure);
            r.made.as_ref().unwrap().save(&to).unwrap();
            n += 1;
        }
        n
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn at<'a>(rows: &'a [LineRow], id: &str) -> &'a LineRow {
    rows.iter().find(|r| r.structure == id).unwrap()
}

/// Nothing is confirmed by the program; a confirmation stays while the
/// plugin proposes the same over the same wires, a kind changed by hand too;
/// it lapses with the words of what was and what is now.
#[test]
fn a_confirmation_is_the_users_and_lapses() {
    let Some(t) = Table::new("confirm") else {
        return;
    };
    let many = t.many(3, |_| {});
    let mut rows = read_rows(&many, &BTreeMap::new());
    assert!(rows.iter().all(|r| !r.confirmed && r.lapsed.is_none()));
    assert!(rows.iter().all(|r| r.made.is_ok() && !r.to_create()));
    assert_eq!(
        LineSummary::of(&rows, false).words(),
        "Of 3 structures: 3 not confirmed: NOT ALL CHECKED"
    );
    // T1 as proposed; T2 made a strain structure by hand; T3 left.
    rows[0].confirm(true);
    let chosen = Chosen {
        kind: "strain".into(),
        confirmed: true,
        now: rows[1].now.clone(),
    };
    rows[1] = LineRow::read(&many, 1, Some(&chosen));
    assert!(rows[1].confirmed && rows[1].entries.kind == "strain");
    assert_eq!(Table::create(&rows), 2);

    // Opened again: as the files say, and they are the single way's.
    let rows = read_rows(&many, &BTreeMap::new());
    assert!(at(&rows, "T1").confirmed && at(&rows, "T1").is_current());
    assert!(at(&rows, "T2").confirmed && at(&rows, "T2").entries.kind == "strain");
    assert!(!at(&rows, "T3").confirmed && at(&rows, "T3").kept.is_none());
    assert!(rows.iter().all(|r| !r.to_create()));
    for (k, id, kind) in [(0, "T1", "suspension"), (1, "T2", "strain")] {
        let entries = made_cases::MadeEntries {
            kind: kind.into(),
            ..Default::default()
        };
        let mut single = many.ask(k, Some(&entries)).unwrap();
        let sent = many.sent(k).unwrap();
        let m = single.made.as_mut().unwrap();
        m.confirmed = Some(Confirmation::of(&single.proposal, &sent));
        let file = made_cases_path(&t.dir.join("type-02.ohls"), id);
        assert_eq!(std::fs::read_to_string(file).unwrap(), m.to_toml().unwrap());
    }

    // Other pulls only: still confirmed, but the cases are of an older line.
    let more = t.many(3, |v| {
        for e in &mut v.wire_ends {
            for p in &mut e.pulls {
                p.pull[1] *= 1.1;
            }
        }
    });
    let rows = read_rows(&more, &BTreeMap::new());
    let r = at(&rows, "T1");
    assert!(r.confirmed && r.to_create());
    assert_eq!(r.older().as_deref(), Some("made for an older line"));
    assert!(r.not_runnable().unwrap().contains("older line"));
    assert_eq!(LineSummary::of(&rows, false).not_current, 2);

    // Bundles of two now: the counts changed, not confirmed any more.
    let twins = t.many(3, |v| {
        v.wire_ends.iter_mut().for_each(|e| e.subconductors = 2);
    });
    let rows = read_rows(&twins, &BTreeMap::new());
    let r = at(&rows, "T1");
    assert!(!r.confirmed && !r.to_create());
    assert_eq!(r.lapsed.as_deref(), Some("subconductors: 4, now 8"));
    // (T2's kind by hand was for the old wires: the proposal again.)
    assert_eq!(at(&rows, "T2").entries.kind, "suspension");

    // Dead-ended now: another kind proposed; the same in the table when it
    // is read again with what was set in it.
    let ending = t.many(3, |v| {
        for e in &mut v.wire_ends {
            e.attachment = WireAttachment::DeadEnded;
        }
    });
    let set: BTreeMap<String, Chosen> = (rows.iter())
        .map(|r| (r.structure.clone(), r.chosen()))
        .collect();
    assert!(!set["T1"].confirmed);
    let was = Chosen {
        confirmed: true,
        now: read_rows(&many, &BTreeMap::new())[0].now.clone(),
        ..set["T1"].clone()
    };
    for chosen in [BTreeMap::new(), BTreeMap::from([("T1".to_owned(), was)])] {
        let rows = read_rows(&ending, &chosen);
        let r = at(&rows, "T1");
        assert!(!r.confirmed && r.entries.kind == "strain");
        let why = r.lapsed.as_deref().unwrap();
        assert_eq!(
            why,
            "confirmed when the plugin proposed Suspension, it proposes Strain now"
        );
        assert!(r.open().iter().any(|o| o.contains(why)));
    }
}

/// A file from before confirmations were kept is confirmed while its kind is
/// the one proposed, and rewritten with the confirmation by Create.
#[test]
fn a_file_of_version_1_counts_while_its_kind_is_proposed() {
    let Some(t) = Table::new("version-1") else {
        return;
    };
    let many = t.many(2, |_| {});
    let file = t.dir.join("type-02.ohls");
    for (k, kind) in [(0, "suspension"), (1, "strain")] {
        let entries = made_cases::MadeEntries {
            kind: kind.into(),
            ..Default::default()
        };
        let mut m = many.ask(k, Some(&entries)).unwrap().made.unwrap();
        (m.version, m.confirmed) = (1, None);
        let to = made_cases_path(&file, many.places()[k].structure());
        m.save(&to).unwrap();
        assert!(!std::fs::read_to_string(&to).unwrap().contains("confirmed"));
    }
    let rows = read_rows(&many, &BTreeMap::new());
    assert!(rows[0].confirmed && rows[0].is_current() && rows[0].to_create());
    assert!(!rows[1].confirmed && rows[1].entries.kind == "suspension");
    assert_eq!(
        rows[1].lapsed.as_deref(),
        Some("made as Strain, the plugin proposes Suspension now")
    );
}

/// Only confirmed rows with their cases are run; one that fails is a row
/// with its words and no result; what the line left out is said.
#[test]
fn the_table_counts_what_is_not_checked() {
    let Some(t) = Table::new("count") else { return };
    let many = t.many(5, |v| match v.structure.as_str() {
        "T2" => v.missing.push(ohl_structure_loads::MissingWire {
            case: "line case 2".into(),
            kind: "section".into(),
            id: "S9".into(),
            reason: String::new(),
        }),
        "T3" => v.links.push(PlacedLink {
            label: "A1".into(),
            joint: Some("no such joint".into()),
            offset: [0.0; 3],
            unlinked: false,
        }),
        "T4" => v.wire_ends.clear(),
        _ => {}
    });
    let mut rows = read_rows(&many, &BTreeMap::new());
    // (T4 has nothing to confirm: no cases.)
    rows.iter_mut().take(4).for_each(|r| r.confirm(true));
    assert!(!rows[3].confirmed && rows[3].made.is_err());
    assert_eq!(Table::create(&rows), 3);
    let mut rows = read_rows(&many, &BTreeMap::new());
    let all: Vec<usize> = (0..rows.len()).collect();
    let progress = ManyProgress::new(vec![1.0; 5]);
    run_rows(&many, &mut rows, &all, &progress);
    let r = rows[0].result().unwrap();
    assert!(r.usage.is_some() && !r.case.is_empty() && !r.governs.is_empty());
    assert!(rows[1].result().is_some());
    assert!(
        rows[1].open()[0].starts_with(
            "NOT ON THE SAFE SIDE: the line did not solve section S9 (in line case 2)"
        )
    );
    assert!(matches!(&rows[2].ran, Ran::Failed(e) if e.contains("no such joint")));
    assert!(rows[3].ran == Ran::No && rows[4].ran == Ran::No);
    let s = LineSummary::of(&rows, false);
    assert_eq!((s.of, s.failed, s.no_cases, s.not_confirmed), (5, 1, 1, 1));
    assert_eq!(s.run(), 2, "{s:?}");
    assert!(s.words().ends_with(": NOT ALL CHECKED"), "{}", s.words());
    assert!(
        s.largest_words()
            .unwrap()
            .ends_with("of the 2 structures run")
    );
    // The report: a row each, the failed one flagged, what is not on the
    // safe side first; no pass.
    let notes = [
        "S1: a part left out, NOT ON THE SAFE SIDE".to_owned(),
        "A definition.".to_owned(),
    ];
    let report = LineReport {
        rows: &rows,
        offer: &t.offer,
        outdated: None,
        notes: &notes,
    };
    assert!(!report.passes());
    let open = report.open();
    assert!(open[0].starts_with("NOT ON THE SAFE SIDE"));
    // A note not on the safe side stands with them and is counted in the
    // head line; the others among the definitions.
    assert!(open.contains(&notes[0]) && !open.contains(&notes[1]));
    let definitions = report.definitions();
    assert!(definitions.contains(&notes[1]) && !definitions.contains(&notes[0]));
    let unsafe_notes = open.iter().filter(|n| n.contains("NOT ON THE SAFE SIDE"));
    let n = unsafe_notes.count();
    let head = report.verdict();
    assert!(
        head.contains(&format!("{n} notes NOT ON THE SAFE SIDE below")),
        "{head}"
    );
    let table = report.table();
    assert_eq!(table.rows.len(), 5);
    let csv = table.csv();
    let of = |id: &str| csv.lines().find(|l| l.starts_with(id)).unwrap();
    assert!(of("T3,").contains("failed") && of("T3,").contains("no such joint"));
    assert!(of("T5,").contains("not run"));
    // The line changed since: no usage of it counts.
    let old = LineSummary::of(&rows, true);
    assert!(old.run() == 0 && old.largest.is_none(), "{old:?}");
    // Run again and stopped at once: no earlier usage stays.
    let stopped = ManyProgress::new(vec![1.0; 5]);
    stopped.stop();
    run_rows(&many, &mut rows, &all, &stopped);
    assert!(rows.iter().all(|r| r.result().is_none()));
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
