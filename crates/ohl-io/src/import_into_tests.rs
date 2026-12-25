// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use super::*;

fn example() -> Line {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap()
}

fn imported(line: Line) -> ImportedProject {
    ImportedProject {
        line,
        libraries: Vec::new(),
        notes: Vec::new(),
    }
}

/// Add mode, nothing chosen.
fn add() -> ImportOptions {
    ImportOptions {
        mode: ImportMode::Add,
        ..Default::default()
    }
}

/// The same line imported again: everything the same, nothing twice,
/// the line unchanged.
#[test]
fn the_same_line_changes_nothing() {
    let line = example();
    let p = plan(&line, &[], &imported(line.clone()), &add()).unwrap();
    assert!(p.duplicates.is_empty(), "{:?}", p.duplicates);
    assert!(p.added.is_empty(), "{:?}", p.added);
    assert_eq!(p.identical["structure"], line.structures.len());
    assert_eq!(p.line, line);
}

/// A structure of another id 0.3 m away is the same structure: kept
/// once, as the project's (its sets the same: nothing to choose); the
/// import's sections then refer to it and are the project's.
#[test]
fn a_structure_at_the_same_place_is_found() {
    let line = example();
    let id = line.structures[1].id.clone();
    let mut other = line.clone();
    let mut ses = Scratch::new(&other).unwrap();
    let mut sink = plan(&line, &[], &imported(line.clone()), &add()).unwrap();
    ses.rename(Kind::Structure, "structure", &id, "X2", &mut sink)
        .unwrap();
    other = ses.line().clone();
    drop(ses);
    let s = other.structures.iter_mut().find(|s| s.id == "X2").unwrap();
    s.position[0] += 0.3;
    let p = plan(&line, &[], &imported(other.clone()), &add()).unwrap();
    assert!(p.duplicates.is_empty(), "{:?}", p.duplicates);
    assert_eq!(p.shared.len(), 1);
    let t = &p.shared[0];
    assert_eq!(
        (t.existing.as_str(), t.imported.as_str()),
        (id.as_str(), "X2")
    );
    assert!((t.distance - 0.3).abs() < 1e-9);
    assert!(t.sets.iter().all(|s| s.state == SetState::Same));
    assert_eq!(p.line, line);
}

/// The same id further away than the tolerance: another structure,
/// kept apart as "id-2" (a note gives the distance); its sections,
/// over it, are of ids the project gives to sections elsewhere: kept
/// apart too, naming the new id.
#[test]
fn the_same_id_far_away_is_another_structure() {
    let line = example();
    let id = line.structures[1].id.clone();
    let mut other = line.clone();
    other.structures[1].position[0] += 50.0;
    let p = plan(&line, &[], &imported(other), &add()).unwrap();
    assert!(p.shared.iter().all(|t| t.existing != id));
    assert!(
        p.duplicates.iter().all(|d| d.kind != "structure"),
        "{:?}",
        p.duplicates
    );
    let new = format!("{id}-2");
    assert!(p.line.structures.iter().any(|s| s.id == new));
    assert!(p.renamed.contains(&("structure", id.clone(), new.clone())));
    assert!(
        p.notes.iter().any(|n| n.contains("50.0 m")),
        "{:?}",
        p.notes
    );
    assert!(
        p.line
            .sections
            .iter()
            .any(|s| s.id.ends_with("-2") && s.points.iter().any(|q| q.structure == new))
    );
    // The branch's section, not over it, is the same.
    assert_eq!(p.line.sections.len(), line.sections.len() + 2);
}

/// The example line split at its junction tower T3: the project, the
/// main route with T3 as a stub (its sets 1 and 11, not the branch's
/// set 2); the import, the branch with T3 in full, turned half round
/// (its strings turned with it: the same in the world), its section
/// of an id the project gives to another ("S1"), its jumper from set 2
/// to set 1.
fn junction() -> (Line, Line) {
    let full = example();
    let mut ours = full.clone();
    ours.routes.retain(|r| r.id == "main");
    ours.alignments.retain(|a| a.route == "main");
    let main: Vec<String> = ours.alignments[0].points.clone();
    ours.alignment_points.retain(|p| main.contains(&p.id));
    ours.structures
        .retain(|s| !["T6", "T7"].contains(&s.id.as_str()));
    ours.sections.retain(|s| s.id != "S3");
    ours.jumpers.clear();
    let t3 = ours.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    t3.wires.retain(|w| w.set != Some(2));
    t3.strings.retain(|s| s.wire != "W2");
    t3.points.retain(|p| p.label != "A2");
    let mut theirs = full;
    theirs.routes.retain(|r| r.id == "branch");
    theirs.alignments.retain(|a| a.route == "branch");
    let branch: Vec<String> = theirs.alignments[0].points.clone();
    theirs.alignment_points.retain(|p| branch.contains(&p.id));
    theirs
        .structures
        .retain(|s| ["T3", "T6", "T7"].contains(&s.id.as_str()));
    theirs.sections.retain(|s| s.id == "S3");
    theirs.sections[0].id = "S1".into();
    let t3 = theirs.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    t3.orientation_deg += 180.0;
    for s in &mut t3.strings {
        s.direction_deg = (s.direction_deg + 180.0).rem_euclid(360.0);
    }
    ours.validate().unwrap();
    theirs.validate().unwrap();
    (ours, theirs)
}

/// The line placed and solved in still air (the example's cables).
fn solves(line: &Line) {
    let line = line
        .resolve(&Default::default(), &Default::default())
        .unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lib = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
    let case =
        ohl_weather::WeatherCase::still("15C", ohl_core::units::Temperature::from_celsius(15.0));
    for r in ohl_line::solve::solve_line(&line, &lib, &case) {
        r.unwrap();
    }
}

/// The junction tower in both: kept once as the project's (its
/// orientation), sets 1 and 11 the same, the branch's set 2 only in
/// the import and added by default — its wire point, string and
/// structure point as the tower's own, the string's direction turned
/// into the project's axes, the wire point where the import has it.
/// The branch's section, of an id the project gives to another, comes
/// in apart (S1-2) on the added set; the line checks and solves. Left
/// out, the set goes with the section and the jumper at it.
#[test]
fn a_set_only_in_the_import_is_added() {
    let (ours, theirs) = junction();
    let p = plan(&ours, &[], &imported(theirs.clone()), &add()).unwrap();
    assert!(p.duplicates.is_empty(), "{:?}", p.duplicates);
    assert_eq!(p.shared.len(), 1, "{:?}", p.shared);
    let t = &p.shared[0];
    assert_eq!(t.existing, "T3");
    let state = |n: u32| t.sets.iter().find(|s| s.set == n).unwrap();
    assert_eq!(state(1).state, SetState::Same);
    assert_eq!(state(11).state, SetState::Same);
    assert_eq!(state(2).state, SetState::OnlyImported);
    assert_eq!(state(2).choice, Some(SetChoice::Add));
    assert_eq!(state(2).key, "tower:T3:set:2");
    let t3 = p.line.structure("T3").unwrap();
    let o = ours.structure("T3").unwrap().orientation_deg;
    assert_eq!(t3.orientation_deg, o);
    let w = t3.wire_at_set(2).unwrap();
    let s = t3.strings.iter().find(|s| s.wire == w.label).unwrap();
    assert!(
        (s.direction_deg - 274.76).abs() < 1e-6,
        "{}",
        s.direction_deg
    );
    assert!(t3.point(&s.top).is_some());
    let s3 = p.line.sections.iter().find(|s| s.id == "S1-2").unwrap();
    assert_eq!(s3.points[0].structure, "T3");
    assert_eq!(s3.points[0].set, 2);
    assert!(p.line.jumpers.iter().any(|j| j.id == "J-T3-branch"));
    p.line.validate().unwrap();
    let placed = p
        .line
        .resolve(&Default::default(), &Default::default())
        .unwrap();
    let want = theirs
        .structure("T3")
        .unwrap()
        .wire_at_set(2)
        .unwrap()
        .position;
    let got = placed
        .structure("T3")
        .unwrap()
        .wire_at_set(2)
        .unwrap()
        .position;
    assert!(
        (0..3).all(|k| (want[k] - got[k]).abs() < 1e-6),
        "{got:?} {want:?}"
    );
    solves(&p.line);
    assert_eq!(p.line.routes.len(), 2);

    let leave = ImportOptions {
        sets: [("tower:T3:set:2".to_owned(), SetChoice::LeaveOut)].into(),
        ..add()
    };
    let p = plan(&ours, &[], &imported(theirs), &leave).unwrap();
    assert!(p.line.structure("T3").unwrap().wire_at_set(2).is_none());
    assert_eq!(p.line.sections.len(), ours.sections.len());
    assert!(p.line.jumpers.is_empty());
    p.line.validate().unwrap();
}

/// A set in both at another place (the import's set 11 three metres
/// off, its jumper to it): kept as the project's by default (the
/// jumper hangs on the project's), taken from the import (the
/// project's set 11 replaced), or added under a new number (12, the
/// jumper following); each line checks and solves.
#[test]
fn a_set_at_another_place_is_settled() {
    let (ours, mut theirs) = junction();
    let t3 = theirs.structures.iter_mut().find(|s| s.id == "T3").unwrap();
    for p in t3.points.iter_mut().filter(|p| p.label == "A11") {
        p.position[0] += 3.0;
    }
    for w in t3.wires.iter_mut().filter(|w| w.label == "W11") {
        w.position[0] += 3.0;
    }
    theirs.jumpers[0].to = ohl_line::JumperEnd::wire("T3", 11);
    let ours_w11 = ours
        .structure("T3")
        .unwrap()
        .wire_at_set(11)
        .unwrap()
        .position;
    let at = |line: &Line, n: u32| {
        line.resolve(&Default::default(), &Default::default())
            .unwrap()
            .structure("T3")
            .unwrap()
            .wire_at_set(n)
            .map(|w| w.position)
    };
    let with = |c: Option<SetChoice>| {
        let o = ImportOptions {
            sets: c
                .map(|c| ("tower:T3:set:11".to_owned(), c))
                .into_iter()
                .collect(),
            ..add()
        };
        let p = plan(&ours, &[], &imported(theirs.clone()), &o).unwrap();
        p.line.validate().unwrap();
        solves(&p.line);
        p
    };
    let p = with(None);
    let s11 = p.shared[0].sets.iter().find(|s| s.set == 11).unwrap();
    assert_eq!(s11.state, SetState::Differs);
    assert!((s11.distance().unwrap() - 3.0).abs() < 1e-6);
    assert_eq!(s11.choice, Some(SetChoice::KeepExisting));
    assert_eq!(at(&p.line, 11), Some(ours_w11));
    assert_eq!(p.line.jumpers[0].to, ohl_line::JumperEnd::wire("T3", 11));

    let p = with(Some(SetChoice::TakeImported));
    let w = at(&p.line, 11).unwrap();
    assert!((w[0] - ours_w11[0] - 3.0).abs() < 1e-6, "{w:?}");
    assert_eq!(
        p.line
            .structure("T3")
            .unwrap()
            .sets()
            .filter(|n| *n == 11)
            .count(),
        1
    );

    let p = with(Some(SetChoice::NewNumber));
    let s11 = p.shared[0].sets.iter().find(|s| s.set == 11).unwrap();
    assert_eq!(s11.new_set, Some(12));
    assert_eq!(at(&p.line, 11), Some(ours_w11));
    let w = at(&p.line, 12).unwrap();
    assert!((w[0] - ours_w11[0] - 3.0).abs() < 1e-6);
    assert_eq!(p.line.jumpers[0].to, ohl_line::JumperEnd::wire("T3", 12));
}

/// A wire file of cables, each a copy of the example's with an id of
/// its own (and a name, when given).
fn wires(cables: &[(&str, &str)]) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = std::fs::read_to_string(root.join("libraries/cables/acsr-examples.ohlw")).unwrap();
    let (head, blocks) = entries::cable_blocks(&text).unwrap();
    let mut out = head;
    for (id, name) in cables {
        let t = entries::with_id(&blocks[0].text, id).unwrap();
        if name.is_empty() {
            out.push_str(&t);
        } else {
            for l in t.lines() {
                if l.starts_with("name = ") {
                    out.push_str(&format!("name = \"{name}\""));
                } else {
                    out.push_str(l);
                }
                out.push('\n');
            }
        }
        out.push('\n');
    }
    out
}

/// A wire file with a wire type that does not read among others: the
/// others come in, the faulty one is said in the words of every program
/// with the sections on it, and stays in the project's file to be mended;
/// a second import says it again only while its line is on it.
#[test]
fn a_faulty_cable_is_said_with_its_sections() {
    let mut line = example();
    line.sections[0].cable = "a".into();
    line.sections[1].cable = "b".into();
    let ours = [(
        "cables".to_owned(),
        "cables.ohlw".to_owned(),
        wires(&[("x", "")]),
    )];
    let faulty = wires(&[("a", ""), ("b", "broken"), ("c", "")]);
    let (head, blocks) = entries::cable_blocks(&faulty).unwrap();
    let unit = blocks[1].text.replace("lbm/ft", "stone/ft");
    assert_ne!(unit, blocks[1].text);
    let faulty = format!("{head}{}{unit}{}", blocks[0].text, blocks[2].text);
    let mut theirs = imported(line.clone());
    theirs.libraries = vec![("cables".into(), "cables.ohlw".into(), faulty)];
    // Into a project with a wire file, and into one without.
    for libs in [&ours[..], &[]] {
        let p = plan(&line, libs, &theirs, &ImportOptions::default()).unwrap();
        let said: Vec<&String> = p.notes.iter().filter(|n| n.contains("left out")).collect();
        assert_eq!(said.len(), 1, "{:?}", p.notes);
        assert!(
            said[0].starts_with("wire type b left out: does not read: ")
                && said[0].contains("stone/ft")
                && said[0].ends_with(&format!(
                    "; the sections on it find no wire: {}",
                    line.sections[1].id
                )),
            "{said:?}"
        );
        let after = libraries_after(libs, &p);
        let mut lib = ohl_cables::Library::default();
        for (_, n, t) in &after {
            lib.add_toml(std::path::Path::new(n), t).unwrap();
        }
        assert!(lib.get("a").is_some() && lib.get("b").is_none() && lib.get("c").is_some());
        assert!(after[0].2.contains("stone/ft"), "kept to be mended");
        // Over a project's wire type of that id that loads: the project's
        // kept, though the import replaces, and its sections find it.
        let good = vec![(
            "cables".to_owned(),
            "cables.ohlw".to_owned(),
            wires(&[("a", ""), ("b", "")]),
        )];
        let p = plan(&line, &good, &theirs, &ImportOptions::default()).unwrap();
        let said: Vec<&String> = p.notes.iter().filter(|n| n.contains("left out")).collect();
        assert!(
            said.len() == 1 && said[0].ends_with("; the project's of that id (cables.ohlw) kept"),
            "{said:?}"
        );
        let d = p.duplicates.iter().find(|d| d.key == "cable:b").unwrap();
        assert_eq!(d.resolution, Resolution::KeepExisting);
        assert!(!libraries_after(&good, &p)[0].2.contains("stone/ft"));
        // Again, the project's wire type faulty now: said with the line on
        // it, not with one on another.
        let p = plan(&line, &after, &theirs, &ImportOptions::default()).unwrap();
        assert!(p.notes.iter().any(|n| n.contains("wire type b left out")));
        let mut other = imported(line.clone());
        other.line.sections[1].cable = "a".into();
        other.libraries = Vec::new();
        let p = plan(&line, &after, &other, &ImportOptions::default()).unwrap();
        assert!(
            !p.notes.iter().any(|n| n.contains("left out")),
            "{:?}",
            p.notes
        );
    }
}

/// Cables by id: one the project has alike left out, a new one added
/// into the project's wire file (one of each cable, no second file),
/// one of the project's ids with other data a duplicate — kept as the
/// project's (the imported sections use it) or the imported one under
/// a new id (they follow), added likewise. The wire library loads
/// after either. A project without a wire file gets the import's as it
/// is.
#[test]
fn cables_are_compared_by_id() {
    let mut line = example();
    line.sections.truncate(1);
    line.sections[0].cable = "y".into();
    line.jumpers.clear();
    line.structures.retain(|s| s.id != "T6" && s.id != "T7");
    line.routes.truncate(1);
    line.alignments.truncate(1);
    let main = line.alignments[0].points.clone();
    line.alignment_points.retain(|p| main.contains(&p.id));
    let ours = vec![(
        "cables".to_owned(),
        "cables.ohlw".to_owned(),
        wires(&[("x", ""), ("y", "")]),
    )];
    let mut theirs = imported(line.clone());
    theirs.line.sections[0].stringing = ohl_line::Stringing::Tension {
        condition: ohl_line::StrungAt::Initial,
        horizontal_tension: 20_000.0,
        temperature: 15.0,
    };
    theirs.libraries = vec![(
        "cables".into(),
        "cables.ohlw".into(),
        wires(&[("x", ""), ("y", "other"), ("z", "")]),
    )];
    let p = plan(&line, &ours, &theirs, &add()).unwrap();
    let d: Vec<&Duplicate> = p.duplicates.iter().filter(|d| d.kind == "cable").collect();
    assert_eq!(d.len(), 1, "{:?}", p.duplicates);
    assert_eq!(d[0].key, "cable:y");
    assert_eq!(d[0].differences, ["name"]);
    assert_eq!(d[0].choices(), Resolution::ALL);
    assert_eq!(d[0].resolution, Resolution::KeepExisting);
    assert_eq!(p.identical["cable"], 1);
    assert_eq!(p.added["cable"], 1);
    assert_eq!(p.libraries.len(), 1);
    assert_eq!(p.libraries[0].1, "cables.ohlw");
    let load = |p: &ImportPlan| {
        let mut lib = ohl_cables::Library::default();
        for (_, n, t) in libraries_after(&ours, p) {
            lib.add_toml(std::path::Path::new(&n), &t).unwrap();
        }
        lib
    };
    let lib = load(&p);
    assert!(lib.get("z").is_some() && lib.get("x").is_some());
    assert!(
        !p.notes.iter().any(|n| n.contains("wire library")),
        "{:?}",
        p.notes
    );
    // The section (a duplicate of the project's): kept, it is y.
    assert_eq!(p.line.sections[0].cable, "y");

    let both = ImportOptions {
        choices: [
            ("cable:y".to_owned(), Resolution::KeepBoth),
            (
                format!("section:{}", line.sections[0].id),
                Resolution::TakeImported,
            ),
        ]
        .into(),
        ..add()
    };
    let p = plan(&line, &ours, &theirs, &both).unwrap();
    assert_eq!(p.libraries.len(), 1);
    assert_eq!(p.libraries[0].1, "cables.ohlw");
    let lib = load(&p);
    assert_eq!(lib.len(), 4);
    assert_eq!(lib.get("y-2").unwrap().name, "other");
    assert!(p.renamed.contains(&("cable", "y".into(), "y-2".into())));
    assert_eq!(p.line.sections[0].cable, "y-2");

    // Replace: the imported y takes the place of the project's in its
    // file, under its id; one of each cable.
    let p = plan(&line, &ours, &theirs, &ImportOptions::default()).unwrap();
    let d = p.duplicates.iter().find(|d| d.kind == "cable").unwrap();
    assert_eq!(d.resolution, Resolution::TakeImported);
    assert_eq!(p.libraries.len(), 1);
    let lib = load(&p);
    assert_eq!(lib.len(), 3);
    assert_eq!(lib.get("y").unwrap().name, "other");
    assert_eq!(p.line.sections[0].cable, "y");

    let p = plan(&line, &[], &theirs, &add()).unwrap();
    assert_eq!(p.libraries, theirs.libraries);
}

/// The typed example line and its structure type and insulator files.
fn typed() -> (Line, Vec<(String, String, String)>) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join("examples/synthetic-line");
    let line = Line::load(&dir.join("synthetic-line-typed.ohl.json")).unwrap();
    let mut libs = Vec::new();
    for (kind, folder, ext) in [
        ("structures", "Structures", "ohls"),
        ("insulators", "Insulators", "ohli"),
    ] {
        for e in std::fs::read_dir(dir.join(folder)).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == ext) {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                libs.push((
                    kind.to_owned(),
                    name,
                    std::fs::read_to_string(&path).unwrap(),
                ));
            }
        }
    }
    (line, libs)
}

/// Typed structures: the import's T1 is 5 km away (another structure,
/// T1-2) and its type file differs from the project's of that name:
/// the type comes in under a new id in a file of its own, T1-2 naming
/// it; the other towers are the same (their type files left alike).
/// The structure library loads and the merged line resolves.
#[test]
fn a_tower_kept_apart_brings_its_type() {
    let (line, libs) = typed();
    let t1 = line.structure("T1").unwrap();
    let tid = t1.structure_type.clone().unwrap();
    let mut theirs = imported(line.clone());
    theirs.line.structures[0].position[0] += 5000.0;
    theirs.libraries = libs.clone();
    let file = format!("{tid}.ohls");
    for l in theirs.libraries.iter_mut().filter(|l| l.1 == file) {
        l.2 = format!("# the import's own\n{}", l.2);
    }
    let p = plan(&line, &libs, &theirs, &add()).unwrap();
    assert!(
        p.duplicates.iter().all(|d| d.kind != "library file"),
        "{:?}",
        p.duplicates
    );
    let new = format!("{tid}-2");
    let s = p.line.structure("T1-2").unwrap();
    assert_eq!(s.structure_type.as_deref(), Some(new.as_str()));
    assert!(
        p.renamed
            .contains(&("structure type", tid.clone(), new.clone()))
    );
    let (_, n, t) = p.libraries.iter().find(|l| l.0 == "structures").unwrap();
    assert_eq!(n, &format!("{new}.ohls"));
    assert!(t.contains(&format!("id = \"{new}\"")));
    assert!(
        !p.notes.iter().any(|n| n.contains("does not")),
        "{:?}",
        p.notes
    );
    // The project's T1 keeps its type.
    assert_eq!(p.line.structure("T1").unwrap().structure_type, Some(tid));
    assert!(p.missing_types.is_empty(), "{:?}", p.missing_types);
}

/// Every structure's type is in a type file of the project after the
/// import: a new tower whose type file has the name of one of the
/// project's holding another type brings it under a file name of its
/// own (its id kept, nothing asked); a tower of a type no file holds
/// is said before importing ([`ImportPlan::missing_types`]).
#[test]
fn every_type_is_in_the_project_after() {
    let (line, libs) = typed();
    let tid = line.structures[0].structure_type.clone().unwrap();
    let file = format!("{tid}.ohls");
    let mut theirs = imported(line.clone());
    let mut t8 = theirs.line.structures[0].clone();
    t8.id = "T8".into();
    t8.position[0] += 5000.0;
    t8.structure_type = Some("other-type".into());
    let mut t9 = t8.clone();
    t9.id = "T9".into();
    t9.position[0] += 1000.0;
    t9.structure_type = Some("nowhere".into());
    theirs.line.structures.extend([t8, t9]);
    theirs.libraries = libs.clone();
    for l in theirs.libraries.iter_mut().filter(|l| l.1 == file) {
        l.2 = entries::with_id(&l.2, "other-type").unwrap();
    }
    let p = plan(&line, &libs, &theirs, &add()).unwrap();
    assert!(
        p.duplicates.iter().all(|d| d.kind != "library file"),
        "{:?}",
        p.duplicates
    );
    let (_, n, t) = p.libraries.iter().find(|l| l.0 == "structures").unwrap();
    assert_eq!(n, "other-type.ohls");
    assert!(t.contains("id = \"other-type\""));
    assert_eq!(
        p.line.structure("T8").unwrap().structure_type.as_deref(),
        Some("other-type")
    );
    assert_eq!(p.missing_types, [("T9".to_owned(), "nowhere".to_owned())]);
    assert!(
        p.notes.iter().any(|n| n.contains("T9 (nowhere)")),
        "{:?}",
        p.notes
    );
    // Without T9 the merged line resolves with the files after it.
    theirs.line.structures.retain(|s| s.id != "T9");
    let p = plan(&line, &libs, &theirs, &add()).unwrap();
    assert!(p.missing_types.is_empty());
    assert!(
        !p.notes.iter().any(|n| n.contains("does not")),
        "{:?}",
        p.notes
    );
}

/// Another line far away: all added; its routes said to be new
/// (renamed, their ids being taken), or left to the default — the
/// project's route of the same id (its alignments join it).
#[test]
fn another_line_is_added_and_its_route_chosen() {
    let line = example();
    let mut ses = Scratch::new(&line).unwrap();
    let mut sink = plan(&line, &[], &imported(line.clone()), &add()).unwrap();
    let ids: Vec<(Kind, &str, String)> = line
        .structures
        .iter()
        .map(|s| (Kind::Structure, "structure", s.id.clone()))
        .chain(
            line.sections
                .iter()
                .map(|s| (Kind::Section, "section", s.id.clone())),
        )
        .chain(
            line.jumpers
                .iter()
                .map(|s| (Kind::Jumper, "jumper", s.id.clone())),
        )
        .chain(
            line.alignment_points
                .iter()
                .map(|s| (Kind::AlignmentPoint, "alignment point", s.id.clone())),
        )
        .chain(
            line.alignments
                .iter()
                .map(|s| (Kind::Alignment, "alignment", s.id.clone())),
        )
        .collect();
    for (k, w, id) in ids {
        ses.rename(k, w, &id, &format!("B-{id}"), &mut sink)
            .unwrap();
    }
    let mut other = ses.line().clone();
    drop(ses);
    for s in &mut other.structures {
        s.position[0] += 5000.0;
    }
    for p in &mut other.alignment_points {
        p.position[0] += 5000.0;
    }
    other.spacers.clear();
    other.circuits.clear();
    // Its routes said to be new: added under ids of their own.
    let new = ImportOptions {
        routes: other.routes.iter().map(|r| (r.id.clone(), None)).collect(),
        ..add()
    };
    let p = plan(&line, &[], &imported(other.clone()), &new).unwrap();
    assert!(
        p.duplicates.iter().all(|d| d.kind == "system"),
        "{:?}",
        p.duplicates
    );
    assert_eq!(p.line.structures.len(), 2 * line.structures.len());
    assert_eq!(p.line.routes.len(), line.routes.len() * 2);
    let p = plan(&line, &[], &imported(other), &add()).unwrap();
    assert_eq!(p.line.routes.len(), line.routes.len());
    assert!(
        p.line
            .alignments
            .iter()
            .filter(|a| a.route == line.routes[0].id)
            .count()
            > line
                .alignments
                .iter()
                .filter(|a| a.route == line.routes[0].id)
                .count()
    );
}

/// A tower of the synthetic straight line: one string per set (sets
/// 1 and 21 on the left, 11 and 31 on the right; 21 and 31 half a
/// metre ahead), world positions, turned across the line.
fn tower(id: &str, x: f64, y: f64, z: f64, sets: &[u32]) -> Value {
    let mut points = Vec::new();
    let mut strings = Vec::new();
    let mut wires = Vec::new();
    for &n in sets {
        let side = if n % 20 == 1 { -6.0 } else { 6.0 };
        let ahead = if n > 20 { 0.5 } else { 0.0 };
        points.push(serde_json::json!({
            "label": format!("A{n}"), "position": [x + ahead, y + side, z + 30.0]
        }));
        strings.push(serde_json::json!({
            "label": format!("S{n}"), "top": format!("A{n}"), "wire": format!("W{n}"),
            "length": 3.5, "weight": 900.0
        }));
        wires.push(serde_json::json!({
            "label": format!("W{n}"), "position": [x + ahead, y + side, z + 26.5], "set": n
        }));
    }
    serde_json::json!({
        "id": id, "position": [x, y, z], "orientation_deg": -90.0,
        "points": points, "strings": strings, "wires": wires
    })
}

/// A section of circuit `c` (A: phase L1, B: L2) over (structure,
/// set).
fn section(id: &str, c: &str, points: &[(&str, u32)], tension: f64) -> Value {
    serde_json::json!({
        "id": id, "cable": "acsr-drake-26-7", "circuit_name": c,
        "phase_label": if c == "A" { "L1" } else { "L2" }, "system": "ex220",
        "points": points.iter().map(|(s, n)| serde_json::json!({"structure": s, "set": n}))
            .collect::<Vec<_>>(),
        "stringing": {"kind": "tension", "horizontal_tension": tension, "temperature": 15.0}
    })
}

fn jumper(id: &str, at: &str, from: u32, to: u32) -> Value {
    serde_json::json!({
        "id": id, "cable": "acsr-drake-26-7", "sag": 1.5, "temperature": 15.0,
        "from": {"structure": at, "set": from}, "to": {"structure": at, "set": to}
    })
}

/// A line of the example's header and system: one route `route`, one
/// alignment through a point tied to each structure.
fn straight(
    route: &str,
    prefix: &str,
    structures: Vec<Value>,
    sections: Vec<Value>,
    jumpers: Vec<Value>,
) -> Line {
    let mut v = json(&example());
    let points: Vec<Value> = structures
        .iter()
        .map(|s| {
            serde_json::json!({
                "id": format!("{prefix}{}", s["id"].as_str().unwrap()),
                "position": s["position"], "structure": s["id"]
            })
        })
        .collect();
    v["routes"] = serde_json::json!([{"id": route, "name": route}]);
    v["alignments"] = serde_json::json!([{
        "id": route, "name": route, "route": route,
        "points": points.iter().map(|p| p["id"].clone()).collect::<Vec<_>>()
    }]);
    v["alignment_points"] = Value::Array(points);
    v["structures"] = Value::Array(structures);
    v["sections"] = Value::Array(sections);
    v["jumpers"] = Value::Array(jumpers);
    let line: Line = serde_json::from_value(v).unwrap();
    line.validate().unwrap();
    line
}

/// The project: towers T1…T10 300 m apart along a straight route and
/// T6b between T6 and T7, strain towers T3, T5 and T8 (sets 1/11 back,
/// 21/31 ahead), two circuits (A on sets 1/21, B on 11/31) in four
/// sections each, jumpers at each strain tower. The variant covers T3
/// to T8: T3 (its ahead sets only), T4 (its wires 2 m higher), T5 and
/// T8 (its back sets only) the same towers, V6 at T6's place, V7 13 m
/// beside T7; T6b and T7 not in it; its sections T3–T5 (A strung
/// harder) and T5–V6–V7–T8, the jumper of circuit A at T5 only.
fn project_and_variant() -> (Line, Line) {
    let x = |k: f64| 300.0 * (k - 1.0);
    let all = [1, 11, 21, 31];
    let ours = straight(
        "main",
        "P",
        vec![
            tower("T1", x(1.0), 0.0, 500.0, &[1, 11]),
            tower("T2", x(2.0), 0.0, 500.0, &[1, 11]),
            tower("T3", x(3.0), 0.0, 500.0, &all),
            tower("T4", x(4.0), 0.0, 500.0, &[1, 11]),
            tower("T5", x(5.0), 0.0, 500.0, &all),
            tower("T6", x(6.0), 0.0, 500.0, &[1, 11]),
            tower("T6b", x(6.5), 0.0, 500.0, &[1, 11]),
            tower("T7", x(7.0), 0.0, 500.0, &[1, 11]),
            tower("T8", x(8.0), 0.0, 500.0, &all),
            tower("T9", x(9.0), 0.0, 500.0, &[1, 11]),
            tower("T10", x(10.0), 0.0, 500.0, &[1, 11]),
        ],
        ["A", "B"]
            .iter()
            .flat_map(|c| {
                let (b, a) = if *c == "A" { (1, 21) } else { (11, 31) };
                [
                    section(
                        &format!("{c}1"),
                        c,
                        &[("T1", b), ("T2", b), ("T3", b)],
                        25e3,
                    ),
                    section(
                        &format!("{c}2"),
                        c,
                        &[("T3", a), ("T4", b), ("T5", b)],
                        25e3,
                    ),
                    section(
                        &format!("{c}3"),
                        c,
                        &[("T5", a), ("T6", b), ("T6b", b), ("T7", b), ("T8", b)],
                        25e3,
                    ),
                    section(
                        &format!("{c}4"),
                        c,
                        &[("T8", a), ("T9", b), ("T10", b)],
                        25e3,
                    ),
                ]
            })
            .collect(),
        ["3", "5", "8"]
            .iter()
            .flat_map(|t| {
                [
                    jumper(&format!("JA{t}"), &format!("T{t}"), 1, 21),
                    jumper(&format!("JB{t}"), &format!("T{t}"), 11, 31),
                ]
            })
            .collect(),
    );
    let theirs = straight(
        "variant",
        "Q",
        vec![
            tower("T3", x(3.0), 0.0, 500.0, &[21, 31]),
            tower("T4", x(4.0), 0.0, 502.0, &[1, 11]),
            tower("T5", x(5.0), 0.0, 500.0, &all),
            tower("V6", x(6.0), 0.0, 500.0, &[1, 11]),
            tower("V7", x(7.0), 13.0, 500.0, &[1, 11]),
            tower("T8", x(8.0), 0.0, 500.0, &[1, 11]),
        ],
        ["A", "B"]
            .iter()
            .flat_map(|c| {
                let (b, a) = if *c == "A" { (1, 21) } else { (11, 31) };
                let t = if *c == "A" { 26e3 } else { 25e3 };
                [
                    section(&format!("{c}2"), c, &[("T3", a), ("T4", b), ("T5", b)], t),
                    section(
                        &format!("{c}3"),
                        c,
                        &[("T5", a), ("V6", b), ("V7", b), ("T8", b)],
                        25e3,
                    ),
                ]
            })
            .collect(),
        vec![jumper("JA5", "T5", 1, 21)],
    );
    (ours, theirs)
}

fn ids<T>(v: &[T], id: impl Fn(&T) -> &String) -> Vec<String> {
    let mut out: Vec<String> = v.iter().map(|x| id(x).clone()).collect();
    out.sort();
    out
}

/// An imported section at the place of the project's A2 whose id the
/// import gives to another of its sections (here: its B2 is named
/// A2): the one holding the id waits under another until its turn
/// (reported 2026-10-27: "section sec13 exists already"); each
/// matches the project's at its place and the line checks.
#[test]
fn an_id_the_import_uses_twice_over_is_untangled() {
    let (ours, mut theirs) = project_and_variant();
    for s in &mut theirs.sections {
        match s.id.as_str() {
            "A2" => s.id = "S9".into(),
            "B2" => s.id = "A2".into(),
            _ => {}
        }
    }
    let p = plan(&ours, &[], &imported(theirs), &ImportOptions::default()).unwrap();
    let at = |id: &str| {
        p.line
            .sections
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.circuit_name.clone())
    };
    // A2 is circuit A's again, B2 circuit B's: each matched by place.
    assert_eq!(at("A2").as_deref(), Some("A"));
    assert_eq!(at("B2").as_deref(), Some("B"));
    assert!(
        p.renamed
            .iter()
            .all(|r| !r.1.contains('~') && !r.2.contains('~')),
        "{:?}",
        p.renamed
    );
    assert!(!p.line.sections.iter().any(|s| s.id.contains('~')));
    p.line.validate().unwrap();
}

/// A project section running through a removed tower and on beyond
/// the stretch's end (circuit B strung from T5 to T10 in one, through
/// T8) is split at the end (decided 2026-10-27): its part T8–T10 stays,
/// under its id and in its place, the part inside goes; the line checks.
#[test]
fn a_section_crossing_the_stretch_is_split_at_its_end() {
    let (mut ours, theirs) = project_and_variant();
    let through = section(
        "B34",
        "B",
        &[
            ("T5", 31),
            ("T6", 11),
            ("T6b", 11),
            ("T7", 11),
            ("T8", 11),
            ("T9", 11),
            ("T10", 11),
        ],
        25e3,
    );
    ours.sections.retain(|s| s.id != "B3" && s.id != "B4");
    ours.sections
        .insert(0, serde_json::from_value(through).unwrap());
    ours.jumpers.retain(|j| j.id != "JB8");
    ours.validate().unwrap();
    let p = plan(&ours, &[], &imported(theirs), &ImportOptions::default()).unwrap();
    let r = p.removed.iter().find(|r| r.id == "B34").unwrap();
    assert_eq!(r.pieces, [(4, 6)], "{r:?}");
    assert!(r.why.contains("split"), "{}", r.why);
    // Kept in its place, first among the sections (the project's order).
    let kept = &p.line.sections[0];
    assert_eq!(kept.id, "B34");
    let at: Vec<&str> = kept.points.iter().map(|q| q.structure.as_str()).collect();
    assert_eq!(at, ["T8", "T9", "T10"]);
    assert!(
        p.notes
            .iter()
            .any(|n| n.contains("split at the stretch's end")),
        "{:?}",
        p.notes
    );
    p.line.validate().unwrap();
}

/// A spur the variant draws again to a structure the project has
/// twice (reported 2026-10-27, a substation 20 m from its older
/// copy): the project's spur from T8 to the older copy `Sold`, 20 m
/// from the variant's `S`, is replaced — its section removed, and
/// `Sold`, left with nothing, too; a spur ending far from any of the
/// import's (`Far`, 80 m off a 300 m span) stays.
#[test]
fn a_span_to_an_older_copy_of_the_far_end_is_replaced() {
    let (mut ours, mut theirs) = project_and_variant();
    let x8 = 300.0 * 7.0;
    let add = |line: &mut Line, t: Value, sec: Value| {
        line.structures.push(serde_json::from_value(t).unwrap());
        line.sections.push(serde_json::from_value(sec).unwrap());
    };
    add(
        &mut ours,
        tower("Sold", x8 + 20.0, 300.0, 500.0, &[1]),
        section("E1", "A", &[("T8", 21), ("Sold", 1)], 10e3),
    );
    add(
        &mut ours,
        tower("Far", x8 - 80.0, -300.0, 500.0, &[1]),
        section("E2", "B", &[("T8", 31), ("Far", 1)], 10e3),
    );
    ours.validate().unwrap();
    // The variant's T8 with its ahead sets, the spur to S and another
    // spur away from Far.
    let t8 = theirs.structures.iter().position(|s| s.id == "T8").unwrap();
    theirs.structures[t8] =
        serde_json::from_value(tower("T8", x8, 0.0, 500.0, &[1, 11, 21, 31])).unwrap();
    add(
        &mut theirs,
        tower("S", x8, 300.0, 500.0, &[1]),
        section("E1", "A", &[("T8", 21), ("S", 1)], 10e3),
    );
    add(
        &mut theirs,
        tower("U", x8, -300.0, 500.0, &[1]),
        section("E3", "B", &[("T8", 31), ("U", 1)], 10e3),
    );
    theirs.validate().unwrap();
    let p = plan(
        &ours,
        &[],
        &imported(theirs.clone()),
        &ImportOptions::default(),
    )
    .unwrap();
    let r = p.removed.iter().find(|r| r.id == "E1").unwrap();
    assert!(r.why.contains("20.0 m from the import's S"), "{}", r.why);
    assert!(!r.keep && !r.fixed);
    let old = p.removed.iter().find(|r| r.id == "Sold").unwrap();
    assert_eq!(old.kind, "structure");
    assert!(!p.removed.iter().any(|r| r.id == "E2" || r.id == "Far"));
    assert!(p.line.structure("Sold").is_none());
    assert!(p.line.structure("Far").is_some());
    assert!(p.line.sections.iter().any(|s| s.id == "E2"));
    p.line.validate().unwrap();
    // Chosen to keep: the section stays, and so does Sold.
    let mut keep = ImportOptions::default();
    keep.kept.insert("remove:section:E1".into());
    let p = plan(&ours, &[], &imported(theirs), &keep).unwrap();
    assert!(
        p.line
            .sections
            .iter()
            .any(|s| s.id == "E1" && s.points[1].structure == "Sold")
    );
    assert!(p.line.structure("Sold").is_some());
}

/// Replace (the default): the variant replaces T3–T8. Outside it the
/// line stays (T1, T2, T9, T10, the sections there, the jumpers at
/// the stretch's ends T3 and T8); T3, T4, T5, T8 are the imported
/// towers (T4 2 m higher), T3 and T8 keeping the project's back and
/// ahead sets the sections outside hang on; T6 becomes V6 (the
/// imported tower at its place); T6b and T7 are removed with the
/// sections over them and the jumper of circuit B at T5 (inside, not
/// in the import); V7 is added; the import's sections replace the
/// project's inside; the alignment runs through V7. The line checks
/// and solves; every removal is listed.
#[test]
fn a_variant_replaces_its_stretch() {
    let (ours, theirs) = project_and_variant();
    let p = plan(&ours, &[], &imported(theirs), &ImportOptions::default()).unwrap();
    assert_eq!(p.mode, ImportMode::Replace);
    let removed: Vec<(&str, &str, bool)> = p
        .removed
        .iter()
        .map(|r| (r.kind, r.id.as_str(), r.fixed))
        .collect();
    assert_eq!(
        removed,
        [
            ("structure", "T6b", false),
            ("structure", "T7", false),
            ("section", "A3", true),
            ("section", "B3", true),
            ("jumper", "JB5", false),
        ],
        "{:?}",
        p.removed
    );
    assert!(
        p.removed
            .iter()
            .all(|r| r.key == format!("remove:{}:{}", r.kind, r.id))
    );
    assert!(
        p.renamed
            .contains(&("structure (the project's)", "T6".into(), "V6".into()))
    );
    assert_eq!(p.routes["variant"], Some("main".to_owned()));
    let l = &p.line;
    assert_eq!(
        ids(&l.structures, |s| &s.id),
        ["T1", "T10", "T2", "T3", "T4", "T5", "T8", "T9", "V6", "V7"]
    );
    assert_eq!(
        ids(&l.sections, |s| &s.id),
        ["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"]
    );
    assert_eq!(
        ids(&l.jumpers, |j| &j.id),
        ["JA3", "JA5", "JA8", "JB3", "JB8"]
    );
    // The import's sections inside: A2 strung harder, A3 over V7.
    let a2 = l.sections.iter().find(|s| s.id == "A2").unwrap();
    assert!(matches!(
        a2.stringing,
        ohl_line::Stringing::Tension { horizontal_tension, .. } if horizontal_tension == 26e3
    ));
    let a3 = l.sections.iter().find(|s| s.id == "A3").unwrap();
    assert_eq!(a3.points[2].structure, "V7");
    // The imported towers; the ends keep the project's sets the
    // sections and jumpers outside hang on.
    let t4 = l.structure("T4").unwrap();
    assert_eq!(t4.wire_at_set(1).unwrap().position[2], 528.5);
    for t in ["T3", "T8"] {
        let s = l.structure(t).unwrap();
        for n in [1, 11, 21, 31] {
            assert!(s.wire_at_set(n).is_some(), "{t} set {n}");
        }
    }
    let t3 = p.shared.iter().find(|t| t.existing == "T3").unwrap();
    assert_eq!(t3.resolution, Resolution::TakeImported);
    let s1 = t3.sets.iter().find(|s| s.set == 1).unwrap();
    assert_eq!(s1.state, SetState::OnlyExisting);
    assert_eq!(s1.kept_for, ["section A1", "jumper JA3"]);
    // The alignment through the import's points between T3 and T8.
    let a = &l.alignments[0];
    assert_eq!(
        a.points,
        [
            "PT1", "PT2", "PT3", "PT4", "PT5", "PT6", "QV7", "PT8", "PT9", "PT10"
        ]
    );
    assert_eq!(l.alignment_points.len(), 10);
    assert_eq!(l.routes.len(), 1);
    l.validate().unwrap();
    solves(l);
    assert!(
        !p.notes.iter().any(|n| n.contains("does not")),
        "{:?}",
        p.notes
    );
}

/// Add: the same variant only added — nothing removed, the project's
/// towers kept (T6 keeps its id), V7 and the import's sections over it
/// added apart; the route a new one.
#[test]
fn a_variant_added_removes_nothing() {
    let (ours, theirs) = project_and_variant();
    let p = plan(&ours, &[], &imported(theirs), &add()).unwrap();
    assert!(p.removed.is_empty());
    assert!(p.line.structure("T6b").is_some() && p.line.structure("T7").is_some());
    assert!(p.line.structure("V6").is_none() && p.line.structure("V7").is_some());
    assert!(
        p.shared
            .iter()
            .all(|t| t.resolution == Resolution::KeepExisting)
    );
    assert_eq!(
        p.line
            .structure("T4")
            .unwrap()
            .wire_at_set(1)
            .unwrap()
            .position[2],
        526.5
    );
    assert!(p.line.sections.iter().any(|s| s.id == "A3-2"));
    assert_eq!(p.routes["variant"], None);
    assert_eq!(p.line.routes.len(), 2);
}

/// Replace with choices: T7 and the jumper JB5 kept instead of
/// removed (the sections over T6b still go with it), T4 kept as the
/// project's tower. The line checks.
#[test]
fn a_removal_can_be_kept() {
    let (ours, theirs) = project_and_variant();
    let o = ImportOptions {
        kept: ["remove:structure:T7", "remove:jumper:JB5"]
            .map(String::from)
            .into(),
        choices: [("tower:T4".to_owned(), Resolution::KeepExisting)].into(),
        ..Default::default()
    };
    let p = plan(&ours, &[], &imported(theirs), &o).unwrap();
    let keep: Vec<&str> = p
        .removed
        .iter()
        .filter(|r| r.keep)
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(keep, ["T7", "JB5"]);
    assert!(p.line.structure("T7").is_some());
    assert!(p.line.structure("T6b").is_none());
    assert!(p.line.jumpers.iter().any(|j| j.id == "JB5"));
    assert!(
        !p.line
            .sections
            .iter()
            .any(|s| s.points.iter().any(|q| q.structure == "T6b"))
    );
    assert_eq!(
        p.line
            .structure("T4")
            .unwrap()
            .wire_at_set(1)
            .unwrap()
            .position[2],
        526.5
    );
    p.line.validate().unwrap();
}

/// Replace with a branch meeting the line at one tower: the imported
/// junction tower taken (its turned axes too), the project's sets the
/// main line hangs on the same attachments; one tower in both covers
/// no stretch, nothing is removed. The line checks and solves.
#[test]
fn a_branch_in_replace_mode_removes_nothing() {
    let (ours, theirs) = junction();
    let p = plan(
        &ours,
        &[],
        &imported(theirs.clone()),
        &ImportOptions::default(),
    )
    .unwrap();
    assert!(p.removed.is_empty(), "{:?}", p.removed);
    assert_eq!(p.shared[0].resolution, Resolution::TakeImported);
    let t3 = p.line.structure("T3").unwrap();
    assert_eq!(
        t3.orientation_deg,
        theirs.structure("T3").unwrap().orientation_deg
    );
    assert_eq!(p.line.sections.len(), ours.sections.len() + 1);
    p.line.validate().unwrap();
    solves(&p.line);
}

/// Library files: the same text left, another text a duplicate (kept
/// both: under "name (2).ext"); another coordinate system refused.
#[test]
fn library_files_and_coordinate_systems() {
    let line = example();
    let ours = vec![("cables".to_owned(), "w.ohlw".to_owned(), "a".to_owned())];
    let mut theirs = imported(line.clone());
    theirs.libraries = vec![
        ("cables".into(), "w.ohlw".into(), "b".into()),
        ("weather".into(), "c.ohlwc".into(), "c".into()),
    ];
    let both = ImportOptions {
        choices: [("library:cables/w.ohlw".to_owned(), Resolution::KeepBoth)].into(),
        ..add()
    };
    let p = plan(&line, &ours, &theirs, &both).unwrap();
    assert_eq!(p.duplicates.len(), 1);
    let names: Vec<&str> = p.libraries.iter().map(|l| l.1.as_str()).collect();
    assert_eq!(names, ["w (2).ohlw", "c.ohlwc"]);
    let mut far = line.clone();
    far.crs = "EPSG:2056".into();
    let mut near = line;
    near.crs = "EPSG:21781".into();
    assert!(plan(&near, &[], &imported(far), &add()).is_err());
}

/// A line of the straight line's towers `at` (id, x), in that order
/// (sets 1 and 11), circuit A on set 1 and B on set 11 in one section
/// each over all of them (the circuits A and B given in its list).
fn over(at: &[(&str, f64)]) -> Line {
    let mut line = straight(
        "main",
        "P",
        at.iter()
            .map(|(t, x)| tower(t, *x, 0.0, 500.0, &[1, 11]))
            .collect(),
        ["A", "B"]
            .iter()
            .map(|c| {
                let set = if *c == "A" { 1 } else { 11 };
                let points: Vec<(&str, u32)> = at.iter().map(|(t, _)| (*t, set)).collect();
                section(&format!("{c}1"), c, &points, 25e3)
            })
            .collect(),
        vec![],
    );
    line.adopt_circuits();
    line
}

/// Towers T1…T12 300 m apart ([`over`]), without T`gone` and with
/// tower N 150 m after T1 put second in the lists when `inserted`.
fn twelve(gone: Option<usize>, inserted: bool) -> Line {
    let mut at: Vec<(String, f64)> = (1..=12)
        .filter(|k| Some(*k) != gone)
        .map(|k| (format!("T{k}"), 300.0 * (k - 1) as f64))
        .collect();
    if inserted {
        at.insert(1, ("N".to_owned(), 150.0));
    }
    let at: Vec<(&str, f64)> = at.iter().map(|(t, x)| (t.as_str(), *x)).collect();
    over(&at)
}

/// The objects of `b` that differ from `a`'s (added, changed or
/// deleted), by kind and id, the order of the lists left aside.
fn real_changes(a: &Line, b: &Line) -> BTreeSet<(String, String)> {
    fn by_id(line: &Line) -> BTreeMap<(String, String), Value> {
        let v = json(line);
        let mut out = BTreeMap::new();
        for (list, kind) in [
            ("routes", "route"),
            ("alignments", "alignment"),
            ("alignment_points", "alignment_point"),
            ("structures", "structure"),
            ("sections", "section"),
            ("jumpers", "jumper"),
            ("spacers", "spacer"),
            ("systems", "system"),
            ("circuits", "circuit"),
        ] {
            for o in v[list].as_array().into_iter().flatten() {
                let id = o["id"].as_str().unwrap_or_default().to_owned();
                out.insert((kind.to_owned(), id), o.clone());
            }
        }
        out
    }
    let (x, y) = (by_id(a), by_id(b));
    x.keys()
        .chain(y.keys())
        .filter(|k| x.get(*k) != y.get(*k))
        .cloned()
        .collect()
}

/// `line` in a project file of its own (removed when dropped).
struct Project {
    path: std::path::PathBuf,
    session: Option<Session>,
}

impl Project {
    fn of(line: &Line, name: &str) -> Self {
        let path = crate::temp_dirs::removed_at_end(std::env::temp_dir().join(format!(
            "ohl-import-order-{}-{name}.{}",
            std::process::id(),
            ohl_core::files::PROJECT_EXTENSION
        )));
        Self::remove(&path);
        let mut s = Session::open(&path).unwrap();
        s.import(line, "ana").unwrap();
        Self {
            path,
            session: Some(s),
        }
    }

    fn session(&mut self) -> &mut Session {
        self.session.as_mut().expect("open")
    }

    fn remove(path: &std::path::Path) {
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
        }
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        self.session = None;
        Self::remove(&self.path);
    }
}

/// A line imported again with a tower inserted near its start (N between
/// T1 and T2, second in the import's lists) and one deleted (T3): the
/// import replaces the line, and the session's change lists the objects
/// that really changed — and, today, every tower and alignment point
/// after T3 besides, put again only because its place in its list moved
/// up by one (order-only changes).
#[test]
fn a_reimport_changes_only_what_changed() {
    let mut project = Project::of(&twelve(None, false), "reimport");
    let s = project.session();
    let before = s.export();
    let theirs = twelve(Some(3), true);
    let p = plan(&before, &[], &imported(theirs), &ImportOptions::default()).unwrap();
    let applied = s
        .apply(
            "ana",
            Command::ReplaceLine {
                line: Box::new(p.line.clone()),
            },
        )
        .unwrap();
    let after = s.export();
    let real = real_changes(&before, &after);
    let expected: BTreeSet<(String, String)> = [
        ("alignment", "main"),
        ("alignment_point", "PN"),
        ("alignment_point", "PT3"),
        ("section", "A1"),
        ("section", "B1"),
        ("structure", "N"),
        ("structure", "T3"),
    ]
    .iter()
    .map(|(k, id)| ((*k).to_owned(), (*id).to_owned()))
    .collect();
    assert_eq!(real, expected);
    let listed: BTreeSet<(String, String)> = applied
        .objects
        .iter()
        .map(|(k, id)| (k.as_str().to_owned(), id.clone()))
        .collect();
    assert!(listed.is_superset(&real), "{listed:?}");
    // Exactly those: no object put again for its place alone (before
    // 2026-12-13: T4…T12 and PT4…PT12 too, each moved up one place).
    assert_eq!(listed, real);
    // The project's order kept, the new tower and point at the end of
    // their lists; the same read back from the file.
    let order = |l: &Line| -> (Vec<String>, Vec<String>) {
        (
            l.structures.iter().map(|x| x.id.clone()).collect(),
            l.alignment_points.iter().map(|x| x.id.clone()).collect(),
        )
    };
    let mut want: Vec<String> = (1..=12)
        .filter(|k| *k != 3)
        .map(|k| format!("T{k}"))
        .collect();
    want.push("N".into());
    assert_eq!(order(&after).0, want);
    assert_eq!(
        order(&after).1,
        want.iter().map(|t| format!("P{t}")).collect::<Vec<_>>()
    );
    let path = project.path.clone();
    project.session = None;
    let reopened = Session::open(&path).unwrap();
    assert_eq!(order(&reopened.export()), order(&after));
    assert_eq!(reopened.export(), after);
}

/// A format's line read over the project's (its importer given the
/// project's line) in another order, with an object of its own: put in
/// the project's order, the new one at the end of its list; nothing
/// else changes.
#[test]
fn a_line_read_over_the_project_keeps_its_order() {
    let base = example();
    let mut read = base.clone();
    read.structures.reverse();
    read.sections.reverse();
    read.alignment_points.reverse();
    read.routes.reverse();
    read.alignments.reverse();
    let mut new = read.structures[0].clone();
    new.id = "N1".into();
    new.position[1] += 40.0;
    read.structures.insert(1, new);
    keep_order(&base, &mut read);
    let ids = |l: &Line| -> Vec<String> { l.structures.iter().map(|s| s.id.clone()).collect() };
    let mut want = ids(&base);
    want.push("N1".into());
    assert_eq!(ids(&read), want);
    read.structures.retain(|s| s.id != "N1");
    assert_eq!(read, base);
}

/// The order of the line's lists changes no result: the line solved with
/// every list reversed gives every section's solve bit for bit as before
/// (so a line re-imported in another order solves as the project did).
#[test]
fn the_order_of_the_lists_changes_no_result() {
    for line in [example(), twelve(None, false)] {
        let mut turned = line.clone();
        turned.routes.reverse();
        turned.alignments.reverse();
        turned.alignment_points.reverse();
        turned.structures.reverse();
        turned.sections.reverse();
        turned.jumpers.reverse();
        turned.spacers.reverse();
        turned.validate().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lib = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let solved = |l: &Line| -> BTreeMap<String, String> {
            let l = l.resolve(&Default::default(), &Default::default()).unwrap();
            let mut out = BTreeMap::new();
            let mut windy = ohl_weather::WeatherCase::still(
                "-5C wind ice",
                ohl_core::units::Temperature::from_celsius(-5.0),
            );
            windy.wind_pressure = ohl_core::units::Stress::from_pascals(500.0);
            windy.ice_thickness = ohl_core::units::Length::from_si(0.01);
            for case in [
                ohl_weather::WeatherCase::still(
                    "40C",
                    ohl_core::units::Temperature::from_celsius(40.0),
                ),
                windy,
            ] {
                for r in ohl_line::solve::solve_line(&l, &lib, &case) {
                    let r = r.unwrap();
                    out.insert(format!("{} {}", case.name, r.section), format!("{r:?}"));
                }
            }
            out
        };
        assert_eq!(solved(&line), solved(&turned), "{}", line.name);
    }
}

/// On a branch over route `branch`, the project's line read again
/// without T6 (a variant of route `branch` alone; the project lists T6
/// first among its structures, so that every structure after it moves up
/// one place in the list when it goes): the import removes T6 and
/// changes S3 and T6's alignment point, all on route `branch`; nothing on
/// route `main` is put again, and the branch changes, reaches and shows
/// that route only (decided 2026-12-13).
#[test]
fn a_reimport_on_a_branch_reaches_only_the_route_it_touches() {
    let mut ours = example();
    let k = ours.structures.iter().position(|s| s.id == "T6").unwrap();
    let t6 = ours.structures.remove(k);
    ours.structures.insert(0, t6);
    let mut theirs = ours.clone();
    theirs.structures.retain(|s| s.id != "T6");
    for s in &mut theirs.sections {
        s.points.retain(|p| p.structure != "T6");
    }
    for p in &mut theirs.alignment_points {
        if p.structure.as_deref() == Some("T6") {
            p.structure = None;
        }
    }
    theirs.validate().unwrap();
    let mut project = Project::of(&ours, "branch-reimport");
    let s = project.session();
    s.commit("ana", "as imported").unwrap();
    let covered: BTreeSet<String> = ["branch".to_owned()].into();
    s.create_route_branch(
        "ana",
        "variant",
        &covered,
        ohl_session::versions::MAIN,
        "T6 out",
    )
    .unwrap();
    s.select_line("variant").unwrap();
    let p = plan(
        &s.export(),
        &[],
        &imported(theirs),
        &ImportOptions::default(),
    )
    .unwrap();
    let applied = s
        .apply(
            "ana",
            Command::ReplaceLine {
                line: Box::new(p.line.clone()),
            },
        )
        .unwrap();
    let listed: BTreeSet<(String, String)> = applied
        .objects
        .iter()
        .map(|(k, id)| (k.as_str().to_owned(), id.clone()))
        .collect();
    let want: BTreeSet<(String, String)> = [
        ("alignment_point", "P4"),
        ("section", "S3"),
        ("structure", "T6"),
    ]
    .iter()
    .map(|(k, id)| ((*k).to_owned(), (*id).to_owned()))
    .collect();
    assert_eq!(listed, want);
    s.commit("ana", "read again without T6").unwrap();
    let work = s.route_branch_work("variant").unwrap();
    assert_eq!(
        work.changed_routes(),
        BTreeSet::from(["branch".to_owned()]),
        "{work:?}"
    );
    assert!(work.reached.is_empty(), "{work:?}");
    let page = s.branch_page("variant").unwrap();
    let rows: BTreeSet<(String, String, &str)> = page
        .objects
        .iter()
        .map(|r| (r.kind.clone(), r.id.clone(), r.how.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("alignment_point", "P4", "changed"),
            ("section", "S3", "changed"),
            ("structure", "T6", "deleted"),
        ]
        .iter()
        .map(|(k, id, h)| ((*k).to_owned(), (*id).to_owned(), *h))
        .collect(),
        "{:?}",
        page.objects
    );
    assert!(page.reached.is_empty());
}

/// The loads typed for a tower come in with the tower: under the id it gets
/// in the project, and not at all where the project's tower is kept.
#[test]
fn typed_loads_come_with_their_tower() {
    let line = example();
    let table = |n: u32, of: &str| format!("case,transverse,structure\nwind,{n},{of}\n");
    let file = |name: &str, text: String| ("loads".to_owned(), name.to_owned(), text);
    // The same line 500 m to the east: every tower another one.
    let mut far = line.clone();
    for s in &mut far.structures {
        s.position[0] += 500.0;
    }
    for p in &mut far.alignment_points {
        p.position[0] += 500.0;
    }
    let mut theirs = imported(far);
    theirs.libraries = vec![
        file("a.T3.loads.csv", table(3, "T3")),
        // One that does not say whose it is, and can only be of T2.
        file("a.T2.loads.csv", "case,transverse\nwind,2\n".into()),
    ];
    let p = plan(&line, &[], &theirs, &add()).unwrap();
    let to = |id: &str| {
        (p.renamed.iter())
            .find(|(k, from, _)| *k == "structure" && from == id)
            .map(|(.., to)| to.clone())
            .unwrap()
    };
    assert_eq!(p.libraries.len(), 2, "{:?}", p.libraries);
    for (id, n) in [("T2", 2), ("T3", 3)] {
        let new = to(id);
        assert_ne!(new, id);
        assert!(p.libraries.iter().any(|(_, _, t)| *t == table(n, &new)));
    }
    // The same line: its towers are the project's, and so are their loads.
    let mut again = imported(line.clone());
    again.libraries = theirs.libraries.clone();
    let p = plan(&line, &[], &again, &add()).unwrap();
    assert!(p.libraries.is_empty(), "{:?}", p.libraries);
    assert!(p.notes.iter().any(|n| n.contains("a.T3.loads.csv")));
}

/// The heights of an imported project are taken as they are: another height
/// datum, one given on one side only, a coordinate system given on one side
/// only and other settings of the line are said (2026-12-24: before, not a
/// word).
#[test]
fn another_height_datum_and_other_settings_are_said() {
    let datum = |name: &str| ohl_line::HeightDatum::parse(name, "").unwrap();
    let notes = |ours: &Line, theirs: &Line| {
        plan(ours, &[], &imported(theirs.clone()), &add())
            .unwrap()
            .notes
    };
    let mut ours = example();
    ours.crs = "EPSG:2056".into();
    ours.height_datum = datum("LN02");
    let same = notes(&ours, &ours);
    let new = |theirs: &Line| -> Vec<String> {
        let mut of = notes(&ours, theirs);
        of.retain(|n| !same.contains(n));
        of
    };
    let mut theirs = ours.clone();
    theirs.height_datum = datum("LHN95");
    let said = new(&theirs);
    assert_eq!(said.len(), 1, "{said:#?}");
    assert!(
        said[0].starts_with("NOT ON THE SAFE SIDE")
            && said[0].contains("\"LHN95\"")
            && said[0].contains("\"LN02\""),
        "{said:?}"
    );
    theirs.height_datum = None;
    assert!(new(&theirs)[0].contains("not given"));
    let mut theirs = ours.clone();
    theirs.crs = String::new();
    let said = new(&theirs);
    assert_eq!(said.len(), 1, "{said:#?}");
    assert!(said[0].contains("the import gives no coordinate system"));
    let mut theirs = ours.clone();
    theirs.creep_stretch.creep_case = Some("another".into());
    let said = new(&theirs);
    assert_eq!(said.len(), 1, "{said:#?}");
    assert!(said[0].contains("creep-stretch criteria"), "{said:?}");
}
