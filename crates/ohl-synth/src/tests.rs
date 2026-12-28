// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

fn small(seed: u64) -> Country {
    country(&Settings {
        pylons: 600,
        seed,
        ..Settings::default()
    })
    .unwrap()
}

/// The line's SHA-256 per seed (600 pylons): a change of the generator
/// that changes its output must change these on purpose (and the
/// baselines measured on it are then measured again). The line file
/// version is part of it: line file version 24 (2026-11-29) changed only
/// that number (the hashes with the version set back to 23 are those of
/// before, checked); so did version 25 (2026-12-06, set back to 24:
/// those of before, checked), version 26 (2026-12-06, the sections'
/// display settings; set back to 25: those of before, checked),
/// version 27 (2026-12-08, the strings' ratings kind; set back to 26:
/// those of before, checked) and version 28 (2026-12-10, the routes' own
/// parameters; set back to 27: those of before, checked) and version 29
/// (2026-12-13, each leg's own leg extension; set back to 28: those of
/// before, checked) and version 30 (2026-12-23, the creep and load cases'
/// weather in a reference state; set back to 29: those of before, checked)
/// and version 31 (2026-12-23, a structure's foundation and ground; set
/// back to 30: those of before, checked) and version 32 (2026-12-26, a post
/// insulator's ice diameter; set back to 31: those of before, checked) and
/// version 33 (2026-12-28, a post insulator's deflection; set back to 32:
/// those of before, checked).
#[test]
fn hash_per_seed() {
    for (seed, hash) in [
        (
            1,
            "ca3638cc851e801bab73e4f90e215431a2cff81ba03874a697d90dd4c3f33158",
        ),
        (
            2,
            "c4b0f9ae8cd44ce427a505e462a2ceef14fea8423fe856231d2695a1ad245b71",
        ),
    ] {
        let c = small(seed);
        assert_eq!(c.summary.hash, hash, "seed {seed}: {:#?}", c.summary);
        assert_eq!(c.hash(), hash);
    }
}

#[test]
fn same_seed_same_country_other_seed_another() {
    let a = small(7);
    let b = small(7);
    assert_eq!(a.line, b.line);
    assert_eq!(a.summary, b.summary);
    assert_ne!(small(8).summary.hash, a.summary.hash);
}

#[test]
fn counts_follow_the_settings() {
    let c = country(&Settings {
        pylons: 3000,
        ..Settings::default()
    })
    .unwrap();
    let s = &c.summary;
    assert_eq!(s.pylons, 3000);
    assert_eq!(c.line.structures.len(), 3000);
    assert_eq!(c.line.sections.len(), s.sections);
    assert_eq!(c.line.jumpers.len(), s.jumpers);
    assert!((2.1..2.9).contains(&s.systems_per_pylon), "{s:#?}");
    assert!((0.04..0.2).contains(&s.shared_share), "{s:#?}");
    // Sections of about two spans (the plan's proportions).
    let spans = s.wire_spans as f64 / s.sections as f64;
    assert!((1.5..2.6).contains(&spans), "{spans}");
    // Every pylon within the plane's extent, grown by the longest route.
    assert!(c.line.structures.iter().all(|t| t.position[0] > 0.0));
}

#[test]
fn lidar_tiles_are_deterministic_and_dense_as_asked() {
    let c = small(1);
    let corner = c.sample_tiles[0];
    let a = lidar_tile(1, corner, 0.5);
    let b = lidar_tile(1, corner, 0.5);
    assert_eq!(a.len(), (0.5 * TILE * TILE) as usize);
    assert!(
        a.iter()
            .zip(&b)
            .all(|(p, q)| p.x == q.x && p.z == q.z && p.class == q.class)
    );
    assert!(a.iter().any(|p| p.class == 5) && a.iter().any(|p| p.class == 2));
    assert!(a.iter().all(|p| p.x >= corner[0] && p.x < corner[0] + TILE));
}

#[test]
fn written_project_opens_and_takes_an_edit() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let c = country(&Settings {
        pylons: 120,
        ..Settings::default()
    })
    .unwrap();
    let path = dir.join("c.ohl");
    project::write_project(&c, &path, "synth").unwrap();
    let tiles = project::add_lidar(&c, &path, 0.2, std::time::Duration::from_secs(60)).unwrap();
    assert_eq!(tiles.len(), c.sample_tiles.len());
    assert!(tiles.iter().all(|t| t.bytes > 0));
    let b = project::measure(&path, "synth", 2, std::time::Duration::from_secs(60), false).unwrap();
    assert_eq!(b.move_s.len(), 2);
    assert_eq!(b.undo_s.len(), 2);
    assert!(b.stopped.is_none());
    let session = ohl_session::Session::open(&path).unwrap();
    assert_eq!(session.line().structures.len(), 120);
    // Undone: as generated.
    assert_eq!(
        session.line().structures[1].position,
        c.line.structures[1].position
    );
    drop(session);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A generated country written as a project, and each of its routes as one
/// of its own: the line read back and given again with one tower named
/// anew writes that tower alone (the objects are stored as they are read;
/// before, every strain tower and circuit was written again the first
/// time).
#[test]
fn the_first_line_imported_again_writes_only_what_changed() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-again-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let c = country(&Settings {
        pylons: 120,
        ..Settings::default()
    })
    .unwrap();
    let whole = dir.join("c.ohl");
    project::write_project(&c, &whole, "synth").unwrap();
    let routes = project::write_line_projects(&c, &dir.join("lines"), "synth").unwrap();
    assert!(!routes.is_empty());
    for path in std::iter::once(whole).chain(routes.into_iter().map(|r| r.1)) {
        let mut s = ohl_session::Session::open(&path).unwrap();
        let mut line = s.export();
        line.structures[1].description = "another".into();
        let id = line.structures[1].id.clone();
        let done = s
            .apply(
                "synth",
                ohl_session::Command::ReplaceLine {
                    line: Box::new(line),
                },
            )
            .unwrap();
        assert_eq!(
            done.objects,
            [(ohl_session::Kind::Structure, id)],
            "{}",
            path.display()
        );
    }
}

/// Sections of five spans asked: about five on average, the default's
/// output unchanged (its hashes above).
#[test]
fn longer_sections_when_asked() {
    let c = country(&Settings {
        pylons: 3000,
        section_spans: 5.0,
        ..Settings::default()
    })
    .unwrap();
    let spans = c.summary.wire_spans as f64 / c.summary.sections as f64;
    assert!((4.5..5.5).contains(&spans), "{spans}");
    c.line.validate().unwrap();
}

/// The rows of a project file that matter, times left out.
fn rows(path: &std::path::Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(path).unwrap();
    let mut out = Vec::new();
    for (table, cols) in [
        ("model_object", "line, kind, id, ord, version, json, gone"),
        (
            "oplog",
            "seq, user, kind, command, inverse, objects, sections, undoes, undone_by, note, line",
        ),
        (
            "spatial_index",
            "rowid, line, kind, id, level, tx, ty, xmin, ymin, xmax, ymax",
        ),
    ] {
        let mut stmt = conn
            .prepare(&format!("SELECT {cols} FROM {table} ORDER BY rowid"))
            .unwrap();
        let n = stmt.column_count();
        let mut q = stmt.query([]).unwrap();
        while let Some(r) = q.next().unwrap() {
            let mut row = format!("{table}:");
            for k in 0..n {
                let v: rusqlite::types::Value = r.get(k).unwrap();
                row.push_str(&format!(" {v:?}"));
            }
            out.push(row);
        }
    }
    out
}

/// A small synthetic country (towers of two routes, jumpers at every
/// strain tower, alignment points tied to the angle towers): random
/// commands applied in place and the whole way (country server, phase
/// 3) give the same answers, lines and files; the line kept in place is
/// the line made again from the objects.
#[test]
fn in_place_equals_the_whole_way_on_a_small_country() {
    use ohl_session::{Command, Kind, Session};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-inplace-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (k, spans) in [(3u64, 2.0), (4, 5.0)] {
        let c = country(&Settings {
            pylons: 400,
            seed: k,
            section_spans: spans,
            ..Settings::default()
        })
        .unwrap();
        let (pa, pb) = (dir.join(format!("a{k}.ohl")), dir.join(format!("b{k}.ohl")));
        project::write_project(&c, &pa, "synth").unwrap();
        project::write_project(&c, &pb, "synth").unwrap();
        let mut a = Session::open(&pa).unwrap();
        let mut b = Session::open(&pb).unwrap();
        b.set_whole_only(true);
        let mut rng = Rng(k.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 77);
        let answer = |r: Result<ohl_session::Applied, ohl_session::SessionError>| match r {
            // (Which way a command went is what differs.)
            Ok(v) => format!("ok {:?}", ohl_session::Applied { whole: false, ..v }),
            Err(e) => format!("err {e:?}"),
        };
        for step in 0..120 {
            let line = a.line();
            let t = &line.structures[rng.int(0, line.structures.len() - 1)];
            let sec = &line.sections[rng.int(0, line.sections.len() - 1)];
            let command = match rng.int(0, 9) {
                0..=3 => Command::MoveStructure {
                    id: t.id.clone(),
                    position: [
                        t.position[0] + rng.range(-10.0, 10.0),
                        t.position[1] + rng.range(-10.0, 10.0),
                        t.position[2],
                    ],
                },
                4 => Command::SetStringing {
                    section: sec.id.clone(),
                    stringing: ohl_line::Stringing::Tension {
                        horizontal_tension: rng.range(-1000.0, 30000.0),
                        temperature: 15.0,
                        condition: Default::default(),
                    },
                },
                5 => Command::Delete {
                    kind: Kind::Structure,
                    id: t.id.clone(),
                    confirm: rng.f64() < 0.7,
                },
                6 => Command::Delete {
                    kind: Kind::Section,
                    id: sec.id.clone(),
                    confirm: true,
                },
                7 => Command::Rename {
                    kind: Kind::Structure,
                    id: t.id.clone(),
                    new_id: format!("{}-r", t.id),
                },
                _ => Command::DeleteAttachment {
                    structure: sec.points[0].structure.clone(),
                    set: sec.points[0].set,
                    phase: None,
                    confirm: true,
                },
            };
            let at = format!("seed {k} step {step}: {command:?}");
            match rng.int(0, 5) {
                0 => assert_eq!(
                    answer(a.undo("synth")),
                    answer(b.undo("synth")),
                    "{at}: undo"
                ),
                1 => assert_eq!(
                    answer(a.redo("synth")),
                    answer(b.redo("synth")),
                    "{at}: redo"
                ),
                _ => assert_eq!(
                    answer(a.apply("synth", command.clone())),
                    answer(b.apply("synth", command)),
                    "{at}"
                ),
            }
            assert!(a.line() == b.line(), "{at}: line");
            a.check_kept().unwrap_or_else(|e| panic!("{at}: {e}"));
        }
        drop((a, b));
        assert_eq!(rows(&pa), rows(&pb), "seed {k}: the files");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Towers shared by several routes (phase 8) on a small synthetic
/// country: the user works on every other route. Random commands, most of
/// them at towers shared with a route outside the working set (moves,
/// strings turned to strain, sets and strings removed, renames,
/// deletions, stringing of the other routes' sections): a command
/// accepted is accepted the same without a working set; after it, the
/// sections of the routes outside the working set (all of whose towers
/// stand on such routes only) are as they were and the line is valid.
#[test]
fn shared_towers_keep_the_other_routes_connected() {
    use ohl_session::{Command, Kind, Session};
    use std::collections::{BTreeMap, BTreeSet};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-shared-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let c = country(&Settings {
        pylons: 400,
        seed: 5,
        ..Settings::default()
    })
    .unwrap();
    let (pa, pb) = (dir.join("ws.ohl"), dir.join("plain.ohl"));
    project::write_project(&c, &pa, "synth").unwrap();
    project::write_project(&c, &pb, "synth").unwrap();
    let mut ws = Session::open(&pa).unwrap();
    let mut plain = Session::open(&pb).unwrap();
    let inside: BTreeSet<String> = ws
        .line()
        .routes
        .iter()
        .step_by(2)
        .map(|r| r.id.clone())
        .collect();
    ws.set_working_set("synth", Some(inside.clone())).unwrap();
    // The other routes' own sections: every tower of theirs on outside
    // routes only (by the line's own routes of its structures).
    let theirs = |s: &Session| -> BTreeMap<String, ohl_line::Section> {
        let routes = s.line().structure_routes();
        s.line()
            .sections
            .iter()
            .filter(|x| {
                x.points.iter().all(|p| {
                    routes
                        .get(&p.structure)
                        .is_some_and(|r| !r.is_empty() && r.iter().all(|r| !inside.contains(r)))
                })
            })
            .map(|x| (x.id.clone(), x.clone()))
            .collect()
    };
    let shared: Vec<String> = {
        let routes = ws.line().structure_routes();
        routes
            .iter()
            .filter(|(_, r)| {
                r.iter().any(|x| inside.contains(x)) && r.iter().any(|x| !inside.contains(x))
            })
            .map(|(id, _)| id.clone())
            .collect()
    };
    assert!(shared.len() > 5, "{} shared towers", shared.len());
    let mut rng = Rng(std::env::var("OHL_SHARED_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5eed_0008));
    let (mut accepted, mut refused, mut notices) = (0, 0, 0);
    for step in 0..250 {
        let line = ws.line();
        let pick = shared[rng.int(0, shared.len() - 1)].clone();
        let Some(t) = line.structure(&pick).cloned() else {
            continue;
        };
        let sec = line.sections[rng.int(0, line.sections.len() - 1)].clone();
        let command = match rng.int(0, 9) {
            0..=2 => Command::MoveStructure {
                id: t.id.clone(),
                position: [
                    t.position[0] + rng.range(-3.0, 3.0),
                    t.position[1] + rng.range(-3.0, 3.0),
                    t.position[2],
                ],
            },
            3 if !t.strings.is_empty() => {
                let mut x = t.clone();
                let k = rng.int(0, x.strings.len() - 1);
                x.strings[k].strain = !x.strings[k].strain;
                Command::Put {
                    kind: Kind::Structure,
                    id: x.id.clone(),
                    value: serde_json::to_value(&x).unwrap(),
                    ord: None,
                }
            }
            4 if !t.wires.is_empty() => Command::DeleteAttachment {
                structure: t.id.clone(),
                set: t.wires[rng.int(0, t.wires.len() - 1)].set.unwrap_or(1),
                phase: None,
                confirm: true,
            },
            5 => Command::Rename {
                kind: Kind::Structure,
                id: t.id.clone(),
                new_id: format!("{}-r", t.id),
            },
            6 => Command::Delete {
                kind: Kind::Structure,
                id: t.id.clone(),
                confirm: true,
            },
            7 => Command::SetStringing {
                section: sec.id.clone(),
                stringing: ohl_line::Stringing::Tension {
                    horizontal_tension: rng.range(5000.0, 30000.0),
                    temperature: 15.0,
                    condition: Default::default(),
                },
            },
            8 if !t.points.is_empty() => {
                let mut x = t.clone();
                let k = rng.int(0, x.points.len() - 1);
                x.points[k].position[2] += rng.range(-0.5, 0.5);
                Command::Put {
                    kind: Kind::Structure,
                    id: x.id.clone(),
                    value: serde_json::to_value(&x).unwrap(),
                    ord: None,
                }
            }
            _ => Command::MoveStructure {
                id: t.id.clone(),
                position: t.position,
            },
        };
        let at = format!("step {step}: {command:?}");
        let before = theirs(&ws);
        // Undo and redo too (a move taken back moves the other route
        // again: allowed, stale again).
        let undo = rng.int(0, 5);
        let (a, at) = match undo {
            0 => (ws.undo("synth"), format!("{at} (undo)")),
            1 => (ws.redo("synth"), format!("{at} (redo)")),
            _ => (ws.apply("synth", command.clone()), at),
        };
        match a {
            Ok(a) => {
                accepted += 1;
                notices += usize::from(a.notice.is_some());
                let p = match undo {
                    0 => plain.undo("synth"),
                    1 => plain.redo("synth"),
                    _ => plain.apply("synth", command),
                };
                let p =
                    p.unwrap_or_else(|e| panic!("{at}: not accepted without a working set: {e}"));
                assert_eq!((&a.objects, &a.sections), (&p.objects, &p.sections), "{at}");
                let line = ws.line();
                for (id, s) in &before {
                    assert_eq!(
                        line.sections.iter().find(|x| x.id == *id),
                        Some(s),
                        "{at}: section {id} of an outside route"
                    );
                }
                line.validate().unwrap_or_else(|e| panic!("{at}: {e}"));
                assert!(ws.line() == plain.line(), "{at}: line");
            }
            Err(e) => {
                // An undo or redo refused by the rules only where it
                // would break the other route (never a mere move back).
                if undo <= 1 {
                    let t = e.to_string();
                    assert!(!t.contains("§7.4"), "{at}: {t}");
                }
                refused += 1
            }
        }
    }
    assert!(
        accepted > 20 && refused > 20 && notices > 10,
        "{accepted} accepted, {refused} refused, {notices} with a notice"
    );
    assert!(!ws.stale_routes().unwrap().is_empty());
    drop((ws, plain));
    // Measured with a working set: moves of shared towers, each with a
    // notice; the working set and the marks taken off again.
    let b = project::measure_with(
        &pb,
        "synth",
        3,
        std::time::Duration::from_secs(60),
        false,
        project::Shared::WorkingSet,
    )
    .unwrap();
    let run = b.working_set.unwrap();
    assert_eq!(run.moves_with_notice, 3);
    assert!(run.shared_towers > 5);
    let s = Session::open(&pb).unwrap();
    assert!(s.working_sets().is_empty() && s.stale_routes().unwrap().is_empty());
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The target size; about 20 s (most of it the line's validation), run
/// by hand: `cargo test -p ohl-synth --release -- --ignored`.
#[test]
#[ignore]
fn owner_size() {
    let t = std::time::Instant::now();
    let c = country(&Settings::default()).unwrap();
    println!("generated in {:?}: {:#?}", t.elapsed(), c.summary);
    assert_eq!(
        c.summary.hash,
        "1c14a252dda1b8d1e397fb5675a3600ff7a792d7d4af4a128b1de3a02b053d7a"
    );
}

/// Each route as a line of its own (the network's import): every section,
/// jumper and alignment in exactly one line, every pylon in at least one,
/// the towers shared by two routes in both (under the same id).
#[test]
fn route_lines_split_the_country() {
    let c = small(1);
    let lines = route_lines(&c).unwrap();
    assert_eq!(lines.len(), c.summary.routes);
    let sections: usize = lines.iter().map(|(_, l)| l.sections.len()).sum();
    assert_eq!(sections, c.line.sections.len());
    let jumpers: usize = lines.iter().map(|(_, l)| l.jumpers.len()).sum();
    assert_eq!(jumpers, c.line.jumpers.len());
    let alignments: usize = lines.iter().map(|(_, l)| l.alignments.len()).sum();
    assert_eq!(alignments, c.line.alignments.len());
    let mut seen: std::collections::BTreeMap<&str, usize> = Default::default();
    for (code, l) in &lines {
        assert_eq!(l.routes.len(), 1);
        assert_eq!(&l.routes[0].id, code);
        for s in &l.structures {
            *seen.entry(s.id.as_str()).or_default() += 1;
        }
    }
    assert_eq!(seen.len(), c.summary.pylons);
    let twice = seen.values().filter(|n| **n > 1).count();
    assert_eq!(twice, c.summary.shared_pylons);
}

/// The place index of working sets (2026-11-20, the exports' thread) on a
/// synthetic country: every route whole, a station range of each, areas
/// around structures and across the country — the same extent (and the
/// same structures' users) as by the whole scan, before and after moves
/// that take structures into other cells and lengthen spans.
#[test]
fn extents_by_place_are_the_whole_scans_on_a_country() {
    use ohl_session::Session;
    use ohl_session::working_set::Pick;
    let c = country(&Settings {
        pylons: 300,
        seed: 3,
        ..Settings::default()
    })
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-places-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::open(&dir.join("c.ohl")).unwrap();
    s.import(&c.line, "ana").unwrap();
    let square = |p: [f64; 3], h: f64| Pick::Area {
        polygon: vec![
            [p[0] - h, p[1] - h],
            [p[0] + h, p[1] - h],
            [p[0] + h, p[1] + h],
            [p[0] - h, p[1] + h],
        ],
    };
    let picks = |s: &Session| -> Vec<Vec<Pick>> {
        let line = s.line();
        let mut out: Vec<Vec<Pick>> = Vec::new();
        for r in &line.routes {
            out.push(vec![Pick::Route {
                route: r.id.clone(),
            }]);
            out.push(vec![Pick::Stations {
                route: r.id.clone(),
                alignment: None,
                from: 1000.0,
                to: 4000.0,
            }]);
        }
        for t in line.structures.iter().step_by(23) {
            out.push(vec![square(t.position, 150.0)]);
        }
        // Across a span's middle (no structure inside).
        for sec in line.sections.iter().step_by(97) {
            if let [a, z, ..] = sec.points.as_slice()
                && let (Some(a), Some(z)) =
                    (line.structure(&a.structure), line.structure(&z.structure))
            {
                let m = [
                    (a.position[0] + z.position[0]) / 2.0,
                    (a.position[1] + z.position[1]) / 2.0,
                    0.0,
                ];
                out.push(vec![square(m, 2.0)]);
            }
        }
        if let Some(t) = line.structures.first() {
            out.push(vec![square(t.position, 20_000.0)]);
        }
        out
    };
    let same = |s: &mut Session, at: &str| {
        for p in picks(s) {
            let a = s.extent_of(&p);
            let au = s.extent_users(&a);
            s.set_whole_scan(true);
            let b = s.extent_of(&p);
            let bu = s.extent_users(&b);
            s.set_whole_scan(false);
            assert_eq!(a, b, "{at}: {p:?}");
            assert_eq!(au, bu, "{at}: users of {p:?}");
        }
    };
    same(&mut s, "at first");
    let ids: Vec<String> = s
        .line()
        .structures
        .iter()
        .step_by(31)
        .map(|t| t.id.clone())
        .collect();
    for (k, id) in ids.iter().enumerate() {
        let p = s.line().structure(id).unwrap().position;
        let d = 400.0 + 900.0 * (k % 3) as f64;
        s.apply(
            "ana",
            ohl_session::Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + d, p[1] - d / 2.0, p[2]],
            },
        )
        .unwrap();
    }
    same(&mut s, "after the moves");
    let _ = std::fs::remove_dir_all(&dir);
}

/// C1 (2026-12-09): a larger country of the same density — the sides
/// scaled, the default (1) the same country bit for bit (the hashes
/// above), the counts kept; a scale outside 0.1–10 refused.
#[test]
fn extent_scale_spreads_the_routes() {
    let span = |c: &Country| {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for s in &c.line.structures {
            for k in 0..2 {
                lo[k] = lo[k].min(s.position[k]);
                hi[k] = hi[k].max(s.position[k]);
            }
        }
        [hi[0] - lo[0], hi[1] - lo[1]]
    };
    let one = country(&Settings {
        pylons: 3000,
        ..Settings::default()
    })
    .unwrap();
    let same = country(&Settings {
        pylons: 3000,
        extent_scale: 1.0,
        ..Settings::default()
    })
    .unwrap();
    assert_eq!(one.summary.hash, same.summary.hash);
    let wide = country(&Settings {
        pylons: 3000,
        extent_scale: 3.0,
        ..Settings::default()
    })
    .unwrap();
    assert_eq!(wide.summary.pylons, one.summary.pylons);
    let (a, b) = (span(&one), span(&wide));
    assert!(b[0] > 2.0 * a[0] && b[1] > 2.0 * a[1], "{a:?} → {b:?}");
    for bad in [0.0, 0.05, 11.0, f64::NAN] {
        let s = Settings {
            extent_scale: bad,
            ..Settings::default()
        };
        assert!(s.check().is_err(), "{bad}");
    }
}

/// C1's question 2 (2026-12-10): on a line whose circuits are given only
/// by the names on its sections (the synthetic country, files of before
/// circuits were objects), a section's edit keeping its circuit name and
/// place goes in place — the same line as the whole way; one giving it
/// another circuit name still goes the whole way. A settings row not of
/// its own shape is refused (it would never be read).
#[test]
fn a_section_edit_goes_in_place_on_circuits_by_name() {
    use ohl_session::{Command, Kind, Session};
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-names-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let c = country(&Settings {
        pylons: 400,
        ..Settings::default()
    })
    .unwrap();
    let (pa, pb) = (dir.join("a.ohl"), dir.join("b.ohl"));
    project::write_project(&c, &pa, "synth").unwrap();
    project::write_project(&c, &pb, "synth").unwrap();
    let mut a = Session::open(&pa).unwrap();
    let mut b = Session::open(&pb).unwrap();
    b.set_whole_only(true);
    assert!(!a.line().circuits.is_empty());
    let sec = a.line().sections[7].id.clone();
    for factor in [1.1, 1.0] {
        let wind = Command::SetWindFactor {
            section: sec.clone(),
            spans: [0, 0],
            factor,
        };
        let x = a.apply("synth", wind.clone()).unwrap();
        let y = b.apply("synth", wind).unwrap();
        assert!(!x.whole, "a wind factor in place");
        assert_eq!(x.sections, y.sections);
        assert_eq!(a.line(), b.line());
        a.check_kept().unwrap();
    }
    // Another circuit name: the circuits given by the names change.
    let mut s = a
        .line()
        .sections
        .iter()
        .find(|x| x.id == sec)
        .unwrap()
        .clone();
    s.circuit_name = "Bench circuit".into();
    let put = Command::Put {
        kind: Kind::Section,
        id: sec.clone(),
        value: serde_json::to_value(&s).unwrap(),
        ord: None,
    };
    let x = a.apply("synth", put.clone()).unwrap();
    b.apply("synth", put).unwrap();
    assert!(x.whole, "a circuit name changed: the whole way");
    assert_eq!(a.line(), b.line());
    assert!(a.line().circuits.iter().any(|c| c.name == "Bench circuit"));
    // A settings row as a bare list: refused.
    let circuits = serde_json::to_value(&a.line().circuits).unwrap();
    let bare = a.apply(
        "synth",
        Command::Put {
            kind: Kind::Meta,
            id: "circuits".into(),
            value: circuits.clone(),
            ord: None,
        },
    );
    assert!(bare.is_err(), "{bare:?}");
    a.apply(
        "synth",
        Command::Put {
            kind: Kind::Meta,
            id: "circuits".into(),
            value: serde_json::json!({ "circuits": circuits }),
            ord: None,
        },
    )
    .unwrap();
    drop((a, b));
    let _ = std::fs::remove_dir_all(&dir);
}

/// C1's question 7 (O17, decided 2026-12-10), measured: a command the
/// whole way (a settings row; a settings row with a structure moved) and
/// the first move after it, on a synthetic country of `OHL_BENCH_PYLONS`
/// (12 000) as one model at the density of 12 000 pylons; `OHL_BENCH_REPS`
/// rounds (5). One JSON line per round on stdout.
///
/// ```bash
/// OHL_BENCH_PYLONS=12000 cargo test --release -p ohl-synth \
///   whole_way_then_a_move_benchmark -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a benchmark"]
fn whole_way_then_a_move_benchmark() {
    use ohl_session::{Command, Session};
    let pylons: usize = ohl_core::env::var("OHL_BENCH_PYLONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(12_000);
    let reps: usize = ohl_core::env::var("OHL_BENCH_REPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let c = country(&Settings {
        pylons,
        extent_scale: (pylons as f64 / 12_000.0).sqrt().clamp(0.1, 10.0),
        ..Settings::default()
    })
    .unwrap();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-synth-q7-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("c.ohl");
    crate::project::write_project(&c, &path, "ana").unwrap();
    let mut s = Session::open(&path).unwrap();
    let ids: Vec<String> = s
        .line()
        .structures
        .iter()
        .step_by(97)
        .map(|t| t.id.clone())
        .collect();
    let mut k = 0;
    let mut move_one = |s: &mut Session| {
        let id = &ids[k % ids.len()];
        k += 1;
        let p = s.line().structure(id).unwrap().position;
        let t = std::time::Instant::now();
        s.apply(
            "ana",
            Command::MoveStructure {
                id: id.clone(),
                position: [p[0] + 0.5, p[1], p[2]],
            },
        )
        .unwrap();
        t.elapsed().as_secs_f64() * 1e3
    };
    // A move first: the wind sides made.
    move_one(&mut s);
    for round in 0..reps {
        let mut d = s.line().defaults;
        d.jumper_stiffness_factor = 1.0 - 0.01 * (round + 1) as f64;
        let settings = s.defaults_command(d);
        let t = std::time::Instant::now();
        s.apply("ana", settings).unwrap();
        let settings_ms = t.elapsed().as_secs_f64() * 1e3;
        let after_settings_ms = move_one(&mut s);
        // A settings row and a structure moved, the whole way.
        let mut d = s.line().defaults;
        d.jumper_exit_angle_deg = 10.0 + (round + 1) as f64;
        let id = &ids[(round * 7 + 3) % ids.len()];
        let p = s.line().structure(id).unwrap().position;
        let batch = Command::Batch {
            commands: vec![
                s.defaults_command(d),
                Command::MoveStructure {
                    id: id.clone(),
                    position: [p[0], p[1] + 0.5, p[2]],
                },
            ],
        };
        let t = std::time::Instant::now();
        s.apply("ana", batch).unwrap();
        let batch_ms = t.elapsed().as_secs_f64() * 1e3;
        let after_batch_ms = move_one(&mut s);
        println!(
            "{}",
            serde_json::json!({"round": round, "pylons": pylons,
                "settings_ms": settings_ms, "move_after_settings_ms": after_settings_ms,
                "batch_ms": batch_ms, "move_after_batch_ms": after_batch_ms})
        );
    }
    s.check_kept().unwrap();
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}
