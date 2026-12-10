// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! (Decision (2026-12-10)) An angle's two legs taken alike within
//! [`LEGS_ALIKE`]: the equal angles whose iy and iz differ in their last
//! digits take a mirrored orientation; every model of today reads (and so
//! solves) the same.

use std::path::{Path, PathBuf};

use ohl_sections::{SectionLibrary, Shape};

use crate::model::{EXACT_LEGS, LEGS_ALIKE, Model, Section};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The example section library and the two invented equal angles of the
/// structure app's tests (`EA-100x10`, `EA-50x5`).
fn library() -> SectionLibrary {
    SectionLibrary::parse(&format!(
        "{}\n[[section]]\nid = \"EA-100x10\"\nname = \"Equal angle 100 × 10 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"100 mm\"\nt = \"10 mm\"\nr = \"12 mm\"\n\
         [[section]]\nid = \"EA-50x5\"\nname = \"Equal angle 50 × 5 (invented)\"\n\
         shape = \"equal_angle\"\nh = \"50 mm\"\nt = \"5 mm\"\nr = \"7 mm\"\n",
        std::fs::read_to_string(root().join("libraries/sections/example-sections.ohlsec")).unwrap()
    ))
    .unwrap()
}

fn exact<T>(on: bool, f: impl FnOnce() -> T) -> T {
    EXACT_LEGS.with(|c| c.set(on));
    let r = f();
    EXACT_LEGS.with(|c| c.set(false));
    r
}

#[test]
fn legs_alike_within_the_tolerance_only() {
    let mut s = Section::elastic("a", 210e9, 1.9e-3, 1.77e-6);
    s.iz = s.iy * (1.0 + 1e-13);
    s.wy = Some(2.46e-5);
    s.wz = Some(2.46e-5 * (1.0 - 1e-13));
    assert!(s.legs_alike());
    assert!(!exact(true, || s.legs_alike()));
    s.iz = s.iy * (1.0 + 2.0 * LEGS_ALIKE);
    assert!(!s.legs_alike());
    // An unequal angle (100 × 75 × 8): its legs differ by percents.
    s.iz = s.iy * 0.48;
    assert!(!s.legs_alike());
    s.iz = s.iy;
    s.wz = None;
    assert!(!s.legs_alike());
}

/// The sections whose legs the rule takes alike now and not before are
/// those alike by their shape only (equal angles, crosses and stars of
/// them, round and regular polygonal sections); every other section is
/// taken as before.
#[test]
fn only_equal_angles_change() {
    let lib = library();
    let mut changed = Vec::new();
    for p in &lib.sections {
        let Ok(s) = Section::from_library(p, &lib) else {
            continue;
        };
        let (now, before) = (s.legs_alike(), exact(true, || s.legs_alike()));
        if now != before {
            assert!(now, "{}: alike before, not now", p.id);
            assert!(
                matches!(
                    p.shape,
                    Shape::EqualAngle { .. }
                        | Shape::CrossAngle { .. }
                        | Shape::StarAngle { .. }
                        | Shape::CircularHollow { .. }
                        | Shape::RoundBar { .. }
                        | Shape::PolygonalHollow { .. }
                ),
                "{}: a {} taken alike now",
                p.id,
                p.shape.as_str()
            );
            changed.push(p.id.clone());
        }
    }
    eprintln!("sections whose legs are alike now, not before: {changed:?}");
    assert!(changed.iter().any(|c| c.starts_with("EA-")), "{changed:?}");
}

/// Every structure and model file of the repository's examples and every
/// model of the structure analysis benchmarks reads to the same model with
/// the rule before and now (so solves the same); the files that are no
/// model alone (an outline, a pole) are said.
#[test]
fn every_model_of_today_reads_the_same() {
    let lib = library();
    let mut files = Vec::new();
    let mut stack = vec![root().join("examples")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if matches!(
                p.extension().and_then(|x| x.to_str()),
                Some("ohls" | "ohlfe")
            ) {
                files.push(p);
            }
        }
    }
    files.sort();
    // (name, text, a structure file): the examples' files, then the
    // structure analysis benchmarks' models.
    let mut models: Vec<(String, String, bool)> = files
        .iter()
        .map(|f| {
            (
                f.display().to_string(),
                std::fs::read_to_string(f).unwrap(),
                f.extension().and_then(|x| x.to_str()) == Some("ohls"),
            )
        })
        .collect();
    let mut benches: Vec<PathBuf> = std::fs::read_dir(root().join("benchmarks/structures-fe"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("toml"))
        .collect();
    benches.sort();
    for b in &benches {
        let t: toml::Table = toml::from_str(&std::fs::read_to_string(b).unwrap()).unwrap();
        for c in t
            .get("case")
            .and_then(|c| c.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(m) = c
                .get("inputs")
                .and_then(|i| i.get("model"))
                .and_then(|m| m.as_str())
            {
                let id = c.get("id").and_then(|i| i.as_str()).unwrap_or("?");
                models.push((format!("{} {id}", b.display()), m.to_owned(), false));
            }
        }
    }
    let mut read = 0;
    for (name, text, structure) in &models {
        let load = || {
            if *structure {
                Model::from_structure_type_with(text, &lib)
            } else {
                Model::parse_with(text, &lib)
            }
        };
        let before = exact(true, load);
        let now = load();
        match (&before, &now) {
            (Ok(a), Ok(b)) => {
                assert_eq!(a, b, "{name}");
                read += 1;
            }
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "{name}");
                eprintln!("{name}: not read alone ({a})");
            }
            _ => panic!("{name}: before {:?}, now {:?}", before.err(), now.err()),
        }
    }
    eprintln!("{read} of {} models read the same", models.len());
    assert!(read >= 3 + 20, "{read} of {}", models.len());
}

/// The same count on a folder of one's own (`OHL_LEGS_ALIKE_DIR`: its
/// `.ohlsec` libraries and its `.ohls`/`.ohlfe` models, the models read
/// with the first library): `cargo test -p ohl-structures-fe -- --ignored
/// legs_alike_on_a_folder --nocapture`.
#[test]
#[ignore = "needs OHL_LEGS_ALIKE_DIR"]
fn legs_alike_on_a_folder() {
    let dir = PathBuf::from(std::env::var("OHL_LEGS_ALIKE_DIR").unwrap());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let ext = |p: &Path| {
        p.extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_owned()
    };
    let libs: Vec<SectionLibrary> = files
        .iter()
        .filter(|p| ext(p) == "ohlsec")
        .map(|p| SectionLibrary::load(p).unwrap())
        .collect();
    for lib in &libs {
        let (mut n, mut changed) = (0, Vec::new());
        for p in &lib.sections {
            let Ok(s) = Section::from_library(p, lib) else {
                continue;
            };
            n += 1;
            if s.legs_alike() != exact(true, || s.legs_alike()) {
                changed.push(format!("{} ({})", p.id, p.shape.as_str()));
            }
        }
        eprintln!(
            "library: {n} sections, alike now and not before: {}",
            changed.len()
        );
        for c in changed {
            eprintln!("  {c}");
        }
    }
    let Some(lib) = libs.first() else { return };
    let (mut same, mut fixed, mut other) = (0, 0, 0);
    for f in files
        .iter()
        .filter(|p| ext(p) == "ohls" || ext(p) == "ohlfe")
    {
        let text = std::fs::read_to_string(f).unwrap();
        let load = || {
            if ext(f) == "ohlfe" {
                Model::parse_with(&text, lib)
            } else {
                Model::from_structure_type_with(&text, lib)
            }
        };
        match (exact(true, load), load()) {
            (Ok(a), Ok(b)) if a == b => same += 1,
            (Err(a), Err(b)) if a == b => same += 1,
            (Err(a), Ok(_)) => {
                fixed += 1;
                eprintln!("{}: read now (before: {a})", f.display());
            }
            _ => {
                other += 1;
                eprintln!("{}: reads otherwise", f.display());
            }
        }
    }
    eprintln!("models: {same} the same, {fixed} read now and not before, {other} otherwise");
    assert_eq!(other, 0);
}
