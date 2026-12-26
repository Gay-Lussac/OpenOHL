// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure types of routes with library sets of their own
//! ([`crate::route_types`]): every reader of a type in the structure loads
//! takes the version of the structure's route. The example line, its types'
//! other version INVENTED.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
use ohl_line::solve::flexible::CalculationLevel;
use ohl_structures::StructureLibrary;

use super::*;
use crate::capacity::{CaseUsage, StructureUsage};
use crate::parameter_sets::{keep_worst, load_variants};
use crate::route_types::{of_several_types, other_versions, reading_types};

/// The model's lattice type, and a release's version of it as a route's
/// library set holds it.
const MODEL: &str = "type-02";
const WEAK: &str = "type-02__weaker1";

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

/// The example's types with the file `file` of the lattice type written as
/// `as_id` by `change` (its own id: in place of the model's).
fn types_with(name: &str, as_id: &str, change: impl Fn(String) -> String) -> StructureLibrary {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-route-types-{name}-{}", std::process::id())),
    );
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(ex().join("Structures")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let text = std::fs::read_to_string(dir.join("type-02.ohls")).unwrap();
    let text = change(text).replace("id = \"type-02\"", &format!("id = \"{as_id}\""));
    std::fs::write(dir.join(format!("{as_id}.ohls")), text).unwrap();
    StructureLibrary::load_dir(&dir).unwrap()
}

/// The weaker version: a softer steel, thinner legs, half the allowable loads.
fn weaker(text: String) -> String {
    for part in ["yield = \"355 MPa\"", "area = \"1500 mm2\"", "\"10 kN\""] {
        assert!(text.contains(part), "{part}");
    }
    text.replace("yield = \"355 MPa\"", "yield = \"180 MPa\"")
        .replace("area = \"1500 mm2\"", "area = \"900 mm2\"")
        .replace("\"5 kN\"", "\"2.5 kN\"")
        .replace("\"10 kN\"", "\"5 kN\"")
}

/// The library set of `routes`, its lattice type `WEAK`.
fn set(routes: &[&str]) -> RouteLibrary {
    RouteLibrary {
        routes: routes.iter().map(|r| (*r).to_owned()).collect(),
        entries: [("structures".into(), [(MODEL.into(), WEAK.into())].into())].into(),
        words: String::new(),
    }
}

/// The example line resolved, `T2` on `t2` and `T4` on `t4`, with `libs`.
fn line(types: &StructureLibrary, t2: &[&str], t4: &[&str], libs: RouteLibraries) -> Line {
    let mut l = Line::load(&ex().join("synthetic-line-typed.ohl.json")).unwrap();
    for (id, on) in [("T2", t2), ("T4", t4)] {
        let s = l.structures.iter_mut().find(|s| s.id == id).unwrap();
        s.routes = on.iter().map(|r| (*r).to_owned()).collect();
    }
    l.creep_stretch.creep_case = Some("everyday".into());
    l.route_libraries = Arc::new(libs);
    (l.resolve(types, &ohl_structures::InsulatorLibrary::default())).unwrap()
}

/// Its structure loads and their usage at `level`, as the programs compute
/// them: the line as given, then under each other set, the larger kept.
fn computed(
    line: &Line,
    types: &StructureLibrary,
    level: CalculationLevel,
) -> (Vec<CaseLoads>, Vec<CaseUsage>) {
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let weather =
        (ohl_weather::WeatherCases::load(&ex().join("weather-cases.ohlwc")).unwrap()).cases;
    let cases = LoadCases::load(&ex().join("load-cases.ohllc"))
        .unwrap()
        .cases;
    let known: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    let sections = ohl_sections::SectionLibrary::default();
    let budget = ohl_wirefe::default_fe_budget();
    let one = |l: &Line| {
        let setup = level.flexible().then(|| {
            prepare_structure_loads_at(
                l, &library, types, &sections, &weather, &cases, level, &budget, None, None,
            )
        });
        let mut loads: Vec<CaseLoads> = structure_loads_at(
            l,
            &library,
            &weather,
            &cases,
            &known,
            &budget,
            setup.as_ref(),
        )
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
        add_structure_loads(&mut loads, l, types, &sections, &weather);
        let usage = capacity::usage(l, types, &library, &weather, &loads);
        (loads, usage)
    };
    let (mut loads, mut usage) = one(line);
    for (words, variant, at) in load_variants(line) {
        let (theirs, their_usage) = one(&variant);
        keep_worst(&mut loads, &mut usage, &theirs, their_usage, &at, &words);
    }
    (loads, usage)
}

/// `text` without how long its line solves took.
fn untimed(text: &str) -> String {
    let mut out = text.to_owned();
    for (from, to) in [("line solves (", ")"), ("elapsed: ", ",")] {
        let mut parts = out.split(from);
        let first = parts.next().unwrap_or_default().to_owned();
        out = parts.fold(first, |o, p| o + from + &p[p.find(to).unwrap_or(0)..]);
    }
    out
}

/// Structure `id` in each case.
fn of<'a>(usage: &'a [CaseUsage], id: &str) -> Vec<&'a StructureUsage> {
    (usage.iter())
        .flat_map(|c| c.structures.iter().filter(|s| s.structure == id))
        .collect()
}

/// The largest usage of `id` by each check: its allowable loads, its model.
fn largest(usage: &[CaseUsage], id: &str) -> [f64; 2] {
    let of = of(usage, id);
    let most = |f: &dyn Fn(&StructureUsage) -> Option<f64>| {
        of.iter().filter_map(|s| f(s)).fold(0.0, f64::max)
    };
    [
        most(&|s| s.loads.as_ref().map(|c| c.usage)),
        most(&|s| s.fe.as_ref().map(|c| c.usage)),
    ]
}

/// A line whose routes hold no structure type of their own is read as it is:
/// the line itself, not a copy.
#[test]
fn without_own_types_the_line_itself() {
    let types = types_with("none", WEAK, weaker);
    let wires = RouteLibraries {
        sets: vec![RouteLibrary {
            routes: vec!["branch".into()],
            entries: [("cables".into(), [("a".into(), "a__1".into())].into())].into(),
            words: String::new(),
        }],
        ..RouteLibraries::default()
    };
    for libs in [RouteLibraries::default(), wires] {
        let l = line(&types, &["main"], &["main", "branch"], libs);
        assert!(matches!(reading_types(&l), Cow::Borrowed(_)));
        assert!(of_several_types(&l).is_empty());
        assert!(other_versions(&l, "T4").is_empty());
    }
    // A set nobody takes: nothing to rename.
    let l = line(
        &types,
        &["main"],
        &["main"],
        RouteLibraries {
            sets: vec![set(&[])],
            ..RouteLibraries::default()
        },
    );
    assert!(matches!(reading_types(&l), Cow::Borrowed(_)));
}

/// One set on every route is the line read alone with the release's file in
/// place of the model's: loads and usage bit for bit, at calculation levels 2,
/// 3 and 4; the structures' stiffness and their part of a reference state's
/// fingerprint too.
#[test]
fn one_set_on_every_route_is_the_release_alone() {
    let types = types_with("every", WEAK, weaker);
    let release = types_with("alone", MODEL, weaker);
    let on: &[&str] = &["main"];
    let every = line(
        &types,
        on,
        on,
        RouteLibraries {
            sets: vec![set(&[])],
            own: 1,
            ..RouteLibraries::default()
        },
    );
    let alone = line(&release, on, on, RouteLibraries::default());
    let model = line(&types, on, on, RouteLibraries::default());
    let text =
        |x: &(Vec<CaseLoads>, Vec<CaseUsage>)| untimed(&format!("{x:?}").replace(WEAK, MODEL));
    for level in [
        CalculationLevel::Rigid,
        CalculationLevel::Linear,
        CalculationLevel::Full,
    ] {
        let (a, b) = (
            computed(&every, &types, level),
            computed(&alone, &release, level),
        );
        assert_eq!(text(&a), text(&b), "{level:?}");
        // (And another than the model's.)
        assert_ne!(
            text(&a),
            text(&computed(&model, &types, level)),
            "{level:?}"
        );
        assert!(
            (of(&a.1, "T2").iter()).all(|s| s.structure_type.as_deref() == Some(WEAK)),
            "the version read is named"
        );
    }
    let sections = ohl_sections::SectionLibrary::default();
    let part = |l: &Line, t: &StructureLibrary| {
        crate::reference::StructuresPart::default().of(l, t, &sections)
    };
    // (The id is a part of it.)
    let mut named = model.clone();
    for s in &mut named.structures {
        if s.structure_type.as_deref() == Some(MODEL) {
            s.structure_type = Some(WEAK.into());
        }
    }
    assert_eq!(part(&every, &types), part(&named, &types));
    assert_ne!(part(&every, &types), part(&model, &types));
}

/// A weaker version on one route: the structure there is checked with it, the
/// one on the other route as before.
#[test]
fn a_weaker_type_on_one_route_is_found() {
    let types = types_with("one", WEAK, weaker);
    let libs = RouteLibraries {
        sets: vec![set(&["branch"])],
        ..RouteLibraries::default()
    };
    let l = line(&types, &["main"], &["branch"], libs);
    let read = reading_types(&l);
    let of_type = |id: &str| read.structure(id).unwrap().structure_type.clone();
    assert_eq!(of_type("T2").as_deref(), Some(MODEL));
    assert_eq!(of_type("T4").as_deref(), Some(WEAK));
    // (Read again: the same.)
    assert_eq!(*reading_types(&read), *read);

    let before = line(&types, &["main"], &["branch"], RouteLibraries::default());
    let rigid = CalculationLevel::Rigid;
    let (own, model) = (
        computed(&l, &types, rigid).1,
        computed(&before, &types, rigid).1,
    );
    let (t4, was) = (largest(&own, "T4"), largest(&model, "T4"));
    assert!(
        (t4[0] - 2.0 * was[0]).abs() < 1e-9 * t4[0],
        "{t4:?} {was:?}"
    );
    assert!(t4[1] > 1.3 * was[1], "{t4:?} {was:?}");
    let checks = |u: &[CaseUsage]| {
        (of(u, "T2").into_iter())
            .map(|s| format!("{:?} {:?} {:?}", s.spans, s.loads, s.fe))
            .collect::<Vec<_>>()
    };
    assert_eq!(checks(&own), checks(&model));
}

/// A structure on routes of both versions is checked with each, whichever of
/// them is the model's: the larger usage kept, its route named.
#[test]
fn both_versions_of_a_shared_structure_the_larger_kept() {
    let weak = types_with("shared-weak", WEAK, weaker);
    // The other way round: the model's file the weaker, the release as it was.
    let text = std::fs::read_to_string(ex().join("Structures/type-02.ohls")).unwrap();
    let strong = types_with("shared-strong", WEAK, |t| t);
    let mut swapped = StructureLibrary::default();
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-route-types-swapped-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("type-02.ohls");
    let text = weaker(text);
    std::fs::write(&file, &text).unwrap();
    for t in strong.iter() {
        if t.id != MODEL {
            let _ = swapped.insert(strong.path(&t.id).unwrap(), t.clone());
        }
    }
    let model = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(&file, &text)
        .unwrap();
    let _ = swapped.insert(&file, model);

    let both: &[&str] = &["main", "branch"];
    let mut kept = Vec::new();
    for (types, weaker_is) in [(&weak, "branch"), (&swapped, "main")] {
        let libs = RouteLibraries {
            sets: vec![set(&["branch"])],
            ..RouteLibraries::default()
        };
        let l = line(types, &["main"], both, libs);
        assert_eq!(of_several_types(&l).len(), 1, "T4 alone");
        // As drawn: the release's; preferring the model's set: the model's.
        let named = |l: &Line| {
            (reading_types(l)
                .structure("T4")
                .unwrap()
                .structure_type
                .clone())
            .unwrap()
        };
        assert_eq!(named(&l), WEAK);
        let variants = load_variants(&l);
        assert!(
            (variants.iter()).any(|(_, v, at)| at.contains("T4") && named(v) == MODEL),
            "the model's version under its routes' set"
        );
        for (_, v, _) in &variants {
            assert_eq!(
                reading_types(v).structure("T2").unwrap().structure_type,
                Some(MODEL.into())
            );
        }
        // By itself, for loads at hand.
        let others = other_versions(&l, "T4");
        assert_eq!(others.len(), 1);
        assert_eq!(named(&others[0].1), MODEL);

        let usage = computed(&l, types, CalculationLevel::Rigid).1;
        kept.push(largest(&usage, "T4"));
        // Each case's larger usage is of the weaker version, and says whose.
        let want = if weaker_is == "branch" { WEAK } else { MODEL };
        for s in of(&usage, "T4") {
            assert_eq!(s.structure_type.as_deref(), Some(want), "{:?}", s.notes);
            assert!(
                (s.notes.iter()).any(|n| n.contains("Parameters per route: ")
                    && (weaker_is == "branch") == n.contains("not larger")),
                "{:?}",
                s.notes
            );
        }
    }
    // The same two versions, the same result.
    for (a, b) in kept[0].iter().zip(kept[1]) {
        assert!((a - b).abs() < 1e-9 * b && b > 0.0, "{kept:?}");
    }
}

/// A version that gives nothing to check with does not pass by the other's
/// usage: said, with what makes it safe.
#[test]
fn a_version_without_capacity_is_said() {
    let types = types_with("bare", WEAK, |t| {
        // Its points and strings only.
        (t.split("# Capacity (invented").next().unwrap())
            .replace("node = \"A1\"", "point = [\"6 m\", \"0 m\", \"30 m\"]")
            .replace("node = \"A2\"", "point = [\"-6 m\", \"0 m\", \"30 m\"]")
    });
    assert!(types.get(WEAK).unwrap().capacity.is_none());
    let libs = RouteLibraries {
        sets: vec![set(&["branch"])],
        ..RouteLibraries::default()
    };
    let l = line(&types, &["main"], &["main", "branch"], libs);
    let usage = computed(&l, &types, CalculationLevel::Rigid).1;
    for s in of(&usage, "T4") {
        assert_eq!(s.structure_type.as_deref(), Some(MODEL));
        let said: BTreeMap<bool, usize> = (s.notes.iter()).fold(BTreeMap::new(), |mut m, n| {
            *m.entry(n.contains("NOT ON THE SAFE SIDE") && n.contains(WEAK))
                .or_default() += 1;
            m
        });
        assert_eq!(said.get(&true), Some(&1), "{:?}", s.notes);
        assert!(s.not_safe() > 0);
    }
}

/// Levels 3 and 4: that a check of the wires takes one version's stiffness is
/// said, and only where a structure is of several.
#[test]
fn one_versions_stiffness_is_said() {
    let types = types_with("stiffness", WEAK, weaker);
    let library = ohl_cables::Library::load(&ex().join("../../libraries/cables")).unwrap();
    let setup = |t4: &[&str]| {
        let libs = RouteLibraries {
            sets: vec![set(&["branch"])],
            ..RouteLibraries::default()
        };
        let l = line(&types, &["main"], t4, libs);
        let s = flexible_structures(
            &l,
            &library,
            &types,
            &ohl_sections::SectionLibrary::default(),
            &ohl_wirefe::default_fe_budget(),
        );
        (s.structures.notes.iter())
            .filter(|n| n.contains("give way as one version only (T4)"))
            .count()
    };
    assert_eq!(setup(&["main", "branch"]), 1);
    assert_eq!(setup(&["branch"]), 0);
}
