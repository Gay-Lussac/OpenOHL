// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A check that leaves something out is never a plain pass (2026-12-21):
//! a load that reaches nothing, a file that does not read, a direction
//! without an allowable value, a body without wind, a member without a
//! capacity — each marked NOT ON THE SAFE SIDE with what makes it checked,
//! counted in the structure's status, over every case.

use std::path::{Path, PathBuf};

use super::*;
use crate::capacity::{CaseUsage, StructureUsage, UsageStatus};

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

/// The example's cables, weather and load cases (the first in still air,
/// the second with wind).
fn setup() -> (ohl_cables::Library, Vec<WeatherCase>, LoadCases) {
    let library = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let weather = ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc"))
        .unwrap()
        .cases;
    let cases = LoadCases::load(&ex().join("load-cases.ohllc")).unwrap();
    (library, weather, cases)
}

/// The example's structure types, `change`d.
fn types(change: impl Fn(&mut ohl_structures::StructureType)) -> ohl_structures::StructureLibrary {
    let dir = ex().join("Structures");
    let mut out = ohl_structures::StructureLibrary::default();
    for t in ohl_structures::StructureLibrary::load_dir(&dir)
        .unwrap()
        .iter()
    {
        let mut t = t.clone();
        change(&mut t);
        out.insert(&dir.join(format!("{}.ohls", t.id)), t).unwrap();
    }
    out
}

/// The usage of the example line with `types`, its loads `change`d.
fn usage(
    types: &ohl_structures::StructureLibrary,
    change: impl Fn(&mut Vec<CaseLoads>),
) -> Vec<CaseUsage> {
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json"))
        .unwrap()
        .resolve(types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    let (library, weather, cases) = setup();
    let budget = ohl_wirefe::default_fe_budget();
    let mut loads = structure_loads(&line, &library, &weather, &cases.cases, &budget).unwrap();
    change(&mut loads);
    capacity::usage(&line, types, &library, &weather, &loads)
}

fn of<'a>(u: &'a CaseUsage, id: &str) -> &'a StructureUsage {
    u.structures.iter().find(|s| s.structure == id).unwrap()
}

/// The one note of `s` holding `words`, marked.
fn marked<'a>(s: &'a StructureUsage, words: &str) -> &'a str {
    let n: Vec<&str> = s.left_out().filter(|n| n.contains(words)).collect();
    assert_eq!(n.len(), 1, "{words}: {:?}", s.notes);
    n[0]
}

/// 3 kN across at a point named nowhere, on `id` in every case.
fn at_no_point(loads: &mut [CaseLoads], id: &str) {
    for c in loads {
        let mut l = c.loads.iter().find(|l| l.structure == id).unwrap().clone();
        l.point = "nowhere".into();
        l.factored = [3000.0, 0.0, 0.0];
        c.loads.push(l);
    }
}

/// A load at a point the pole's type (T6) or the model (T2) has no place
/// for is left out of the check: marked, no pass.
#[test]
fn a_load_that_reaches_nothing_is_never_a_pass() {
    let types = types(|t| t.capacity = None);
    let plain = usage(&types, |_| {});
    let lost = usage(&types, |l| {
        at_no_point(l, "T2");
        at_no_point(l, "T6");
    });
    let (a, b) = (of(&plain[0], "T6"), of(&lost[0], "T6"));
    let pole = |s: &StructureUsage| s.pole.as_ref().unwrap().usage;
    assert_eq!(pole(a), pole(b));
    assert!(a.left_out().all(|n| !n.contains("nowhere")));
    assert!(marked(b, "nowhere").starts_with("pole: NOT ON THE SAFE SIDE"));
    assert_eq!(b.status(), UsageStatus::NotSafe);
    assert!(b.not_safe_text().contains("nowhere"));
    let b = of(&lost[0], "T2");
    assert!(marked(b, "nowhere").starts_with("model: NOT ON THE SAFE SIDE"));
    assert_eq!(b.status(), UsageStatus::NotSafe);
}

/// Allowable loads: a direction without a value and a point that is not in
/// the type's load tree are not checked — said with the largest load there;
/// every value given, nothing is.
#[test]
fn a_direction_without_an_allowable_value_is_never_a_pass() {
    let tree = |text: &str| {
        let text = text.to_owned();
        // T5's type has no model and no pole: its allowable loads alone.
        let types = types(move |t| {
            let a: ohl_structures::AttachmentCapacity = toml::from_str(&text).unwrap();
            t.model = None;
            t.pole = None;
            t.capacity = Some(ohl_structures::Capacity {
                attachments: t
                    .points
                    .iter()
                    .map(|p| ohl_structures::AttachmentCapacity {
                        point: Some(p.label.clone()),
                        ..a.clone()
                    })
                    .collect(),
                ..Default::default()
            });
        });
        usage(&types, |_| {})
    };
    let all = "vertical = \"900 kN\"\nuplift = \"900 kN\"\ntransverse = \"900 kN\"\n\
               longitudinal = \"900 kN\"\n";
    let whole = tree(all);
    let s = of(&whole[1], "T5");
    assert!(s.loads.as_ref().unwrap().usage < 1.0);
    assert_eq!(s.loads.as_ref().unwrap().not_safe, 0, "{s:?}");
    assert!(s.left_out().all(|n| !n.contains("allowable loads")));
    // The same without a value across: checked for the others alone.
    let open = tree(&all.replace("transverse = \"900 kN\"\n", ""));
    let s = of(&open[1], "T5");
    let n = marked(s, "allowable loads: no value for transverse at ");
    assert!(n.contains("could be too much"), "{n}");
    assert_eq!(s.loads.as_ref().unwrap().not_safe, 1);
    assert_eq!(s.status(), UsageStatus::NotSafe);
    // A point left out of the tree.
    let lost = {
        let types = types(|t| {
            t.model = None;
            t.pole = None;
            t.capacity = Some(ohl_structures::Capacity {
                attachments: t
                    .points
                    .iter()
                    .skip(1)
                    .map(|p| ohl_structures::AttachmentCapacity {
                        point: Some(p.label.clone()),
                        ..toml::from_str(all).unwrap()
                    })
                    .collect(),
                ..Default::default()
            });
        });
        usage(&types, |_| {})
    };
    let s = of(&lost[1], "T5");
    marked(s, "no value for any direction (not in its load tree) at ");
    assert_eq!(s.status(), UsageStatus::NotSafe);
}

/// A model or a pole's file that does not read drops that check: its
/// allowable spans alone are no pass of the structure.
#[test]
fn a_file_that_does_not_read_is_never_a_pass() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-loads-not-read-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(ex().join("Structures")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let types = ohl_structures::StructureLibrary::load_dir(&dir).unwrap();
    // The pole's file gone since the types were read.
    std::fs::remove_file(dir.join("steel-pole-30m.ohlp")).unwrap();
    let u = usage(&types, |_| {});
    let s = of(&u[0], "T6");
    assert!(s.pole.is_none());
    assert!(marked(s, "pole: NOT ON THE SAFE SIDE: not read").contains("overload"));
    assert_ne!(s.status(), UsageStatus::Pass);
    if s.governing().is_some() {
        assert_eq!(s.status(), UsageStatus::NotSafe);
    }
}

/// The example tower's own sections have no profile: no wind blows on its
/// body, said in the case with wind alone.
#[test]
fn a_body_without_profiles_has_no_wind_said() {
    let u = usage(&types(|_| {}), |_| {});
    let n = marked(of(&u[1], "T2"), "no wind on its body, every member being");
    assert!(n.contains("give their sections from the library"), "{n}");
    assert!(
        of(&u[0], "T2")
            .left_out()
            .all(|n| !n.contains("no wind on"))
    );
}

/// Members no capacity is known for (no yield strength, no allowable
/// force) are counted: before, they were passed over.
#[test]
fn members_without_a_capacity_are_counted() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-loads-no-capacity-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(ex().join("Structures")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let path = dir.join("type-02.ohls");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("yield = \"355 MPa\"\n"));
    std::fs::write(&path, text.replace("yield = \"355 MPa\"\n", "")).unwrap();
    let types = ohl_structures::StructureLibrary::load_dir(&dir).unwrap();
    let u = usage(&types, |_| {});
    let s = of(&u[0], "T2");
    let n = marked(s, "not checked, no capacity known for them");
    assert!(n.contains("yield strength"), "{n}");
    assert!(s.fe.as_ref().is_none_or(|f| f.not_safe > 0));
    assert_ne!(s.status(), UsageStatus::Pass);
}

/// Over the cases a structure is what its worst case is, not what its
/// governing case is: 80 % whole in one case and 60 % with a member not
/// all checked in another is no pass.
#[test]
fn a_mark_in_a_case_using_less_counts() {
    let case = |name: &str, usage: f64, not_safe: usize| CaseUsage {
        case: name.into(),
        structures: vec![StructureUsage {
            structure: "T1".into(),
            structure_type: Some("t".into()),
            line_angle_deg: 0.0,
            wind_span: 300.0,
            weight_span: None,
            spans: None,
            loads: None,
            fe: Some(capacity::Check {
                method: capacity::Method::Fe,
                usage,
                governs: "member a".into(),
                incomplete: false,
                approximate: false,
                not_safe,
            }),
            pole: None,
            notes: Vec::new(),
            noted: 0,
            unknown_cases: Vec::new(),
            missing: Vec::new(),
            under: None,
        }],
    };
    let cases = [case("wind", 0.8, 0), case("ice", 0.6, 3)];
    let (at, s) = capacity::governing(&cases)[0];
    assert_eq!((at, s.status()), ("wind", UsageStatus::Pass));
    let over = capacity::over_the_cases(&cases);
    assert_eq!(over["T1"].status, UsageStatus::NotSafe);
    assert_eq!(over["T1"].cases, ["ice"]);
    // Over in one: over, whatever the others.
    let cases = [case("wind", 1.8, 0), case("ice", 0.6, 3)];
    assert_eq!(
        capacity::over_the_cases(&cases)["T1"].status,
        UsageStatus::Over
    );
}

/// A note that says only NOT CHECKED or NOT ALL CHECKED (a plugin's word on
/// its method) counts as one that says NOT ON THE SAFE SIDE: before
/// 2026-12-26 it stood in the notes and the structure passed plainly.
#[test]
fn a_bare_not_checked_counts() {
    let method = "model: member capacities: an invented method";
    assert!(!capacity::marks(method));
    for own in ["buckling NOT CHECKED", "NOT ALL CHECKED: angles alone"] {
        assert!(capacity::marks(&format!("{method}, {own}")), "{own}");
    }
    assert!(capacity::marks(
        "model: NOT ON THE SAFE SIDE: a load left out"
    ));
    assert!(!capacity::marks("model: not checked by OpenOHL"));
}
