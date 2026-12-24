// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tests: the views on a country's network (2026-12-17). A pick among the
//! runs near the pointer is the pick among all of them; the coarse
//! drawings show the wires and structures the fine ones do, in plan and in
//! 3D; a frame of a network seen whole draws little.

use std::collections::BTreeSet;

use super::*;
use crate::scene::Layer;
use crate::selection::{self, LidarShown, Snap, Snaps};

/// A generated country of `pylons`, its first case solved.
pub(super) fn country(name: &str, pylons: usize) -> model::Model {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-{name}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("country.ohl");
    std::fs::remove_file(&file).ok();
    let country = ohl_synth::country(&ohl_synth::Settings {
        pylons,
        ..Default::default()
    })
    .expect("a country");
    ohl_synth::project::write_project(&country, &file, "synth").expect("written");
    let mut m = model::load(
        model::Sources {
            file,
            library: Some(root().join("libraries/cables")),
            point_budget: 0,
            corridor: 60.0,
            ..Default::default()
        },
        &|_| {},
    )
    .expect("the country");
    m.shown_cases = vec![0];
    m.ensure_solved(0);
    m
}

/// The box of the line's structures.
fn around(m: &model::Model) -> ohl_render::Bounds {
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in &m.line.structures {
        for i in 0..3 {
            min[i] = min[i].min(s.position[i]);
            max[i] = max[i].max(s.position[i] + 40.0);
        }
    }
    ohl_render::Bounds { min, max }
}

/// The pick of a click and of the snap marker, among the places near the
/// pointer: the same selection, case and point as looking at every run —
/// the whole network, a valley of it and one pylon, the camera among the
/// pylons so that half of them lie behind it, all routes and one route.
#[test]
fn a_pick_near_the_pointer_is_the_pick_among_all() {
    let mut m = country("country-picks", 300);
    let size = [1200.0, 800.0];
    let all = around(&m);
    let snaps = Snaps(
        Snap::ALL
            .into_iter()
            .filter(|s| *s != Snap::LidarPoint)
            .collect(),
    );
    let at = m.line.structures[m.line.structures.len() / 2].position;
    let near = |r: f64| ohl_render::Bounds {
        min: [at[0] - r, at[1] - r, at[2]],
        max: [at[0] + r, at[1] + r, at[2] + 40.0],
    };
    let first = m.line.routes[0].id.clone();
    let mut found = BTreeSet::new();
    for (routes, hide) in [
        (vec![], false),
        (vec![first.clone()], false),
        (vec![first], true),
    ] {
        m.set_work_routes(routes.into_iter().collect());
        m.hide_other_routes = hide;
        // Every segment, for the pick among all of them, one after the
        // other (structures' and spans' segments, those not calculated
        // too, are made only when the pointer comes near them,
        // 2026-12-18); those of the routes shown.
        let scope = m.hide_other_routes.then(|| m.scope()).flatten();
        let mut every = selection::candidates(&m, 0, &snaps);
        every.retain(|c| scope.as_ref().is_none_or(|s| s.holds(&m.line, &c.0)));
        for bounds in [all, near(5_000.0), near(400.0), near(40.0)] {
            let mut cam = ohl_render::Camera::fit(&bounds);
            for turn in 0..3 {
                cam.orbit(0.7 * f64::from(turn), 0.2 * f64::from(turn));
                let project = cam.projector(size);
                let sees = |lo, hi| cam.sees_of(size, lo, hi);
                // All over the view, and beside structures and wires.
                let all_over = (0..60).map(|k| {
                    [
                        size[0] * (0.05 + 0.9 * f64::from(k % 10) / 9.0),
                        size[1] * (0.1 + 0.8 * f64::from(k / 10) / 5.0),
                    ]
                });
                let points = m.line.structures.iter().step_by(5);
                let beside = points.flat_map(|s| {
                    let up = |h| [s.position[0], s.position[1], s.position[2] + h];
                    [up(0.0), up(15.0)]
                        .into_iter()
                        .chain(s.points.first().map(|p| p.position))
                });
                let beside = beside
                    .filter_map(|p| project(p).map(|(q, _)| [q[0] + 3.0, q[1] - 2.0]))
                    .filter(|q| (0..2).all(|i| q[i] > 0.0 && q[i] < size[i]));
                for at in all_over.chain(beside) {
                    let pick = || {
                        selection::pick_seen_at(
                            &m,
                            0,
                            &snaps,
                            at,
                            14.0,
                            &project,
                            &sees,
                            None,
                            &LidarShown::Nothing,
                        )
                    };
                    let a = pick();
                    let b = crate::kept::with_searches(|| {
                        selection::pick_shown_at(
                            &m,
                            0,
                            &snaps,
                            at,
                            14.0,
                            &project,
                            &LidarShown::Nothing,
                        )
                    });
                    assert_eq!(format!("{a:?}"), format!("{b:?}"), "{bounds:?} {at:?}");
                    if turn == 0 {
                        let project = |p| project(p).map(|(q, _)| q);
                        let c = selection::pick_among_all(&every, at, 14.0, &project);
                        // (Inside a pole's outline with no line near: its
                        // structure, which no segment gives.)
                        if c != selection::Selection::None || a.0 == selection::Selection::None {
                            assert_eq!(a.0, c, "{bounds:?} {at:?}");
                        }
                    }
                    if a.0 != selection::Selection::None {
                        found.insert(format!("{:?}", a.0));
                    }
                }
            }
        }
    }
    assert!(found.len() > 100, "{} things picked", found.len());
}

/// The plan from afar draws the wires it draws near, each in its colour
/// and between its ends within half a pixel, fewer of them the farther;
/// the 3D overview draws every span of the layer once, as each finer level
/// does, and a mast line for every structure.
#[test]
fn coarse_and_fine_drawings_show_the_same_routes() {
    let mut m = country("country-levels", 300);
    let first = m.line.routes[0].id.clone();
    let b = around(&m);
    for routes in [vec![], vec![first]] {
        m.set_work_routes(routes.into_iter().collect());
        let styles = m.wire_styles(&m.line, m.section_display.coloring);
        let mut net = crate::plan_net::PlanNet::default();
        net.update(&m, 0, &styles, Some(1));
        let spans: usize = m
            .line
            .sections
            .iter()
            .map(|s| s.points.len().saturating_sub(1))
            .sum();
        let mut last = usize::MAX;
        for scale in [0.07, 0.02, 0.005, 0.001] {
            let (wires, stretches) = net.the_same_from_afar(crate::plan_net::Window {
                lo: [b.min[0] - 1e3, b.min[1] - 1e3],
                hi: [b.max[0] + 1e3, b.max[1] + 1e3],
                scale,
            });
            assert_eq!(wires, spans, "every span at {scale} px/m");
            assert!(stretches <= last && stretches > 0, "{stretches} at {scale}");
            last = stretches;
        }
        assert!(last < spans / 2, "{last} of {spans} at 1 px/km");

        // In 3D: every tile of 256 m is in one tile of each level.
        for layer in [Layer::Wires, Layer::Structures] {
            let index = crate::chunks::ChunkIndex::new(&m, layer, 0);
            let cells = index.cells().expect("a layer of the network");
            let fine: BTreeSet<_> = cells
                .iter()
                .filter(|c| c.level == 0)
                .map(|c| c.key)
                .collect();
            let mut held = fine.clone();
            for level in 1..4 {
                let under: Vec<_> = cells
                    .iter()
                    .filter(|c| c.level == level)
                    .flat_map(|c| c.children.clone())
                    .collect();
                let set: BTreeSet<_> = under.iter().copied().collect();
                assert_eq!(set.len(), under.len(), "{layer:?} {level}: a tile twice");
                assert_eq!(set, held, "{layer:?} {level}: a tile left out");
                held = cells
                    .iter()
                    .filter(|c| c.level == level)
                    .map(|c| c.key)
                    .collect();
            }
            let row = crate::lod::LodRow::default_for(layer);
            let drawn: usize = held
                .iter()
                .map(|t| index.build(&m, layer, t, 3, &row).counts().0)
                .sum();
            if layer == Layer::Wires {
                assert_eq!(drawn, spans, "the overview: every span once");
            } else {
                assert!(drawn >= m.line.structures.len(), "{drawn} structures");
            }
        }
    }
}

/// A structure dragged on a route worked on: what is taken from the step
/// before (the routes' objects, the alignments, the part solved, the
/// sections drawn from their stringing data) is what the line as it is
/// shown gives, and so are the wires solved; let go, the line is as it
/// was.
#[test]
fn a_drag_shows_what_the_line_moved_gives() {
    let mut m = country("country-drag", 300);
    let route = m.line.routes[1].id.clone();
    m.work_routes = [route.clone()].into();
    let on = m.scope_kept().expect("a route worked on");
    let id = {
        let mut on: Vec<&String> = on.structures.iter().collect();
        on.sort();
        on[on.len() / 2].clone()
    };
    let part = m.worked_part();
    let lib = m.library.clone();
    let dirty: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    m.cases[0].update_on(&m.line, &lib, &dirty, part);
    m.not_calculated();
    m.alignment_views();
    let at = m.line.structure(&id).unwrap().position;
    for k in 1..4 {
        m.preview_move(0, &id, [at[0] + f64::from(k), at[1] - 0.5, at[2]]);
        let anew = model::RoutesOf::of(&m.line);
        let kept = m.routes_of();
        assert_eq!(kept.structures, anew.structures);
        assert_eq!(kept.sections, anew.sections);
        assert_eq!(kept.jumpers, anew.jumpers);
        let index = ohl_line::index::LineIndex::of(&m.line);
        let part = crate::worked_part::WorkedPart::of(
            &m.line,
            &index,
            &anew.scope(&[route.clone()].into()),
        )
        .expect("a part");
        assert!(*m.worked_part().expect("a part") == part, "step {k}");
        assert_eq!(
            *m.not_calculated(),
            crate::worked_part::not_calculated(&m.line, &index, &m.library, &part.sections)
        );
        assert_eq!(
            format!("{:?}", m.alignment_views()),
            format!("{:?}", m.line.alignment_views())
        );
        // Solved as by the line where the structure stands now.
        let mut whole = model::Solved::as_shown(&m.line, &m.library, m.cases[0].case.clone());
        whole.shapes.retain(|s| part.sections.contains(&s.section));
        let spans = |s: &[ohl_line::solve::SectionShape]| format!("{s:?}");
        assert_eq!(spans(&m.cases[0].shapes), spans(&whole.shapes), "step {k}");
    }
    m.cancel_preview(0, &id);
    assert_eq!(m.line.structure(&id).unwrap().position, at);
    assert!(!m.previewing);
}

/// What Properties says of the object selected is what a search of the
/// line finds.
#[test]
fn the_properties_facts_are_the_lines() {
    let m = country("country-facts", 120);
    let (line, facts) = (&m.line, m.panel_facts());
    let routes = m.routes_of();
    assert_eq!(routes.structures, line.structure_routes());
    assert_eq!(
        (routes.sections.clone(), routes.jumpers.clone()),
        line.wire_routes()
    );
    assert_eq!(*facts.phases(line), line.section_phases().unwrap());
    for s in &line.structures {
        let at = facts.wires_at(line, &s.id);
        let spans: Vec<(usize, usize)> = line
            .sections
            .iter()
            .enumerate()
            .flat_map(|(i, x)| {
                x.points
                    .windows(2)
                    .enumerate()
                    .filter(|(_, w)| w[0].structure == s.id || w[1].structure == s.id)
                    .map(move |(k, _)| (i, k))
            })
            .collect();
        let jumpers: Vec<usize> = line
            .jumpers
            .iter()
            .enumerate()
            .filter(|(_, j)| j.points().any(|p| p.structure == s.id))
            .map(|(k, _)| k)
            .collect();
        assert_eq!((at.spans, at.jumpers), (spans, jumpers), "{}", s.id);
    }
    for s in &line.sections {
        assert_eq!(facts.section_wire(line, &s.id), line.section_wire(&s.id));
    }
}

/// The structures of the 3D view reach as far with what each reaches but
/// its strings as solved kept by the line's version, and the bodies' reach
/// kept by the bodies drawn, as made anew: with other routes worked on and
/// solved, a structure moved and other bodies (2026-12-19).
#[test]
fn the_structures_reach_kept_is_the_reach_made_anew() {
    let mut m = country("country-reach", 300);
    let same = |m: &model::Model| {
        let items = |s: &crate::scene::Structures| {
            s.items
                .iter()
                .map(|i| format!("{:?}", (i.anchor, i.bounds, i.near)))
                .collect::<Vec<_>>()
        };
        let kept = crate::scene::Structures::new(m, &m.line, &m.cases, 0, None);
        // (Another line than the model's: made anew.)
        let line = m.line.clone();
        let anew = crate::scene::Structures::new(m, &line, &m.cases, 0, None);
        assert!(!kept.items.is_empty());
        assert_eq!(items(&kept), items(&anew));
    };
    same(&m);
    let lib = m.library.clone();
    let dirty: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    for k in [0, 1] {
        let route = m.line.routes[k].id.clone();
        m.set_work_routes([route].into());
        let part = m.worked_part();
        m.cases[0].update_on(&m.line, &lib, &dirty, part);
        same(&m);
    }
    let on = m.scope_kept().expect("a route worked on");
    let id = on.structures.iter().next().unwrap().clone();
    let at = m.line.structure(&id).unwrap().position;
    let version = m.line_version;
    m.preview_move(0, &id, [at[0] + 40.0, at[1] - 3.0, at[2]]);
    assert!(m.line_version > version);
    same(&m);
}

/// The structures drawn with bodies reach as far with the bodies' reach
/// kept as made anew, and other bodies drawn (equal ones, elsewhere) have
/// theirs made again (2026-12-19).
#[test]
fn the_bodies_reach_kept_is_the_reach_made_anew() {
    let mut m = typed_project("bodies-reach");
    m.ensure_solved(0);
    assert!(!m.bodies.is_empty());
    let items = |m: &model::Model| {
        let s = crate::scene::Structures::new(m, &m.line, &m.cases, 0, None);
        s.items
            .iter()
            .map(|i| format!("{:?}", (i.anchor, i.bounds, i.near)))
            .collect::<Vec<_>>()
    };
    let first = items(&m);
    assert!(first.iter().any(|i| !i.ends_with("None)")), "{first:?}");
    let before = m.kept.body_reach.peek().expect("kept");
    assert!(!before.lock().unwrap().is_empty());
    assert_eq!(items(&m), first);
    m.kept.body_reach.forget();
    assert_eq!(items(&m), first);
    m.bodies = std::sync::Arc::new((*m.bodies).clone());
    assert_eq!(items(&m), first);
    let after = m.kept.body_reach.peek().expect("kept");
    assert!(!std::sync::Arc::ptr_eq(&before, &after));
}

/// The alignments draped on the ground kept are those draped anew, kept
/// while the line and the ground drawn are the same, made again after a
/// change of the line (2026-12-19).
#[test]
fn the_alignments_draped_kept_are_those_draped_anew() {
    let mut m = country("country-draped", 120);
    let s = crate::scene::layer(&m, Layer::Alignment, 0, &selection::Selection::None);
    let kept = m.kept.alignments_draped.peek().expect("kept");
    assert!(!kept.0.is_empty() && s.counts().0 > 0);
    assert_eq!(*kept, crate::scene::alignments_draped_made(&m));
    crate::scene::layer(&m, Layer::Alignment, 0, &selection::Selection::None);
    assert!(std::sync::Arc::ptr_eq(
        &kept,
        &m.kept.alignments_draped.peek().unwrap()
    ));
    let id = m.line.structures[3].id.clone();
    let at = m.line.structures[3].position;
    m.preview_move(0, &id, [at[0] + 25.0, at[1], at[2]]);
    crate::scene::layer(&m, Layer::Alignment, 0, &selection::Selection::None);
    let again = m.kept.alignments_draped.peek().unwrap();
    assert!(!std::sync::Arc::ptr_eq(&kept, &again));
    assert_eq!(*again, crate::scene::alignments_draped_made(&m));
    // Draped on every core: each alignment as draped on its own, in their
    // order.
    let ground = m.ground_drawn();
    let one: Vec<Vec<[f64; 3]>> = m
        .alignment_views()
        .iter()
        .map(|r| crate::scene::drape_alignment(&r.centreline(&m.line), ground.as_deref()))
        .collect();
    assert_eq!(again.0, one);
    // By parts on threads: each as on its own, in their order.
    let centrelines: Vec<Vec<[f64; 3]>> = m
        .alignment_views()
        .iter()
        .map(|r| r.centreline(&m.line))
        .collect();
    let many: Vec<Vec<[f64; 3]>> = (0..9u32)
        .flat_map(|k| {
            centrelines.iter().map(move |c| {
                let mut c = c.clone();
                c.iter_mut().for_each(|p| p[0] += f64::from(k) * 3.0);
                c
            })
        })
        .collect();
    let alone: Vec<Vec<[f64; 3]>> = many
        .iter()
        .map(|c| crate::scene::drape_alignment(c, ground.as_deref()))
        .collect();
    assert_eq!(
        crate::scene::draped_by_parts(&many, ground.as_deref(), 2),
        alone
    );
}

/// Where there is no ground an alignment is drawn in long straight pieces
/// (2026-12-21: 850 000 pieces of 5 m for a country's routes, at every
/// height of the camera); on the ground every sample as before, and what
/// is kept of the others where it was.
#[test]
fn alignments_are_drawn_in_long_pieces_where_there_is_no_ground() {
    // Ground from x = 1 000 to 2 000 m only.
    let n = 21;
    let ground: Vec<[f64; 3]> = (0..n * n)
        .map(|k| {
            let (x, y) = (
                1000.0 + 50.0 * f64::from(k % n),
                -500.0 + 50.0 * f64::from(k / n),
            );
            [x, y, 400.0 + 10.0 * (x / 70.0).sin()]
        })
        .collect();
    let ground = ohl_terrain::Terrain::from_xyz(&ground, None).unwrap();
    let line = [
        [0.0, 0.0, 500.0],
        [5000.0, 0.0, 450.0],
        [5000.0, 3.0, 450.0],
    ];
    let drawn = crate::scene::drape_alignment(&line, Some(&ground));
    // Every sample of 5 m, as drawn before.
    let mut every = Vec::new();
    for w in line.windows(2) {
        let n = (((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / 5.0).ceil() as usize).max(1);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let at = |k: usize| w[0][k] + (w[1][k] - w[0][k]) * t;
            let z = ground.height(at(0), at(1)).unwrap_or(at(2));
            every.push([at(0), at(1), z + 0.3]);
        }
    }
    // What is kept is some of them, in their order; those on the ground
    // all, and the last before and the first after it.
    let mut left = every.iter();
    assert!(drawn.iter().all(|p| left.any(|q| q == p)));
    let near = |p: &&[f64; 3]| (994.0..=2006.0).contains(&p[0]);
    let on: Vec<_> = every.iter().filter(near).collect();
    assert_eq!(on.len(), 203);
    assert_eq!(drawn.iter().filter(near).collect::<Vec<_>>(), on);
    assert_eq!(drawn.first(), every.first());
    assert_eq!(drawn.last(), every.last());
    // Elsewhere long pieces, none longer than 250 m.
    assert!(drawn.len() < on.len() + 24, "{}", drawn.len());
    for w in drawn.windows(2) {
        assert!((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) < 250.1);
    }
}

/// What can be clicked made off the window's thread for the snap marker
/// (a large line, 2026-12-21) is what is made here; the snaps changed
/// meanwhile, that of before is not taken; a click makes its own without
/// waiting; a small line's is not waited for.
#[test]
fn what_can_be_clicked_off_the_windows_thread_is_what_is_made_here() {
    let mut m = country("country-pick-off", 120);
    m.ensure_solved(0);
    let ctx = egui::Context::default();
    let mut piece = None;
    let mut snaps = Snaps::default();
    let mut ready =
        |m: &model::Model, snaps: &Snaps| crate::view3d::pick_ready(&mut piece, &ctx, m, 0, snaps);
    let made = || selection::PICK_SETS_MADE.with(std::cell::Cell::get);
    crate::off_thread::set_always(true);
    let before = made();
    assert!(!ready(&m, &snaps), "made at once");
    snaps.0.remove(&Snap::Span);
    assert!(!ready(&m, &snaps), "taken for other snaps");
    let t = std::time::Instant::now();
    while !ready(&m, &snaps) {
        assert!(t.elapsed().as_secs() < 60, "not made");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let off = selection::pick_set(&m, 0, &snaps);
    assert_eq!(made(), before, "made on the window's thread");
    m.kept.pick_set.forget();
    assert_eq!(
        format!("{off:?}"),
        format!("{:?}", selection::pick_set(&m, 0, &snaps))
    );
    // A click while it is made.
    m.line_version += 1;
    assert!(!ready(&m, &snaps));
    let _ = selection::pick_set(&m, 0, &snaps);
    assert!(ready(&m, &snaps));
    crate::off_thread::set_always(false);
    m.line_version += 1;
    assert!(ready(&m, &snaps));
}

/// What can be clicked made with the bodies' boxes kept is what is made
/// with them worked out anew, and other bodies drawn have theirs made
/// again (2026-12-19).
#[test]
fn what_can_be_clicked_with_the_bodies_boxes_kept_is_made_anew() {
    let mut m = typed_project("pick-boxes");
    m.ensure_solved(0);
    let mut snaps = Snaps::default();
    snaps.0.insert(Snap::Structure);
    let made = |m: &model::Model| {
        m.kept.pick_set.forget();
        format!("{:?}", selection::pick_set(m, 0, &snaps))
    };
    let first = made(&m);
    let boxes = m.kept.body_boxes.peek().expect("kept");
    assert!(!boxes.lock().unwrap().is_empty());
    assert_eq!(made(&m), first);
    m.kept.body_boxes.forget();
    assert_eq!(made(&m), first);
    m.bodies = std::sync::Arc::new((*m.bodies).clone());
    assert_eq!(made(&m), first);
    assert!(!std::sync::Arc::ptr_eq(
        &boxes,
        &m.kept.body_boxes.peek().unwrap()
    ));
}

/// The wires' items of the working line, each shape's section found by the
/// line's index kept by its version (2026-12-19), are those of the same
/// line found by its lookups (another line than the model's): on the
/// example line with its span points and on a country with routes worked
/// on.
#[test]
fn the_wire_items_with_the_kept_index_are_those_looked_up() {
    let same = |m: &model::Model, what: &str| {
        let items = |line: &ohl_line::Line| {
            let maker = crate::scene::WireMaker::new(m, line, &m.cases, 0, true, None);
            format!("{:?}", maker.items(0, true))
        };
        let kept = items(&m.line);
        let line = m.line.clone();
        assert!(kept.len() > 100, "{what}");
        assert_eq!(kept, items(&line), "{what}");
    };
    let m = crate::tests::synthetic();
    assert!(m.line.sections.iter().any(|s| !s.span_points.is_empty()));
    same(&m, "the example line");
    let mut m = country("country-wire-items", 300);
    same(&m, "the country");
    let lib = m.library.clone();
    let dirty: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    let route = m.line.routes[1].id.clone();
    m.set_work_routes([route].into());
    let part = m.worked_part();
    m.cases[0].update_on(&m.line, &lib, &dirty, part);
    same(&m, "a route worked on");
}

/// A structure moved on a line whose heavy work is spread over the frames
/// (one piece in each: the profile, each 3D layer, each chunked layer's
/// index): the frames meanwhile show what was drawn before, and once
/// settled the 3D view and the profile are drawn to the bit as when all is
/// made again in one frame (2026-12-19).
#[test]
fn work_spread_over_frames_settles_to_the_same_pictures() {
    if !crate::tests::gpu() {
        return;
    }
    let m = country("country-spread", 120);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    let settle = |h: &mut Harness<'_, App>| -> usize {
        let t = std::time::Instant::now();
        let mut waited = 0;
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            let left = r.view3d.pending() + r.model.solving.len();
            if left == 0 {
                break;
            }
            waited += 1;
            assert!(t.elapsed().as_secs() < 120, "not settled: {left}");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        h.run_steps(3);
        waited
    };
    let shot = |h: &mut Harness<'_, App>, tab: crate::app::Tab| {
        h.state_mut().show_tab(tab);
        h.run_steps(3);
        let image = h.render().expect("renders");
        image.into_raw()
    };
    let pictures = |h: &mut Harness<'_, App>| {
        settle(h);
        let profile = shot(h, crate::app::Tab::Profile);
        let view = shot(h, crate::app::Tab::View3d);
        (view, profile)
    };
    h.state_mut().show_tab(crate::app::Tab::View3d);
    settle(&mut h);
    // Moved with the work spread: some frames wait for it.
    crate::frame_work::one_a_frame(true);
    // (The line changed as an edit changes it, then the views told.)
    let r = h.state_mut().ready().unwrap();
    let id = r.model.line.structures[4].id.clone();
    let p = r.model.line.structure(&id).unwrap().position;
    r.model.preview_move(0, &id, [p[0] + 20.0, p[1], p[2]]);
    r.refresh_views();
    let waited = settle(&mut h);
    assert!(waited > 1, "{waited}");
    let spread = pictures(&mut h);
    crate::frame_work::one_a_frame(false);
    // All made again in one frame.
    let r = h.state_mut().ready().unwrap();
    r.view3d.rebuild_all();
    r.profile.invalidate();
    let whole = pictures(&mut h);
    assert!(spread.0 == whole.0, "the 3D view");
    assert!(spread.1 == whole.1, "the profile");
}

/// The wires placed in the tiles by parts on threads are placed as one
/// after another, in their order (2026-12-19).
#[test]
fn the_wires_placed_on_every_core_are_those_placed_on_one() {
    let m = country("country-placed", 120);
    let maker = crate::scene::WireMaker::new(&m, &m.line, &m.cases, 0, true, None);
    let items = maker.items(0, true);
    assert!(items.len() > 100, "{}", items.len());
    let one: Vec<_> = items.iter().map(|w| maker.place(w)).collect();
    assert!(one.iter().filter(|p| p.is_some()).count() > 100);
    let same = |a: &[Option<([f64; 2], ohl_render::Bounds)>]| {
        assert_eq!(a.len(), one.len());
        for (x, y) in a.iter().zip(&one) {
            assert_eq!(format!("{x:?}"), format!("{y:?}"));
        }
    };
    same(&crate::scene::placed_by_parts(maker.placer(), &items, 7));
    same(&crate::scene::placed_on_every_core(maker.placer(), &items));
}

/// The network's chunk indexes made off the window's thread on a copy of
/// the model that shares its line and solutions (2026-12-20) are those
/// made on the model: the same chunks, bounds and geometry at every level
/// and of the solids, with every route and with one route worked on.
#[test]
fn the_indexes_made_on_a_shared_copy_are_those_made_on_the_model() {
    use crate::chunks::ChunkIndex;
    let lod = crate::lod::LodSettings::default();
    let same = |m: &model::Model, what: &str| {
        for layer in [Layer::Structures, Layer::Wires, Layer::OtherCases] {
            let here = ChunkIndex::new(m, layer, 0);
            let copy = m.shared_copy();
            let there = std::thread::spawn(move || ChunkIndex::new(&copy, layer, 0))
                .join()
                .unwrap();
            assert!(there.current(m), "{what} {layer:?}");
            let keys = |i: &ChunkIndex| {
                let mut k: Vec<String> = i.keys().map(|k| format!("{k:?}")).collect();
                k.sort();
                k
            };
            assert_eq!(keys(&here), keys(&there), "{what} {layer:?}");
            let row = lod.row(layer);
            let mut tiles: Vec<_> = here.keys().map(|(t, _)| t).collect();
            tiles.sort();
            // (The other cases' layer: none with one case shown.)
            assert!(
                !tiles.is_empty() || layer == Layer::OtherCases,
                "{what} {layer:?}"
            );
            for t in &tiles {
                for level in 0..ohl_render::pyramid::DETAILS {
                    let a = format!("{:?}", here.build(m, layer, t, level, &row));
                    let b = format!("{:?}", there.build(m, layer, t, level, &row));
                    assert!(a == b, "{what} {layer:?} {t:?} level {level}");
                }
                let a = format!("{:?}", here.build_near(m, t));
                let b = format!("{:?}", there.build_near(m, t));
                assert!(a == b, "{what} {layer:?} {t:?} near");
            }
        }
    };
    let mut m = country("country-shared-index", 300);
    same(&m, "every route");
    let route = m.line.routes[1].id.clone();
    m.set_work_routes([route].into());
    let lib = m.library.clone();
    let dirty: Vec<String> = m.line.sections.iter().map(|s| s.id.clone()).collect();
    let part = m.worked_part();
    m.cases[0].update_on(&m.line, &lib, &dirty, part);
    same(&m, "a route worked on");
}

/// A line whose heavy pieces are made off the window's thread (the
/// network's chunks and their indexes, the profile; 2026-12-20): a
/// structure dragged and let go, another route ticked, the frames
/// meanwhile show what was drawn before, and once settled the 3D view and
/// the profile are drawn to the bit as when all is made again on the
/// window's thread.
#[test]
fn work_off_the_windows_thread_settles_to_the_same_pictures() {
    if !crate::tests::gpu() {
        return;
    }
    // (With a ground: its chunks are built off the window's thread too,
    // 2026-12-21.)
    let mut m = country("country-off-thread", 300);
    with_ground(&mut m, 60);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .wgpu()
        .build_eframe(|cc| App::with_model(m, cc.wgpu_render_state.clone()));
    let settle = |h: &mut Harness<'_, App>| -> usize {
        let t = std::time::Instant::now();
        let mut waited = 0;
        loop {
            h.step();
            let r = h.state_mut().ready().unwrap();
            let left =
                r.view3d.pending() + r.model.solving.len() + usize::from(r.profile.pending());
            if left == 0 {
                break;
            }
            waited += 1;
            assert!(t.elapsed().as_secs() < 120, "not settled: {left}");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        h.run_steps(3);
        waited
    };
    let shot = |h: &mut Harness<'_, App>, tab: crate::app::Tab| {
        h.state_mut().show_tab(tab);
        h.run_steps(3);
        // (Whatever a tab's frames started: there before the picture.)
        settle(h);
        let image = h.render().expect("renders");
        image.into_raw()
    };
    let pictures = |h: &mut Harness<'_, App>| {
        settle(h);
        let profile = shot(h, crate::app::Tab::Profile);
        let view = shot(h, crate::app::Tab::View3d);
        (view, profile)
    };
    h.state_mut().show_tab(crate::app::Tab::View3d);
    // (Near the line: its ground drawn, within 30 km.)
    let r = h.state_mut().ready().unwrap();
    let at = r.model.line.structures[4].position;
    r.view3d.set_camera(ohl_render::Camera {
        target: at,
        distance: 3_000.0,
        yaw: (-120f64).to_radians(),
        pitch: 35f64.to_radians(),
        fov_y: 45f64.to_radians(),
        exaggeration: 1.0,
        ortho: false,
    });
    settle(&mut h);
    crate::off_thread::set_always(true);
    // A structure dragged (its pieces made on the window's thread), let
    // go without a command (the line changed back, then the views told),
    // then another route ticked.
    let r = h.state_mut().ready().unwrap();
    let id = r.model.line.structures[4].id.clone();
    let p = r.model.line.structure(&id).unwrap().position;
    r.model.preview_move(0, &id, [p[0] + 20.0, p[1], p[2]]);
    r.refresh_views();
    settle(&mut h);
    let r = h.state_mut().ready().unwrap();
    r.model.cancel_preview(0, &id);
    r.refresh_views();
    let waited = settle(&mut h);
    assert!(waited > 0, "{waited}");
    let r = h.state_mut().ready().unwrap();
    let route = r.model.line.routes[1].id.clone();
    r.model.set_work_routes([route].into());
    // (The ground drawn again too: its chunks built off the window's
    // thread.)
    r.view3d.dirty.insert(Layer::Ground);
    r.refresh_views();
    let waited = settle(&mut h);
    assert!(waited > 0, "{waited}");
    let off = pictures(&mut h);
    let r = h.state_mut().ready().unwrap();
    for layer in [Layer::Structures, Layer::Wires, Layer::Ground] {
        assert!(r.view3d.built_off.contains(&layer), "{layer:?}");
    }
    crate::off_thread::set_always(false);
    // All made again on the window's thread.
    let r = h.state_mut().ready().unwrap();
    r.view3d.rebuild_all();
    r.profile.invalidate();
    let here = pictures(&mut h);
    assert!(off.0 == here.0, "the 3D view");
    assert!(off.1 == here.1, "the profile");
}

/// A rolling ground of `n` × `n` points under `m`'s structures, 200 m
/// around them.
fn with_ground(m: &mut model::Model, n: usize) {
    let (lo, hi) = {
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for s in &m.line.structures {
            for i in 0..2 {
                lo[i] = lo[i].min(s.position[i] - 200.0);
                hi[i] = hi[i].max(s.position[i] + 200.0);
            }
        }
        (lo, hi)
    };
    let points: Vec<[f64; 3]> = (0..n * n)
        .map(|k| {
            let at = |i: usize, k: usize| lo[i] + (hi[i] - lo[i]) * k as f64 / (n - 1) as f64;
            let (x, y) = (at(0, k % n), at(1, k / n));
            [x, y, 400.0 + 15.0 * (x / 90.0).sin() * (y / 70.0).cos()]
        })
        .collect();
    m.ground = Some(std::sync::Arc::new(
        ohl_terrain::Terrain::from_xyz(&points, None).unwrap(),
    ));
}

/// The alignments draped off the window's thread (a large line,
/// 2026-12-20): not there at first, the layer waiting; once they come,
/// the same to the bit as draped on the window's thread; a line changed
/// meanwhile, those of before not taken, draped again for the new one.
#[test]
fn alignments_draped_off_the_windows_thread_are_those_draped_here() {
    let mut m = country("country-draped-off", 120);
    with_ground(&mut m, 120);
    let ctx = egui::Context::default();
    let mut view = crate::view3d::View3d::default();
    let bits = |d: &crate::scene::Draped| -> Vec<u64> {
        d.0.iter()
            .flatten()
            .chain(&d.1)
            .flat_map(|p| p.map(f64::to_bits))
            .collect()
    };
    let settled = |view: &mut crate::view3d::View3d, m: &model::Model| {
        let t = std::time::Instant::now();
        while !view.draped_ready(&ctx, m) {
            assert!(t.elapsed().as_secs() < 60, "not draped");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let key = (m.line_version, m.ground_drawn_key());
        let (k, draped) = m.kept.alignments_draped.last().expect("kept");
        assert_eq!(k, key);
        draped
    };
    crate::off_thread::set_always(true);
    assert!(!view.draped_ready(&ctx, &m), "draped at once");
    let off = settled(&mut view, &m);
    let here = crate::scene::alignments_draped_made(&m);
    assert!(!here.0.is_empty() && here.0.iter().any(|r| r.len() > 2));
    assert_eq!(bits(&off), bits(&here));
    // Their layer, made there too: the one made here.
    let layer = crate::scene::layer(&m, Layer::Alignment, 0, &Default::default());
    assert_eq!(
        format!("{:?}", view.draped_scene().expect("made")),
        format!("{layer:?}")
    );
    // The line changed while they are draped: those for the line before
    // are not taken.
    m.line_version += 1;
    assert!(!view.draped_ready(&ctx, &m));
    m.line_version += 1;
    let again = settled(&mut view, &m);
    assert_eq!(
        bits(&again),
        bits(&crate::scene::alignments_draped_made(&m))
    );
    crate::off_thread::set_always(false);
    // A small line: at once, on the window's thread.
    m.line_version += 1;
    assert!(view.draped_ready(&ctx, &m));
}

/// The electric field window counts the steel of the structures of the
/// part worked on when it opens (2026-12-21: every structure's body was
/// made for it): only their bodies made, the counts those of their steel;
/// without routes worked on, every structure's.
#[test]
fn the_electric_field_window_counts_the_steel_worked_on() {
    let mut m = country("country-steel", 300);
    // (A stick drawing for each structure: the generated ones have none.)
    for st in &mut m.line.structures {
        let p = st.position;
        st.members = vec![vec![p, [p[0], p[1], p[2] + 30.0]]].into();
    }
    let route = m.line.routes[0].id.clone();
    m.set_work_routes([route].into());
    let part = m.worked_part().unwrap();
    let ids: BTreeSet<String> = part.line.structures.iter().map(|s| s.id.clone()).collect();
    assert!(ids.len() < m.line.structures.len());
    let count = |(steel, left_out): (Vec<ohl_electrical::electric::SteelMember>, Vec<String>)| {
        let with: BTreeSet<String> = steel.iter().map(|s| s.structure.clone()).collect();
        (with.len(), steel.len(), left_out.len())
    };
    let mut w = crate::electric_field::ElectricFieldWindow::default();
    let made = m.bodies.made_count().0;
    let c = w.steel_counts(&m);
    let made_now = m.bodies.made_count().0;
    assert!(made_now - made <= ids.len(), "{made} → {made_now}");
    let these = crate::electric_field::steel_of_these(&m, &|st| ids.contains(&st.id));
    assert!(c[0] > 0);
    assert_eq!((c[0], c[1], c[3]), count(these));
    // Every route: every structure's.
    m.set_work_routes(BTreeSet::new());
    let all = w.steel_counts(&m);
    assert_eq!(
        (all[0], all[1], all[3]),
        count(crate::electric_field::steel_of(&m))
    );
    assert!(all[0] > c[0], "{all:?} {c:?}");
}
