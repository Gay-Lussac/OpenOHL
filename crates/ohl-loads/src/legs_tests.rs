// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A leg extension per leg (decided 2026-12-13) in the line's checks:
//! [`Analyses::load_for`] reads one model per type, extension and legs
//! chosen, only for the structures choosing them (a line without any reads
//! what [`Analyses::load`] reads); a type whose model is a separate file
//! cannot take them — its level-3 solve, its level-4 notes and its
//! structure check say NOT ON THE SAFE SIDE, never a silent equal-leg model.

use std::path::{Path, PathBuf};

use ohl_structures::StructureLibrary;

use super::*;
use crate::analysis::Analyses;

fn ex() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line")
}

/// The example's structure types copied to a folder of their own, type-02
/// given a set of leg extensions ("0", "+1.5"); `ohlfe`: type-02's model
/// is the separate model file instead of its own members.
fn types(tag: &str, ohlfe: bool) -> (PathBuf, StructureLibrary) {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-loads-legs-{tag}-{}", std::process::id())),
    );
    std::fs::create_dir_all(&dir).unwrap();
    for f in std::fs::read_dir(ex().join("Structures")).unwrap() {
        let f = f.unwrap().path();
        std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let path = dir.join("type-02.ohls");
    let text = std::fs::read_to_string(&path).unwrap();
    let set = "\n[[leg_extension]]\nname = \"0\"\ndz = \"0 m\"\n\n\
               [[leg_extension]]\nname = \"+1.5\"\ndz = \"1.5 m\"\n";
    std::fs::write(&path, format!("{text}{set}")).unwrap();
    let read = StructureLibrary::load_dir(&dir).unwrap();
    if !ohlfe {
        return (dir, read);
    }
    // The model file checked by the core's simple check (no plugin to
    // build for this test).
    let model = dir.join("type-02-model.ohlfe");
    let text = std::fs::read_to_string(&model).unwrap();
    let text = text.replacen("[analysis]\n", "[analysis]\ncapacity = \"simple\"\n", 1);
    std::fs::write(&model, text).unwrap();
    let mut out = StructureLibrary::default();
    for t in read.iter() {
        let mut t = t.clone();
        if t.id == "type-02" {
            t.model = Some("type-02-model.ohlfe".into());
            t.members.clear();
        }
        out.insert(read.path(&t.id).unwrap(), t).unwrap();
    }
    (dir, out)
}

/// The example line, typed and resolved on `types`; T2 (type-02) with
/// leg A 1.5 m longer when `legs`.
fn line(types: &StructureLibrary, legs: bool) -> Line {
    let mut line = Line::load(&ex().join("synthetic-line-typed.ohl.json")).unwrap();
    if legs {
        for s in line.structures.iter_mut().filter(|s| s.id == "T2") {
            s.legs = [("A".to_owned(), "+1.5".to_owned())].into();
        }
    }
    let mut line = line
        .resolve(types, &ohl_structures::InsulatorLibrary::default())
        .unwrap();
    line.creep_stretch.creep_case = Some("everyday".into());
    line
}

fn lowest(m: &ohl_structures_fe::Model) -> f64 {
    m.nodes
        .iter()
        .filter(|n| n.fixed.iter().any(|f| *f))
        .map(|n| n.point[2])
        .fold(f64::INFINITY, f64::min)
}

/// One model more per (type, extension, legs) for the structures choosing
/// legs, read from the type's own file with the chosen leg's support lower;
/// the others' models unchanged; a line without legs chosen reads exactly
/// the models of before.
#[test]
fn load_for_reads_a_model_per_legs_chosen() {
    let (dir, types) = types("own", false);
    let sections = ohl_sections::SectionLibrary::default();
    let plain = Analyses::load(&types, &sections);
    let without = Analyses::load_for(&types, &sections, &line(&types, false));
    assert_eq!(without.model_keys(), plain.model_keys());
    let placed = line(&types, true);
    let with = Analyses::load_for(&types, &sections, &placed);
    assert_eq!(with.model_keys().len(), plain.model_keys().len() + 1);
    let t2 = placed.structures.iter().find(|s| s.id == "T2").unwrap();
    let t = types.get("type-02").unwrap();
    let (m, extended, key) = with.model_of(t, None, &t2.legs).unwrap();
    assert!(!extended);
    assert_ne!(key, ("type-02".to_owned(), None));
    let as_drawn = plain.model("type-02", None).unwrap();
    let m = m.as_ref().unwrap();
    assert_eq!(m.members.len(), as_drawn.members.len());
    // The leg's support 1.5 m lower along its (sloping) leg member: lower
    // by more than 1 m and 1.5 m at most.
    let drop = lowest(as_drawn) - lowest(m);
    assert!(drop > 1.0 && drop <= 1.5 + 1e-9, "{drop}");
    assert!(!with.legs_left_out(t, None, &t2.legs));
    // T4 (same type, no legs chosen): the type's model.
    let none = ohl_structures::LegChoice::new();
    let (_, _, key) = with.model_of(t, None, &none).unwrap();
    assert_eq!(key, ("type-02".to_owned(), None));
    std::fs::remove_dir_all(&dir).ok();
}

/// A type whose model is a separate file has no leg extensions: the
/// structure choosing legs is solved on the model as written and every
/// place that solves it says NOT ON THE SAFE SIDE — what is left out, why
/// it can be unsafe, what makes it safe: its level-3 stiffness (the
/// flexible setup's notes), its structure check.
#[test]
fn legs_on_a_separate_model_file_are_said_not_safe() {
    let (dir, types) = types("ohlfe", true);
    let sections = ohl_sections::SectionLibrary::default();
    let placed = line(&types, true);
    let t = types.get("type-02").unwrap();
    assert!(t.model.is_some() && t.leg_extension("+1.5").is_some());
    let analyses = Analyses::load_for(&types, &sections, &placed);
    let t2 = placed.structures.iter().find(|s| s.id == "T2").unwrap();
    assert!(analyses.legs_left_out(t, None, &t2.legs));
    let says = |n: &str| {
        n.contains("NOT ON THE SAFE SIDE")
            && n.contains("leg A +1.5")
            && n.contains("Left out")
            && n.contains("Why it can be unsafe")
            && n.contains("What makes it safe")
    };
    // Level 3: the structure's stiffness says it.
    let library = ohl_cables::Library::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libraries/cables"),
    )
    .unwrap();
    let budget = ohl_wirefe::default_fe_budget();
    let setup = crate::flexibility::flexible_with(&placed, &library, &types, &analyses, &budget);
    let flexible = |id: &str| {
        setup
            .structures
            .flexible
            .iter()
            .find(|s| s.structure == id)
            .unwrap_or_else(|| panic!("{id}: {:?}", setup.structures.rigid))
    };
    assert!(
        flexible("T2").notes.iter().any(|n| says(n)),
        "{:?}",
        flexible("T2").notes
    );
    // T4: the same type, no legs chosen, nothing said.
    assert!(
        !flexible("T4")
            .notes
            .iter()
            .any(|n| n.contains("legs chosen"))
    );
    // Solved on the model as written: T2's stiffness is that of the line
    // without legs chosen, bit for bit.
    let plain = line(&types, false);
    let a = Analyses::load_for(&types, &sections, &plain);
    let s0 = crate::flexibility::flexible_with(&plain, &library, &types, &a, &budget);
    let t2_stiffness = |s: &crate::flexibility::FlexibleSetup| {
        format!(
            "{:?}",
            s.structures
                .flexible
                .iter()
                .find(|x| x.structure == "T2")
                .map(|x| &x.flexibility)
        )
    };
    assert_eq!(t2_stiffness(&s0), t2_stiffness(&setup));
    // The structure check says it too.
    let mut notes = Vec::new();
    let case = LoadCase::from_weather("everyday");
    let _ = analyses.fe(t, Some(t2), &[], &case, None, &mut notes);
    assert!(notes.iter().any(|n| says(n)), "{notes:?}");
    std::fs::remove_dir_all(&dir).ok();
}
