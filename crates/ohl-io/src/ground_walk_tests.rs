// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The ground checked along a walk, its pieces made and let go: to the bit
//! the results of the ground made at once; a piece that cannot be made, and
//! points that change between two pieces, said.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ohl_clearance::case::{check_case, check_case_ahead, not_checked, not_checked_with};
use ohl_clearance::{CaseTargets, NotChecked, RuleSet, rules::Rule};
use ohl_terrain::pieces::{Make, Piece};

use super::*;

const EDGE: f64 = 50.0;

/// One test at a time: how often a piece failed is counted for the whole
/// program ([`pieces::failures`]).
static ONE: Mutex<()> = Mutex::new(());

/// Invented ground over 5 km, a point about every 7 m, with a hole and its
/// end nearer than asked beside some of the wires.
fn points() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for i in -20..740i32 {
        for j in -22..22i32 {
            let (k, l) = (f64::from(i), f64::from(j));
            let shift = f64::from((i * 31 + j * 17).rem_euclid(13)) / 5.0;
            let (x, y) = (7.0 * k + shift, 7.0 * l - shift + 300.0);
            let hole = (x - 2600.0).abs() < 60.0 && (y - 310.0).abs() < 50.0;
            let ends = x > 4000.0 && y > 312.0;
            if !hole && !ends {
                let z = 400.0 + 6.0 * (x / 90.0).sin() + 4.0 * (y / 30.0).cos();
                out.push([x, y, z + f64::from((i * 7 + j * 5).rem_euclid(9)) / 10.0]);
            }
        }
    }
    out
}

/// A wire of three per span, `swing` m beside its chord in the middle: spans
/// of 300 m, then one of 1 550 m, longer than a piece, then others; the last
/// goes back over five pieces, to some left before its turn.
fn wires(swing: f64) -> Vec<Wire> {
    let ends = [
        0.0, 300.0, 600.0, 850.0, 2400.0, 2750.0, 3000.0, 3500.0, 4300.0, 4900.0,
    ];
    let mut out = Vec::new();
    for (phase, y) in [("L1", 292.0), ("L2", 300.0), ("L3", 308.0)] {
        let back = [1500.0, 5100.0];
        for (span, e) in ends.windows(2).chain([&back[..]]).enumerate() {
            let n = ((e[1] - e[0]) / 6.0) as usize;
            let points = (0..=n)
                .map(|k| {
                    let u = k as f64 / n as f64;
                    let low = 4.0 * u * (1.0 - u);
                    [
                        e[0] + (e[1] - e[0]) * u,
                        y + swing * low,
                        424.0 - 11.0 * low,
                    ]
                })
                .collect();
            out.push(Wire {
                section: format!("S-{phase}"),
                span,
                circuit: "c".into(),
                phase: phase.into(),
                points,
                ends: vec![],
                potential: None,
                bundle: vec![],
                surface_radius: 0.015,
                polyline_error: 0.001,
                other_shape: false,
                under: None,
            });
        }
    }
    out
}

fn rules() -> Vec<Rule> {
    RuleSet::parse(
        "[[rule]]\nname = \"under\"\ntarget = \"ground\"\nvertical = 9.0\n\
         [[rule]]\nname = \"near\"\ntarget = \"ground\"\nradial = 12.0\nvertical = 8.0\n\
         exclude_near_ends = 20.0\n\
         [[rule]]\nname = \"wires\"\ntarget = \"same_line\"\nradial = 6.0\n",
    )
    .unwrap()
    .rules
}

fn targets(ground: &Terrain) -> CaseTargets<'_> {
    CaseTargets {
        voltages: &[],
        other_voltages: &[],
        ground: Some(ground),
        surfaces: &[],
        point_classes: &[],
        points: None,
        other_wires: &[],
        min_reach: 0.0,
    }
}

/// Gives the pieces of a ground made before, and counts how often each was
/// asked for; those of `broken` cannot be made.
struct Given {
    pieces: BTreeMap<Key, Arc<Piece>>,
    broken: Vec<Key>,
    asked: Mutex<BTreeMap<Key, usize>>,
    made: AtomicUsize,
}

impl Make for Given {
    fn make(&self, key: Key) -> Result<Arc<Piece>, String> {
        *self.asked.lock().unwrap().entry(key).or_default() += 1;
        if self.broken.contains(&key) {
            return Err("the disk is gone".into());
        }
        self.made.fetch_add(1, Ordering::Relaxed);
        self.pieces.get(&key).cloned().ok_or("no such piece".into())
    }
}

struct Scene {
    whole: Terrain,
    counts: Counts,
}

impl Scene {
    fn new() -> Self {
        let points = points();
        let mut counted = crate::ground_count::PerPiece::new(None, EDGE);
        points.iter().for_each(|p| counted.add(p[0], p[1], p[2]));
        Self {
            whole: Terrain::from_xyz(&points, Some(EDGE)).unwrap(),
            counts: counted.counts(),
        }
    }

    fn asked(&self, broken: &[Key]) -> (Terrain, Arc<Given>) {
        let pieces: BTreeMap<Key, _> = (self.whole.pieces().into_iter())
            .map(|p| (p.key, p))
            .collect();
        let keys = pieces.keys().copied().collect();
        let given = Arc::new(Given {
            pieces,
            broken: broken.to_vec(),
            asked: Mutex::default(),
            made: AtomicUsize::new(0),
        });
        (Terrain::asked(keys, EDGE, given.clone(), Vec::new()), given)
    }
}

/// What two positions of the wires give with the ground made at once, or
/// along a walk keeping `most` bytes.
fn found(
    ground: &Terrain,
    walk: Option<(&Counts, usize)>,
    still: &dyn Fn() -> Result<(), String>,
) -> Result<Vec<(Vec<ohl_clearance::RuleCheck>, NotChecked)>, String> {
    let (rules, all) = (rules(), [wires(0.0), wires(9.0)]);
    // (One wire not asked for.)
    let takes = |w: &Wire| w.section != "S-L2";
    let budget = Budget::new();
    let mut ahead: Vec<Option<GroundRules>> = (all.iter())
        .map(|wires| walk.map(|_| GroundRules::of(&rules, "still", wires, &takes)))
        .collect();
    if let Some((counts, most)) = walk {
        let mut positions: Vec<Position> = (all.iter().zip(&mut ahead))
            .filter_map(|(wires, found)| {
                Some(Position {
                    rules: &rules,
                    wires,
                    found: found.as_mut()?,
                })
            })
            .collect();
        check(
            &mut Walk::new(ground, counts.clone(), most),
            &mut positions,
            still,
        )?;
    }
    (all.iter().zip(&mut ahead))
        .map(|(wires, ahead)| {
            let mut checks = match ahead {
                Some(_) => check_case_ahead(
                    &rules,
                    "still",
                    wires,
                    targets(ground),
                    None,
                    ahead.as_mut(),
                ),
                None => check_case(&rules, "still", wires, targets(ground)),
            }?;
            let not = match ahead {
                Some(a) => not_checked_with(
                    &rules,
                    &checks,
                    &takes,
                    Some(ground),
                    &[],
                    None,
                    Some(a),
                    &budget,
                ),
                None => not_checked(&rules, &checks, &takes, Some(ground), &[], None, &budget),
            }?;
            // (What is found for a wire not asked for is of no use.)
            for c in &mut checks {
                if let ohl_clearance::Outcome::Wires(r) = &mut c.outcome {
                    let mut those = c.wires.iter().map(&takes);
                    r.retain(|_| those.next().unwrap());
                }
            }
            Ok((checks, not))
        })
        .collect()
}

/// Every piece kept, or none longer than it is needed (then pieces are made
/// again): the clearances, the spans without ground and those beside which it
/// ends, all to the last bit.
#[test]
fn the_walk_finds_what_the_ground_made_at_once_does() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let scene = Scene::new();
    let want = found(&scene.whole, None, &|| Ok(())).unwrap();
    let spans: Vec<usize> = (want[1].1.entries().iter())
        .map(|e| e.spans.len())
        .collect();
    assert!(
        spans.len() > 2 && spans.iter().all(|n| *n > 0),
        "{:?}",
        want[1].1
    );
    let n = scene.whole.pieces().len();
    for (most, again) in [(usize::MAX, false), (HELD, false), (0, true)] {
        let (ground, given) = scene.asked(&[]);
        let got = found(&ground, Some((&scene.counts, most)), &|| Ok(())).unwrap();
        assert!(got == want, "{most}");
        let made = given.made.load(Ordering::Relaxed);
        assert!(made <= n || again, "{most}: {made} of {n}");
        assert_eq!(
            made > given.asked.lock().unwrap().len(),
            again,
            "{most}: {made}"
        );
    }
}

/// A piece that cannot be made: every span it is near is said with the
/// reason, one whose middle lies in another piece and one longer than a piece
/// among them; the others as with the whole ground. It is not tried for each.
#[test]
fn every_span_near_a_piece_that_cannot_be_made_is_said() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let scene = Scene::new();
    let want = found(&scene.whole, None, &|| Ok(())).unwrap();
    // From x = 1024 to 2048: under the span 850–2400. From 2048 to 3072:
    // under that one too, whose middle lies before it, 2400–2750, 2750–3000
    // and the beginning of 3000–3500, whose middle lies behind it. Under
    // both the last one, 1500–5100.
    for (broken, spans) in [((1, 0), vec![3, 9]), ((2, 0), vec![3, 4, 5, 6, 9])] {
        let (ground, given) = scene.asked(&[broken]);
        let got = found(&ground, Some((&scene.counts, HELD)), &|| Ok(())).unwrap();
        let tries = given.asked.lock().unwrap()[&broken];
        assert!(tries <= 2, "{tries}");
        for ((checks, not), (whole, known)) in got.iter().zip(&want) {
            for rule in ["under", "near"] {
                let said = not.entries().iter().find(|e| {
                    e.rule == rule && matches!(&e.why, ohl_clearance::not_checked::Why::GroundNotHad(w) if w == "the disk is gone")
                });
                let said = said.unwrap_or_else(|| panic!("{rule}: {not:?}"));
                let mut of: Vec<usize> = (said.spans.iter())
                    .filter(|s| s.section == "S-L1")
                    .map(|s| s.span)
                    .collect();
                of.sort_unstable();
                assert_eq!(of, spans, "{broken:?}");
                assert_eq!(said.spans.len(), 2 * spans.len());
                let note = said.note();
                assert!(
                    note.starts_with(ohl_clearance::not_checked::MARK)
                        && note.contains("the disk is gone"),
                    "{note}"
                );
                // What else is said, of the other spans, as before.
                for e in known.entries().iter().filter(|e| e.rule == rule) {
                    let left = (e.spans.iter()).filter(|s| !spans.contains(&s.span));
                    let here = (not.entries().iter())
                        .filter(|x| x.rule == rule && x.why == e.why)
                        .flat_map(|x| &x.spans);
                    assert!(left.eq(here), "{e:?}");
                }
            }
            for (a, b) in checks.iter().zip(whole) {
                let (ohl_clearance::Outcome::Wires(x), ohl_clearance::Outcome::Wires(y)) =
                    (&a.outcome, &b.outcome)
                else {
                    assert_eq!(a, b);
                    continue;
                };
                let taken = (a.wires.iter()).filter(|w| w.section != "S-L2");
                for (w, (x, y)) in taken.zip(x.iter().zip(y)) {
                    if spans.contains(&w.span) {
                        // Never nearer than the whole ground is.
                        let d =
                            |h: Option<ohl_clearance::Hit>| h.map_or(f64::INFINITY, |h| h.distance);
                        assert!(d(x.vertical) >= d(y.vertical) && d(x.radial) >= d(y.radial));
                    } else {
                        assert_eq!(x, y, "{} {}", w.section, w.span);
                    }
                }
            }
        }
    }
}

/// Points imported into the project between two pieces: the check ends with
/// what is said of it everywhere.
#[test]
fn points_changed_between_two_pieces_end_the_check() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-ground-walk-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("p.ohl");
    let scanned = |points: Vec<[f64; 3]>| {
        points.into_iter().map(|p| ohl_lidar::LidarPoint {
            x: p[0],
            y: p[1],
            z: p[2],
            class: 2,
            intensity: 0,
            return_number: 1,
            number_of_returns: 1,
        })
    };
    let import = |name: &str, points| {
        (ohl_pointcloud::Store::open(&db).unwrap())
            .import_points(name, "", None, 64.0, 0.001, scanned(points), &Budget::new())
            .unwrap();
    };
    import("scan", points());
    let spec = format!("{}#scan", db.display());
    let held = ohl_pointcloud::of_spec::Held::of(Some(&spec)).unwrap();
    let source = ohl_pointcloud::open_source(&spec).unwrap();
    let area = ohl_lidar::Corridor::new(&[vec![[0.0, 300.0], [4900.0, 300.0]]], 80.0);
    let classes = (None, EDGE);
    let maker = crate::ground_pieces::Maker::new(&*source, &area, &[2], classes, None);
    let mut counted = crate::ground_count::PerPiece::new(None, EDGE);
    (source.visit(
        Some(&area),
        Some(&[2]),
        &Budget::new(),
        &mut |x, y, z, _| counted.add(x, y, z),
    ))
    .unwrap();
    let counts = counted.counts();
    let maker = maker.unwrap().unwrap().within(counts.clone(), 1);
    let ground = maker.asked().unwrap();
    let asked = AtomicUsize::new(0);
    let still = |change: bool| {
        if asked.fetch_add(1, Ordering::Relaxed) == 2 && change {
            import(
                "scan",
                vec![
                    [10.0, 300.0, 423.0],
                    [11.0, 301.0, 423.0],
                    [10.5, 302.0, 423.0],
                ],
            );
        }
        held.still()
    };
    let whole = found(&ground, Some((&counts, 0)), &|| still(false));
    assert!(
        whole.is_ok() && asked.load(Ordering::Relaxed) > 4,
        "{:?}",
        whole.err()
    );
    asked.store(0, Ordering::Relaxed);
    let e = found(&ground, Some((&counts, 0)), &|| still(true)).unwrap_err();
    assert!(e.contains("run again"), "{e}");
    assert_eq!(asked.load(Ordering::Relaxed), 3);
}
