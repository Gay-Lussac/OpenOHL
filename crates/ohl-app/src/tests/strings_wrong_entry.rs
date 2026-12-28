// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Strings without a library label are given an entry of the insulator
//! library when a project is opened and when they are changed
//! ([`ohl_line::Line::catalogue_strings`]). An entry is found by tension or
//! suspension, length, weight, wind area and stiffness only, so an entry of
//! another kind, or with ratings the string never had, can be taken. These
//! tests say what should be; they fail today and are ignored until that is
//! decided. Every value INVENTED.

use super::strings_deleted_assembly::project;
use super::*;

use ohl_clearance::strings::StringRule;
use ohl_core::units::{Area, Force, Length};
use ohl_line::InsulatorString;
use ohl_structures::{AssemblyKind, InsulatorAssembly, RatingKind};

const WEIGHT: f64 = 900.0;
const WIND_AREA: f64 = 0.3;
const STIFFNESS: f64 = 5.0e7;

/// An entry with the five values of T2's string S1.
fn entry(id: &str, kind: AssemblyKind) -> InsulatorAssembly {
    let ex = root().join("examples/synthetic-line/synthetic-line.ohl.json");
    let line = ohl_line::Line::load(&ex).unwrap();
    let t2 = line.structure("T2").unwrap();
    let length = t2.string_length(t2.string("S1").unwrap()).unwrap();
    let post = kind == AssemblyKind::Post;
    InsulatorAssembly {
        format: None,
        version: None,
        id: id.into(),
        name: format!("{id} (invented)"),
        kind,
        source: Some("INVENTED for a test".into()),
        length: Length::from_meters(length),
        weight: Force::from_newtons(WEIGHT),
        axial_stiffness: Force::from_newtons(STIFFNESS),
        wind_area: Area::from_square_meters(WIND_AREA),
        half_width: None,
        max_load: Some(Force::from_newtons(120_000.0)),
        max_swing: None,
        max_swing_across: None,
        max_swing_along: None,
        cantilever_load: post.then(|| Force::from_newtons(10_000.0)),
        compression_load: post.then(|| Force::from_newtons(40_000.0)),
        ice_diameter: None,
        deflection: None,
        ratings: Some(RatingKind::DesignValue),
        volumes: Default::default(),
    }
}

/// What the user sees of T2's string S1 in the high wind: how far its wire
/// point moves off straight down, its force and swing, its rows in String
/// checks.
fn seen(m: &mut model::Model) -> String {
    let k = m
        .cases
        .iter()
        .position(|c| c.case.name == "high wind")
        .unwrap();
    m.ensure_solved(k);
    let case = &m.cases[k];
    let posts = ohl_line::post::post_loads(&m.line, &m.library, &case.case, &case.shapes);
    let x = m.line.structure("T2").unwrap().string("S1").unwrap();
    let mut out = format!(
        "label {:?}, post {}, limits {:?}, cantilever {:?}, ratings {:?}\n",
        x.insulator,
        x.post,
        x.limits(),
        x.cantilever_load,
        x.ratings
    );
    for s in &case.shapes {
        let of_t2 = |l: &str| s.section == "S1" && l == "S1";
        for (p, strings) in s.strings.iter().enumerate() {
            let clamp = s.clamps[p];
            let here = m.line.structure("T2").unwrap().position;
            if (clamp[0] - here[0]).hypot(clamp[1] - here[1]) > 20.0 {
                continue;
            }
            for t in strings.iter().filter(|t| of_t2(&t.label)) {
                let d = [t.bottom[0] - t.top[0], t.bottom[1] - t.top[1]];
                out += &format!(
                    "wire point {:.2} m off, force {:.0} N, swing {:.1}°\n",
                    d[0].hypot(d[1]),
                    t.force,
                    t.swing.total_deg
                );
            }
        }
        for (span, w) in s.spans.iter().enumerate().take(2) {
            let low = w.points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
            let side = w.points.iter().map(|p| p[1].abs()).fold(0.0, f64::max);
            if s.section == "S1" {
                out += &format!(
                    "span {}: lowest {low:.2} m, furthest across {side:.2} m\n",
                    span + 1
                );
            }
        }
    }
    let name = case.case.name.clone();
    let report = ohl_clearance::strings::check(
        &m.line,
        &[(&name, None, &case.shapes)],
        &[(&name, None, &posts)],
        &[StringRule::blank("own")],
        &Default::default(),
    );
    for r in report
        .rows
        .iter()
        .filter(|r| r.structure == "T2" && r.string == "S1")
    {
        out += &format!(
            "String checks: {:?} {:.0} against {:.0}, {:.0} %, {}\n",
            r.measure,
            r.value,
            r.limit,
            100.0 * r.usage,
            if r.pass { "pass" } else { "fail" }
        );
    }
    out
}

/// T2's string S1 made by `edit`, without a label, in a project whose
/// library is `library` alone: as opened, before and after the program gives
/// the strings their labels. Prints what the user sees of both.
fn labelled(
    name: &str,
    library: InsulatorAssembly,
    edit: impl Fn(&mut InsulatorString),
) -> (InsulatorString, InsulatorString) {
    let m = project(name, &[library], |l| {
        for s in &mut l.structures {
            for x in &mut s.strings {
                if s.id == "T2" && x.label == "S1" {
                    (x.weight, x.wind_area, x.stiffness) = (WEIGHT, WIND_AREA, Some(STIFFNESS));
                    edit(x);
                }
            }
        }
    });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1500.0, 950.0))
        .build_eframe(|_| App::with_model(m, None));
    h.run();
    let r = h.state_mut().ready().unwrap();
    let string = |m: &model::Model| {
        m.line
            .structure("T2")
            .unwrap()
            .string("S1")
            .unwrap()
            .clone()
    };
    let was = string(&r.model);
    println!("{name}, before:\n{}", seen(&mut r.model));
    r.catalogue_strings();
    let is = string(&r.model);
    println!("{name}, after:\n{}", seen(&mut r.model));
    assert!(was.insulator.is_none() && is.insulator.is_some());
    (was, is)
}

/// A post without a label, a suspension assembly of the same five values in
/// the library: the post must not take that entry nor its tension rating.
#[test]
#[ignore = "fails: entries are found without their kind (core), 2026-12-27, not decided"]
fn a_post_does_not_take_a_suspension_entry() {
    let suspension = entry("a-suspension", AssemblyKind::Suspension);
    let (was, is) = labelled("wrong-entry-post", suspension, |x| {
        x.post = true;
        x.cantilever_load = Some(9_100.0);
    });
    assert!(was.post && is.post);
    assert_ne!(is.insulator.as_deref(), Some("a-suspension"));
    assert_eq!(is.limits(), was.limits());
    assert_eq!(is.ratings, was.ratings);
}

/// A string that hangs, a post of the same five values in the library: the
/// string must not become a post.
#[test]
#[ignore = "fails: entries are found without their kind (core), 2026-12-27, not decided"]
fn a_hanging_string_does_not_take_a_posts_entry() {
    let post = entry("a-post", AssemblyKind::Post);
    let (was, is) = labelled("wrong-entry-hanging", post, |_| {});
    assert!(!was.post);
    assert_ne!(is.insulator.as_deref(), Some("a-post"));
    assert!(!is.post, "the hanging string is a post now");
}

/// A string without a maximum load, a suspension assembly of the same five
/// values with one: the string must not be given a rating it never had.
#[test]
#[ignore = "fails: entries are found without their ratings (core), 2026-12-27, not decided"]
fn a_string_is_not_given_a_rating_it_never_had() {
    let suspension = entry("a-suspension", AssemblyKind::Suspension);
    let (was, is) = labelled("wrong-entry-rating", suspension, |_| {});
    assert_eq!(was.max_load, None);
    assert_eq!(is.max_load, None, "a rating the string never had");
    assert_eq!(is.ratings, None);
}
