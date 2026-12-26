// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The foundation and the ground of a placed structure (decided 2026-12-23;
//! line file version 31): links kept with the structure, written only by a
//! line that has one, and read by no wire, structure or clearance
//! calculation — set, changed or taken away, nothing is solved again and
//! the line's fingerprint stays. Every name and number here is INVENTED
//! (the synthetic example line).

use ohl_line::diff::{Differences, sections_to_solve_again, sections_to_solve_again_local};
use ohl_line::index::{Item, LineIndex, Of};
use ohl_line::reference::line_fingerprint;
use ohl_line::{GroundConfirmed, LINE_FILE_VERSION, Line, StructureFoundation};

fn line() -> Line {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/synthetic-line/synthetic-line.ohl.json"
    ))
    .unwrap();
    Line::from_json(&text).unwrap()
}

fn link(foundation: &str, ground: &str) -> StructureFoundation {
    StructureFoundation {
        foundation_type: Some(foundation.into()),
        ground: Some(ground.into()),
        confirmed: None,
    }
}

/// `line` with the link of structure `k`.
fn with(line: &Line, k: usize, f: Option<StructureFoundation>) -> Line {
    let mut l = line.clone();
    l.structures[k].foundation = f.map(Box::new);
    l
}

/// The line with no link, one, another one, one confirmed.
fn steps() -> Vec<Line> {
    let plain = line();
    let mut confirmed = link("pad-3.4", "BH-4");
    confirmed.confirmed = Some(GroundConfirmed {
        ground: "BH-4".into(),
        at: plain.structures[2].position,
    });
    vec![
        with(&plain, 2, Some(link("pad-2.8", "BH-3"))),
        with(&plain, 2, Some(link("pad-3.4", "BH-4"))),
        with(&plain, 2, Some(confirmed)),
        plain,
    ]
}

/// The line file version of the links (2026-12-23).
const LINKS_VERSION: u32 = 31;

/// The version `line` is written at.
fn written(line: &Line) -> u64 {
    let v: serde_json::Value = serde_json::from_str(&line.to_json()).unwrap();
    v["version"].as_u64().unwrap()
}

#[test]
fn a_line_without_links_is_written_as_before() {
    let plain = line();
    let text = plain.to_json();
    assert!(!text.contains("\"foundation\""));
    assert!(written(&plain) < u64::from(LINKS_VERSION));
    // A link taken away again, and one that says nothing: the same bytes.
    let linked = with(&plain, 2, Some(link("pad-2.8", "BH-3")));
    assert_eq!(with(&linked, 2, None).to_json(), text);
    let empty = with(&plain, 2, Some(StructureFoundation::default()));
    assert_eq!(empty.to_json(), text);
}

#[test]
fn a_link_is_written_at_its_version_and_read_back() {
    for l in &steps()[..3] {
        assert_eq!(written(l), u64::from(LINKS_VERSION));
        assert_eq!(Line::from_json(&l.to_json()).unwrap(), *l);
    }
    // Each part alone.
    for f in [
        StructureFoundation {
            foundation_type: Some("pad-2.8".into()),
            ..Default::default()
        },
        StructureFoundation {
            ground: Some("BH-3".into()),
            ..Default::default()
        },
    ] {
        let l = with(&line(), 0, Some(f));
        assert_eq!(Line::from_json(&l.to_json()).unwrap(), l);
    }
}

/// `line()` as JSON with `foundation` written into its first structure.
fn read_with(foundation: serde_json::Value) -> Result<Line, String> {
    let mut v: serde_json::Value = serde_json::from_str(&line().to_json()).unwrap();
    v["version"] = LINE_FILE_VERSION.into();
    v["structures"][0]["foundation"] = foundation;
    Line::from_json(&v.to_string()).map_err(|e| e.to_string())
}

#[test]
fn what_a_file_may_say() {
    use serde_json::json;
    // Nothing said: no link.
    for nothing in [json!({}), json!(null)] {
        assert_eq!(read_with(nothing).unwrap(), line());
    }
    // The names the format has.
    let l = read_with(json!({"type": "pad-2.8", "ground": "BH-3",
        "confirmed": {"ground": "BH-3", "at": [1.0, 2.0, 3.0]}}))
    .unwrap();
    let f = l.structures[0].foundation.as_deref().unwrap();
    assert_eq!(f.foundation_type.as_deref(), Some("pad-2.8"));
    assert_eq!(f.confirmed_at(), Some([1.0, 2.0, 3.0]));
    // Half a confirmation (two versions merged) confirms nothing.
    for half in [json!({"ground": "BH-3"}), json!({"at": [1.0, 2.0, 3.0]})] {
        let l = read_with(json!({"ground": "BH-3", "confirmed": half})).unwrap();
        let f = l.structures[0].foundation.as_deref().unwrap();
        assert_eq!((f.ground.as_deref(), &f.confirmed), (Some("BH-3"), &None));
    }
    // Refused: empty ids and unknown keys.
    for (wrong, says) in [
        (json!({"type": " "}), "the type is empty"),
        (json!({"ground": ""}), "the ground is empty"),
        (json!({"feet": 4}), "feet"),
    ] {
        let e = read_with(wrong).unwrap_err();
        assert!(e.contains(says), "{e}");
    }
    let mut l = steps().remove(2);
    let f = l.structures[2].foundation.as_mut().unwrap();
    f.confirmed.as_mut().unwrap().at[0] = f64::NAN;
    assert!(l.validate().is_err());
}

#[test]
fn a_confirmation_holds_for_its_ground_only() {
    let l = steps().remove(2);
    let mut f = l.structures[2].foundation.as_deref().unwrap().clone();
    assert_eq!(f.confirmed_at(), Some(l.structures[2].position));
    f.ground = Some("BH-3".into());
    assert_eq!(f.confirmed_at(), None);
    f.ground = None;
    assert_eq!(f.confirmed_at(), None);
}

#[test]
fn a_link_solves_nothing_again() {
    let steps = steps();
    for a in &steps {
        for b in &steps {
            let d = Differences::between_with(a, b, &Default::default());
            assert_eq!(d, Differences::default());
            assert!(sections_to_solve_again(a, b).is_empty());
            let id = &a.structures[2].id;
            let before = [(
                Of::Structure,
                id.clone(),
                Some(Item::Structure(Box::new(a.structures[2].clone()))),
            )];
            let index = LineIndex::of(b);
            assert!(sections_to_solve_again_local(&before, b, &index, None).is_empty());
            assert_eq!(line_fingerprint(a), line_fingerprint(b));
        }
    }
}

/// Every structure given a link: the same wires, none solved again.
#[test]
fn the_wires_stay_as_solved() {
    use ohl_line::incremental::SolvedLine;
    let library = ohl_cables::Library::load(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../libraries/cables"
    )))
    .unwrap();
    let case =
        ohl_weather::WeatherCase::still("15 °C", ohl_core::units::Temperature::from_celsius(15.0));
    let plain = line();
    let mut linked = plain.clone();
    for s in &mut linked.structures {
        s.foundation = Some(Box::new(link("pad-2.8", "BH-3")));
    }
    let mut solved = SolvedLine::solve(&plain, &library, &case);
    let (shapes, jumpers) = (solved.shapes(&plain), solved.jumper_shapes(&plain));
    let u = solved.update(&linked, &library, &[]);
    assert_eq!((u.solved, u.dropped, u.jumpers), (0, 0, 0));
    assert_eq!(solved.shapes(&linked), shapes);
    assert_eq!(solved.jumper_shapes(&linked), jumpers);
    let anew = SolvedLine::solve(&linked, &library, &case);
    assert_eq!(anew.shapes(&linked), shapes);
    assert_eq!(anew.jumper_shapes(&linked), jumpers);
}

/// A link changed with something that is solved hides nothing of it.
#[test]
fn a_move_beside_a_link_is_still_seen() {
    let old = line();
    let mut new = with(&old, 2, Some(link("pad-2.8", "BH-3")));
    new.structures[2].height_adjust += 0.5;
    let id = new.structures[2].id.clone();
    let d = Differences::between_with(&old, &new, &Default::default());
    assert!(d.structures.contains(&id) && !d.sections.is_empty());
    let before = [(
        Of::Structure,
        id,
        Some(Item::Structure(Box::new(old.structures[2].clone()))),
    )];
    let index = LineIndex::of(&new);
    let again = sections_to_solve_again(&old, &new);
    assert_eq!(
        sections_to_solve_again_local(&before, &new, &index, None),
        again
    );
    assert_ne!(line_fingerprint(&old), line_fingerprint(&new));
}

/// Where the structure stood when its ground was confirmed goes with the
/// coordinates: converted to another system, it is confirmed as before.
#[test]
fn a_confirmation_moves_with_the_coordinates() {
    let mut l = steps().remove(2);
    let far = l.structures[4].position;
    l.structures[4].foundation = Some(Box::new(StructureFoundation {
        ground: Some("BH-5".into()),
        confirmed: Some(GroundConfirmed {
            ground: "BH-5".into(),
            at: [far[0] + 40.0, far[1], far[2]],
        }),
        ..Default::default()
    }));
    let plain = {
        let mut p = l.clone();
        for s in &mut p.structures {
            s.foundation = None;
        }
        p
    };
    let shift = |points: &mut [[f64; 3]]| {
        for p in points {
            *p = [p[0] + 1000.0, p[1] - 500.0, p[2] + 2.0];
        }
        Ok(())
    };
    let (mut a, mut b) = (l.clone(), plain);
    a.transform_coordinates(shift).unwrap();
    b.transform_coordinates(shift).unwrap();
    for (s, was) in a.structures.iter().zip(&l.structures) {
        if let Some(f) = &s.foundation {
            let [x, y, z] = was.foundation.as_ref().unwrap().confirmed_at().unwrap();
            assert_eq!(f.confirmed_at(), Some([x + 1000.0, y - 500.0, z + 2.0]));
        }
    }
    // The rest as without links.
    for s in &mut a.structures {
        s.foundation = None;
    }
    assert_eq!(a, b);
}
